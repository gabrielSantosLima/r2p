use eframe::egui::{self, Color32, CornerRadius, Painter, Pos2, Rect, Vec2};

/// Norte accent blue used for the tile background.
pub const ACCENT: Color32 = Color32::from_rgb(0x47, 0x9E, 0xF5);
/// Norte contrast color used for the halftone dots.
pub const ACCENT_CONTRAST: Color32 = Color32::from_rgb(0x03, 0x1A, 0x30);

const BASE_SIZE: f32 = 64.0;
const GRID_SPACING: f32 = 10.4;
const CORNER_RADIUS: f32 = 14.0;

#[derive(Debug, Clone, Copy)]
struct Dot {
    x: f32,
    y: f32,
    radius: f32,
}

fn dots() -> Vec<Dot> {
    let mut centers = Vec::new();
    for q in -2i32..=2 {
        for r in -2i32..=2 {
            if (q + r).abs() > 2 {
                continue;
            }
            let x = 32.0 + GRID_SPACING * (q as f32 + r as f32 / 2.0);
            let y = 32.0 + GRID_SPACING * (r as f32) * 3.0_f32.sqrt() / 2.0;
            centers.push((x, y));
        }
    }

    let min_x = centers
        .iter()
        .map(|(x, _)| *x)
        .fold(f32::INFINITY, f32::min);
    let max_x = centers
        .iter()
        .map(|(x, _)| *x)
        .fold(f32::NEG_INFINITY, f32::max);

    centers
        .into_iter()
        .map(|(x, y)| {
            let t = (x - min_x) / (max_x - min_x);
            Dot {
                x,
                y,
                radius: 1.9 + 2.2 * t,
            }
        })
        .collect()
}

fn inside_rounded_rect(x: f32, y: f32, size: f32, radius: f32) -> bool {
    let clamped_x = x.clamp(radius, size - radius);
    let clamped_y = y.clamp(radius, size - radius);
    let dx = x - clamped_x;
    let dy = y - clamped_y;
    dx * dx + dy * dy <= radius * radius
}

/// Rasterises the r2p tile mark into straight RGBA pixels.
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let size = size.max(1);
    let samples = 4u32;
    let scale = size as f32 / BASE_SIZE;
    let radius = CORNER_RADIUS * scale;
    let dots = dots();
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    for py in 0..size {
        for px in 0..size {
            let mut r = 0u32;
            let mut g = 0u32;
            let mut b = 0u32;
            let mut a = 0u32;

            for sy in 0..samples {
                for sx in 0..samples {
                    let x = px as f32 + (sx as f32 + 0.5) / samples as f32;
                    let y = py as f32 + (sy as f32 + 0.5) / samples as f32;
                    if !inside_rounded_rect(x, y, size as f32, radius) {
                        continue;
                    }

                    let in_dot = dots.iter().any(|dot| {
                        let dx = x - dot.x * scale;
                        let dy = y - dot.y * scale;
                        let dot_radius = dot.radius * scale;
                        dx * dx + dy * dy <= dot_radius * dot_radius
                    });
                    let color = if in_dot { ACCENT_CONTRAST } else { ACCENT };
                    r += u32::from(color.r());
                    g += u32::from(color.g());
                    b += u32::from(color.b());
                    a += 255;
                }
            }

            let index = ((py * size + px) * 4) as usize;
            let total = samples * samples;
            if a > 0 {
                rgba[index] = (r / total) as u8;
                rgba[index + 1] = (g / total) as u8;
                rgba[index + 2] = (b / total) as u8;
                rgba[index + 3] = (a / total) as u8;
            }
        }
    }

    rgba
}

/// Window icon data for eframe.
pub fn icon_data(size: u32) -> egui::IconData {
    egui::IconData {
        rgba: icon_rgba(size),
        width: size,
        height: size,
    }
}

/// Paints the r2p tile mark inside `rect` using vector shapes.
pub fn paint_mark(painter: &Painter, rect: Rect) {
    let scale = rect.width() / BASE_SIZE;
    let corner_radius = (CORNER_RADIUS * scale).round() as u8;
    painter.rect_filled(rect, CornerRadius::same(corner_radius), ACCENT);

    for dot in dots() {
        let center = Pos2::new(rect.min.x + dot.x * scale, rect.min.y + dot.y * scale);
        painter.circle_filled(center, dot.radius * scale, ACCENT_CONTRAST);
    }
}

/// Convenience helper to allocate a square mark of `size` points in a UI row.
pub fn mark_widget(ui: &mut egui::Ui, size: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint_mark(ui.painter(), rect);
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_layout_has_nineteen_dots() {
        assert_eq!(dots().len(), 19);
    }

    #[test]
    fn icon_rgba_has_expected_size_and_transparent_corners() {
        let rgba = icon_rgba(64);
        assert_eq!(rgba.len(), 64 * 64 * 4);
        assert_eq!(rgba[3], 0);
        let center = ((32 * 64 + 32) * 4) as usize;
        assert_eq!(rgba[center + 3], 255);
    }

    #[test]
    fn icon_rgba_contains_accent_and_contrast_pixels() {
        let rgba = icon_rgba(64);
        let pixels = rgba.as_chunks::<4>().0;
        let has_accent = pixels
            .iter()
            .any(|px| px[0] == ACCENT.r() && px[1] == ACCENT.g() && px[2] == ACCENT.b());
        let has_contrast = pixels.iter().any(|px| {
            px[0] == ACCENT_CONTRAST.r()
                && px[1] == ACCENT_CONTRAST.g()
                && px[2] == ACCENT_CONTRAST.b()
        });
        assert!(has_accent);
        assert!(has_contrast);
    }
}
