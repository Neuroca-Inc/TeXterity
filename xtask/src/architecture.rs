//! Static architecture enforcement for first-party Rust crates.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use walkdir::WalkDir;

const UPSTREAM_RATEX_CRATES: &[&str] = &[
    "ratex",
    "ratex_font",
    "ratex_font_loader",
    "ratex_katex_fonts",
    "ratex_layout",
    "ratex_parser",
    "ratex_render",
    "ratex_svg",
    "ratex_types",
];

const FORBIDDEN_LIVE_CRATES: &[&str] = &[
    "tauri",
    "tauri_runtime",
    "wry",
    "web_view",
    "webview",
    "electron",
    "js_sys",
    "wasm_bindgen",
    "boa_engine",
    "rquickjs",
    "deno_core",
    "webbrowser",
];

/// One deterministic architecture failure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArchitectureViolation {
    pub path: PathBuf,
    pub message: String,
}

/// Files inspected and all independent failures found.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ArchitectureReport {
    pub crates_checked: usize,
    pub rust_files_checked: usize,
    pub violations: Vec<ArchitectureViolation>,
}

impl ArchitectureReport {
    pub fn ensure_clean(&self) -> Result<()> {
        if self.violations.is_empty() {
            return Ok(());
        }
        let details = self
            .violations
            .iter()
            .map(|violation| format!("{}: {}", violation.path.display(), violation.message))
            .collect::<Vec<_>>()
            .join("\n");
        anyhow::bail!(
            "architecture check found {} violation(s):\n{details}",
            self.violations.len()
        )
    }
}

/// Checks only local first-party crate sources and direct manifests.
pub fn check(workspace_root: &Path) -> Result<ArchitectureReport> {
    let packages = package_directories(workspace_root)?;
    let mut report = ArchitectureReport {
        crates_checked: packages.len(),
        ..ArchitectureReport::default()
    };
    for package in packages {
        inspect_manifest(workspace_root, &package, &mut report)?;
        inspect_sources(workspace_root, &package, &mut report)?;
    }
    report.violations.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.message.cmp(&right.message))
    });
    Ok(report)
}

fn package_directories(workspace_root: &Path) -> Result<Vec<PathBuf>> {
    let mut packages = Vec::new();
    let crates = workspace_root.join("crates");
    if crates.is_dir() {
        for entry in fs::read_dir(&crates).with_context(|| format!("read {}", crates.display()))? {
            let path = entry?.path();
            if path.join("Cargo.toml").is_file() {
                packages.push(path);
            }
        }
    }
    let xtask = workspace_root.join("xtask");
    if xtask.join("Cargo.toml").is_file() {
        packages.push(xtask);
    }
    packages.sort();
    Ok(packages)
}

fn inspect_manifest(
    workspace_root: &Path,
    package: &Path,
    report: &mut ArchitectureReport,
) -> Result<()> {
    let manifest = package.join("Cargo.toml");
    let source = fs::read_to_string(&manifest)
        .with_context(|| format!("read manifest {}", manifest.display()))?;
    let document: toml::Value = toml::from_str(&source)
        .with_context(|| format!("parse manifest {}", manifest.display()))?;
    let dependencies = dependency_names(&document);
    let is_renderer = package.ends_with("tutor_renderer_ratex");
    let is_document_backend = package.ends_with("tutor_document_tectonic");
    for dependency in dependencies {
        let normalized = dependency.replace('-', "_").to_ascii_lowercase();
        if UPSTREAM_RATEX_CRATES.contains(&normalized.as_str()) && !is_renderer {
            violation(
                workspace_root,
                report,
                &manifest,
                format!("RaTeX dependency `{dependency}` is allowed only in tutor_renderer_ratex"),
            );
        }
        if FORBIDDEN_LIVE_CRATES.contains(&normalized.as_str()) {
            violation(
                workspace_root,
                report,
                &manifest,
                format!("browser or JavaScript runtime dependency `{dependency}` is forbidden"),
            );
        }
        if normalized == "tectonic" && !is_document_backend {
            violation(
                workspace_root,
                report,
                &manifest,
                "Tectonic is allowed only inside tutor_document_tectonic".to_owned(),
            );
        }
    }
    Ok(())
}

fn dependency_names(document: &toml::Value) -> Vec<String> {
    fn visit(value: &toml::Value, key: Option<&str>, output: &mut Vec<String>) {
        let Some(table) = value.as_table() else {
            return;
        };
        if key.is_some_and(|name| name.ends_with("dependencies")) {
            for (alias, specification) in table {
                output.push(alias.clone());
                if let Some(package) = specification
                    .as_table()
                    .and_then(|fields| fields.get("package"))
                    .and_then(toml::Value::as_str)
                {
                    output.push(package.to_owned());
                }
            }
            return;
        }
        for (child_key, child) in table {
            visit(child, Some(child_key), output);
        }
    }
    let mut output = Vec::new();
    visit(document, None, &mut output);
    output.sort();
    output.dedup();
    output
}

fn inspect_sources(
    workspace_root: &Path,
    package: &Path,
    report: &mut ArchitectureReport,
) -> Result<()> {
    let source_root = package.join("src");
    if !source_root.is_dir() {
        return Ok(());
    }
    let is_renderer = package.ends_with("tutor_renderer_ratex");
    let is_document_backend = package.ends_with("tutor_document_tectonic");
    let mut crate_roots = Vec::new();
    for entry in WalkDir::new(&source_root).follow_links(false) {
        let entry = entry.with_context(|| format!("walk {}", source_root.display()))?;
        if entry.file_type().is_symlink() {
            violation(
                workspace_root,
                report,
                entry.path(),
                "first-party source symlinks are forbidden".to_owned(),
            );
            continue;
        }
        if !entry.file_type().is_file()
            || entry.path().extension().and_then(|value| value.to_str()) != Some("rs")
        {
            continue;
        }
        report.rust_files_checked += 1;
        let source = fs::read_to_string(entry.path())
            .with_context(|| format!("read source {}", entry.path().display()))?;
        let code = code_only(&source);
        let tokens = tokens(&code);
        if is_crate_root(entry.path(), &source_root) {
            crate_roots.push(entry.path().to_path_buf());
            if !has_forbid_unsafe(&tokens) {
                violation(
                    workspace_root,
                    report,
                    entry.path(),
                    "crate root is missing #![forbid(unsafe_code)]".to_owned(),
                );
            }
        }
        if tokens.iter().any(|token| token == "unsafe") {
            violation(
                workspace_root,
                report,
                entry.path(),
                "unsafe Rust is forbidden in first-party source".to_owned(),
            );
        }
        inspect_source_dependencies(
            workspace_root,
            entry.path(),
            &tokens,
            is_renderer,
            is_document_backend,
            report,
        );
    }
    if crate_roots.is_empty() {
        violation(
            workspace_root,
            report,
            &source_root,
            "package has no Rust crate root".to_owned(),
        );
    }
    Ok(())
}

fn inspect_source_dependencies(
    workspace_root: &Path,
    path: &Path,
    tokens: &[String],
    is_renderer: bool,
    is_document_backend: bool,
    report: &mut ArchitectureReport,
) {
    for token in tokens {
        if UPSTREAM_RATEX_CRATES.contains(&token.as_str()) && !is_renderer {
            violation(
                workspace_root,
                report,
                path,
                format!("direct RaTeX API `{token}` is outside tutor_renderer_ratex"),
            );
        }
        if FORBIDDEN_LIVE_CRATES.contains(&token.as_str()) {
            violation(
                workspace_root,
                report,
                path,
                format!("browser or JavaScript runtime API `{token}` is forbidden"),
            );
        }
        if token == "tectonic" && !is_document_backend {
            violation(
                workspace_root,
                report,
                path,
                "Tectonic API is outside tutor_document_tectonic".to_owned(),
            );
        }
    }
}

fn is_crate_root(path: &Path, source_root: &Path) -> bool {
    path == source_root.join("lib.rs")
        || path == source_root.join("main.rs")
        || path
            .strip_prefix(source_root.join("bin"))
            .is_ok_and(|relative| {
                relative.components().count() == 1
                    || (relative.components().count() == 2 && relative.ends_with("main.rs"))
            })
}

fn has_forbid_unsafe(tokens: &[String]) -> bool {
    let expected = ["#", "!", "[", "forbid", "(", "unsafe_code", ")", "]"];
    tokens
        .windows(expected.len())
        .any(|window| window.iter().map(String::as_str).eq(expected))
}

fn violation(root: &Path, report: &mut ArchitectureReport, path: &Path, message: String) {
    report.violations.push(ArchitectureViolation {
        path: path.strip_prefix(root).unwrap_or(path).to_path_buf(),
        message,
    });
}

fn tokens(source: &str) -> Vec<String> {
    let mut output = Vec::new();
    let mut current = String::new();
    for character in source.chars() {
        if character.is_ascii_alphanumeric() || character == '_' {
            current.push(character);
        } else {
            if !current.is_empty() {
                output.push(std::mem::take(&mut current));
            }
            if !character.is_whitespace() {
                output.push(character.to_string());
            }
        }
    }
    if !current.is_empty() {
        output.push(current);
    }
    output
}

/// Removes comments and literal contents while retaining code punctuation.
fn code_only(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut output = vec![b' '; bytes.len()];
    let mut index = 0;
    let mut block_depth = 0_u32;
    while index < bytes.len() {
        if block_depth > 0 {
            if bytes.get(index..index + 2) == Some(b"/*") {
                block_depth += 1;
                index += 2;
            } else if bytes.get(index..index + 2) == Some(b"*/") {
                block_depth -= 1;
                index += 2;
            } else {
                index += 1;
            }
            continue;
        }
        if bytes.get(index..index + 2) == Some(b"//") {
            index = bytes[index..]
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(bytes.len(), |offset| index + offset);
        } else if bytes.get(index..index + 2) == Some(b"/*") {
            block_depth = 1;
            index += 2;
        } else if let Some((quote, hashes)) = raw_string(bytes, index) {
            index = skip_raw_string(bytes, quote, hashes);
        } else if bytes[index] == b'"' {
            index = skip_string(bytes, index + 1);
        } else if !bytes[index].is_ascii() {
            let width = source[index..]
                .chars()
                .next()
                .expect("index is on a UTF-8 character boundary")
                .len_utf8();
            index += width;
        } else {
            output[index] = bytes[index];
            index += 1;
        }
    }
    String::from_utf8(output).expect("spaces plus original UTF-8 code remain valid UTF-8")
}

fn raw_string(bytes: &[u8], index: usize) -> Option<(usize, usize)> {
    let r_index = if bytes.get(index) == Some(&b'r') {
        index
    } else if bytes.get(index..index + 2) == Some(b"br") {
        index + 1
    } else {
        return None;
    };
    let mut cursor = r_index + 1;
    while bytes.get(cursor) == Some(&b'#') {
        cursor += 1;
    }
    (bytes.get(cursor) == Some(&b'"')).then_some((cursor, cursor - r_index - 1))
}

fn skip_raw_string(bytes: &[u8], quote: usize, hashes: usize) -> usize {
    let mut cursor = quote + 1;
    while cursor < bytes.len() {
        if bytes[cursor] == b'"'
            && (0..hashes).all(|offset| bytes.get(cursor + 1 + offset) == Some(&b'#'))
        {
            return (cursor + 1 + hashes).min(bytes.len());
        }
        cursor += 1;
    }
    bytes.len()
}

fn skip_string(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index = (index + 2).min(bytes.len()),
            b'"' => return index + 1,
            _ => index += 1,
        }
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(root: &Path, name: &str, manifest_dependencies: &str, source: &str) {
        let directory = root.join("crates").join(name);
        fs::create_dir_all(directory.join("src")).expect("create fixture package");
        fs::write(
            directory.join("Cargo.toml"),
            format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{manifest_dependencies}"
            ),
        )
        .expect("write manifest");
        fs::write(directory.join("src/lib.rs"), source).expect("write source");
    }

    #[test]
    fn rejects_unsafe_and_renderer_boundary_breaches() {
        let temporary = tempfile::tempdir().expect("temporary workspace");
        package(
            temporary.path(),
            "tutor_bad",
            "parser = { package = \"ratex-parser\", version = \"0.1\" }",
            "#![forbid(unsafe_code)]\nunsafe fn breach() {}",
        );
        let report = check(temporary.path()).expect("check completes");
        assert_eq!(report.violations.len(), 2);
        assert!(
            report
                .violations
                .iter()
                .any(|item| item.message.contains("unsafe Rust"))
        );
        assert!(
            report
                .violations
                .iter()
                .any(|item| item.message.contains("RaTeX dependency"))
        );
    }

    #[test]
    fn ignores_forbidden_words_inside_comments_and_strings() {
        let temporary = tempfile::tempdir().expect("temporary workspace");
        package(
            temporary.path(),
            "tutor_clean",
            "serde = \"1\"",
            "#![forbid(unsafe_code)]\n// unsafe fn nope() {}\nconst NOTE: &str = r#\"ratex_parser::parse and tauri\"#;",
        );
        let report = check(temporary.path()).expect("check completes");
        assert!(report.violations.is_empty(), "{:?}", report.violations);
    }

    #[test]
    fn accepts_unicode_identifiers_without_corrupting_utf8() {
        let temporary = tempfile::tempdir().expect("temporary workspace");
        package(
            temporary.path(),
            "tutor_unicode",
            "serde = \"1\"",
            "#![forbid(unsafe_code)]\nconst λ: usize = 1;",
        );
        let report = check(temporary.path()).expect("check completes");
        assert!(report.violations.is_empty(), "{:?}", report.violations);
    }
}
