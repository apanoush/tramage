//! Glyph (ASCII-art) rendering.
//!
//! Each cell maps to a glyph from a density ramp. Glyphs are outlined from a
//! bundled font and emitted as vector paths, so the SVG is self-contained: the
//! viewer does not need the font. Cell height is twice the width, matching a
//! terminal cell.

use std::collections::HashMap;
use std::sync::OnceLock;

use ttf_parser::{Face, OutlineBuilder};

use crate::coverage::CoverageMap;
use crate::shape::Shape;

const FONT: &[u8] = include_bytes!("../../assets/JetBrainsMono-Bold.ttf");

/// Light-to-dense ramp. Print ink is dark, so a dark source maps to a dense
/// glyph.
const RAMP: &str = " .:-=+*#%@";

/// Line segments per quadratic or cubic curve.
const CURVE_STEPS: usize = 6;

/// A glyph outline in font units, one point list per closed contour.
type Outline = Vec<Vec<[f32; 2]>>;

struct FontData {
    outlines: HashMap<char, Outline>,
    /// Advance width in font units, used to scale a glyph to the cell width.
    advance: f32,
    /// Ascender in font units, used to place the baseline.
    ascent: f32,
}

static FONT_DATA: OnceLock<FontData> = OnceLock::new();

/// Render one glyph per cell.
pub fn render(map: &CoverageMap, cell: f32) -> Vec<Shape> {
    let font = font_data();
    let ramp: Vec<char> = RAMP.chars().collect();
    let cell = cell.max(1.0);
    let height = cell * 2.0;
    let cols = (map.width as f32 / cell).ceil().max(1.0) as u32;
    let rows = (map.height as f32 / height).ceil().max(1.0) as u32;
    let mut out = Vec::new();

    for j in 0..rows {
        for i in 0..cols {
            let x = i as f32 * cell;
            let y = j as f32 * height;
            let w = cell.min(map.width as f32 - x);
            let h = height.min(map.height as f32 - y);
            if w <= 0.0 || h <= 0.0 {
                continue;
            }
            let coverage = map.average(x, y, w, h).clamp(0.0, 1.0);
            let index = (coverage * (ramp.len() - 1) as f32).round() as usize;
            let glyph = ramp.get(index).copied().unwrap_or(' ');
            if glyph == ' ' {
                continue;
            }
            let Some(outline) = font.outlines.get(&glyph) else {
                continue;
            };
            let scale = cell / font.advance;
            let baseline = y + font.ascent * scale;
            let subpaths: Vec<Vec<[f32; 2]>> = outline
                .iter()
                .map(|contour| {
                    contour
                        .iter()
                        .map(|[px, py]| [x + px * scale, baseline - py * scale])
                        .collect()
                })
                .collect();
            if !subpaths.is_empty() {
                out.push(Shape::Path(subpaths));
            }
        }
    }
    out
}

fn font_data() -> &'static FontData {
    FONT_DATA.get_or_init(|| {
        let Ok(face) = Face::parse(FONT, 0) else {
            return FontData {
                outlines: HashMap::new(),
                advance: 600.0,
                ascent: 800.0,
            };
        };
        let mut outlines = HashMap::new();
        for glyph in RAMP.chars().filter(|glyph| *glyph != ' ') {
            let Some(id) = face.glyph_index(glyph) else {
                continue;
            };
            let mut builder = Flattener::default();
            if face.outline_glyph(id, &mut builder).is_some() {
                outlines.insert(glyph, builder.finish());
            }
        }
        // The font is monospaced, so one advance fits every glyph.
        let advance = face
            .glyph_index('M')
            .and_then(|id| face.glyph_hor_advance(id))
            .map(|advance| advance as f32)
            .unwrap_or(600.0);
        FontData {
            outlines,
            advance,
            ascent: face.ascender() as f32,
        }
    })
}

/// Flattens font outlines to polylines, since [`Shape::Path`] holds points.
#[derive(Default)]
struct Flattener {
    subpaths: Vec<Vec<[f32; 2]>>,
    current: Vec<[f32; 2]>,
    cursor: [f32; 2],
}

impl Flattener {
    fn finish(mut self) -> Outline {
        self.flush();
        self.subpaths
    }

    fn flush(&mut self) {
        if self.current.len() > 1 {
            self.subpaths.push(std::mem::take(&mut self.current));
        } else {
            self.current.clear();
        }
    }

    fn push(&mut self, x: f32, y: f32) {
        // Drop points that are effectively where the previous one is; flattened
        // curves often produce several.
        if let Some(last) = self.current.last() {
            if (last[0] - x).abs() < 0.01 && (last[1] - y).abs() < 0.01 {
                self.cursor = [x, y];
                return;
            }
        }
        self.cursor = [x, y];
        self.current.push([x, y]);
    }
}

impl OutlineBuilder for Flattener {
    fn move_to(&mut self, x: f32, y: f32) {
        self.flush();
        self.cursor = [x, y];
        self.current.push([x, y]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.push(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let [x0, y0] = self.cursor;
        for step in 1..=CURVE_STEPS {
            let t = step as f32 / CURVE_STEPS as f32;
            let mt = 1.0 - t;
            let px = mt * mt * x0 + 2.0 * mt * t * x1 + t * t * x;
            let py = mt * mt * y0 + 2.0 * mt * t * y1 + t * t * y;
            self.push(px, py);
        }
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let [x0, y0] = self.cursor;
        for step in 1..=CURVE_STEPS {
            let t = step as f32 / CURVE_STEPS as f32;
            let mt = 1.0 - t;
            let px =
                mt * mt * mt * x0 + 3.0 * mt * mt * t * x1 + 3.0 * mt * t * t * x2 + t * t * t * x;
            let py =
                mt * mt * mt * y0 + 3.0 * mt * mt * t * y1 + 3.0 * mt * t * t * y2 + t * t * t * y;
            self.push(px, py);
        }
    }

    fn close(&mut self) {
        self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(value: f32, size: u32) -> CoverageMap {
        CoverageMap::new(size, size, vec![value; (size * size) as usize])
    }

    #[test]
    fn every_cell_uses_a_two_to_one_aspect() {
        let shapes = render(&map(1.0, 16), 4.0);
        // 4 columns x 2 rows, not 4 x 4.
        assert_eq!(shapes.len(), 8);
    }

    #[test]
    fn white_produces_no_glyphs() {
        assert!(render(&map(0.0, 16), 4.0).is_empty());
    }

    #[test]
    fn dark_and_mid_tone_produce_paths() {
        for coverage in [0.5, 1.0] {
            let shapes = render(&map(coverage, 16), 4.0);
            assert!(!shapes.is_empty(), "coverage {coverage}");
            assert!(shapes.iter().all(|shape| matches!(shape, Shape::Path(_))));
        }
    }

    #[test]
    fn glyphs_stay_inside_their_cell_width() {
        let shapes = render(&map(1.0, 16), 8.0);
        for shape in shapes {
            let (min_x, _, max_x, _) = shape.bounds();
            assert!(min_x >= 0.0);
            assert!(max_x <= 16.0);
        }
    }

    #[test]
    fn zero_sized_map_produces_no_glyphs() {
        let empty = CoverageMap::new(0, 0, Vec::new());
        assert!(render(&empty, 4.0).is_empty());
    }

    #[test]
    fn flattener_deduplicates_points_and_flattens_curves() {
        let mut flattener = Flattener::default();
        flattener.move_to(0.0, 0.0);
        flattener.line_to(0.0, 0.0);
        flattener.curve_to(1.0, 2.0, 3.0, 4.0, 5.0, 6.0);
        flattener.quad_to(4.0, 3.0, 2.0, 1.0);
        flattener.close();
        let outline = flattener.finish();
        assert_eq!(outline.len(), 1);
        assert!(outline[0].len() > 2);
    }

    #[test]
    fn flattener_drops_a_single_point_contour() {
        let mut flattener = Flattener::default();
        flattener.move_to(1.0, 2.0);
        flattener.close();
        assert!(flattener.finish().is_empty());
    }
}
