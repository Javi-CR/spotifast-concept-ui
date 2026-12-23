//! Optional adjustments to the current theme. Background alpha is applied
//! only when painting the shell, never to menus, artwork or text.
use crate::theme::Palette;
use egui::Color32;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Material {
    Off,
    Mica,
    Acrylic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Colors {
    Original,
    Preset,
    Custom,
    Neutral,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    pub color: [u8; 3],
    pub intensity: u8,
    pub transparency: u8,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            color: [21, 24, 28],
            intensity: 100,
            transparency: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Surfaces {
    pub material: Material,
    pub colors: Colors,
    pub preset: usize,
    pub preset_intensity: u8,
    pub preset_transparency: u8,
    pub window: Layer,
    pub body: Layer,
    pub neutral_transparency: [u8; 2],
    pub card_opacity: u8,
    pub custom_text: bool,
    pub text: [u8; 3],
}

impl Default for Surfaces {
    fn default() -> Self {
        Self {
            material: Material::Mica,
            colors: Colors::Preset,
            preset: 0,
            preset_intensity: 100,
            preset_transparency: 0,
            window: Layer {
                color: [46, 50, 56],
                ..Layer::default()
            },
            body: Layer {
                color: [20, 21, 23],
                ..Layer::default()
            },
            neutral_transparency: [60; 2],
            card_opacity: 25,
            custom_text: false,
            text: [242, 244, 246],
        }
    }
}

// Dark and light variants of each pair, ordered as window and body.
pub const PRESETS: [(&str, [u32; 2], [u32; 2]); 8] = [
    ("Graphite", [0x15181c, 0x0f1114], [0xd2d5da, 0xf4f5f6]),
    ("Plum", [0x3e1c4a, 0x1a0d1e], [0xe0c4e9, 0xf7f2f8]),
    ("Ocean", [0x17384f, 0x0b141f], [0xbfd9ed, 0xf1f5f9]),
    ("Forest", [0x1f4733, 0x0e1d18], [0xc6e3d4, 0xf2f8f6]),
    ("Sunset", [0x522714, 0x210a14], [0xefccbe, 0xf8f1f4]),
    ("Lavender", [0x26194d, 0x160c20], [0xd2c2ed, 0xf5f2f9]),
    ("Rose", [0x4d192f, 0x200c13], [0xedc2d4, 0xf9f2f4]),
    ("Mint", [0x1c4a42, 0x0d1b1e], [0xc4e9e3, 0xf2f7f8]),
];

fn fraction(n: u8) -> f32 {
    f32::from(n.min(100)) / 100.
}

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn tone(color: [u8; 3], intensity: u8, dark: bool) -> Color32 {
    let color = rgb(color);
    let neutral = if dark {
        Color32::from_gray(55)
    } else {
        Color32::from_gray(245)
    };
    neutral.lerp_to_gamma(color, 0.35 + 0.65 * fraction(intensity))
}

impl Surfaces {
    /// Earlier builds stored a dormant Plum index even with no preset selected.
    pub fn migrate(&mut self) {
        if self.colors == Colors::Original
            || (self.material == Material::Off && self.colors == Colors::Neutral)
        {
            self.colors = Colors::Preset;
            self.preset = 0;
        }
        self.preset = self.preset.min(PRESETS.len() - 1);
    }

    pub fn pair(&self, index: usize, dark: bool) -> [Color32; 2] {
        let (_, night, day) = PRESETS[index.min(PRESETS.len() - 1)];
        (if dark { night } else { day }).map(|v| {
            let [_, r, g, b] = v.to_be_bytes();
            tone([r, g, b], self.preset_intensity, dark)
        })
    }

    pub fn apply(&self, mut p: Palette) -> Palette {
        if !cfg!(windows) {
            return p;
        }
        [p.panel, p.window] = match self.colors {
            Colors::Original | Colors::Preset => self.pair(self.preset, p.dark),
            Colors::Custom => [self.window, self.body].map(|l| tone(l.color, l.intensity, p.dark)),
            Colors::Neutral if p.dark => [rgb([15, 17, 20]), rgb([21, 24, 28])],
            Colors::Neutral => [rgb([248, 249, 251]), Color32::WHITE],
        };
        p.tint = Color32::TRANSPARENT;
        if self.custom_text {
            p.text = rgb(self.text);
            p.secondary = p.text.gamma_multiply(0.76);
            p.dim = p.text.gamma_multiply(0.58);
        }
        let opacity = fraction(self.card_opacity);
        let card = |scale: f32| {
            Color32::from_rgba_unmultiplied(128, 128, 128, (255. * opacity * scale).round() as u8)
        };
        p.surface = card(0.65);
        p.surface_hover = card(0.85);
        p.surface_active = card(1.);
        p
    }

    pub fn layers(&self, p: &Palette, available: bool) -> [Color32; 2] {
        let cap = match self.material {
            Material::Off => 0.,
            Material::Mica | Material::Acrylic => 1.,
        };
        let [window, body] = match self.colors {
            Colors::Original | Colors::Preset => [self.preset_transparency; 2],
            Colors::Neutral => self.neutral_transparency,
            Colors::Custom => [self.window.transparency, self.body.transparency],
        };
        let opacity = |value| {
            if available {
                1. - fraction(value) * cap
            } else {
                1.
            }
        };
        [
            p.panel.gamma_multiply(opacity(window)),
            p.window.gamma_multiply(opacity(body)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphite_matches_original_dark_and_preserves_light() {
        let s = Surfaces::default();
        let dark = Palette::dark();
        assert_eq!(s.pair(0, true), [dark.panel, dark.window]);
        assert_eq!(
            s.pair(0, false),
            [rgb([210, 213, 218]), rgb([244, 245, 246])]
        );
    }

    #[test]
    fn solid_material_migrates_transparent_style_without_losing_sliders() {
        let mut s = Surfaces {
            material: Material::Off,
            colors: Colors::Neutral,
            neutral_transparency: [90, 60],
            ..Default::default()
        };
        s.migrate();
        assert_eq!(s.colors, Colors::Preset);
        assert_eq!(s.neutral_transparency, [90, 60]);
        assert_eq!(s.preset, 0);
    }

    #[test]
    fn both_materials_apply_the_full_slider_range_only_with_a_backdrop() {
        let p = Palette::dark();
        for material in [Material::Mica, Material::Acrylic] {
            let s = Surfaces {
                material,
                colors: Colors::Neutral,
                neutral_transparency: [100, 50],
                ..Default::default()
            };
            assert_eq!(
                s.layers(&p, true),
                [Color32::TRANSPARENT, p.window.gamma_multiply(0.5)]
            );
            assert_eq!(s.layers(&p, false), [p.panel, p.window]);
        }
    }
}
