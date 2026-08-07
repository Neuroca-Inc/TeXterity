use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

use egui::{TextEdit, Ui};
use tutor_core::{CommandId, MasteryConfig, TimestampMillis, builtin_achievements};
use tutor_storage::ResetScope;

use crate::TutorApp;
use crate::screens::{page_title, responsive_columns};
use crate::widgets::{formula_viewport, status_pill};

pub(crate) fn progress(app: &mut TutorApp, ui: &mut Ui) {
    page_title(
        ui,
        "Progress",
        "Mastery is deterministic evidence: correctness × independence × fluency, plus explicit stability gates.",
    );
    let summary = app.runtime.summary();
    ui.horizontal_wrapped(|ui| {
        status_pill(
            ui,
            &format!("{} attempts", summary.attempts),
            app.tokens.accent,
        );
        status_pill(
            ui,
            &format!("{} lessons complete", summary.completed_lessons),
            app.tokens.success,
        );
        status_pill(
            ui,
            &format!("{} achievements", summary.achievements),
            app.tokens.accent_warm,
        );
    });

    ui.heading("Skill mastery");
    egui::ScrollArea::horizontal()
        .id_salt("skill-progress-scroll")
        .show(ui, |ui| {
            egui::Grid::new("skill-progress-table")
                .striped(true)
                .num_columns(5)
                .show(ui, |ui| {
                    ui.strong("Skill");
                    ui.strong("Mastery");
                    ui.strong("Evidence");
                    ui.strong("Review");
                    ui.strong("State");
                    ui.end_row();
                    let config = MasteryConfig::default();
                    for progress in app.runtime.skills().values() {
                        let title = app.runtime.catalog().skill(&progress.skill_id).map_or_else(
                            || progress.skill_id.to_string(),
                            |skill| skill.title.clone(),
                        );
                        ui.label(title);
                        ui.add(
                            egui::ProgressBar::new(progress.mastery as f32)
                                .text(format!("{:.0}%", progress.mastery * 100.0)),
                        );
                        ui.label(format!(
                            "{} independent · {} assisted · {} incorrect",
                            progress.independent_correct_attempts,
                            progress.assisted_correct_attempts,
                            progress.incorrect_attempts
                        ));
                        ui.label(review_label(progress.next_review_at));
                        let (label, color) = if progress.is_stable(&config) {
                            ("✓ Stable", app.tokens.success)
                        } else if progress.is_due(now()) {
                            ("! Due", app.tokens.accent_warm)
                        } else {
                            ("◐ Learning", app.tokens.accent)
                        };
                        status_pill(ui, label, color);
                        ui.end_row();
                    }
                });
        });
    if app.runtime.skills().is_empty() {
        ui.label("Complete an exercise to begin tracking mastery.");
    }

    ui.heading("Lesson completion");
    for lesson in app.runtime.catalog().lessons() {
        let progress = app.runtime.lessons().get(&lesson.id);
        ui.horizontal_wrapped(|ui| {
            ui.label(&lesson.title);
            let (text, color) = match progress {
                Some(item) if item.completed => ("✓ Complete".to_owned(), app.tokens.success),
                Some(item) => (
                    if item.total_steps == 0 {
                        "Started".to_owned()
                    } else {
                        format!("{} / {}", item.completed_steps, item.total_steps)
                    },
                    app.tokens.accent,
                ),
                None => ("Not started".to_owned(), app.tokens.muted_text),
            };
            status_pill(ui, &text, color);
        });
    }

    ui.heading("Challenge records");
    if app.runtime.challenge_records.is_empty() {
        ui.label("Complete a clean challenge to establish a best time.");
    }
    for record in app.runtime.challenge_records.values() {
        ui.label(format!(
            "{} · {} completions · best clean {}",
            record.challenge_id,
            record.completions,
            record
                .best_clean_time_ms
                .map_or_else(|| "—".to_owned(), format_duration)
        ));
    }

    ui.heading("Recent practice");
    match app
        .runtime
        .database
        .recent_attempts(&app.runtime.profile_id, 12)
    {
        Ok(attempts) if attempts.is_empty() => {
            ui.label("No saved attempts yet.");
        }
        Ok(attempts) => {
            for attempt in attempts {
                ui.horizontal_wrapped(|ui| {
                    ui.label(if attempt.correct { "✓" } else { "✕" });
                    ui.monospace(attempt.exercise_id.to_string());
                    ui.label(format_duration(attempt.response_ms));
                    ui.label(format!("{:?}", attempt.hint_level));
                });
            }
        }
        Err(error) => {
            ui.colored_label(app.tokens.error, error.to_string());
        }
    }

    ui.heading("Local profile controls");
    ui.label(format!(
        "Export path: {}",
        app.runtime.paths().default_export.display()
    ));
    ui.horizontal_wrapped(|ui| {
        if ui.button("Export progress").clicked() {
            let result = app.runtime.export_profile();
            app.report(result);
        }
        if ui.button("Import from export path").clicked() {
            let result = app.runtime.import_profile();
            app.report(result);
        }
        if ui.button("Reset learning progress…").clicked() {
            app.reset_confirmation = Some(ResetScope::LearningProgress);
        }
        if ui.button("Reset challenge records…").clicked() {
            app.reset_confirmation = Some(ResetScope::ChallengeRecords);
        }
    });
    reset_confirmation(app, ui);
}

pub(crate) fn reference(app: &mut TutorApp, ui: &mut Ui, command_id: Option<&CommandId>) {
    page_title(
        ui,
        "Command reference",
        "Search canonical source, aliases, names, categories, explanations, and related skills.",
    );
    ui.add(
        TextEdit::singleline(&mut app.reference_search)
            .hint_text(r"Search \frac, fraction, scripts, quantum…")
            .desired_width(f32::INFINITY),
    );
    let needle = app.reference_search.trim().to_lowercase();
    let matches = app
        .runtime
        .catalog()
        .commands()
        .iter()
        .filter(|command| {
            needle.is_empty()
                || command.canonical.to_lowercase().contains(&needle)
                || command.display_name.to_lowercase().contains(&needle)
                || command.category.to_lowercase().contains(&needle)
                || command.explanation.to_lowercase().contains(&needle)
                || command
                    .aliases
                    .iter()
                    .any(|alias| alias.to_lowercase().contains(&needle))
        })
        .cloned()
        .collect::<Vec<_>>();
    let selected = command_id
        .and_then(|id| {
            matches
                .iter()
                .find(|command| command.canonical == id.as_str())
        })
        .or_else(|| matches.first())
        .cloned();

    if responsive_columns(ui.available_width(), 760.0, 1, 2) == 1 {
        ui.strong(format!("{} matching commands", matches.len()));
        egui::ScrollArea::vertical()
            .id_salt("reference-compact-list")
            .max_height(180.0)
            .show(ui, |ui| {
                reference_list(app, ui, &matches, selected.as_ref())
            });
        ui.separator();
        reference_detail(app, ui, selected.as_ref());
    } else {
        ui.columns(2, |columns| {
            reference_list(app, &mut columns[0], &matches, selected.as_ref());
            columns[1].separator();
            reference_detail(app, &mut columns[1], selected.as_ref());
        });
    }
}

pub(crate) fn achievements(app: &mut TutorApp, ui: &mut Ui) {
    page_title(
        ui,
        "Achievements",
        "Milestones reward durable learning evidence, not daily-use pressure.",
    );
    let unlocked = app
        .runtime
        .achievements()
        .iter()
        .map(|record| record.achievement_id.clone())
        .collect::<BTreeSet<_>>();
    for definition in builtin_achievements() {
        let earned = unlocked.contains(&definition.id);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                status_pill(
                    ui,
                    if earned {
                        "✓ Unlocked"
                    } else {
                        "○ In progress"
                    },
                    if earned {
                        app.tokens.success
                    } else {
                        app.tokens.muted_text
                    },
                );
                ui.strong(definition.title);
            });
            ui.add(egui::Label::new(definition.description).wrap());
            ui.small(format!("Rule: {:?}", definition.rule));
        });
        ui.add_space(8.0);
    }
}

fn reference_list(
    app: &mut TutorApp,
    ui: &mut Ui,
    matches: &[tutor_content::CommandAsset],
    selected: Option<&tutor_content::CommandAsset>,
) {
    for command in matches {
        if ui
            .selectable_label(
                selected.is_some_and(|item| item.canonical == command.canonical),
                format!("{}  {}", command.canonical, command.display_name),
            )
            .clicked()
        {
            app.navigate(tutor_core::AppRoute::CommandReference(Some(
                CommandId::from(command.canonical.clone()),
            )));
        }
    }
}

fn reference_detail(
    app: &mut TutorApp,
    ui: &mut Ui,
    command: Option<&tutor_content::CommandAsset>,
) {
    let Some(command) = command else {
        ui.label("No reference entry matches this search.");
        return;
    };
    ui.heading(&command.display_name);
    ui.monospace(&command.canonical);
    ui.add(egui::Label::new(&command.explanation).wrap());
    ui.horizontal_wrapped(|ui| {
        status_pill(ui, &command.category, app.tokens.accent);
        status_pill(
            ui,
            &format!("{:?}", command.capability_status),
            app.tokens.success,
        );
    });
    if !command.arguments.is_empty() {
        ui.strong("Arguments");
        for argument in &command.arguments {
            ui.label(format!("{} — {}", argument.name, argument.kind));
        }
    }
    if let Some(example) = command.examples.first() {
        ui.strong("Rendered example");
        let result = app.prepare_reference(&example.source, command.macro_profile.as_deref());
        app.report(result);
        if let Some(preview) = &app.reference_preview {
            let result = formula_viewport(
                ui,
                &mut app.runtime.renderer,
                &preview.layout,
                &mut app.reference_interaction,
                app.tokens,
                app.runtime.settings.formula_scale * 0.8,
                0,
                true,
                &app.runtime.settings.shortcuts.previous_region,
                &app.runtime.settings.shortcuts.next_region,
                &app.runtime.settings.shortcuts.reference,
            );
            if let Err(error) = result {
                app.runtime.user_error = Some(error.to_string());
            }
        }
        ui.monospace(&example.source);
        ui.small(&example.description);
    }
    related_reference(app, ui, command);
}

fn related_reference(app: &TutorApp, ui: &mut Ui, command: &tutor_content::CommandAsset) {
    let related = app
        .runtime
        .catalog()
        .commands()
        .iter()
        .filter(|item| item.canonical != command.canonical && item.category == command.category)
        .take(6)
        .map(|item| item.canonical.clone())
        .collect::<Vec<_>>();
    if !related.is_empty() {
        ui.strong("Related commands");
        ui.label(related.join(" · "));
    }
    let lessons = app
        .runtime
        .catalog()
        .lessons()
        .iter()
        .filter(|lesson| {
            lesson.exercises.iter().any(|exercise| {
                exercise
                    .skills
                    .iter()
                    .any(|skill| command.skills.contains(skill))
            })
        })
        .map(|lesson| lesson.title.clone())
        .collect::<Vec<_>>();
    if !lessons.is_empty() {
        ui.strong("Lessons using this construct");
        ui.label(lessons.join(" · "));
    }
}

fn reset_confirmation(app: &mut TutorApp, ui: &Ui) {
    let Some(scope) = app.reset_confirmation else {
        return;
    };
    let label = match scope {
        ResetScope::LearningProgress => "exercise attempts, lesson completion, and skill mastery",
        ResetScope::ChallengeRecords => "challenge records and clean best times",
        ResetScope::AllProfileData => "all profile data, including settings",
    };
    egui::Window::new("Confirm exact reset scope")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            ui.label(format!(
                "This will delete {label}. Other scopes are preserved."
            ));
            ui.label("Export first if you may want to restore this progress.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Cancel — keep everything").clicked() {
                    app.reset_confirmation = None;
                }
                if ui.button("Confirm reset").clicked() {
                    app.reset_confirmation = None;
                    let result = app.runtime.reset_progress(scope);
                    app.report(result);
                }
            });
        });
}

fn review_label(value: Option<TimestampMillis>) -> String {
    value.map_or_else(
        || "Not scheduled".to_owned(),
        |at| {
            let delta = at.get().saturating_sub(now().get());
            if delta <= 0 {
                "Due now".to_owned()
            } else if delta < 3_600_000 {
                format!("in {} min", delta / 60_000)
            } else {
                format!("in {} hr", delta / 3_600_000)
            }
        },
    )
}

fn format_duration(milliseconds: u64) -> String {
    let seconds = milliseconds / 1_000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn now() -> TimestampMillis {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis());
    TimestampMillis::new(i64::try_from(millis).unwrap_or(i64::MAX))
}
