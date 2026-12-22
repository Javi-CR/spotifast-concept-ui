//! Windows shell with a shared navigation and caption row.
use crate::app::App;
use egui::{Color32, Id, Rect, Ui, UiBuilder, pos2, vec2};

pub(super) const RADIUS: u8 = 14;
pub(super) const GUTTER: f32 = 8.;

/// Each background is composited once. Opaque child panels would cover
/// the parent corners and double the opacity where the layers overlap.
pub(super) fn panel_fill(original: Color32) -> Color32 {
    if cfg!(windows) {
        Color32::TRANSPARENT
    } else {
        original
    }
}

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let available = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(Id::unique("system-backdrop")))
        .unwrap_or(false);
    let [outer, inner] = app.settings.surfaces.layers(&app.palette, available);
    ui.painter().rect_filled(ui.max_rect(), 0., outer);

    egui::Panel::top("desktop-header")
        .exact_size(crate::theme::CUSTOM_TOP_BAR_HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new())
        .show(ui, |ui| super::topbar::show(app, ui));

    // The original transport assumes at least the minimum window width.
    // At smaller sizes keep it below both columns without scaling its controls.
    let sidebar = if app.settings.sidebar_visible {
        app.settings.sidebar_width
    } else {
        super::sidebar::RAIL_WIDTH
    };
    let embedded = ui.available_width() - sidebar - 2. * GUTTER >= crate::window::MAIN_MIN_SIZE[0];
    if !embedded {
        super::player_bar::show(app, ui);
    }
    if app.settings.sidebar_visible {
        super::sidebar::show(app, ui);
    } else {
        super::sidebar::rail(app, ui);
    }
    let bounds = ui.available_rect_before_wrap().shrink(GUTTER);
    ui.painter().rect_filled(bounds, RADIUS, inner);
    let mut content = bounds;
    if !embedded {
        // Keep scrolling rows clear of the bottom arcs when the transport
        // no longer separates the scroll area from the lower edge.
        content.max.y -= f32::from(RADIUS);
    }
    let mut body = ui.new_child(UiBuilder::new().id_salt("desktop-body").max_rect(content));
    body.shrink_clip_rect(content);
    if embedded {
        super::player_bar::draw(app, &mut body, Some(inner.a()));
    }
    super::pages(app, &mut body);
}

/// A single white-to-clear texture lets egui tessellate the gradient with
/// the same corner arcs as the panel. Scrolling changes the UVs, never the
/// position of the corners. The end fades into the actual material.
pub(super) fn wash(ui: &Ui, panel: Rect, gradient: Rect, color: Color32, overview: bool) {
    let visible = gradient.intersect(panel);
    if !visible.is_positive() {
        return;
    }
    let id = Id::unique("desktop-header-fade");
    let texture = ui
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let image = egui::ColorImage::new([1, 2], vec![Color32::WHITE, Color32::TRANSPARENT]);
            let handle = ui
                .ctx()
                .load_texture("header-fade", image, egui::TextureOptions::LINEAR);
            ui.ctx()
                .data_mut(|data| data.insert_temp(id, handle.clone()));
            handle
        });
    let v = |y: f32| 0.25 + 0.5 * (y - gradient.top()) / gradient.height();
    let uv = Rect::from_min_max(pos2(0., v(visible.top())), pos2(1., v(visible.bottom())));
    let corners = egui::CornerRadius {
        nw: RADIUS,
        ne: RADIUS,
        sw: 0,
        se: 0,
    };
    let tint = color.gamma_multiply(if overview { 0.28 } else { 0.65 });
    ui.painter().add(
        egui::epaint::RectShape::filled(visible, corners, tint).with_texture(texture.id(), uv),
    );
}
