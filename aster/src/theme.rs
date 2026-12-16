#![allow(dead_code)] // Palette and typography tokens are kept for screens not yet migrated.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Ui, Vec2};
use std::f32::consts::PI;

// ---------------------------------------------------------------------------------------
//  ASTER design system (single source of truth)
//  design.md is the visual spec. This module centralizes tokens and reusable styling.
//  Limitations: egui does not expose CSS line-height/letter-spacing or native
//  Apple-continuous-corner (G2) geometry. We approximate continuous corners with a
//  reusable superellipse-like path and keep hitboxes aligned to the     same rect.
// ---------------------------------------------------------------------------------------

/// Global color tokens (light mode). Screens should import from here instead of hardcoding.
pub(crate) mod color {
    use eframe::egui::Color32;

    // Brand
    pub(crate) const BRAND_PURPLE: Color32 = Color32::from_rgb(0x5B, 0x41, 0x8B);
    pub(crate) const BRAND_PURPLE_DEEP: Color32 = Color32::from_rgb(0x4A, 0x32, 0x78);

    // Primary / secondary / tertiary
    pub(crate) const PRIMARY: Color32 = BRAND_PURPLE;
    pub(crate) const PRIMARY_DEEP: Color32 = BRAND_PURPLE_DEEP;
    pub(crate) const PRIMARY_SOFT: Color32 = Color32::from_rgb(0xAA, 0x98, 0xD0);
    pub(crate) const ON_PRIMARY: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    pub(crate) const PRIMARY_CONTAINER: Color32 = Color32::from_rgb(0xF1, 0xED, 0xF8);
    pub(crate) const ON_PRIMARY_CONTAINER: Color32 = Color32::from_rgb(0x3B, 0x20, 0x69);
    pub(crate) const SECONDARY: Color32 = Color32::from_rgb(0x6E, 0x61, 0x82);
    pub(crate) const SECONDARY_CONTAINER: Color32 = Color32::from_rgb(0xE9, 0xD9, 0xFF);
    pub(crate) const ON_SECONDARY_CONTAINER: Color32 = Color32::from_rgb(0x2E, 0x24, 0x40);
    pub(crate) const TERTIARY: Color32 = Color32::from_rgb(0x7A, 0x5A, 0x6A);
    pub(crate) const TERTIARY_CONTAINER: Color32 = Color32::from_rgb(0xF6, 0xE7, 0xEE);

    // Surfaces / text / outlines
    pub(crate) const BACKGROUND: Color32 = Color32::from_rgb(0xF6, 0xF5, 0xF9);
    pub(crate) const SURFACE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    pub(crate) fn auth_surface() -> Color32 {
        Color32::from_rgba_unmultiplied(255, 255, 255, 248)
    }
    pub(crate) fn notification_shadow() -> Color32 {
        Color32::from_rgba_unmultiplied(0x32, 0x2C, 0x38, 92)
    }
    pub(crate) const SURFACE_LOW: Color32 = Color32::from_rgb(0xFA, 0xF9, 0xFC);
    pub(crate) const SURFACE_CONTAINER_LOW: Color32 = SURFACE_LOW;
    pub(crate) const SURFACE_CONTAINER: Color32 = Color32::from_rgb(0xF6, 0xF5, 0xF9);
    pub(crate) const SURFACE_HIGH: Color32 = Color32::from_rgb(0xF1, 0xED, 0xF8);
    pub(crate) const SURFACE_CONTAINER_HIGH: Color32 = SURFACE_HIGH;
    pub(crate) const SURFACE_HIGHEST: Color32 = Color32::from_rgb(0xE7, 0xDF, 0xF1);
    pub(crate) const SURFACE_CONTAINER_HIGHEST: Color32 = SURFACE_HIGHEST;
    pub(crate) const ON_SURFACE: Color32 = Color32::from_rgb(0x2B, 0x27, 0x34);
    pub(crate) const ON_SURFACE_VARIANT: Color32 = Color32::from_rgb(0x64, 0x5E, 0x6F);
    pub(crate) const MUTED_TEXT: Color32 = ON_SURFACE_VARIANT;
    pub(crate) const OUTLINE: Color32 = Color32::from_rgb(0x7F, 0x78, 0x8B);
    pub(crate) const OUTLINE_VARIANT: Color32 = Color32::from_rgb(0xE2, 0xDF, 0xE8);

    // Status
    pub(crate) const SUCCESS: Color32 = Color32::from_rgb(0x2D, 0x92, 0x5E);
    #[allow(dead_code)] // Shared semantic token for screens not migrated yet.
    pub(crate) const SUCCESS_TEXT: Color32 = ON_SUCCESS_CONTAINER;
    pub(crate) const SUCCESS_CONTAINER: Color32 = Color32::from_rgb(0xE8, 0xF5, 0xEE);
    pub(crate) const ON_SUCCESS_CONTAINER: Color32 = Color32::from_rgb(0x26, 0x6E, 0x48);
    pub(crate) const WARNING: Color32 = Color32::from_rgb(0xA6, 0x68, 0x08);
    #[allow(dead_code)] // Shared semantic token for screens not migrated yet.
    pub(crate) const WARNING_TEXT: Color32 = ON_WARNING_CONTAINER;
    pub(crate) const WARNING_CONTAINER: Color32 = Color32::from_rgb(0xFE, 0xF3, 0xDC);
    pub(crate) const ON_WARNING_CONTAINER: Color32 = Color32::from_rgb(0x6E, 0x43, 0x04);
    pub(crate) const ERROR: Color32 = Color32::from_rgb(0xB0, 0x3A, 0x3A);
    #[allow(dead_code)] // Shared semantic token for screens not migrated yet.
    pub(crate) const YELLOW: Color32 = Color32::from_rgb(0xAA, 0x82, 0x0A);
    pub(crate) const YELLOW_CONTAINER: Color32 = Color32::from_rgb(0xFB, 0xF4, 0xD3);
    #[allow(dead_code)] // Shared semantic token for screens not migrated yet.
    pub(crate) const INFO: Color32 = Color32::from_rgb(0x36, 0x68, 0xB2);
    #[allow(dead_code)]
    pub(crate) const INFO_TEXT: Color32 = Color32::from_rgb(0x28, 0x5A, 0xA0);
    #[allow(dead_code)]
    pub(crate) const INFO_CONTAINER: Color32 = Color32::from_rgb(0xE2, 0xEC, 0xFA);
    #[allow(dead_code)]
    pub(crate) const PINK_TEXT: Color32 = Color32::from_rgb(0xAA, 0x32, 0x5A);
    #[allow(dead_code)]
    pub(crate) const PINK_CONTAINER: Color32 = Color32::from_rgb(0xFA, 0xE4, 0xED);
    #[allow(dead_code)]
    pub(crate) const CYAN_TEXT: Color32 = Color32::from_rgb(0x1E, 0x64, 0x78);
    #[allow(dead_code)]
    pub(crate) const CYAN_CONTAINER: Color32 = Color32::from_rgb(0xE0, 0xF0, 0xF4);
    #[allow(dead_code)]
    pub(crate) const WARNING_DARK: Color32 = Color32::from_rgb(0xCC, 0x5C, 0x24);

    // Distinct report series colors and intermediate surface tones.
    #[allow(dead_code)]
    pub(crate) const CHART_MAGENTA: Color32 = Color32::from_rgb(0xAC, 0x46, 0x80);
    #[allow(dead_code)]
    pub(crate) const CHART_BLUE: Color32 = Color32::from_rgb(0x34, 0x62, 0xAA);
    #[allow(dead_code)]
    pub(crate) const CHART_TEAL: Color32 = Color32::from_rgb(0x20, 0x84, 0x8C);
    #[allow(dead_code)]
    pub(crate) const MUTED_SOFT: Color32 = Color32::from_rgb(0x8A, 0x84, 0x96);
    #[allow(dead_code)]
    pub(crate) const OUTLINE_MEDIUM: Color32 = Color32::from_rgb(0xC4, 0xBF, 0xD0);
    #[allow(dead_code)]
    pub(crate) const SURFACE_SUBTLE: Color32 = Color32::from_rgb(0xF9, 0xF8, 0xFC);
    pub(crate) const ERROR_CONTAINER: Color32 = Color32::from_rgb(0xFD, 0xF0, 0xF0);
    pub(crate) const ON_ERROR_CONTAINER: Color32 = Color32::from_rgb(0x8C, 0x26, 0x26);

    // Legacy aliases used by existing code.
    pub(crate) const TEXT: Color32 = ON_SURFACE;
}

pub(crate) mod radius {
    pub(crate) const SMALL: u8 = 4;
    pub(crate) const DEFAULT: u8 = 8;
    pub(crate) const MD: u8 = 12;
    pub(crate) const LG: u8 = 16;
    pub(crate) const FULL: u8 = 255; // pill
}

/// Backward-compatible radius constants.
pub(crate) const RADIUS: u8 = radius::DEFAULT;
pub(crate) const RADIUS_MD: u8 = radius::MD;
pub(crate) const RADIUS_SM: u8 = radius::SMALL;
pub(crate) const RADIUS_LG: u8 = radius::LG;

pub(crate) mod space {
    pub(crate) const GUTTER_XS: f32 = 4.0;
    pub(crate) const GUTTER_SM: f32 = 8.0;
    pub(crate) const GUTTER_MD: f32 = 16.0;
    pub(crate) const GUTTER_LG: f32 = 24.0;
    pub(crate) const GUTTER_XL: f32 = 32.0;
    pub(crate) const SECTION: f32 = 24.0;
    pub(crate) const PAGE_MARGIN: f32 = 24.0;
    pub(crate) const CARD_PADDING: f32 = 20.0;
    pub(crate) const COMPONENT_GAP: f32 = 16.0;
    pub(crate) const FIELD_HEIGHT: f32 = 34.0;
    pub(crate) const INVOICE_ROW_HEIGHT: f32 = 60.0;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Density {
    Comfortable,
    Compact,
}

impl Density {
    pub(crate) fn field_height(self) -> f32 {
        match self {
            Self::Comfortable => 34.0,
            Self::Compact => 28.0,
        }
    }
    pub(crate) fn row_height(self) -> f32 {
        match self {
            Self::Comfortable => 60.0,
            Self::Compact => 48.0,
        }
    }
    pub(crate) fn table_row_height(self) -> f32 {
        match self {
            Self::Comfortable => 40.0,
            Self::Compact => 32.0,
        }
    }
    pub(crate) fn gap(self) -> f32 {
        match self {
            Self::Comfortable => 16.0,
            Self::Compact => 10.0,
        }
    }
    pub(crate) fn small_gap(self) -> f32 {
        match self {
            Self::Comfortable => 8.0,
            Self::Compact => 6.0,
        }
    }
    pub(crate) fn card_padding(self) -> f32 {
        match self {
            Self::Comfortable => 20.0,
            Self::Compact => 14.0,
        }
    }
    pub(crate) fn page_margin(self) -> f32 {
        match self {
            Self::Comfortable => 24.0,
            Self::Compact => 16.0,
        }
    }
}

pub(crate) mod motion {
    use eframe::egui;

    pub(crate) const STATE_CHANGE_MS: u64 = 140;
    pub(crate) const SURFACE_ENTER_MS: u64 = 280;
    pub(crate) const SURFACE_EXIT_MS: u64 = 200;
    pub(crate) const STATE_CHANGE_SECS: f32 = 0.14;
    pub(crate) const SURFACE_ENTER_SECS: f32 = 0.28;
    pub(crate) const SURFACE_EXIT_SECS: f32 = 0.20;

    pub(crate) fn set_context(ctx: &egui::Context, reduced_motion: bool, compact_density: bool) {
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::unique("aster_reduced_motion"), reduced_motion);
            d.insert_temp(egui::Id::unique("aster_compact_density"), compact_density);
            d.insert_temp(
                egui::Id::unique("aster_anim_time"),
                if reduced_motion {
                    0.0_f32
                } else {
                    STATE_CHANGE_SECS
                },
            );
            d.insert_temp(
                egui::Id::unique("aster_enter_time"),
                if reduced_motion {
                    0.0_f32
                } else {
                    SURFACE_ENTER_SECS
                },
            );
            d.insert_temp(
                egui::Id::unique("aster_exit_time"),
                if reduced_motion {
                    0.0_f32
                } else {
                    SURFACE_EXIT_SECS
                },
            );
        });
    }

    pub(crate) fn reduced_motion(ctx: &egui::Context) -> bool {
        ctx.data(|d| {
            d.get_temp::<bool>(egui::Id::unique("aster_reduced_motion"))
                .unwrap_or(false)
        })
    }

    pub(crate) fn compact_density(ctx: &egui::Context) -> bool {
        ctx.data(|d| {
            d.get_temp::<bool>(egui::Id::unique("aster_compact_density"))
                .unwrap_or(false)
        })
    }

    pub(crate) fn density(ctx: &egui::Context) -> super::Density {
        if compact_density(ctx) {
            super::Density::Compact
        } else {
            super::Density::Comfortable
        }
    }

    /// State-change animation duration in seconds (0 when reduced motion is enabled).
    pub(crate) fn anim_secs(ctx: &egui::Context) -> f32 {
        ctx.data(|d| d.get_temp::<f32>(egui::Id::unique("aster_anim_time")))
            .unwrap_or(if reduced_motion(ctx) {
                0.0
            } else {
                STATE_CHANGE_SECS
            })
    }

    pub(crate) fn enter_secs(ctx: &egui::Context) -> f32 {
        ctx.data(|d| d.get_temp::<f32>(egui::Id::unique("aster_enter_time")))
            .unwrap_or(if reduced_motion(ctx) {
                0.0
            } else {
                SURFACE_ENTER_SECS
            })
    }

    pub(crate) fn exit_secs(ctx: &egui::Context) -> f32 {
        ctx.data(|d| d.get_temp::<f32>(egui::Id::unique("aster_exit_time")))
            .unwrap_or(if reduced_motion(ctx) {
                0.0
            } else {
                SURFACE_EXIT_SECS
            })
    }
}

/// Convenience for existing screen code.
pub(crate) fn anim(ctx: &egui::Context) -> f32 {
    motion::anim_secs(ctx)
}
pub(crate) fn density(ctx: &egui::Context) -> Density {
    motion::density(ctx)
}

pub(crate) fn apply_density(ui: &mut Ui) {
    let density = density(ui.ctx());
    let spacing = ui.spacing_mut();
    spacing.item_spacing = Vec2::new(density.gap(), density.small_gap());
    spacing.interact_size.y = density.field_height();
}

pub(crate) fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Page-enter fade/slide used by screens (except dashboard). Respects reduced motion.
///
/// The transition restarts whenever this screen was not drawn on the previous frame,
/// so switching tabs/screens plays it again. Using the cumulative frame counter (rather
/// than a pass counter) keeps egui's multi-pass layout from restarting it every frame.
pub(crate) fn page_fade_in(
    ui: &mut egui::Ui,
    id_salt: &str,
    add_content: impl FnOnce(&mut egui::Ui),
) {
    let now = ui.input(|i| i.time);
    let frame = ui.ctx().cumulative_frame_nr();
    let id = egui::Id::unique(("aster_page_fade", id_salt));
    let (start, last_frame) = ui
        .ctx()
        .data(|d| d.get_temp::<(f64, u64)>(id))
        .unwrap_or((now, 0));
    let reopened = last_frame == 0 || last_frame + 1 < frame;
    let start = if reopened { now } else { start };
    ui.ctx().data_mut(|d| d.insert_temp(id, (start, frame)));
    let reduced = motion::reduced_motion(ui.ctx());
    let dur = motion::enter_secs(ui.ctx()).max(0.001) as f64;
    let t = if reduced {
        1.0
    } else {
        ((now - start) / dur).clamp(0.0, 1.0) as f32
    };
    let eased = 1.0 - (1.0 - t).powi(3);
    if eased < 1.0 {
        ui.ctx().request_repaint();
    }
    ui.scope(|ui| {
        ui.set_opacity(eased.max(0.001));
        ui.add_space((1.0 - eased) * 10.0);
        add_content(ui);
    });
}

pub(crate) fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

// ---------------------------------------------------------------- typography
pub(crate) fn body_family() -> egui::FontFamily {
    egui::FontFamily::Proportional
}
pub(crate) fn label_family() -> egui::FontFamily {
    egui::FontFamily::Name("Aster Label".into())
}
pub(crate) fn heading_family() -> egui::FontFamily {
    egui::FontFamily::Name("Aster Heading".into())
}
pub(crate) fn display_family() -> egui::FontFamily {
    egui::FontFamily::Name("Aster Brand".into())
}
pub(crate) fn mono_family() -> egui::FontFamily {
    egui::FontFamily::Name("Aster Mono".into())
}

pub(crate) fn body(size: f32) -> egui::FontId {
    egui::FontId::new(size, body_family())
}
pub(crate) fn label(size: f32) -> egui::FontId {
    egui::FontId::new(size, label_family())
}
pub(crate) fn label_font(size: f32) -> egui::FontId {
    label(size)
}
pub(crate) fn heading(size: f32) -> egui::FontId {
    egui::FontId::new(size, heading_family())
}
pub(crate) fn display(size: f32) -> egui::FontId {
    egui::FontId::new(size, display_family())
}
pub(crate) fn mono(size: f32) -> egui::FontId {
    egui::FontId::new(size, mono_family())
}
pub(crate) fn brand_font(size: f32) -> egui::FontId {
    display(size)
}

pub(crate) mod type_scale {
    use super::{body, display, heading, label_font, mono};
    use eframe::egui;
    // Design tokens: name -> (size, weight hint via family choice)
    pub(crate) fn display_lg() -> egui::FontId {
        display(36.0)
    } // 700
    pub(crate) fn display_lg_mobile() -> egui::FontId {
        display(28.0)
    }
    pub(crate) fn headline_lg() -> egui::FontId {
        display(26.0)
    } // 700
    pub(crate) fn headline_md() -> egui::FontId {
        heading(20.0)
    } // 600
    pub(crate) fn title_md() -> egui::FontId {
        heading(16.0)
    } // 600
    pub(crate) fn body_md() -> egui::FontId {
        body(14.0)
    } // 400
    pub(crate) fn body_sm() -> egui::FontId {
        body(12.0)
    } // 400
    pub(crate) fn label_lg() -> egui::FontId {
        label_font(14.0)
    } // 600
    pub(crate) fn label_sm() -> egui::FontId {
        label_font(11.0)
    } // 600
    pub(crate) fn mono_md() -> egui::FontId {
        mono(13.0)
    } // 500
}

// ---------------------------------------------------------------- fonts
// Put these static .ttf files in  <project>/assets/fonts/
const INSTRUMENT_REGULAR: &[u8] = include_bytes!("../assets/fonts/InstrumentSans-Regular.ttf");
const INSTRUMENT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/InstrumentSans-SemiBold.ttf");
const REDHAT_TEXT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/RedHatText-SemiBold.ttf");
const REDHAT_TEXT_BOLD: &[u8] = include_bytes!("../assets/fonts/RedHatText-Bold.ttf");
const REDHAT_MONO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/RedHatMono-Medium.ttf");

fn install_fonts(ctx: &egui::Context) {
    use std::sync::Arc;

    let mut fonts = egui::FontDefinitions::default();

    let add = |fonts: &mut egui::FontDefinitions, name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(egui::FontData::from_static(bytes)),
        );
    };

    add(&mut fonts, "aster_instrument_regular", INSTRUMENT_REGULAR);
    add(&mut fonts, "aster_instrument_semibold", INSTRUMENT_SEMIBOLD);
    add(&mut fonts, "aster_redhat_semibold", REDHAT_TEXT_SEMIBOLD);
    add(&mut fonts, "aster_redhat_bold", REDHAT_TEXT_BOLD);
    add(&mut fonts, "aster_redhat_mono", REDHAT_MONO_MEDIUM);

    let mut fallback: Vec<String> = Vec::new();

    if let Some(windows_dir) = std::env::var_os("WINDIR") {
        let fonts_dir = std::path::PathBuf::from(windows_dir).join("Fonts");

        if let Ok(bytes) = std::fs::read(fonts_dir.join("segoeui.ttf")) {
            fonts.font_data.insert(
                "aster_segoe_ui".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );

            fallback.push("aster_segoe_ui".to_owned());
        }
    }

    // These defaults now include the Phosphor fallback.
    let defaults_prop = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let defaults_mono = fonts
        .families
        .get(&egui::FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let chain = |primary: &str, tail: &[String], extra: &[String]| -> Vec<String> {
        let mut v = vec![primary.to_owned()];
        v.extend(tail.iter().cloned());
        v.extend(extra.iter().cloned());
        v
    };

    fonts.families.insert(
        egui::FontFamily::Proportional,
        chain("aster_instrument_regular", &fallback, &defaults_prop),
    );

    fonts.families.insert(
        egui::FontFamily::Monospace,
        chain("aster_redhat_mono", &fallback, &defaults_mono),
    );

    fonts.families.insert(
        label_family(),
        chain("aster_instrument_semibold", &fallback, &defaults_prop),
    );

    fonts.families.insert(
        heading_family(),
        chain("aster_redhat_semibold", &fallback, &defaults_prop),
    );

    fonts.families.insert(
        display_family(),
        chain("aster_redhat_bold", &fallback, &defaults_prop),
    );

    fonts.families.insert(
        mono_family(),
        chain("aster_redhat_mono", &fallback, &defaults_mono),
    );

    ctx.set_fonts(fonts);
}

// ---------------------------------------------------------------- visuals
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

pub(crate) fn set_light_theme(ctx: &egui::Context) {
    ctx.set_zoom_factor(1.05);
    // egui's default is 40 px per wheel notch, which feels slow on long lists.
    ctx.options_mut(|options| options.input_options.line_scroll_speed = 96.0);
    install_fonts(ctx);
    egui_extras::install_image_loaders(ctx);
    apply(ctx, &LIGHT);
}

#[allow(dead_code)]
pub(crate) fn set_dark_theme(ctx: &egui::Context) {
    apply(ctx, &DARK);
}

fn apply(ctx: &egui::Context, c: &Palette) {
    let mut v = if c.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = c.background;
    v.window_fill = c.surface;
    v.window_stroke = Stroke::new(1.0_f32, c.outline_variant);
    v.window_corner_radius = CornerRadius::same(radius::MD);
    v.menu_corner_radius = CornerRadius::same(radius::DEFAULT);
    v.faint_bg_color = c.surface_low;
    v.extreme_bg_color = c.surface;
    v.code_bg_color = c.surface_high;
    let shadow = egui::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: c.shadow,
    };
    v.window_shadow = shadow;
    v.popup_shadow = shadow;
    v.override_text_color = None;
    v.weak_text_color = Some(c.on_surface_variant);
    v.hyperlink_color = c.primary;
    v.warn_fg_color = c.warning;
    v.error_fg_color = c.error;
    v.selection.bg_fill = if c.dark {
        c.primary_container
    } else {
        c.secondary_container
    };
    v.selection.stroke = Stroke::new(1.0_f32, c.primary);

    let r = CornerRadius::same(radius::DEFAULT);
    let w = &mut v.widgets.noninteractive;
    w.bg_fill = c.surface;
    w.weak_bg_fill = c.surface;
    w.bg_stroke = Stroke::new(1.0_f32, c.outline_variant);
    w.fg_stroke = Stroke::new(1.0_f32, c.on_surface);
    w.corner_radius = r;
    let w = &mut v.widgets.inactive;
    w.bg_fill = c.surface_low;
    w.weak_bg_fill = c.surface_low;
    w.bg_stroke = Stroke::new(1.0_f32, c.outline_variant);
    w.fg_stroke = Stroke::new(1.0_f32, c.on_surface);
    w.corner_radius = r;
    w.expansion = 0.0;
    let w = &mut v.widgets.hovered;
    w.bg_fill = c.primary_container;
    w.weak_bg_fill = c.primary_container;
    w.bg_stroke = Stroke::new(1.0_f32, c.primary.gamma_multiply(0.35));
    w.fg_stroke = Stroke::new(1.5_f32, c.on_primary_container);
    w.corner_radius = r;
    w.expansion = 0.0;
    let w = &mut v.widgets.active;
    w.bg_fill = c.surface_highest;
    w.weak_bg_fill = c.surface_highest;
    w.bg_stroke = Stroke::new(1.0_f32, c.primary);
    w.fg_stroke = Stroke::new(1.5_f32, c.on_primary_container);
    w.corner_radius = r;
    w.expansion = 0.0;
    let w = &mut v.widgets.open;
    w.bg_fill = c.primary_container;
    w.weak_bg_fill = c.primary_container;
    w.bg_stroke = Stroke::new(1.0_f32, c.outline_variant);
    w.fg_stroke = Stroke::new(1.0_f32, c.on_primary_container);
    w.corner_radius = r;
    ctx.set_visuals(v);

    ctx.style_mut_of(egui::Theme::Light, |style| {
        style.animation_time = motion::STATE_CHANGE_SECS;
        use egui::TextStyle;
        style.text_styles = [
            (TextStyle::Heading, type_scale::headline_md()),
            (TextStyle::Body, type_scale::body_md()),
            (TextStyle::Button, type_scale::label_lg()),
            (TextStyle::Small, type_scale::body_sm()),
            (TextStyle::Monospace, type_scale::mono_md()),
        ]
        .into();
    });
}

// ---------------------------------------------------------------- continuous corners (G2-like approximation)
// egui's CornerRadius is circular. We approximate Apple's continuous corners using a
// superellipse-inspired quarter-curve (n=4.2) sampled per corner. This yields a smoother
// edge-to-corner transition than circular arcs. Limitation: not Apple's exact Bezier
// G2 spline; it is a reusable visual approximation with consistent hitboxes.
fn continuous_corner_points(
    center: Pos2,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    segments: usize,
) -> Vec<Pos2> {
    let n: f32 = 4.2; // superellipse exponent (>2 => squircle/continuous feel)
    let mut pts = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let angle = start_angle + (end_angle - start_angle) * t;
        // superellipse radius modulation
        let c = angle.cos().abs().powf(2.0 / n);
        let s = angle.sin().abs().powf(2.0 / n);
        let denom = (c.powf(n) + s.powf(n)).powf(1.0 / n).max(0.0001);
        let k = 1.0 / denom;
        let x = center.x + radius * k * angle.cos();
        let y = center.y + radius * k * angle.sin();
        pts.push(Pos2::new(x, y));
    }
    pts
}

pub(crate) fn continuous_corner_path(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5)
        .max(0.0);
    if r <= 0.5 {
        return vec![
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
    }
    let segs = ((r / 2.0).round() as usize).clamp(6, 12);
    let mut pts = Vec::with_capacity(segs * 4 + 8);
    // top-right, bottom-right, bottom-left, top-left (screen coords, y down)
    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -PI * 0.5, 0.0),
        (
            Pos2::new(rect.right() - r, rect.bottom() - r),
            0.0,
            PI * 0.5,
        ),
        (Pos2::new(rect.left() + r, rect.bottom() - r), PI * 0.5, PI),
        (Pos2::new(rect.left() + r, rect.top() + r), PI, PI * 1.5),
    ];
    for (center, a0, a1) in corners {
        pts.extend(continuous_corner_points(center, r, a0, a1, segs));
    }
    pts
}

pub(crate) fn paint_continuous_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    fill: Color32,
    stroke: Stroke,
) {
    let pts = continuous_corner_path(rect, radius);
    if pts.len() < 3 {
        return;
    }
    painter.add(egui::Shape::convex_polygon(pts.clone(), fill, stroke));
}

pub(crate) fn paint_continuous_rect_stroke_only(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    stroke: Stroke,
) {
    let mut pts = continuous_corner_path(rect, radius);
    if pts.len() < 3 {
        return;
    }
    pts.push(pts[0]);
    painter.add(egui::Shape::line(pts, stroke));
}

/// Paint a filled continuous-corner surface. Use for cards/panels/buttons where
/// a smoother-than-circular corner is desired. Hit-testing should use the same `rect`.
pub(crate) fn paint_surface(ui: &Ui, rect: Rect, radius: f32, fill: Color32, stroke: Stroke) {
    paint_continuous_rect(ui.painter(), rect, radius, fill, stroke);
}

pub(crate) fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(color::SURFACE)
        .stroke(Stroke::new(1.0_f32, color::OUTLINE_VARIANT))
        .corner_radius(CornerRadius::same(radius::MD))
        .inner_margin(egui::Margin::same(space::CARD_PADDING as i8))
}

pub(crate) fn panel_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(color::SURFACE_LOW)
        .stroke(Stroke::new(1.0_f32, color::OUTLINE_VARIANT))
        .corner_radius(CornerRadius::same(radius::DEFAULT))
        .inner_margin(egui::Margin::same(space::GUTTER_MD as i8))
}

pub(crate) fn table_header_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(color::SURFACE_CONTAINER_LOW)
        .stroke(Stroke::new(1.0_f32, color::OUTLINE_VARIANT))
        .corner_radius(CornerRadius::same(radius::SMALL))
        .inner_margin(egui::Margin::symmetric(space::GUTTER_SM as i8, 6))
}

pub(crate) fn page_frame(ctx: &egui::Context) -> egui::Frame {
    let d = density(ctx);
    egui::Frame::new()
        .fill(color::BACKGROUND)
        .inner_margin(egui::Margin::same(d.page_margin() as i8))
}

// ---------------------------------------------------------------- shared component styling

pub(crate) fn primary_button_visuals(fill: Color32) -> (Color32, Color32, Color32) {
    // (normal, hover, text)
    (
        fill,
        lerp_color(fill, Color32::WHITE, 0.08),
        color::ON_PRIMARY,
    )
}

pub(crate) fn secondary_button_visuals() -> (Color32, Color32, Color32, Stroke) {
    (
        color::SURFACE,
        color::SURFACE_HIGH,
        color::ON_SURFACE,
        Stroke::new(1.0_f32, color::OUTLINE_VARIANT),
    )
}

pub(crate) fn danger_button_fill() -> Color32 {
    color::ERROR
}

pub(crate) fn field_stroke(focused: bool, error: bool) -> Stroke {
    if error {
        Stroke::new(1.0_f32, color::ERROR)
    } else if focused {
        Stroke::new(1.5_f32, color::PRIMARY)
    } else {
        Stroke::new(1.0_f32, color::OUTLINE_VARIANT)
    }
}

pub(crate) fn field_bg() -> Color32 {
    color::SURFACE
}

pub(crate) fn section_heading_ui(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(type_scale::headline_md())
            .color(color::ON_SURFACE),
    );
}

/// Dashboard-style refresh action button (icon + label + hover/press + spin animation).
pub(crate) fn refresh_button(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
) -> egui::Response {
    let id = ui.make_persistent_id(("aster_refresh_btn", id_salt));
    let desired = egui::vec2(104.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hover =
        ui.ctx()
            .animate_bool_with_time(id.with("hover"), resp.hovered(), anim(ui.ctx()).max(0.01));
    let press = ui.ctx().animate_bool_with_time(
        id.with("press"),
        resp.is_pointer_button_down_on(),
        anim(ui.ctx()).max(0.01),
    );
    let spin_start = ui
        .ctx()
        .data(|d| d.get_temp::<f64>(id.with("spin")))
        .unwrap_or(-100.0);
    let now = ui.input(|i| i.time);
    let sp = ((now - spin_start) / 0.7) as f32;
    let angle = if sp < 1.0 {
        ui.ctx().request_repaint();
        (1.0 - (1.0 - sp.clamp(0.0, 1.0)).powi(3)) * std::f32::consts::TAU
    } else {
        0.0
    };
    if resp.clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(id.with("spin"), now));
        ui.ctx().request_repaint();
    }
    let fill = lerp_color(color::SURFACE_LOW, color::SURFACE_HIGH, hover);
    let stroke = egui::Stroke::new(
        1.0_f32,
        lerp_color(color::OUTLINE_VARIANT, color::PRIMARY_SOFT, hover),
    );
    let p = ui.painter().with_clip_rect(rect);
    let rr = 8.0;
    p.rect_filled(rect, rr, fill);
    p.rect_stroke(rect, rr, stroke, egui::StrokeKind::Inside);
    let icon_c = egui::pos2(rect.left() + 18.0, rect.center().y);
    let text_c = egui::pos2(
        rect.left() + 56.0,
        rect.center().y + if press > 0.5 { 0.5 } else { 0.0 },
    );
    paint_refresh_icon(&p, icon_c, 14.0, color::PRIMARY, angle);
    p.text(
        text_c,
        egui::Align2::CENTER_CENTER,
        label,
        label_font(12.5),
        color::ON_SURFACE,
    );
    resp
}

pub(crate) fn paint_refresh_icon(
    p: &egui::Painter,
    c: egui::Pos2,
    s: f32,
    color: Color32,
    spin: f32,
) {
    let st = egui::Stroke::new(1.6_f32, color);
    let rad = s * 0.36;
    let start = -0.6 + spin;
    let sweep = std::f32::consts::TAU * 0.78;
    let pts: Vec<egui::Pos2> = (0..=20)
        .map(|i| {
            let a = start + sweep * i as f32 / 20.0;
            c + egui::vec2(a.cos(), a.sin()) * rad
        })
        .collect();
    let end = pts[pts.len() - 1];
    let a = start + sweep;
    p.add(egui::Shape::line(pts, st));
    let tangent = egui::vec2(-a.sin(), a.cos());
    let normal = egui::vec2(a.cos(), a.sin());
    let tip = end + tangent * 3.5;
    p.add(egui::Shape::convex_polygon(
        vec![tip, end + normal * 3.0, end - normal * 3.0],
        color,
        egui::Stroke::NONE,
    ));
}

pub(crate) fn label_ui(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(type_scale::label_lg())
            .color(color::ON_SURFACE_VARIANT),
    );
}

pub(crate) fn muted_ui(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(type_scale::body_sm())
            .color(color::MUTED_TEXT),
    );
}

pub(crate) fn mono_text(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text)
        .font(mono(size))
        .color(color::ON_SURFACE)
}

pub(crate) fn format_money_rupees(amount_paise_or_rupees: f64) -> String {
    // Presentation helper (does not change stored data). Input is rupees.
    let negative = amount_paise_or_rupees < 0.0;
    let cents = (amount_paise_or_rupees.abs() * 100.0).round() as u64;
    let whole = cents / 100;
    let frac = cents % 100;
    let s = whole.to_string();
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, ch) in chars.iter().enumerate() {
        let pos_from_end = chars.len() - i;
        out.push(*ch);
        if pos_from_end > 1 {
            // Indian grouping: first group of 3 from right, then groups of 2
            if pos_from_end == 4 || (pos_from_end > 4 && (pos_from_end - 4) % 2 == 0) {
                out.push(',');
            }
        }
    }
    if negative {
        format!("-?{}.{:02}", out, frac)
    } else {
        format!("?{}.{:02}", out, frac)
    }
}

pub(crate) fn format_gst_percent(value: f64) -> String {
    if (value.fract()).abs() < 0.0001 {
        format!("{}%", value as i64)
    } else {
        format!("{:.2}%", value)
    }
}

/// Paint a soft ambient shadow for floating overlays only.
pub(crate) fn paint_soft_shadow(painter: &egui::Painter, rect: Rect, radius: f32) {
    let shadow = Color32::from_rgba_premultiplied(20, 16, 28, 18);
    let expand = 6.0;
    let sr = Rect::from_min_max(
        rect.min + Vec2::new(0.0, 3.0),
        rect.max + Vec2::new(0.0, 6.0),
    )
    .expand(expand);
    paint_continuous_rect(painter, sr, radius + expand, shadow, Stroke::NONE);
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
