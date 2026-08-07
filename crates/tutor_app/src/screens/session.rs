use egui::{Color32, TextEdit, Ui};
use tutor_core::{EndlessVariant, Mode, SessionPhase};

use crate::TutorApp;
use crate::planner::mode_name;
use crate::screens::page_title;
use crate::widgets::{feedback_panel, formula_viewport, highlighted_source, status_pill};

pub(crate) fn session(app: &mut TutorApp, ui: &mut Ui) {
    let Some(session) = app.runtime.model().session.clone() else {
        page_title(
            ui,
            "Session unavailable",
            "Return home and start a new session.",
        );
        return;
    };
    handle_session_shortcuts(app, ui.ctx(), &session);
    if session.phase == SessionPhase::Paused {
        paused(app, ui);
        return;
    }
    let title = session_title(app, &session);
    let total = session.plan.exercises.len();
    let current = session.current_index.saturating_add(1);
    ui.horizontal_wrapped(|ui| {
        ui.heading(title);
        status_pill(ui, &format!("{current} / {total}"), app.tokens.accent);
        if session.plan.mode.is_scored() {
            status_pill(
                ui,
                &format!("{} points", session.score.total),
                app.tokens.accent_warm,
            );
            status_pill(
                ui,
                &format!("streak {}", session.score.clean_streak),
                app.tokens.success,
            );
            status_pill(
                ui,
                &format!(
                    "elapsed {}",
                    format_duration(app.runtime.active_session_ms())
                ),
                app.tokens.accent,
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
        }
    });
    ui.add(egui::ProgressBar::new(progress_fraction(current, total)).show_percentage());
    if session.plan.mode == Mode::FocusPractice && current == 1 {
        for recommendation in app.runtime.focus_recommendations() {
            ui.small(format!(
                "Focus: {} — {}",
                recommendation.skill_id,
                recommendation.reason.explanation()
            ));
        }
    }

    if let Some(label) = app.runtime.tutorial_phase_label() {
        status_pill(ui, label, app.tokens.accent);
    }
    if !app.runtime.tutorial_ready() {
        super::tutorial_session::prelude(app, ui);
        return;
    }

    let hints_enabled = hints_enabled(app, &session) && app.runtime.tutorial_hover_allowed();
    let exercise_id = session
        .current_exercise()
        .map(|exercise| exercise.exercise_id.clone());
    if app.interaction_exercise != exercise_id {
        app.formula_interaction.reset();
        app.interaction_exercise = exercise_id;
    }
    let output = {
        let runtime = &mut app.runtime;
        match runtime.formula.as_ref() {
            Some(formula) => formula_viewport(
                ui,
                &mut runtime.renderer,
                &formula.layout,
                &mut app.formula_interaction,
                app.tokens,
                runtime.settings.formula_scale,
                runtime.settings.tooltip_delay_ms,
                hints_enabled,
                &runtime.settings.shortcuts.previous_region,
                &runtime.settings.shortcuts.next_region,
                &runtime.settings.shortcuts.reference,
            ),
            None => {
                ui.colored_label(
                    app.tokens.error,
                    "The native renderer did not produce this exercise. No fallback was substituted.",
                );
                return;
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
                let fragment = app.runtime.formula.as_ref().and_then(|formula| {
                    app.formula_interaction
                        .selected(&formula.layout)
                        .map(|region| region.metadata.tooltip.original_fragment.clone())
                });
                app.open_reference(fragment);
                return;
            }
        }
        Err(error) => {
            app.runtime.user_error = Some(error.to_string());
            return;
        }
    }

    guide_controls(app, ui, &session);
    if app.runtime.guide_visible {
        whole_guide(app, ui);
    }
    ui.add_space(8.0);
    let feedback_rect = ui.allocate_space(egui::vec2(ui.available_width(), 112.0)).1;
    ui.scope_builder(egui::UiBuilder::new().max_rect(feedback_rect), |ui| {
        feedback_panel(ui, app.runtime.feedback(), app.tokens);
    });
    diagnostic_source(app, ui);
    answer_input(app, ui, &session);
    action_row(app, ui, &session);
}

fn handle_session_shortcuts(
    app: &mut TutorApp,
    context: &egui::Context,
    session: &tutor_core::SessionModel,
) {
    let (escape, guide) = context.input(|input| {
        (
            crate::settings::shortcut_pressed(input, &app.runtime.settings().shortcuts.pause),
            crate::settings::shortcut_pressed(input, &app.runtime.settings().shortcuts.guide),
        )
    });
    if escape {
        let result = app.runtime.toggle_pause();
        app.report(result);
    }
    if guide && guide_allowed(app, session) {
        let result = app.runtime.toggle_guide();
        app.report(result);
    }
}

fn paused(app: &mut TutorApp, ui: &mut Ui) {
    page_title(
        ui,
        "Session paused",
        "Prompt timing and guide-free response time are stopped.",
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button("Resume").clicked() {
            let result = app.runtime.toggle_pause();
            app.report(result);
        }
        if ui.button("Leave session").clicked() {
            app.leave_confirmation = true;
        }
    });
}

fn guide_controls(app: &mut TutorApp, ui: &mut Ui, session: &tutor_core::SessionModel) {
    ui.horizontal_wrapped(|ui| {
        if session.plan.mode == Mode::Challenge && !app.runtime.challenge_hints_enabled {
            if ui.button("Enable assisted hints").clicked() {
                app.runtime.enable_challenge_hints();
            }
            ui.small("Hints are off by default; enabling them marks the run assisted when used.");
        } else if guide_allowed(app, session) {
            let label = if app.runtime.guide_visible {
                "Hide Guide"
            } else {
                "Show Guide"
            };
            if ui.button(label).clicked() {
                let result = app.runtime.toggle_guide();
                app.report(result);
            }
        }
        if session.plan.mode == Mode::Tutorial && ui.button("Fill Answer").clicked() {
            let result = app.runtime.fill_answer();
            app.report(result);
        }
        if !hints_enabled(app, session) {
            status_pill(ui, "Hints disabled", app.tokens.muted_text);
        }
    });
}

fn whole_guide(app: &mut TutorApp, ui: &mut Ui) {
    let Some(source) = app
        .runtime
        .current_exercise()
        .map(|exercise| exercise.canonical_latex.clone())
    else {
        return;
    };
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Whole-expression guide");
            if ui.small_button("Copy").clicked() {
                ui.ctx().copy_text(source.clone());
            }
        });
        ui.label(highlighted_source(&source, app.tokens));
        ui.small("The guide never inserts source into the answer unless Tutorial's Fill Answer is chosen.");
    });
}

fn answer_input(app: &mut TutorApp, ui: &mut Ui, session: &tutor_core::SessionModel) {
    ui.label("Your LaTeX source");
    let mut answer = session.answer.clone();
    let enabled = matches!(
        session.phase,
        SessionPhase::PromptShown | SessionPhase::AnswerEditing | SessionPhase::Incorrect
    );
    let response = ui.add_enabled(
        enabled,
        TextEdit::singleline(&mut answer)
            .id_salt("latex-answer")
            .font(egui::TextStyle::Monospace)
            .desired_width(f32::INFINITY)
            .hint_text(r"Type source, for example x^{2}"),
    );
    if response.changed() {
        bound_source(&mut answer, tutor_latex::DEFAULT_MAX_INPUT_BYTES);
        let result = app.runtime.answer_changed(answer);
        app.report(result);
    }
    if matches!(session.phase, SessionPhase::PromptShown) {
        response.request_focus();
    }
    let (submit, submit_and_advance) = ui.ctx().input(|input| {
        (
            crate::settings::shortcut_pressed(input, &app.runtime.settings().shortcuts.submit),
            crate::settings::shortcut_pressed(
                input,
                &app.runtime.settings().shortcuts.submit_and_advance,
            ),
        )
    });
    if (submit || submit_and_advance) && response.has_focus() && enabled {
        let result = app.runtime.submit(submit_and_advance);
        app.report(result);
    } else if submit && session.phase == SessionPhase::FeedbackShown {
        let result = app.runtime.advance();
        app.report(result);
    }
}

fn action_row(app: &mut TutorApp, ui: &mut Ui, session: &tutor_core::SessionModel) {
    let submit = app.runtime.settings().shortcuts.submit.clone();
    let submit_and_advance = app.runtime.settings().shortcuts.submit_and_advance.clone();
    let pause = app.runtime.settings().shortcuts.pause.clone();
    ui.horizontal_wrapped(|ui| {
        match session.phase {
            SessionPhase::Submitted => {
                ui.add_enabled(false, egui::Button::new("Checking structure…"));
            }
            SessionPhase::FeedbackShown => {
                if ui.button(format!("Next · {submit}")).clicked() {
                    let result = app.runtime.advance();
                    app.report(result);
                }
            }
            _ => {
                if ui.button(format!("Submit · {submit}")).clicked() {
                    let result = app.runtime.submit(false);
                    app.report(result);
                }
                if ui
                    .button(format!("Submit & advance · {submit_and_advance}"))
                    .clicked()
                {
                    let result = app.runtime.submit(true);
                    app.report(result);
                }
            }
        }
        if session.plan.mode == Mode::Endless && ui.button("Finish Endless").clicked() {
            let result = app.runtime.finish_endless();
            app.report(result);
        }
        if ui.button(format!("Pause · {pause}")).clicked() {
            let result = app.runtime.toggle_pause();
            app.report(result);
        }
    });
}

fn diagnostic_source(app: &TutorApp, ui: &mut Ui) {
    let Some(crate::Feedback::Incorrect {
        learner_span: Some((start, end)),
        ..
    }) = app.runtime.feedback()
    else {
        return;
    };
    let Some(answer) = app
        .runtime
        .model()
        .session
        .as_ref()
        .map(|session| session.answer.as_str())
    else {
        return;
    };
    let (Some(before), Some(problem), Some(after)) = (
        answer.get(..*start),
        answer.get(*start..*end),
        answer.get(*end..),
    ) else {
        return;
    };
    let mut job = egui::text::LayoutJob::default();
    let normal = egui::TextFormat {
        font_id: egui::FontId::monospace(14.0),
        color: app.tokens.muted_text,
        ..Default::default()
    };
    let problem_format = egui::TextFormat {
        color: Color32::WHITE,
        background: app.tokens.error,
        ..normal.clone()
    };
    job.append(before, 0.0, normal.clone());
    job.append(problem, 0.0, problem_format);
    job.append(after, 0.0, normal);
    ui.horizontal_wrapped(|ui| {
        ui.small("Localized mismatch:");
        ui.label(job);
    });
}

fn hints_enabled(app: &TutorApp, session: &tutor_core::SessionModel) -> bool {
    match session.plan.mode {
        Mode::Tutorial | Mode::Learning | Mode::FocusPractice => true,
        Mode::Challenge => app.runtime.challenge_hints_enabled,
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

fn bound_source(source: &mut String, maximum: usize) {
    if source.len() <= maximum {
        return;
    }
    let mut boundary = maximum;
    while boundary > 0 && !source.is_char_boundary(boundary) {
        boundary -= 1;
    }
    source.truncate(boundary);
}
