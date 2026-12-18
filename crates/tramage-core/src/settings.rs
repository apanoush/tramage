//! Conversion settings and their serializable patch form.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::color::Rgba;
use crate::error::{Error, Result};
use crate::palette::ColorSet;

/// Long side of the reference canvas for [`HalftoneSettings::cell_size`], in
/// pixels.
///
/// `cell_size` is expressed against this canvas. Larger outputs scale the cell
/// up proportionally so a preset keeps the same screen frequency (dots per
/// image) at every resolution. The GUI uses the same value as its preview cap,
/// which keeps the preview a true downscale of the export.
pub const SCREEN_REFERENCE: u32 = 720;

/// Pattern family: what a render varies to reproduce tone.
///
/// See [`PatternStyle::family`] for the concrete styles in each family.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Family {
    /// Varies the coverage of a shape (dots, lines, crosshatch).
    #[default]
    Dots,
    /// Varies the color of a cell by quantizing to a palette.
    Palette,
    /// Varies the glyph drawn in a cell.
    Glyph,
}

impl Family {
    /// Families in display order.
    pub const ALL: [Self; 3] = [Self::Dots, Self::Palette, Self::Glyph];

    /// Styles in this family, in display order.
    pub fn styles(self) -> &'static [PatternStyle] {
        match self {
            Self::Dots => &[
                PatternStyle::Circle,
                PatternStyle::Square,
                PatternStyle::Diamond,
                PatternStyle::Ellipse,
                PatternStyle::Cross,
                PatternStyle::Lines,
                PatternStyle::Crosshatch,
            ],
            Self::Palette => &[
                PatternStyle::Ordered,
                PatternStyle::FloydSteinberg,
                PatternStyle::Riemersma,
                PatternStyle::Atkinson,
            ],
            Self::Glyph => &[PatternStyle::Ramp],
        }
    }

    /// The first style in this family, used when a family is selected.
    pub fn default_style(self) -> PatternStyle {
        self.styles().first().copied().unwrap_or_default()
    }
}

impl FromStr for Family {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "dots" | "screen" => Ok(Self::Dots),
            "palette" | "dither" => Ok(Self::Palette),
            "glyph" | "ascii" => Ok(Self::Glyph),
            other => Err(format!("unknown family '{other}'")),
        }
    }
}

impl fmt::Display for Family {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Dots => "dots",
            Self::Palette => "palette",
            Self::Glyph => "glyph",
        })
    }
}

/// A concrete pattern recipe.
///
/// Dot shapes are styles of their own: the old `style = "dots"` plus a
/// `dot_shape` setting is now a single style such as [`Self::Square`]. Legacy
/// configuration is still accepted through [`SettingsPatch`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PatternStyle {
    /// Classic amplitude-modulated round dot grid.
    #[default]
    #[serde(alias = "dots", alias = "dot")]
    Circle,
    /// Amplitude-modulated square dots.
    Square,
    /// Amplitude-modulated diamond dots.
    Diamond,
    /// Amplitude-modulated elliptical dots.
    Ellipse,
    /// Amplitude-modulated cross dots.
    Cross,
    /// Parallel variable-width lines.
    #[serde(alias = "line", alias = "hatch")]
    Lines,
    /// Layered lines at three angles.
    Crosshatch,
    /// Clustered ordered (Bayer) dither.
    #[serde(alias = "bayer")]
    Ordered,
    /// Floyd-Steinberg error diffusion on a cell grid.
    #[serde(alias = "diffusion", alias = "floydsteinberg")]
    FloydSteinberg,
    /// Riemersma error diffusion along a Hilbert curve.
    Riemersma,
    /// Atkinson error diffusion, diffusing 6/8 of the error.
    Atkinson,
    /// Glyph ramp (ASCII art), rendered from a bundled font.
    #[serde(alias = "glyph", alias = "ascii")]
    Ramp,
}

impl PatternStyle {
    /// Every style, in display order.
    pub const ALL: [Self; 12] = [
        Self::Circle,
        Self::Square,
        Self::Diamond,
        Self::Ellipse,
        Self::Cross,
        Self::Lines,
        Self::Crosshatch,
        Self::Ordered,
        Self::FloydSteinberg,
        Self::Riemersma,
        Self::Atkinson,
        Self::Ramp,
    ];

    /// The family this style belongs to.
    pub fn family(self) -> Family {
        match self {
            Self::Ordered | Self::FloydSteinberg | Self::Riemersma | Self::Atkinson => {
                Family::Palette
            }
            Self::Ramp => Family::Glyph,
            _ => Family::Dots,
        }
    }

    /// The dot shape this style modulates, if it is a dot style.
    pub fn dot_shape(self) -> Option<DotShape> {
        match self {
            Self::Circle => Some(DotShape::Circle),
            Self::Square => Some(DotShape::Square),
            Self::Diamond => Some(DotShape::Diamond),
            Self::Ellipse => Some(DotShape::Ellipse),
            Self::Cross => Some(DotShape::Cross),
            _ => None,
        }
    }

    /// The style for a dot shape, for legacy `dot_shape` configuration.
    pub fn from_dot_shape(shape: DotShape) -> Self {
        match shape {
            DotShape::Circle => Self::Circle,
            DotShape::Square => Self::Square,
            DotShape::Diamond => Self::Diamond,
            DotShape::Ellipse => Self::Ellipse,
            DotShape::Cross => Self::Cross,
        }
    }
}

impl FromStr for PatternStyle {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "circle" | "dots" | "dot" => Ok(Self::Circle),
            "square" => Ok(Self::Square),
            "diamond" => Ok(Self::Diamond),
            "ellipse" => Ok(Self::Ellipse),
            "cross" => Ok(Self::Cross),
            "lines" | "line" | "hatch" => Ok(Self::Lines),
            "crosshatch" => Ok(Self::Crosshatch),
            "ordered" | "bayer" => Ok(Self::Ordered),
            "floyd-steinberg" | "floydsteinberg" | "diffusion" => Ok(Self::FloydSteinberg),
            "riemersma" => Ok(Self::Riemersma),
            "atkinson" => Ok(Self::Atkinson),
            "ramp" | "glyph" | "ascii" => Ok(Self::Ramp),
            other => Err(format!("unknown style '{other}'")),
        }
    }
}

impl fmt::Display for PatternStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Circle => "circle",
            Self::Square => "square",
            Self::Diamond => "diamond",
            Self::Ellipse => "ellipse",
            Self::Cross => "cross",
            Self::Lines => "lines",
            Self::Crosshatch => "crosshatch",
            Self::Ordered => "ordered",
            Self::FloydSteinberg => "floyd-steinberg",
            Self::Riemersma => "riemersma",
            Self::Atkinson => "atkinson",
            Self::Ramp => "ramp",
        })
    }
}

/// Shape of an AM dot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DotShape {
    #[default]
    Circle,
    Square,
    Diamond,
    Ellipse,
    Cross,
}

impl FromStr for DotShape {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "circle" => Ok(Self::Circle),
            "square" => Ok(Self::Square),
            "diamond" => Ok(Self::Diamond),
            "ellipse" => Ok(Self::Ellipse),
            "cross" => Ok(Self::Cross),
            other => Err(format!("unknown dot shape '{other}'")),
        }
    }
}

impl fmt::Display for DotShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Circle => "circle",
            Self::Square => "square",
            Self::Diamond => "diamond",
            Self::Ellipse => "ellipse",
            Self::Cross => "cross",
        };
        f.write_str(name)
    }
}

/// Output color handling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ColorMode {
    /// Single ink layer.
    #[default]
    Mono,
    /// Four ink layers at classic screen angles.
    Cmyk,
}

impl FromStr for ColorMode {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "mono" | "monochrome" => Ok(Self::Mono),
            "cmyk" => Ok(Self::Cmyk),
            other => Err(format!("unknown color mode '{other}'")),
        }
    }
}

impl fmt::Display for ColorMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Mono => "mono",
            Self::Cmyk => "cmyk",
        })
    }
}

/// Complete conversion configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HalftoneSettings {
    pub style: PatternStyle,
    /// Output color set for the Palette family. [`ColorSet::Ink`] renders with
    /// the mono or CMYK ink layers instead of a fixed palette.
    pub color_set: ColorSet,
    /// Halftone cell size in pixels at the reference canvas long side
    /// ([`SCREEN_REFERENCE`]).
    ///
    /// Canvases larger than the reference scale the effective cell up so the
    /// pattern keeps the same number of dots across the image.
    pub cell_size: f32,
    /// Screen angle in degrees.
    pub angle: f32,
    pub invert: bool,
    /// Contrast multiplier around mid-gray. `1.0` is neutral.
    pub contrast: f32,
    /// Brightness offset in `-1..=1`. `0.0` is neutral.
    pub brightness: f32,
    /// Display gamma. `1.0` is neutral, values above 1 lighten.
    pub gamma: f32,
    pub color_mode: ColorMode,
    pub foreground: Rgba,
    /// SVG background. Transparent means no background rectangle.
    pub background: Rgba,
    /// Output width in pixels. `None` uses the source size.
    pub width: Option<u32>,
    /// Output height in pixels. `None` uses the source size.
    pub height: Option<u32>,
    /// Scales dot coverage. `1.0` reaches full density at full black.
    pub max_dot_scale: f32,
    /// Ordered dither matrix size, 4 or 8.
    pub bayer_size: u8,
    /// Crop the canvas to the bounding box of the rendered ink.
    pub crop: bool,
    /// Padding around the cropped ink, in output pixels.
    pub crop_margin: f32,
}

impl Default for HalftoneSettings {
    fn default() -> Self {
        Self {
            style: PatternStyle::Circle,
            color_set: ColorSet::Ink,
            cell_size: 6.0,
            angle: 45.0,
            invert: false,
            contrast: 1.0,
            brightness: 0.0,
            gamma: 1.0,
            color_mode: ColorMode::Mono,
            foreground: Rgba::BLACK,
            background: Rgba::TRANSPARENT,
            width: None,
            height: None,
            max_dot_scale: 1.0,
            bayer_size: 8,
            crop: false,
            crop_margin: 0.0,
        }
    }
}

impl HalftoneSettings {
    /// Check ranges that the algorithms rely on.
    pub fn validate(&self) -> Result<()> {
        let fail = |msg: String| Err(Error::Settings(msg));
        if !self.cell_size.is_finite() || self.cell_size < 0.5 {
            return fail(format!(
                "cell_size must be at least 0.5 px, got {}",
                self.cell_size
            ));
        }
        if !self.contrast.is_finite() || self.contrast <= 0.0 {
            return fail("contrast must be greater than 0".into());
        }
        if !self.gamma.is_finite() || self.gamma <= 0.0 {
            return fail("gamma must be greater than 0".into());
        }
        if !self.max_dot_scale.is_finite() || !(0.05..=2.0).contains(&self.max_dot_scale) {
            return fail("max_dot_scale must be between 0.05 and 2.0".into());
        }
        if self.bayer_size != 4 && self.bayer_size != 8 {
            return fail("bayer_size must be 4 or 8".into());
        }
        if !self.crop_margin.is_finite() || self.crop_margin < 0.0 {
            return fail("crop_margin must be zero or greater".into());
        }
        for (label, dim) in [("width", self.width), ("height", self.height)] {
            if let Some(v) = dim {
                if v == 0 || v > 16_384 {
                    return fail(format!("{label} must be between 1 and 16384 pixels"));
                }
            }
        }
        Ok(())
    }

    /// Return a copy cropped tightly to the ink bounding box.
    ///
    /// Used by export paths that trim away empty margins for one export
    /// without changing the stored canvas settings.
    pub fn with_tight_crop(&self) -> Self {
        let mut settings = self.clone();
        settings.crop = true;
        settings.crop_margin = 0.0;
        settings
    }

    /// A patch containing every field, used when persisting a preset.
    ///
    /// Only fields that the resolved family actually uses are included, so a
    /// saved preset does not carry ignored options.
    pub fn to_patch(&self) -> SettingsPatch {
        let family = self.style.family();
        let palette_family = family == Family::Palette;
        let ink = self.color_set == ColorSet::Ink;
        SettingsPatch {
            style: Some(self.style),
            color_set: (palette_family && !ink).then_some(self.color_set),
            cell_size: Some(self.cell_size),
            dot_shape: None,
            angle: (family == Family::Dots).then_some(self.angle),
            invert: Some(self.invert),
            contrast: Some(self.contrast),
            brightness: Some(self.brightness),
            gamma: Some(self.gamma),
            color_mode: (!palette_family || ink).then_some(self.color_mode),
            foreground: (!palette_family || ink).then_some(self.foreground),
            background: Some(self.background),
            width: Some(self.width),
            height: Some(self.height),
            max_dot_scale: (family == Family::Dots).then_some(self.max_dot_scale),
            bayer_size: (self.style == PatternStyle::Ordered).then_some(self.bayer_size),
            crop: Some(self.crop),
            crop_margin: Some(self.crop_margin),
        }
    }
}

/// A partial set of settings, applied on top of a base configuration.
///
/// Presets use this type so the TOML file only contains the fields that
/// differ from the defaults.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SettingsPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<PatternStyle>,
    /// Fixed output color set for the Palette family. The old `palette` key
    /// is intentionally not accepted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_set: Option<ColorSet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell_size: Option<f32>,
    /// Deprecated alias for the shape styles. Kept so old presets that set
    /// `style = "dots"` plus `dot_shape = ...` keep loading.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dot_shape: Option<DotShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invert: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contrast: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brightness: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamma: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_mode: Option<ColorMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foreground: Option<Rgba>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<Rgba>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<Option<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<Option<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_dot_scale: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bayer_size: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop_margin: Option<f32>,
}

impl SettingsPatch {
    /// Apply this patch on top of a base configuration.
    pub fn apply(&self, base: &HalftoneSettings) -> HalftoneSettings {
        let mut out = base.clone();
        if let Some(v) = self.style {
            out.style = v;
        }
        if let Some(v) = self.color_set {
            out.color_set = v;
        }
        if let Some(v) = self.cell_size {
            out.cell_size = v;
        }
        // Legacy: `dot_shape` refines a shape style. It is ignored for line
        // and palette styles, which have no dot shape.
        if let Some(v) = self.dot_shape {
            if out.style.dot_shape().is_some() {
                out.style = PatternStyle::from_dot_shape(v);
            }
        }
        if let Some(v) = self.angle {
            out.angle = v;
        }
        if let Some(v) = self.invert {
            out.invert = v;
        }
        if let Some(v) = self.contrast {
            out.contrast = v;
        }
        if let Some(v) = self.brightness {
            out.brightness = v;
        }
        if let Some(v) = self.gamma {
            out.gamma = v;
        }
        if let Some(v) = self.color_mode {
            out.color_mode = v;
        }
        if let Some(v) = self.foreground {
            out.foreground = v;
        }
        if let Some(v) = self.background {
            out.background = v;
        }
        if let Some(v) = self.width {
            out.width = v;
        }
        if let Some(v) = self.height {
            out.height = v;
        }
        if let Some(v) = self.max_dot_scale {
            out.max_dot_scale = v;
        }
        if let Some(v) = self.bayer_size {
            out.bayer_size = v;
        }
        if let Some(v) = self.crop {
            out.crop = v;
        }
        if let Some(v) = self.crop_margin {
            out.crop_margin = v;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        HalftoneSettings::default().validate().unwrap();
    }

    #[test]
    fn rejects_negative_crop_margin() {
        let settings = HalftoneSettings {
            crop_margin: -1.0,
            ..HalftoneSettings::default()
        };
        let error = settings.validate().unwrap_err();
        assert!(matches!(error, Error::Settings(_)));
        assert!(error.to_string().contains("crop_margin"));
    }

    #[test]
    fn tight_crop_overrides_crop_with_zero_margin() {
        let base = HalftoneSettings {
            crop: false,
            crop_margin: 7.0,
            cell_size: 4.0,
            ..HalftoneSettings::default()
        };
        let tight = base.with_tight_crop();
        assert!(tight.crop);
        assert_eq!(tight.crop_margin, 0.0);
        assert_eq!(tight.cell_size, 4.0);
        assert!(!base.crop);
        assert_eq!(base.crop_margin, 7.0);
    }

    #[test]
    fn rejects_bad_cell_size() {
        let settings = HalftoneSettings {
            cell_size: 0.0,
            ..HalftoneSettings::default()
        };
        let error = settings.validate().unwrap_err();
        assert!(matches!(error, Error::Settings(_)));
        assert!(error.to_string().contains("cell_size"));
    }

    #[test]
    fn rejects_out_of_range_validation_fields() {
        let cases = [
            (
                "contrast",
                HalftoneSettings {
                    contrast: 0.0,
                    ..HalftoneSettings::default()
                },
            ),
            (
                "gamma",
                HalftoneSettings {
                    gamma: 0.0,
                    ..HalftoneSettings::default()
                },
            ),
            (
                "max_dot_scale",
                HalftoneSettings {
                    max_dot_scale: 0.01,
                    ..HalftoneSettings::default()
                },
            ),
            (
                "bayer_size",
                HalftoneSettings {
                    bayer_size: 16,
                    ..HalftoneSettings::default()
                },
            ),
            (
                "crop_margin",
                HalftoneSettings {
                    crop_margin: f32::NAN,
                    ..HalftoneSettings::default()
                },
            ),
            (
                "width",
                HalftoneSettings {
                    width: Some(0),
                    ..HalftoneSettings::default()
                },
            ),
            (
                "width",
                HalftoneSettings {
                    width: Some(16_385),
                    ..HalftoneSettings::default()
                },
            ),
            (
                "height",
                HalftoneSettings {
                    height: Some(0),
                    ..HalftoneSettings::default()
                },
            ),
        ];
        for (field, settings) in cases {
            let error = settings.validate().unwrap_err();
            assert!(matches!(error, Error::Settings(_)), "{field}");
            assert!(error.to_string().contains(field), "{field}: {error}");
        }
    }

    #[test]
    fn dot_shape_and_color_mode_round_trip_through_text() {
        for shape in [
            DotShape::Circle,
            DotShape::Square,
            DotShape::Diamond,
            DotShape::Ellipse,
            DotShape::Cross,
        ] {
            assert_eq!(shape.to_string().parse::<DotShape>().unwrap(), shape);
        }
        assert_eq!("SQUARE".parse::<DotShape>().unwrap(), DotShape::Square);
        assert!("unknown".parse::<DotShape>().is_err());

        for mode in [ColorMode::Mono, ColorMode::Cmyk] {
            assert_eq!(mode.to_string().parse::<ColorMode>().unwrap(), mode);
        }
        assert_eq!("monochrome".parse::<ColorMode>().unwrap(), ColorMode::Mono);
        assert!("unknown".parse::<ColorMode>().is_err());
    }

    #[test]
    fn patch_only_overrides_present_fields() {
        let base = HalftoneSettings::default();
        let patch = SettingsPatch {
            cell_size: Some(3.0),
            ..Default::default()
        };
        let out = patch.apply(&base);
        assert_eq!(out.cell_size, 3.0);
        assert_eq!(out.angle, base.angle);
    }

    #[test]
    fn full_patch_round_trips() {
        let s = HalftoneSettings::default();
        assert_eq!(s.to_patch().apply(&HalftoneSettings::default()), s);
    }

    #[test]
    fn styles_map_to_families() {
        for style in [
            PatternStyle::Circle,
            PatternStyle::Square,
            PatternStyle::Lines,
            PatternStyle::Crosshatch,
        ] {
            assert_eq!(style.family(), Family::Dots, "{style}");
        }
        assert_eq!(PatternStyle::Ordered.family(), Family::Palette);
        assert_eq!(PatternStyle::FloydSteinberg.family(), Family::Palette);
        assert_eq!(PatternStyle::Riemersma.family(), Family::Palette);
        assert_eq!(PatternStyle::Atkinson.family(), Family::Palette);
        assert_eq!(PatternStyle::Ramp.family(), Family::Glyph);
    }

    #[test]
    fn every_family_lists_its_styles() {
        for family in Family::ALL {
            for style in family.styles() {
                assert_eq!(style.family(), family, "{style}");
            }
        }
    }

    #[test]
    fn legacy_style_and_dot_shape_are_translated() {
        let patch: SettingsPatch = toml::from_str(
            r#"
            style = "dots"
            dot_shape = "square"
            "#,
        )
        .unwrap();
        let settings = patch.apply(&HalftoneSettings::default());
        assert_eq!(settings.style, PatternStyle::Square);
    }

    #[test]
    fn legacy_diffusion_name_deserializes() {
        let patch: SettingsPatch = toml::from_str(r#"style = "diffusion""#).unwrap();
        assert_eq!(patch.style, Some(PatternStyle::FloydSteinberg));
    }

    #[test]
    fn legacy_dot_shape_is_ignored_for_non_dot_styles() {
        let patch: SettingsPatch = toml::from_str(
            r#"
            style = "lines"
            dot_shape = "square"
            "#,
        )
        .unwrap();
        let settings = patch.apply(&HalftoneSettings::default());
        assert_eq!(settings.style, PatternStyle::Lines);
    }

    #[test]
    fn color_set_defaults_to_ink_and_round_trips() {
        let base = HalftoneSettings {
            style: PatternStyle::Ordered,
            ..HalftoneSettings::default()
        };
        assert_eq!(HalftoneSettings::default().color_set, ColorSet::Ink);
        let patch = SettingsPatch {
            color_set: Some(ColorSet::GameBoy),
            ..Default::default()
        };
        let out = patch.apply(&base);
        assert_eq!(out.color_set, ColorSet::GameBoy);
        assert_eq!(out.to_patch().apply(&base).color_set, ColorSet::GameBoy);
    }

    #[test]
    fn to_patch_omits_fields_the_family_ignores() {
        let patch = HalftoneSettings {
            style: PatternStyle::Ordered,
            color_set: ColorSet::GameBoy,
            angle: 30.0,
            max_dot_scale: 1.4,
            bayer_size: 4,
            color_mode: ColorMode::Cmyk,
            foreground: Rgba::rgb(255, 0, 0),
            ..HalftoneSettings::default()
        }
        .to_patch();
        assert_eq!(patch.color_set, Some(ColorSet::GameBoy));
        assert_eq!(patch.bayer_size, Some(4));
        assert_eq!(patch.angle, None);
        assert_eq!(patch.max_dot_scale, None);
        assert_eq!(patch.color_mode, None);
        assert_eq!(patch.foreground, None);

        let dots = HalftoneSettings::default().to_patch();
        assert_eq!(dots.bayer_size, None);
        assert_eq!(dots.color_mode, Some(ColorMode::Mono));
    }

    #[test]
    fn color_set_serializes_without_the_old_palette_key() {
        let patch = SettingsPatch {
            color_set: Some(ColorSet::GameBoy),
            ..Default::default()
        };
        let text = toml::to_string(&patch).unwrap();
        assert!(text.contains("color_set = \"game-boy\""), "{text}");
        assert!(!text.contains("palette ="), "{text}");

        let parsed: SettingsPatch = toml::from_str("color_set = \"game-boy\"").unwrap();
        assert_eq!(parsed.color_set, Some(ColorSet::GameBoy));

        // The old key is no longer an alias.
        let parsed: SettingsPatch = toml::from_str("palette = \"game-boy\"").unwrap();
        assert_eq!(parsed.color_set, None);
    }

    #[test]
    fn families_round_trip_through_text() {
        for family in Family::ALL {
            let text = family.to_string();
            assert_eq!(text.parse::<Family>().unwrap(), family);
        }
        assert_eq!("screen".parse::<Family>().unwrap(), Family::Dots);
        assert_eq!("dither".parse::<Family>().unwrap(), Family::Palette);
        assert_eq!("ascii".parse::<Family>().unwrap(), Family::Glyph);
        assert!("unknown".parse::<Family>().is_err());
    }

    #[test]
    fn family_defaults_to_its_first_style() {
        assert_eq!(Family::Dots.default_style(), PatternStyle::Circle);
        assert_eq!(Family::Palette.default_style(), PatternStyle::Ordered);
        assert_eq!(Family::Glyph.default_style(), PatternStyle::Ramp);
    }

    #[test]
    fn styles_round_trip_through_text() {
        for style in PatternStyle::ALL {
            let text = style.to_string();
            assert_eq!(text.parse::<PatternStyle>().unwrap(), style);
        }
        assert_eq!(
            "dots".parse::<PatternStyle>().unwrap(),
            PatternStyle::Circle
        );
        assert_eq!(
            "bayer".parse::<PatternStyle>().unwrap(),
            PatternStyle::Ordered
        );
        assert_eq!(
            "diffusion".parse::<PatternStyle>().unwrap(),
            PatternStyle::FloydSteinberg
        );
        assert!("unknown".parse::<PatternStyle>().is_err());
    }

    #[test]
    fn dot_shape_and_style_map_both_ways() {
        for shape in [
            DotShape::Circle,
            DotShape::Square,
            DotShape::Diamond,
            DotShape::Ellipse,
            DotShape::Cross,
        ] {
            let style = PatternStyle::from_dot_shape(shape);
            assert_eq!(style.dot_shape(), Some(shape));
            assert_eq!(style.family(), Family::Dots);
        }
        assert_eq!(PatternStyle::Lines.dot_shape(), None);
        assert_eq!(PatternStyle::Ordered.dot_shape(), None);
    }
}
