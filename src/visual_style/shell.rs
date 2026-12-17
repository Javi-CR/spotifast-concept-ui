//! The main window has a single material. Views add colour over it, never gaps.
use crate::{app::App, theme::Palette, ui::widgets};
use egui::{Color32, Rect, Ui, pos2};
use super::with_alpha;

/// Keep the selected palette's contrast. A small accent tint ties the frame
/// to its controls, including themes with a custom accent.
pub fn chrome(p: &Palette) -> Color32 {
    let panel = with_alpha(p.panel, 255);
    let accent = with_alpha(p.accent, 255);
    with_alpha(panel.lerp_to_gamma(accent, if p.dark { 0.055 } else { 0.075 }), p.panel.a())
}

pub(crate) fn panel(app: &App, original: Color32) -> Color32 {
    if app.visual_style.preferences.enabled && app.lyrics_fullscreen.is_none() {
        Color32::TRANSPARENT
    } else {
        original
    }
}

pub(crate) fn background(app: &App, ui: &Ui) {
    if !app.visual_style.preferences.enabled || app.lyrics_fullscreen.is_some() {
        return;
    }
    let rect = ui.max_rect();
    let color = chrome(&app.palette);
    if app.visual_style.applied.is_some() {
        // At the native caption seam, show the same DWM material on both
        // sides. Bring in the theme gradually behind the first row of text.
        let y = (rect.top() + 32.0).min(rect.bottom());
        let top = Rect::from_min_max(rect.min, pos2(rect.right(), y));
        widgets::paint_vertical_gradient(ui, top, Color32::TRANSPARENT, color);
        ui.painter().rect_filled(Rect::from_min_max(top.left_bottom(), rect.max), 0, color);
    } else {
        ui.painter().rect_filled(rect, 0, color);
    }
}

/// Fade the page into the shared header and the full-width player. A single
/// mesh keeps the edge colours continuous without stacking opaque rectangles.
pub(crate) fn page(app: &App, ui: &Ui, rect: Rect, tint: Option<Color32>, overview: bool, scroll: f32) {
    let p = app.palette;
    let opacity = if app.visual_style.applied.is_some() { 64 } else { 196 };
    let body = with_alpha(p.window, opacity);
    let art = tint.unwrap_or(p.tint);
    let amount = if overview { 0.13 } else { 0.26 };
    let t = amount * (1.0 - scroll / 320.0).clamp(0.0, 1.0) * f32::from(art.a()) / 255.0;
    let wash = with_alpha(with_alpha(p.window, 255).lerp_to_gamma(with_alpha(art, 255), t), opacity.max(105));
    let h = rect.height().max(0.0);
    let mut mesh = egui::Mesh::default();
    for (offset, color) in [
        (0.0, Color32::TRANSPARENT),
        (72.0_f32.min(h * 0.24), wash),
        (340.0_f32.min(h * 0.78), body),
        (h - 48.0_f32.min(h * 0.20), body),
        (h, Color32::TRANSPARENT),
    ] {
        let y = rect.top() + offset;
        let i = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(rect.left(), y), color);
        mesh.colored_vertex(pos2(rect.right(), y), color);
        if i >= 2 {
            mesh.add_triangle(i-2, i-1, i);
            mesh.add_triangle(i, i-1, i+1);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}
