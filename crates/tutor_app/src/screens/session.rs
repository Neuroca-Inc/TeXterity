use egui::{Align, Layout, Stroke, Ui};
use tutor_content::{Exercise, ExerciseContract};
use tutor_core::{AppRoute, EndlessVariant, Mode, SessionPhase};

use crate::TutorApp;
use crate::assets::{self, LucideIcon};
use crate::formula::objective_overlay_rects;
use crate::planner::mode_name;
use crate::screens::page_title;
use crate::settings::consume_shortcut;
use crate::widgets::{
    FormulaInspector, feedback_panel, formula_viewport, highlighted_source, latex_editor,
    primary_button,
};

pub(crate) fn session(app: &mut TutorApp, ui: &mut Ui) {
    let Some(session) = app.runtime.model().session.clone() else {
        page_title(
            ui,
            "Session unavailable",
            "Return to Learn or Practice to start a new session.",
        );
        return;
    };
    handle_session_shortcuts(app, ui.ctx(), &session);
    if session.phase == SessionPhase::Paused {
        paused(app, ui);
        return;
    }

    session_header(app, ui, &session);
    if app.hint_panel_open {
        hint_drawer(app, ui.ctx(), &session);
    }

    if !app.runtime.tutorial_ready() {
        egui::ScrollArea::vertical()
            .id_salt(("tutorial-workbench", session.plan.session_id.as_str()))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                super::tutorial_session::prelude(app, ui);
            });
    } else {
        production_workbench(app, ui, &session);
    }
}

fn session_header(app: &mut TutorApp, ui: &mut Ui, session: &tutor_core::SessionModel) {
    let title = session_title(app, session);
    let total = session.plan.exercises.len();
    let current = session.current_index.saturating_add(1).min(total);
    ui.horizontal(|ui| {
        if assets::icon_button(
            ui,
            LucideIcon::ArrowLeft,
            "Back to lessons",
            18.0,
            app.tokens.muted_text,
        )
        .clicked()
        {
            app.request_leave_to(if session.plan.lesson_id.is_some() {
                AppRoute::Curriculum
            } else {
                AppRoute::ModeSelect
            });
        }
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(mode_name(session.plan.mode).to_uppercase())
                    .size(12.0)
                    .strong()
                    .color(app.tokens.muted_text),
            );
            ui.label(egui::RichText::new(title).size(20.0).strong());
            if app.runtime.tutorial_ready()
                && let Some(phase) = app.runtime.tutorial_phase_label()
            {
                ui.label(
                    egui::RichText::new(phase)
                        .size(12.0)
                        .color(app.tokens.accent),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if assets::icon_button(
                ui,
                LucideIcon::Ellipsis,
                "Session options",
                18.0,
                app.tokens.muted_text,
            )
            .clicked()
            {
                app.session_overflow_open = !app.session_overflow_open;
            }
            let hints_available =
                hints_enabled(app, session) || session.plan.mode == Mode::Challenge;
            let hint = ui.add_enabled(
                hints_available,
                egui::Button::new(
                    egui::RichText::new("Hint")
                        .size(15.0)
                        .color(app.tokens.accent_warm),
                ),
            );
            hint.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, hints_available, "Hint")
            });
            if hint.clicked() {
                app.hint_panel_open = !app.hint_panel_open;
            }
            ui.label(format!("{current} of {total}"));
            if session.plan.mode.is_scored() {
                ui.label(format!("{} pts", session.score.total));
                ui.label(format_duration(app.runtime.active_session_ms()));
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
            }
        });
    });
    ui.add(
        egui::ProgressBar::new(progress_fraction(current, total))
            .desired_height(4.0)
            .fill(app.tokens.accent),
    );

    if app.session_overflow_open {
        egui::Frame::new()
            .fill(app.tokens.surface)
            .stroke(Stroke::new(1.0, app.tokens.border))
            .corner_radius(5.0)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Pause session").clicked() {
                        app.session_overflow_open = false;
                        let result = app.runtime.toggle_pause();
                        app.report(result);
                    }
                    if session.plan.mode == Mode::Endless && ui.button("Finish Endless").clicked() {
                        app.session_overflow_open = false;
                        let result = app.runtime.finish_endless();
                        app.report(result);
                    }
                    if ui.button("Leave session").clicked() {
                        app.session_overflow_open = false;
                        app.request_leave_to(if session.plan.lesson_id.is_some() {
                            AppRoute::Curriculum
                        } else {
                            AppRoute::ModeSelect
                        });
                    }
                });
            });
    }
    ui.add_space(10.0);
}

fn production_workbench(app: &mut TutorApp, ui: &mut Ui, session: &tutor_core::SessionModel) {
    let hints_enabled = hints_enabled(app, session) && app.runtime.tutorial_hover_allowed();
    let exercise_id = session
        .current_exercise()
        .map(|exercise| exercise.exercise_id.clone());
    if app.interaction_exercise != exercise_id {
        app.formula_interaction.reset();
        app.interaction_exercise = exercise_id;
    }

    let exercise = app.runtime.current_exercise().cloned();
    if ui.available_height() < 480.0 {
        egui::ScrollArea::vertical()
            .id_salt(("compact-session", session.plan.session_id.as_str()))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(inspector) = prompt_surface(app, ui, exercise.as_ref(), hints_enabled) {
                    inspector_panel(app, ui, inspector.as_ref(), hints_enabled);
                    ui.add_space(8.0);
                    response_and_editor(app, ui, session);
                }
            });
        return;
    }

    const RESPONSE_AND_EDITOR_HEIGHT: f32 = 300.0;
    const FIXED_INSPECTOR_HEIGHT: f32 = 78.0;
    let fixed_inspector = ui.ctx().content_rect().height() < 800.0;
    let reserved_height = RESPONSE_AND_EDITOR_HEIGHT
        + if fixed_inspector {
            FIXED_INSPECTOR_HEIGHT
        } else {
            0.0
        };
    let prompt_height = (ui.available_height() - reserved_height).max(154.0);
    let outcome = egui::ScrollArea::vertical()
        .id_salt(("session-prompt", session.plan.session_id.as_str()))
        .max_height(prompt_height)
        .min_scrolled_height(prompt_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let inspector = prompt_surface(app, ui, exercise.as_ref(), hints_enabled)?;
            if !fixed_inspector {
                inspector_panel(app, ui, inspector.as_ref(), hints_enabled);
            }
            Some(inspector)
        })
        .inner;
    let Some(inspector) = outcome else {
        return;
    };
    if fixed_inspector {
        ui.add_space(4.0);
        inspector_panel(app, ui, inspector.as_ref(), hints_enabled);
    }
    ui.add_space(4.0);
    response_and_editor(app, ui, session);
}

fn prompt_surface(
    app: &mut TutorApp,
    ui: &mut Ui,
    exercise: Option<&Exercise>,
    hints_enabled: bool,
) -> Option<Option<FormulaInspector>> {
    if let Some(exercise) = exercise.as_ref() {
        objective_panel(app, ui, exercise);
        if !matches!(
            exercise.prompt_contract,
            ExerciseContract::VisualReconstruction
        ) {
            ui.add_space(4.0);
        }
    }

    let output = {
        let runtime = &mut app.runtime;
        match runtime.formula.as_ref() {
            Some(formula) => {
                let objective_nodes = exercise
                    .as_ref()
                    .and_then(|exercise| match &exercise.prompt_contract {
                        ExerciseContract::SyntaxObjective { requirements, .. } => Some(
                            requirements
                                .iter()
                                .filter_map(|requirement| {
                                    requirement.selector().resolve(&formula.tree).ok()
                                })
                                .collect::<Vec<_>>(),
                        ),
                        _ => None,
                    })
                    .unwrap_or_default();
                let objective_overlays =
                    objective_overlay_rects(&formula.tree, &formula.layout, &objective_nodes);
                formula_viewport(
                    ui,
                    &mut runtime.renderer,
                    &formula.layout,
                    &mut app.formula_interaction,
                    app.tokens,
                    runtime.settings.formula_scale,
                    runtime.settings.tooltip_delay_ms,
                    hints_enabled,
                    &objective_overlays,
                    &runtime.settings.shortcuts.previous_region,
                    &runtime.settings.shortcuts.next_region,
                    &runtime.settings.shortcuts.reference,
                )
            }
            None => {
                ui.colored_label(
                    app.tokens.error,
                    "The native renderer did not produce this exercise. No fallback was substituted.",
                );
                return None;
            }
        }
    };
    let inspector = match output {
        Ok(output) => {
            if let Some(node) = output.hint_node {
                let result = app.runtime.record_region_hint(node);
                app.report(result);
            }
            if output.open_reference {
                let fragment = output
                    .inspector
                    .as_ref()
                    .map(|item| item.original_fragment.clone());
                app.open_reference(fragment);
                return None;
            }
            output.inspector
        }
        Err(error) => {
            app.runtime.user_error = Some(error.to_string());
            return None;
        }
    };

    Some(inspector)
}

fn response_and_editor(app: &mut TutorApp, ui: &mut Ui, session: &tutor_core::SessionModel) {
    let feedback_rect = ui.allocate_space(egui::vec2(ui.available_width(), 86.0)).1;
    ui.scope_builder(egui::UiBuilder::new().max_rect(feedback_rect), |ui| {
        feedback_panel(ui, app.runtime.feedback(), app.tokens);
    });
    ui.add_space(8.0);
    answer_editor(app, ui, session);
}

pub(super) fn objective_panel(app: &TutorApp, ui: &mut Ui, exercise: &Exercise) {
    match &exercise.prompt_contract {
        ExerciseContract::VisualReconstruction => {}
        ExerciseContract::SyntaxObjective {
            instruction,
            requirements,
        } => {
            egui::Frame::new()
                .fill(app.tokens.panel)
                .stroke(Stroke::new(1.0, app.tokens.border))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.spacing_mut().interact_size.y = 20.0;
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("SOURCE OBJECTIVE")
                                .size(12.0)
                                .strong()
                                .color(app.tokens.accent_warm),
                        );
                        ui.label(instruction);
                    });
                    let requirements = requirements
                        .iter()
                        .map(|requirement| requirement.label())
                        .collect::<Vec<_>>()
                        .join("; ");
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(format!("Required here: {requirements}"))
                                .size(14.0),
                        );
                        ui.label(
                            egui::RichText::new(
                                "· Amber outline = teaching overlay, not rendered notation.",
                            )
                            .size(13.0)
                            .color(app.tokens.muted_text),
                        );
                    });
                });
        }
        ExerciseContract::ExactSource { instruction } => {
            egui::Frame::new()
                .fill(app.tokens.panel)
                .stroke(Stroke::new(1.0, app.tokens.border))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.spacing_mut().interact_size.y = 20.0;
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("EXACT-SOURCE DRILL")
                                .size(12.0)
                                .strong()
                                .color(app.tokens.accent_warm),
                        );
                        ui.label(instruction);
                    });
                    ui.label(
                        egui::RichText::new("Canonical source to transcribe")
                            .size(13.0)
                            .color(app.tokens.muted_text),
                    );
                    egui::ScrollArea::horizontal()
                        .id_salt(("exact-source", exercise.id.as_str()))
                        .max_height(34.0)
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(&exercise.canonical_latex)
                                    .monospace()
                                    .size(15.0),
                            );
                        });
                });
        }
    }
}

pub(super) fn inspector_panel(
    app: &TutorApp,
    ui: &mut Ui,
    inspector: Option<&FormulaInspector>,
    enabled: bool,
) {
    let rect = ui.allocate_space(egui::vec2(ui.available_width(), 74.0)).1;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        egui::Frame::new()
            .fill(app.tokens.panel)
            .stroke(Stroke::new(1.0, app.tokens.border))
            .corner_radius(5.0)
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                match inspector {
                    Some(item) => {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&item.display_name);
                        ui.monospace(&item.original_fragment);
                    });
                    ui.label(
                        egui::RichText::new(&item.explanation)
                            .size(14.0)
                            .color(app.tokens.muted_text),
                    );
                    if let Some(expanded) = &item.expanded_fragment {
                        ui.label(
                            egui::RichText::new(format!("Primitive form: {expanded}"))
                                .monospace()
                                .size(13.0)
                                .color(app.tokens.muted_text),
                        );
                    }
                    }
                    None if enabled => {
                    ui.strong("Inspect the formula");
                    ui.label(
                        egui::RichText::new(
                            "Hover a region, or focus the formula and use Alt+Left or Alt+Right. F1 opens its reference.",
                        )
                        .size(14.0)
                        .color(app.tokens.muted_text),
                    );
                    }
                    None => {
                    ui.strong("Independent production");
                    ui.label(
                        egui::RichText::new(
                            "Region inspection is unavailable for this prompt. The rendered formula remains keyboard focusable.",
                        )
                        .size(14.0)
                        .color(app.tokens.muted_text),
                    );
                    }
                }
            });
    });
}

fn answer_editor(app: &mut TutorApp, ui: &mut Ui, session: &tutor_core::SessionModel) {
    ui.label(egui::RichText::new("LaTeX source").size(14.0).strong());
    let mut answer = session.answer.clone();
    let enabled = matches!(
        session.phase,
        SessionPhase::PromptShown | SessionPhase::AnswerEditing | SessionPhase::Incorrect
    );
    let diagnostic_span = match app.runtime.feedback() {
        Some(crate::Feedback::Incorrect { learner_span, .. }) => *learner_span,
        _ => None,
    };
    let response = latex_editor(
        ui,
        &mut answer,
        "latex-answer",
        enabled,
        diagnostic_span,
        app.tokens,
    );
    if response.changed() {
        bound_source(&mut answer, tutor_latex::DEFAULT_MAX_INPUT_BYTES);
        let result = app.runtime.answer_changed(answer);
        app.report(result);
    }

    let focus_key = format!(
        "production:{}:{}",
        session.plan.session_id,
        session
            .current_exercise()
            .map_or("none", |exercise| exercise.exercise_id.as_str())
    );
    if enabled && app.answer_focus_key.as_deref() != Some(&focus_key) {
        response.request_focus();
        app.answer_focus_key = Some(focus_key);
    }

    let shortcut_action = if session.phase == SessionPhase::FeedbackShown {
        let advance = consume_shortcut(
            ui.ctx(),
            &app.runtime.settings().shortcuts.submit_and_advance,
        ) || consume_shortcut(ui.ctx(), &app.runtime.settings().shortcuts.submit);
        advance.then_some(EditorAction::Advance)
    } else if response.has_focus() && enabled {
        if consume_shortcut(
            ui.ctx(),
            &app.runtime.settings().shortcuts.submit_and_advance,
        ) {
            Some(EditorAction::SubmitAndAdvance)
        } else if consume_shortcut(ui.ctx(), &app.runtime.settings().shortcuts.submit) {
            Some(EditorAction::Submit)
        } else {
            None
        }
    } else {
        None
    };
    if let Some(action) = shortcut_action {
        run_editor_action(app, action);
        return;
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(match session.phase {
                SessionPhase::FeedbackShown => format!(
                    "{} or {} to continue",
                    app.runtime.settings().shortcuts.submit,
                    app.runtime.settings().shortcuts.submit_and_advance
                ),
                _ => format!(
                    "Enter adds a line. {} checks your answer.",
                    app.runtime.settings().shortcuts.submit
                ),
            })
            .size(13.0)
            .color(app.tokens.muted_text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (label, enabled, action) = match session.phase {
                SessionPhase::Submitted => ("Checking structure", false, None),
                SessionPhase::FeedbackShown => ("Continue", true, Some(EditorAction::Advance)),
                _ => ("Check answer", enabled, Some(EditorAction::Submit)),
            };
            if primary_button(ui, label, 154.0, enabled, app.tokens).clicked()
                && let Some(action) = action
            {
                run_editor_action(app, action);
            }
        });
    });
}

#[derive(Clone, Copy)]
enum EditorAction {
    Submit,
    SubmitAndAdvance,
    Advance,
}

fn run_editor_action(app: &mut TutorApp, action: EditorAction) {
    let result = match action {
        EditorAction::Submit => app.runtime.submit(false),
        EditorAction::SubmitAndAdvance => app.runtime.submit(true),
        EditorAction::Advance => app.runtime.advance(),
    };
    app.report(result);
}

fn handle_session_shortcuts(
    app: &mut TutorApp,
    context: &egui::Context,
    session: &tutor_core::SessionModel,
) {
    if consume_shortcut(context, &app.runtime.settings().shortcuts.pause) {
        if app.hint_panel_open || app.session_overflow_open {
            app.hint_panel_open = false;
            app.session_overflow_open = false;
        } else {
            let result = app.runtime.toggle_pause();
            app.report(result);
        }
    }
    if consume_shortcut(context, &app.runtime.settings().shortcuts.guide)
        && guide_allowed(app, session)
    {
        app.hint_panel_open = true;
        let result = app.runtime.toggle_guide();
        app.report(result);
    }
}

fn paused(app: &mut TutorApp, ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(80.0);
        ui.heading("Session paused");
        ui.label(
            egui::RichText::new("Prompt timing and guide-free response time are stopped.")
                .color(app.tokens.muted_text),
        );
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            if ui.button("Resume").clicked() {
                let result = app.runtime.toggle_pause();
                app.report(result);
            }
            if ui.button("Leave session").clicked() {
                app.request_leave_to(AppRoute::Home);
            }
        });
    });
}

fn hint_drawer(app: &mut TutorApp, context: &egui::Context, session: &tutor_core::SessionModel) {
    let rect = context.content_rect();
    let position = egui::pos2(rect.right() - 364.0, rect.top() + 76.0);
    egui::Area::new("session-hint-drawer".into())
        .order(egui::Order::Foreground)
        .fixed_pos(position)
        .show(context, |ui| {
            egui::Frame::new()
                .fill(app.tokens.surface)
                .stroke(Stroke::new(1.0, app.tokens.border))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(316.0);
                    ui.horizontal(|ui| {
                        ui.heading("Hint");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Close").clicked() {
                                app.hint_panel_open = false;
                            }
                        });
                    });
                    if session.plan.mode == Mode::Challenge
                        && !app.runtime.challenge_hints_enabled()
                    {
                        ui.label("Hints are disabled for a clean challenge run.");
                        ui.label(
                            egui::RichText::new(
                                "Enabling assistance changes this run from clean to assisted when a hint is used.",
                            )
                            .size(14.0)
                            .color(app.tokens.muted_text),
                        );
                        if ui.button("Enable assisted hints").clicked() {
                            app.runtime.enable_challenge_hints();
                        }
                        return;
                    }
                    if !guide_allowed(app, session) {
                        ui.label("Source-revealing hints are unavailable for this prompt.");
                        return;
                    }
                    if !app.runtime.guide_visible {
                        ui.label("Reveal the canonical source for the whole expression.");
                        if ui.button("Show whole guide").clicked() {
                            let result = app.runtime.toggle_guide();
                            app.report(result);
                        }
                    } else {
                        whole_guide(app, ui);
                        if ui.button("Hide whole guide").clicked() {
                            let result = app.runtime.toggle_guide();
                            app.report(result);
                        }
                    }
                    if session.plan.mode == Mode::Tutorial && app.runtime.tutorial_ready() {
                        ui.separator();
                        if ui.button("Fill Answer").clicked() {
                            let result = app.runtime.fill_answer();
                            app.report(result);
                            app.hint_panel_open = false;
                        }
                    }
                });
        });
}

fn whole_guide(app: &TutorApp, ui: &mut Ui) {
    let Some(source) = app
        .runtime
        .current_exercise()
        .map(|exercise| exercise.canonical_latex.clone())
    else {
        return;
    };
    ui.label(highlighted_source(&source, app.tokens));
    if ui.small_button("Copy source").clicked() {
        ui.ctx().copy_text(source);
    }
}

fn hints_enabled(app: &TutorApp, session: &tutor_core::SessionModel) -> bool {
    match session.plan.mode {
        Mode::Tutorial | Mode::Learning | Mode::FocusPractice => true,
        Mode::Challenge => app.runtime.challenge_hints_enabled(),
        Mode::Endless => session.plan.endless_variant == EndlessVariant::Practice,
    }
}

fn guide_allowed(app: &TutorApp, session: &tutor_core::SessionModel) -> bool {
    hints_enabled(app, session) && app.runtime.tutorial_hover_allowed()
}

fn session_title(app: &TutorApp, session: &tutor_core::SessionModel) -> String {
    session
        .plan
        .lesson_id
        .as_ref()
        .and_then(|id| app.runtime.catalog().lesson(id))
        .map(|lesson| lesson.title.clone())
        .unwrap_or_else(|| mode_name(session.plan.mode).to_owned())
}

fn progress_fraction(current: usize, total: usize) -> f32 {
    if total == 0 {
        0.0
    } else {
        current as f32 / total as f32
    }
}

fn format_duration(milliseconds: u64) -> String {
    let seconds = milliseconds / 1_000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub(super) fn bound_source(source: &mut String, maximum: usize) {
    if source.len() <= maximum {
        return;
    }
    let mut boundary = maximum;
    while boundary > 0 && !source.is_char_boundary(boundary) {
        boundary -= 1;
    }
    source.truncate(boundary);
}
