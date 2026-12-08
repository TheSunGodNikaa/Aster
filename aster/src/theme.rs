use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke};

// ---------------------------------------------------------------------------------------
//  ASTER Billing design system (Stitch "aster_billing_design_system.md")
//  Colour tokens, radii, outlines, shadows and motion timing are applied here.
//  Fonts and individual components are intentionally left as they were.
// ---------------------------------------------------------------------------------------

/// THE single source of truth for colours (light mode). Every screen should import from here
/// (`use crate::theme::color::*;` or `theme::color::PRIMARY`) instead of writing
/// `Color32::from_rgb(..)` itself, so changing a value here restyles the whole app.
pub(crate) mod color {
    use eframe::egui::Color32;

    pub(crate) const PRIMARY: Color32 = Color32::from_rgb(0x5B, 0x41, 0x8B);
    pub(crate) const PRIMARY_DEEP: Color32 = Color32::from_rgb(0x4A, 0x32, 0x78);
    pub(crate) const PRIMARY_SOFT: Color32 = Color32::from_rgb(0xAA, 0x98, 0xD0);
    pub(crate) const ON_PRIMARY: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    pub(crate) const PRIMARY_CONTAINER: Color32 = Color32::from_rgb(0xF1, 0xED, 0xF8);
    pub(crate) const ON_PRIMARY_CONTAINER: Color32 = Color32::from_rgb(0x3B, 0x20, 0x69);
    pub(crate) const SECONDARY_CONTAINER: Color32 = Color32::from_rgb(0xE9, 0xD9, 0xFF);

    pub(crate) const SUCCESS: Color32 = Color32::from_rgb(0x2D, 0x92, 0x5E);
    pub(crate) const SUCCESS_CONTAINER: Color32 = Color32::from_rgb(0xE8, 0xF5, 0xEE);
    pub(crate) const ON_SUCCESS_CONTAINER: Color32 = Color32::from_rgb(0x26, 0x6E, 0x48);
    pub(crate) const WARNING: Color32 = Color32::from_rgb(0xA6, 0x68, 0x08);
    pub(crate) const WARNING_CONTAINER: Color32 = Color32::from_rgb(0xFE, 0xF3, 0xDC);
    pub(crate) const ON_WARNING_CONTAINER: Color32 = Color32::from_rgb(0x6E, 0x43, 0x04);
    pub(crate) const ERROR: Color32 = Color32::from_rgb(0xB0, 0x3A, 0x3A);
    pub(crate) const ERROR_CONTAINER: Color32 = Color32::from_rgb(0xFD, 0xF0, 0xF0);
    pub(crate) const ON_ERROR_CONTAINER: Color32 = Color32::from_rgb(0x8C, 0x26, 0x26);

    pub(crate) const BACKGROUND: Color32 = Color32::from_rgb(0xF6, 0xF5, 0xF9);
    pub(crate) const SURFACE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    pub(crate) const SURFACE_LOW: Color32 = Color32::from_rgb(0xFA, 0xF9, 0xFC);
    pub(crate) const SURFACE_HIGH: Color32 = Color32::from_rgb(0xF1, 0xED, 0xF8);
    pub(crate) const SURFACE_HIGHEST: Color32 = Color32::from_rgb(0xE7, 0xDF, 0xF1);
    pub(crate) const ON_SURFACE: Color32 = Color32::from_rgb(0x2B, 0x27, 0x34);
    pub(crate) const ON_SURFACE_VARIANT: Color32 = Color32::from_rgb(0x64, 0x5E, 0x6F);
    pub(crate) const OUTLINE: Color32 = Color32::from_rgb(0x7F, 0x78, 0x8B);
    pub(crate) const OUTLINE_VARIANT: Color32 = Color32::from_rgb(0xE2, 0xDF, 0xE8);
}

/// `rounded.DEFAULT` – buttons, inputs, cards, table containers.
pub(crate) const RADIUS: u8 = 8;
/// `rounded.md` – modal dialogs and large cards.
pub(crate) const RADIUS_MD: u8 = 12;

/// Standard white surface card (1px outline, 12px radius, 20px padding). Use this instead of
/// hand-built `Frame::new().fill(..).stroke(..)` so every card in the app looks the same.
#[allow(dead_code)]
pub(crate) fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(color::SURFACE)
        .stroke(Stroke::new(1.0, color::OUTLINE_VARIANT))
        .corner_radius(RADIUS_MD)
        .inner_margin(egui::Margin::same(20))
}

/// Colour roles used to build egui's `Visuals` (Material-style names, 1:1 with the .md file).
struct Palette {
    dark: bool,
    primary: Color32,
    primary_container: Color32,
    on_primary_container: Color32,
    secondary_container: Color32,
    error: Color32,
    warning: Color32,
    background: Color32,
    surface: Color32,
    surface_low: Color32,
    surface_high: Color32,
    surface_highest: Color32,
    on_surface: Color32,
    on_surface_variant: Color32,
    outline_variant: Color32,
    shadow: Color32,
}

const LIGHT: Palette = Palette {
    dark: false,
    primary: color::PRIMARY,
    primary_container: color::PRIMARY_CONTAINER,
    on_primary_container: color::ON_PRIMARY_CONTAINER,
    secondary_container: color::SECONDARY_CONTAINER,
    error: color::ERROR,
    warning: color::WARNING,
    background: color::BACKGROUND,
    surface: color::SURFACE,
    surface_low: color::SURFACE_LOW,
    surface_high: color::SURFACE_HIGH,
    surface_highest: color::SURFACE_HIGHEST,
    on_surface: color::ON_SURFACE,
    on_surface_variant: color::ON_SURFACE_VARIANT,
    outline_variant: color::OUTLINE_VARIANT,
    // 0 4px 16px rgba(43, 39, 52, 0.08)
    shadow: Color32::from_rgba_premultiplied(3, 3, 4, 20),
};

const DARK: Palette = Palette {
    dark: true,
    primary: Color32::from_rgb(0xD4, 0xBB, 0xFF),
    primary_container: Color32::from_rgb(0x5B, 0x41, 0x8B),
    on_primary_container: Color32::from_rgb(0xF1, 0xED, 0xF8),
    secondary_container: Color32::from_rgb(0x4F, 0x44, 0x62),
    error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
    warning: Color32::from_rgb(0xE2, 0xC4, 0x70),
    background: Color32::from_rgb(0x15, 0x11, 0x1E),
    surface: Color32::from_rgb(0x1D, 0x1A, 0x26),
    surface_low: Color32::from_rgb(0x1D, 0x1A, 0x26),
    surface_high: Color32::from_rgb(0x2C, 0x28, 0x35),
    surface_highest: Color32::from_rgb(0x37, 0x33, 0x40),
    on_surface: Color32::from_rgb(0xE7, 0xDF, 0xF1),
    on_surface_variant: Color32::from_rgb(0xCB, 0xC4, 0xD1),
    outline_variant: Color32::from_rgb(0x4A, 0x45, 0x50),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 96),
};

/// `motion.state-change` – hover / focus transitions (140ms).
const STATE_CHANGE_SECS: f32 = 0.14;

pub(crate) fn set_light_theme(ctx: &egui::Context) {
    ctx.set_zoom_factor(1.05);
    install_fonts(ctx);
    apply(ctx, &LIGHT);
}

/// Dark companion palette from the design system. Not wired to anything yet; call it from a
/// theme toggle when you want dark mode (fonts are already installed by `set_light_theme`).
#[allow(dead_code)]
pub(crate) fn set_dark_theme(ctx: &egui::Context) {
    apply(ctx, &DARK);
}

// ---- fonts -----------------------------------------------------------------------------
// Put these static .ttf files in  <project>/assets/fonts/  (next to your other assets):
//   InstrumentSans-Regular.ttf   InstrumentSans-SemiBold.ttf
//   RedHatText-SemiBold.ttf      RedHatText-Bold.ttf
//   RedHatMono-Medium.ttf
const INSTRUMENT_REGULAR: &[u8] = include_bytes!("../assets/fonts/InstrumentSans-Regular.ttf");
const INSTRUMENT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/InstrumentSans-SemiBold.ttf");
const REDHAT_TEXT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/RedHatText-SemiBold.ttf");
const REDHAT_TEXT_BOLD: &[u8] = include_bytes!("../assets/fonts/RedHatText-Bold.ttf");
const REDHAT_MONO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/RedHatMono-Medium.ttf");

/// body-md / body-sm – Instrument Sans Regular (also egui's default proportional font).
pub(crate) fn body_family() -> egui::FontFamily {
    egui::FontFamily::Proportional
}
/// label-lg / label-sm – Instrument Sans SemiBold.
pub(crate) fn label_family() -> egui::FontFamily {
    egui::FontFamily::Name("Aster Label".into())
}
/// title-md / headline-md – Red Hat Text SemiBold.
pub(crate) fn heading_family() -> egui::FontFamily {
    egui::FontFamily::Name("Aster Heading".into())
}
/// display / headline-lg – Red Hat Text Bold (the existing "Aster Brand" family).
pub(crate) fn display_family() -> egui::FontFamily {
    egui::FontFamily::Name("Aster Brand".into())
}
/// mono-md – Red Hat Mono Medium, for amounts, invoice numbers, HSN and GST rates.
pub(crate) fn mono_family() -> egui::FontFamily {
    egui::FontFamily::Name("Aster Mono".into())
}

#[allow(dead_code)]
pub(crate) fn body(size: f32) -> egui::FontId {
    egui::FontId::new(size, body_family())
}
#[allow(dead_code)]
pub(crate) fn label(size: f32) -> egui::FontId {
    egui::FontId::new(size, label_family())
}
#[allow(dead_code)]
pub(crate) fn heading(size: f32) -> egui::FontId {
    egui::FontId::new(size, heading_family())
}
#[allow(dead_code)]
pub(crate) fn mono(size: f32) -> egui::FontId {
    egui::FontId::new(size, mono_family())
}

fn install_fonts(ctx: &egui::Context) {
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    let add = |fonts: &mut egui::FontDefinitions, name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(egui::FontData::from_static(bytes)));
    };
    add(&mut fonts, "aster_instrument_regular", INSTRUMENT_REGULAR);
    add(&mut fonts, "aster_instrument_semibold", INSTRUMENT_SEMIBOLD);
    add(&mut fonts, "aster_redhat_semibold", REDHAT_TEXT_SEMIBOLD);
    add(&mut fonts, "aster_redhat_bold", REDHAT_TEXT_BOLD);
    add(&mut fonts, "aster_redhat_mono", REDHAT_MONO_MEDIUM);

    // Segoe UI stays as the fallback (Windows only) so glyphs such as the rupee sign always render.
    let mut fallback: Vec<String> = Vec::new();
    if let Some(windows_dir) = std::env::var_os("WINDIR") {
        let fonts_dir = std::path::PathBuf::from(windows_dir).join("Fonts");
        if let Ok(bytes) = std::fs::read(fonts_dir.join("segoeui.ttf")) {
            fonts.font_data.insert("aster_segoe_ui".to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            fallback.push("aster_segoe_ui".to_owned());
        }
    }
    // egui's built-in fonts come last in every chain.
    let defaults_prop = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    let defaults_mono = fonts.families.get(&egui::FontFamily::Monospace).cloned().unwrap_or_default();
    let chain = |primary: &str, tail: &[String], extra: &[String]| -> Vec<String> {
        let mut v = vec![primary.to_owned()];
        v.extend(tail.iter().cloned());
        v.extend(extra.iter().cloned());
        v
    };

    fonts.families.insert(egui::FontFamily::Proportional, chain("aster_instrument_regular", &fallback, &defaults_prop));
    fonts.families.insert(egui::FontFamily::Monospace, chain("aster_redhat_mono", &fallback, &defaults_mono));
    fonts.families.insert(label_family(), chain("aster_instrument_semibold", &fallback, &defaults_prop));
    fonts.families.insert(heading_family(), chain("aster_redhat_semibold", &fallback, &defaults_prop));
    fonts.families.insert(display_family(), chain("aster_redhat_bold", &fallback, &defaults_prop));
    fonts.families.insert(mono_family(), chain("aster_redhat_mono", &fallback, &defaults_mono));
    ctx.set_fonts(fonts);
}

fn apply(ctx: &egui::Context, c: &Palette) {
    let mut v = if c.dark { egui::Visuals::dark() } else { egui::Visuals::light() };

    // Surfaces: white cards / panels sit on the lavender-gray canvas.
    v.panel_fill = c.background;
    v.window_fill = c.surface;
    v.window_stroke = Stroke::new(1.0, c.outline_variant);
    v.window_corner_radius = CornerRadius::same(RADIUS_MD);
    v.menu_corner_radius = CornerRadius::same(RADIUS);
    v.faint_bg_color = c.surface_low; // table stripes / inset panels
    v.extreme_bg_color = c.surface; // text inputs
    v.code_bg_color = c.surface_high;

    // Shadows are reserved for floating overlays (menus, popups, modals).
    let shadow = egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: c.shadow };
    v.window_shadow = shadow;
    v.popup_shadow = shadow;

    // Text.
    v.override_text_color = None;
    v.weak_text_color = Some(c.on_surface_variant);
    v.hyperlink_color = c.primary;
    v.warn_fg_color = c.warning;
    v.error_fg_color = c.error;

    // Selection / active state and focus ring (brand purple).
    v.selection.bg_fill = if c.dark { c.primary_container } else { c.secondary_container };
    v.selection.stroke = Stroke::new(1.0, c.primary);

    // Widget states: 1px low-contrast outlines, 8px radius, tonal hover.
    let radius = CornerRadius::same(RADIUS);

    let w = &mut v.widgets.noninteractive;
    w.bg_fill = c.surface;
    w.weak_bg_fill = c.surface;
    w.bg_stroke = Stroke::new(1.0, c.outline_variant); // separators, frames
    w.fg_stroke = Stroke::new(1.0, c.on_surface);
    w.corner_radius = radius;

    let w = &mut v.widgets.inactive;
    w.bg_fill = c.surface_low;
    w.weak_bg_fill = c.surface_low; // button fill
    w.bg_stroke = Stroke::new(1.0, c.outline_variant);
    w.fg_stroke = Stroke::new(1.0, c.on_surface);
    w.corner_radius = radius;
    w.expansion = 0.0;

    let w = &mut v.widgets.hovered;
    w.bg_fill = c.primary_container;
    w.weak_bg_fill = c.primary_container;
    w.bg_stroke = Stroke::new(1.0, c.primary.gamma_multiply(0.35));
    w.fg_stroke = Stroke::new(1.5, c.on_primary_container);
    w.corner_radius = radius;
    w.expansion = 0.0;

    let w = &mut v.widgets.active;
    w.bg_fill = c.surface_highest;
    w.weak_bg_fill = c.surface_highest;
    w.bg_stroke = Stroke::new(1.0, c.primary);
    w.fg_stroke = Stroke::new(1.5, c.on_primary_container);
    w.corner_radius = radius;
    w.expansion = 0.0;

    let w = &mut v.widgets.open;
    w.bg_fill = c.primary_container;
    w.weak_bg_fill = c.primary_container;
    w.bg_stroke = Stroke::new(1.0, c.outline_variant);
    w.fg_stroke = Stroke::new(1.0, c.on_primary_container);
    w.corner_radius = radius;

    ctx.set_visuals(v);

    // 140ms state-change timing for hover / focus transitions.
    ctx.style_mut(|style| {
        style.animation_time = STATE_CHANGE_SECS;
        // Design-system type scale for every default widget.
        use egui::TextStyle;
        style.text_styles = [
            (TextStyle::Heading, heading(20.0)),   // headline-md
            (TextStyle::Body, body(14.0)),         // body-md
            (TextStyle::Button, label(14.0)),      // label-lg
            (TextStyle::Small, body(12.0)),        // body-sm
            (TextStyle::Monospace, mono(13.0)),    // mono-md
        ]
        .into();
    });
}

pub(crate) fn brand_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, display_family())
}

pub(crate) fn paint_cover(ui: &egui::Ui, texture: &egui::TextureHandle, bounds: Rect) {
    let image_size = texture.size_vec2();
    let viewport_ratio = bounds.width() / bounds.height();
    let image_ratio = image_size.x / image_size.y;
    let uv = if image_ratio > viewport_ratio {
        let visible_width = viewport_ratio / image_ratio;
        let margin = (1.0 - visible_width) / 2.0;
        Rect::from_min_max(Pos2::new(margin, 0.0), Pos2::new(1.0 - margin, 1.0))
    } else {
        let visible_height = image_ratio / viewport_ratio;
        let margin = (1.0 - visible_height) / 2.0;
        Rect::from_min_max(Pos2::new(0.0, margin), Pos2::new(1.0, 1.0 - margin))
    };
    ui.painter().image(texture.id(), bounds, uv, Color32::WHITE);
}
