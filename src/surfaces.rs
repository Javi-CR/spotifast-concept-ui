//! Optional adjustments to the current theme. Background alpha is applied
//! only when painting the shell, never to menus, artwork or text.
use crate::theme::Palette;
use egui::Color32;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Material {
    Off,
    #[serde(alias = "Mica")]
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
    pub header_logo: crate::util::Mark,
    pub automatic_logo: bool,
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
            header_logo: crate::util::Mark::Colour,
            automatic_logo: false,
            material: Material::Acrylic,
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

// Relative luminance where white and black have equal contrast.
fn luminance(color: Color32) -> f32 {
    let c = egui::Rgba::from(color);
    0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
}

pub(crate) fn dark_background(color: Color32) -> bool {
    luminance(color) < 0.179
}

// Move only as far as necessary towards the more legible endpoint.
// Keep the user's original RGB in settings so changing backgrounds is reversible.
fn readable(ink: Color32, background: Color32, ratio: f32) -> Color32 {
    let bg = luminance(background) + 0.05;
    let enough = |color| {
        let fg = luminance(color) + 0.05;
        fg.max(bg) >= ratio * fg.min(bg)
    };
    if enough(ink) {
        return ink;
    }
    let end = if dark_background(background) { Color32::WHITE } else { Color32::BLACK };
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..8 {
        let mid = (lo + hi) * 0.5;
        if enough(ink.lerp_to_gamma(end, mid)) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    ink.lerp_to_gamma(end, hi)
}

fn tone(color: [u8; 3], intensity: u8, dark: bool) -> Color32 {
    let color = rgb(color);
    let neutral = if dark {
        Color32::from_gray(55)
    } else {
        Color32::from_gray(245)
    };
    neutral.lerp_to_gamma(color, fraction(intensity))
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

    pub fn apply(&self, p: Palette) -> Palette {
        self.apply_with_backdrop(p, false)
    }

    pub(crate) fn apply_with_backdrop(&self, mut p: Palette, available: bool) -> Palette {
        if !cfg!(windows) {
            return p;
        }
        [p.panel, p.window] = match self.colors {
            Colors::Original | Colors::Preset => self.pair(self.preset, p.dark),
            Colors::Custom => [self.window, self.body].map(|l| tone(l.color, l.intensity, p.dark)),
            Colors::Neutral if p.dark => [rgb([15, 17, 20]), rgb([21, 24, 28])],
            Colors::Neutral => [rgb([248, 249, 251]), Color32::WHITE],
        };
        let [_, inner] = self.layers(&p, available);
        let background = acrylic_background(p.window, inner.a(), p.dark);
        self.foreground(p, background)
    }

    pub(crate) fn chrome(&self, p: Palette, ctx: &egui::Context) -> Palette {
        let dark = ctx.theme() == egui::Theme::Dark;
        let [outer, _] = self.layers(&p, Self::backdrop_available(ctx));
        let background = acrylic_background(p.panel, outer.a(), dark);
        self.foreground(p, background)
    }

    pub(crate) fn backdrop_available(ctx: &egui::Context) -> bool {
        ctx.data(|d| d.get_temp::<bool>(egui::Id::unique("system-backdrop")))
            .unwrap_or(false)
    }

    fn foreground(&self, mut p: Palette, background: Color32) -> Palette {
        if dark_background(background) != p.dark {
            let (panel, window) = (p.panel, p.window);
            p = if p.dark {
                Palette::light()
            } else {
                Palette::dark()
            };
            p.panel = panel;
            p.window = window;
        }
        p.tint = Color32::TRANSPARENT;
        // Check ink against the card and the control on top of it as well
        // as the bare background. Keep all three on the same side of the
        // black/white crossover, even at maximum card opacity.
        let opacity = fraction(self.card_opacity);
        let shade = if p.dark { 112 } else { 128 };
        let overlay = Color32::from_gray(shade);
        let stacked = background.lerp_to_gamma(overlay, 0.65 * opacity)
            .lerp_to_gamma(overlay, opacity);
        let background = if (luminance(stacked) > luminance(background)) == p.dark {
            stacked
        } else {
            background
        };
        if self.custom_text {
            p.text = rgb(self.text);
            p.accent = p.text;
            p.secondary = background.lerp_to_gamma(p.text, 0.76);
            p.dim = background.lerp_to_gamma(p.text, 0.58);
        }
        p.text = readable(p.text, background, 4.5);
        p.secondary = readable(p.secondary, background, 4.5);
        p.dim = readable(p.dim, background, 3.);
        p.accent = readable(p.accent, background, 4.5);
        p.on_accent = readable(p.on_accent, p.accent, 4.5);
        if self.custom_text {
            p.accent_hover = p.accent.lerp_to_gamma(p.on_accent, 0.12);
        }
        p.accent_hover = readable(p.accent_hover, background, 3.);
        let card = |scale: f32| {
            Color32::from_rgba_unmultiplied(shade, shade, shade, (255. * opacity * scale).round() as u8)
        };
        p.surface = card(0.65);
        p.surface_hover = card(0.85);
        p.surface_active = card(1.);
        p
    }

    pub fn layers(&self, p: &Palette, available: bool) -> [Color32; 2] {
        let cap = match self.material {
            Material::Off => 0.,
            Material::Acrylic => 1.,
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

// DWM does not expose the pixels behind acrylic. Allow for the brighter
// dark material and darker light material seen through a clear window.
fn acrylic_background(color: Color32, alpha: u8, dark: bool) -> Color32 {
    Color32::from_gray(if dark { 88 } else { 208 })
        .lerp_to_gamma(color, f32::from(alpha) / 255.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_ink_remains_readable_on_acrylic_and_stacked_cards() {
        for (base, text) in [(Palette::dark(), [10, 26, 35]), (Palette::light(), [255; 3])] {
            let background = acrylic_background(base.window, 0, base.dark);
            for card_opacity in [0, 25, 100] {
                let s = Surfaces { custom_text: true, text, card_opacity, ..Default::default() };
                let p = s.foreground(base, background);
                let over = |bg: Color32, layer: Color32| {
                    let [r, g, b, a] = layer.to_srgba_unmultiplied();
                    bg.lerp_to_gamma(rgb([r, g, b]), f32::from(a) / 255.)
                };
                let card = over(background, p.surface);
                for bg in [background, card, over(card, p.surface), over(card, p.surface_active)] {
                    for ink in [p.text, p.secondary, p.accent] {
                        let a = luminance(bg) + 0.05;
                        let b = luminance(ink) + 0.05;
                        assert!(a.max(b) / a.min(b) >= 4.5, "{ink:?} on {bg:?}");
                    }
                }
                assert_eq!(s.text, text);
            }
        }
    }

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
    fn acrylic_and_legacy_settings_use_the_full_transparency_range() {
        let p = Palette::dark();
        let legacy: Surfaces = serde_json::from_str(r#"{"material":"Mica"}"#).unwrap();
        assert_eq!(legacy.material, Material::Acrylic);
        for material in [legacy.material, Surfaces::default().material] {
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
