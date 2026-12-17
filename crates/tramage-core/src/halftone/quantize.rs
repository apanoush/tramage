//! Palette quantization with ordered or error-diffusion dithering.
//!
//! The source is reduced to one color per cell from a fixed palette. Cell size
//! is the pixel-block size: `cell = 1` quantizes individual pixels, larger
//! cells produce a coarser pixel-art look.

use std::collections::VecDeque;

use crate::palette::{PaletteName, Quantizer};
use crate::raster::Raster;
use crate::settings::PatternStyle;
use crate::shape::{Geometry, Mark};
use crate::tone::Tone;

use super::PatternOptions;
use super::hilbert;
use super::ordered::bayer_threshold;

/// Number of colors in an auto-derived palette.
const AUTO_COLORS: usize = 16;

/// Number of errors Riemersma keeps in its queue.
const RIEMERSMA_QUEUE: usize = 16;

/// A palette render.
pub fn render(
    style: PatternStyle,
    raster: &Raster,
    tone: &Tone,
    opts: PatternOptions,
    palette: PaletteName,
) -> Vec<Mark> {
    let mut grid = ColorGrid::new(raster, tone, opts.cell);
    let quantizer = if palette == PaletteName::Auto {
        Quantizer::from_colors(grid.values(), AUTO_COLORS)
    } else {
        match Quantizer::new(palette) {
            Some(quantizer) => quantizer,
            None => return Vec::new(),
        }
    };
    match style {
        PatternStyle::Ordered => ordered(&mut grid, &quantizer, opts.bayer_size),
        PatternStyle::FloydSteinberg => floyd_steinberg(&mut grid, &quantizer),
        PatternStyle::Riemersma => riemersma(&grid, &quantizer),
        PatternStyle::Atkinson => atkinson(&mut grid, &quantizer),
        _ => Vec::new(),
    }
}

/// Axis-aligned blocks of tone-adjusted RGB.
struct ColorGrid {
    cell: f32,
    cols: u32,
    rows: u32,
    width: f32,
    height: f32,
    values: Vec<[f32; 3]>,
}

impl ColorGrid {
    fn new(raster: &Raster, tone: &Tone, cell: f32) -> Self {
        let cell = cell.max(1.0);
        let cols = (raster.width as f32 / cell).ceil().max(1.0) as u32;
        let rows = (raster.height as f32 / cell).ceil().max(1.0) as u32;
        let mut values = Vec::with_capacity(cols as usize * rows as usize);
        for j in 0..rows {
            for i in 0..cols {
                let x0 = (i as f32 * cell).floor() as u32;
                let y0 = (j as f32 * cell).floor() as u32;
                let x1 = (((i + 1) as f32 * cell).ceil() as u32).min(raster.width);
                let y1 = (((j + 1) as f32 * cell).ceil() as u32).min(raster.height);
                let mut sum = [0.0f32; 3];
                let mut count = 0u32;
                for y in y0..y1 {
                    for x in x0..x1 {
                        let rgb = raster.rgb_over_white(x, y);
                        for channel in 0..3 {
                            sum[channel] += tone.adjust(rgb[channel]);
                        }
                        count += 1;
                    }
                }
                let count = count.max(1) as f32;
                values.push([sum[0] / count, sum[1] / count, sum[2] / count]);
            }
        }
        Self {
            cell,
            cols,
            rows,
            width: raster.width as f32,
            height: raster.height as f32,
            values,
        }
    }

    fn get(&self, i: u32, j: u32) -> [f32; 3] {
        self.values[(j * self.cols + i) as usize]
    }

    fn values(&self) -> &[[f32; 3]] {
        &self.values
    }

    fn add(&mut self, i: u32, j: u32, delta: [f32; 3]) {
        let value = &mut self.values[(j * self.cols + i) as usize];
        for channel in 0..3 {
            // Keep carried error bounded so a cell the palette cannot reach
            // does not set off a streak of mismatched neighbors.
            value[channel] = (value[channel] + delta[channel]).clamp(-0.5, 1.5);
        }
    }

    fn rect(&self, i: u32, j: u32) -> Geometry {
        let x = i as f32 * self.cell;
        let y = j as f32 * self.cell;
        Geometry::Rect {
            x,
            y,
            w: self.cell.min(self.width - x),
            h: self.cell.min(self.height - y),
        }
    }
}

fn ordered(grid: &mut ColorGrid, quantizer: &Quantizer, matrix_size: u8) -> Vec<Mark> {
    // Spread the color by roughly one palette step so neighboring blocks
    // round to different colors instead of banding.
    let spread = 0.5 / (quantizer.len() as f32).cbrt();
    let mut out = Vec::with_capacity(grid.cols as usize * grid.rows as usize);
    for j in 0..grid.rows {
        for i in 0..grid.cols {
            let offset = (bayer_threshold(i, j, matrix_size) - 0.5) * spread;
            let color = grid.get(i, j);
            let target = [
                (color[0] + offset).clamp(0.0, 1.0),
                (color[1] + offset).clamp(0.0, 1.0),
                (color[2] + offset).clamp(0.0, 1.0),
            ];
            let index = quantizer.nearest(target);
            out.push(Mark {
                geometry: grid.rect(i, j),
                color: quantizer.color(index),
            });
        }
    }
    out
}

fn floyd_steinberg(grid: &mut ColorGrid, quantizer: &Quantizer) -> Vec<Mark> {
    let cols = grid.cols as i32;
    let rows = grid.rows as i32;
    let mut out = Vec::with_capacity(grid.cols as usize * grid.rows as usize);
    let mut reverse = false;

    for j in 0..rows {
        let dir: i32 = if reverse { -1 } else { 1 };
        let start = if reverse { cols - 1 } else { 0 };

        for step in 0..cols {
            let i = start + dir * step;
            let source = grid.get(i as u32, j as u32).map(|v| v.clamp(0.0, 1.0));
            let index = quantizer.nearest(source);
            let chosen = quantizer.unit(index);
            let error = [
                source[0] - chosen[0],
                source[1] - chosen[1],
                source[2] - chosen[2],
            ];
            out.push(Mark {
                geometry: grid.rect(i as u32, j as u32),
                color: quantizer.color(index),
            });

            diffuse(grid, i, j, dir, 0, 7.0 / 16.0, error);
            diffuse(grid, i, j, -dir, 1, 3.0 / 16.0, error);
            diffuse(grid, i, j, 0, 1, 5.0 / 16.0, error);
            diffuse(grid, i, j, dir, 1, 1.0 / 16.0, error);
        }
        reverse = !reverse;
    }
    out
}

fn riemersma(grid: &ColorGrid, quantizer: &Quantizer) -> Vec<Mark> {
    let mut out = Vec::with_capacity(grid.cols as usize * grid.rows as usize);
    let mut errors: VecDeque<[f32; 3]> = VecDeque::with_capacity(RIEMERSMA_QUEUE);

    hilbert::visit(grid.cols, grid.rows, |i, j| {
        let correction = queue_correction(&errors);
        let source = grid.get(i, j);
        let target = [
            (source[0] + correction[0]).clamp(0.0, 1.0),
            (source[1] + correction[1]).clamp(0.0, 1.0),
            (source[2] + correction[2]).clamp(0.0, 1.0),
        ];
        let index = quantizer.nearest(target);
        let chosen = quantizer.unit(index);
        let error = [
            target[0] - chosen[0],
            target[1] - chosen[1],
            target[2] - chosen[2],
        ];
        out.push(Mark {
            geometry: grid.rect(i, j),
            color: quantizer.color(index),
        });
        errors.push_front(error);
        if errors.len() > RIEMERSMA_QUEUE {
            errors.pop_back();
        }
    });
    out
}

fn queue_correction(errors: &VecDeque<[f32; 3]>) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    for (index, error) in errors.iter().enumerate() {
        let weight = 0.5f32.powi(index as i32 + 1);
        for channel in 0..3 {
            sum[channel] += error[channel] * weight;
        }
    }
    sum
}

fn atkinson(grid: &mut ColorGrid, quantizer: &Quantizer) -> Vec<Mark> {
    let cols = grid.cols as i32;
    let rows = grid.rows as i32;
    let mut out = Vec::with_capacity(grid.cols as usize * grid.rows as usize);

    for j in 0..rows {
        for i in 0..cols {
            let source = grid.get(i as u32, j as u32).map(|v| v.clamp(0.0, 1.0));
            let index = quantizer.nearest(source);
            let chosen = quantizer.unit(index);
            let share = [
                (source[0] - chosen[0]) / 8.0,
                (source[1] - chosen[1]) / 8.0,
                (source[2] - chosen[2]) / 8.0,
            ];
            out.push(Mark {
                geometry: grid.rect(i as u32, j as u32),
                color: quantizer.color(index),
            });
            for (di, dj) in [(1, 0), (2, 0), (-1, 1), (0, 1), (1, 1), (0, 2)] {
                let ni = i + di;
                let nj = j + dj;
                if ni >= 0 && ni < cols && nj < rows {
                    grid.add(ni as u32, nj as u32, share);
                }
            }
        }
    }
    out
}

fn diffuse(grid: &mut ColorGrid, i: i32, j: i32, di: i32, dj: i32, weight: f32, error: [f32; 3]) {
    let ni = i + di;
    let nj = j + dj;
    if ni >= 0 && ni < grid.cols as i32 && nj < grid.rows as i32 {
        grid.add(
            ni as u32,
            nj as u32,
            [error[0] * weight, error[1] * weight, error[2] * weight],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgba;

    fn solid(value: u8, size: u32) -> Raster {
        let mut raster = Raster::new(size, size);
        for y in 0..size {
            for x in 0..size {
                raster.set_pixel(x, y, Rgba::rgb(value, value, value));
            }
        }
        raster
    }

    fn options(cell: f32) -> PatternOptions {
        PatternOptions {
            cell,
            angle: 0.0,
            max_scale: 1.0,
            bayer_size: 8,
        }
    }

    #[test]
    fn ink_palette_renders_nothing() {
        let marks = render(
            PatternStyle::Ordered,
            &solid(0, 8),
            &Tone::identity(),
            options(2.0),
            PaletteName::Ink,
        );
        assert!(marks.is_empty());
    }

    #[test]
    fn solid_black_quantizes_to_black() {
        let marks = render(
            PatternStyle::Ordered,
            &solid(0, 8),
            &Tone::identity(),
            options(2.0),
            PaletteName::Mono,
        );
        assert_eq!(marks.len(), 16);
        assert!(marks.iter().all(|mark| mark.color == Rgba::BLACK));
    }

    #[test]
    fn solid_white_quantizes_to_white() {
        let marks = render(
            PatternStyle::FloydSteinberg,
            &solid(255, 8),
            &Tone::identity(),
            options(2.0),
            PaletteName::Mono,
        );
        assert_eq!(marks.len(), 16);
        assert!(marks.iter().all(|mark| mark.color == Rgba::WHITE));
    }

    #[test]
    fn mid_gray_dithers_between_black_and_white() {
        for style in [
            PatternStyle::Ordered,
            PatternStyle::FloydSteinberg,
            PatternStyle::Riemersma,
            PatternStyle::Atkinson,
        ] {
            let marks = render(
                style,
                &solid(128, 16),
                &Tone::identity(),
                options(2.0),
                PaletteName::Mono,
            );
            let white = marks.iter().filter(|m| m.color == Rgba::WHITE).count();
            let ratio = white as f32 / marks.len() as f32;
            assert!((0.3..=0.7).contains(&ratio), "{style} ratio was {ratio}");
        }
    }

    #[test]
    fn every_mark_uses_a_palette_color() {
        let palette = PaletteName::Pico8;
        let allowed: Vec<Rgba> = palette
            .colors()
            .iter()
            .map(|c| Rgba::rgb(c[0], c[1], c[2]))
            .collect();
        let marks = render(
            PatternStyle::FloydSteinberg,
            &solid(100, 8),
            &Tone::identity(),
            options(1.0),
            palette,
        );
        assert!(marks.iter().all(|mark| allowed.contains(&mark.color)));
    }

    #[test]
    fn blocks_cover_the_canvas() {
        let marks = render(
            PatternStyle::Ordered,
            &solid(90, 10),
            &Tone::identity(),
            options(4.0),
            PaletteName::Mono,
        );
        // 3 x 3 blocks, the last row and column clipped to 2 px.
        assert_eq!(marks.len(), 9);
        let last = marks.last().unwrap();
        assert_eq!(
            last.geometry,
            Geometry::Rect {
                x: 8.0,
                y: 8.0,
                w: 2.0,
                h: 2.0
            }
        );
    }

    #[test]
    fn tone_is_applied_before_quantizing() {
        let tone = Tone {
            invert: true,
            ..Tone::identity()
        };
        let marks = render(
            PatternStyle::Ordered,
            &solid(0, 8),
            &tone,
            options(2.0),
            PaletteName::Mono,
        );
        assert!(marks.iter().all(|mark| mark.color == Rgba::WHITE));
    }

    #[test]
    fn auto_palette_is_derived_and_deterministic() {
        let options = options(2.0);
        let first = render(
            PatternStyle::Ordered,
            &solid(100, 16),
            &Tone::identity(),
            options,
            PaletteName::Auto,
        );
        let second = render(
            PatternStyle::Ordered,
            &solid(100, 16),
            &Tone::identity(),
            options,
            PaletteName::Auto,
        );
        assert!(!first.is_empty());
        assert_eq!(first, second);
        // A gray source derives gray colors only.
        assert!(
            first
                .iter()
                .all(|mark| mark.color.r == mark.color.g && mark.color.g == mark.color.b)
        );
    }
}
