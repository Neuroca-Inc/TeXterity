use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

use egui::{Align, Layout, Stroke, TextEdit, Ui};
use tutor_core::{
    AchievementRule, CommandId, MasteryConfig, TimestampMillis, builtin_achievements,
};
use tutor_storage::ResetScope;

use crate::TutorApp;
use crate::app::ProgressSection;
use crate::screens::page_title;
use crate::widgets::{formula_viewport, status_pill};

pub(crate) fn progress(app: &mut TutorApp, ui: &mut Ui) {
    page_title(
        ui,
        "Progress",
        "Mastery reflects correctness, independence, fluency, and explicit stability gates.",
    );
    ui.horizontal_wrapped(|ui| {
        for (section, label) in [
            (ProgressSection::Overview, "Overview"),
            (ProgressSection::Skills, "Skills"),
            (ProgressSection::History, "History"),
            (ProgressSection::Records, "Records"),
            (ProgressSection::Data, "Data"),
        ] {
            if ui
                .selectable_label(app.progress_section == section, label)
                .clicked()
            {
                app.progress_section = section;
            }
        }
    });
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt(("progress-section", app.progress_section as u8))
        .auto_shrink([false, false])
        .show(ui, |ui| match app.progress_section {
            ProgressSection::Overview => progress_overview(app, ui),
            ProgressSection::Skills => progress_skills(app, ui),
            ProgressSection::History => progress_history(app, ui),
            ProgressSection::Records => progress_records(app, ui),
            ProgressSection::Data => progress_data(app, ui),
        });
    reset_confirmation(app, ui);
}

fn progress_overview(app: &TutorApp, ui: &mut Ui) {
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
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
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
    ui.add_space(22.0);
    ui.heading("Lesson completion");
    for lesson in app.runtime.catalog().lessons() {
        let progress = app.runtime.lessons().get(&lesson.id);
        ui.horizontal(|ui| {
            ui.label(&lesson.title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = match progress {
                    Some(item) if item.completed => "Complete".to_owned(),
                    Some(item) if item.total_steps > 0 => {
                        format!("{} of {} steps", item.completed_steps, item.total_steps)
                    }
                    Some(_) => "Started".to_owned(),
                    None => "Not started".to_owned(),
                };
                ui.label(egui::RichText::new(text).color(match progress {
                    Some(item) if item.completed => app.tokens.success,
                    Some(_) => app.tokens.accent,
                    None => app.tokens.muted_text,
                }));
            });
        });
        ui.separator();
    }
}

fn progress_skills(app: &TutorApp, ui: &mut Ui) {
    ui.heading("Skill mastery");
    if app.runtime.skills().is_empty() {
        ui.label("Complete an exercise to begin tracking mastery.");
        return;
    }
    egui::ScrollArea::horizontal()
        .id_salt("skill-progress-table-scroll")
        .show(ui, |ui| {
            egui::Grid::new("skill-progress-table")
                .striped(true)
                .num_columns(5)
                .spacing(egui::vec2(24.0, 12.0))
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
                                .text(format!("{:.0}%", progress.mastery * 100.0))
                                .desired_width(132.0),
                        );
                        ui.label(format!(
                            "{} independent, {} assisted, {} incorrect",
                            progress.independent_correct_attempts,
                            progress.assisted_correct_attempts,
                            progress.incorrect_attempts
                        ));
                        ui.label(review_label(progress.next_review_at));
                        let (label, color) = if progress.is_stable(&config) {
                            ("Stable", app.tokens.success)
                        } else if progress.is_due(now()) {
                            ("Due", app.tokens.accent_warm)
                        } else {
                            ("Learning", app.tokens.accent)
                        };
                        status_pill(ui, label, color);
                        ui.end_row();
                    }
                });
        });
}

fn progress_history(app: &mut TutorApp, ui: &mut Ui) {
    ui.heading("Recent practice");
    match app
        .runtime
        .database
        .recent_attempts(&app.runtime.profile_id, 50)
    {
        Ok(attempts) if attempts.is_empty() => {
            ui.label("No saved attempts yet.");
        }
        Ok(attempts) => {
            egui::Grid::new("practice-history")
                .striped(true)
                .num_columns(4)
                .spacing(egui::vec2(24.0, 10.0))
                .show(ui, |ui| {
                    ui.strong("Result");
                    ui.strong("Exercise");
                    ui.strong("Response time");
                    ui.strong("Assistance");
                    ui.end_row();
                    for attempt in attempts {
                        ui.colored_label(
                            if attempt.correct {
                                app.tokens.success
                            } else {
                                app.tokens.error
                            },
                            if attempt.correct {
                                "Correct"
                            } else {
                                "Incorrect"
                            },
                        );
                        ui.monospace(attempt.exercise_id.to_string());
                        ui.label(format_duration(attempt.response_ms));
                        ui.label(hint_label(attempt.hint_level));
                        ui.end_row();
                    }
                });
        }
        Err(error) => {
            ui.colored_label(app.tokens.error, error.to_string());
        }
    }
}

fn progress_records(app: &TutorApp, ui: &mut Ui) {
    ui.heading("Challenge records");
    if app.runtime.challenge_records.is_empty() {
        ui.label("Complete a clean challenge to establish a best time.");
        return;
    }
    for record in app.runtime.challenge_records.values() {
        egui::Frame::new()
            .fill(app.tokens.panel)
            .stroke(Stroke::new(1.0, app.tokens.border))
            .corner_radius(5.0)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.strong(record.challenge_id.to_string());
                ui.label(format!("{} completions", record.completions));
                ui.label(format!(
                    "Best clean time: {}",
                    record
                        .best_clean_time_ms
                        .map_or_else(|| "Not established".to_owned(), format_duration)
                ));
            });
        ui.add_space(8.0);
    }
}

fn progress_data(app: &mut TutorApp, ui: &mut Ui) {
    ui.heading("Local profile data");
    ui.label(format!(
        "Export path: {}",
        app.runtime.paths().default_export.display()
    ));
    ui.label(
        egui::RichText::new(
            "Export and import use local JSON. Reset actions never affect an unselected data scope.",
        )
        .size(14.0)
        .color(app.tokens.muted_text),
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button("Export progress").clicked() {
            let result = app.runtime.export_profile();
            app.report(result);
        }
        if ui.button("Import from export path").clicked() {
            let result = app.runtime.import_profile();
            app.report(result);
        }
    });
    ui.add_space(18.0);
    ui.heading("Reset a specific scope");
    ui.horizontal_wrapped(|ui| {
        if ui.button("Reset learning progress").clicked() {
            app.reset_confirmation = Some(ResetScope::LearningProgress);
        }
        if ui.button("Reset challenge records").clicked() {
            app.reset_confirmation = Some(ResetScope::ChallengeRecords);
        }
    });
}

pub(crate) fn reference(app: &mut TutorApp, ui: &mut Ui, command_id: Option<&CommandId>) {
    page_title(
        ui,
        "Reference",
        "Search commands by source, name, category, explanation, alias, or related skill.",
    );
    ui.add(
        TextEdit::singleline(&mut app.reference_search)
            .hint_text(r"Search \frac, fraction, scripts, quantum")
            .desired_width(f32::INFINITY),
    );
    ui.add_space(10.0);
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

    if ui.available_width() < 780.0 {
        ui.label(format!("{} matching commands", matches.len()));
        egui::ScrollArea::vertical()
            .id_salt("reference-compact-list")
            .max_height(170.0)
            .show(ui, |ui| {
                reference_list(app, ui, &matches, selected.as_ref())
            });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("reference-compact-detail")
            .show(ui, |ui| reference_detail(app, ui, selected.as_ref()));
    } else {
        ui.columns(2, |columns| {
            egui::ScrollArea::vertical()
                .id_salt("reference-list")
                .show(&mut columns[0], |ui| {
                    reference_list(app, ui, &matches, selected.as_ref())
                });
            egui::ScrollArea::vertical()
                .id_salt("reference-detail")
                .show(&mut columns[1], |ui| {
                    reference_detail(app, ui, selected.as_ref())
                });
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
        egui::Frame::new()
            .fill(app.tokens.panel)
            .stroke(Stroke::new(1.0, app.tokens.border))
            .corner_radius(5.0)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(definition.title);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        status_pill(
                            ui,
                            if earned { "Unlocked" } else { "In progress" },
                            if earned {
                                app.tokens.success
                            } else {
                                app.tokens.muted_text
                            },
                        );
                    });
                });
                ui.label(definition.description);
                ui.label(
                    egui::RichText::new(rule_text(&definition.rule))
                        .size(14.0)
                        .color(app.tokens.muted_text),
                );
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
    ui.label(
        egui::RichText::new(format!("{} COMMANDS", matches.len()))
            .size(12.0)
            .strong()
            .color(app.tokens.muted_text),
    );
    for command in matches {
        if ui
            .selectable_label(
                selected.is_some_and(|item| item.canonical == command.canonical),
                format!("{}    {}", command.canonical, command.display_name),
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
            support_label(command.capability_status),
            app.tokens.success,
        );
    });
    if !command.arguments.is_empty() {
        ui.strong("Arguments");
        for argument in &command.arguments {
            ui.label(format!("{}: {}", argument.name, argument.kind));
        }
    }
    if let Some(example) = command.examples.first() {
        ui.strong("Rendered example");
        let result = app.prepare_reference(&example.source, command.macro_profile.as_deref());
        app.report(result);
        if let Some(preview) = &app.reference_preview {
            let surface_id = ui
                .id()
                .with(("reference-formula", command.canonical.as_str()));
            let result = formula_viewport(
                ui,
                surface_id,
                &mut app.runtime.renderer,
                &preview.layout,
                &mut app.reference_interaction,
                app.tokens,
                220.0,
                app.runtime.settings.formula_scale * 0.8,
                0,
                true,
                &[],
                &app.runtime.settings.shortcuts.previous_region,
                &app.runtime.settings.shortcuts.next_region,
                &app.runtime.settings.shortcuts.reference,
            );
            if let Err(error) = result {
                app.runtime.user_error = Some(error.to_string());
            }
        }
        ui.monospace(&example.source);
        ui.label(
            egui::RichText::new(&example.description)
                .size(14.0)
                .color(app.tokens.muted_text),
        );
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
        ui.label(related.join(", "));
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
        ui.label(lessons.join(", "));
    }
}

fn reset_confirmation(app: &mut TutorApp, ui: &Ui) {
    let Some(scope) = app.reset_confirmation else {
        return;
    };
    if scope == ResetScope::AllProfileData {
        return;
    }
    let label = match scope {
        ResetScope::LearningProgress => "exercise attempts, lesson completion, and skill mastery",
        ResetScope::ChallengeRecords => "challenge records and clean best times",
        ResetScope::AllProfileData => unreachable!(),
    };
    let response = egui::Modal::new("progress-reset-modal".into())
        .backdrop_color(egui::Color32::from_black_alpha(176))
        .frame(
            egui::Frame::new()
                .fill(app.tokens.surface)
                .stroke(Stroke::new(1.0, app.tokens.border))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(24)),
        )
        .show(ui.ctx(), |ui| {
            ui.set_max_width(460.0);
            ui.heading("Confirm reset scope");
            ui.label(format!(
                "This deletes {label}. Other profile data is preserved."
            ));
            ui.label("Export first if you may want to restore this progress.");
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    app.reset_confirmation = None;
                }
                if ui.button("Confirm reset").clicked() {
                    app.reset_confirmation = None;
                    let result = app.runtime.reset_progress(scope);
                    app.report(result);
                }
            });
        });
    if response.should_close() {
        app.reset_confirmation = None;
    }
}

fn rule_text(rule: &AchievementRule) -> String {
    match rule {
        AchievementRule::Attempts(target) => format!("Complete {target} evaluated attempts."),
        AchievementRule::IndependentCorrect(target) => {
            format!("Produce {target} correct answers without source-revealing help.")
        }
        AchievementRule::LessonsCompleted(target) => {
            format!("Complete {target} lesson{}.", plural(*target))
        }
        AchievementRule::StableSkills(target) => {
            format!(
                "Bring {target} skill{} through every stability gate.",
                plural(*target)
            )
        }
        AchievementRule::CleanStreak(target) => {
            format!("Reach a clean streak of {target} correct answers.")
        }
        AchievementRule::CleanChallenges(target) => format!(
            "Complete {target} challenge{} correctly without hints.",
            plural(*target)
        ),
    }
}

fn plural(value: u32) -> &'static str {
    if value == 1 { "" } else { "s" }
}

fn support_label(status: tutor_content::SupportStatus) -> &'static str {
    match status {
        tutor_content::SupportStatus::Native => "Native rendering",
        tutor_content::SupportStatus::MacroExpanded => "Macro expanded",
        tutor_content::SupportStatus::TectonicValidationOnly => "Validation only",
        tutor_content::SupportStatus::Unsupported => "Unsupported",
    }
}

fn hint_label(level: tutor_core::HintLevel) -> &'static str {
    match level {
        tutor_core::HintLevel::None => "None",
        tutor_core::HintLevel::RegionNameOnly => "Region name",
        tutor_core::HintLevel::RegionSyntax => "Region source",
        tutor_core::HintLevel::WholeGuide => "Whole guide",
        tutor_core::HintLevel::FilledAnswer => "Filled answer",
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
