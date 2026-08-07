use serde::{Deserialize, Serialize};

/// User-selectable native theme.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

/// Configurable shortcut labels shown by the Settings and Help surfaces.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ShortcutSettings {
    pub submit: String,
    pub submit_and_advance: String,
    pub pause: String,
    pub guide: String,
    pub previous_region: String,
    pub next_region: String,
    pub reference: String,
}

impl Default for ShortcutSettings {
    fn default() -> Self {
        Self {
            submit: "Enter".to_owned(),
            submit_and_advance: "Ctrl+Enter".to_owned(),
            pause: "Escape".to_owned(),
            guide: "Ctrl+H".to_owned(),
            previous_region: "Alt+Left".to_owned(),
            next_region: "Alt+Right".to_owned(),
            reference: "F1".to_owned(),
        }
    }
}

/// Persistable accessibility, appearance, hint, and sound preferences.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct AppSettings {
    pub theme: ThemeChoice,
    pub high_contrast: bool,
    pub reduced_motion: bool,
    pub ui_scale: f32,
    pub formula_scale: f32,
    pub tooltip_delay_ms: u64,
    pub endless_error_limit: u32,
    pub sound_enabled: bool,
    pub sound_volume: f32,
    pub raw_answer_debug_logging: bool,
    pub shortcuts: ShortcutSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            high_contrast: false,
            reduced_motion: false,
            ui_scale: 1.0,
            formula_scale: 1.0,
            tooltip_delay_ms: 150,
            endless_error_limit: 10,
            sound_enabled: false,
            sound_volume: 0.5,
            raw_answer_debug_logging: false,
            shortcuts: ShortcutSettings::default(),
        }
    }
}

impl AppSettings {
    /// Clamp imported values to the supported and tested range.
    pub fn sanitize(&mut self) {
        self.ui_scale = finite_clamp(self.ui_scale, 1.0, 2.0, 1.0);
        self.formula_scale = finite_clamp(self.formula_scale, 0.75, 2.5, 1.0);
        self.sound_volume = finite_clamp(self.sound_volume, 0.0, 1.0, 0.5);
        self.tooltip_delay_ms = self.tooltip_delay_ms.clamp(0, 2_000);
        self.endless_error_limit = self.endless_error_limit.clamp(1, 100);
        sanitize_shortcuts(&mut self.shortcuts);
    }
}

/// Match a user-facing chord without consuming ordinary unmodified typing.
pub(crate) fn shortcut_pressed(input: &egui::InputState, chord: &str) -> bool {
    let Some((key, control, alt, shift, command)) = parse_shortcut(chord) else {
        return false;
    };
    let mut expected = egui::Modifiers::NONE;
    if control {
        expected |= egui::Modifiers::CTRL;
    }
    if alt {
        expected |= egui::Modifiers::ALT;
    }
    if shift {
        expected |= egui::Modifiers::SHIFT;
    }
    if command {
        expected |= egui::Modifiers::COMMAND;
    }
    input.key_pressed(key) && input.modifiers.matches_exact(expected)
}

pub(crate) fn valid_shortcut(chord: &str) -> bool {
    parse_shortcut(chord).is_some()
}

fn parse_shortcut(chord: &str) -> Option<(egui::Key, bool, bool, bool, bool)> {
    let mut control = false;
    let mut alt = false;
    let mut shift = false;
    let mut command = false;
    let mut key = None;
    for part in chord
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => control = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "cmd" | "command" | "meta" => command = true,
            _ if key.is_none() => {
                let normalized = if part.len() == 1 {
                    part.to_ascii_uppercase()
                } else {
                    part.to_owned()
                };
                key = egui::Key::from_name(&normalized);
            }
            _ => return None,
        }
    }
    key.map(|key| (key, control, alt, shift, command))
}

fn sanitize_shortcuts(shortcuts: &mut ShortcutSettings) {
    let defaults = ShortcutSettings::default();
    for (value, fallback) in [
        (&mut shortcuts.submit, defaults.submit),
        (
            &mut shortcuts.submit_and_advance,
            defaults.submit_and_advance,
        ),
        (&mut shortcuts.pause, defaults.pause),
        (&mut shortcuts.guide, defaults.guide),
        (&mut shortcuts.previous_region, defaults.previous_region),
        (&mut shortcuts.next_region, defaults.next_region),
        (&mut shortcuts.reference, defaults.reference),
    ] {
        if !valid_shortcut(value) {
            *value = fallback;
        }
    }
}

fn finite_clamp(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imported_settings_are_bounded() {
        let mut settings = AppSettings {
            ui_scale: f32::NAN,
            formula_scale: 10.0,
            sound_volume: -2.0,
            tooltip_delay_ms: 9_999,
            ..AppSettings::default()
        };
        settings.sanitize();
        assert_eq!(settings.ui_scale, 1.0);
        assert_eq!(settings.formula_scale, 2.5);
        assert_eq!(settings.sound_volume, 0.0);
        assert_eq!(settings.tooltip_delay_ms, 2_000);
    }

    #[test]
    fn invalid_shortcut_is_restored_to_safe_default() {
        let mut settings = AppSettings::default();
        settings.shortcuts.submit = "not-a-real-key".to_owned();
        settings.sanitize();
        assert_eq!(settings.shortcuts.submit, "Enter");
        assert!(valid_shortcut("Ctrl+J"));
    }
}
