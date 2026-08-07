use std::collections::BTreeSet;

use egui::{Align, Layout, Stroke, Ui};
use tutor_core::{AppRoute, MasteryConfig, Mode, SessionResult, SkillId};

use crate::TutorApp;
use crate::planner::lesson_unlocked;
use crate::screens::page_title;
use crate::widgets::status_pill;

pub(crate) fn results(app: &mut TutorApp, ui: &mut Ui) {
    let Some(result) = app.runtime.model().last_result.clone() else {
        page_title(
            ui,
            "No results yet",
            "Complete a session to see its learning summary.",
        );
        return;
    };
    let learning_mode = matches!(
        result.mode,
        Mode::Tutorial | Mode::Learning | Mode::FocusPractice
    );
    page_title(
        ui,
        if learning_mode {
            "Practice complete"
        } else {
            "Session complete"
        },
        if learning_mode {
            "Your attempts have been added to lesson and skill progress."
        } else {
            "Your score reflects structural correctness, speed, and recorded assistance."
        },
    );

    let accuracy = if result.prompts_reached == 0 {
        0.0
    } else {
        result.first_try_correct_exercises as f32 / result.prompts_reached as f32
    };
    egui::Frame::new()
        .fill(app.tokens.panel)
        .stroke(Stroke::new(1.0, app.tokens.border))
        .corner_radius(5.0)
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            if learning_mode {
                ui.columns(3, |columns| {
                    metric(
                        &mut columns[0],
                        "Correct",
                        format!("{} / {}", result.correct_exercises, result.prompts_reached),
                    );
                    metric(
                        &mut columns[1],
                        "First-try accuracy",
                        format!("{:.0}%", accuracy * 100.0),
                    );
                    metric(
                        &mut columns[2],
                        "Assistance",
                        if result.assisted { "Used" } else { "None" }.to_owned(),
                    );
                });
            } else {
                ui.columns(4, |columns| {
                    metric(&mut columns[0], "Score", result.score.to_string());
                    metric(
                        &mut columns[1],
                        "Accuracy",
                        format!("{:.0}%", accuracy * 100.0),
                    );
                    metric(
                        &mut columns[2],
                        "Active time",
                        format_duration(result.active_response_ms),
                    );
                    metric(
                        &mut columns[3],
                        "Clean streak",
                        result.longest_clean_streak.to_string(),
                    );
                });
            }
        });
    ui.add_space(14.0);
    ui.horizontal_wrapped(|ui| {
        status_pill(
            ui,
            if result.assisted {
                "Assisted run"
            } else {
                "Clean run"
            },
            if result.assisted {
                app.tokens.accent_warm
            } else {
                app.tokens.success
            },
        );
        ui.label(format!(
            "{} incorrect submissions",
            result.incorrect_submissions
        ));
    });
    if result.mode.is_scored() {
        response_distribution(app, ui, &result);
    }

    skill_outcomes(app, ui, result.mode);
    ui.add_space(24.0);
    result_actions(app, ui, &result);
}

fn result_actions(app: &mut TutorApp, ui: &mut Ui, result: &SessionResult) {
    ui.horizontal_wrapped(|ui| {
        if ui.button("Repeat").clicked() {
            repeat(app, result);
        }
        if let Some(next) = next_lesson(app, result)
            && ui.button("Next lesson").clicked()
        {
            let action = app.runtime.start_lesson(next, Mode::Tutorial);
            app.report(action);
        }
        if ui.button("Practice weak skills").clicked() {
            let action = app.runtime.start_focus();
            app.report(action);
        }
        if ui.button("Back to lessons").clicked() {
            app.navigate(AppRoute::Curriculum);
        }
    });
}

fn repeat(app: &mut TutorApp, result: &SessionResult) {
    let action = match result.mode {
        Mode::Tutorial | Mode::Learning => {
            if let Some(lesson_id) = &result.lesson_id {
                app.runtime.start_lesson(lesson_id.clone(), result.mode)
            } else {
                app.runtime.choose_mode(result.mode)
            }
        }
        Mode::Challenge => {
            if let Some(challenge_id) = &result.challenge_id {
                app.runtime.start_challenge(challenge_id.clone())
            } else {
                app.runtime.choose_mode(Mode::Challenge)
            }
        }
        Mode::Endless => app
            .runtime
            .start_endless_default(app.runtime.endless_variant),
        Mode::FocusPractice => app.runtime.start_focus(),
    };
    app.report(action);
}

fn next_lesson(app: &TutorApp, result: &SessionResult) -> Option<tutor_core::LessonId> {
    let current = result.lesson_id.as_ref()?;
    let position = app
        .runtime
        .catalog()
        .lessons()
        .iter()
        .position(|lesson| lesson.id == *current)?;
    app.runtime
        .catalog()
        .lessons()
        .iter()
        .skip(position + 1)
        .find(|lesson| lesson_unlocked(app.runtime.catalog(), lesson, app.runtime.skills()))
        .map(|lesson| lesson.id.clone())
}

fn skill_outcomes(app: &TutorApp, ui: &mut Ui, mode: Mode) {
    let snapshots = app.runtime.skill_before();
    let mut improved = Vec::new();
    let mut weak = Vec::new();
    let config = MasteryConfig::default();
    for (skill_id, before) in snapshots {
        let progress = app.runtime.skills().get(skill_id);
        let after = progress.map_or(*before, |item| item.mastery);
        if after > *before + f64::EPSILON {
            improved.push((skill_id, *before, after));
        }
        if progress.is_none_or(|item| !item.is_stable(&config)) {
            weak.push((skill_id, after));
        }
    }

    ui.add_space(20.0);
    ui.heading("Skill movement");
    if improved.is_empty() {
        ui.label("No mastery percentage increased this time. Corrected retries still supplied learning evidence.");
    } else {
        for (skill_id, before, after) in improved {
            ui.horizontal(|ui| {
                ui.label(skill_title(app, skill_id));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(format!("{:.0}% to {:.0}%", before * 100.0, after * 100.0));
                });
            });
        }
    }

    ui.heading("Still building");
    if weak.is_empty() {
        ui.label("Every targeted skill currently satisfies the stability gate.");
    } else {
        for (skill_id, mastery) in &weak {
            ui.label(format!(
                "{}: {:.0}% mastery; more independent evidence is needed",
                skill_title(app, skill_id),
                mastery * 100.0
            ));
        }
    }

    if mode == Mode::FocusPractice {
        for recommendation in app.runtime.focus_recommendations() {
            ui.label(
                egui::RichText::new(format!(
                    "{}: {}",
                    skill_title(app, &recommendation.skill_id),
                    recommendation.reason.explanation()
                ))
                .size(14.0)
                .color(app.tokens.muted_text),
            );
        }
    }

    ui.heading("Recommended next lessons");
    let weak_ids = weak
        .iter()
        .map(|(skill_id, _)| (*skill_id).clone())
        .collect::<BTreeSet<_>>();
    let lessons =
        app.runtime
            .catalog()
            .lessons()
            .iter()
            .filter(|lesson| {
                lesson
                    .introduces
                    .iter()
                    .any(|skill| weak_ids.contains(skill))
                    || lesson.exercises.iter().any(|exercise| {
                        exercise.skills.iter().any(|skill| weak_ids.contains(skill))
                    })
            })
            .map(|lesson| lesson.title.as_str())
            .collect::<BTreeSet<_>>();
    if lessons.is_empty() {
        ui.label("Continue to the next unlocked lesson or try a clean challenge.");
    } else {
        for lesson in lessons.into_iter().take(3) {
            ui.label(lesson);
        }
    }
}

fn skill_title(app: &TutorApp, skill_id: &SkillId) -> String {
    app.runtime
        .catalog()
        .skill(skill_id)
        .map_or_else(|| skill_id.to_string(), |skill| skill.title.clone())
}

fn response_distribution(app: &TutorApp, ui: &mut Ui, result: &SessionResult) {
    let mut response_times = app
        .runtime
        .database
        .recent_attempts(&app.runtime.profile_id, 1_000)
        .map(|attempts| {
            attempts
                .into_iter()
                .filter(|attempt| attempt.session_id == result.session_id)
                .map(|attempt| attempt.response_ms)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    response_times.sort_unstable();
    if let (Some(fastest), Some(slowest)) = (response_times.first(), response_times.last()) {
        let median = response_times[response_times.len() / 2];
        ui.label(format!(
            "Response times: fastest {}, median {}, slowest {}",
            format_duration(*fastest),
            format_duration(median),
            format_duration(*slowest)
        ));
    }
}

fn metric(ui: &mut Ui, label: &str, value: String) {
    ui.label(egui::RichText::new(value).size(24.0).strong());
    ui.label(
        egui::RichText::new(label)
            .size(13.0)
            .color(ui.visuals().weak_text_color()),
    );
}

fn format_duration(milliseconds: u64) -> String {
    let seconds = milliseconds / 1_000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
