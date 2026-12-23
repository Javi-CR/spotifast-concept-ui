//! Windows appearance, using the same cards, filters and controls as Settings.
use super::{RowText, filtered_row, section, setting_slider};
use crate::app::App;
use crate::i18n::{Locale, gettext, pgettext};
use crate::model::Action;
use crate::settings::ThemeChoice;
use crate::surfaces::{Colors, Material, PRESETS, Surfaces};
use crate::theme::{self, Palette};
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

fn text_colors(ui: &mut Ui, p: &Palette, s: &mut Surfaces) {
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
        ui.color_edit_button_srgb(&mut s.text);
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
        (Material::Mica, "Mica".into()),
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
            Control::Cards,
            RowText::new(
                gettext(locale, "Cards and buttons"),
                gettext(locale, "Card and button opacity"),
            ),
        ),
        (
            Control::Foreground,
            RowText::new(gettext(locale, "Text and icons"), ""),
        ),
        (
            Control::TextColor,
            RowText::new(gettext(locale, "Text and icon colour"), "").when(s.custom_text),
        ),
        (
            Control::Reset,
            RowText::new(
                gettext(locale, "Restore appearance"),
                gettext(locale, "Reset background, card and text colours."),
            ),
        ),
    ];
    let groups = [
        gettext(locale, "Base"),
        gettext(locale, "Colours"),
        gettext(locale, "Details"),
    ];
    let titles: [String; 3] =
        std::array::from_fn(|i| format!("{} · {} · {}", appearance, i + 1, groups[i]));
    let cards = [base.as_slice(), colors.as_slice(), details.as_slice()];
    let visible: [bool; 3] = std::array::from_fn(|i| {
        cards[i]
            .iter()
            .any(|(_, row)| row.matches(needle, &titles[i]))
    });
    if !visible.contains(&true) {
        return false;
    }
    ui.add_space(10.);
    theme::text(ui, &*appearance, theme::bold(18.), p.text);
    let material = materials
        .iter()
        .find(|x| x.0 == s.material)
        .map_or("", |x| x.1.as_ref());
    let scheme = themes
        .iter()
        .find(|x| x.0 == s.colors)
        .map_or("", |x| x.1.as_ref());
    let mut summary = format!("{} · {} · {}", mode_name(locale, mode), material, scheme);
    if preset {
        summary.push_str(&format!(" · {selected}"));
    }
    theme::subtle(ui, &p, &summary);
    let mut reset = false;
    for (index, rows) in cards.into_iter().enumerate() {
        let title = &titles[index];
        if !visible[index] {
            continue;
        }
        ui.push_id(("appearance-group", index), |ui| {
            section(
                ui,
                &p,
                &format!("{}   {}", index + 1, groups[index]),
                |ui| {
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
                                    let count = if s.material == Material::Off { 2 } else { 3 };
                                    pick(ui, "colours", &mut s.colors, &options[..count]);
                                }
                                Control::Combination => combinations(ui, &p, locale, &mut s),
                                Control::Transparency => {
                                    percent(ui, &p, &mut s.preset_transparency)
                                }
                                Control::Intensity => percent(ui, &p, &mut s.preset_intensity),
                                Control::WindowColor => {
                                    ui.color_edit_button_srgb(&mut s.window.color);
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
                                    ui.color_edit_button_srgb(&mut s.body.color);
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
                                Control::TextColor => text_colors(ui, &p, &mut s),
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
                            if matches!(field, Control::Combination | Control::TextColor) {
                                super::filtered_row_sized(
                                    ui, &p, needle, title, row, 390., control,
                                );
                            } else {
                                filtered_row(ui, &p, needle, title, row, control);
                            }
                        });
                    }
                },
            );
        });
    }
    if reset {
        s = Surfaces::default();
        mode = ThemeChoice::Dark;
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
