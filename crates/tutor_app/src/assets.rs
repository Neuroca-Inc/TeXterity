//! Embedded, offline visual assets shared by the native UI.

use std::sync::Arc;

use egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, Id, Image, Response, RichText,
    TextureHandle, TextureOptions, Ui, WidgetInfo, WidgetType, vec2,
};

pub use lucide_icons::Icon as LucideIcon;

const IBM_PLEX_SANS_REGULAR: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/fonts/IBMPlexSans-Regular.ttf"
));
const IBM_PLEX_SANS_MEDIUM: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/fonts/IBMPlexSans-Medium.ttf"
));
const IBM_PLEX_MONO_REGULAR: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/fonts/IBMPlexMono-Regular.ttf"
));
const TEXTERITY_LOGO_SVG: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/texterity.svg"
));

const SANS_REGULAR_KEY: &str = "texterity-ibm-plex-sans-regular";
const SANS_MEDIUM_KEY: &str = "texterity-ibm-plex-sans-medium";
const MONO_REGULAR_KEY: &str = "texterity-ibm-plex-mono-regular";
const LUCIDE_KEY: &str = "texterity-lucide-1.28";
const ASSET_STATE_KEY: &str = "texterity-visual-assets-v1";

/// Named egui family for medium-weight headings and controls.
pub const SANS_MEDIUM_FAMILY: &str = "TeXterity IBM Plex Sans Medium";

/// Named egui family that isolates Lucide's private-use glyphs from text fallbacks.
pub const LUCIDE_FAMILY: &str = "TeXterity Lucide 1.28";

#[derive(Clone)]
struct AssetState {
    logo: TextureHandle,
}

/// Install bundled fonts and the deterministically rasterized TeXterity logo.
///
/// This is idempotent for a context. The default egui fonts remain available
/// after IBM Plex as fallbacks, and no system font or network lookup occurs.
pub fn install(ctx: &Context) {
    if asset_state(ctx).is_some() {
        return;
    }

    ctx.set_fonts(font_definitions());

    let logo_image = rasterize_logo().expect("the embedded TeXterity logo must be valid SVG");
    let logo = ctx.load_texture("texterity-logo-svg-v1", logo_image, TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(asset_state_id(), AssetState { logo }));
}

/// Return a retained handle to the real TeXterity logo texture.
pub fn logo_texture(ctx: &Context) -> TextureHandle {
    install(ctx);
    asset_state(ctx)
        .expect("visual assets must exist after installation")
        .logo
}

/// Paint the real TeXterity logo at an exact square size with accessible alt text.
pub fn logo(ui: &mut Ui, size: f32) -> Response {
    let texture = logo_texture(ui.ctx());
    ui.add(
        Image::new((texture.id(), texture.size_vec2()))
            .fit_to_exact_size(vec2(size, size))
            .alt_text("TeXterity logo"),
    )
}

/// Build a Lucide icon glyph with the correct isolated font family.
pub fn icon(icon: LucideIcon, size: f32, color: Color32) -> RichText {
    RichText::new(char::from(icon).to_string())
        .family(named_family(LUCIDE_FAMILY))
        .size(size)
        .color(color)
}

/// Paint an icon-only button with a real Lucide glyph and an accessible name.
pub fn icon_button(
    ui: &mut Ui,
    icon_name: LucideIcon,
    accessible_label: &str,
    size: f32,
    color: Color32,
) -> Response {
    let response = ui.add(
        egui::Button::new(icon(icon_name, size, color))
            .min_size(vec2(40.0, 40.0))
            .corner_radius(5),
    );
    response.widget_info(|| {
        WidgetInfo::labeled(WidgetType::Button, response.enabled(), accessible_label)
    });
    response.on_hover_text(accessible_label)
}

/// Font family used for the app's medium-weight headings and buttons.
pub fn medium_family() -> FontFamily {
    named_family(SANS_MEDIUM_FAMILY)
}

fn named_family(name: &'static str) -> FontFamily {
    FontFamily::Name(Arc::from(name))
}

fn asset_state_id() -> Id {
    Id::new(ASSET_STATE_KEY)
}

fn asset_state(ctx: &Context) -> Option<AssetState> {
    ctx.data(|data| data.get_temp(asset_state_id()))
}

fn font_definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        SANS_REGULAR_KEY.to_owned(),
        FontData::from_static(IBM_PLEX_SANS_REGULAR).into(),
    );
    fonts.font_data.insert(
        SANS_MEDIUM_KEY.to_owned(),
        FontData::from_static(IBM_PLEX_SANS_MEDIUM).into(),
    );
    fonts.font_data.insert(
        MONO_REGULAR_KEY.to_owned(),
        FontData::from_static(IBM_PLEX_MONO_REGULAR).into(),
    );
    fonts.font_data.insert(
        LUCIDE_KEY.to_owned(),
        FontData::from_static(lucide_icons::LUCIDE_FONT_BYTES).into(),
    );

    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, SANS_REGULAR_KEY.to_owned());
    let mut medium = vec![SANS_MEDIUM_KEY.to_owned()];
    medium.extend(proportional.iter().cloned());
    fonts.families.insert(medium_family(), medium);

    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, MONO_REGULAR_KEY.to_owned());
    let mut lucide = vec![LUCIDE_KEY.to_owned()];
    lucide.extend(
        fonts
            .families
            .get(&FontFamily::Proportional)
            .into_iter()
            .flatten()
            .cloned(),
    );
    fonts.families.insert(named_family(LUCIDE_FAMILY), lucide);
    fonts
}

fn rasterize_logo() -> Result<egui::ColorImage, String> {
    let mut options = resvg::usvg::Options::default();
    // The supplied SVG uses the generic `serif` family for its superscript.
    // Resolving that generic name to a bundled face makes the output identical
    // on every supported desktop and keeps the superscript from disappearing.
    let fontdb = options.fontdb_mut();
    fontdb.load_font_data(IBM_PLEX_SANS_MEDIUM.to_vec());
    fontdb.set_serif_family("IBM Plex Sans");
    egui_extras::image::load_svg_bytes(TEXTERITY_LOGO_SVG, &options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_rasterization_keeps_the_superscript() {
        let image = rasterize_logo().expect("logo should rasterize");
        assert_eq!(image.size, [512, 512]);

        let mut white_pixels = 0;
        for y in 115..215 {
            for x in 390..470 {
                let pixel = image.pixels[y * image.size[0] + x];
                if pixel.r() > 220 && pixel.g() > 225 && pixel.b() > 235 {
                    white_pixels += 1;
                }
            }
        }
        assert!(
            white_pixels > 80,
            "the logo superscript is missing ({white_pixels} light pixels)"
        );
    }

    #[test]
    fn bundled_font_payloads_are_nonempty() {
        assert_eq!(IBM_PLEX_SANS_REGULAR.len(), 200_500);
        assert_eq!(IBM_PLEX_SANS_MEDIUM.len(), 202_460);
        assert_eq!(IBM_PLEX_MONO_REGULAR.len(), 155_940);
        assert!(!lucide_icons::LUCIDE_FONT_BYTES.is_empty());
    }
}
