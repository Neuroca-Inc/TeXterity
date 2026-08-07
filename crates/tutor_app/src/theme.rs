use egui::{Color32, Context, CornerRadius, Stroke, Style, Theme, ThemePreference, Visuals};

use crate::settings::{AppSettings, ThemeChoice};

/// Centralized color and shape vocabulary for every screen.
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
}

impl ThemeTokens {
    pub fn dark(high_contrast: bool) -> Self {
        if high_contrast {
            return Self {
                background: Color32::BLACK,
                panel: Color32::from_rgb(12, 17, 29),
                raised: Color32::from_rgb(25, 34, 53),
                text: Color32::WHITE,
                muted_text: Color32::from_rgb(218, 226, 241),
                accent: Color32::from_rgb(78, 255, 227),
                accent_warm: Color32::from_rgb(255, 203, 93),
                success: Color32::from_rgb(104, 255, 151),
                error: Color32::from_rgb(255, 118, 133),
                focus: Color32::from_rgb(255, 226, 99),
                border: Color32::WHITE,
            };
        }
        Self {
            background: Color32::from_rgb(10, 15, 29),
            panel: Color32::from_rgb(17, 25, 45),
            raised: Color32::from_rgb(27, 39, 67),
            text: Color32::from_rgb(241, 246, 255),
            muted_text: Color32::from_rgb(157, 171, 199),
            accent: Color32::from_rgb(73, 211, 195),
            accent_warm: Color32::from_rgb(255, 184, 77),
            success: Color32::from_rgb(90, 214, 135),
            error: Color32::from_rgb(246, 105, 120),
            focus: Color32::from_rgb(255, 211, 92),
            border: Color32::from_rgb(53, 70, 104),
        }
    }

    pub fn light(high_contrast: bool) -> Self {
        if high_contrast {
            return Self {
                background: Color32::WHITE,
                panel: Color32::WHITE,
                raised: Color32::from_rgb(240, 244, 249),
                text: Color32::BLACK,
                muted_text: Color32::from_rgb(45, 50, 58),
                accent: Color32::from_rgb(0, 103, 92),
                accent_warm: Color32::from_rgb(127, 67, 0),
                success: Color32::from_rgb(0, 112, 52),
                error: Color32::from_rgb(173, 0, 38),
                focus: Color32::from_rgb(112, 66, 0),
                border: Color32::BLACK,
            };
        }
        Self {
            background: Color32::from_rgb(247, 249, 252),
            panel: Color32::WHITE,
            raised: Color32::from_rgb(235, 241, 247),
            text: Color32::from_rgb(25, 32, 45),
            muted_text: Color32::from_rgb(91, 104, 126),
            accent: Color32::from_rgb(0, 130, 116),
            accent_warm: Color32::from_rgb(178, 101, 0),
            success: Color32::from_rgb(28, 139, 73),
            error: Color32::from_rgb(192, 49, 71),
            focus: Color32::from_rgb(167, 97, 0),
            border: Color32::from_rgb(195, 205, 221),
        }
    }
}

/// Apply scale, visuals, focus affordances, and stable widget geometry.
pub fn apply(ctx: &Context, settings: &AppSettings) -> ThemeTokens {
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
    visuals.panel_fill = tokens.panel;
    visuals.window_fill = tokens.panel;
    visuals.extreme_bg_color = tokens.background;
    visuals.faint_bg_color = tokens.raised;
    visuals.override_text_color = Some(tokens.text);
    visuals.selection.bg_fill = tokens.accent;
    visuals.selection.stroke = Stroke::new(1.5, tokens.text);
    visuals.hyperlink_color = tokens.accent;
    visuals.warn_fg_color = tokens.accent_warm;
    visuals.error_fg_color = tokens.error;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, tokens.border);
    visuals.widgets.inactive.bg_fill = tokens.raised;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, tokens.border);
    visuals.widgets.hovered.bg_fill = tokens.raised.gamma_multiply(1.25);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5, tokens.accent);
    visuals.widgets.active.bg_fill = tokens.accent.gamma_multiply(0.35);
    visuals.widgets.active.bg_stroke = Stroke::new(2.0, tokens.accent);
    visuals.widgets.open.bg_fill = tokens.raised;
    visuals.widgets.open.bg_stroke = Stroke::new(1.5, tokens.accent);
    let rounding = CornerRadius::same(8);
    visuals.widgets.noninteractive.corner_radius = rounding;
    visuals.widgets.inactive.corner_radius = rounding;
    visuals.widgets.hovered.corner_radius = rounding;
    visuals.widgets.active.corner_radius = rounding;
    visuals.widgets.open.corner_radius = rounding;

    let mut style: Style = (*ctx.style_of(active_theme)).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.interact_size.y = 36.0;
    ctx.set_style_of(active_theme, style);
    tokens
}
