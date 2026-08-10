//! Structural negative-control verification.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result};
use tutor_content::{ContentCatalog, SkillEvidence};
use tutor_latex::{Grader, GradingRequest, SourceRequirement, Strictness};

use super::{local_files, read_bounded};

#[derive(Debug, Default)]
pub(super) struct NegativeControlReport {
    pub count: usize,
    pub source_objective_skills: BTreeSet<String>,
}

impl NegativeControlReport {
    pub fn enforce_source_objective_coverage(&self) -> Result<()> {
        let catalog = ContentCatalog::built_in().context("load source-objective skill catalog")?;
        let expected = catalog
            .skills()
            .iter()
            .filter(|skill| skill.evidence == SkillEvidence::SourceObjective)
            .map(|skill| skill.id.to_string())
            .collect::<BTreeSet<_>>();
        let missing = expected
            .difference(&self.source_objective_skills)
            .cloned()
            .collect::<Vec<_>>();
        let unknown = self
            .source_objective_skills
            .difference(&expected)
            .cloned()
            .collect::<Vec<_>>();
        if missing.is_empty() && unknown.is_empty() {
            Ok(())
        } else {
            anyhow::bail!(
                "source-objective negative-control coverage mismatch (missing: {}; unknown: {})",
                display_set(&missing),
                display_set(&unknown),
            )
        }
    }
}

fn display_set(values: &[String]) -> String {
    if values.is_empty() {
        "none".to_owned()
    } else {
        values.join(", ")
    }
}

pub(super) fn verify(root: &Path) -> Result<NegativeControlReport> {
    if !root.exists() {
        return Ok(NegativeControlReport::default());
    }
    let mut ids = BTreeSet::new();
    let mut source_objective_skills = BTreeSet::new();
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
            let (id, skills) = verify_control(control)
                .with_context(|| format!("verify negative control in {}", path.display()))?;
            if !ids.insert(id.clone()) {
                anyhow::bail!("duplicate negative-control ID `{id}`");
            }
            source_objective_skills.extend(skills);
        }
    }
    Ok(NegativeControlReport {
        count: ids.len(),
        source_objective_skills,
    })
}

fn verify_control(value: &toml::Value) -> Result<(String, BTreeSet<String>)> {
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
    let source_requirements: Vec<SourceRequirement> = table
        .get("source_requirements")
        .cloned()
        .map(toml::Value::try_into)
        .transpose()
        .with_context(|| format!("negative control `{id}` has invalid source requirements"))?
        .unwrap_or_default();
    let source_objective_skills = source_requirements
        .iter()
        .map(|requirement| requirement.skill().to_owned())
        .collect();

    let mut request = GradingRequest::new(canonical, canonical);
    request.strictness = strictness;
    request.source_requirements = source_requirements;
    let canonical_result = Grader.grade(&request);
    if !canonical_result.accepted {
        anyhow::bail!("negative control `{id}` rejects its canonical source");
    }

    request.learner = rejected.to_owned();
    let result = Grader.grade(&request);
    if result.accepted {
        anyhow::bail!("negative control `{id}` was incorrectly accepted");
    }
    if result.normalized_canonical.is_none() || result.normalized_learner.is_none() {
        anyhow::bail!(
            "negative control `{id}` is not a valid structural comparison; both sides must parse"
        );
    }
    Ok((id.to_owned(), source_objective_skills))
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
        assert_eq!(verify(temporary.path()).expect("valid controls").count, 1);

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

    #[test]
    fn source_objective_controls_prove_the_target_skill() {
        let temporary = tempfile::tempdir().expect("temporary controls");
        fs::write(
            temporary.path().join("controls.toml"),
            r#"
[[controls]]
id = "grouping-needs-braces"
canonical = "{x+z}"
rejected = "x+z"
strictness = "learning"
source_requirements = [{ kind = "explicit_group", skill = "syntax.braces", selector = "kind:group#0", label = "use braces" }]
"#,
        )
        .expect("write controls");
        let report = verify(temporary.path()).expect("valid source-objective control");
        assert_eq!(report.count, 1);
        assert_eq!(
            report.source_objective_skills,
            BTreeSet::from(["syntax.braces".to_owned()])
        );
    }
}
