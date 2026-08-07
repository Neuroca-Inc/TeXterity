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
    let raster_families = cases
        .iter()
        .filter_map(|case| case.family.as_ref())
        .collect::<BTreeSet<_>>()
        .len();
    let quantity_report = CorpusReport {
        renderer_formulas: cases.len(),
        negative_controls,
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
            anyhow::bail!("golden differs: {}", path.display());
        }
    } else {
        fs::write(path, expected).with_context(|| format!("write {}", path.display()))?;
    }
    Ok(())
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
}
