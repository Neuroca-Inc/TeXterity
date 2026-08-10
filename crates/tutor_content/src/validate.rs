use std::collections::{BTreeMap, BTreeSet};

use tutor_core::{ExerciseId, SkillId};
use tutor_latex::{Grader, GradingRequest, MathNodeKind, SourceRequirement, Strictness};

use crate::{
    ContentCatalog, ValidationIssue, ValidationReport,
    model::{
        ContentMode, Exercise, ExerciseContract, ExerciseStrictness, SkillEvidence, SupportStatus,
        TutorialStep,
    },
};

/// Formula validation boundary implemented by the native renderer adapter.
pub trait FormulaValidator {
    /// Return a stable author-facing error when the complete tutor path is unavailable.
    fn validate_formula(&self, source: &str) -> Result<(), String>;
}

/// Lightweight scanner validation useful before renderer initialization.
#[derive(Debug, Clone, Copy)]
pub struct ScanFormulaValidator;

impl FormulaValidator for ScanFormulaValidator {
    fn validate_formula(&self, source: &str) -> Result<(), String> {
        tutor_latex::scan(source)
            .map(|_| ())
            .map_err(|diagnostics| format!("{diagnostics:?}"))
    }
}

pub(crate) fn validate_catalog(
    catalog: &ContentCatalog,
    formula_validator: &impl FormulaValidator,
) -> Result<(), ValidationReport> {
    let mut report = ValidationReport::default();
    duplicate_ids(catalog, &mut report);
    skill_graph(catalog, &mut report);
    let capabilities: BTreeMap<_, _> = catalog
        .capabilities
        .iter()
        .map(|capability| (capability.id.as_str(), capability.status))
        .collect();

    for lesson in &catalog.lessons {
        if !(0.0..=1.0).contains(&lesson.mastery_threshold) {
            issue(
                &mut report,
                "lesson.mastery",
                Some(lesson.id.to_string()),
                "mastery_threshold must be between 0 and 1",
            );
        }
        for skill in lesson.prerequisites.iter().chain(&lesson.introduces) {
            if catalog.skill(skill).is_none() {
                issue(
                    &mut report,
                    "lesson.unknown_skill",
                    Some(lesson.id.to_string()),
                    format!("unknown skill `{skill}`"),
                );
            }
        }
        for exercise in &lesson.exercises {
            validate_exercise(
                catalog,
                exercise,
                &capabilities,
                formula_validator,
                &mut report,
            );
        }
        validate_tutorial(catalog, lesson, formula_validator, &mut report);
    }

    for challenge in &catalog.challenges {
        if challenge.exercise_ids.is_empty() {
            issue(
                &mut report,
                "challenge.empty",
                Some(challenge.id.to_string()),
                "challenge needs at least one exercise",
            );
        }
        for exercise in &challenge.exercise_ids {
            match catalog.exercise(exercise) {
                None => issue(
                    &mut report,
                    "challenge.unknown_exercise",
                    Some(challenge.id.to_string()),
                    format!("unknown exercise `{exercise}`"),
                ),
                Some(candidate) if !candidate.allowed_modes.contains(&ContentMode::Challenge) => {
                    issue(
                        &mut report,
                        "challenge.disallowed_exercise",
                        Some(challenge.id.to_string()),
                        format!("exercise `{exercise}` does not allow challenge mode"),
                    );
                }
                Some(_) => {}
            }
        }
    }

    for pool in &catalog.pools {
        if pool.exercise_ids.is_empty() {
            issue(
                &mut report,
                "pool.empty",
                Some(pool.id.clone()),
                "endless pool needs at least one exercise",
            );
        }
        for exercise_id in &pool.exercise_ids {
            match catalog.exercise(exercise_id) {
                None => issue(
                    &mut report,
                    "pool.unknown_exercise",
                    Some(pool.id.clone()),
                    format!("unknown exercise `{exercise_id}`"),
                ),
                Some(candidate) if !candidate.allowed_modes.contains(&ContentMode::Endless) => {
                    issue(
                        &mut report,
                        "pool.disallowed_exercise",
                        Some(pool.id.clone()),
                        format!("exercise `{exercise_id}` does not allow endless mode"),
                    );
                }
                Some(_) => {}
            }
        }
    }

    if report.is_ok() { Ok(()) } else { Err(report) }
}

fn validate_exercise(
    catalog: &ContentCatalog,
    exercise: &Exercise,
    capabilities: &BTreeMap<&str, SupportStatus>,
    formula_validator: &impl FormulaValidator,
    report: &mut ValidationReport,
) {
    let id = Some(exercise.id.to_string());
    if exercise.version == 0 {
        issue(
            report,
            "exercise.version",
            id.clone(),
            "version must be at least one",
        );
    }
    if exercise.canonical_latex.is_empty() || exercise.canonical_latex.len() > 4_096 {
        issue(
            report,
            "exercise.source_length",
            id.clone(),
            "canonical_latex must contain 1 to 4096 bytes",
        );
    }
    if !(1..=10).contains(&exercise.difficulty) {
        issue(
            report,
            "exercise.difficulty",
            id.clone(),
            "difficulty must be 1 through 10",
        );
    }
    if !(500..=600_000).contains(&exercise.target_time_ms) {
        issue(
            report,
            "exercise.target_time",
            id.clone(),
            "target_time_ms must be 500 through 600000",
        );
    }
    if exercise.skills.is_empty() || exercise.allowed_modes.is_empty() {
        issue(
            report,
            "exercise.empty_required_list",
            id.clone(),
            "skills and allowed_modes must be non-empty",
        );
    }
    for skill in &exercise.skills {
        if catalog.skill(skill).is_none() {
            issue(
                report,
                "exercise.unknown_skill",
                id.clone(),
                format!("unknown skill `{skill}`"),
            );
        }
    }
    for capability in &exercise.required_capabilities {
        match capabilities.get(capability.as_str()) {
            Some(status) if status.live_supported() => {}
            Some(status) => issue(
                report,
                "exercise.capability_gap",
                id.clone(),
                format!("capability `{capability}` is {status:?}"),
            ),
            None => issue(
                report,
                "exercise.capability_unknown",
                id.clone(),
                format!("capability `{capability}` is not declared"),
            ),
        }
    }
    if let Err(message) = formula_validator.validate_formula(&exercise.canonical_latex) {
        issue(report, "exercise.formula", id.clone(), message);
    }
    for alternative in &exercise.accepted_alternatives {
        if alternative.is_empty() || alternative.len() > 4_096 {
            issue(
                report,
                "exercise.alternative_length",
                id.clone(),
                "accepted alternatives must contain 1 to 4096 bytes",
            );
        } else if let Err(message) = formula_validator.validate_formula(alternative) {
            issue(report, "exercise.alternative_formula", id.clone(), message);
        }
    }
    validate_prompt_contract(catalog, exercise, report);
    for hint in &exercise.node_hint_overrides {
        if let Err(error) = tutor_latex::NodeSelector::new(hint.selector.as_str()) {
            issue(
                report,
                "exercise.node_selector",
                Some(exercise.id.to_string()),
                error.to_string(),
            );
        }
    }
}

fn validate_prompt_contract(
    catalog: &ContentCatalog,
    exercise: &Exercise,
    report: &mut ValidationReport,
) {
    let id = Some(exercise.id.to_string());
    let source_skills = exercise
        .skills
        .iter()
        .filter(|skill_id| {
            catalog
                .skill(skill_id)
                .is_some_and(|skill| skill.evidence == SkillEvidence::SourceObjective)
        })
        .collect::<Vec<_>>();
    let exact_strictness = exercise.strictness_override == Some(ExerciseStrictness::ExactSource);

    match &exercise.prompt_contract {
        ExerciseContract::VisualReconstruction => {
            for skill in source_skills {
                issue(
                    report,
                    "exercise.unobservable_skill",
                    id.clone(),
                    format!(
                        "source-objective skill `{skill}` cannot be credited by a visual-reconstruction prompt"
                    ),
                );
            }
            if exercise.spacing_is_essential {
                issue(
                    report,
                    "exercise.hidden_source_contract",
                    id,
                    "visual reconstruction cannot require hidden source spacing",
                );
            }
        }
        ExerciseContract::SyntaxObjective {
            instruction,
            requirements,
        } => {
            if instruction.trim().is_empty() {
                issue(
                    report,
                    "exercise.empty_source_instruction",
                    id.clone(),
                    "syntax-objective prompts need a learner-visible instruction",
                );
            }
            if requirements.is_empty() {
                issue(
                    report,
                    "exercise.empty_source_requirements",
                    id.clone(),
                    "syntax-objective prompts need at least one source requirement",
                );
            }
            validate_source_requirements(catalog, exercise, requirements, report);
            for skill in source_skills {
                if !requirements
                    .iter()
                    .any(|requirement| requirement.skill() == skill.as_str())
                {
                    issue(
                        report,
                        "exercise.uncovered_source_skill",
                        id.clone(),
                        format!("source-objective skill `{skill}` has no prompt requirement"),
                    );
                }
            }
            validate_grading_contract(exercise, requirements, report);
        }
        ExerciseContract::ExactSource { instruction } => {
            if instruction.trim().is_empty() {
                issue(
                    report,
                    "exercise.empty_source_instruction",
                    id.clone(),
                    "exact-source prompts need a learner-visible transcription instruction",
                );
            }
            if !exact_strictness {
                issue(
                    report,
                    "exercise.contract_strictness",
                    id.clone(),
                    "exact-source prompts require exact-source strictness",
                );
            }
            if !exercise.accepted_alternatives.is_empty() {
                issue(
                    report,
                    "exercise.exact_source_alternatives",
                    id.clone(),
                    "exact-source prompts cannot declare alternate source spellings",
                );
            }
            if exercise
                .allowed_modes
                .iter()
                .any(|mode| matches!(mode, ContentMode::Challenge | ContentMode::Endless))
            {
                issue(
                    report,
                    "exercise.exact_source_mode",
                    id,
                    "exact-source prompts are limited to tutorial, learning, and focus modes",
                );
            }
        }
    }

    if exact_strictness
        && !matches!(
            &exercise.prompt_contract,
            ExerciseContract::ExactSource { .. }
        )
    {
        issue(
            report,
            "exercise.contract_strictness",
            Some(exercise.id.to_string()),
            "exact-source strictness requires an exact-source prompt contract",
        );
    }
}

fn validate_source_requirements(
    catalog: &ContentCatalog,
    exercise: &Exercise,
    requirements: &[SourceRequirement],
    report: &mut ValidationReport,
) {
    let id = Some(exercise.id.to_string());
    let tree = match tutor_latex::parse(&exercise.canonical_latex) {
        Ok(tree) => Some(tree),
        Err(diagnostics) => {
            issue(
                report,
                "exercise.source_objective_formula",
                id.clone(),
                format!("canonical source cannot be parsed for objectives: {diagnostics:?}"),
            );
            None
        }
    };

    for requirement in requirements {
        let skill_id = SkillId::from(requirement.skill());
        match catalog.skill(&skill_id) {
            None => issue(
                report,
                "exercise.requirement_unknown_skill",
                id.clone(),
                format!("source requirement names unknown skill `{skill_id}`"),
            ),
            Some(skill) if skill.evidence != SkillEvidence::SourceObjective => issue(
                report,
                "exercise.requirement_visible_skill",
                id.clone(),
                format!("source requirement names visible-structure skill `{skill_id}`"),
            ),
            Some(_) => {}
        }
        if !exercise.skills.contains(&skill_id) {
            issue(
                report,
                "exercise.requirement_uncredited_skill",
                id.clone(),
                format!("source requirement skill `{skill_id}` is not credited by the exercise"),
            );
        }
        if requirement.label().trim().is_empty() {
            issue(
                report,
                "exercise.requirement_empty_label",
                id.clone(),
                "source requirements need a learner-visible label",
            );
        }
        if requirement.minimum() == 0 {
            issue(
                report,
                "exercise.requirement_minimum",
                id.clone(),
                "source requirement minimum must be at least one",
            );
        }
        if let Err(error) = tutor_latex::NodeSelector::new(requirement.selector().as_str()) {
            issue(
                report,
                "exercise.requirement_selector",
                id.clone(),
                error.to_string(),
            );
            continue;
        }
        if let Some(tree) = &tree {
            match requirement.selector().resolve(tree) {
                Err(error) => issue(
                    report,
                    "exercise.requirement_selector",
                    id.clone(),
                    error.to_string(),
                ),
                Ok(node_id) => {
                    if matches!(requirement, SourceRequirement::ExplicitGroup { .. })
                        && !tree
                            .node(node_id)
                            .is_some_and(|node| matches!(node.kind, MathNodeKind::Group(_)))
                    {
                        issue(
                            report,
                            "exercise.requirement_selector_kind",
                            id.clone(),
                            "explicit-group requirement selector must resolve to a group node",
                        );
                    }
                    if let SourceRequirement::Command { command, .. } = requirement
                        && !selector_matches_command(tree, node_id, command)
                    {
                        issue(
                            report,
                            "exercise.requirement_selector_kind",
                            id.clone(),
                            format!("command requirement selector does not resolve to `{command}`"),
                        );
                    }
                    if let SourceRequirement::Environment { environment, .. } = requirement {
                        let expected_link = format!("environment:{environment}");
                        if !tree.node(node_id).is_some_and(|node| {
                            node.command_registry_link.as_deref() == Some(expected_link.as_str())
                        }) {
                            issue(
                                report,
                                "exercise.requirement_selector_kind",
                                id.clone(),
                                format!(
                                    "environment requirement selector does not resolve to `{environment}`"
                                ),
                            );
                        }
                    }
                }
            }
        }
    }
}

fn selector_matches_command(
    tree: &tutor_latex::MathTree,
    node_id: tutor_latex::NodeId,
    command: &str,
) -> bool {
    let command = if command.starts_with('\\') {
        command.to_owned()
    } else {
        format!("\\{command}")
    };
    tree.node(node_id).is_some_and(|node| {
        node.command_registry_link.as_deref() == Some(command.as_str())
            || matches!(&node.kind, MathNodeKind::Command(call) if call.name == command)
            // RaTeX/tutor parsing represents each scalable pair as one
            // Delimited node linked to \left; the same scope owns \right.
            || matches!(
                &node.kind,
                MathNodeKind::Delimited { .. }
                    if matches!(command.as_str(), "\\left" | "\\right")
            )
    })
}

fn validate_grading_contract(
    exercise: &Exercise,
    requirements: &[SourceRequirement],
    report: &mut ValidationReport,
) {
    let request = grading_request(exercise, &exercise.canonical_latex, requirements);
    if !Grader.grade(&request).accepted {
        issue(
            report,
            "exercise.unsatisfied_source_contract",
            Some(exercise.id.to_string()),
            "canonical source does not satisfy its own source requirements",
        );
    }
    validate_accepted_alternatives(exercise, requirements, report);
}

fn validate_accepted_alternatives(
    exercise: &Exercise,
    requirements: &[SourceRequirement],
    report: &mut ValidationReport,
) {
    let mut request = grading_request(exercise, &exercise.canonical_latex, requirements);
    for alternative in &exercise.accepted_alternatives {
        request.learner.clone_from(alternative);
        if !Grader.grade(&request).accepted {
            issue(
                report,
                "exercise.invalid_alternative",
                Some(exercise.id.to_string()),
                format!(
                    "accepted alternative `{alternative}` does not satisfy the prompt contract"
                ),
            );
        }
    }
}

fn grading_request(
    exercise: &Exercise,
    learner: &str,
    requirements: &[SourceRequirement],
) -> GradingRequest {
    let mut request = GradingRequest::new(&exercise.canonical_latex, learner);
    request.accepted_alternatives = exercise.accepted_alternatives.clone();
    request.source_requirements = requirements.to_vec();
    request.strictness = match exercise.strictness_override.unwrap_or_default() {
        ExerciseStrictness::Learning => Strictness::Learning,
        ExerciseStrictness::Canonical => Strictness::Canonical,
        ExerciseStrictness::ExactSource => Strictness::ExactSource,
    };
    request.spacing_is_essential = exercise.spacing_is_essential;
    request
}

fn validate_tutorial(
    catalog: &ContentCatalog,
    lesson: &crate::Lesson,
    formula_validator: &impl FormulaValidator,
    report: &mut ValidationReport,
) {
    if lesson.tutorial_steps.is_empty() {
        issue(
            report,
            "lesson.empty_tutorial",
            Some(lesson.id.to_string()),
            "lesson needs at least one tutorial step",
        );
    }
    for step in &lesson.tutorial_steps {
        match step {
            TutorialStep::Explain { command, text } => {
                if command.trim().is_empty() || text.trim().is_empty() {
                    issue(
                        report,
                        "tutorial.empty_explanation",
                        Some(lesson.id.to_string()),
                        "explain steps need a command/family and text",
                    );
                }
            }
            TutorialStep::Demonstrate { latex, .. } => {
                validate_tutorial_formula(lesson, latex, formula_validator, report)
            }
            TutorialStep::CompleteFragment {
                latex,
                missing_selector,
                expected_fragment,
            } => {
                validate_tutorial_formula(lesson, latex, formula_validator, report);
                if expected_fragment.is_empty() {
                    issue(
                        report,
                        "tutorial.empty_fragment",
                        Some(lesson.id.to_string()),
                        "complete-fragment steps need an expected fragment",
                    );
                }
                match tutor_latex::NodeSelector::new(missing_selector.as_str()) {
                    Err(error) => issue(
                        report,
                        "tutorial.node_selector",
                        Some(lesson.id.to_string()),
                        error.to_string(),
                    ),
                    Ok(selector) => {
                        if let Ok(tree) = tutor_latex::parse(latex) {
                            match selector.resolve(&tree).and_then(|node_id| {
                                tree.node(node_id)
                                    .and_then(|node| node.original_fragment(&tree))
                                    .map(str::to_owned)
                                    .ok_or_else(|| {
                                        tutor_latex::SelectorError::NoMatch(
                                            missing_selector.clone(),
                                        )
                                    })
                            }) {
                                Ok(fragment) if fragment == *expected_fragment => {}
                                Ok(fragment) => issue(
                                    report,
                                    "tutorial.fragment_mismatch",
                                    Some(lesson.id.to_string()),
                                    format!(
                                        "selector resolves to `{fragment}`, not expected `{expected_fragment}`"
                                    ),
                                ),
                                Err(error) => issue(
                                    report,
                                    "tutorial.node_selector",
                                    Some(lesson.id.to_string()),
                                    error.to_string(),
                                ),
                            }
                        }
                    }
                }
            }
            TutorialStep::ProduceWithHover { exercise_id }
            | TutorialStep::ProduceWithoutHover { exercise_id } => {
                validate_tutorial_exercise(catalog, lesson, exercise_id, report);
            }
            TutorialStep::Mix { exercise_ids } => {
                if exercise_ids.is_empty() {
                    issue(
                        report,
                        "tutorial.empty_mix",
                        Some(lesson.id.to_string()),
                        "mix steps need at least one exercise",
                    );
                }
                for exercise_id in exercise_ids {
                    validate_tutorial_exercise(catalog, lesson, exercise_id, report);
                }
            }
            TutorialStep::ReviewLater { skill_ids } => {
                for skill_id in skill_ids {
                    if catalog.skill(skill_id).is_none() {
                        issue(
                            report,
                            "tutorial.unknown_skill",
                            Some(lesson.id.to_string()),
                            format!("unknown skill `{skill_id}`"),
                        );
                    }
                }
            }
        }
    }
}

fn validate_tutorial_formula(
    lesson: &crate::Lesson,
    source: &str,
    formula_validator: &impl FormulaValidator,
    report: &mut ValidationReport,
) {
    if let Err(message) = formula_validator.validate_formula(source) {
        issue(
            report,
            "tutorial.formula",
            Some(lesson.id.to_string()),
            message,
        );
    }
}

fn validate_tutorial_exercise(
    catalog: &ContentCatalog,
    lesson: &crate::Lesson,
    exercise_id: &ExerciseId,
    report: &mut ValidationReport,
) {
    if catalog.exercise(exercise_id).is_none() {
        issue(
            report,
            "tutorial.unknown_exercise",
            Some(lesson.id.to_string()),
            format!("unknown exercise `{exercise_id}`"),
        );
    }
}

fn duplicate_ids(catalog: &ContentCatalog, report: &mut ValidationReport) {
    duplicate(
        catalog.skills.iter().map(|item| item.id.to_string()),
        "skill.duplicate",
        report,
    );
    duplicate(
        catalog.lessons.iter().map(|item| item.id.to_string()),
        "lesson.duplicate",
        report,
    );
    duplicate(
        catalog.exercises().map(|item| item.id.to_string()),
        "exercise.duplicate",
        report,
    );
    duplicate(
        catalog.challenges.iter().map(|item| item.id.to_string()),
        "challenge.duplicate",
        report,
    );
    duplicate(
        catalog.capabilities.iter().map(|item| item.id.clone()),
        "capability.duplicate",
        report,
    );
}

fn duplicate(
    values: impl Iterator<Item = String>,
    code: &'static str,
    report: &mut ValidationReport,
) {
    let mut seen = BTreeSet::new();
    for value in values {
        if !seen.insert(value.clone()) {
            issue(report, code, Some(value), "duplicate stable ID");
        }
    }
}

fn skill_graph(catalog: &ContentCatalog, report: &mut ValidationReport) {
    let graph: BTreeMap<_, _> = catalog
        .skills
        .iter()
        .map(|skill| (skill.id.clone(), skill.prerequisites.clone()))
        .collect();
    for (skill, prerequisites) in &graph {
        for prerequisite in prerequisites {
            if !graph.contains_key(prerequisite) {
                issue(
                    report,
                    "skill.unknown_prerequisite",
                    Some(skill.to_string()),
                    format!("unknown prerequisite `{prerequisite}`"),
                );
            }
        }
    }

    let mut permanent = BTreeSet::new();
    for skill in graph.keys() {
        let mut visiting = Vec::new();
        if let Some(cycle) = visit(skill, &graph, &mut visiting, &mut permanent) {
            issue(
                report,
                "skill.cycle",
                Some(skill.to_string()),
                format!(
                    "prerequisite cycle: {}",
                    cycle
                        .iter()
                        .map(SkillId::as_str)
                        .collect::<Vec<_>>()
                        .join(" -> ")
                ),
            );
            break;
        }
    }
}

fn visit(
    skill: &SkillId,
    graph: &BTreeMap<SkillId, Vec<SkillId>>,
    visiting: &mut Vec<SkillId>,
    permanent: &mut BTreeSet<SkillId>,
) -> Option<Vec<SkillId>> {
    if permanent.contains(skill) {
        return None;
    }
    if let Some(index) = visiting.iter().position(|candidate| candidate == skill) {
        let mut cycle = visiting[index..].to_vec();
        cycle.push(skill.clone());
        return Some(cycle);
    }
    visiting.push(skill.clone());
    if let Some(prerequisites) = graph.get(skill) {
        for prerequisite in prerequisites {
            if let Some(cycle) = visit(prerequisite, graph, visiting, permanent) {
                return Some(cycle);
            }
        }
    }
    visiting.pop();
    permanent.insert(skill.clone());
    None
}

fn issue(
    report: &mut ValidationReport,
    code: &'static str,
    content_id: Option<String>,
    message: impl Into<String>,
) {
    report.issues.push(ValidationIssue {
        code,
        content_id,
        path: None,
        message: message.into(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exercise_mut<'a>(catalog: &'a mut ContentCatalog, id: &str) -> &'a mut Exercise {
        catalog
            .lessons
            .iter_mut()
            .flat_map(|lesson| lesson.exercises.iter_mut())
            .find(|exercise| exercise.id.as_str() == id)
            .expect("generated exercise")
    }

    fn issue_codes(catalog: &ContentCatalog) -> BTreeSet<&'static str> {
        catalog
            .validate(&ScanFormulaValidator)
            .expect_err("mutated catalog must fail")
            .issues
            .into_iter()
            .map(|issue| issue.code)
            .collect()
    }

    #[test]
    fn generated_source_objectives_have_observable_contracts() {
        let catalog = ContentCatalog::built_in().expect("built-in catalog");
        let source_skills = catalog
            .skills()
            .iter()
            .filter(|skill| skill.evidence == SkillEvidence::SourceObjective)
            .map(|skill| skill.id.clone())
            .collect::<BTreeSet<_>>();
        assert_eq!(source_skills.len(), 8);

        let mut visual = 0;
        let mut syntax = 0;
        let mut exact = 0;
        for exercise in catalog.exercises() {
            let credits_source_skill = exercise
                .skills
                .iter()
                .any(|skill| source_skills.contains(skill));
            match &exercise.prompt_contract {
                ExerciseContract::VisualReconstruction => {
                    visual += 1;
                    assert!(
                        !credits_source_skill,
                        "{} hides source evidence",
                        exercise.id
                    );
                }
                ExerciseContract::SyntaxObjective { requirements, .. } => {
                    syntax += 1;
                    assert!(credits_source_skill);
                    assert!(!requirements.is_empty());
                }
                ExerciseContract::ExactSource { .. } => {
                    exact += 1;
                    assert!(credits_source_skill);
                    assert_eq!(
                        exercise.strictness_override,
                        Some(ExerciseStrictness::ExactSource)
                    );
                }
            }
        }
        assert_eq!((visual, syntax, exact), (588, 160, 8));
    }

    #[test]
    fn naked_visual_prompt_cannot_credit_source_evidence() {
        let mut catalog = ContentCatalog::built_in().expect("built-in catalog");
        exercise_mut(&mut catalog, "foundation.grouping.001").prompt_contract =
            ExerciseContract::VisualReconstruction;
        assert!(
            issue_codes(&catalog).contains("exercise.unobservable_skill"),
            "visual reconstruction must not hide a source-level objective"
        );
    }

    #[test]
    fn accepted_alternatives_must_meet_source_objective() {
        let mut catalog = ContentCatalog::built_in().expect("built-in catalog");
        exercise_mut(&mut catalog, "foundation.grouping.001")
            .accepted_alternatives
            .push("x+z".to_owned());
        assert!(issue_codes(&catalog).contains("exercise.invalid_alternative"));
    }

    #[test]
    fn command_requirements_cannot_use_a_broad_unanchored_selector() {
        let mut catalog = ContentCatalog::built_in().expect("built-in catalog");
        let exercise = exercise_mut(&mut catalog, "intermediate.text-spacing.001");
        let ExerciseContract::SyntaxObjective { requirements, .. } = &mut exercise.prompt_contract
        else {
            panic!("spacing exercise must carry a syntax objective");
        };
        let SourceRequirement::Command { selector, .. } = &mut requirements[0] else {
            panic!("spacing objective must require a command");
        };
        *selector = tutor_latex::NodeSelector::new("path:").expect("root selector");

        assert!(
            issue_codes(&catalog).contains("exercise.requirement_selector_kind"),
            "catalog validation must reject a root scope that lets a command move anywhere"
        );
    }

    #[test]
    fn exact_source_is_excluded_from_scored_pool_modes() {
        let mut catalog = ContentCatalog::built_in().expect("built-in catalog");
        exercise_mut(&mut catalog, "foundation.grouping.014")
            .allowed_modes
            .push(ContentMode::Challenge);
        assert!(issue_codes(&catalog).contains("exercise.exact_source_mode"));
    }

    #[test]
    fn exact_strictness_requires_an_exact_source_prompt() {
        let mut catalog = ContentCatalog::built_in().expect("built-in catalog");
        exercise_mut(&mut catalog, "foundation.grouping.001").strictness_override =
            Some(ExerciseStrictness::ExactSource);
        assert!(issue_codes(&catalog).contains("exercise.contract_strictness"));
    }
}
