//! Structural negative-control verification.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result};
use tutor_latex::{Strictness, grade};

use super::{local_files, read_bounded};

pub(super) fn verify(root: &Path) -> Result<usize> {
    if !root.exists() {
        return Ok(0);
    }
    let mut ids = BTreeSet::new();
    for path in local_files(root)? {
        if path.extension().and_then(|value| value.to_str()) != Some("toml") {
            continue;
        }
        let source = read_bounded(&path)?;
        let value: toml::Value = toml::from_str(&source)
            .with_context(|| format!("parse negative controls {}", path.display()))?;
        let Some(controls) = value.get("controls").and_then(toml::Value::as_array) else {
            continue;
        };
        for control in controls {
            let id = verify_control(control)
                .with_context(|| format!("verify negative control in {}", path.display()))?;
            if !ids.insert(id.clone()) {
                anyhow::bail!("duplicate negative-control ID `{id}`");
            }
        }
    }
    Ok(ids.len())
}

fn verify_control(value: &toml::Value) -> Result<String> {
    let table = value
        .as_table()
        .ok_or_else(|| anyhow::anyhow!("negative control must be a table"))?;
    let field = |name: &str| {
        table
            .get(name)
            .and_then(toml::Value::as_str)
            .ok_or_else(|| anyhow::anyhow!("negative control is missing string field `{name}`"))
    };
    let id = field("id")?;
    let canonical = field("canonical")?;
    let rejected = field("rejected")?;
    let strictness = match field("strictness")? {
        "learning" => Strictness::Learning,
        "canonical" => Strictness::Canonical,
        "exact_source" | "exact-source" => Strictness::ExactSource,
        value => anyhow::bail!("negative control `{id}` has unknown strictness `{value}`"),
    };
    let result = grade(canonical, rejected, strictness);
    if result.accepted {
        anyhow::bail!("negative control `{id}` was incorrectly accepted");
    }
    if result.normalized_canonical.is_none() || result.normalized_learner.is_none() {
        anyhow::bail!(
            "negative control `{id}` is not a valid structural comparison; both sides must parse"
        );
    }
    Ok(id.to_owned())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn controls_must_be_structurally_rejected_and_unique() {
        let temporary = tempfile::tempdir().expect("temporary controls");
        fs::write(
            temporary.path().join("controls.toml"),
            r#"
[[controls]]
id = "times-is-not-cdot"
canonical = "a \\cdot b"
rejected = "a \\times b"
strictness = "learning"
"#,
        )
        .expect("write controls");
        assert_eq!(verify(temporary.path()).expect("valid controls"), 1);

        fs::write(
            temporary.path().join("duplicate.toml"),
            r#"
[[controls]]
id = "times-is-not-cdot"
canonical = "a \\cdot b"
rejected = "a \\times b"
strictness = "learning"
"#,
        )
        .expect("write duplicate");
        assert!(
            verify(temporary.path())
                .unwrap_err()
                .to_string()
                .contains("duplicate")
        );
    }
}
