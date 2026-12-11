//! Fixed color palettes and nearest-color quantization.
//!
//! Palette quantization reduces each cell to the closest color of a small
//! fixed set. Distance is measured in sRGB, which is what the dither kernels
//! diffuse error in.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::color::Rgba;

/// A fixed output palette, or `Ink` for the per-ink layers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PaletteName {
    /// Do not quantize: use the mono or CMYK ink layers.
    #[default]
    Ink,
    /// Black and white.
    Mono,
    /// Nintendo Game Boy DMG.
    #[serde(alias = "gameboy")]
    GameBoy,
    /// IBM CGA, 16 colors.
    Cga,
    /// PICO-8, 16 colors.
    Pico8,
}

impl PaletteName {
    /// Every palette, in display order.
    pub const ALL: [Self; 4] = [Self::Mono, Self::GameBoy, Self::Cga, Self::Pico8];

    /// The palette colors, or an empty slice for [`Self::Ink`].
    pub fn colors(self) -> &'static [[u8; 3]] {
        match self {
            Self::Ink => &[],
            Self::Mono => &MONO,
            Self::GameBoy => &GAME_BOY,
            Self::Cga => &CGA,
            Self::Pico8 => &PICO8,
        }
    }
}

impl FromStr for PaletteName {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "ink" | "none" => Ok(Self::Ink),
            "mono" | "monochrome" => Ok(Self::Mono),
            "game-boy" | "gameboy" | "gb" => Ok(Self::GameBoy),
            "cga" => Ok(Self::Cga),
            "pico8" | "pico-8" => Ok(Self::Pico8),
            other => Err(format!("unknown palette '{other}'")),
        }
    }
}

impl fmt::Display for PaletteName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ink => "ink",
            Self::Mono => "mono",
            Self::GameBoy => "game-boy",
            Self::Cga => "cga",
            Self::Pico8 => "pico8",
        })
    }
}

/// A palette prepared for nearest-color lookups.
pub struct Quantizer {
    unit: Vec<[f32; 3]>,
    rgba: Vec<Rgba>,
}

impl Quantizer {
    /// Build a quantizer for `name`, or `None` for [`PaletteName::Ink`].
    pub fn new(name: PaletteName) -> Option<Self> {
        let colors = name.colors();
        if colors.is_empty() {
            return None;
        }
        Some(Self {
            unit: colors.iter().map(|c| c.map(|v| v as f32 / 255.0)).collect(),
            rgba: colors.iter().map(|c| Rgba::rgb(c[0], c[1], c[2])).collect(),
        })
    }

    pub fn len(&self) -> usize {
        self.unit.len()
    }

    pub fn is_empty(&self) -> bool {
        self.unit.is_empty()
    }

    /// Index of the closest palette color to `rgb`, measured in sRGB.
    ///
    /// Ties go to the earlier color, so the result is deterministic.
    pub fn nearest(&self, rgb: [f32; 3]) -> usize {
        let mut best = 0;
        let mut best_distance = f32::INFINITY;
        for (index, candidate) in self.unit.iter().enumerate() {
            let distance = (0..3).map(|c| (rgb[c] - candidate[c]).powi(2)).sum::<f32>();
            if distance < best_distance {
                best = index;
                best_distance = distance;
            }
        }
        best
    }

    /// The palette color at `index`, normalized to `0..=1`.
    pub fn unit(&self, index: usize) -> [f32; 3] {
        self.unit[index]
    }

    /// The palette color at `index`.
    pub fn color(&self, index: usize) -> Rgba {
        self.rgba[index]
    }
}

const MONO: [[u8; 3]; 2] = [[0, 0, 0], [255, 255, 255]];

const GAME_BOY: [[u8; 3]; 4] = [[15, 56, 15], [48, 98, 48], [139, 172, 15], [155, 188, 15]];

const CGA: [[u8; 3]; 16] = [
    [0, 0, 0],
    [0, 0, 170],
    [0, 170, 0],
    [0, 170, 170],
    [170, 0, 0],
    [170, 0, 170],
    [170, 85, 0],
    [170, 170, 170],
    [85, 85, 85],
    [85, 85, 255],
    [85, 255, 85],
    [85, 255, 255],
    [255, 85, 85],
    [255, 85, 255],
    [255, 255, 85],
    [255, 255, 255],
];

const PICO8: [[u8; 3]; 16] = [
    [0, 0, 0],
    [29, 43, 83],
    [126, 37, 83],
    [0, 135, 81],
    [171, 82, 54],
    [95, 87, 79],
    [194, 195, 199],
    [255, 241, 232],
    [255, 0, 77],
    [255, 163, 0],
    [255, 236, 39],
    [0, 228, 54],
    [41, 173, 255],
    [131, 118, 156],
    [255, 119, 168],
    [255, 204, 170],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ink_has_no_quantizer() {
        assert!(Quantizer::new(PaletteName::Ink).is_none());
    }

    #[test]
    fn every_palette_is_non_empty() {
        for name in PaletteName::ALL {
            let quantizer = Quantizer::new(name).expect("built-in palette");
            assert!(!quantizer.is_empty(), "{name}");
            assert_eq!(quantizer.len(), name.colors().len());
        }
    }

    #[test]
    fn exact_colors_quantize_to_themselves() {
        let quantizer = Quantizer::new(PaletteName::GameBoy).unwrap();
        for (index, color) in quantizer.unit.iter().enumerate() {
            assert_eq!(quantizer.nearest(*color), index);
        }
    }

    #[test]
    fn black_and_white_split_at_mid_gray() {
        let quantizer = Quantizer::new(PaletteName::Mono).unwrap();
        assert_eq!(quantizer.nearest([0.2, 0.2, 0.2]), 0);
        assert_eq!(quantizer.nearest([0.8, 0.8, 0.8]), 1);
    }

    #[test]
    fn palettes_round_trip_through_text() {
        for name in PaletteName::ALL {
            assert_eq!(name.to_string().parse::<PaletteName>().unwrap(), name);
        }
        assert_eq!("none".parse::<PaletteName>().unwrap(), PaletteName::Ink);
        assert_eq!(
            "gameboy".parse::<PaletteName>().unwrap(),
            PaletteName::GameBoy
        );
        assert!("unknown".parse::<PaletteName>().is_err());
    }

    #[test]
    fn gameboy_alias_deserializes() {
        #[derive(serde::Deserialize)]
        struct Wrapper {
            palette: PaletteName,
        }
        let parsed: Wrapper = toml::from_str(r#"palette = "gameboy""#).unwrap();
        assert_eq!(parsed.palette, PaletteName::GameBoy);
    }
}
