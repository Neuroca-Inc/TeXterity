//! Release metadata required for every reviewed renderer formula.

use anyhow::Result;
use tutor_latex::CapabilityRegistry;

use super::CorpusCase;

pub(super) fn verify_release(cases: &[CorpusCase]) -> Result<()> {
    let registry = CapabilityRegistry::builtin();
    let mut issues = Vec::new();
    let mut sources = std::collections::BTreeMap::new();
    for case in cases {
        if let Some(first_id) = sources.insert(case.source.as_str(), case.id.as_str()) {
            issues.push(format!(
                "{}: source duplicates reviewed case `{first_id}`",
                case.id
            ));
        }
        if case
            .family
            .as_deref()
            .is_none_or(|family| family.trim().is_empty())
        {
            issues.push(format!("{}: family must be nonempty", case.id));
        }
        if !case.reviewed {
            issues.push(format!("{}: reviewed must be true", case.id));
        }
        if !case.mapping_required {
            issues.push(format!("{}: mapping_required must be true", case.id));
        }
        match case
            .expected_capability
            .as_deref()
            .filter(|capability| !capability.trim().is_empty())
        {
            Some(capability) => match registry.get(capability) {
                Some(entry) if entry.live_supported() => {}
                Some(entry) => issues.push(format!(
                    "{}: expected capability `{capability}` is not live ({:?})",
                    case.id, entry.capability_status
                )),
                None => issues.push(format!(
                    "{}: expected capability `{capability}` is not registered",
                    case.id
                )),
            },
            None => issues.push(format!("{}: expected_capability must be nonempty", case.id)),
        }
    }
    if issues.is_empty() {
        Ok(())
    } else {
        anyhow::bail!(
            "renderer corpus release metadata has {} issue(s):\n{}",
            issues.len(),
            issues.join("\n")
        )
    }
}

#[cfg(test)]
mod tests {
    use tutor_renderer_ratex::MathStyle;

    use super::*;

    fn case(id: &str, capability: &str) -> CorpusCase {
        CorpusCase {
            id: id.to_owned(),
            family: Some("foundation.grouping".to_owned()),
            source: "{x}".to_owned(),
            profile: None,
            style: MathStyle::Display,
            reviewed: true,
            expected_capability: Some(capability.to_owned()),
            mapping_required: true,
        }
    }

    #[test]
    fn requires_review_mapping_family_and_live_capability() {
        verify_release(&[case("good", "syntax.group")]).expect("live metadata");

        let mut invalid = case("bad", "missing.capability");
        invalid.family = Some(" ".to_owned());
        invalid.reviewed = false;
        invalid.mapping_required = false;
        let message = verify_release(&[invalid]).unwrap_err().to_string();
        for field in [
            "family",
            "reviewed",
            "mapping_required",
            "missing.capability",
        ] {
            assert!(message.contains(field), "missing `{field}` in {message}");
        }
    }

    #[test]
    fn rejects_duplicate_reviewed_sources() {
        let duplicate = vec![
            case("first", "syntax.group"),
            case("second", "syntax.group"),
        ];
        let message = verify_release(&duplicate).unwrap_err().to_string();
        assert!(message.contains("second: source duplicates reviewed case `first`"));
    }
}
