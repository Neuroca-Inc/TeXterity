use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use walkdir::WalkDir;

use crate::index::ContentCatalog;
use crate::model::{CapabilityAsset, Challenge, CommandAsset, EndlessPool, Skill};
use crate::{ContentError, ContentResult};

/// Resource limits for an untrusted custom content pack.
#[derive(Debug, Clone, Copy)]
pub struct ContentLimits {
    pub max_files: usize,
    pub max_file_bytes: u64,
    pub max_total_bytes: u64,
}

impl Default for ContentLimits {
    fn default() -> Self {
        Self {
            max_files: 2_000,
            max_file_bytes: 2 * 1024 * 1024,
            max_total_bytes: 16 * 1024 * 1024,
        }
    }
}

/// Load TOML files rooted beneath a custom pack directory without following links.
pub fn load_custom_pack(
    root: impl AsRef<Path>,
    limits: ContentLimits,
) -> ContentResult<ContentCatalog> {
    let root = root
        .as_ref()
        .canonicalize()
        .map_err(|source| ContentError::Read {
            path: root.as_ref().to_path_buf(),
            source,
        })?;
    let mut catalog = ContentCatalog::default();
    let mut files = 0_usize;
    let mut total = 0_u64;

    for entry in WalkDir::new(&root).follow_links(false) {
        let entry = entry.map_err(|error| ContentError::Limit(error.to_string()))?;
        if entry.file_type().is_symlink() {
            return Err(ContentError::UnsafePath(entry.path().to_path_buf()));
        }
        if !entry.file_type().is_file()
            || entry.path().extension().and_then(|value| value.to_str()) != Some("toml")
        {
            continue;
        }
        let path = entry
            .path()
            .canonicalize()
            .map_err(|source| ContentError::Read {
                path: entry.path().to_path_buf(),
                source,
            })?;
        if !path.starts_with(&root) {
            return Err(ContentError::UnsafePath(path));
        }
        files += 1;
        if files > limits.max_files {
            return Err(ContentError::Limit("too many TOML files".to_owned()));
        }
        let size = entry
            .metadata()
            .map_err(|error| ContentError::Limit(error.to_string()))?
            .len();
        if size > limits.max_file_bytes {
            return Err(ContentError::Limit(format!(
                "{} is too large",
                path.display()
            )));
        }
        total = total.saturating_add(size);
        if total > limits.max_total_bytes {
            return Err(ContentError::Limit(
                "total pack size is too large".to_owned(),
            ));
        }
        load_one(&path, &root, &mut catalog)?;
    }
    catalog.rebuild_indexes();
    Ok(catalog)
}

fn load_one(path: &Path, root: &Path, catalog: &mut ContentCatalog) -> ContentResult<()> {
    let source = std::fs::read_to_string(path).map_err(|source| ContentError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let relative = path
        .strip_prefix(root)
        .map_err(|_| ContentError::UnsafePath(path.to_path_buf()))?;
    let category = relative
        .components()
        .next()
        .and_then(|part| part.as_os_str().to_str());
    match category {
        Some("lessons") => catalog.lessons.push(parse(path, &source)?),
        Some("skills") => catalog
            .skills
            .extend(parse_list::<Skill>(path, &source, "skills")?),
        Some("commands") => {
            catalog
                .commands
                .extend(parse_list::<CommandAsset>(path, &source, "commands")?);
        }
        Some("capabilities") => catalog.capabilities.extend(parse_list::<CapabilityAsset>(
            path,
            &source,
            "capabilities",
        )?),
        Some("challenges") => {
            catalog
                .challenges
                .extend(parse_list::<Challenge>(path, &source, "challenges")?);
        }
        Some("pools") => catalog
            .pools
            .extend(parse_list::<EndlessPool>(path, &source, "pools")?),
        _ => return Err(ContentError::UnsafePath(PathBuf::from(relative))),
    }
    Ok(())
}

fn parse<T: DeserializeOwned>(path: &Path, source: &str) -> ContentResult<T> {
    toml::from_str(source).map_err(|source| ContentError::Toml {
        path: path.to_path_buf(),
        source,
    })
}

fn parse_list<T: DeserializeOwned>(path: &Path, source: &str, key: &str) -> ContentResult<Vec<T>> {
    let mut table: toml::Table = parse(path, source)?;
    let value = table
        .remove(key)
        .ok_or_else(|| ContentError::Limit(format!("{} is missing `{key}`", path.display())))?;
    value.try_into().map_err(|source| ContentError::Toml {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScanFormulaValidator;

    #[cfg(unix)]
    #[test]
    fn symlink_is_rejected() {
        use std::os::unix::fs::symlink;

        let directory = tempfile::tempdir().expect("temporary directory");
        let outside = tempfile::NamedTempFile::new().expect("outside file");
        symlink(outside.path(), directory.path().join("escape.toml")).expect("symlink");
        let error = load_custom_pack(directory.path(), ContentLimits::default())
            .expect_err("symlink should fail");
        assert!(matches!(error, ContentError::UnsafePath(_)));
    }

    #[test]
    fn cyclic_custom_pack_is_rejected_without_affecting_built_ins() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let skills = directory.path().join("skills");
        std::fs::create_dir(&skills).expect("skills directory");
        std::fs::write(
            skills.join("cycle.toml"),
            r#"
[[skills]]
id = "cycle.a"
title = "A"
description = "First cycle node"
prerequisites = ["cycle.b"]

[[skills]]
id = "cycle.b"
title = "B"
description = "Second cycle node"
prerequisites = ["cycle.a"]
"#,
        )
        .expect("cycle fixture");

        let custom = load_custom_pack(directory.path(), ContentLimits::default())
            .expect("bounded pack loading is separate from validation");
        let report = custom
            .validate(&ScanFormulaValidator)
            .expect_err("cycle must fail validation");
        let cycle = report
            .issues
            .iter()
            .find(|issue| issue.code == "skill.cycle")
            .expect("cycle issue");
        assert!(cycle.message.contains("cycle.a -> cycle.b -> cycle.a"));

        crate::ContentCatalog::built_in()
            .expect("embedded catalog")
            .validate(&ScanFormulaValidator)
            .expect("invalid custom data cannot contaminate built-ins");
    }
}
