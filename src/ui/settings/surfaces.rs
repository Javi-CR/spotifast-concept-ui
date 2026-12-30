//! Windows appearance, using the same cards, filters and controls as Settings.
use super::{RowText, filtered_row, section, setting_slider};
use crate::app::App;
use crate::i18n::{Locale, gettext, pgettext};
use crate::model::Action;
use crate::settings::ThemeChoice;
use crate::surfaces::{Colors, Material, PRESETS, Surfaces};
use crate::theme::{self, Icon, Palette};
use egui::{Color32, Sense, Ui, vec2};

#[derive(Clone, Copy, Debug, Hash)]
enum Control {
    Material,
    Mode,
    Scheme,
    Combination,
    Transparency,
    Intensity,
    WindowColor,
    WindowAlpha,
    WindowStrength,
    BodyColor,
    BodyAlpha,
    BodyStrength,
    HeaderLogo,
    Cards,
    Foreground,
    TextColor,
    Reset,
}

fn pick<T: Copy + PartialEq>(ui: &mut Ui, id: &str, selected: &mut T, options: &[(T, &str)]) {
    let label = options
        .iter()
        .find(|(v, _)| *v == *selected)
        .map_or("", |v| v.1);
    egui::ComboBox::from_id_salt(id)
        .selected_text(label)
        .width(ui.available_width().min(200.))
        .show_ui(ui, |ui| {
            for &(key, name) in options {
                ui.selectable_value(selected, key, name);
            }
        });
}

fn percent(ui: &mut Ui, p: &Palette, value: &mut u8) {
    setting_slider(ui, p, value, 0..=100, |s| s, |v| v.suffix("%"));
}

fn swatch(ui: &mut Ui, p: &Palette, colors: [Color32; 2], selected: bool, label: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(32., 32.), Sense::click());
    let center = rect.center();
    let painter = ui.painter();
    painter.circle_filled(center, 13., colors[0]);
    if colors[0] != colors[1] {
        // Draw the second half along a diagonal, inside the circular outline.
        let arc = (0..=20)
            .map(|i| {
                let a = std::f32::consts::PI * (i as f32 / 20. - 0.25);
                center + vec2(a.cos(), a.sin()) * 13.
            })
            .collect::<Vec<_>>();
        painter.add(egui::Shape::convex_polygon(
            arc,
            colors[1],
            egui::Stroke::NONE,
        ));
    }
    let border = if selected {
        (2., p.text)
    } else if response.hovered() {
        (1.5, p.secondary)
    } else {
        (1., p.outline)
    };
    painter.circle_stroke(center, 14., border);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    theme::focus_ring(ui, &response);
    response.on_hover_text(label).clicked()
}

fn combinations(ui: &mut Ui, p: &Palette, locale: Locale, s: &mut Surfaces) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6., 6.);
        for (i, &(name, ..)) in PRESETS.iter().enumerate() {
            if swatch(
                ui,
                p,
                s.pair(i, p.dark),
                s.preset == i,
                &gettext(locale, name),
            ) {
                s.preset = i;
            }
        }
    });
}

fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

fn parse_hex(value: &str) -> Option<[u8; 3]> {
    let value = value.trim();
    let digits = value.strip_prefix('#').unwrap_or(value);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

#[test]
fn hex_requires_six_valid_digits_without_truncation() {
    for valid in ["#312E81", "312e81", " #312e81 "] {
        assert_eq!(parse_hex(valid), Some([49, 46, 129]));
    }
    for invalid in ["", "#GG00ZZ", "#123", "#312E8100", "##123456", "+12345"] {
        assert_eq!(parse_hex(invalid), None);
    }
}

// Use display RGB here so the picked colour matches the painted gradients.
fn spectrum_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    egui::ecolor::rgb_from_hsv((h, s, v)).map(|c| (c * 255.).round() as u8)
}

fn colour_spectrum(ui: &mut Ui, rgb: &mut [u8; 3]) {
    let id = ui.make_persistent_id("spectrum");
    // Preserve the chosen hue through greys and avoid rounding during a drag.
    let (mut h, mut s, mut v) = ui
        .data(|d| d.get_temp::<(f32, f32, f32)>(id))
        .filter(|&(h, s, v)| spectrum_rgb(h, s, v) == *rgb)
        .unwrap_or_else(|| egui::ecolor::hsv_from_rgb(rgb.map(|c| f32::from(c) / 255.)));

    let width = ui.available_width();
    let (field, shade) = ui.allocate_exact_size(vec2(width, 128.), Sense::click_and_drag());
    let (strip, hue) = ui.allocate_exact_size(vec2(width, 18.), Sense::click_and_drag());
    if let Some(pos) = shade.interact_pointer_pos() {
        s = ((pos.x - field.left()) / width).clamp(0., 1.);
        v = ((field.bottom() - pos.y) / field.height()).clamp(0., 1.);
    }
    if let Some(pos) = hue.interact_pointer_pos() {
        h = ((pos.x - strip.left()) / width).clamp(0., 1.);
        // A hue selection must also be visible when starting from black or white.
        if s == 0. || v == 0. {
            s = 1.;
            v = 1.;
        }
    }
    *rgb = spectrum_rgb(h, s, v);
    ui.data_mut(|d| d.insert_temp(id, (h, s, v)));

    let pure = |h| {
        let [r, g, b] = spectrum_rgb(h, 1., 1.);
        Color32::from_rgb(r, g, b)
    };
    let mut mesh = egui::Mesh::default();
    let mut gradient = |rect: egui::Rect, left, right| {
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(rect.left_top(), left);
        mesh.colored_vertex(rect.right_top(), right);
        mesh.colored_vertex(rect.right_bottom(), right);
        mesh.colored_vertex(rect.left_bottom(), left);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    };
    gradient(field, Color32::WHITE, pure(h));
    for i in 0..6 {
        let a = i as f32 / 6.;
        let b = (i + 1) as f32 / 6.;
        let start = strip.left_top() + vec2(a * width, 0.);
        let end = strip.left_bottom() + vec2(b * width, 0.);
        gradient(egui::Rect::from_min_max(start, end), pure(a), pure(b));
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    crate::ui::widgets::paint_vertical_gradient(ui, field, Color32::TRANSPARENT, Color32::BLACK);
    for pos in [
        field.left_bottom() + vec2(s * width, -v * field.height()),
        strip.left_center() + vec2(h * width, 0.),
    ] {
        ui.painter().circle_stroke(pos, 5., (3., Color32::BLACK));
        ui.painter().circle_stroke(pos, 5., (1.8, Color32::WHITE));
    }
}

fn colour_picker(ui: &mut Ui, p: &Palette, locale: Locale, rgb: &mut [u8; 3]) {
    let (rect, button) = ui.allocate_exact_size(vec2(56., 30.), Sense::click());
    ui.painter().rect_filled(
        rect,
        9.,
        if button.hovered() {
            p.surface_hover
        } else {
            p.surface
        },
    );
    let sample = rect.left_center() + vec2(15., 0.);
    ui.painter()
        .circle_filled(sample, 10., Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    ui.painter().circle_stroke(sample, 10., (1., p.outline));
    theme::paint_icon(
        ui,
        Icon::Pencil,
        egui::Rect::from_center_size(rect.right_center() - vec2(15., 0.), vec2(18., 18.)),
        15.,
        p.text,
    );
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hex(*rgb)));
    theme::focus_ring(ui, &button);
    let button = button.on_hover_text(hex(*rgb));
    egui::Popup::menu(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let neutral = if p.dark {
                Palette::dark()
            } else {
                Palette::light()
            };
            theme::apply_local(ui, &neutral);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(232.);
                ui.spacing_mut().item_spacing.y = 8.;
                let mut invalid = false;
                ui.horizontal(|ui| {
                    let (preview, _) = ui.allocate_exact_size(vec2(60., 30.), Sense::hover());
                    ui.painter().rect_filled(
                        preview,
                        7.,
                        Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                    );
                    let id = ui.make_persistent_id("hex");
                    let mut value = ui
                        .data(|d| d.get_temp::<String>(id))
                        .unwrap_or_else(|| hex(*rgb));
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut value)
                            .desired_width(104.)
                            .char_limit(32)
                            .font(theme::medium(14.)),
                    );
                    let parsed = parse_hex(&value);
                    invalid = parsed.is_none();
                    if edit.changed() && let Some(color) = parsed {
                        *rgb = color;
                    }
                    if invalid && edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        edit.request_focus();
                    }
                    // has_focus reads the same egui context that data_mut locks.
                    let focused = edit.has_focus();
                    ui.data_mut(|d| {
                        if focused {
                            d.insert_temp(id, value);
                        } else {
                            d.remove::<String>(id);
                        }
                    });
                    let copied_id = id.with("copied");
                    let now = ui.input(|input| input.time);
                    let copied = ui
                        .data(|data| data.get_temp::<f64>(copied_id))
                        .is_some_and(|until| until > now);
                    if theme::icon_button(
                        ui,
                        if copied { Icon::Check } else { Icon::Copy },
                        16.,
                        neutral.secondary,
                        neutral.text,
                        &gettext(locale, "Copy"),
                    )
                    .clicked()
                    {
                        ui.ctx().copy_text(hex(*rgb));
                        ui.data_mut(|d| d.insert_temp(copied_id, now + 1.));
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_secs(1));
                    }
                });
                colour_spectrum(ui, rgb);
                if invalid {
                    ui.colored_label(neutral.danger, gettext(locale, "Invalid colour. Use #RRGGBB."));
                } else {
                    ui.label(egui::RichText::new("#RRGGBB").color(neutral.secondary));
                }
            });
        });
}

fn text_colors(ui: &mut Ui, p: &Palette, locale: Locale, s: &mut Surfaces) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4., 4.);
        let tones = if p.dark {
            [
                [209, 219, 232],
                [235, 210, 242],
                [182, 222, 251],
                [183, 232, 208],
                [250, 219, 191],
                [212, 204, 254],
                [251, 201, 215],
                [171, 228, 225],
            ]
        } else {
            [
                [47, 59, 74],
                [84, 45, 94],
                [21, 66, 100],
                [26, 77, 55],
                [103, 55, 25],
                [65, 49, 111],
                [102, 35, 58],
                [17, 73, 73],
            ]
        };
        for rgb in [[243, 243, 246], [11, 26, 34]].into_iter().chain(tones) {
            let [r, g, b] = rgb;
            let label = format!("#{r:02X}{g:02X}{b:02X}");
            if swatch(
                ui,
                p,
                [Color32::from_rgb(r, g, b); 2],
                s.text == rgb,
                &label,
            ) {
                s.text = rgb;
            }
        }
        colour_picker(ui, p, locale, &mut s.text);
    });
}

fn mode_name(locale: Locale, mode: ThemeChoice) -> std::borrow::Cow<'static, str> {
    match mode {
        ThemeChoice::System => pgettext(locale, "language", "System"),
        _ => mode.label(locale),
    }
}

pub(super) fn show(app: &mut App, ui: &mut Ui, needle: &str) -> bool {
    let locale = app.locale;
    let p = app.palette;
    let mut s = app.settings.surfaces;
    let mut mode = app.settings.theme;
    let appearance = gettext(locale, "Appearance");
    let materials = [
        (Material::Off, gettext(locale, "Default")),
        (Material::Acrylic, gettext(locale, "Acrylic")),
    ];
    let themes = [
        (Colors::Preset, gettext(locale, "Default")),
        (Colors::Custom, gettext(locale, "Custom")),
        (Colors::Neutral, gettext(locale, "Transparent")),
    ];
    let supported = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(egui::Id::unique("system-backdrop")));
    let glass = s.material != Material::Off && supported != Some(false);
    let material_hint = if s.material != Material::Off && supported == Some(false) {
        gettext(locale, "Material unavailable. Using a solid background.")
    } else {
        gettext(locale, "Choose a Windows 11 material.")
    };
    let preset = s.colors == Colors::Preset;
    let custom = s.colors == Colors::Custom;
    let selected = gettext(locale, PRESETS[s.preset.min(PRESETS.len() - 1)].0);
    let base = [
        (
            Control::Material,
            RowText::new(gettext(locale, "Window background"), material_hint),
        ),
        (
            Control::Mode,
            RowText::new(pgettext(locale, "proxy", "Mode"), ""),
        ),
    ];
    let colors = [
        (
            Control::Scheme,
            RowText::new(gettext(locale, "Colour style"), ""),
        ),
        (
            Control::Combination,
            RowText::new(gettext(locale, "Colour combination"), selected.clone()).when(preset),
        ),
        (
            Control::Transparency,
            RowText::new(gettext(locale, "Transparency"), "").when(preset && glass),
        ),
        (
            Control::Intensity,
            RowText::new(gettext(locale, "Intensity"), "").when(preset),
        ),
        (
            Control::WindowColor,
            RowText::new(gettext(locale, "Window colour"), "").when(custom),
        ),
        (
            Control::WindowAlpha,
            RowText::new(gettext(locale, "Window transparency"), "").when(!preset && glass),
        ),
        (
            Control::WindowStrength,
            RowText::new(gettext(locale, "Window colour intensity"), "").when(custom),
        ),
        (
            Control::BodyColor,
            RowText::new(gettext(locale, "Content colour"), "").when(custom),
        ),
        (
            Control::BodyAlpha,
            RowText::new(gettext(locale, "Content transparency"), "").when(!preset && glass),
        ),
        (
            Control::BodyStrength,
            RowText::new(gettext(locale, "Content colour intensity"), "").when(custom),
        ),
    ];
    let details = [
        (
            Control::HeaderLogo,
            RowText::new(
                gettext(locale, "Title bar logo"),
                gettext(locale, "Automatic chooses a white or black logo for the title bar."),
            ),
        ),
        (
            Control::Cards,
            RowText::new(
                gettext(locale, "Cards and buttons"),
                gettext(locale, "Card and button opacity"),
            ),
        ),
        (
            Control::Foreground,
            RowText::new(
                gettext(locale, "Text and icons"),
                gettext(locale, "Colours adapt to each background for readability."),
            ),
        ),
        (
            Control::TextColor,
            RowText::new(gettext(locale, "Text and icon colour"), "").when(s.custom_text),
        ),
        (
            Control::Reset,
            RowText::new(
                gettext(locale, "Restore appearance"),
                gettext(locale, "Restore system mode, background, logo and colours."),
            ),
        ),
    ];
    let groups = [
        gettext(locale, "Base"),
        gettext(locale, "Colours"),
        gettext(locale, "Details"),
    ];
    let titles: [String; 3] = std::array::from_fn(|i| format!("{} {}", appearance, groups[i]));
    let cards = [base.as_slice(), colors.as_slice(), details.as_slice()];
    let visible: [bool; 3] = std::array::from_fn(|i| {
        cards[i]
            .iter()
            .any(|(_, row)| row.matches(needle, &titles[i]))
    });
    if !visible.contains(&true) {
        return false;
    }
    let mut reset = false;
    section(ui, &p, &appearance, |ui| {
        let icons = [Icon::Monitor, Icon::Pencil, Icon::Settings];
        let mut first = true;
        for (index, rows) in cards.into_iter().enumerate() {
            if !visible[index] {
                continue;
            }
            let title = &titles[index];
            if !first {
                ui.add_space(4.);
                ui.separator();
                ui.add_space(8.);
            }
            first = false;
            ui.horizontal(|ui| {
                theme::icon(ui, icons[index], 16., p.secondary);
                theme::text(ui, groups[index].as_ref(), theme::semibold(15.), p.text);
            });
            ui.add_space(6.);
            for (field, row) in rows {
                if !row.matches(needle, title) {
                    continue;
                }
                ui.push_id(field, |ui| {
                    let control = |ui: &mut Ui| match field {
                        Control::Material => pick(
                            ui,
                            "material",
                            &mut s.material,
                            &materials.each_ref().map(|(v, n)| (*v, n.as_ref())),
                        ),
                        Control::Mode => {
                            ui.horizontal(|ui| {
                                for value in ThemeChoice::ALL.into_iter().rev() {
                                    if theme::soft_button(
                                        ui,
                                        &p,
                                        None,
                                        &mode_name(locale, value),
                                        mode == value,
                                    )
                                    .clicked()
                                    {
                                        mode = value;
                                    }
                                }
                            });
                        }
                        Control::Scheme => {
                            let options = themes.each_ref().map(|(v, n)| (*v, n.as_ref()));
                            let count = if glass || s.colors == Colors::Neutral { 3 } else { 2 };
                            pick(ui, "colours", &mut s.colors, &options[..count]);
                        }
                        Control::Combination => combinations(ui, &p, locale, &mut s),
                        Control::Transparency => percent(ui, &p, &mut s.preset_transparency),
                        Control::Intensity => percent(ui, &p, &mut s.preset_intensity),
                        Control::WindowColor => {
                            colour_picker(ui, &p, locale, &mut s.window.color);
                        }
                        Control::WindowAlpha => percent(
                            ui,
                            &p,
                            if custom {
                                &mut s.window.transparency
                            } else {
                                &mut s.neutral_transparency[0]
                            },
                        ),
                        Control::WindowStrength => percent(ui, &p, &mut s.window.intensity),
                        Control::BodyColor => {
                            colour_picker(ui, &p, locale, &mut s.body.color);
                        }
                        Control::BodyAlpha => percent(
                            ui,
                            &p,
                            if custom {
                                &mut s.body.transparency
                            } else {
                                &mut s.neutral_transparency[1]
                            },
                        ),
                        Control::BodyStrength => percent(ui, &p, &mut s.body.intensity),
                        Control::HeaderLogo => {
                            use crate::util::Mark;
                            let mut choices = [
                                (None, gettext(locale, "Automatic")),
                                (Some(Mark::Colour), pgettext(locale, "tray icon", "Colour")),
                                (Some(Mark::White), pgettext(locale, "tray icon", "White")),
                                (Some(Mark::Black), pgettext(locale, "tray icon", "Black")),
                            ];
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(6., 6.);
                                if ui.layout().prefer_right_to_left() {
                                    choices.reverse();
                                }
                                for (mark, label) in choices {
                                    let active = (!s.automatic_logo).then_some(s.header_logo) == mark;
                                    if theme::soft_button(ui, &p, None, &label, active).clicked() {
                                        s.automatic_logo = mark.is_none();
                                        if let Some(mark) = mark {
                                            s.header_logo = mark;
                                        }
                                    }
                                }
                            });
                        }
                        Control::Cards => percent(ui, &p, &mut s.card_opacity),
                        Control::Foreground => pick(
                            ui,
                            "foreground",
                            &mut s.custom_text,
                            &[
                                (false, &gettext(locale, "Default")),
                                (true, &gettext(locale, "Custom")),
                            ],
                        ),
                        Control::TextColor => text_colors(ui, &p, locale, &mut s),
                        Control::Reset => {
                            reset = theme::soft_button(
                                ui,
                                &p,
                                None,
                                &gettext(locale, "Restore defaults"),
                                false,
                            )
                            .clicked();
                        }
                    };
                    if matches!(field, Control::Combination | Control::TextColor | Control::HeaderLogo) {
                        super::filtered_row_sized(ui, &p, needle, title, row, 420., control);
                    } else {
                        filtered_row(ui, &p, needle, title, row, control);
                    }
                });
            }
        }
    });
    if reset {
        s = Surfaces::default();
        mode = ThemeChoice::default();
    }
    if mode != app.settings.theme {
        app.actions.push(Action::SetTheme(mode));
    }
    s.migrate();
    if s != app.settings.surfaces {
        app.actions.push(Action::SetSurfaces(s));
    }
    true
}
