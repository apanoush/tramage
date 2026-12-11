//! Floyd-Steinberg error diffusion on a cell grid.
//!
//! Diffusing at cell resolution keeps the SVG shape count manageable while
//! preserving the organic look of error diffusion. Use `cell = 1` for
//! pixel-level fidelity.

use std::collections::VecDeque;

use crate::coverage::CoverageMap;
use crate::shape::Geometry;

use super::grid::BlockGrid;
use super::hilbert;

/// Number of errors Riemersma keeps in its queue.
const RIEMERSMA_QUEUE: usize = 16;

/// Render the diffusion pattern.
pub fn render(map: &CoverageMap, cell: f32) -> Vec<Geometry> {
    let mut grid = BlockGrid::new(map, cell);
    let cols = grid.cols as i32;
    let rows = grid.rows as i32;
    let mut out = Vec::new();
    let mut reverse = false;

    for j in 0..rows {
        let dir: i32 = if reverse { -1 } else { 1 };
        let start = if reverse { cols - 1 } else { 0 };

        for step in 0..cols {
            let i = start + dir * step;
            let value = grid.get(i as u32, j as u32).clamp(0.0, 1.0);
            let on = value > 0.5;
            let error = value - if on { 1.0 } else { 0.0 };

            if on {
                let block = grid.block(i as u32, j as u32);
                if block.w > 0.0 && block.h > 0.0 {
                    out.push(Geometry::Rect {
                        x: block.x,
                        y: block.y,
                        w: block.w,
                        h: block.h,
                    });
                }
            }

            diffuse(&mut grid, i, j, dir, 0, 7.0 / 16.0, error);
            diffuse(&mut grid, i, j, -dir, 1, 3.0 / 16.0, error);
            diffuse(&mut grid, i, j, 0, 1, 5.0 / 16.0, error);
            diffuse(&mut grid, i, j, dir, 1, 1.0 / 16.0, error);
        }
        reverse = !reverse;
    }
    out
}

/// Add `error * weight` to the neighbour at `(i + di, j + dj)` when it exists.
fn diffuse(grid: &mut BlockGrid, i: i32, j: i32, di: i32, dj: i32, weight: f32, error: f32) {
    let ni = i + di;
    let nj = j + dj;
    if ni >= 0 && ni < grid.cols as i32 && nj < grid.rows as i32 {
        grid.add(ni as u32, nj as u32, error * weight);
    }
}

/// Riemersma dithering: diffuse error along a Hilbert curve.
pub fn render_riemersma(map: &CoverageMap, cell: f32) -> Vec<Geometry> {
    let grid = BlockGrid::new(map, cell);
    let mut out = Vec::new();
    let mut errors: VecDeque<f32> = VecDeque::with_capacity(RIEMERSMA_QUEUE);

    hilbert::visit(grid.cols, grid.rows, |i, j| {
        let correction: f32 = errors
            .iter()
            .enumerate()
            .map(|(index, error)| error * 0.5f32.powi(index as i32 + 1))
            .sum();
        let value = (grid.get(i, j) + correction).clamp(0.0, 1.0);
        let on = value > 0.5;
        let error = value - if on { 1.0 } else { 0.0 };
        if on {
            push_rect(&mut out, &grid, i, j);
        }
        errors.push_front(error);
        if errors.len() > RIEMERSMA_QUEUE {
            errors.pop_back();
        }
    });
    out
}

/// Atkinson dithering: diffuse 6/8 of the error to six neighbours.
pub fn render_atkinson(map: &CoverageMap, cell: f32) -> Vec<Geometry> {
    let mut grid = BlockGrid::new(map, cell);
    let cols = grid.cols as i32;
    let rows = grid.rows as i32;
    let mut out = Vec::new();

    for j in 0..rows {
        for i in 0..cols {
            let value = grid.get(i as u32, j as u32).clamp(0.0, 1.0);
            let on = value > 0.5;
            let error = value - if on { 1.0 } else { 0.0 };
            if on {
                push_rect(&mut out, &grid, i as u32, j as u32);
            }
            let share = error / 8.0;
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

fn push_rect(out: &mut Vec<Geometry>, grid: &BlockGrid, i: u32, j: u32) {
    let block = grid.block(i, j);
    if block.w > 0.0 && block.h > 0.0 {
        out.push(Geometry::Rect {
            x: block.x,
            y: block.y,
            w: block.w,
            h: block.h,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_fills_every_cell() {
        let map = CoverageMap::new(8, 8, vec![1.0; 64]);
        // Uniform full coverage can produce slightly fewer than all cells
        // because diffused error pushes later values above 1, never below the
        // threshold.
        assert_eq!(render(&map, 2.0).len(), 16);
    }

    #[test]
    fn white_produces_nothing() {
        let map = CoverageMap::new(8, 8, vec![0.0; 64]);
        assert!(render(&map, 2.0).is_empty());
    }

    #[test]
    fn mid_gray_produces_roughly_half() {
        let map = CoverageMap::new(16, 16, vec![0.5; 256]);
        let shapes = render(&map, 2.0);
        let total = 8 * 8;
        let ratio = shapes.len() as f32 / total as f32;
        assert!((0.35..=0.65).contains(&ratio), "ratio was {ratio}");
    }

    #[test]
    fn riemersma_and_atkinson_handle_extremes() {
        let black = CoverageMap::new(8, 8, vec![1.0; 64]);
        let white = CoverageMap::new(8, 8, vec![0.0; 64]);
        for renderer in [render_riemersma, render_atkinson] {
            assert_eq!(renderer(&black, 2.0).len(), 16);
            assert!(renderer(&white, 2.0).is_empty());
        }
    }

    #[test]
    fn riemersma_and_atkinson_dither_mid_gray() {
        let map = CoverageMap::new(16, 16, vec![0.5; 256]);
        for renderer in [render_riemersma, render_atkinson] {
            let ratio = renderer(&map, 2.0).len() as f32 / 64.0;
            assert!((0.25..=0.75).contains(&ratio), "ratio was {ratio}");
        }
    }
}
