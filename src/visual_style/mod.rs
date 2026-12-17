//! Optional window materials and appearance controls for this build.

use std::path::{Path, PathBuf};

use egui::Color32;
use serde::{Deserialize, Serialize};

pub(crate) mod ui;
pub mod shell;
#[cfg(windows)]
pub mod windows;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Backdrop {
    #[default]
    #[serde(alias = "mica")]
    Default,
    Acrylic,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(from = "SavedAcrylicLevel")]
pub struct AcrylicLevel(u8);

#[derive(Deserialize)]
#[serde(untagged)]
enum SavedAcrylicLevel {
    Percent(u8),
    Preset(AcrylicPreset),
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum AcrylicPreset {
    #[serde(alias = "normal", alias = "windows")]
    Soft,
    Transparent,
}

impl From<SavedAcrylicLevel> for AcrylicLevel {
    fn from(saved: SavedAcrylicLevel) -> Self {
        match saved {
            SavedAcrylicLevel::Percent(percent) => Self::new(percent),
            SavedAcrylicLevel::Preset(AcrylicPreset::Soft) => Self::default(),
            SavedAcrylicLevel::Preset(AcrylicPreset::Transparent) => Self::new(70),
        }
    }
}

impl Default for AcrylicLevel {
    fn default() -> Self {
        Self::new(45)
    }
}

impl AcrylicLevel {
    pub(crate) const MAX_PERCENT: u8 = 100;

    pub(crate) fn new(percent: u8) -> Self {
        Self(percent.min(Self::MAX_PERCENT))
    }

    pub(crate) fn percent(self) -> u8 {
        self.0
    }

    fn opacity(self, most_solid: u8, most_translucent: u8) -> u8 {
        let max = u16::from(Self::MAX_PERCENT);
        let percent = u16::from(self.0);
        ((u16::from(most_solid) * (max - percent)
            + u16::from(most_translucent) * percent
            + max / 2)
            / max) as u8
    }

    pub(crate) fn apply(self, palette: &mut crate::theme::Palette) {
        use crate::theme::Palette;

        // Preserve the theme's window and panel hues, even at high transparency.
        if *palette == Palette::dark() {
            palette.surface = Color32::from_white_alpha(0x0d);
            palette.surface_hover = Color32::from_white_alpha(0x1a);
            palette.surface_active = Color32::from_white_alpha(0x26);
            palette.outline = Color32::from_white_alpha(0x08);
            palette.text = Color32::from_gray(0xf5);
            palette.secondary = Color32::from_gray(0xcf);
            palette.dim = Color32::from_gray(0x9a);
            palette.overlay = Color32::from_rgba_unmultiplied(0x1e, 0x1e, 0x1e, 0xf2);
            palette.shadow = Color32::from_black_alpha(0x40);
        } else if *palette == Palette::light() {
            palette.surface = Color32::from_rgb(216, 222, 225);
            palette.surface_hover = Color32::from_rgb(209, 216, 220);
            palette.surface_active = Color32::from_rgb(199, 208, 213);
            palette.secondary = Color32::from_rgb(61, 67, 74);
            palette.dim = Color32::from_rgb(84, 91, 99);
        }

        let (window, panel) = if palette.dark {
            ((214, 120), (224, 130))
        } else {
            ((205, 64), (219, 98))
        };
        palette.window = with_alpha(palette.window, self.opacity(window.0, window.1));
        palette.panel = with_alpha(palette.panel, self.opacity(panel.0, panel.1));
        palette.outline = cap_alpha(palette.outline, 118);
        palette.overlay = cap_alpha(palette.overlay, if palette.dark { 242 } else { 248 });
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    #[serde(alias = "material")]
    pub backdrop: Backdrop,
    pub acrylic: AcrylicLevel,
    pub card_opacity: u8,
    pub playlist_tint: bool,
    pub player_tint: bool,
    pub header_shadow: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            backdrop: Backdrop::Default,
            acrylic: AcrylicLevel::default(),
            card_opacity: 18,
            playlist_tint: true,
            player_tint: true,
            header_shadow: true,
        }
    }
}

impl Preferences {
    pub(crate) fn path(config: &Path) -> PathBuf {
        config.join("visual-style.json")
    }

    pub(crate) fn load(config: &Path) -> Self {
        let text = std::fs::read_to_string(Self::path(config)).or_else(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                std::fs::read_to_string(config.join("personalizar.json"))
            } else {
                Err(error)
            }
        });
        match text {
            Ok(text) => {
                serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_else(|error| {
                    log::warn!("Cannot read visual style preferences: {error}");
                    Self::default()
                })
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                log::warn!("Cannot open visual style preferences: {error}");
                Self::default()
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct VisualStyle {
    pub preferences: Preferences,
    /// The main window has an alpha-capable surface prepared at creation.
    pub composited: bool,
    pub available: bool,
    pub failed: bool,
    /// The material currently represented by the UI palette.
    pub applied: Option<AcrylicLevel>,
    /// The effective alpha, after scaling the slider for the current theme.
    pub(crate) applied_card_opacity: Option<u8>,
}

impl VisualStyle {
    pub(crate) fn load(config: &Path) -> Self {
        Self {
            preferences: Preferences::load(config),
            ..Self::default()
        }
    }

    pub(crate) fn acrylic(&self) -> Option<AcrylicLevel> {
        (self.preferences.enabled && self.available && !self.failed && self.preferences.backdrop == Backdrop::Acrylic)
            .then_some(self.preferences.acrylic)
    }

    /// Stored effects sleep while the original interface is active.
    pub(crate) fn effects(&self) -> Preferences {
        if self.preferences.enabled { self.preferences } else { Preferences::default() }
    }

    pub(crate) fn settings_card_opacity(&self) -> Option<u8> {
        self.applied_card_opacity
    }
}

pub(crate) fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

pub(crate) fn settings_card_fill(palette: &crate::theme::Palette, opacity: Option<u8>) -> Color32 {
    let Some(alpha) = opacity else {
        return palette
            .surface
            .gamma_multiply(if palette.dark { 0.7 } else { 1.0 });
    };
    with_alpha(surface_color(palette), alpha)
}

/// Acrylic cards, controls, and selection highlights use one opacity scale.
/// Give controls weaker fills at rest so they can still respond to hover.
pub(crate) fn apply_card_surfaces(palette: &mut crate::theme::Palette, alpha: u8) {
    let base = surface_color(palette);
    let state_fill = |color: Color32, strength| {
        let color = if color.a() == 0 { base } else { color };
        with_alpha(color, percent_alpha(alpha, strength))
    };
    palette.surface = state_fill(base, 65);
    palette.surface_hover = state_fill(palette.surface_hover, 85);
    palette.surface_active = state_fill(palette.surface_active, 100);
}

fn surface_color(palette: &crate::theme::Palette) -> Color32 {
    if palette.surface.a() == 0 {
        if palette.dark {
            Color32::WHITE
        } else {
            crate::theme::Palette::light().surface
        }
    } else {
        palette.surface
    }
}

pub(crate) fn card_alpha(dark: bool, custom_theme: bool, percent: u8) -> u8 {
    // The stock dark material uses white fills over light text. A chosen
    // palette gets the full range so its own surface colours can show.
    percent_alpha(if dark && !custom_theme { 51 } else { 255 }, percent)
}

fn percent_alpha(max_alpha: u8, percent: u8) -> u8 {
    ((u16::from(percent.min(100)) * u16::from(max_alpha) + 50) / 100) as u8
}

fn cap_alpha(color: Color32, alpha: u8) -> Color32 {
    if color.a() <= alpha {
        color
    } else {
        with_alpha(color, alpha)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Palette;

    #[test]
    fn acrylic_keeps_readable_cards_and_a_translucent_backdrop_in_both_modes() {
        let mut dark = Palette::dark();
        let mut light = Palette::light();
        let light_text = light.text;
        AcrylicLevel::new(100).apply(&mut dark);
        AcrylicLevel::new(100).apply(&mut light);
        assert_eq!(
            (dark.window.a(), dark.panel.a(), dark.surface.a()),
            (120, 130, 13)
        );
        assert!(light.window.a() < dark.window.a());
        assert_eq!(dark.window, with_alpha(Palette::dark().window, 120));
        assert_eq!(light.text, light_text);
    }

    #[test]
    fn old_acrylic_presets_and_new_percentages_load() {
        for name in ["soft", "normal", "windows"] {
            let preferences: Preferences =
                serde_json::from_value(serde_json::json!({"acrylic": name})).unwrap();
            assert_eq!(preferences.acrylic, AcrylicLevel::default());
        }
        let old: AcrylicLevel = serde_json::from_str(r#""transparent""#).unwrap();
        assert_eq!(old.percent(), 70);
        assert_eq!(serde_json::to_string(&old).unwrap(), "70");
        assert_eq!(
            serde_json::from_str::<AcrylicLevel>("35")
                .unwrap()
                .percent(),
            35
        );
    }

    #[test]
    fn intermediate_levels_adjust_the_page_independently_from_card_opacity() {
        let mut solid = Palette::light();
        let mut middle = solid;
        let mut translucent = solid;
        AcrylicLevel::new(0).apply(&mut solid);
        AcrylicLevel::new(50).apply(&mut middle);
        AcrylicLevel::new(100).apply(&mut translucent);
        assert!(solid.window.a() > middle.window.a() && middle.window.a() > translucent.window.a());
        assert_eq!(solid.surface, middle.surface);
        assert_eq!(middle.surface, translucent.surface);
    }

    #[test]
    fn card_opacity_can_raise_a_themes_faint_fill_without_changing_its_colour() {
        let mut palette = Palette::dark();
        palette.surface = Color32::from_white_alpha(13);
        assert_eq!(settings_card_fill(&palette, Some(0)), Color32::TRANSPARENT);
        assert_eq!(
            settings_card_fill(&palette, Some(card_alpha(true, false, 50))),
            Color32::from_white_alpha(26)
        );
        assert_eq!(
            settings_card_fill(&palette, Some(card_alpha(true, false, 100))),
            Color32::from_white_alpha(51)
        );
        assert_eq!(
            settings_card_fill(&palette, None),
            palette.surface.gamma_multiply(0.7)
        );
        let light = Palette::light();
        assert_eq!(
            settings_card_fill(&light, Some(card_alpha(false, false, 100))),
            light.surface
        );
    }

    #[test]
    fn controls_and_cards_follow_the_same_dark_opacity_limit() {
        let mut palette = Palette::dark();
        AcrylicLevel::new(100).apply(&mut palette);
        let alpha = card_alpha(true, false, 100);
        apply_card_surfaces(&mut palette, alpha);
        assert_eq!(settings_card_fill(&palette, Some(alpha)).a(), 51);
        assert_eq!(palette.surface_active.a(), 51);
        assert!(palette.surface.a() < palette.surface_hover.a());
        assert!(palette.surface_hover.a() < palette.surface_active.a());
    }

    #[test]
    fn explicit_custom_dark_theme_can_use_the_full_opacity_range() {
        let mut palette = Palette::dark();
        let alpha = card_alpha(true, true, 100);
        apply_card_surfaces(&mut palette, alpha);
        assert_eq!(settings_card_fill(&palette, Some(alpha)).a(), 255);
        assert_eq!(palette.surface_active.a(), 255);
    }
}
