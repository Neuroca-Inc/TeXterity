//! Offline renderer-corpus discovery, verification, and golden SVG generation.

mod golden;
mod metadata;
mod negative;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use tutor_renderer_ratex::MathStyle;
use walkdir::WalkDir;

use crate::native::NativeFormulaValidator;

const MAX_CORPUS_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// One local renderer case.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CorpusCase {
    pub id: String,
    pub family: Option<String>,
    pub source: String,
    pub profile: Option<String>,
    pub style: MathStyle,
    pub reviewed: bool,
    pub expected_capability: Option<String>,
    pub mapping_required: bool,
}

/// Corpus quantities and native mapping totals.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CorpusReport {
    pub renderer_formulas: usize,
    pub negative_controls: usize,
    pub raster_families: usize,
    pub display_items: usize,
    pub hit_regions: usize,
}

impl CorpusReport {
    pub fn describe(self) -> String {
        format!(
            "{} renderer formulas, {} negative controls, {} raster families, {} display items, {} hit regions",
            self.renderer_formulas,
            self.negative_controls,
            self.raster_families,
            self.display_items,
            self.hit_regions
        )
    }

    pub fn enforce_release(self) -> Result<()> {
        let mut failures = Vec::new();
        if self.negative_controls < 100 {
            failures.push(format!(
                "negative controls: found {}, require 100",
                self.negative_controls
            ));
        }
        if self.renderer_formulas < 500 {
            failures.push(format!(
                "renderer formulas: found {}, require 500",
                self.renderer_formulas
            ));
        }
        if self.raster_families < 36 {
            failures.push(format!(
                "raster families: found {}, require 36",
                self.raster_families
            ));
        }
        if failures.is_empty() {
            Ok(())
        } else {
            anyhow::bail!(
                "release corpus quantities are incomplete:\n{}",
                failures.join("\n")
            )
        }
    }
}

/// Validates every discovered formula through the complete native pipeline.
pub fn verify(workspace_root: &Path, release: bool) -> Result<CorpusReport> {
    let cases = discover_cases(&workspace_root.join("content/corpus"))?;
    if release {
        metadata::verify_release(&cases)?;
    }
    let negative_controls = negative::verify(&workspace_root.join("content/tests"))?;
    negative_controls.enforce_source_objective_coverage()?;
    let native = NativeFormulaValidator::default();
    let mut raster_families = BTreeSet::new();
    let mut report = CorpusReport {
        renderer_formulas: cases.len(),
        negative_controls: negative_controls.count,
        ..CorpusReport::default()
    };
    for case in cases {
        let artifact = native
            .render(&case.source, case.profile.as_deref(), case.style)
            .map_err(anyhow::Error::msg)
            .with_context(|| format!("verify renderer corpus case `{}`", case.id))?;
        if artifact.painted_items != artifact.display_items {
            anyhow::bail!(
                "renderer corpus case `{}` painted {} of {} display items",
                case.id,
                artifact.painted_items,
                artifact.display_items
            );
        }
        report.display_items = report.display_items.saturating_add(artifact.display_items);
        report.hit_regions = report.hit_regions.saturating_add(artifact.hit_regions);
        if let Some(family) = &case.family
            && raster_families.insert(family.clone())
        {
            native
                .render_png(&case.source, case.profile.as_deref(), case.style)
                .map_err(anyhow::Error::msg)
                .with_context(|| format!("verify raster family `{family}`"))?;
        }
    }
    report.raster_families = raster_families.len();
    if release {
        report.enforce_release()?;
    }
    Ok(report)
}

/// Writes deterministic SVG fixtures, or compares them without mutation.
pub fn render_goldens(workspace_root: &Path, check_only: bool, release: bool) -> Result<usize> {
    golden::render(workspace_root, check_only, release)
}

fn discover_cases(root: &Path) -> Result<Vec<CorpusCase>> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut files = local_files(root)?;
    files.sort();
    let mut cases = Vec::new();
    for path in files {
        let relative = path.strip_prefix(root).unwrap_or(&path);
        let base_id = relative.to_string_lossy().replace('\\', "/");
        let source = read_bounded(&path)?;
        match path.extension().and_then(|value| value.to_str()) {
            Some("tex" | "latex") => {
                let source = source.trim();
                if !source.is_empty() {
                    cases.push(CorpusCase {
                        id: base_id,
                        family: None,
                        source: source.to_owned(),
                        profile: None,
                        style: MathStyle::Display,
                        reviewed: false,
                        expected_capability: None,
                        mapping_required: false,
                    });
                }
            }
            Some("txt") => parse_lines(&base_id, &source, &mut cases),
            Some("json") => {
                let value: serde_json::Value = serde_json::from_str(&source)
                    .with_context(|| format!("parse corpus JSON {}", path.display()))?;
                parse_json_cases(&base_id, &value, &mut cases)?;
            }
            Some("toml") => {
                let value: toml::Value = toml::from_str(&source)
                    .with_context(|| format!("parse corpus TOML {}", path.display()))?;
                parse_toml_cases(&base_id, &value, &mut cases)?;
            }
            _ => {}
        }
    }
    cases.sort_by(|left, right| left.id.cmp(&right.id));
    let mut seen = std::collections::BTreeSet::new();
    for case in &cases {
        if !seen.insert(case.id.clone()) {
            anyhow::bail!("duplicate renderer corpus ID `{}`", case.id);
        }
    }
    Ok(cases)
}

fn parse_lines(base_id: &str, source: &str, output: &mut Vec<CorpusCase>) {
    for (index, line) in source.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        output.push(CorpusCase {
            id: format!("{base_id}:{}", index + 1),
            family: None,
            source: line.to_owned(),
            profile: None,
            style: MathStyle::Display,
            reviewed: false,
            expected_capability: None,
            mapping_required: false,
        });
    }
}

fn parse_json_cases(
    base_id: &str,
    value: &serde_json::Value,
    output: &mut Vec<CorpusCase>,
) -> Result<()> {
    match value {
        serde_json::Value::Array(values) => {
            for (index, value) in values.iter().enumerate() {
                parse_json_cases(&format!("{base_id}:{index}"), value, output)?;
            }
        }
        serde_json::Value::Object(table) => {
            if let Some(source) = source_from_json(table) {
                output.push(CorpusCase {
                    id: table
                        .get("id")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or(base_id)
                        .to_owned(),
                    family: table
                        .get("family")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned),
                    source: source.to_owned(),
                    profile: table
                        .get("profile")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned),
                    style: parse_style(
                        table
                            .get("style")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or("display"),
                    )?,
                    reviewed: table
                        .get("reviewed")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(false),
                    expected_capability: table
                        .get("expected_capability")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned),
                    mapping_required: table
                        .get("mapping_required")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(false),
                });
            } else {
                for key in ["formulas", "cases"] {
                    if let Some(value) = table.get(key) {
                        parse_json_cases(base_id, value, output)?;
                    }
                }
            }
        }
        serde_json::Value::String(source) => output.push(CorpusCase {
            id: base_id.to_owned(),
            family: None,
            source: source.clone(),
            profile: None,
            style: MathStyle::Display,
            reviewed: false,
            expected_capability: None,
            mapping_required: false,
        }),
        _ => {}
    }
    Ok(())
}

fn source_from_json(table: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    ["source", "latex", "canonical_latex", "formula"]
        .into_iter()
        .find_map(|key| table.get(key).and_then(serde_json::Value::as_str))
}

fn parse_toml_cases(
    base_id: &str,
    value: &toml::Value,
    output: &mut Vec<CorpusCase>,
) -> Result<()> {
    match value {
        toml::Value::Array(values) => {
            for (index, value) in values.iter().enumerate() {
                parse_toml_cases(&format!("{base_id}:{index}"), value, output)?;
            }
        }
        toml::Value::Table(table) => {
            if let Some(source) = ["source", "latex", "canonical_latex", "formula"]
                .into_iter()
                .find_map(|key| table.get(key).and_then(toml::Value::as_str))
            {
                output.push(CorpusCase {
                    id: table
                        .get("id")
                        .and_then(toml::Value::as_str)
                        .unwrap_or(base_id)
                        .to_owned(),
                    family: table
                        .get("family")
                        .and_then(toml::Value::as_str)
                        .map(str::to_owned),
                    source: source.to_owned(),
                    profile: table
                        .get("profile")
                        .and_then(toml::Value::as_str)
                        .map(str::to_owned),
                    style: parse_style(
                        table
                            .get("style")
                            .and_then(toml::Value::as_str)
                            .unwrap_or("display"),
                    )?,
                    reviewed: table
                        .get("reviewed")
                        .and_then(toml::Value::as_bool)
                        .unwrap_or(false),
                    expected_capability: table
                        .get("expected_capability")
                        .and_then(toml::Value::as_str)
                        .map(str::to_owned),
                    mapping_required: table
                        .get("mapping_required")
                        .and_then(toml::Value::as_bool)
                        .unwrap_or(false),
                });
            } else {
                for key in ["formulas", "cases"] {
                    if let Some(value) = table.get(key) {
                        parse_toml_cases(base_id, value, output)?;
                    }
                }
            }
        }
        toml::Value::String(source) => output.push(CorpusCase {
            id: base_id.to_owned(),
            family: None,
            source: source.clone(),
            profile: None,
            style: MathStyle::Display,
            reviewed: false,
            expected_capability: None,
            mapping_required: false,
        }),
        _ => {}
    }
    Ok(())
}

fn parse_style(value: &str) -> Result<MathStyle> {
    match value {
        "display" => Ok(MathStyle::Display),
        "text" | "inline" => Ok(MathStyle::Text),
        "script" => Ok(MathStyle::Script),
        "script_script" | "scriptscript" => Ok(MathStyle::ScriptScript),
        _ => anyhow::bail!("unknown corpus math style `{value}`"),
    }
}

fn local_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in WalkDir::new(root).follow_links(false) {
        let entry = entry.with_context(|| format!("walk local corpus {}", root.display()))?;
        if entry.file_type().is_symlink() {
            anyhow::bail!("corpus symlink is forbidden: {}", entry.path().display());
        }
        if entry.file_type().is_file() {
            files.push(entry.path().to_path_buf());
        }
    }
    Ok(files)
}

fn read_bounded(path: &Path) -> Result<String> {
    let metadata = fs::metadata(path).with_context(|| format!("stat {}", path.display()))?;
    if metadata.len() > MAX_CORPUS_FILE_BYTES {
        anyhow::bail!(
            "corpus file {} exceeds {} bytes",
            path.display(),
            MAX_CORPUS_FILE_BYTES
        );
    }
    fs::read_to_string(path).with_context(|| format!("read local corpus {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_local_text_json_and_toml_cases() {
        let temporary = tempfile::tempdir().expect("temporary corpus");
        fs::write(temporary.path().join("one.tex"), "x^{2}").expect("write TeX");
        fs::write(
            temporary.path().join("two.json"),
            r#"{"formulas":[{"id":"json.case","source":"\\frac{1}{2}"}]}"#,
        )
        .expect("write JSON");
        fs::write(
            temporary.path().join("three.toml"),
            "[[formulas]]\nid = \"toml.case\"\nfamily = \"scripts\"\nsource = \"x_1\"\n",
        )
        .expect("write TOML");
        let cases = discover_cases(temporary.path()).expect("discover corpus");
        assert_eq!(cases.len(), 3);
        assert!(cases.iter().any(|case| case.id == "json.case"));
        assert!(
            cases.iter().any(|case| {
                case.id == "toml.case" && case.family.as_deref() == Some("scripts")
            })
        );
    }

    #[test]
    fn release_gate_reports_every_corpus_shortfall() {
        let error = CorpusReport::default()
            .enforce_release()
            .expect_err("empty corpus cannot release");
        assert!(error.to_string().contains("negative controls"));
        assert!(error.to_string().contains("renderer formulas"));
        assert!(error.to_string().contains("raster families"));
    }
}
