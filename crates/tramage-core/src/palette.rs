//! Fixed color palettes and nearest-color quantization.
//!
//! Palette quantization reduces each cell to the closest color of a small
//! fixed set. Distance is measured in sRGB, which is what the dither kernels
//! diffuse error in.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::color::Rgba;

/// The output color set for the Palette family.
///
/// [`Self::Ink`] renders with the mono or CMYK ink layers instead of a fixed
/// palette; [`Self::Auto`] derives a palette from the source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ColorSet {
    /// Render with the mono or CMYK ink layers instead of a fixed palette.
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
    /// Derive a 16-color palette from the source image with median cut.
    Auto,
}

impl ColorSet {
    /// Every palette, in display order.
    pub const ALL: [Self; 5] = [
        Self::Mono,
        Self::GameBoy,
        Self::Cga,
        Self::Pico8,
        Self::Auto,
    ];

    /// The palette colors, or an empty slice for [`Self::Ink`] and
    /// [`Self::Auto`], which are resolved elsewhere.
    pub fn colors(self) -> &'static [[u8; 3]] {
        match self {
            Self::Ink | Self::Auto => &[],
            Self::Mono => &MONO,
            Self::GameBoy => &GAME_BOY,
            Self::Cga => &CGA,
            Self::Pico8 => &PICO8,
        }
    }

    /// Whether this is a fixed palette with a known color list.
    pub fn is_fixed(self) -> bool {
        !matches!(self, Self::Ink | Self::Auto)
    }
}

impl FromStr for ColorSet {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "ink" | "none" => Ok(Self::Ink),
            "mono" | "monochrome" => Ok(Self::Mono),
            "game-boy" | "gameboy" | "gb" => Ok(Self::GameBoy),
            "cga" => Ok(Self::Cga),
            "pico8" | "pico-8" => Ok(Self::Pico8),
            "auto" | "derived" => Ok(Self::Auto),
            other => Err(format!("unknown palette '{other}'")),
        }
    }
}

impl fmt::Display for ColorSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ink => "ink",
            Self::Mono => "mono",
            Self::GameBoy => "game-boy",
            Self::Cga => "cga",
            Self::Pico8 => "pico8",
            Self::Auto => "auto",
        })
    }
}

/// A palette prepared for nearest-color lookups.
pub struct Quantizer {
    unit: Vec<[f32; 3]>,
    rgba: Vec<Rgba>,
}

impl Quantizer {
    /// Build a quantizer for `name`, or `None` for [`ColorSet::Ink`] and
    /// [`ColorSet::Auto`], which do not carry a fixed color list.
    pub fn new(name: ColorSet) -> Option<Self> {
        let colors = name.colors();
        if colors.is_empty() {
            return None;
        }
        Some(Self {
            unit: colors.iter().map(|c| c.map(|v| v as f32 / 255.0)).collect(),
            rgba: colors.iter().map(|c| Rgba::rgb(c[0], c[1], c[2])).collect(),
        })
    }

    /// Derive a palette from `colors` with median cut.
    ///
    /// Each split takes the box with the widest channel range, sorts that box
    /// along the channel and cuts it at the median. Ties keep the earlier box,
    /// and `sort_by` is stable, so the result is deterministic.
    pub fn from_colors(colors: &[[f32; 3]], count: usize) -> Self {
        if colors.is_empty() {
            return Self {
                unit: vec![[0.0; 3]],
                rgba: vec![Rgba::BLACK],
            };
        }
        let count = count.max(1);
        let mut boxes: Vec<Vec<[f32; 3]>> = vec![colors.to_vec()];
        while boxes.len() < count {
            let mut pick: Option<(usize, usize, f32)> = None;
            for (index, entries) in boxes.iter().enumerate() {
                if entries.len() < 2 {
                    continue;
                }
                let (range, channel) = widest_channel(entries);
                if pick.map(|(_, _, best)| range > best).unwrap_or(true) {
                    pick = Some((index, channel, range));
                }
            }
            let Some((index, channel, _)) = pick else {
                break;
            };
            let mut entries = boxes.remove(index);
            entries.sort_by(|a, b| a[channel].total_cmp(&b[channel]));
            let right = entries.split_off(entries.len() / 2);
            boxes.push(entries);
            boxes.push(right);
        }

        let mut unit = Vec::with_capacity(boxes.len());
        let mut rgba = Vec::with_capacity(boxes.len());
        for entries in boxes {
            let n = entries.len() as f32;
            let average = [
                entries.iter().map(|c| c[0]).sum::<f32>() / n,
                entries.iter().map(|c| c[1]).sum::<f32>() / n,
                entries.iter().map(|c| c[2]).sum::<f32>() / n,
            ];
            unit.push(average);
            rgba.push(Rgba::rgb(
                (average[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                (average[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                (average[2] * 255.0).round().clamp(0.0, 255.0) as u8,
            ));
        }
        Self { unit, rgba }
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

/// The widest channel of `entries` and its index, used by median cut.
fn widest_channel(entries: &[[f32; 3]]) -> (f32, usize) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for color in entries {
        for channel in 0..3 {
            min[channel] = min[channel].min(color[channel]);
            max[channel] = max[channel].max(color[channel]);
        }
    }
    let mut best = 0;
    let mut best_range = max[0] - min[0];
    for channel in 1..3 {
        let range = max[channel] - min[channel];
        if range > best_range {
            best = channel;
            best_range = range;
        }
    }
    (best_range, best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ink_and_auto_have_no_quantizer() {
        assert!(Quantizer::new(ColorSet::Ink).is_none());
        assert!(Quantizer::new(ColorSet::Auto).is_none());
        assert!(!ColorSet::Auto.is_fixed());
        assert!(ColorSet::GameBoy.is_fixed());
    }

    #[test]
    fn every_fixed_palette_is_non_empty() {
        for name in ColorSet::ALL.into_iter().filter(|n| n.is_fixed()) {
            let quantizer = Quantizer::new(name).expect("built-in palette");
            assert!(!quantizer.is_empty(), "{name}");
            assert_eq!(quantizer.len(), name.colors().len());
        }
    }

    #[test]
    fn exact_colors_quantize_to_themselves() {
        let quantizer = Quantizer::new(ColorSet::GameBoy).unwrap();
        for (index, color) in quantizer.unit.iter().enumerate() {
            assert_eq!(quantizer.nearest(*color), index);
        }
    }

    #[test]
    fn black_and_white_split_at_mid_gray() {
        let quantizer = Quantizer::new(ColorSet::Mono).unwrap();
        assert_eq!(quantizer.nearest([0.2, 0.2, 0.2]), 0);
        assert_eq!(quantizer.nearest([0.8, 0.8, 0.8]), 1);
    }

    #[test]
    fn palettes_round_trip_through_text() {
        for name in ColorSet::ALL {
            assert_eq!(name.to_string().parse::<ColorSet>().unwrap(), name);
        }
        assert_eq!("none".parse::<ColorSet>().unwrap(), ColorSet::Ink);
        assert_eq!("gameboy".parse::<ColorSet>().unwrap(), ColorSet::GameBoy);
        assert!("unknown".parse::<ColorSet>().is_err());
    }

    #[test]
    fn gameboy_alias_deserializes() {
        #[derive(serde::Deserialize)]
        struct Wrapper {
            color_set: ColorSet,
        }
        let parsed: Wrapper = toml::from_str(r#"color_set = "gameboy""#).unwrap();
        assert_eq!(parsed.color_set, ColorSet::GameBoy);
    }

    #[test]
    fn median_cut_separates_two_clusters() {
        let mut colors = vec![[0.1, 0.1, 0.1]; 4];
        colors.extend(vec![[0.9, 0.9, 0.9]; 4]);
        let quantizer = Quantizer::from_colors(&colors, 2);
        assert_eq!(quantizer.len(), 2);
        let darkest = quantizer.unit.iter().cloned().fold([1.0f32; 3], |a, b| {
            [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])]
        });
        let lightest = quantizer.unit.iter().cloned().fold([0.0f32; 3], |a, b| {
            [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])]
        });
        assert!((darkest[0] - 0.1).abs() < 1e-5);
        assert!((lightest[0] - 0.9).abs() < 1e-5);
    }

    #[test]
    fn median_cut_is_deterministic() {
        let colors: Vec<[f32; 3]> = (0..64)
            .map(|i| {
                let v = i as f32 / 63.0;
                [v, 1.0 - v, v * 0.5]
            })
            .collect();
        let a = Quantizer::from_colors(&colors, 8);
        let b = Quantizer::from_colors(&colors, 8);
        assert_eq!(a.unit, b.unit);
        assert_eq!(a.rgba, b.rgba);
    }

    #[test]
    fn median_cut_never_exceeds_the_color_count() {
        let colors = vec![[0.2, 0.4, 0.6]; 3];
        let quantizer = Quantizer::from_colors(&colors, 16);
        assert!(quantizer.len() <= 3);
        assert!(!quantizer.is_empty());
    }

    #[test]
    fn empty_derived_palette_is_black() {
        let quantizer = Quantizer::from_colors(&[], 8);
        assert_eq!(quantizer.len(), 1);
        assert_eq!(quantizer.color(0), Rgba::BLACK);
    }
}
