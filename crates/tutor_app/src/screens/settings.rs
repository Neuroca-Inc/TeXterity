use egui::{Align, Layout, Stroke, Ui};
use tutor_storage::ResetScope;

use crate::TutorApp;
use crate::assets;
use crate::screens::page_title;
use crate::settings::{AppSettings, ShortcutSettings, ThemeChoice, validate_shortcuts};
use crate::widgets::primary_button;

pub(crate) fn settings(app: &mut TutorApp, ui: &mut Ui) {
    let mut draft = app
        .settings_draft
        .take()
        .unwrap_or_else(|| app.runtime.settings().clone());
    let full_rect = ui.available_rect_before_wrap();
    let actions_height = 58.0;
    let content_rect = egui::Rect::from_min_max(
        full_rect.min,
        egui::pos2(full_rect.max.x, full_rect.max.y - actions_height),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("settings-content")
            .auto_shrink([false, false])
            .show(ui, |ui| settings_content(app, ui, &mut draft));
    });

    let validation = validate_shortcuts(&draft.shortcuts);
    let changed = draft != *app.runtime.settings();
    let actions_rect = egui::Rect::from_min_max(
        egui::pos2(full_rect.min.x, content_rect.max.y),
        full_rect.max,
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(actions_rect), |ui| {
        egui::Frame::new()
            .fill(app.tokens.background)
            .stroke(Stroke::new(1.0, app.tokens.border))
            .inner_margin(egui::Margin::symmetric(4, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Err(message) = &validation {
                        ui.colored_label(app.tokens.error, message);
                    } else {
                        ui.label(
                            egui::RichText::new(if changed {
                                "Unsaved changes"
                            } else {
                                "Settings are up to date"
                            })
                            .size(13.0)
                            .color(app.tokens.muted_text),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let apply = primary_button(
                            ui,
                            "Apply",
                            104.0,
                            changed && validation.is_ok(),
                            app.tokens,
                        );
                        if apply.clicked() {
                            *app.runtime.settings_mut() = draft.clone();
                            let result = app.runtime.save_settings();
                            app.report(result);
                            draft = app.runtime.settings().clone();
                            app.settings_error = None;
                        }
                        if ui
                            .add_enabled(changed, egui::Button::new("Cancel"))
                            .clicked()
                        {
                            draft = app.runtime.settings().clone();
                            app.settings_error = None;
                        }
                    });
                });
            });
    });
    ui.advance_cursor_after_rect(full_rect);
    app.settings_error = validation.err();
    app.settings_draft = Some(draft);
    confirm_all_reset(app, ui);
}

fn settings_content(app: &mut TutorApp, ui: &mut Ui, draft: &mut AppSettings) {
    page_title(
        ui,
        "Settings",
        "Appearance, accessibility, assistance, keyboard, privacy, and local data.",
    );

    settings_group(app.tokens, ui, "Appearance and accessibility", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Theme");
            ui.radio_value(&mut draft.theme, ThemeChoice::System, "System");
            ui.radio_value(&mut draft.theme, ThemeChoice::Light, "Light");
            ui.radio_value(&mut draft.theme, ThemeChoice::Dark, "Dark");
        });
        ui.checkbox(&mut draft.high_contrast, "High contrast");
        ui.checkbox(&mut draft.reduced_motion, "Reduced motion");
        ui.add(egui::Slider::new(&mut draft.ui_scale, 1.0..=2.0).text("UI scale"));
        ui.add(egui::Slider::new(&mut draft.formula_scale, 0.75..=2.5).text("Formula scale"));
        ui.add(
            egui::Slider::new(&mut draft.tooltip_delay_ms, 0..=2_000)
                .text("Formula inspection delay (ms)"),
        );
        ui.label(
            egui::RichText::new(
                "The navigation rail remembers your manual collapsed or expanded preference.",
            )
            .size(13.0)
            .color(app.tokens.muted_text),
        );
    });

    settings_group(app.tokens, ui, "Practice and feedback", |ui| {
        ui.add(
            egui::Slider::new(&mut draft.endless_error_limit, 1..=100).text("Endless error limit"),
        );
        ui.checkbox(&mut draft.sound_enabled, "Sound feedback");
        ui.add_enabled(
            draft.sound_enabled,
            egui::Slider::new(&mut draft.sound_volume, 0.0..=1.0).text("Volume"),
        );
    });

    settings_group(app.tokens, ui, "Keyboard", |ui| {
        ui.label(
            egui::RichText::new(
                "Enter adds a new line in the editor. Check shortcuts must include Ctrl or Cmd.",
            )
            .size(14.0)
            .color(app.tokens.muted_text),
        );
        egui::Grid::new("shortcut-settings")
            .num_columns(2)
            .spacing(egui::vec2(24.0, 8.0))
            .show(ui, |ui| {
                shortcut(ui, "Check answer", &mut draft.shortcuts.submit);
                shortcut(
                    ui,
                    "Check and continue",
                    &mut draft.shortcuts.submit_and_advance,
                );
                shortcut(ui, "Pause", &mut draft.shortcuts.pause);
                shortcut(ui, "Whole guide", &mut draft.shortcuts.guide);
                shortcut(
                    ui,
                    "Previous formula region",
                    &mut draft.shortcuts.previous_region,
                );
                shortcut(ui, "Next formula region", &mut draft.shortcuts.next_region);
                shortcut(ui, "Command reference", &mut draft.shortcuts.reference);
            });
        if let Err(message) = validate_shortcuts(&draft.shortcuts) {
            ui.colored_label(app.tokens.error, message);
        }
        if ui.button("Restore keyboard defaults").clicked() {
            draft.shortcuts = ShortcutSettings::default();
        }
    });

    settings_group(app.tokens, ui, "Privacy and diagnostics", |ui| {
        ui.checkbox(
            &mut draft.raw_answer_debug_logging,
            "Allow raw answer text in explicitly enabled debug logs",
        );
        ui.label(
            egui::RichText::new(
                "Raw answers are not stored in progress records. TeXterity has no account, telemetry, or network requirement.",
            )
            .size(14.0)
            .color(app.tokens.muted_text),
        );
        ui.checkbox(
            &mut app.include_progress_in_diagnostics,
            "Include aggregate progress counts in diagnostics export",
        );
        ui.label(format!(
            "Diagnostics export: {}",
            app.runtime.paths().default_diagnostics.display()
        ));
        if ui.button("Export diagnostics").clicked() {
            let result = app.export_diagnostics();
            app.report(result);
        }
    });

    settings_group(app.tokens, ui, "Local data", |ui| {
        ui.monospace(app.runtime.paths().database.display().to_string());
        ui.label(
            egui::RichText::new(
                "SQLite migrations are transactional; damaged files are preserved during recovery.",
            )
            .size(14.0)
            .color(app.tokens.muted_text),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Export profile").clicked() {
                let result = app.runtime.export_profile();
                app.report(result);
            }
            if ui.button("Import profile").clicked() {
                let result = app.runtime.import_profile();
                app.report(result);
            }
            if ui.button("Reset all profile data").clicked() {
                app.reset_confirmation = Some(ResetScope::AllProfileData);
            }
        });
    });
    ui.add_space(30.0);
}

pub(crate) fn about(app: &mut TutorApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        assets::logo(ui, 72.0);
        ui.vertical(|ui| {
            ui.heading("TeXterity");
            ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
            ui.label(
                egui::RichText::new("Native, local-first LaTeX learning")
                    .color(app.tokens.muted_text),
            );
        });
    });
    ui.add_space(24.0);
    ui.heading("Native architecture");
    ui.label("Window and input: eframe and egui");
    ui.label(
        "Language services: tutor-owned spans, syntax tree, structural grader, and diagnostics",
    );
    ui.label("Rendering: pinned RaTeX parser, layout, display list, and native vector painting");
    ui.label("Progress: local SQLite with atomic attempt bundles and JSON export/import");
    ui.label("No browser, webview, JavaScript runtime, external TeX process, or network service is required.");
    ui.heading("Data location");
    ui.monospace(app.runtime.paths().data_dir.display().to_string());
    ui.label("Set TEXTERITY_DATA_DIR before launch to choose another local directory.");
}

fn settings_group(
    tokens: crate::theme::ThemeTokens,
    ui: &mut Ui,
    title: &str,
    content: impl FnOnce(&mut Ui),
) {
    ui.heading(title);
    egui::Frame::new()
        .fill(tokens.panel)
        .stroke(Stroke::new(1.0, tokens.border))
        .corner_radius(5.0)
        .inner_margin(egui::Margin::same(16))
        .show(ui, content);
    ui.add_space(18.0);
}

fn shortcut(ui: &mut Ui, label: &str, value: &mut String) {
    ui.label(label);
    ui.add(egui::TextEdit::singleline(value).desired_width(220.0));
    ui.end_row();
}

fn confirm_all_reset(app: &mut TutorApp, ui: &Ui) {
    if app.reset_confirmation != Some(ResetScope::AllProfileData) {
        return;
    }
    let response = egui::Modal::new("reset-all-profile-modal".into())
        .backdrop_color(egui::Color32::from_black_alpha(176))
        .frame(
            egui::Frame::new()
                .fill(app.tokens.surface)
                .stroke(Stroke::new(1.0, app.tokens.border))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(24)),
        )
        .show(ui.ctx(), |ui| {
            ui.set_max_width(480.0);
            ui.heading("Reset all profile data?");
            ui.label("This deletes attempts, mastery, lesson progress, challenge records, achievements, and settings for the local profile.");
            ui.label("Cancel preserves every record. Export first if you may need recovery.");
            ui.add_space(16.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Cancel").clicked() {
                    app.reset_confirmation = None;
                }
                if ui.button("Confirm complete reset").clicked() {
                    app.reset_confirmation = None;
                    let result = app.runtime.reset_progress(ResetScope::AllProfileData);
                    app.report(result);
                    app.settings_draft = Some(app.runtime.settings().clone());
                }
            });
        });
    if response.should_close() {
        app.reset_confirmation = None;
    }
}
