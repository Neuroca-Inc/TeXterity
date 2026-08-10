use egui::{Align, Layout, Stroke, Ui};
use tutor_content::TutorialStep;

use crate::settings::consume_shortcut;
use crate::widgets::{FormulaInspector, formula_viewport, latex_editor, primary_button};
use crate::{TutorApp, TutorialStage};

pub(super) fn prelude(app: &mut TutorApp, ui: &mut Ui) {
    let Some(state) = app.runtime.tutorial_state().cloned() else {
        return;
    };
    match state.stage {
        TutorialStage::Explain | TutorialStage::Demonstrate => lesson_brief(app, ui),
        TutorialStage::CompleteFragment => complete_fragment(app, ui, state.fragment_answer),
        TutorialStage::Production => {}
    }
}

fn lesson_brief(app: &mut TutorApp, ui: &mut Ui) {
    let explanation =
        app.runtime
            .tutorial_step(TutorialStage::Explain)
            .and_then(|step| match step {
                TutorialStep::Explain { command, text } => Some((command.clone(), text.clone())),
                _ => None,
            });
    let demonstration = app
        .runtime
        .tutorial_step(TutorialStage::Demonstrate)
        .and_then(|step| match step {
            TutorialStep::Demonstrate { latex, text } => Some((latex.clone(), text.clone())),
            _ => None,
        });

    egui::Frame::new()
        .fill(app.tokens.panel)
        .stroke(Stroke::new(1.0, app.tokens.border))
        .corner_radius(5.0)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                egui::RichText::new("LESSON BRIEF")
                    .size(12.0)
                    .strong()
                    .color(app.tokens.accent),
            );
            if let Some((command, text)) = &explanation {
                ui.horizontal_wrapped(|ui| {
                    ui.monospace(command);
                    ui.label(text);
                });
            }
            if let Some((_, text)) = &demonstration {
                ui.label(
                    egui::RichText::new(text)
                        .size(14.0)
                        .color(app.tokens.muted_text),
                );
            }
        });
    ui.add_space(8.0);

    if let Some(exercise) = app.runtime.current_exercise() {
        super::session::objective_panel(app, ui, exercise);
        if !matches!(
            exercise.prompt_contract,
            tutor_content::ExerciseContract::VisualReconstruction
        ) {
            ui.add_space(8.0);
        }
    }

    let inspector = demonstration
        .as_ref()
        .and_then(|(latex, _)| tutorial_formula(app, ui, latex));
    if demonstration.is_none() {
        empty_formula_surface(app, ui, "This lesson begins with a source explanation.");
    }
    super::session::inspector_panel(app, ui, inspector.as_ref(), true);
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(
                "The prompt clock starts only after the guided source step is complete.",
            )
            .size(13.0)
            .color(app.tokens.muted_text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if primary_button(ui, "Try it", 150.0, true, app.tokens).clicked() {
                advance_to_fragment(app);
            }
        });
    });
}

fn complete_fragment(app: &mut TutorApp, ui: &mut Ui, mut answer: String) {
    let fragment = app
        .runtime
        .tutorial_step(TutorialStage::CompleteFragment)
        .and_then(|step| match step {
            TutorialStep::CompleteFragment {
                latex,
                missing_selector,
                ..
            } => Some((latex.clone(), missing_selector.clone())),
            _ => None,
        });

    ui.label(
        egui::RichText::new("RESTORE THE SOURCE")
            .size(12.0)
            .strong()
            .color(app.tokens.accent),
    );
    ui.label("Type the fragment that recreates the highlighted structure.");
    ui.add_space(6.0);

    let inspector = fragment
        .as_ref()
        .and_then(|(latex, _)| tutorial_formula(app, ui, latex));
    super::session::inspector_panel(app, ui, inspector.as_ref(), true);
    ui.add_space(8.0);

    if let Some((latex, selector)) = &fragment
        && let Some(template) = missing_source_template(latex, selector)
    {
        ui.label(
            egui::RichText::new("Complete this source")
                .size(14.0)
                .strong(),
        );
        egui::Frame::new()
            .fill(app.tokens.panel)
            .stroke(Stroke::new(1.0, app.tokens.border))
            .corner_radius(4.0)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.monospace(template);
            });
    }

    ui.label(egui::RichText::new("Missing fragment").size(14.0).strong());
    let response = latex_editor(
        ui,
        &mut answer,
        "tutorial-fragment-answer",
        true,
        None,
        app.tokens,
    );
    if response.changed() {
        super::session::bound_source(&mut answer, tutor_latex::DEFAULT_MAX_INPUT_BYTES);
        let result = app.runtime.tutorial_fragment_changed(answer);
        app.report(result);
    }

    let focus_key = app
        .runtime
        .model()
        .session
        .as_ref()
        .map(|session| format!("fragment:{}", session.plan.session_id))
        .unwrap_or_else(|| "fragment:none".to_owned());
    if app.answer_focus_key.as_deref() != Some(&focus_key) {
        response.request_focus();
        app.answer_focus_key = Some(focus_key);
    }

    let error = app
        .runtime
        .tutorial_state()
        .and_then(|tutorial| tutorial.fragment_error.clone());
    let feedback_rect = ui.allocate_space(egui::vec2(ui.available_width(), 54.0)).1;
    ui.scope_builder(egui::UiBuilder::new().max_rect(feedback_rect), |ui| {
        if let Some(error) = error {
            ui.colored_label(app.tokens.error, error);
        } else {
            ui.label(
                egui::RichText::new("Enter adds a line. Ctrl+Enter checks the fragment.")
                    .size(13.0)
                    .color(app.tokens.muted_text),
            );
        }
    });

    let shortcut = response.has_focus()
        && consume_shortcut(ui.ctx(), &app.runtime.settings().shortcuts.submit);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("This source gate is required before production practice.")
                .size(13.0)
                .color(app.tokens.muted_text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let clicked = primary_button(ui, "Check fragment", 150.0, true, app.tokens).clicked();
            if clicked || shortcut {
                submit_fragment(app);
            }
        });
    });
}

fn submit_fragment(app: &mut TutorApp) {
    match app.runtime.submit_tutorial_fragment() {
        Ok(_) => app.play_pending_sound(),
        Err(error) => app.runtime.user_error = Some(error.user_message()),
    }
}

fn advance_to_fragment(app: &mut TutorApp) {
    for _ in 0..2 {
        let stage = app.runtime.tutorial_state().map(|state| state.stage);
        if !matches!(
            stage,
            Some(TutorialStage::Explain | TutorialStage::Demonstrate)
        ) {
            break;
        }
        if let Err(error) = app.runtime.advance_tutorial_prelude() {
            app.runtime.user_error = Some(error.user_message());
            break;
        }
    }
}

fn tutorial_formula(app: &mut TutorApp, ui: &mut Ui, source: &str) -> Option<FormulaInspector> {
    let profile = app
        .runtime
        .current_exercise()
        .map(|exercise| exercise.notation_profile.clone());
    let result = app.prepare_reference(source, profile.as_deref());
    app.report(result);
    let preview = app.reference_preview.as_ref()?;
    let output = formula_viewport(
        ui,
        &mut app.runtime.renderer,
        &preview.layout,
        &mut app.reference_interaction,
        app.tokens,
        app.runtime.settings.formula_scale,
        0,
        true,
        &[],
        &app.runtime.settings.shortcuts.previous_region,
        &app.runtime.settings.shortcuts.next_region,
        &app.runtime.settings.shortcuts.reference,
    );
    match output {
        Ok(output) => {
            if output.open_reference {
                app.open_reference(
                    output
                        .inspector
                        .as_ref()
                        .map(|item| item.original_fragment.clone()),
                );
            }
            output.inspector
        }
        Err(error) => {
            app.runtime.user_error = Some(error.to_string());
            None
        }
    }
}

fn empty_formula_surface(app: &TutorApp, ui: &mut Ui, message: &str) {
    egui::Frame::new()
        .fill(app.tokens.editor)
        .stroke(Stroke::new(1.0, app.tokens.border))
        .corner_radius(5.0)
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            ui.set_min_height(130.0);
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new(message).color(app.tokens.muted_text));
            });
        });
}

fn missing_source_template(source: &str, selector: &str) -> Option<String> {
    let tree = tutor_latex::parse(source).ok()?;
    let node_id = tutor_latex::NodeSelector::new(selector)
        .ok()?
        .resolve(&tree)
        .ok()?;
    let span = tree.node(node_id)?.original_span;
    let mut template = source.get(..span.start)?.to_owned();
    template.push_str("[ missing source ]");
    template.push_str(source.get(span.end..)?);
    Some(template)
}

#[cfg(test)]
mod tests {
    use super::missing_source_template;

    #[test]
    fn fragment_template_blanks_the_selected_exact_source() {
        assert_eq!(
            missing_source_template("x^{2}", "span:1..5").as_deref(),
            Some("x[ missing source ]")
        );
    }
}
