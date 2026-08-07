//! Release-version authority and cross-platform package metadata validation.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};

/// Validate every checked-in package version against Cargo's package version.
pub fn validated_version(workspace_root: &Path) -> Result<&'static str> {
    let version = env!("CARGO_PKG_VERSION");
    validate_platform_version(version)?;

    let appstream = read(
        workspace_root,
        "packaging/linux/com.texterity.TeXterity.metainfo.xml",
    )?;
    let appstream_version = attribute_value(&appstream, "<release version=\"")?;
    ensure!(
        appstream_version == version,
        "Linux AppStream release version is {appstream_version}, expected Cargo version {version}"
    );

    let plist = read(workspace_root, "packaging/macos/Info.plist")?;
    for key in ["CFBundleShortVersionString", "CFBundleVersion"] {
        let bundle_version = plist_string(&plist, key)?;
        ensure!(
            bundle_version == version,
            "macOS {key} is {bundle_version}, expected Cargo version {version}"
        );
    }

    let windows_manifest = read(workspace_root, "packaging/windows/texterity.manifest")?;
    let assembly_version = attribute_value(&windows_manifest, "<assemblyIdentity version=\"")?;
    let expected_assembly_version = format!("{version}.0");
    ensure!(
        assembly_version == expected_assembly_version,
        "Windows assembly identity is {assembly_version}, expected {expected_assembly_version}"
    );

    let debian_control = read(workspace_root, "packaging/linux/control.in")?;
    ensure!(
        debian_control.lines().any(|line| line == "Version: @VERSION@"),
        "Debian control template must derive Version from @VERSION@"
    );

    let wix_source = read(workspace_root, "packaging/windows/TeXterity.wxs")?;
    ensure!(
        wix_source.contains("Version=\"$(ProductVersion)\""),
        "WiX Package Version must derive from $(ProductVersion)"
    );

    Ok(version)
}

fn validate_platform_version(version: &str) -> Result<()> {
    let mut parts = version.split('.');
    let major = numeric_component(parts.next(), "major")?;
    let minor = numeric_component(parts.next(), "minor")?;
    let patch = numeric_component(parts.next(), "patch")?;
    ensure!(
        parts.next().is_none(),
        "release version {version} must contain exactly three numeric components"
    );
    ensure!(major <= 255, "release major version exceeds MSI limit 255");
    ensure!(minor <= 255, "release minor version exceeds MSI limit 255");
    ensure!(patch <= 65_535, "release patch version exceeds MSI limit 65535");
    Ok(())
}

fn numeric_component(value: Option<&str>, name: &str) -> Result<u64> {
    let value = value.with_context(|| format!("release version is missing its {name} component"))?;
    ensure!(
        !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()),
        "release {name} component `{value}` is not numeric"
    );
    value
        .parse()
        .with_context(|| format!("release {name} component `{value}` is out of range"))
}

fn read(workspace_root: &Path, relative: &str) -> Result<String> {
    let path = workspace_root.join(relative);
    fs::read_to_string(&path).with_context(|| format!("read package metadata {}", path.display()))
}

fn attribute_value<'a>(contents: &'a str, marker: &str) -> Result<&'a str> {
    let remainder = contents
        .split_once(marker)
        .with_context(|| format!("missing XML attribute marker `{marker}`"))?
        .1;
    remainder
        .split_once('"')
        .map(|(value, _)| value)
        .with_context(|| format!("unterminated XML attribute after `{marker}`"))
}

fn plist_string<'a>(contents: &'a str, key: &str) -> Result<&'a str> {
    let marker = format!("<key>{key}</key><string>");
    let remainder = contents
        .split_once(&marker)
        .with_context(|| format!("missing macOS property-list key `{key}`"))?
        .1;
    remainder
        .split_once("</string>")
        .map(|(value, _)| value)
        .with_context(|| format!("unterminated macOS property-list value for `{key}`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_in_package_metadata_matches_cargo() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask is directly below the workspace root");
        assert_eq!(validated_version(root).unwrap(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn platform_version_rejects_prerelease_and_msi_overflow() {
        assert!(validate_platform_version("1.1.0").is_ok());
        assert!(validate_platform_version("1.1.0-beta.1").is_err());
        assert!(validate_platform_version("256.0.0").is_err());
        assert!(validate_platform_version("1.256.0").is_err());
        assert!(validate_platform_version("1.1.65536").is_err());
    }
}
