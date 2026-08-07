use std::time::Duration;

use egui::{Align2, Color32, Id, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use tutor_latex::NodeId;
use tutor_renderer_ratex::{FormulaLayout, RatexEguiRenderer};

use crate::FormulaInteraction;
use crate::settings::shortcut_pressed;
use crate::theme::ThemeTokens;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FormulaWidgetOutput {
    pub hint_node: Option<NodeId>,
    pub open_reference: bool,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn formula_viewport(
    ui: &mut Ui,
    renderer: &mut RatexEguiRenderer,
    layout: &FormulaLayout,
    interaction: &mut FormulaInteraction,
    tokens: ThemeTokens,
    formula_scale: f32,
    tooltip_delay_ms: u64,
    hints_enabled: bool,
    previous_shortcut: &str,
    next_shortcut: &str,
    reference_shortcut: &str,
) -> Result<FormulaWidgetOutput, tutor_renderer_ratex::RenderError> {
    let font_size = 48.0 * formula_scale;
    let formula_size = Vec2::new(
        layout.metrics.width_em * font_size,
        layout.metrics.total_height_em() * font_size,
    );
    let desired = Vec2::new(
        ui.available_width().max(formula_size.x + 64.0),
        (formula_size.y + 80.0).max(220.0),
    );
    let mut output = FormulaWidgetOutput::default();
    egui::ScrollArea::horizontal()
        .id_salt("formula-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(desired, Sense::hover());
            let origin = Pos2::new(
                rect.center().x - formula_size.x / 2.0,
                rect.center().y - formula_size.y / 2.0,
            );
            let painter = ui.painter_at(rect);
            renderer.paint_at_size(&painter, origin, layout, font_size)?;

            let (shift, previous, next, reference) = ui.ctx().input(|input| {
                (
                    input.modifiers.shift,
                    shortcut_pressed(input, previous_shortcut),
                    shortcut_pressed(input, next_shortcut),
                    shortcut_pressed(input, reference_shortcut),
                )
            });
            if hints_enabled && previous {
                interaction.navigate(layout, -1);
            }
            if hints_enabled && next {
                interaction.navigate(layout, 1);
            }
            if !hints_enabled {
                interaction.clear_keyboard();
            }
            let pointer = hints_enabled
                .then(|| response.hover_pos())
                .flatten()
                .filter(|point| rect.contains(*point));
            let selected_node = interaction.update_pointer(
                layout,
                pointer,
                origin,
                font_size,
                shift,
                Duration::from_millis(tooltip_delay_ms),
            );
            if pointer.is_some() && selected_node.is_none() {
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }

            if let Some(region) = interaction.selected(layout) {
                for highlight in interaction.highlighted_rects(layout, rect, origin, font_size) {
                    painter.rect_filled(
                        highlight.expand(3.0),
                        4.0,
                        tokens.focus.gamma_multiply(0.18),
                    );
                    painter.rect_stroke(
                        highlight.expand(3.0),
                        4.0,
                        Stroke::new(2.0, tokens.focus),
                        StrokeKind::Outside,
                    );
                }
                show_formula_popover(ui, rect, region, tokens);
                output.hint_node = Some(region.node_id);
                output.open_reference = reference;
            }
            Ok::<(), tutor_renderer_ratex::RenderError>(())
        })
        .inner?;
    Ok(output)
}

fn show_formula_popover(
    ui: &Ui,
    viewport: Rect,
    region: &tutor_renderer_ratex::HitRegion,
    tokens: ThemeTokens,
) {
    let tooltip = &region.metadata.tooltip;
    let pointer = ui.ctx().pointer_hover_pos();
    let position = pointer.map_or_else(
        || viewport.left_top() + egui::vec2(24.0, 24.0),
        |point| point + egui::vec2(14.0, 18.0),
    );
    egui::Area::new(Id::new("formula-region-popover"))
        .order(Order::Tooltip)
        .pivot(Align2::LEFT_TOP)
        .fixed_pos(position)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .fill(tokens.panel)
                .stroke(Stroke::new(1.5, tokens.focus))
                .show(ui, |ui| {
                    ui.set_max_width(360.0);
                    ui.strong(&tooltip.display_name);
                    ui.monospace(&tooltip.original_fragment);
                    ui.label(&tooltip.explanation);
                    if let Some(expanded) = &tooltip.expanded_fragment {
                        ui.separator();
                        ui.small("Primitive expansion");
                        ui.monospace(expanded);
                    }
                    ui.small("Alt+Left/Right navigates regions · F1 opens reference");
                });
        });
}

pub(crate) fn feedback_panel(ui: &mut Ui, feedback: Option<&crate::Feedback>, tokens: ThemeTokens) {
    egui::Frame::new()
        .fill(tokens.raised)
        .stroke(Stroke::new(1.0, tokens.border))
        .corner_radius(8.0)
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.set_min_height(76.0);
            match feedback {
                Some(crate::Feedback::Correct { detail }) => {
                    ui.colored_label(tokens.success, "✓ Correct");
                    ui.label(detail);
                }
                Some(crate::Feedback::Incorrect {
                    message,
                    repair_hint,
                    learner_span,
                }) => {
                    ui.colored_label(tokens.error, "✕ Not yet");
                    ui.label(message);
                    if let Some(hint) = repair_hint {
                        ui.label(format!("Try this: {hint}"));
                    }
                    if let Some((start, end)) = learner_span {
                        ui.small(format!("Check source characters {start}–{end}."));
                    }
                }
                Some(crate::Feedback::Information(message)) => {
                    ui.colored_label(tokens.accent, "ⓘ Update");
                    ui.label(message);
                }
                None => {
                    ui.colored_label(
                        tokens.muted_text,
                        "Type the LaTeX source for the rendered expression.",
                    );
                    ui.small("Feedback will appear here without moving the answer field.");
                }
            }
        });
}

pub(crate) fn highlighted_source(source: &str, tokens: ThemeTokens) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    let normal = TextFormat {
        font_id: egui::FontId::monospace(17.0),
        color: tokens.text,
        ..TextFormat::default()
    };
    let command = TextFormat {
        color: tokens.accent,
        ..normal.clone()
    };
    let grouping = TextFormat {
        color: tokens.accent_warm,
        ..normal.clone()
    };
    let script = TextFormat {
        color: tokens.focus,
        ..normal.clone()
    };
    let mut job = LayoutJob::default();
    let mut characters = source.char_indices().peekable();
    while let Some((start, character)) = characters.next() {
        let (end, format) = if character == '\\' {
            let mut end = start + character.len_utf8();
            while let Some((index, next)) = characters.peek().copied() {
                if !next.is_alphabetic() {
                    break;
                }
                characters.next();
                end = index + next.len_utf8();
            }
            (end, command.clone())
        } else {
            (
                start + character.len_utf8(),
                match character {
                    '{' | '}' | '[' | ']' => grouping.clone(),
                    '^' | '_' => script.clone(),
                    _ => normal.clone(),
                },
            )
        };
        if let Some(fragment) = source.get(start..end) {
            job.append(fragment, 0.0, format);
        }
    }
    job
}

pub(crate) fn status_pill(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, color))
        .corner_radius(99.0)
        .inner_margin(egui::Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.small(text);
        });
}
