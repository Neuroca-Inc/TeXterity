use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use egui::{Stroke, Ui};
use tutor_content::{Lesson, TutorialStep};
use tutor_core::{AppRoute, EndlessVariant, LessonId, Mode, TimestampMillis};

use crate::TutorApp;
use crate::planner::{lesson_unlocked, mode_name};
use crate::screens::page_title;
use crate::widgets::status_pill;

pub(crate) fn home(app: &mut TutorApp, ui: &mut Ui) {
    page_title(
        ui,
        "Learn the structure behind the source",
        "A private, offline LaTeX typing game with native mathematical rendering.",
    );
    let summary = app.runtime.summary();
    let due = app
        .runtime
        .skills()
        .values()
        .filter(|progress| progress.is_due(now()))
        .count();
    ui.columns(4, |columns| {
        summary_card(&mut columns[0], "Attempts", summary.attempts.to_string());
        summary_card(
            &mut columns[1],
            "Lessons complete",
            summary.completed_lessons.to_string(),
        );
        summary_card(
            &mut columns[2],
            "Skills tracked",
            summary.tracked_skills.to_string(),
        );
        summary_card(&mut columns[3], "Reviews due", due.to_string());
    });
    ui.add_space(18.0);

    if let Some(lesson_id) = latest_lesson(app) {
        ui.horizontal(|ui| {
            ui.strong("Continue where you left off");
            if ui.button("Open last lesson").clicked() {
                let result = app.runtime.open_lesson(lesson_id);
                app.report(result);
            }
        });
        ui.add_space(12.0);
    }

    ui.heading("Choose a way to practice");
    egui::Grid::new("home-mode-grid")
        .num_columns(2)
        .spacing([14.0, 14.0])
        .show(ui, |ui| {
            mode_card(
                app,
                ui,
                Mode::Tutorial,
                "Guided",
                "Learn one construct at a time with demonstrations and fill-answer support.",
            );
            mode_card(
                app,
                ui,
                Mode::Learning,
                "Recall",
                "Produce source from rendered formulas with exact local and whole guides.",
            );
            ui.end_row();
            mode_card(
                app,
                ui,
                Mode::Challenge,
                "Timed",
                "Run a fixed sequence and establish clean, unassisted records.",
            );
            mode_card(
                app,
                ui,
                Mode::Endless,
                "Adaptive",
                "Keep practicing with deterministic weighted selection and anti-repeats.",
            );
            ui.end_row();
            mode_card(
                app,
                ui,
                Mode::FocusPractice,
                "Repair",
                "Use a short set selected from weak or overdue skills.",
            );
        });
}

pub(crate) fn mode_select(app: &mut TutorApp, ui: &mut Ui) {
    page_title(
        ui,
        "Practice modes",
        "Each mode changes assistance, pacing, selection, and scoring—not the structural grader.",
    );
    for (mode, title, description) in [
        (
            Mode::Tutorial,
            "Tutorial",
            "First exposure, demonstrations, no score pressure, and explicit Fill Answer.",
        ),
        (
            Mode::Learning,
            "Learning",
            "Repeat until correct with hover syntax, diagnostics, and a whole-expression guide.",
        ),
        (
            Mode::Challenge,
            "Challenge",
            "Curated sequence with score, elapsed time, accuracy, and clean records.",
        ),
        (
            Mode::Endless,
            "Endless",
            "Adaptive mixed practice until you stop or reach the configured error limit.",
        ),
        (
            Mode::FocusPractice,
            "Focus Practice",
            "Five to fifteen prompts selected from the weakest or most overdue skills.",
        ),
    ] {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.heading(title);
                    ui.label(description);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if mode == Mode::Endless {
                        if ui.button("Start clean").clicked() {
                            let result = app
                                .runtime
                                .start_endless_default(EndlessVariant::Clean);
                            app.report(result);
                        }
                        if ui.button("Start practice").clicked() {
                            let result = app
                                .runtime
                                .start_endless_default(EndlessVariant::Practice);
                            app.report(result);
                        }
                    } else if mode != Mode::Challenge
                        && ui.button(format!("Start {title}")).clicked()
                    {
                        let result = app.runtime.choose_mode(mode);
                        app.report(result);
                    }
                });
            });
            if mode == Mode::Endless {
                ui.small("Practice includes recorded hints. Clean disables all syntax-revealing assistance.");
                ui.strong("Curated pools");
                let pools = app.runtime.catalog().pools().to_vec();
                for pool in pools {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} — {}", pool.title, pool.description));
                        if ui.small_button("Practice").clicked() {
                            let result = app.runtime.start_endless_pool_default(
                                EndlessVariant::Practice,
                                &pool.id,
                            );
                            app.report(result);
                        }
                        if ui.small_button("Clean").clicked() {
                            let result = app.runtime.start_endless_pool_default(
                                EndlessVariant::Clean,
                                &pool.id,
                            );
                            app.report(result);
                        }
                    });
                }
            }
        });
        ui.add_space(10.0);
    }

    ui.heading("Timed challenges");
    let challenges = app.runtime.catalog().challenges().to_vec();
    if challenges.is_empty() {
        ui.label("No challenge assets are available in this content pack.");
    }
    for challenge in challenges {
        ui.horizontal_wrapped(|ui| {
            ui.strong(&challenge.title);
            ui.label(&challenge.description);
            ui.label(format!("{} prompts", challenge.exercise_ids.len()));
            if ui.button("Start challenge").clicked() {
                let result = app.runtime.start_challenge(challenge.id);
                app.report(result);
            }
        });
    }
}

pub(crate) fn curriculum(app: &mut TutorApp, ui: &mut Ui) {
    page_title(
        ui,
        "Curriculum",
        "Lessons are grouped by track. Every locked lesson names the prerequisite that opens it.",
    );
    let mut tracks: BTreeMap<String, Vec<Lesson>> = BTreeMap::new();
    for lesson in app.runtime.catalog().lessons() {
        tracks
            .entry(lesson.track.clone())
            .or_default()
            .push(lesson.clone());
    }
    for (track, lessons) in tracks {
        ui.heading(track_title(&track));
        for lesson in lessons {
            lesson_row(app, ui, &lesson);
            ui.add_space(8.0);
        }
        ui.add_space(12.0);
    }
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
    ui.add_space(14.0);
    if !lesson.prerequisites.is_empty() {
        ui.strong("Prerequisites");
        ui.label(
            lesson
                .prerequisites
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" · "),
        );
    }
    ui.heading("Guided sequence");
    for (index, step) in lesson.tutorial_steps.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            status_pill(ui, &(index + 1).to_string(), app.tokens.accent);
            ui.label(step_summary(step));
        });
    }
    ui.add_space(16.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Start Tutorial").clicked() {
            let result = app.runtime.start_lesson(lesson.id.clone(), Mode::Tutorial);
            app.report(result);
        }
        if ui.button("Start Learning").clicked() {
            let result = app.runtime.start_lesson(lesson.id.clone(), Mode::Learning);
            app.report(result);
        }
        if let Some(challenge) = lesson.challenge_id
            && ui.button("Start linked challenge").clicked()
        {
            let result = app.runtime.start_challenge(challenge);
            app.report(result);
        }
        if ui.button("Back to curriculum").clicked() {
            app.navigate(AppRoute::Curriculum);
        }
    });
}

fn mode_card(app: &mut TutorApp, ui: &mut Ui, mode: Mode, label: &str, description: &str) {
    egui::Frame::new()
        .fill(app.tokens.panel)
        .stroke(Stroke::new(1.0, app.tokens.border))
        .corner_radius(10.0)
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_min_width(360.0);
            ui.horizontal(|ui| {
                ui.heading(mode_name(mode));
                status_pill(ui, label, app.tokens.accent);
            });
            ui.label(description);
            if ui.button("Open").clicked() {
                let result = app.runtime.choose_mode(mode);
                app.report(result);
            }
        });
}

fn lesson_row(app: &mut TutorApp, ui: &mut Ui, lesson: &Lesson) {
    let unlocked = lesson_unlocked(app.runtime.catalog(), lesson, app.runtime.skills());
    let progress = app.runtime.lessons().get(&lesson.id).cloned();
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.strong(&lesson.title);
                ui.label(&lesson.description);
                if !unlocked {
                    ui.label(format!(
                        "Locked — requires {}",
                        lesson
                            .prerequisites
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(unlocked, egui::Button::new("Open lesson"))
                    .clicked()
                {
                    let result = app.runtime.open_lesson(lesson.id.clone());
                    app.report(result);
                }
                let (text, color) = match &progress {
                    Some(item) if item.completed => ("✓ Complete", app.tokens.success),
                    Some(item) if item.completed_steps > 0 => {
                        ("◐ Learning", app.tokens.accent_warm)
                    }
                    _ if unlocked => ("○ Ready", app.tokens.accent),
                    _ => ("🔒 Locked", app.tokens.muted_text),
                };
                status_pill(ui, text, color);
            });
        });
    });
}

fn latest_lesson(app: &TutorApp) -> Option<LessonId> {
    app.runtime
        .lessons()
        .values()
        .max_by_key(|progress| progress.last_practiced_at)
        .map(|progress| progress.lesson_id.clone())
}

fn summary_card(ui: &mut Ui, label: &str, value: String) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.heading(value);
        ui.label(label);
    });
}

fn step_summary(step: &TutorialStep) -> String {
    match step {
        TutorialStep::Explain { command, text } => format!("Explain {command}: {text}"),
        TutorialStep::Demonstrate { latex, text } => format!("Demonstrate {latex}: {text}"),
        TutorialStep::CompleteFragment {
            expected_fragment, ..
        } => {
            format!("Complete the fragment {expected_fragment}")
        }
        TutorialStep::ProduceWithHover { .. } => {
            "Produce a complete expression with local hints.".to_owned()
        }
        TutorialStep::ProduceWithoutHover { .. } => {
            "Produce a near-transfer expression without hover.".to_owned()
        }
        TutorialStep::Mix { exercise_ids } => {
            format!("Mix {} related expressions.", exercise_ids.len())
        }
        TutorialStep::ReviewLater { skill_ids } => {
            format!("Schedule later review for {} skill(s).", skill_ids.len())
        }
    }
}

fn track_title(track: &str) -> String {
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
