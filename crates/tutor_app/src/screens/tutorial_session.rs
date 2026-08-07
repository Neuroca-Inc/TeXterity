use egui::{TextEdit, Ui};
use tutor_content::TutorialStep;

use super::page_title;
use crate::widgets::formula_viewport;
use crate::{TutorApp, TutorialStage};

pub(super) fn prelude(app: &mut TutorApp, ui: &mut Ui) {
    let Some(state) = app.runtime.tutorial_state().cloned() else {
        return;
    };
    page_title(
        ui,
        "Guided introduction",
        "Read the construct, inspect a complete example, then restore its source before production practice.",
    );
    match state.stage {
        TutorialStage::Explain => explain(app, ui),
        TutorialStage::Demonstrate => demonstrate(app, ui),
        TutorialStage::CompleteFragment => complete_fragment(app, ui, state.fragment_answer),
        TutorialStage::Production => {}
    }
    ui.add_space(12.0);
    ui.small("The production answer field remains disabled until these guided steps are complete; prelude time is excluded from response timing.");
}

fn explain(app: &mut TutorApp, ui: &mut Ui) {
    if let Some(TutorialStep::Explain { command, text }) =
        app.runtime.tutorial_step(TutorialStage::Explain).cloned()
    {
        ui.heading(command);
        ui.label(text);
    }
    if ui.button("Continue to demonstration").clicked() {
        let result = app.runtime.advance_tutorial_prelude();
        app.report(result);
    }
}

fn demonstrate(app: &mut TutorApp, ui: &mut Ui) {
    if let Some(TutorialStep::Demonstrate { latex, text }) = app
        .runtime
        .tutorial_step(TutorialStage::Demonstrate)
        .cloned()
    {
        ui.label(text);
        tutorial_formula(app, ui, &latex);
        ui.monospace(&latex);
    }
    if ui.button("Try the missing fragment").clicked() {
        let result = app.runtime.advance_tutorial_prelude();
        app.report(result);
    }
}

fn complete_fragment(app: &mut TutorApp, ui: &mut Ui, mut answer: String) {
    if let Some(TutorialStep::CompleteFragment {
        latex,
        missing_selector,
        ..
    }) = app
        .runtime
        .tutorial_step(TutorialStage::CompleteFragment)
        .cloned()
    {
        ui.label("Type the source fragment that recreates this demonstrated structure.");
        tutorial_formula(app, ui, &latex);
        if let Some(template) = missing_source_template(&latex, &missing_selector) {
            ui.label("Complete this source:");
            ui.monospace(template);
        }
    }
    let response = ui.add(
        TextEdit::singleline(&mut answer)
            .font(egui::TextStyle::Monospace)
            .desired_width(f32::INFINITY)
            .hint_text("Missing LaTeX fragment"),
    );
    if response.changed() {
        bound_source(&mut answer, tutor_latex::DEFAULT_MAX_INPUT_BYTES);
        let result = app.runtime.tutorial_fragment_changed(answer);
        app.report(result);
    }
    if let Some(error) = app
        .runtime
        .tutorial_state()
        .and_then(|tutorial| tutorial.fragment_error.as_deref())
    {
        ui.colored_label(app.tokens.error, error);
    }
    let submit = ui.button("Check fragment").clicked()
        || (response.has_focus() && ui.ctx().input(|input| input.key_pressed(egui::Key::Enter)));
    if submit && let Err(error) = app.runtime.submit_tutorial_fragment() {
        app.runtime.user_error = Some(error.user_message());
    }
}

fn tutorial_formula(app: &mut TutorApp, ui: &mut Ui, source: &str) {
    let profile = app
        .runtime
        .current_exercise()
        .map(|exercise| exercise.notation_profile.clone());
    let result = app.prepare_reference(source, profile.as_deref());
    app.report(result);
    let Some(preview) = app.reference_preview.as_ref() else {
        return;
    };
    let result = formula_viewport(
        ui,
        &mut app.runtime.renderer,
        &preview.layout,
        &mut app.reference_interaction,
        app.tokens,
        app.runtime.settings.formula_scale,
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

fn missing_source_template(source: &str, selector: &str) -> Option<String> {
    let tree = tutor_latex::parse(source).ok()?;
    let node_id = tutor_latex::NodeSelector::new(selector)
        .ok()?
        .resolve(&tree)
        .ok()?;
    let span = tree.node(node_id)?.original_span;
    let mut template = source.get(..span.start)?.to_owned();
    template.push_str("⟦ … ⟧");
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
            Some("x⟦ … ⟧")
        );
    }
}
