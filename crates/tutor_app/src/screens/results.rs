use std::collections::BTreeSet;

use egui::Ui;
use tutor_core::{AppRoute, MasteryConfig, Mode, SkillId};

use crate::TutorApp;
use crate::screens::{page_title, responsive_columns};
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
    page_title(
        ui,
        "Session complete",
        "Your result reflects structural correctness and recorded assistance.",
    );
    let accuracy = if result.prompts_reached == 0 {
        0.0
    } else {
        result.first_try_correct_exercises as f32 / result.prompts_reached as f32
    };
    let metrics = [
        ("Correct", result.correct_exercises.to_string()),
        ("First-try accuracy", format!("{:.0}%", accuracy * 100.0)),
        (
            "Active response time",
            format_duration(result.active_response_ms),
        ),
        ("Score", result.score.to_string()),
    ];
    let cards_per_row = responsive_columns(ui.available_width(), 700.0, 2, 4);
    for row in metrics.chunks(cards_per_row) {
        ui.columns(cards_per_row, |columns| {
            for (column, (label, value)) in columns.iter_mut().zip(row) {
                metric(column, label, value.clone());
            }
        });
    }
    ui.add_space(16.0);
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
        ui.label(format!(
            "Longest clean streak: {}",
            result.longest_clean_streak
        ));
    });
    response_distribution(app, ui, &result);

    skill_outcomes(app, ui, result.mode);
    ui.add_space(18.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Practice another mode").clicked() {
            app.navigate(AppRoute::ModeSelect);
        }
        if ui.button("View progress").clicked() {
            app.navigate(AppRoute::Progress);
        }
        if ui.button("Home").clicked() {
            app.navigate(AppRoute::Home);
        }
    });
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

    ui.heading("Skills improved");
    if improved.is_empty() {
        ui.label("No mastery score increased in this session yet; corrected retries still supplied useful evidence.");
    } else {
        for (skill_id, before, after) in improved {
            ui.label(format!(
                "{}: {:.0}% → {:.0}%",
                skill_title(app, skill_id),
                before * 100.0,
                after * 100.0
            ));
        }
    }

    ui.heading("Skills still weak");
    if weak.is_empty() {
        ui.label("Every targeted skill currently satisfies the transparent stability gate.");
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
            ui.small(format!(
                "Focus reason for {}: {}",
                skill_title(app, &recommendation.skill_id),
                recommendation.reason.explanation()
            ));
        }
    }

    ui.heading("Next recommended lessons");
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
            ui.label(format!("• {lesson}"));
        }
        ui.small("Focus Practice will select from these weak skills automatically.");
    }
}

fn skill_title(app: &TutorApp, skill_id: &SkillId) -> String {
    app.runtime
        .catalog()
        .skill(skill_id)
        .map_or_else(|| skill_id.to_string(), |skill| skill.title.clone())
}

fn response_distribution(app: &TutorApp, ui: &mut Ui, result: &tutor_core::SessionResult) {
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
            "Response-time distribution: fastest {} · median {} · slowest {}",
            format_duration(*fastest),
            format_duration(median),
            format_duration(*slowest)
        ));
    }
}

fn metric(ui: &mut Ui, label: &str, value: String) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.heading(value);
        ui.label(label);
    });
}

fn format_duration(milliseconds: u64) -> String {
    let seconds = milliseconds / 1_000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
