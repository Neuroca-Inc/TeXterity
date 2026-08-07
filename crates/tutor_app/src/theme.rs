use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Shadow, Stroke, Style, TextStyle, Theme,
    ThemePreference, Visuals, style::ScrollAnimation,
};

use crate::{
    assets,
    settings::{AppSettings, ThemeChoice},
};

/// Centralized color and shape vocabulary for every screen.
///
/// The standard dark palette follows the TeXterity brand's restrained 75/20/5
/// balance: the ink background dominates, quiet slate establishes hierarchy,
/// and teal/amber are reserved for actions and meaning.
#[derive(Clone, Copy, Debug)]
pub struct ThemeTokens {
    pub background: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub text: Color32,
    pub muted_text: Color32,
    pub accent: Color32,
    pub accent_warm: Color32,
    pub success: Color32,
    pub error: Color32,
    pub focus: Color32,
    pub border: Color32,
    pub rail: Color32,
    pub surface: Color32,
    pub editor: Color32,
    pub formula_foreground: Color32,
}

impl ThemeTokens {
    pub fn dark(high_contrast: bool) -> Self {
        if high_contrast {
            return Self {
                background: Color32::BLACK,
                panel: Color32::from_rgb(8, 13, 22),
                raised: Color32::from_rgb(29, 41, 59),
                text: Color32::WHITE,
                muted_text: Color32::from_rgb(224, 231, 241),
                accent: Color32::from_rgb(95, 255, 233),
                accent_warm: Color32::from_rgb(255, 208, 113),
                success: Color32::from_rgb(122, 255, 166),
                error: Color32::from_rgb(255, 123, 138),
                focus: Color32::from_rgb(95, 255, 233),
                border: Color32::WHITE,
                rail: Color32::from_rgb(5, 9, 16),
                surface: Color32::from_rgb(21, 29, 43),
                editor: Color32::from_rgb(9, 15, 25),
                formula_foreground: Color32::WHITE,
            };
        }
        Self {
            background: Color32::from_rgb(10, 15, 29),
            panel: Color32::from_rgb(13, 22, 36),
            raised: Color32::from_rgb(23, 34, 53),
            text: Color32::from_rgb(241, 246, 255),
            muted_text: Color32::from_rgb(156, 170, 189),
            accent: Color32::from_rgb(73, 211, 195),
            accent_warm: Color32::from_rgb(255, 184, 77),
            success: Color32::from_rgb(98, 201, 149),
            error: Color32::from_rgb(242, 119, 135),
            focus: Color32::from_rgb(73, 211, 195),
            border: Color32::from_rgb(41, 54, 74),
            rail: Color32::from_rgb(12, 20, 34),
            surface: Color32::from_rgb(17, 28, 44),
            editor: Color32::from_rgb(16, 25, 39),
            formula_foreground: Color32::from_rgb(244, 247, 252),
        }
    }

    pub fn light(high_contrast: bool) -> Self {
        if high_contrast {
            return Self {
                background: Color32::WHITE,
                panel: Color32::WHITE,
                raised: Color32::from_rgb(226, 232, 240),
                text: Color32::BLACK,
                muted_text: Color32::from_rgb(38, 44, 52),
                accent: Color32::from_rgb(0, 103, 92),
                accent_warm: Color32::from_rgb(127, 67, 0),
                success: Color32::from_rgb(0, 112, 52),
                error: Color32::from_rgb(173, 0, 38),
                focus: Color32::from_rgb(0, 103, 92),
                border: Color32::BLACK,
                rail: Color32::from_rgb(245, 247, 250),
                surface: Color32::from_rgb(237, 241, 246),
                editor: Color32::WHITE,
                formula_foreground: Color32::BLACK,
            };
        }
        Self {
            background: Color32::from_rgb(243, 246, 250),
            panel: Color32::from_rgb(249, 251, 253),
            raised: Color32::from_rgb(227, 234, 242),
            text: Color32::from_rgb(17, 25, 39),
            muted_text: Color32::from_rgb(82, 97, 116),
            accent: Color32::from_rgb(0, 127, 115),
            accent_warm: Color32::from_rgb(166, 95, 0),
            success: Color32::from_rgb(22, 125, 65),
            error: Color32::from_rgb(184, 45, 68),
            focus: Color32::from_rgb(0, 127, 115),
            border: Color32::from_rgb(193, 203, 216),
            rail: Color32::from_rgb(233, 238, 245),
            surface: Color32::from_rgb(237, 242, 247),
            editor: Color32::WHITE,
            formula_foreground: Color32::from_rgb(17, 25, 39),
        }
    }
}

/// Apply type, scale, visuals, focus affordances, and stable widget geometry.
pub fn apply(ctx: &Context, settings: &AppSettings) -> ThemeTokens {
    assets::install(ctx);
    ctx.set_zoom_factor(settings.ui_scale);
    ctx.set_theme(match settings.theme {
        ThemeChoice::System => ThemePreference::System,
        ThemeChoice::Light => ThemePreference::Light,
        ThemeChoice::Dark => ThemePreference::Dark,
    });
    let active_theme = ctx.theme();
    let dark = match active_theme {
        Theme::Dark => true,
        Theme::Light => false,
    };
    let tokens = if dark {
        ThemeTokens::dark(settings.high_contrast)
    } else {
        ThemeTokens::light(settings.high_contrast)
    };
    let mut visuals = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = tokens.background;
    visuals.window_fill = tokens.panel;
    visuals.window_stroke = Stroke::new(1.0, tokens.border);
    visuals.window_corner_radius = CornerRadius::same(6);
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;
    visuals.menu_corner_radius = CornerRadius::same(5);
    visuals.extreme_bg_color = tokens.editor;
    visuals.text_edit_bg_color = Some(tokens.editor);
    visuals.code_bg_color = tokens.editor;
    visuals.faint_bg_color = tokens.surface;
    visuals.override_text_color = Some(tokens.text);
    visuals.weak_text_color = Some(tokens.muted_text);
    visuals.selection.bg_fill = tokens.accent;
    visuals.selection.stroke = Stroke::new(1.5, tokens.background);
    visuals.hyperlink_color = tokens.accent;
    visuals.warn_fg_color = tokens.accent_warm;
    visuals.error_fg_color = tokens.error;
    visuals.text_cursor.stroke = Stroke::new(1.5, tokens.focus);
    visuals.widgets.noninteractive.bg_fill = tokens.panel;
    visuals.widgets.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, tokens.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, tokens.text);
    visuals.widgets.inactive.bg_fill = tokens.surface;
    visuals.widgets.inactive.weak_bg_fill = tokens.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, tokens.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, tokens.text);
    visuals.widgets.hovered.bg_fill = tokens.raised;
    visuals.widgets.hovered.weak_bg_fill = tokens.raised;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, tokens.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, tokens.text);
    visuals.widgets.active.bg_fill = tokens.surface;
    visuals.widgets.active.weak_bg_fill = tokens.surface;
    visuals.widgets.active.bg_stroke = Stroke::new(2.0, tokens.focus);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, tokens.text);
    visuals.widgets.open.bg_fill = tokens.raised;
    visuals.widgets.open.weak_bg_fill = tokens.raised;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, tokens.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, tokens.text);

    let rounding = CornerRadius::same(5);
    visuals.widgets.noninteractive.corner_radius = rounding;
    visuals.widgets.inactive.corner_radius = rounding;
    visuals.widgets.hovered.corner_radius = rounding;
    visuals.widgets.active.corner_radius = rounding;
    visuals.widgets.open.corner_radius = rounding;
    visuals.widgets.noninteractive.expansion = 0.0;
    visuals.widgets.inactive.expansion = 0.0;
    visuals.widgets.hovered.expansion = 0.0;
    visuals.widgets.active.expansion = 0.0;
    visuals.widgets.open.expansion = 0.0;

    let mut style: Style = (*ctx.style_of(active_theme)).clone();
    style.visuals = visuals;
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(30.0, assets::medium_family()),
    );
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(16.0, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(16.0, assets::medium_family()),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(16.0, FontFamily::Monospace),
    );
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.interact_size.y = 40.0;
    style.interaction.tooltip_delay = settings.tooltip_delay_ms as f32 / 1_000.0;
    style.animation_time = if settings.reduced_motion { 0.0 } else { 0.12 };
    style.scroll_animation = if settings.reduced_motion {
        ScrollAnimation::none()
    } else {
        ScrollAnimation::duration(0.12)
    };
    ctx.set_style_of(active_theme, style);
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_colors_are_exact_in_the_standard_dark_palette() {
        let tokens = ThemeTokens::dark(false);
        assert_eq!(tokens.background, Color32::from_rgb(10, 15, 29));
        assert_eq!(tokens.accent, Color32::from_rgb(73, 211, 195));
        assert_eq!(tokens.accent_warm, Color32::from_rgb(255, 184, 77));
        assert_eq!(tokens.text, Color32::from_rgb(241, 246, 255));
    }

    #[test]
    fn formula_foregrounds_have_accessible_contrast() {
        for tokens in [
            ThemeTokens::dark(false),
            ThemeTokens::dark(true),
            ThemeTokens::light(false),
            ThemeTokens::light(true),
        ] {
            assert!(
                contrast_ratio(tokens.formula_foreground, tokens.background) >= 7.0,
                "formula contrast must satisfy WCAG AAA"
            );
        }
    }

    #[test]
    fn reduced_motion_and_type_scale_are_applied() {
        let ctx = Context::default();
        let settings = AppSettings {
            reduced_motion: true,
            tooltip_delay_ms: 420,
            ..AppSettings::default()
        };
        apply(&ctx, &settings);
        let style = ctx.style_of(ctx.theme());
        assert_eq!(style.animation_time, 0.0);
        assert_eq!(style.scroll_animation, ScrollAnimation::none());
        assert_eq!(style.interaction.tooltip_delay, 0.42);
        assert_eq!(style.text_styles[&TextStyle::Body].size, 16.0);
        assert_eq!(style.text_styles[&TextStyle::Small].size, 14.0);
        assert_eq!(style.text_styles[&TextStyle::Heading].size, 30.0);
    }

    fn contrast_ratio(a: Color32, b: Color32) -> f32 {
        let (lighter, darker) = {
            let a = relative_luminance(a);
            let b = relative_luminance(b);
            if a > b { (a, b) } else { (b, a) }
        };
        (lighter + 0.05) / (darker + 0.05)
    }

    fn relative_luminance(color: Color32) -> f32 {
        fn channel(value: u8) -> f32 {
            let value = f32::from(value) / 255.0;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }
}
