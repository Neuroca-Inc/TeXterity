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
    feedback_panel, formula_viewport, highlighted_source, latex_editor, primary_button,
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
            ui.label(egui::RichText::new(title).size(19.0).strong());
            let mut context = mode_name(session.plan.mode).to_owned();
            if app.runtime.tutorial_ready()
                && let Some(phase) = app.runtime.tutorial_phase_label()
            {
                context.push_str("  ·  ");
                context.push_str(phase);
            }
            ui.label(
                egui::RichText::new(context)
                    .size(13.0)
                    .color(app.tokens.muted_text),
            );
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
            let guide_available = guide_allowed(app, session);
            let hints_available = guide_available || session.plan.mode == Mode::Challenge;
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
            if !guide_available && session.plan.mode != Mode::Challenge {
                ui.label(
                    egui::RichText::new("Hints off")
                        .size(12.0)
                        .color(app.tokens.muted_text),
                )
                .on_hover_text("This exercise is independent production.");
            }
            ui.label(format!("{current} / {total}"));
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
    ui.add_space(6.0);
}

fn production_workbench(app: &mut TutorApp, ui: &mut Ui, session: &tutor_core::SessionModel) {
    const ACTION_HEIGHT: f32 = 52.0;
    const FEEDBACK_HEIGHT: f32 = 48.0;
    const EDITOR_HEIGHT: f32 = 148.0;

    let hints_enabled = hints_enabled(app, session) && app.runtime.tutorial_hover_allowed();
    let exercise_id = session
        .current_exercise()
        .map(|exercise| exercise.exercise_id.clone());
    if app.interaction_exercise != exercise_id {
        app.formula_interaction.reset();
        app.interaction_exercise = exercise_id;
    }

    let exercise = app.runtime.current_exercise().cloned();
    let available_size = ui.available_size();
    let (workbench_rect, _) = ui.allocate_exact_size(available_size, egui::Sense::hover());
    let action_rect = egui::Rect::from_min_max(
        egui::pos2(
            workbench_rect.left(),
            workbench_rect.bottom() - ACTION_HEIGHT,
        ),
        workbench_rect.right_bottom(),
    );
    let feedback_rect = egui::Rect::from_min_max(
        egui::pos2(workbench_rect.left(), action_rect.top() - FEEDBACK_HEIGHT),
        egui::pos2(workbench_rect.right(), action_rect.top()),
    );
    let editor_rect = egui::Rect::from_min_max(
        egui::pos2(workbench_rect.left(), feedback_rect.top() - EDITOR_HEIGHT),
        egui::pos2(workbench_rect.right(), feedback_rect.top()),
    );
    let prompt_rect = egui::Rect::from_min_max(
        workbench_rect.left_top(),
        egui::pos2(workbench_rect.right(), editor_rect.top()),
    );

    let button_action = fixed_region(ui, action_rect, |ui| action_panel(app, ui, session));
    fixed_region(ui, feedback_rect, |ui| feedback_region(app, ui));
    let shortcut_action = fixed_region(ui, editor_rect, |ui| answer_region(app, ui, session));
    fixed_region(ui, prompt_rect, |ui| {
        let _ = prompt_surface(app, ui, exercise.as_ref(), hints_enabled);
    });
    if let Some(action) = button_action.or(shortcut_action) {
        run_editor_action(app, action);
    }
}

fn fixed_region<R>(ui: &mut Ui, rect: egui::Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.set_clip_rect(rect);
            add(ui)
        },
    )
    .inner
}

fn action_panel(
    app: &mut TutorApp,
    ui: &mut Ui,
    session: &tutor_core::SessionModel,
) -> Option<EditorAction> {
    let mut action = None;
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(0, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let shortcut = match session.phase {
                    SessionPhase::FeedbackShown => format!(
                        "{} continues",
                        app.runtime.settings().shortcuts.submit_and_advance
                    ),
                    _ => format!(
                        "{} checks  ·  {} checks and advances",
                        app.runtime.settings().shortcuts.submit,
                        app.runtime.settings().shortcuts.submit_and_advance
                    ),
                };
                ui.label(
                    egui::RichText::new(shortcut)
                        .size(13.0)
                        .color(app.tokens.muted_text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (label, enabled, requested) = match session.phase {
                        SessionPhase::Submitted => ("Checking structure", false, None),
                        SessionPhase::FeedbackShown => {
                            ("Continue", true, Some(EditorAction::Advance))
                        }
                        _ => (
                            "Check answer",
                            answer_enabled(session),
                            Some(EditorAction::Submit),
                        ),
                    };
                    if primary_button(ui, label, 154.0, enabled, app.tokens).clicked() {
                        action = requested;
                    }
                });
            });
        });
    action
}

fn feedback_region(app: &TutorApp, ui: &mut Ui) {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(0, 2))
        .show(ui, |ui| {
            feedback_panel(ui, app.runtime.feedback(), app.tokens);
        });
}

fn answer_region(
    app: &mut TutorApp,
    ui: &mut Ui,
    session: &tutor_core::SessionModel,
) -> Option<EditorAction> {
    let mut action = None;
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(0, 4))
        .show(ui, |ui| {
            action = answer_editor(app, ui, session);
        });
    action
}

fn prompt_surface(
    app: &mut TutorApp,
    ui: &mut Ui,
    exercise: Option<&Exercise>,
    hints_enabled: bool,
) -> Option<()> {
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
                let surface_id = ui
                    .id()
                    .with(("session-formula", session_formula_key(exercise)));
                formula_viewport(
                    ui,
                    surface_id,
                    &mut runtime.renderer,
                    &formula.layout,
                    &mut app.formula_interaction,
                    app.tokens,
                    ui.available_height(),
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
    match output {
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
        }
        Err(error) => {
            app.runtime.user_error = Some(error.to_string());
            return None;
        }
    }

    Some(())
}

fn session_formula_key(exercise: Option<&Exercise>) -> &str {
    exercise.map_or("missing", |exercise| exercise.id.as_str())
}

pub(super) fn objective_panel(app: &TutorApp, ui: &mut Ui, exercise: &Exercise) {
    match &exercise.prompt_contract {
        ExerciseContract::VisualReconstruction => {}
        ExerciseContract::SyntaxObjective {
            instruction,
            requirements,
        } => {
            let requirement_names = requirements
                .iter()
                .map(|requirement| requirement.label())
                .collect::<Vec<_>>()
                .join("; ");
            ui.horizontal_wrapped(|ui| {
                let label = ui.label(
                    egui::RichText::new("Objective")
                        .size(13.0)
                        .strong()
                        .color(app.tokens.accent_warm),
                );
                label.on_hover_text(format!(
                    "The amber outline marks where this source construct applies. Required syntax: {requirement_names}"
                ));
                ui.label(egui::RichText::new(instruction).size(15.0));
            });
        }
        ExerciseContract::ExactSource { instruction } => {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("Exact source")
                        .size(13.0)
                        .strong()
                        .color(app.tokens.accent_warm),
                );
                ui.label(egui::RichText::new(instruction).size(15.0));
            });
            egui::ScrollArea::horizontal()
                .id_salt(("exact-source", exercise.id.as_str()))
                .max_height(28.0)
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(&exercise.canonical_latex)
                            .monospace()
                            .size(15.0),
                    );
                });
        }
    }
}

fn answer_editor(
    app: &mut TutorApp,
    ui: &mut Ui,
    session: &tutor_core::SessionModel,
) -> Option<EditorAction> {
    ui.label(egui::RichText::new("LaTeX source").size(14.0).strong());
    let mut answer = session.answer.clone();
    let enabled = answer_enabled(session);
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
        consume_shortcut(
            ui.ctx(),
            &app.runtime.settings().shortcuts.submit_and_advance,
        )
        .then_some(EditorAction::Advance)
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
    shortcut_action
}

fn answer_enabled(session: &tutor_core::SessionModel) -> bool {
    matches!(
        session.phase,
        SessionPhase::PromptShown | SessionPhase::AnswerEditing | SessionPhase::Incorrect
    )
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
