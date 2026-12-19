use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Vec2, Visuals,
};

pub const BG: Color32 = Color32::from_rgb(0x0F, 0x11, 0x15);
pub const SURFACE: Color32 = Color32::from_rgb(0x17, 0x1A, 0x1F);
pub const SURFACE_RAISED: Color32 = Color32::from_rgb(0x20, 0x24, 0x2B);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0x2A, 0x30, 0x3A);
pub const SURFACE_OVERLAY: Color32 = Color32::from_rgb(0x12, 0x15, 0x1A);
pub const BORDER: Color32 = Color32::from_rgb(0x2E, 0x33, 0x3B);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x3E, 0x46, 0x50);
pub const TEXT: Color32 = Color32::from_rgb(0xF3, 0xF5, 0xF8);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0xA5, 0xAD, 0xB8);
pub const ACCENT: Color32 = Color32::from_rgb(0x47, 0x9E, 0xF5);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x5F, 0xAE, 0xF7);
pub const ACCENT_STRONG: Color32 = Color32::from_rgb(0x2F, 0x8B, 0xE8);
pub const ACCENT_CONTRAST: Color32 = Color32::from_rgb(0x03, 0x1A, 0x30);
pub const DANGER: Color32 = Color32::from_rgb(0xF2, 0x6E, 0x6E);
pub const SUCCESS: Color32 = Color32::from_rgb(0x62, 0xD9, 0x8B);
pub const WARNING: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x4C);
pub const INFO: Color32 = Color32::from_rgb(0x7A, 0xB8, 0xFF);

const ICON_FAMILY: &str = "fluent-icons";

fn load_first(paths: &[&str]) -> Option<Vec<u8>> {
    paths.iter().find_map(|path| std::fs::read(path).ok())
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    if let Some(bytes) = load_first(&[
        "C:/Windows/Fonts/SegUIVar.ttf",
        "C:/Windows/Fonts/segoeui.ttf",
    ]) {
        fonts.font_data.insert(
            "norte-sans".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, "norte-sans".to_owned());
        }
    }

    if let Some(bytes) = load_first(&[
        "C:/Windows/Fonts/SegoeIcons.ttf",
        "C:/Windows/Fonts/segmdl2.ttf",
    ]) {
        fonts.font_data.insert(
            "norte-icons".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        fonts.families.insert(
            FontFamily::Name(ICON_FAMILY.into()),
            vec!["norte-icons".to_owned()],
        );
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.push("norte-icons".to_owned());
        }
        if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
            family.push("norte-icons".to_owned());
        }
    }

    ctx.set_fonts(fonts);
}

fn visuals() -> Visuals {
    let mut v = Visuals::dark();
    v.dark_mode = true;
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(6);
    v.extreme_bg_color = SURFACE_OVERLAY;
    v.faint_bg_color = SURFACE;
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = WARNING;
    v.error_fg_color = DANGER;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(0x47, 0x9E, 0xF5, 60);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);

    v.widgets.noninteractive.bg_fill = SURFACE;
    v.widgets.noninteractive.weak_bg_fill = SURFACE;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    v.widgets.inactive.bg_fill = SURFACE_RAISED;
    v.widgets.inactive.weak_bg_fill = SURFACE_RAISED;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_STRONG);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.corner_radius = CornerRadius::same(6);

    v.widgets.hovered.bg_fill = SURFACE_HOVER;
    v.widgets.hovered.weak_bg_fill = SURFACE_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);

    v.widgets.active.bg_fill = ACCENT;
    v.widgets.active.weak_bg_fill = ACCENT_STRONG;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.active.corner_radius = CornerRadius::same(6);

    v.widgets.open.bg_fill = SURFACE_RAISED;
    v.widgets.open.weak_bg_fill = SURFACE_RAISED;
    v.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_STRONG);
    v.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.open.corner_radius = CornerRadius::same(6);

    v
}

/// Applies the Norte dark theme, spacing scale, typography and Windows icon
/// font to an egui context.
pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.visuals = visuals();
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 8.0);
        style.spacing.window_margin = egui::Margin::same(16);
        style.spacing.menu_margin = egui::Margin::same(6);
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(28.0, FontFamily::Proportional),
        );
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.5, FontFamily::Monospace),
        );
    });
}
