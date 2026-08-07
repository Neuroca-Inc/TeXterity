use std::time::{SystemTime, UNIX_EPOCH};

use egui::{Align, Layout, Stroke, Ui};
use tutor_content::{Lesson, TutorialStep};
use tutor_core::{AppRoute, EndlessVariant, LessonId, Mode, TimestampMillis};

use crate::TutorApp;
use crate::planner::lesson_unlocked;
use crate::screens::page_title;
use crate::widgets::{primary_button, status_pill};

pub(crate) fn home(app: &mut TutorApp, ui: &mut Ui) {
    ui.set_max_width(940.0);
    ui.add_space(20.0);
    ui.label(
        egui::RichText::new("YOUR LATEX WORKBENCH")
            .size(13.0)
            .strong()
            .color(app.tokens.accent),
    );
    ui.heading("Build fluency one structure at a time.");
    ui.label(
        egui::RichText::new(
            "Learn the source behind mathematical notation, then practice until it becomes automatic.",
        )
        .size(17.0)
        .color(app.tokens.muted_text),
    );
    ui.add_space(24.0);

    ui.horizontal_wrapped(|ui| {
        if primary_button(ui, "Choose a lesson", 176.0, true, app.tokens).clicked() {
            app.navigate(AppRoute::Curriculum);
        }
        if let Some(lesson_id) = latest_lesson(app) {
            let completed = app
                .runtime
                .lessons()
                .get(&lesson_id)
                .is_some_and(|progress| progress.completed);
            let label = if completed {
                "Continue practice"
            } else {
                "Continue tutorial"
            };
            if ui
                .add_sized([176.0, 44.0], egui::Button::new(label))
                .clicked()
            {
                let mode = if completed {
                    Mode::Learning
                } else {
                    Mode::Tutorial
                };
                let result = app.runtime.start_lesson(lesson_id, mode);
                app.report(result);
            }
        }
    });

    ui.add_space(36.0);
    let summary = app.runtime.summary();
    let due = app
        .runtime
        .skills()
        .values()
        .filter(|progress| progress.is_due(now()))
        .count();
    egui::Frame::new()
        .fill(app.tokens.panel)
        .stroke(Stroke::new(1.0, app.tokens.border))
        .corner_radius(5.0)
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.columns(4, |columns| {
                summary_metric(&mut columns[0], "Attempts", summary.attempts);
                summary_metric(
                    &mut columns[1],
                    "Lessons complete",
                    summary.completed_lessons,
                );
                summary_metric(&mut columns[2], "Skills tracked", summary.tracked_skills);
                summary_metric(&mut columns[3], "Reviews due", due);
            });
        });

    ui.add_space(28.0);
    ui.heading("Practice independently");
    ui.label(
        egui::RichText::new(
            "Use a focused session when you want practice without stepping through a lesson.",
        )
        .color(app.tokens.muted_text),
    );
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        secondary_action(app, ui, "Challenge", Mode::Challenge);
        secondary_action(app, ui, "Endless", Mode::Endless);
        secondary_action(app, ui, "Focus", Mode::FocusPractice);
    });
}

pub(crate) fn mode_select(app: &mut TutorApp, ui: &mut Ui) {
    page_title(
        ui,
        "Practice",
        "Choose a focused format. Structural grading and mastery evidence stay the same in every mode.",
    );

    section_label(app, ui, "CHALLENGE");
    ui.heading("Timed challenge sets");
    let challenges = app.runtime.catalog().challenges().to_vec();
    if challenges.is_empty() {
        quiet_panel(app.tokens, ui, |ui| {
            ui.label("No challenge sets are available in this content pack.");
        });
    }
    for challenge in challenges {
        quiet_panel(app.tokens, ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.strong(&challenge.title);
                    ui.label(
                        egui::RichText::new(&challenge.description).color(app.tokens.muted_text),
                    );
                    ui.label(format!("{} prompts", challenge.exercise_ids.len()));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Start challenge").clicked() {
                        let result = app.runtime.start_challenge(challenge.id);
                        app.report(result);
                    }
                });
            });
        });
        ui.add_space(8.0);
    }

    ui.add_space(24.0);
    section_label(app, ui, "ENDLESS");
    ui.heading("Adaptive mixed practice");
    quiet_panel(app.tokens, ui, |ui| {
        ui.label(
            egui::RichText::new(
                "Practice keeps recorded hints available. Clean removes source-revealing assistance.",
            )
            .color(app.tokens.muted_text),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Start practice").clicked() {
                let result = app.runtime.start_endless_default(EndlessVariant::Practice);
                app.report(result);
            }
            if ui.button("Start clean").clicked() {
                let result = app.runtime.start_endless_default(EndlessVariant::Clean);
                app.report(result);
            }
        });
        ui.separator();
        ui.strong("Curated pools");
        let pools = app.runtime.catalog().pools().to_vec();
        for pool in pools {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(&pool.title);
                    ui.label(
                        egui::RichText::new(&pool.description)
                            .size(14.0)
                            .color(app.tokens.muted_text),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Clean").clicked() {
                        let result = app
                            .runtime
                            .start_endless_pool_default(EndlessVariant::Clean, &pool.id);
                        app.report(result);
                    }
                    if ui.small_button("Practice").clicked() {
                        let result = app
                            .runtime
                            .start_endless_pool_default(EndlessVariant::Practice, &pool.id);
                        app.report(result);
                    }
                });
            });
        }
    });

    ui.add_space(24.0);
    section_label(app, ui, "FOCUS");
    ui.heading("Targeted review");
    quiet_panel(app.tokens, ui, |ui| {
        let copy = if app.runtime.skills().is_empty() {
            "Start with a short, balanced set. As you practice, Focus will adapt to weak and overdue skills."
        } else {
            "Build a short set from the skills that are weakest or due for review."
        };
        ui.label(egui::RichText::new(copy).color(app.tokens.muted_text));
        if ui.button("Start focus session").clicked() {
            let result = app.runtime.start_focus();
            app.report(result);
        }
    });
}

pub(crate) fn curriculum(app: &mut TutorApp, ui: &mut Ui) {
    page_title(
        ui,
        "Choose a lesson",
        "Start a guided tutorial or move directly into practice. Future tracks show the exact skills required to unlock them.",
    );
    let tracks = lessons_by_track(app.runtime.catalog().lessons());
    for (track_index, (track, lessons)) in tracks.into_iter().enumerate() {
        let unlocked_count = lessons
            .iter()
            .filter(|lesson| lesson_unlocked(app.runtime.catalog(), lesson, app.runtime.skills()))
            .count();
        let completed_count = lessons
            .iter()
            .filter(|lesson| {
                app.runtime
                    .lessons()
                    .get(&lesson.id)
                    .is_some_and(|progress| progress.completed)
            })
            .count();
        let fully_locked = unlocked_count == 0;
        let default_open = track_index == 0 || !fully_locked;
        egui::CollapsingHeader::new(format!(
            "{}    {} of {} complete",
            track_title(&track),
            completed_count,
            lessons.len()
        ))
        .id_salt(("curriculum-track", &track))
        .default_open(default_open)
        .show(ui, |ui| {
            let (available, locked): (Vec<_>, Vec<_>) = lessons.iter().partition(|lesson| {
                lesson_unlocked(app.runtime.catalog(), lesson, app.runtime.skills())
            });
            for lesson in available {
                lesson_row(app, ui, lesson);
                ui.add_space(8.0);
            }
            if !locked.is_empty() {
                egui::CollapsingHeader::new(format!("Future lessons ({})", locked.len()))
                    .id_salt(("future-lessons", &track))
                    .default_open(false)
                    .show(ui, |ui| {
                        for lesson in locked {
                            lesson_row(app, ui, lesson);
                            ui.add_space(8.0);
                        }
                    });
            }
        });
        ui.add_space(12.0);
    }
}

fn lessons_by_track(lessons: &[Lesson]) -> Vec<(String, Vec<Lesson>)> {
    let mut tracks: Vec<(String, Vec<Lesson>)> = Vec::new();
    for lesson in lessons {
        if let Some((_, track_lessons)) =
            tracks.iter_mut().find(|(track, _)| track == &lesson.track)
        {
            track_lessons.push(lesson.clone());
        } else {
            tracks.push((lesson.track.clone(), vec![lesson.clone()]));
        }
    }
    tracks
}

pub(crate) fn lesson_overview(app: &mut TutorApp, ui: &mut Ui, lesson_id: &LessonId) {
    let Some(lesson) = app.runtime.catalog().lesson(lesson_id).cloned() else {
        page_title(
            ui,
            "Lesson unavailable",
            "The content item could not be resolved.",
        );
        return;
    };
    page_title(ui, &lesson.title, &lesson.description);
    ui.horizontal_wrapped(|ui| {
        status_pill(ui, &track_title(&lesson.track), app.tokens.accent);
        ui.label(format!("{} practice prompts", lesson.exercises.len()));
        ui.label(format!(
            "Mastery target {:.0}%",
            lesson.mastery_threshold * 100.0
        ));
    });
    ui.add_space(18.0);
    if !lesson.prerequisites.is_empty() {
        ui.strong("Prerequisites");
        ui.label(prerequisite_names(app, &lesson));
    }
    ui.heading("What this lesson covers");
    for step in &lesson.tutorial_steps {
        ui.label(step_summary(step));
    }
    ui.add_space(20.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Start Tutorial").clicked() {
            let result = app.runtime.start_lesson(lesson.id.clone(), Mode::Tutorial);
            app.report(result);
        }
        if ui.button("Practice").clicked() {
            let result = app.runtime.start_lesson(lesson.id.clone(), Mode::Learning);
            app.report(result);
        }
        if let Some(challenge) = lesson.challenge_id
            && ui.button("Linked challenge").clicked()
        {
            let result = app.runtime.start_challenge(challenge);
            app.report(result);
        }
        if ui.button("Back to lessons").clicked() {
            app.navigate(AppRoute::Curriculum);
        }
    });
}

fn lesson_row(app: &mut TutorApp, ui: &mut Ui, lesson: &Lesson) {
    let unlocked = lesson_unlocked(app.runtime.catalog(), lesson, app.runtime.skills());
    let progress = app.runtime.lessons().get(&lesson.id).cloned();
    quiet_panel(app.tokens, ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.strong(&lesson.title);
                ui.label(
                    egui::RichText::new(&lesson.description)
                        .size(14.0)
                        .color(app.tokens.muted_text),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if unlocked {
                    if ui.button("Practice").clicked() {
                        let result = app.runtime.start_lesson(lesson.id.clone(), Mode::Learning);
                        app.report(result);
                    }
                    if primary_button(ui, "Start Tutorial", 120.0, true, app.tokens).clicked() {
                        let result = app.runtime.start_lesson(lesson.id.clone(), Mode::Tutorial);
                        app.report(result);
                    }
                } else {
                    status_pill(ui, "Locked", app.tokens.muted_text);
                }
            });
        });
        ui.add_space(4.0);
        let status = match &progress {
            Some(item) if item.completed => "Complete".to_owned(),
            Some(item) if item.completed_steps > 0 => format!(
                "In progress: {} of {} tutorial steps",
                item.completed_steps, item.total_steps
            ),
            _ if unlocked => "Ready to begin".to_owned(),
            _ => format!("Requires {}", prerequisite_names(app, lesson)),
        };
        ui.label(egui::RichText::new(status).size(13.0).color(if unlocked {
            app.tokens.text
        } else {
            app.tokens.muted_text
        }));
        egui::CollapsingHeader::new("Lesson details")
            .id_salt(("lesson-details", lesson.id.as_str()))
            .show(ui, |ui| {
                ui.label(format!(
                    "{} prompts, {:.0}% mastery target",
                    lesson.exercises.len(),
                    lesson.mastery_threshold * 100.0
                ));
                for step in &lesson.tutorial_steps {
                    ui.label(step_summary(step));
                }
                if ui.small_button("Open full lesson overview").clicked() {
                    let result = app.runtime.open_lesson(lesson.id.clone());
                    app.report(result);
                }
            });
    });
}

fn prerequisite_names(app: &TutorApp, lesson: &Lesson) -> String {
    lesson
        .prerequisites
        .iter()
        .map(|skill_id| {
            app.runtime
                .catalog()
                .skill(skill_id)
                .map_or_else(|| skill_id.to_string(), |skill| skill.title.clone())
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn quiet_panel(tokens: crate::theme::ThemeTokens, ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(tokens.panel)
        .stroke(Stroke::new(1.0, tokens.border))
        .corner_radius(5.0)
        .inner_margin(egui::Margin::same(16))
        .show(ui, content);
}

fn section_label(app: &TutorApp, ui: &mut Ui, label: &str) {
    ui.label(
        egui::RichText::new(label)
            .size(13.0)
            .strong()
            .color(app.tokens.accent),
    );
}

fn secondary_action(app: &mut TutorApp, ui: &mut Ui, label: &str, mode: Mode) {
    if ui
        .add_sized([148.0, 38.0], egui::Button::new(label))
        .clicked()
    {
        if mode == Mode::Endless {
            app.navigate(AppRoute::ModeSelect);
        } else {
            let result = app.runtime.choose_mode(mode);
            app.report(result);
        }
    }
}

fn summary_metric(ui: &mut Ui, label: &str, value: impl std::fmt::Display) {
    ui.label(egui::RichText::new(value.to_string()).size(24.0).strong());
    ui.label(
        egui::RichText::new(label)
            .size(13.0)
            .color(ui.visuals().weak_text_color()),
    );
}

fn latest_lesson(app: &TutorApp) -> Option<LessonId> {
    app.runtime
        .lessons()
        .values()
        .max_by_key(|progress| progress.last_practiced_at)
        .map(|progress| progress.lesson_id.clone())
}

fn step_summary(step: &TutorialStep) -> String {
    match step {
        TutorialStep::Explain { command, text } => format!("{command}: {text}"),
        TutorialStep::Demonstrate { latex, text } => format!("Example {latex}: {text}"),
        TutorialStep::CompleteFragment {
            expected_fragment, ..
        } => format!("Restore the source fragment {expected_fragment}"),
        TutorialStep::ProduceWithHover { .. } => {
            "Produce a complete expression with local inspection available.".to_owned()
        }
        TutorialStep::ProduceWithoutHover { .. } => {
            "Produce a related expression without local inspection.".to_owned()
        }
        TutorialStep::Mix { exercise_ids } => {
            format!("Mix {} related expressions.", exercise_ids.len())
        }
        TutorialStep::ReviewLater { skill_ids } => {
            format!("Schedule review for {} related skills.", skill_ids.len())
        }
    }
}

pub(crate) fn track_title(track: &str) -> String {
    track
        .split(['_', '-'])
        .map(|part| {
            let mut characters = part.chars();
            characters.next().map_or_else(String::new, |first| {
                first.to_uppercase().collect::<String>() + characters.as_str()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn now() -> TimestampMillis {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis());
    TimestampMillis::new(i64::try_from(millis).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use tutor_content::ContentCatalog;

    use super::*;

    #[test]
    fn first_run_curriculum_leads_with_available_foundation_lesson() {
        let catalog = ContentCatalog::built_in().expect("built-in catalog");
        let tracks = lessons_by_track(catalog.lessons());

        assert_eq!(
            tracks
                .iter()
                .map(|(track, _)| track.as_str())
                .collect::<Vec<_>>(),
            [
                "foundation",
                "intermediate",
                "advanced-math",
                "advanced-physics"
            ]
        );
        let first_lesson = tracks
            .first()
            .and_then(|(_, lessons)| lessons.first())
            .expect("first curriculum lesson");
        assert_eq!(first_lesson.id.as_str(), "foundation.grouping");
        assert!(lesson_unlocked(&catalog, first_lesson, &BTreeMap::new()));
    }
}
