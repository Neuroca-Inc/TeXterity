//! Deterministic SVG fixtures plus family raster and hit-overlay images.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::json;
use sha2::{Digest, Sha256};
use tutor_renderer_ratex::{MathStyle, RenderVersionManifest};

use super::{CorpusCase, CorpusReport, discover_cases};
use super::{metadata, negative};
use crate::native::NativeFormulaValidator;

pub(super) fn render(workspace_root: &Path, check_only: bool, release: bool) -> Result<usize> {
    let cases = discover_cases(&workspace_root.join("content/corpus"))?;
    if release {
        metadata::verify_release(&cases)?;
    }
    let negative_controls = negative::verify(&workspace_root.join("content/tests"))?;
    negative_controls.enforce_source_objective_coverage()?;
    let raster_families = cases
        .iter()
        .filter_map(|case| case.family.as_ref())
        .collect::<BTreeSet<_>>()
        .len();
    let quantity_report = CorpusReport {
        renderer_formulas: cases.len(),
        negative_controls: negative_controls.count,
        raster_families,
        ..CorpusReport::default()
    };
    if release {
        quantity_report.enforce_release()?;
    }
    if cases.is_empty() {
        return Ok(0);
    }

    let output_root = workspace_root.join("tests/golden/renderer");
    if !check_only {
        fs::create_dir_all(&output_root)
            .with_context(|| format!("create {}", output_root.display()))?;
    }
    let native = NativeFormulaValidator::default();
    let mut expected_files = BTreeSet::new();
    let mut formulas = Vec::new();
    let mut represented_families = BTreeSet::new();
    let mut rasters = Vec::new();
    for case in &cases {
        let artifact = native
            .render(&case.source, case.profile.as_deref(), case.style)
            .map_err(anyhow::Error::msg)
            .with_context(|| format!("render golden for `{}`", case.id))?;
        let file_name = golden_file_name(case);
        expected_files.insert(file_name.clone());
        let path = output_root.join(&file_name);
        compare_or_write(&path, artifact.svg.as_bytes(), check_only)?;
        formulas.push(json!({
            "expected_capability": case.expected_capability,
            "id": case.id,
            "family": case.family,
            "file": file_name,
            "mapping_required": case.mapping_required,
            "profile": case.profile,
            "reviewed": case.reviewed,
            "style": style_name(case.style),
            "source_sha256": hex_digest(case.source.as_bytes()),
            "svg_sha256": hex_digest(artifact.svg.as_bytes()),
        }));

        if let Some(family) = &case.family
            && represented_families.insert(family.clone())
        {
            let png = native
                .render_png(&case.source, case.profile.as_deref(), case.style)
                .map_err(anyhow::Error::msg)
                .with_context(|| format!("render raster representative for `{family}`"))?;
            let png_file = representative_file_name(case, "png");
            expected_files.insert(png_file.clone());
            compare_or_write(&output_root.join(&png_file), &png, check_only)?;
            let overlay = native
                .render_overlay_svg(&case.source, case.profile.as_deref(), case.style)
                .map_err(anyhow::Error::msg)
                .with_context(|| format!("render hit overlay representative for `{family}`"))?;
            let overlay_file = representative_file_name(case, "overlay.svg");
            expected_files.insert(overlay_file.clone());
            compare_or_write(
                &output_root.join(&overlay_file),
                overlay.as_bytes(),
                check_only,
            )?;
            rasters.push(json!({
                "family": family,
                "id": case.id,
                "overlay_file": overlay_file,
                "overlay_svg_sha256": hex_digest(overlay.as_bytes()),
                "png_file": png_file,
                "png_sha256": hex_digest(&png),
                "source_sha256": hex_digest(case.source.as_bytes()),
            }));
        }
    }
    let manifest_bytes = serde_json::to_vec_pretty(&json!({
        "format": 4,
        "renderer": RenderVersionManifest::default(),
        "formulas": formulas,
        "family_representatives": rasters,
    }))?;
    expected_files.insert("manifest.json".to_owned());
    compare_or_write(
        &output_root.join("manifest.json"),
        &manifest_bytes,
        check_only,
    )?;
    reconcile_output_files(&output_root, &expected_files, check_only)?;
    Ok(cases.len())
}

fn reconcile_output_files(
    output_root: &Path,
    expected: &BTreeSet<String>,
    check_only: bool,
) -> Result<()> {
    for entry in
        fs::read_dir(output_root).with_context(|| format!("read {}", output_root.display()))?
    {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if expected.contains(&name) {
            continue;
        }
        if check_only {
            anyhow::bail!("stale renderer golden remains: {}", entry.path().display());
        }
        fs::remove_file(entry.path())
            .with_context(|| format!("remove stale renderer golden `{name}`"))?;
    }
    Ok(())
}

fn compare_or_write(path: &Path, expected: &[u8], check_only: bool) -> Result<()> {
    if check_only {
        let actual =
            fs::read(path).with_context(|| format!("golden is missing: {}", path.display()))?;
        if actual != expected {
            anyhow::bail!(golden_difference(path, expected, &actual));
        }
    } else {
        fs::write(path, expected).with_context(|| format!("write {}", path.display()))?;
    }
    Ok(())
}

fn golden_difference(path: &Path, expected: &[u8], actual: &[u8]) -> String {
    let first_difference = expected
        .iter()
        .zip(actual)
        .position(|(expected, actual)| expected != actual)
        .unwrap_or_else(|| expected.len().min(actual.len()));
    let mut message = format!(
        "golden differs: {}\n  generated: {} bytes, sha256 {}\n  reviewed:  {} bytes, sha256 {}\n  first differing byte: {first_difference}",
        path.display(),
        expected.len(),
        hex_digest(expected),
        actual.len(),
        hex_digest(actual),
    );

    if path.extension().and_then(|extension| extension.to_str()) == Some("json") {
        message.push('\n');
        message.push_str(&json_difference(expected, actual));
    }
    message
}

fn json_difference(expected: &[u8], actual: &[u8]) -> String {
    let expected: serde_json::Value = match serde_json::from_slice(expected) {
        Ok(value) => value,
        Err(error) => return format!("  generated JSON could not be parsed: {error}"),
    };
    let actual: serde_json::Value = match serde_json::from_slice(actual) {
        Ok(value) => value,
        Err(error) => return format!("  reviewed JSON could not be parsed: {error}"),
    };
    let mut differences = Vec::new();
    collect_json_differences("$", &expected, &actual, &mut differences);
    if differences.is_empty() {
        return "  JSON values match; only byte formatting differs".to_owned();
    }

    const DISPLAY_LIMIT: usize = 8;
    let mut detail = "  JSON fields differ:".to_owned();
    for difference in differences.iter().take(DISPLAY_LIMIT) {
        detail.push_str("\n    ");
        detail.push_str(difference);
    }
    if differences.len() > DISPLAY_LIMIT {
        detail.push_str(&format!(
            "\n    ... and {} more field difference(s)",
            differences.len() - DISPLAY_LIMIT
        ));
    }
    detail
}

fn collect_json_differences(
    path: &str,
    expected: &serde_json::Value,
    actual: &serde_json::Value,
    differences: &mut Vec<String>,
) {
    use serde_json::Value;

    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            let keys = expected
                .keys()
                .chain(actual.keys())
                .collect::<BTreeSet<_>>();
            for key in keys {
                let child_path = json_child_path(path, key);
                match (expected.get(key), actual.get(key)) {
                    (Some(expected), Some(actual)) => {
                        collect_json_differences(&child_path, expected, actual, differences);
                    }
                    (Some(expected), None) => differences.push(format!(
                        "{child_path}: generated {}, reviewed <missing>",
                        short_json(expected)
                    )),
                    (None, Some(actual)) => differences.push(format!(
                        "{child_path}: generated <missing>, reviewed {}",
                        short_json(actual)
                    )),
                    (None, None) => unreachable!("key came from one of the objects"),
                }
            }
        }
        (Value::Array(expected), Value::Array(actual)) => {
            if expected.len() != actual.len() {
                differences.push(format!(
                    "{path}.length: generated {}, reviewed {}",
                    expected.len(),
                    actual.len()
                ));
            }
            for (index, (expected, actual)) in expected.iter().zip(actual).enumerate() {
                collect_json_differences(
                    &format!("{path}[{index}]"),
                    expected,
                    actual,
                    differences,
                );
            }
        }
        _ if expected != actual => differences.push(format!(
            "{path}: generated {}, reviewed {}",
            short_json(expected),
            short_json(actual)
        )),
        _ => {}
    }
}

fn json_child_path(parent: &str, key: &str) -> String {
    if !key.is_empty()
        && key.chars().enumerate().all(|(index, character)| {
            character == '_'
                || character.is_ascii_alphanumeric() && (index > 0 || !character.is_ascii_digit())
        })
    {
        format!("{parent}.{key}")
    } else {
        format!(
            "{parent}[{}]",
            serde_json::to_string(key).expect("JSON key")
        )
    }
}

fn short_json(value: &serde_json::Value) -> String {
    const LIMIT: usize = 96;
    let serialized = serde_json::to_string(value).expect("serialize in-memory JSON value");
    if serialized.chars().count() <= LIMIT {
        serialized
    } else {
        let prefix = serialized.chars().take(LIMIT - 3).collect::<String>();
        format!("{prefix}...")
    }
}

fn golden_file_name(case: &CorpusCase) -> String {
    let safe_id = safe_file_component(&case.id);
    let digest = hex_digest(case.source.as_bytes());
    format!("{safe_id}-{}.svg", &digest[..12])
}

fn representative_file_name(case: &CorpusCase, extension: &str) -> String {
    let family = case.family.as_deref().unwrap_or("unclassified");
    let safe_id = safe_file_component(&format!("{family}-{}", case.id));
    let digest = hex_digest(case.source.as_bytes());
    format!("family-{safe_id}-{}.{extension}", &digest[..12])
}

fn safe_file_component(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect()
}

fn style_name(style: MathStyle) -> &'static str {
    match style {
        MathStyle::Display => "display",
        MathStyle::Text => "text",
        MathStyle::Script => "script",
        MathStyle::ScriptScript => "script_script",
    }
}

fn hex_digest(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn names_are_local_and_content_addressed() {
        let case = CorpusCase {
            id: "family/case one".to_owned(),
            family: Some("family".to_owned()),
            source: "x^{2}".to_owned(),
            profile: None,
            style: MathStyle::Display,
            reviewed: true,
            expected_capability: Some("syntax.group".to_owned()),
            mapping_required: true,
        };
        let name = golden_file_name(&case);
        assert!(name.starts_with("family_case_one-"));
        assert!(name.ends_with(".svg"));
        assert!(!name.contains('/'));
        let png = representative_file_name(&case, "png");
        assert!(png.starts_with("family-family-family_case_one-"));
        assert!(png.ends_with(".png"));
    }

    #[test]
    fn json_mismatch_names_the_exact_manifest_field() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("manifest.json");
        fs::write(&path, br#"{"renderer":{"adapter":"1.0.0"},"format":4}"#)
            .expect("write reviewed manifest");
        let expected = br#"{"renderer":{"adapter":"1.1.0"},"format":4}"#;

        let error = compare_or_write(&path, expected, true).expect_err("manifest must differ");
        let message = error.to_string();
        assert!(message.contains("$.renderer.adapter"));
        assert!(message.contains("generated \"1.1.0\", reviewed \"1.0.0\""));
        assert!(message.contains("sha256"));
    }

    #[test]
    fn byte_only_json_mismatch_is_distinguished_from_field_drift() {
        let detail = json_difference(br#"{"format":4}"#, b"{\n  \"format\": 4\n}");
        assert_eq!(detail, "  JSON values match; only byte formatting differs");
    }
}
