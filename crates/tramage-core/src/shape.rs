//! Vector primitives produced by the halftone algorithms.

use crate::color::Rgba;

/// A single filled vector primitive in canvas coordinates.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Ellipse {
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        rotation_deg: f32,
    },
    Polygon(Vec<[f32; 2]>),
    /// Filled path with one or more closed subpaths, using the even-odd rule so
    /// counters such as the hole in `o` stay empty.
    Path(Vec<Vec<[f32; 2]>>),
}

impl Shape {
    /// Bounding box as `(min_x, min_y, max_x, max_y)`.
    ///
    /// Ellipses account for their rotation, so the box always contains the
    /// whole primitive.
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        match self {
            Self::Circle { cx, cy, r } => (cx - r, cy - r, cx + r, cy + r),
            Self::Rect { x, y, w, h } => (*x, *y, x + w, y + h),
            Self::Ellipse {
                cx,
                cy,
                rx,
                ry,
                rotation_deg,
            } => {
                let (sin, cos) = rotation_deg.to_radians().sin_cos();
                let x = ((rx * cos).powi(2) + (ry * sin).powi(2)).sqrt();
                let y = ((rx * sin).powi(2) + (ry * cos).powi(2)).sqrt();
                (cx - x, cy - y, cx + x, cy + y)
            }
            Self::Polygon(points) => {
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for [x, y] in points {
                    min_x = min_x.min(*x);
                    min_y = min_y.min(*y);
                    max_x = max_x.max(*x);
                    max_y = max_y.max(*y);
                }
                (min_x, min_y, max_x, max_y)
            }
            Self::Path(subpaths) => {
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for [x, y] in subpaths.iter().flatten() {
                    min_x = min_x.min(*x);
                    min_y = min_y.min(*y);
                    max_x = max_x.max(*x);
                    max_y = max_y.max(*y);
                }
                if min_x.is_finite() {
                    (min_x, min_y, max_x, max_y)
                } else {
                    (0.0, 0.0, 0.0, 0.0)
                }
            }
        }
    }

    /// A copy moved by `(dx, dy)`.
    pub fn translated(&self, dx: f32, dy: f32) -> Self {
        match self {
            Self::Circle { cx, cy, r } => Self::Circle {
                cx: cx + dx,
                cy: cy + dy,
                r: *r,
            },
            Self::Rect { x, y, w, h } => Self::Rect {
                x: x + dx,
                y: y + dy,
                w: *w,
                h: *h,
            },
            Self::Ellipse {
                cx,
                cy,
                rx,
                ry,
                rotation_deg,
            } => Self::Ellipse {
                cx: cx + dx,
                cy: cy + dy,
                rx: *rx,
                ry: *ry,
                rotation_deg: *rotation_deg,
            },
            Self::Polygon(points) => {
                Self::Polygon(points.iter().map(|[x, y]| [x + dx, y + dy]).collect())
            }
            Self::Path(subpaths) => Self::Path(
                subpaths
                    .iter()
                    .map(|subpath| subpath.iter().map(|[x, y]| [x + dx, y + dy]).collect())
                    .collect(),
            ),
        }
    }
}

/// A group of shapes sharing one ink color.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: String,
    pub color: Rgba,
    pub shapes: Vec<Shape>,
}

impl Layer {
    pub fn new(name: impl Into<String>, color: Rgba, shapes: Vec<Shape>) -> Self {
        Self {
            name: name.into(),
            color,
            shapes,
        }
    }
}

/// A single filled primitive together with the color of its ink.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub shape: Shape,
    pub color: Rgba,
}

/// Group marks into one layer per color, in first-seen order.
///
/// Palette patterns pick a color per cell, so a render can contain several
/// inks at once. The SVG writer paints one group per layer, which keeps the
/// output compact: shapes inherit the group's fill.
pub fn layers_from_marks(marks: Vec<Mark>) -> Vec<Layer> {
    let mut layers: Vec<Layer> = Vec::new();
    for mark in marks {
        match layers.iter_mut().find(|layer| layer.color == mark.color) {
            Some(layer) => layer.shapes.push(mark.shape),
            None => {
                let name = format!("ink-{}", mark.color.to_rgb_hex().trim_start_matches('#'));
                layers.push(Layer::new(name, mark.color, vec![mark.shape]));
            }
        }
    }
    layers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_bounds_are_centered_on_the_radius() {
        let circle = Shape::Circle {
            cx: 10.0,
            cy: 20.0,
            r: 5.0,
        };
        assert_eq!(circle.bounds(), (5.0, 15.0, 15.0, 25.0));
    }

    #[test]
    fn ellipse_bounds_follow_the_rotation() {
        let ellipse = Shape::Ellipse {
            cx: 10.0,
            cy: 10.0,
            rx: 10.0,
            ry: 5.0,
            rotation_deg: 90.0,
        };
        let (min_x, min_y, max_x, max_y) = ellipse.bounds();
        assert!((min_x - 5.0).abs() < 1e-4, "{min_x}");
        assert!((max_x - 15.0).abs() < 1e-4, "{max_x}");
        assert!((min_y - 0.0).abs() < 1e-4, "{min_y}");
        assert!((max_y - 20.0).abs() < 1e-4, "{max_y}");
    }

    #[test]
    fn polygon_bounds_use_the_extremes() {
        let polygon = Shape::Polygon(vec![[1.0, 2.0], [4.0, 0.5], [2.0, 6.0]]);
        assert_eq!(polygon.bounds(), (1.0, 0.5, 4.0, 6.0));
    }

    #[test]
    fn translation_moves_every_variant() {
        let circle = Shape::Circle {
            cx: 1.0,
            cy: 2.0,
            r: 3.0,
        };
        assert_eq!(
            circle.translated(10.0, -1.0),
            Shape::Circle {
                cx: 11.0,
                cy: 1.0,
                r: 3.0
            }
        );
        let ellipse = Shape::Ellipse {
            cx: 1.0,
            cy: 2.0,
            rx: 3.0,
            ry: 4.0,
            rotation_deg: 30.0,
        };
        assert_eq!(
            ellipse.translated(-1.0, 1.0),
            Shape::Ellipse {
                cx: 0.0,
                cy: 3.0,
                rx: 3.0,
                ry: 4.0,
                rotation_deg: 30.0
            }
        );
        let polygon = Shape::Polygon(vec![[1.0, 2.0], [3.0, 4.0]]);
        assert_eq!(
            polygon.translated(2.0, 3.0),
            Shape::Polygon(vec![[3.0, 5.0], [5.0, 7.0]])
        );
    }

    #[test]
    fn marks_group_into_one_layer_per_color() {
        let black = Shape::Circle {
            cx: 0.0,
            cy: 0.0,
            r: 1.0,
        };
        let white = Shape::Rect {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        };
        let layers = layers_from_marks(vec![
            Mark {
                shape: black.clone(),
                color: Rgba::BLACK,
            },
            Mark {
                shape: white.clone(),
                color: Rgba::WHITE,
            },
            Mark {
                shape: black,
                color: Rgba::BLACK,
            },
        ]);
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].color, Rgba::BLACK);
        assert_eq!(layers[0].shapes.len(), 2);
        assert_eq!(layers[0].name, "ink-000000");
        assert_eq!(layers[1].color, Rgba::WHITE);
        assert_eq!(layers[1].shapes.len(), 1);
    }

    #[test]
    fn path_bounds_cover_every_subpath() {
        let path = Shape::Path(vec![
            vec![[1.0, 2.0], [3.0, 4.0]],
            vec![[-1.0, 5.0], [2.0, 0.0]],
        ]);
        assert_eq!(path.bounds(), (-1.0, 0.0, 3.0, 5.0));
    }

    #[test]
    fn path_translation_moves_every_point() {
        let path = Shape::Path(vec![vec![[1.0, 2.0], [3.0, 4.0]]]);
        assert_eq!(
            path.translated(1.0, -1.0),
            Shape::Path(vec![vec![[2.0, 1.0], [4.0, 3.0]]])
        );
    }

    #[test]
    fn rect_bounds_and_translation_use_the_origin_and_size() {
        let rect = Shape::Rect {
            x: 2.0,
            y: 3.0,
            w: 10.0,
            h: 4.0,
        };
        assert_eq!(rect.bounds(), (2.0, 3.0, 12.0, 7.0));
        assert_eq!(
            rect.translated(-1.0, 5.0),
            Shape::Rect {
                x: 1.0,
                y: 8.0,
                w: 10.0,
                h: 4.0
            }
        );
    }

    #[test]
    fn empty_path_bounds_collapse_to_zero() {
        assert_eq!(Shape::Path(Vec::new()).bounds(), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(Shape::Path(vec![Vec::new()]).bounds(), (0.0, 0.0, 0.0, 0.0));
    }
}
