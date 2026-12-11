//! SVG document model and writer.
//!
//! The writer is deliberately small and dependency free: halftone output only
//! needs circles, rectangles, ellipses and polygons.

use std::fmt::Write as _;

use crate::color::Rgba;
use crate::shape::{Geometry, Layer};

/// A complete SVG document.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgDoc {
    pub width: u32,
    pub height: u32,
    /// Background rectangle. Skipped when fully transparent.
    pub background: Rgba,
    pub layers: Vec<Layer>,
}

impl SvgDoc {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            background: Rgba::TRANSPARENT,
            layers: Vec::new(),
        }
    }

    pub fn shape_count(&self) -> usize {
        self.layers.iter().map(|l| l.shapes.len()).sum()
    }

    /// Bounding box of every ink shape as `(min_x, min_y, max_x, max_y)`.
    ///
    /// Returns `None` when the document contains no shapes. Non-finite bounds
    /// are ignored.
    pub fn ink_bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let mut bounds: Option<(f32, f32, f32, f32)> = None;
        for layer in &self.layers {
            for shape in &layer.shapes {
                let (x0, y0, x1, y1) = shape.bounds();
                if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite() {
                    continue;
                }
                bounds = Some(match bounds {
                    Some((bx0, by0, bx1, by1)) => {
                        (bx0.min(x0), by0.min(y0), bx1.max(x1), by1.max(y1))
                    }
                    None => (x0, y0, x1, y1),
                });
            }
        }
        bounds
    }

    /// Crop the document to the ink bounding box, expanded by `margin`.
    ///
    /// The ink box is clamped to the current canvas first so the crop never
    /// enlarges the rendered content; the margin may extend past the original
    /// canvas. Documents without ink are returned unchanged.
    pub fn cropped(&self, margin: f32) -> Self {
        let Some((x0, y0, x1, y1)) = self.ink_bounds() else {
            return self.clone();
        };
        let x0 = x0.max(0.0);
        let y0 = y0.max(0.0);
        let x1 = x1.min(self.width as f32);
        let y1 = y1.min(self.height as f32);
        if x1 <= x0 || y1 <= y0 {
            return self.clone();
        }
        let margin = if margin.is_finite() {
            margin.max(0.0)
        } else {
            0.0
        };
        let (x0, y0, x1, y1) = (x0 - margin, y0 - margin, x1 + margin, y1 + margin);
        let width = (x1 - x0).ceil().max(1.0) as u32;
        let height = (y1 - y0).ceil().max(1.0) as u32;
        let dx = -x0;
        let dy = -y0;
        let layers = self
            .layers
            .iter()
            .map(|layer| Layer {
                name: layer.name.clone(),
                color: layer.color,
                shapes: layer
                    .shapes
                    .iter()
                    .map(|shape| shape.translated(dx, dy))
                    .collect(),
            })
            .collect();
        Self {
            width,
            height,
            background: self.background,
            layers,
        }
    }

    /// Serialize to an SVG string.
    pub fn to_svg(&self) -> String {
        let mut out = String::with_capacity(self.shape_count() * 48 + 512);
        out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        let _ = writeln!(
            out,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" shape-rendering=\"geometricPrecision\">",
            w = self.width,
            h = self.height,
        );

        if !self.background.is_transparent() {
            let _ = writeln!(
                out,
                "  <rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"{}/>",
                self.width,
                self.height,
                self.background.to_rgb_hex(),
                opacity_attr(self.background, "fill-opacity"),
            );
        }

        for layer in &self.layers {
            if layer.shapes.is_empty() {
                continue;
            }
            let _ = writeln!(
                out,
                "  <g id=\"{}\" fill=\"{}\"{}>",
                escape_id(&layer.name),
                layer.color.to_rgb_hex(),
                opacity_attr(layer.color, "fill-opacity"),
            );
            for shape in &layer.shapes {
                write_shape(&mut out, shape);
            }
            out.push_str("  </g>\n");
        }

        out.push_str("</svg>\n");
        out
    }
}

fn opacity_attr(color: Rgba, attr: &str) -> String {
    if color.a == 255 {
        String::new()
    } else {
        format!(" {attr}=\"{:.3}\"", color.alpha_f32())
    }
}

fn write_shape(out: &mut String, shape: &Geometry) {
    match shape {
        Geometry::Circle { cx, cy, r } => {
            let _ = writeln!(
                out,
                "    <circle cx=\"{}\" cy=\"{}\" r=\"{}\"/>",
                num(*cx),
                num(*cy),
                num(*r)
            );
        }
        Geometry::Rect { x, y, w, h } => {
            let _ = writeln!(
                out,
                "    <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
                num(*x),
                num(*y),
                num(*w),
                num(*h)
            );
        }
        Geometry::Ellipse {
            cx,
            cy,
            rx,
            ry,
            rotation_deg,
        } => {
            let _ = writeln!(
                out,
                "    <ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" transform=\"rotate({} {} {})\"/>",
                num(*cx),
                num(*cy),
                num(*rx),
                num(*ry),
                num(*rotation_deg),
                num(*cx),
                num(*cy)
            );
        }
        Geometry::Polygon(points) => {
            out.push_str("    <polygon points=\"");
            for (i, [x, y]) in points.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                let _ = write!(out, "{},{}", num(*x), num(*y));
            }
            out.push_str("\"/>\n");
        }
        Geometry::Path(subpaths) => {
            let mut data = String::new();
            for subpath in subpaths {
                if subpath.is_empty() {
                    continue;
                }
                if !data.is_empty() {
                    data.push(' ');
                }
                let _ = write!(data, "M {},{}", num(subpath[0][0]), num(subpath[0][1]));
                for [x, y] in &subpath[1..] {
                    let _ = write!(data, " L {},{}", num(*x), num(*y));
                }
                data.push_str(" Z");
            }
            let _ = writeln!(out, "    <path fill-rule=\"evenodd\" d=\"{data}\"/>");
        }
    }
}

/// Format a coordinate with at most two decimals and no trailing zeros.
pub fn num(value: f32) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-0" {
        "0".to_string()
    } else {
        text.to_string()
    }
}

fn escape_id(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_numbers_compactly() {
        assert_eq!(num(10.0), "10");
        assert_eq!(num(0.5), "0.5");
        assert_eq!(num(-0.001), "0");
        assert_eq!(num(1.234), "1.23");
    }

    #[test]
    fn writes_transparent_background_without_rect() {
        let mut doc = SvgDoc::new(10, 20);
        doc.layers.push(Layer::new(
            "ink",
            Rgba::BLACK,
            vec![Geometry::Circle {
                cx: 5.0,
                cy: 5.0,
                r: 2.0,
            }],
        ));
        let svg = doc.to_svg();
        assert!(svg.contains("viewBox=\"0 0 10 20\""));
        assert!(!svg.contains("<rect x=\"0\" y=\"0\""));
        assert!(svg.contains("<circle cx=\"5\" cy=\"5\" r=\"2\"/>"));
    }

    #[test]
    fn writes_background_when_opaque() {
        let mut doc = SvgDoc::new(4, 4);
        doc.background = Rgba::WHITE;
        assert!(doc.to_svg().contains("fill=\"#ffffff\""));
    }

    #[test]
    fn writes_paths_with_even_odd_fill() {
        let mut doc = SvgDoc::new(10, 10);
        doc.layers.push(Layer::new(
            "ink",
            Rgba::BLACK,
            vec![Geometry::Path(vec![
                vec![[1.0, 1.0], [2.0, 1.0], [2.0, 2.0]],
                vec![[3.0, 3.0], [4.0, 3.0]],
            ])],
        ));
        let svg = doc.to_svg();
        assert!(
            svg.contains("<path fill-rule=\"evenodd\" d=\"M 1,1 L 2,1 L 2,2 Z M 3,3 L 4,3 Z\"/>"),
            "{svg}"
        );
    }

    fn circle(cx: f32, cy: f32, r: f32) -> Geometry {
        Geometry::Circle { cx, cy, r }
    }

    #[test]
    fn crops_to_the_ink_bounds_with_margin() {
        let mut doc = SvgDoc::new(100, 100);
        doc.layers.push(Layer::new(
            "ink",
            Rgba::BLACK,
            vec![circle(20.0, 30.0, 10.0)],
        ));
        let cropped = doc.cropped(5.0);
        assert_eq!((cropped.width, cropped.height), (30, 30));
        assert_eq!(cropped.layers[0].shapes[0], circle(15.0, 15.0, 10.0));
    }

    #[test]
    fn crops_across_layers() {
        let mut doc = SvgDoc::new(100, 100);
        doc.layers.push(Layer::new(
            "cyan",
            Rgba::rgb(0, 174, 239),
            vec![circle(20.0, 20.0, 5.0)],
        ));
        doc.layers.push(Layer::new(
            "black",
            Rgba::BLACK,
            vec![circle(80.0, 80.0, 5.0)],
        ));
        let cropped = doc.cropped(0.0);
        assert_eq!((cropped.width, cropped.height), (70, 70));
        assert_eq!(cropped.layers[0].shapes[0], circle(5.0, 5.0, 5.0));
        assert_eq!(cropped.layers[1].shapes[0], circle(65.0, 65.0, 5.0));
    }

    #[test]
    fn crop_keeps_the_background() {
        let mut doc = SvgDoc::new(100, 100);
        doc.background = Rgba::WHITE;
        doc.layers.push(Layer::new(
            "ink",
            Rgba::BLACK,
            vec![circle(50.0, 50.0, 10.0)],
        ));
        let cropped = doc.cropped(0.0);
        assert_eq!(cropped.background, Rgba::WHITE);
        assert!(cropped.to_svg().contains("width=\"20\" height=\"20\""));
    }

    #[test]
    fn empty_documents_are_not_cropped() {
        let doc = SvgDoc::new(10, 20);
        let cropped = doc.cropped(4.0);
        assert_eq!((cropped.width, cropped.height), (10, 20));
        assert!(cropped.layers.is_empty());
    }

    #[test]
    fn crop_clamps_ink_to_the_canvas() {
        let mut doc = SvgDoc::new(100, 100);
        doc.layers
            .push(Layer::new("ink", Rgba::BLACK, vec![circle(0.0, 0.0, 10.0)]));
        let cropped = doc.cropped(0.0);
        assert_eq!((cropped.width, cropped.height), (10, 10));
        // The dot still extends past the new canvas on the top-left, exactly as
        // it was clipped by the original one.
        assert_eq!(cropped.layers[0].shapes[0], circle(0.0, 0.0, 10.0));
    }
}
