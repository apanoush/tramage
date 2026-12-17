//! Halftone pattern generation.
//!
//! All algorithms consume a [`CoverageMap`] and return vector primitives in
//! canvas coordinates. None of them know about color.

pub mod diffusion;
pub mod dots;
pub mod glyph;
pub mod grid;
pub mod hilbert;
pub mod lines;
pub mod ordered;
pub mod quantize;

use crate::coverage::CoverageMap;
use crate::settings::PatternStyle;
use crate::shape::Geometry;

/// Parameters shared by the pattern generators.
#[derive(Clone, Copy, Debug)]
pub struct PatternOptions {
    /// Cell size (or line spacing) in output pixels.
    pub cell: f32,
    /// Screen angle in degrees.
    pub angle: f32,
    /// Coverage multiplier for dot size.
    pub max_scale: f32,
    /// Bayer matrix size (4 or 8).
    pub bayer_size: u8,
}

/// Generate shapes for one coverage map.
pub fn render(style: PatternStyle, map: &CoverageMap, opts: PatternOptions) -> Vec<Geometry> {
    match style {
        PatternStyle::Lines => lines::render(map, opts.cell, opts.angle, opts.max_scale),
        PatternStyle::Crosshatch => {
            lines::render_crosshatch(map, opts.cell, opts.angle, opts.max_scale)
        }
        PatternStyle::Ordered => ordered::render(map, opts.cell, opts.bayer_size),
        PatternStyle::FloydSteinberg => diffusion::render(map, opts.cell),
        PatternStyle::Riemersma => diffusion::render_riemersma(map, opts.cell),
        PatternStyle::Atkinson => diffusion::render_atkinson(map, opts.cell),
        PatternStyle::Ramp => glyph::render(map, opts.cell),
        dot => {
            let shape = dot.dot_shape().expect("family match yields a dot style");
            dots::render(map, opts.cell, opts.angle, shape, opts.max_scale)
        }
    }
}
