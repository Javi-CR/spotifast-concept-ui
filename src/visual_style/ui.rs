use egui::{Align, ComboBox, Layout, Response, Role, Ui, WidgetInfo};

use crate::app::App;
use crate::i18n::{Locale, gettext};
use crate::model::Action;
use crate::settings::ThemeChoice;
use crate::theme::{self, Icon};
use crate::ui::settings::{RowText, filtered_row, filtered_row_sized, section, section_matches};
use crate::ui::widgets;

use super::{AcrylicLevel, Backdrop};

pub(crate) fn heading(app: &mut App, ui: &mut Ui) {
    let title = gettext(app.locale, "Settings");
    let label = translate(app.locale, "New appearance", "Nueva apariencia");
    let p = app.palette;
    let mut prefs = app.visual_style.preferences;
    let heading = |ui: &mut Ui| {
        theme::text(ui, title.as_ref(), theme::bold(28.0), p.text);
    };
    let toggle = |ui: &mut Ui| {
        widgets::switch(ui, &p, label, &mut prefs.enabled);
        theme::text(ui, label, theme::medium(14.0), p.text);
    };
    let width = ui.painter().layout_no_wrap(title.to_string(), theme::bold(28.0), p.text).size().x
        + ui.painter().layout_no_wrap(label.to_owned(), theme::medium(14.0), p.text).size().x;
    if ui.available_width() >= width + 88.0 {
        egui::Sides::new().show(ui, heading, toggle);
    } else {
        heading(ui);
        ui.horizontal(toggle);
    }
    if prefs != app.visual_style.preferences {
        app.actions.push(Action::SetVisualStyle(prefs));
    }
}

pub(crate) fn show(app: &mut App, ui: &mut Ui, needle: &str) -> bool {
    if !app.visual_style.preferences.enabled {
        return false;
    }
    let locale = app.locale;
    let text = |english, spanish| translate(locale, english, spanish);
    let palette = app.palette;
    let title = text("Visual style", "Estilo visual");
    let window = text("Windows interface", "Interfaz de Windows");
    let intensity = text("Acrylic transparency", "Transparencia del acrílico");
    let card_opacity = text("Card opacity", "Opacidad de los recuadros");
    let mode = text("Mode", "Modo");
    let theme_title = gettext(locale, "Theme");
    let theme_selected = app.settings.custom_theme.is_some();
    let style = &app.visual_style;
    let mut preferences = style.preferences;
    let window_detail = if style.failed {
        text(
            "Windows could not apply the acrylic backdrop.",
            "Windows no pudo aplicar el fondo acrílico.",
        )
    } else if app.settings.custom_titlebar {
        text(
            "Acrylic uses the Windows title bar.",
            "El acrílico usa la barra de título de Windows.",
        )
    } else if !style.available {
        text(
            "Acrylic requires Windows 11 22H2 or later.",
            "El acrílico requiere Windows 11 22H2 o posterior.",
        )
    } else {
        ""
    };
    let mode_detail = if theme_selected {
        text(
            "The selected theme sets the mode.",
            "El tema elegido define el modo.",
        )
    } else {
        text(
            "Follow the system or choose light or dark.",
            "Sigue al sistema o elige claro u oscuro.",
        )
    };
    let rows = [
        RowText::new(window, window_detail).when(app.windows_controls_visible()),
        RowText::new(intensity, "")
            .when(style.available && preferences.backdrop == Backdrop::Acrylic),
        RowText::new(card_opacity, "").when(style.applied.is_some()),
        RowText::new(mode, mode_detail),
        RowText::new(
            theme_title.clone(),
            theme::catalog_detail(
                &app.custom_themes,
                locale,
                app.settings.custom_theme.as_deref(),
            ),
        ),
        RowText::new(
            text("Playlist cover tint", "Tinte de portada en playlists"),
            text(
                "Use the cover colour above playlists.",
                "Usa el color de la portada en la cabecera.",
            ),
        ),
        RowText::new(
            text("Player bar tint", "Tinte de la barra del reproductor"),
            text(
                "Use the current track's cover colour.",
                "Usa el color de la portada de la canción.",
            ),
        ),
        RowText::new(
            text("Shadow under the top bar", "Sombra bajo la barra superior"),
            text(
                "Draw a shadow as the page scrolls.",
                "Muestra una sombra al desplazar la página.",
            ),
        ),
    ];
    if !section_matches(needle, title, &rows) {
        return false;
    }
    let row = |ui: &mut Ui, index: usize, control: &mut dyn FnMut(&mut Ui)| {
        filtered_row(ui, &palette, needle, title, &rows[index], control);
    };
    section(ui, &palette, style.settings_card_opacity(), title, |ui| {
        row(ui, 0, &mut |ui| {
            ui.add_enabled_ui(app.visual_style.available, |ui| {
                choose(
                    ui,
                    "backdrop",
                    window,
                    &mut preferences.backdrop,
                    [
                        (Backdrop::Default, text("Default", "Predeterminada")),
                        (Backdrop::Acrylic, text("Acrylic", "Acrílico")),
                    ],
                );
            });
        });
        row(ui, 1, &mut |ui| {
            let mut percent = preferences.acrylic.percent();
            percent_slider(ui, intensity, &mut percent);
            preferences.acrylic = AcrylicLevel::new(percent);
        });
        row(ui, 2, &mut |ui| {
            let mut percent = preferences.card_opacity.min(AcrylicLevel::MAX_PERCENT);
            percent_slider(ui, card_opacity, &mut percent);
            preferences.card_opacity = percent;
        });
        row(ui, 3, &mut |ui| {
            let selected = if theme_selected {
                if app.palette.dark {
                    ThemeChoice::Dark
                } else {
                    ThemeChoice::Light
                }
            } else {
                app.settings.theme
            };
            let mut mode_choice = selected;
            ui.add_enabled_ui(!theme_selected, |ui| {
                let labels = ThemeChoice::ALL.map(|choice| choice.label(locale));
                choose(
                    ui,
                    "mode",
                    mode,
                    &mut mode_choice,
                    std::array::from_fn::<_, 3, _>(|i| (ThemeChoice::ALL[i], labels[i].as_ref())),
                );
            });
            if mode_choice != selected {
                app.actions.push(Action::SetTheme(mode_choice));
            }
        });
        let guide = gettext(locale, "How to make a theme");
        let folder = gettext(locale, "Open themes folder");
        let width =
            theme::soft_button_width(ui, &guide) + theme::soft_button_width(ui, &folder) + 6.0;
        filtered_row_sized(ui, &palette, needle, title, &rows[4], width, |ui| {
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                let default = text("Default", "Predeterminado");
                let selected = app
                    .settings
                    .custom_theme
                    .as_deref()
                    .map(fastframe_theme::display_name)
                    .unwrap_or(default);
                let response = combo(ui, "theme")
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(!theme_selected, default).clicked()
                            && (theme_selected || !app.settings.theme_pair.is_default())
                        {
                            app.actions.push(Action::ClearCustomTheme);
                        }
                        for theme in app.custom_themes.picker_themes() {
                            if ui
                                .selectable_label(
                                    app.settings.custom_theme.as_deref()
                                        == Some(theme.filename.as_str()),
                                    fastframe_theme::display_name(&theme.filename),
                                )
                                .clicked()
                            {
                                app.actions
                                    .push(Action::SetCustomTheme(theme.filename.clone()));
                            }
                        }
                    });
                describe(ui, &response.response, &theme_title, selected);
                let mut links = |ui: &mut Ui| {
                    if theme::soft_button(ui, &palette, Some(Icon::Globe), &guide, false).clicked()
                    {
                        app.actions.push(Action::OpenUrl(
                            "https://spotifast.rocks/settings-and-files/#custom-themes".into(),
                        ));
                    }
                    if theme::soft_button(ui, &palette, Some(Icon::ExternalLink), &folder, false)
                        .clicked()
                    {
                        app.actions.push(Action::OpenThemesFolder);
                    }
                };
                if ui.available_width() >= width {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        links(ui);
                    });
                } else {
                    links(ui);
                }
            });
        });
        for (index, value) in [
            &mut preferences.playlist_tint,
            &mut preferences.player_tint,
            &mut preferences.header_shadow,
        ]
        .into_iter()
        .enumerate()
        {
            row(ui, index + 5, &mut |ui| {
                widgets::switch(ui, &palette, &rows[index + 5].title, value);
            });
        }
    });
    if preferences != app.visual_style.preferences {
        app.actions.push(Action::SetVisualStyle(preferences));
    }
    true
}

fn translate(locale: Locale, english: &'static str, spanish: &'static str) -> &'static str {
    if locale == Locale::Spanish {
        spanish
    } else {
        english
    }
}

fn combo<'a>(ui: &Ui, id: &str) -> ComboBox<'a> {
    ComboBox::from_id_salt(("visual_style", id)).width(ui.available_width().min(200.0))
}

fn describe(ui: &Ui, response: &Response, title: &str, selected: &str) {
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), title);
        info.current_text_value = Some(selected.to_owned());
        info
    });
}

fn choose<T: Copy + Eq, const N: usize>(
    ui: &mut Ui,
    id: &str,
    title: &str,
    value: &mut T,
    choices: [(T, &str); N],
) {
    let selected = choices
        .iter()
        .find(|(choice, _)| choice == value)
        .map_or("", |(_, label)| *label);
    let response = combo(ui, id).selected_text(selected).show_ui(ui, |ui| {
        for (choice, label) in choices {
            ui.selectable_value(value, choice, label);
        }
    });
    describe(ui, &response.response, title, selected);
}

fn percent_slider(ui: &mut Ui, title: &str, percent: &mut u8) {
    let width = ui.available_width().min(200.0);
    ui.allocate_ui_with_layout(
        egui::vec2(width, 0.0),
        Layout::top_down(Align::Center),
        |ui| {
            ui.spacing_mut().slider_width = width;
            let response = ui.add(
                egui::Slider::new(&mut *percent, 0..=AcrylicLevel::MAX_PERCENT)
                    .smart_aim(false)
                    .show_value(false),
            );
            let label = format!("{percent}%");
            ui.label(label.as_str());
            response.widget_info(|| {
                let mut info = WidgetInfo::slider(ui.is_enabled(), f64::from(*percent), title);
                info.current_text_value = Some(label.clone());
                info
            });
        },
    );
}
