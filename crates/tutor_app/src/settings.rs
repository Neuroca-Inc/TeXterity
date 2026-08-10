use serde::{Deserialize, Serialize};

/// User-selectable native theme.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    System,
    Light,
    #[default]
    Dark,
}

/// Configurable shortcut labels shown by the Settings and Help surfaces.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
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
            submit: "Ctrl+Enter".to_owned(),
            submit_and_advance: "Ctrl+Shift+Enter".to_owned(),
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
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeChoice,
    pub sidebar_collapsed: bool,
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
            theme: ThemeChoice::Dark,
            sidebar_collapsed: false,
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
    /// Clamp imported values and repair legacy preferences.
    ///
    /// Returns `true` when the persisted representation should be rewritten.
    pub fn sanitize(&mut self) -> bool {
        let original = self.clone();
        self.ui_scale = finite_clamp(self.ui_scale, 1.0, 2.0, 1.0);
        self.formula_scale = finite_clamp(self.formula_scale, 0.75, 2.5, 1.0);
        self.sound_volume = finite_clamp(self.sound_volume, 0.0, 1.0, 0.5);
        self.tooltip_delay_ms = self.tooltip_delay_ms.clamp(0, 2_000);
        self.endless_error_limit = self.endless_error_limit.clamp(1, 100);
        sanitize_shortcuts(&mut self.shortcuts);
        *self != original
    }
}

/// Consume a safe configured shortcut so a single key press cannot trigger
/// multiple controls in the same frame.
pub(crate) fn consume_shortcut(ctx: &egui::Context, chord: &str) -> bool {
    let Some(shortcut) = parse_shortcut(chord).filter(is_safe_shortcut) else {
        return false;
    };
    let expected = shortcut.keyboard_shortcut();
    ctx.input_mut(|input| {
        let mut consumed = false;
        input.events.retain(|event| {
            let same_chord = matches!(
                event,
                egui::Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    ..
                } if *key == expected.logical_key
                    && modifiers.matches_exact(expected.modifiers)
            );
            let repeated = matches!(event, egui::Event::Key { repeat: true, .. });
            if same_chord && repeated {
                // Remove repeat events as well so focused widgets cannot
                // reinterpret a held check chord as another activation.
                false
            } else if same_chord && !consumed {
                consumed = true;
                false
            } else {
                true
            }
        });
        consumed
    })
}

#[cfg(test)]
pub(crate) fn valid_shortcut(chord: &str) -> bool {
    parse_shortcut(chord).is_some_and(|shortcut| is_safe_shortcut(&shortcut))
}

/// Return the portable, user-facing spelling for a safe shortcut.
pub(crate) fn normalize_shortcut(chord: &str) -> Option<String> {
    parse_shortcut(chord)
        .filter(is_safe_shortcut)
        .map(|shortcut| shortcut.normalized())
}

/// Validate the complete shortcut set, including cross-action conflicts.
pub(crate) fn shortcut_validation_error(shortcuts: &ShortcutSettings) -> Option<String> {
    let mut seen = std::collections::BTreeMap::<String, &'static str>::new();
    for (label, value) in shortcut_fields(shortcuts) {
        let Some(normalized) = normalize_shortcut(value) else {
            return Some(format!("{label} is not a safe keyboard shortcut."));
        };
        if let Some(previous) = seen.insert(normalized.clone(), label) {
            return Some(format!(
                "{label} duplicates {previous} ({normalized}). Each action needs a unique shortcut."
            ));
        }
    }
    None
}

pub(crate) fn validate_shortcuts(shortcuts: &ShortcutSettings) -> Result<(), String> {
    shortcut_validation_error(shortcuts).map_or(Ok(()), Err)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ParsedShortcut {
    key: egui::Key,
    control: bool,
    alt: bool,
    shift: bool,
    command: bool,
}

impl ParsedShortcut {
    fn normalized(self) -> String {
        let mut parts = Vec::with_capacity(5);
        if self.control {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.command {
            parts.push("Cmd");
        }
        parts.push(self.key.name());
        parts.join("+")
    }

    fn keyboard_shortcut(self) -> egui::KeyboardShortcut {
        let mut modifiers = egui::Modifiers::NONE;
        if self.control {
            modifiers |= egui::Modifiers::CTRL;
        }
        if self.alt {
            modifiers |= egui::Modifiers::ALT;
        }
        if self.shift {
            modifiers |= egui::Modifiers::SHIFT;
        }
        if self.command {
            modifiers |= egui::Modifiers::COMMAND;
        }
        egui::KeyboardShortcut::new(modifiers, self.key)
    }
}

fn parse_shortcut(chord: &str) -> Option<ParsedShortcut> {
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
            _ if key.is_none() => key = parse_key(part),
            _ => return None,
        }
    }
    key.map(|key| ParsedShortcut {
        key,
        control,
        alt,
        shift,
        command,
    })
}

fn sanitize_shortcuts(shortcuts: &mut ShortcutSettings) {
    let defaults = ShortcutSettings::default();
    let legacy_submit = parse_shortcut(&shortcuts.submit)
        .map(ParsedShortcut::normalized)
        .is_some_and(|value| value == "Enter");
    let legacy_advance = parse_shortcut(&shortcuts.submit_and_advance)
        .map(ParsedShortcut::normalized)
        .is_some_and(|value| value == "Ctrl+Enter");
    if legacy_submit && legacy_advance {
        shortcuts.submit.clone_from(&defaults.submit);
        shortcuts
            .submit_and_advance
            .clone_from(&defaults.submit_and_advance);
    }

    let default_values = shortcut_values(&defaults);
    let mut values = shortcut_values(shortcuts);
    for (value, fallback) in values.iter_mut().zip(&default_values) {
        *value = normalize_shortcut(value).unwrap_or_else(|| fallback.clone());
    }

    // Defaults are unique. When a customized chord conflicts with a default,
    // retain the default action; otherwise retain the first customized action.
    // Only the conflicting entries are repaired, preserving unrelated choices.
    for _ in 0..values.len() {
        let mut repaired = false;
        for left in 0..values.len() {
            for right in (left + 1)..values.len() {
                if values[left] != values[right] {
                    continue;
                }
                let left_is_default = values[left] == default_values[left];
                let right_is_default = values[right] == default_values[right];
                let repair = if right_is_default && !left_is_default {
                    left
                } else {
                    right
                };
                values[repair].clone_from(&default_values[repair]);
                repaired = true;
            }
        }
        if !repaired {
            break;
        }
    }

    assign_shortcut_values(shortcuts, values);
}

fn shortcut_fields(shortcuts: &ShortcutSettings) -> [(&'static str, &str); 7] {
    [
        ("Submit", &shortcuts.submit),
        ("Submit and advance", &shortcuts.submit_and_advance),
        ("Pause", &shortcuts.pause),
        ("Whole guide", &shortcuts.guide),
        ("Previous formula region", &shortcuts.previous_region),
        ("Next formula region", &shortcuts.next_region),
        ("Command reference", &shortcuts.reference),
    ]
}

fn shortcut_values(shortcuts: &ShortcutSettings) -> [String; 7] {
    [
        shortcuts.submit.clone(),
        shortcuts.submit_and_advance.clone(),
        shortcuts.pause.clone(),
        shortcuts.guide.clone(),
        shortcuts.previous_region.clone(),
        shortcuts.next_region.clone(),
        shortcuts.reference.clone(),
    ]
}

fn assign_shortcut_values(shortcuts: &mut ShortcutSettings, values: [String; 7]) {
    let [
        submit,
        submit_and_advance,
        pause,
        guide,
        previous,
        next,
        reference,
    ] = values;
    shortcuts.submit = submit;
    shortcuts.submit_and_advance = submit_and_advance;
    shortcuts.pause = pause;
    shortcuts.guide = guide;
    shortcuts.previous_region = previous;
    shortcuts.next_region = next;
    shortcuts.reference = reference;
}

fn parse_key(value: &str) -> Option<egui::Key> {
    let alias = match value.to_ascii_lowercase().as_str() {
        "esc" => "Escape",
        "return" => "Enter",
        "arrowleft" => "Left",
        "arrowright" => "Right",
        "arrowup" => "Up",
        "arrowdown" => "Down",
        _ => value,
    };
    egui::Key::ALL
        .iter()
        .copied()
        .find(|key| key.name().eq_ignore_ascii_case(alias))
}

fn is_safe_shortcut(shortcut: &ParsedShortcut) -> bool {
    use egui::Key;

    if shortcut.key == Key::Tab {
        return false;
    }

    let has_primary_modifier = shortcut.control || shortcut.command;
    let has_any_modifier = has_primary_modifier || shortcut.alt || shortcut.shift;
    if !has_any_modifier {
        return shortcut.key == Key::Escape || is_function_key(shortcut.key);
    }

    if is_printable_key(shortcut.key) && !(has_primary_modifier || shortcut.alt) {
        return false;
    }

    // These are consumed for insertion, deletion, selection, or caret movement
    // by a focused multi-line editor. Alt+arrow remains available for formula
    // traversal, matching the shipped defaults.
    if !shortcut.alt
        && matches!(
            shortcut.key,
            Key::ArrowDown
                | Key::ArrowLeft
                | Key::ArrowRight
                | Key::ArrowUp
                | Key::Backspace
                | Key::Delete
                | Key::Home
                | Key::End
                | Key::PageUp
                | Key::PageDown
                | Key::Insert
        )
    {
        return false;
    }

    if matches!(shortcut.key, Key::Enter) {
        return has_primary_modifier;
    }

    // Preserve the operating system's conventional editor commands.
    if has_primary_modifier
        && !shortcut.alt
        && matches!(
            shortcut.key,
            Key::A | Key::C | Key::V | Key::X | Key::Y | Key::Z | Key::Copy | Key::Cut | Key::Paste
        )
    {
        return false;
    }

    true
}

fn is_function_key(key: egui::Key) -> bool {
    key.name()
        .strip_prefix('F')
        .and_then(|number| number.parse::<u8>().ok())
        .is_some_and(|number| (1..=35).contains(&number))
}

fn is_printable_key(key: egui::Key) -> bool {
    use egui::Key;

    (key.name().len() == 1 && key.name().is_ascii())
        || matches!(
            key,
            Key::Space
                | Key::Colon
                | Key::Comma
                | Key::Minus
                | Key::Period
                | Key::Plus
                | Key::Equals
                | Key::Semicolon
                | Key::OpenBracket
                | Key::CloseBracket
                | Key::OpenCurlyBracket
                | Key::CloseCurlyBracket
                | Key::Backtick
                | Key::Backslash
                | Key::Slash
                | Key::Pipe
                | Key::Questionmark
                | Key::Exclamationmark
                | Key::Quote
        )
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
        assert_eq!(settings.shortcuts.submit, "Ctrl+Enter");
        assert!(valid_shortcut("Ctrl+J"));
    }

    #[test]
    fn defaults_are_dark_expanded_and_multiline_safe() {
        let settings = AppSettings::default();
        assert_eq!(settings.theme, ThemeChoice::Dark);
        assert!(!settings.sidebar_collapsed);
        assert_eq!(settings.shortcuts.submit, "Ctrl+Enter");
        assert_eq!(settings.shortcuts.submit_and_advance, "Ctrl+Shift+Enter");
    }

    #[test]
    fn older_json_uses_defaults_for_new_fields() {
        let settings: AppSettings = serde_json::from_str(
            r#"{
                "theme":"light",
                "shortcuts":{"submit":"Alt+S"}
            }"#,
        )
        .expect("legacy settings");
        assert_eq!(settings.theme, ThemeChoice::Light);
        assert!(!settings.sidebar_collapsed);
        assert_eq!(settings.shortcuts.submit, "Alt+S");
        assert_eq!(settings.shortcuts.submit_and_advance, "Ctrl+Shift+Enter");
    }

    #[test]
    fn legacy_default_pair_is_migrated_without_resetting_custom_chords() {
        let mut settings = AppSettings::default();
        settings.shortcuts.submit = "enter".to_owned();
        settings.shortcuts.submit_and_advance = "control + enter".to_owned();
        settings.shortcuts.guide = "alt + g".to_owned();
        assert!(settings.sanitize());
        assert_eq!(settings.shortcuts.submit, "Ctrl+Enter");
        assert_eq!(settings.shortcuts.submit_and_advance, "Ctrl+Shift+Enter");
        assert_eq!(settings.shortcuts.guide, "Alt+G");
    }

    #[test]
    fn unsafe_editor_chords_and_duplicates_are_repaired_independently() {
        let mut settings = AppSettings::default();
        settings.shortcuts.submit = "A".to_owned();
        settings.shortcuts.guide = "cmd+c".to_owned();
        settings.shortcuts.previous_region = "F1".to_owned();
        settings.shortcuts.next_region = "alt+n".to_owned();
        settings.sanitize();
        assert_eq!(settings.shortcuts.submit, "Ctrl+Enter");
        assert_eq!(settings.shortcuts.guide, "Ctrl+H");
        assert_eq!(settings.shortcuts.previous_region, "Alt+Left");
        assert_eq!(settings.shortcuts.next_region, "Alt+N");
        assert!(shortcut_validation_error(&settings.shortcuts).is_none());
        assert!(!valid_shortcut("Tab"));
        assert!(!valid_shortcut("Ctrl+V"));
        assert!(!valid_shortcut("Left"));
        assert!(!valid_shortcut("Alt+Enter"));
        assert!(!valid_shortcut("Shift+Enter"));
        assert!(valid_shortcut("Ctrl+Enter"));
        assert!(valid_shortcut("Ctrl+Shift+Enter"));
    }

    #[test]
    fn duplicate_validation_is_actionable() {
        let shortcuts = ShortcutSettings {
            guide: "F1".to_owned(),
            ..ShortcutSettings::default()
        };
        let error = validate_shortcuts(&shortcuts).expect_err("duplicate");
        assert!(error.contains("Command reference duplicates Whole guide"));
    }
}
