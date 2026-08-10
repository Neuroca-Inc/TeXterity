use std::time::Duration;

use egui::{Color32, Pos2, Response, Sense, Stroke, StrokeKind, Ui, Vec2};
use tutor_latex::NodeId;
use tutor_renderer_ratex::{FormulaLayout, RatexEguiRenderer, RegionRect};

use crate::FormulaInteraction;
use crate::settings::consume_shortcut;
use crate::theme::ThemeTokens;

#[derive(Clone, Debug, Default)]
pub(crate) struct FormulaWidgetOutput {
    pub hint_node: Option<NodeId>,
    pub open_reference: bool,
    pub inspector: Option<FormulaInspector>,
    pub inspector_anchor: Option<egui::Rect>,
    pub formula_bounds: Option<egui::Rect>,
    pub surface_bounds: Option<egui::Rect>,
    pub has_focus: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FormulaInspector {
    pub display_name: String,
    pub original_fragment: String,
    pub explanation: String,
    pub expanded_fragment: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn formula_viewport(
    ui: &mut Ui,
    surface_id: egui::Id,
    renderer: &mut RatexEguiRenderer,
    layout: &FormulaLayout,
    interaction: &mut FormulaInteraction,
    tokens: ThemeTokens,
    viewport_height: f32,
    formula_scale: f32,
    tooltip_delay_ms: u64,
    hints_enabled: bool,
    objective_overlays: &[RegionRect],
    previous_shortcut: &str,
    next_shortcut: &str,
    reference_shortcut: &str,
) -> Result<FormulaWidgetOutput, tutor_renderer_ratex::RenderError> {
    const VERTICAL_PADDING: f32 = 28.0;
    const SCROLLBAR_ALLOWANCE: f32 = 14.0;
    let viewport_height = viewport_height.max(96.0);
    let canvas_height = (viewport_height - SCROLLBAR_ALLOWANCE).max(72.0);
    let vertical_fit =
        ((canvas_height - VERTICAL_PADDING) / layout.metrics.total_height_em().max(0.25)).max(1.0);
    let font_size =
        formula_font_size(layout, ui.available_width(), formula_scale).min(vertical_fit);
    let formula_size = Vec2::new(
        layout.metrics.width_em * font_size,
        layout.metrics.total_height_em() * font_size,
    );
    let desired = Vec2::new(
        ui.available_width().max(formula_size.x + 48.0),
        canvas_height,
    );
    let mut output = FormulaWidgetOutput::default();
    egui::ScrollArea::horizontal()
        .id_salt(surface_id)
        .max_height(viewport_height)
        .min_scrolled_height(canvas_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
            output.surface_bounds = Some(rect);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Image,
                    true,
                    "Rendered formula. Focus to navigate syntax regions.",
                )
            });
            if response.clicked() {
                response.request_focus();
            }
            output.has_focus = response.has_focus();
            let origin = Pos2::new(
                rect.center().x - formula_size.x / 2.0,
                rect.center().y - formula_size.y / 2.0,
            );
            output.formula_bounds = Some(egui::Rect::from_min_size(origin, formula_size));
            let painter = ui.painter_at(rect);
            renderer.paint_at_size_with_foreground(
                &painter,
                origin,
                layout,
                font_size,
                tokens.formula_foreground,
            )?;

            for overlay in objective_overlays {
                let overlay = overlay
                    .to_points(origin, font_size)
                    .intersect(rect)
                    .expand(3.0);
                if overlay.is_positive() {
                    painter.rect_stroke(
                        overlay,
                        3.0,
                        Stroke::new(1.0, tokens.accent_warm.gamma_multiply(0.78)),
                        StrokeKind::Outside,
                    );
                }
            }

            if response.has_focus() {
                painter.rect_stroke(
                    rect.shrink(2.0),
                    5.0,
                    Stroke::new(2.0, tokens.focus),
                    StrokeKind::Inside,
                );
            }

            let shift = ui.ctx().input(|input| input.modifiers.shift);
            let (previous, next, reference) = if response.has_focus() {
                (
                    consume_shortcut(ui.ctx(), previous_shortcut),
                    consume_shortcut(ui.ctx(), next_shortcut),
                    consume_shortcut(ui.ctx(), reference_shortcut),
                )
            } else {
                (false, false, false)
            };
            if hints_enabled && response.has_focus() && previous {
                interaction.navigate(layout, -1);
            }
            if hints_enabled && response.has_focus() && next {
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
                let highlights = interaction.highlighted_rects(layout, rect, origin, font_size);
                output.inspector_anchor = highlights
                    .iter()
                    .copied()
                    .reduce(|combined, rectangle| combined.union(rectangle));
                for highlight in highlights {
                    painter.rect_filled(
                        highlight.expand(3.0),
                        4.0,
                        tokens.focus.gamma_multiply(0.10),
                    );
                    painter.rect_stroke(
                        highlight.expand(3.0),
                        4.0,
                        Stroke::new(1.5, tokens.focus),
                        StrokeKind::Outside,
                    );
                }
                output.hint_node = Some(region.node_id);
                output.open_reference = response.has_focus() && reference;
                output.inspector = Some(FormulaInspector {
                    display_name: region.metadata.tooltip.display_name.clone(),
                    original_fragment: region.metadata.tooltip.original_fragment.clone(),
                    explanation: region.metadata.tooltip.explanation.clone(),
                    expanded_fragment: region.metadata.tooltip.expanded_fragment.clone(),
                });
            }
            Ok::<(), tutor_renderer_ratex::RenderError>(())
        })
        .inner?;
    formula_hover_popover(ui.ctx(), surface_id, tokens, &output);
    Ok(output)
}

fn formula_hover_popover(
    context: &egui::Context,
    surface_id: egui::Id,
    tokens: ThemeTokens,
    output: &FormulaWidgetOutput,
) {
    let (Some(inspector), Some(anchor), Some(formula_bounds), Some(surface_bounds)) = (
        &output.inspector,
        output.inspector_anchor,
        output.formula_bounds,
        output.surface_bounds,
    ) else {
        return;
    };
    let screen = context.content_rect().shrink(12.0);
    let surface = surface_bounds.intersect(screen);
    let width = 288.0_f32.min(screen.width());
    let estimated_height = if inspector.expanded_fragment.is_some() {
        112.0
    } else {
        88.0
    };
    let gap = 12.0;
    let centered_y = anchor.center().y - estimated_height * 0.5;
    let candidates = [
        egui::pos2(formula_bounds.right() + gap, centered_y),
        egui::pos2(formula_bounds.left() - width - gap, centered_y),
        egui::pos2(
            anchor.center().x - width * 0.5,
            formula_bounds.bottom() + gap,
        ),
        egui::pos2(
            anchor.center().x - width * 0.5,
            formula_bounds.top() - estimated_height - gap,
        ),
    ];
    let position = candidates
        .into_iter()
        .find(|position| {
            surface.contains_rect(egui::Rect::from_min_size(
                *position,
                egui::vec2(width, estimated_height),
            ))
        })
        .unwrap_or_else(|| {
            egui::pos2(
                (surface.right() - width).max(surface.left()),
                surface.top().max(screen.top()),
            )
        });
    egui::Area::new(surface_id.with("formula-region-popover"))
        .order(egui::Order::Foreground)
        .fixed_pos(position)
        .interactable(false)
        .show(context, |ui| {
            egui::Frame::new()
                .fill(tokens.surface)
                .stroke(Stroke::new(1.0, tokens.border))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(width - 24.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&inspector.display_name);
                        ui.monospace(&inspector.original_fragment);
                    });
                    ui.label(
                        egui::RichText::new(&inspector.explanation)
                            .size(14.0)
                            .color(tokens.muted_text),
                    );
                    if let Some(expanded) = &inspector.expanded_fragment {
                        ui.label(
                            egui::RichText::new(format!("Primitive form: {expanded}"))
                                .monospace()
                                .size(13.0)
                                .color(tokens.muted_text),
                        );
                    }
                });
        });
}

/// Choose a formula-first presentation size while fitting dense expressions
/// into the available workbench width. Short prompts receive more visual
/// emphasis; long advanced formulas shrink only as far as needed before the
/// existing two-axis scroll surface takes over.
pub(crate) fn formula_font_size(
    layout: &FormulaLayout,
    available_width: f32,
    formula_scale: f32,
) -> f32 {
    let width_em = layout.metrics.width_em.max(0.5);
    let usable_width = (available_width - 72.0).max(160.0);
    let fit_size = (usable_width / width_em).max(32.0);
    let emphasis_size = ((available_width * 0.36) / width_em).clamp(56.0, 184.0);
    emphasis_size.min(fit_size) * formula_scale
}

pub(crate) fn feedback_panel(ui: &mut Ui, feedback: Option<&crate::Feedback>, tokens: ThemeTokens) {
    match feedback {
        Some(crate::Feedback::Correct { detail }) => {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("Correct")
                        .size(16.0)
                        .strong()
                        .color(tokens.success),
                );
                ui.label(detail.strip_prefix("Correct — ").unwrap_or(detail));
            });
        }
        Some(crate::Feedback::Incorrect {
            message,
            repair_hint,
            learner_span,
        }) => {
            let detail = repair_hint.as_deref().unwrap_or(message);
            let response = ui
                .horizontal_wrapped(|ui| {
                    let response = ui.label(
                        egui::RichText::new("Needs revision")
                            .size(16.0)
                            .strong()
                            .color(tokens.error),
                    );
                    ui.label(detail);
                    response
                })
                .inner;
            if let Some((start, end)) = learner_span {
                response.on_hover_text(format!("Highlighted source range: {start}–{end}"));
            }
        }
        Some(crate::Feedback::Information(message)) => {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("Update")
                        .size(16.0)
                        .strong()
                        .color(tokens.accent),
                );
                ui.label(message);
            });
        }
        None => {}
    }
}

/// A stable three-row source editor with a real line-number gutter and
/// presentation-only LaTeX highlighting. The returned response owns keyboard
/// focus; grading and answer transitions remain runtime actions.
pub(crate) fn latex_editor(
    ui: &mut Ui,
    source: &mut String,
    id_salt: impl egui::AsIdSalt,
    enabled: bool,
    diagnostic_span: Option<(usize, usize)>,
    tokens: ThemeTokens,
) -> Response {
    let line_count = source.lines().count().max(1).max(3);
    let mut editor_response = None;
    let editor_rect = ui.allocate_space(egui::vec2(ui.available_width(), 112.0)).1;
    ui.scope_builder(egui::UiBuilder::new().max_rect(editor_rect), |ui| {
        egui::Frame::new()
            .fill(tokens.editor)
            .stroke(Stroke::new(1.0, tokens.border))
            .corner_radius(5.0)
            .inner_margin(egui::Margin::symmetric(10, 10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(28.0, 86.0),
                        egui::Layout::top_down(egui::Align::RIGHT),
                        |ui| {
                            for number in 1..=line_count {
                                ui.label(
                                    egui::RichText::new(number.to_string())
                                        .monospace()
                                        .size(13.0)
                                        .color(tokens.muted_text),
                                );
                            }
                        },
                    );
                    ui.separator();
                    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
                        let mut job = highlighted_source_with_diagnostic(
                            text.as_str(),
                            tokens,
                            diagnostic_span,
                        );
                        job.wrap.max_width = wrap_width;
                        ui.fonts_mut(|fonts| fonts.layout_job(job))
                    };
                    let response = ui.add_enabled(
                        enabled,
                        egui::TextEdit::multiline(source)
                            .id_salt(id_salt)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .lock_focus(false)
                            .hint_text(r"Type LaTeX source, for example x^{2}")
                            .layouter(&mut layouter)
                            .frame(egui::Frame::NONE),
                    );
                    editor_response = Some(response);
                });
            });
    });
    let response = editor_response.expect("editor frame always renders its text edit");
    if response.has_focus() {
        ui.painter().rect_stroke(
            editor_rect.shrink(1.0),
            5.0,
            Stroke::new(2.0, tokens.focus),
            StrokeKind::Inside,
        );
    }
    response
}

pub(crate) fn highlighted_source(source: &str, tokens: ThemeTokens) -> egui::text::LayoutJob {
    highlighted_source_with_diagnostic(source, tokens, None)
}

pub(crate) fn highlighted_source_with_diagnostic(
    source: &str,
    tokens: ThemeTokens,
    diagnostic_span: Option<(usize, usize)>,
) -> egui::text::LayoutJob {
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
            let mut format = format;
            if diagnostic_span.is_some_and(|(problem_start, problem_end)| {
                start < problem_end && end > problem_start
            }) {
                format.background = tokens.error.gamma_multiply(0.32);
                format.underline = Stroke::new(1.5, tokens.error);
            }
            job.append(fragment, 0.0, format);
        }
    }
    job
}

pub(crate) fn status_pill(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.10))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.52)))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(13.0).color(color));
        });
}

pub(crate) fn primary_button(
    ui: &mut Ui,
    label: &str,
    width: f32,
    enabled: bool,
    tokens: ThemeTokens,
) -> Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(label).strong().color(tokens.background))
            .fill(tokens.accent)
            .stroke(Stroke::new(1.0, tokens.accent))
            .corner_radius(5)
            .min_size(egui::vec2(width, 40.0)),
    )
}
