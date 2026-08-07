//! Local curriculum loading, native validation, and release quantities.

use std::path::Path;

use anyhow::{Context, Result};
use tutor_content::{ContentCatalog, RenderSurface, TutorialStep};
use tutor_renderer_ratex::MathStyle;

use crate::native::NativeFormulaValidator;

/// Counts governed by the v1 content contract.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ContentCounts {
    pub lessons: usize,
    pub exercises: usize,
    pub references: usize,
    pub challenges: usize,
    pub endless_pools: usize,
}

impl ContentCounts {
    pub fn describe(self) -> String {
        format!(
            "{} lessons, {} exercises, {} reference entries, {} challenges, {} endless pools",
            self.lessons, self.exercises, self.references, self.challenges, self.endless_pools
        )
    }

    pub fn enforce_release(self) -> Result<()> {
        let requirements = [
            ("lessons", self.lessons, 36),
            ("exercises", self.exercises, 750),
            ("reference entries", self.references, 250),
            ("timed challenges", self.challenges, 20),
            ("endless pools", self.endless_pools, 6),
        ];
        let failures = requirements
            .into_iter()
            .filter(|(_, actual, minimum)| actual < minimum)
            .map(|(name, actual, minimum)| format!("{name}: found {actual}, require {minimum}"))
            .collect::<Vec<_>>();
        if failures.is_empty() {
            Ok(())
        } else {
            anyhow::bail!(
                "release content quantities are incomplete:\n{}",
                failures.join("\n")
            )
        }
    }
}

/// Successful content validation statistics.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ContentReport {
    pub counts: ContentCounts,
    pub formulas_rendered: usize,
}

/// Loads all TOML through the production content loader and validates every
/// authored formula through tutor LaTeX and the native RaTeX adapter.
pub fn validate(_workspace_root: &Path, release: bool) -> Result<ContentReport> {
    let catalog = ContentCatalog::built_in().context("load embedded generated content catalog")?;
    let native = NativeFormulaValidator::default();
    if let Err(report) = catalog.validate(&native) {
        let issues = report
            .issues
            .iter()
            .map(|issue| {
                format!(
                    "{}{}: {}",
                    issue.code,
                    issue
                        .content_id
                        .as_deref()
                        .map_or(String::new(), |id| format!(" [{id}]")),
                    issue.message
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        anyhow::bail!(
            "content validation found {} issue(s):\n{issues}",
            report.len()
        );
    }

    let mut formulas_rendered = 0;
    for lesson in catalog.lessons() {
        for step in &lesson.tutorial_steps {
            match step {
                TutorialStep::Demonstrate { latex, .. }
                | TutorialStep::CompleteFragment { latex, .. } => {
                    native
                        .render(latex, Some("math.default"), MathStyle::Display)
                        .map_err(anyhow::Error::msg)
                        .with_context(|| {
                            format!("render tutorial formula in lesson {}", lesson.id)
                        })?;
                    formulas_rendered += 1;
                }
                TutorialStep::Explain { .. }
                | TutorialStep::ProduceWithHover { .. }
                | TutorialStep::ProduceWithoutHover { .. }
                | TutorialStep::Mix { .. }
                | TutorialStep::ReviewLater { .. } => {}
            }
        }
        for exercise in &lesson.exercises {
            let style = math_style(exercise.render_surface).with_context(|| {
                format!("exercise {} uses a non-native render surface", exercise.id)
            })?;
            for (kind, source) in std::iter::once(("canonical", &exercise.canonical_latex)).chain(
                exercise
                    .accepted_alternatives
                    .iter()
                    .map(|source| ("accepted alternative", source)),
            ) {
                native
                    .render(source, Some(&exercise.notation_profile), style)
                    .map_err(anyhow::Error::msg)
                    .with_context(|| format!("render {kind} for exercise {}", exercise.id))?;
                formulas_rendered += 1;
            }
        }
    }
    for command in catalog.commands() {
        for example in &command.examples {
            native
                .render(
                    &example.source,
                    command.macro_profile.as_deref().or(Some("math.default")),
                    MathStyle::Display,
                )
                .map_err(anyhow::Error::msg)
                .with_context(|| format!("render reference example for `{}`", command.canonical))?;
            formulas_rendered += 1;
        }
    }

    let (lessons, exercises, references, challenges, endless_pools) = catalog.counts();
    let counts = ContentCounts {
        lessons,
        exercises,
        references,
        challenges,
        endless_pools,
    };
    if release {
        counts.enforce_release()?;
    }
    Ok(ContentReport {
        counts,
        formulas_rendered,
    })
}

fn math_style(surface: RenderSurface) -> Result<MathStyle> {
    match surface {
        RenderSurface::MathInline => Ok(MathStyle::Text),
        RenderSurface::MathDisplay | RenderSurface::MathMultiline => Ok(MathStyle::Display),
        RenderSurface::DocumentPreview => {
            anyhow::bail!("document preview is Tectonic-validation-only, not native math")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_counts_name_every_shortfall() {
        let error = ContentCounts {
            lessons: 35,
            exercises: 749,
            references: 249,
            challenges: 19,
            endless_pools: 5,
        }
        .enforce_release()
        .expect_err("all quantities are short");
        let message = error.to_string();
        for quantity in [
            "lessons",
            "exercises",
            "reference entries",
            "timed challenges",
            "endless pools",
        ] {
            assert!(message.contains(quantity));
        }
    }

    #[test]
    fn embedded_catalog_meets_authored_release_quantities() {
        let catalog = ContentCatalog::built_in().expect("generated catalog loads");
        let (lessons, exercises, references, challenges, endless_pools) = catalog.counts();
        let counts = ContentCounts {
            lessons,
            exercises,
            references,
            challenges,
            endless_pools,
        };
        assert_eq!(counts.lessons, 36);
        assert_eq!(counts.exercises, 756);
        counts
            .enforce_release()
            .expect("authored minima are present");
    }
}
