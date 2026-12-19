//! Palette, typographie et styles partagés.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::egui::{self, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Visuals};

// --- Surfaces : une seule rampe graphite neutre -----------------------------
pub const BG: Color32 = Color32::from_rgb(0x0F, 0x10, 0x13);
pub const SURFACE: Color32 = Color32::from_rgb(0x16, 0x18, 0x1D);
pub const SURFACE_2: Color32 = Color32::from_rgb(0x1C, 0x1F, 0x25);
pub const SURFACE_3: Color32 = Color32::from_rgb(0x24, 0x27, 0x2F);
pub const BORDER: Color32 = Color32::from_rgb(0x26, 0x29, 0x31);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x36, 0x3A, 0x45);

// --- Texte : trois rôles -----------------------------------------------------
pub const TEXT: Color32 = Color32::from_rgb(0xF1, 0xF2, 0xF4);
pub const TEXT_2: Color32 = Color32::from_rgb(0xA3, 0xA7, 0xB0);
pub const TEXT_3: Color32 = Color32::from_rgb(0x72, 0x77, 0x82);

// --- Accent et couleurs sémantiques -----------------------------------------
pub const ACCENT: Color32 = Color32::from_rgb(0x58, 0x65, 0xF2);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x4B, 0x57, 0xE0);
pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(0x40, 0x4B, 0xC8);
pub const ACCENT_INK: Color32 = Color32::from_rgb(0x9A, 0xA4, 0xFA);

pub const SUCCESS: Color32 = Color32::from_rgb(0x3F, 0xB6, 0x8B);
pub const SUCCESS_BG: Color32 = Color32::from_rgb(0x15, 0x28, 0x22);
pub const DANGER: Color32 = Color32::from_rgb(0xE5, 0x6A, 0x6F);
pub const DANGER_BG: Color32 = Color32::from_rgb(0x2B, 0x1A, 0x1D);
pub const WARN: Color32 = Color32::from_rgb(0xD9, 0xA4, 0x41);

// --- Rayons (l'imbrication suit : extérieur - marge intérieure) -------------
pub const R_WINDOW: u8 = 12;
pub const R_PANEL: u8 = 10;
pub const R_CONTROL: u8 = 8;
pub const R_SMALL: u8 = 6;

pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Interpole linéairement deux couleurs (composantes prémultipliées ignorées : couleurs opaques).
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

fn read_font(dir: &Path, name: &str) -> Option<Vec<u8>> {
    let bytes = std::fs::read(dir.join(name)).ok()?;
    if bytes.len() > 10_000 {
        Some(bytes)
    } else {
        None
    }
}

/// Charge Segoe UI (Windows) avec repli sur les polices par défaut d'egui.
pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let win_fonts = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Fonts");

    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if let Some(bytes) = read_font(&win_fonts, "segoeui.ttf") {
        fonts
            .font_data
            .insert("ui-regular".into(), Arc::new(FontData::from_owned(bytes)));
        let prop = fonts.families.entry(FontFamily::Proportional).or_default();
        prop.insert(0, "ui-regular".into());
    }

    let mut semibold_chain: Vec<String> = Vec::new();
    if let Some(bytes) = read_font(&win_fonts, "seguisb.ttf") {
        fonts
            .font_data
            .insert("ui-semibold".into(), Arc::new(FontData::from_owned(bytes)));
        semibold_chain.push("ui-semibold".into());
    }
    let prop_now = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or(default_prop);
    for name in prop_now {
        if !semibold_chain.contains(&name) {
            semibold_chain.push(name);
        }
    }
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), semibold_chain);

    if let Some(bytes) =
        read_font(&win_fonts, "CascadiaMono.ttf").or_else(|| read_font(&win_fonts, "consola.ttf"))
    {
        fonts
            .font_data
            .insert("ui-mono".into(), Arc::new(FontData::from_owned(bytes)));
        let mono = fonts.families.entry(FontFamily::Monospace).or_default();
        mono.insert(0, "ui-mono".into());
    }

    ctx.set_fonts(fonts);

    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = SURFACE;
    visuals.override_text_color = Some(TEXT);
    ctx.set_visuals_of(egui::Theme::Dark, visuals);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style.animation_time = 0.15;
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.window_margin = egui::Margin::ZERO;
        style.visuals.window_corner_radius = egui::CornerRadius::same(R_WINDOW);
    });
}
