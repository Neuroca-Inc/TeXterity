use egui::Ui;
use tutor_storage::ResetScope;

use crate::TutorApp;
use crate::screens::page_title;
use crate::settings::ThemeChoice;
use crate::widgets::status_pill;

pub(crate) fn settings(app: &mut TutorApp, ui: &mut Ui) {
    page_title(
        ui,
        "Settings",
        "Appearance, accessibility, assistance, shortcuts, privacy, and local data.",
    );
    let settings = app.runtime.settings_mut();
    ui.heading("Appearance and accessibility");
    ui.horizontal_wrapped(|ui| {
        ui.label("Theme");
        ui.radio_value(&mut settings.theme, ThemeChoice::System, "System");
        ui.radio_value(&mut settings.theme, ThemeChoice::Light, "Light");
        ui.radio_value(&mut settings.theme, ThemeChoice::Dark, "Dark");
    });
    ui.checkbox(&mut settings.high_contrast, "High contrast");
    ui.checkbox(&mut settings.reduced_motion, "Reduced motion");
    ui.add(egui::Slider::new(&mut settings.ui_scale, 1.0..=2.0).text("UI scale"));
    ui.add(egui::Slider::new(&mut settings.formula_scale, 0.75..=2.5).text("Formula scale"));
    ui.add(egui::Slider::new(&mut settings.tooltip_delay_ms, 0..=2_000).text("Tooltip delay (ms)"));
    ui.add(
        egui::Slider::new(&mut settings.endless_error_limit, 1..=100).text("Endless error limit"),
    );

    ui.heading("Feedback");
    ui.checkbox(&mut settings.sound_enabled, "Sound feedback");
    ui.add_enabled(
        settings.sound_enabled,
        egui::Slider::new(&mut settings.sound_volume, 0.0..=1.0).text("Volume"),
    );

    ui.heading("Keyboard shortcuts");
    egui::Grid::new("shortcut-settings").show(ui, |ui| {
        shortcut(ui, "Submit", &mut settings.shortcuts.submit);
        shortcut(
            ui,
            "Submit and advance",
            &mut settings.shortcuts.submit_and_advance,
        );
        shortcut(ui, "Pause", &mut settings.shortcuts.pause);
        shortcut(ui, "Whole guide", &mut settings.shortcuts.guide);
        shortcut(
            ui,
            "Previous formula region",
            &mut settings.shortcuts.previous_region,
        );
        shortcut(
            ui,
            "Next formula region",
            &mut settings.shortcuts.next_region,
        );
        shortcut(ui, "Command reference", &mut settings.shortcuts.reference);
    });

    ui.heading("Privacy and diagnostics");
    ui.checkbox(
        &mut settings.raw_answer_debug_logging,
        "Allow raw answer text in explicitly enabled debug logs",
    );
    ui.label("Raw answers are not stored in progress records and debug logging is off by default.");
    ui.label("TeXterity has no account, telemetry, or network requirement for normal use.");
    ui.checkbox(
        &mut app.include_progress_in_diagnostics,
        "Include aggregate progress counts in diagnostics export",
    );
    ui.label(format!(
        "Diagnostics export: {}",
        app.runtime.paths().default_diagnostics.display()
    ));
    if ui.button("Export Diagnostics").clicked() {
        let result = app.export_diagnostics();
        app.report(result);
    }
    ui.add_space(10.0);
    if ui.button("Save settings locally").clicked() {
        let result = app.runtime.save_settings();
        app.report(result);
    }

    ui.heading("Local data");
    ui.monospace(app.runtime.paths().database.display().to_string());
    ui.label("SQLite migrations are transactional; corrupt files are preserved during recovery.");
    ui.horizontal_wrapped(|ui| {
        if ui.button("Export profile").clicked() {
            let result = app.runtime.export_profile();
            app.report(result);
        }
        if ui.button("Import profile").clicked() {
            let result = app.runtime.import_profile();
            app.report(result);
        }
        if ui.button("Reset all profile data…").clicked() {
            app.reset_confirmation = Some(ResetScope::AllProfileData);
        }
    });
    if app.reset_confirmation == Some(ResetScope::AllProfileData) {
        confirm_all_reset(app, ui);
    }
}

pub(crate) fn about(app: &mut TutorApp, ui: &mut Ui) {
    page_title(
        ui,
        "About TeXterity",
        "A native, local-first LaTeX learning game for advanced mathematics and physics.",
    );
    ui.horizontal_wrapped(|ui| {
        status_pill(
            ui,
            concat!("v", env!("CARGO_PKG_VERSION")),
            app.tokens.accent,
        );
        status_pill(ui, "MIT License", app.tokens.success);
        status_pill(ui, "Offline-first", app.tokens.accent_warm);
    });
    ui.heading("Native architecture");
    ui.label("Window and input: eframe + egui");
    ui.label("Language services: tutor-owned source spans, syntax tree, structural grader, and diagnostics");
    ui.label(
        "Rendering: pinned RaTeX 0.1.14 parser, layout, display list, and native vector painting",
    );
    ui.label("Progress: local SQLite with atomic attempt bundles and JSON export/import");
    ui.label("No browser, webview, JavaScript runtime, external TeX process, or network service is required.");
    ui.heading("Renderer boundary");
    ui.label("Every visible built-in formula must parse, lay out, paint, and retain node-linked hit regions. Unsupported notation is an explicit error and never degrades to plain text.");
    if let Some(formula) = app.runtime.formula() {
        ui.monospace(format!(
            "adapter {} · {} display items · {} hit regions",
            formula.layout.version_manifest.adapter,
            formula.layout.display_item_count(),
            formula.layout.hit_regions.len()
        ));
    }
    ui.heading("Data location");
    ui.monospace(app.runtime.paths().data_dir.display().to_string());
    ui.label("Set TEXTERITY_DATA_DIR before launch to choose another local directory.");
}

fn shortcut(ui: &mut Ui, label: &str, value: &mut String) {
    ui.label(label);
    ui.add(egui::TextEdit::singleline(value).desired_width(180.0));
    ui.end_row();
}

fn confirm_all_reset(app: &mut TutorApp, ui: &Ui) {
    egui::Window::new("Reset all profile data?")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            ui.label("This deletes attempts, mastery, lesson progress, challenge records, achievements, and settings for the local profile.");
            ui.label("Cancel preserves every record. Export first if you may need recovery.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Cancel — preserve profile").clicked() {
                    app.reset_confirmation = None;
                }
                if ui.button("Confirm complete profile reset").clicked() {
                    app.reset_confirmation = None;
                    let result = app.runtime.reset_progress(ResetScope::AllProfileData);
                    app.report(result);
                }
            });
        });
}
