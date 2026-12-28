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

    // Reserve the row first, but lay it out after the sidebar has handled
    // this frame's drag and any width constraints from the other panels.
    let mut header = egui::Panel::top("desktop-header")
        .exact_size(crate::theme::CUSTOM_TOP_BAR_HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new())
        .show(ui, |ui| {
            ui.new_child(UiBuilder::new().max_rect(ui.max_rect()))
        })
        .inner;

    // The original transport assumes at least the minimum window width.
    // At smaller sizes keep it below both columns without scaling its controls.
    let sidebar = if app.settings.sidebar_visible {
        app.settings
            .sidebar_width
            .max(super::sidebar::minimum_width(ui, app.locale))
    } else {
        super::sidebar::RAIL_WIDTH
    };
    let embedded = ui.available_width() - sidebar - 2. * GUTTER >= crate::window::MAIN_MIN_SIZE[0];
    if !embedded {
        super::player_bar::show(app, ui);
    }
    let content_palette = app.palette;
    app.palette = app.settings.surfaces.chrome(content_palette);
    if app.palette.dark != content_palette.dark {
        crate::theme::apply_local(&mut header, &app.palette);
    }
    if app.settings.sidebar_visible {
        super::sidebar::show(app, ui);
    } else {
        super::sidebar::rail(app, ui);
    }
    let mut bounds = ui.available_rect_before_wrap().shrink(GUTTER);
    bounds.min.y -= GUTTER - 2.;
    crate::theme::with_text_scale(0.9, || {
        super::topbar::show_at(app, &mut header, bounds.left())
    });
    app.palette = content_palette;
    ui.painter().rect_filled(bounds, RADIUS, inner);
    let mut content = bounds;
    if !embedded {
        // Keep scrolling rows clear of the bottom arcs when the transport
        // no longer separates the scroll area from the lower edge.
        content.max.y -= f32::from(RADIUS);
    }
    let mut body = ui.new_child(
        UiBuilder::new()
            .scope_id(Id::unique("desktop-body"))
            .max_rect(content),
    );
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

const BUTTON_WIDTH: f32 = 46.;
pub(super) const CAPTION_WIDTH: f32 = 3. * BUTTON_WIDTH;

pub(super) fn caption_buttons(
    ui: &Ui,
    p: &crate::theme::Palette,
    labels: &fastframe_titlebar::Labels<'_>,
) {
    use egui::{Stroke, StrokeKind, Vec2, ViewportCommand as Cmd};
    if ui.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    let inset = if maximized { 0. } else { 4. };
    let buttons = [
        (labels.minimize, Cmd::Minimized(true)),
        (
            if maximized {
                labels.restore
            } else {
                labels.maximize
            },
            Cmd::Maximized(!maximized),
        ),
        (labels.close, Cmd::Close),
    ];
    egui::Area::new(Id::unique("windows-caption"))
        .anchor(egui::Align2::RIGHT_TOP, vec2(0., inset))
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            ui.spacing_mut().item_spacing.x = 0.;
            ui.horizontal(|ui| {
                for (label, cmd) in buttons {
                    let size = vec2(BUTTON_WIDTH, crate::theme::CUSTOM_TOP_BAR_HEIGHT - inset);
                    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                    response
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                    let close = matches!(cmd, Cmd::Close);
                    let hot = response.hovered() || response.has_focus();
                    let pen = Stroke::new(1., if close && hot { Color32::WHITE } else { p.text });
                    let painter = ui.painter();
                    if hot {
                        let fill = if close {
                            Color32::from_rgb(196, 43, 28)
                        } else {
                            p.surface_hover
                        };
                        painter.rect_filled(
                            rect,
                            0.,
                            if response.is_pointer_button_down_on() {
                                fill.gamma_multiply(0.8)
                            } else {
                                fill
                            },
                        );
                    }
                    let r = Rect::from_center_size(rect.center(), Vec2::splat(10.));
                    match cmd {
                        Cmd::Close => {
                            painter.line_segment([r.left_top(), r.right_bottom()], pen);
                            painter.line_segment([r.left_bottom(), r.right_top()], pen);
                        }
                        Cmd::Maximized(false) => {
                            let front =
                                Rect::from_min_max(r.min + vec2(0., 2.), r.max - vec2(2., 0.));
                            painter.rect_stroke(front, 1., pen, StrokeKind::Inside);
                            painter.add(egui::Shape::line(
                                vec![
                                    front.left_top() + vec2(2., 0.),
                                    r.min + vec2(2., 0.),
                                    r.right_top(),
                                    r.max - vec2(0., 2.),
                                    front.right_bottom() - vec2(0., 2.),
                                ],
                                pen,
                            ));
                        }
                        Cmd::Maximized(true) => {
                            painter.rect_stroke(r, 1., pen, StrokeKind::Inside);
                        }
                        _ => {
                            painter.hline(r.x_range(), rect.center().y, pen);
                        }
                    }
                    if response.on_hover_text(label).clicked() {
                        ui.ctx().send_viewport_cmd(cmd);
                    }
                }
            });
        });
}
