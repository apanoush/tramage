//! Pattern lattices.
//!
//! Rotated grids map source pixels into a screen rotated by the pattern angle;
//! axis-aligned blocks serve the ordered and error-diffusion patterns, whose
//! thresholds and error propagation are defined in raster order. All three
//! accumulate coverage and expose the mean per cell, so the generators only
//! decide what mark to draw.

use crate::coverage::CoverageMap;

const MIN_CELL: f32 = 0.25;

/// Canvas-to-lattice projection shared by the rotated grids.
#[derive(Clone, Copy, Debug)]
struct Frame {
    origin: [f32; 2],
    cos: f32,
    sin: f32,
}

impl Frame {
    fn new(width: u32, height: u32, angle_deg: f32) -> Self {
        let angle = angle_deg.to_radians();
        let (sin, cos) = angle.sin_cos();
        Self {
            origin: [width as f32 * 0.5, height as f32 * 0.5],
            cos,
            sin,
        }
    }

    /// A canvas point in lattice coordinates, in pixels.
    fn project(&self, x: f32, y: f32) -> (f32, f32) {
        let dx = x - self.origin[0];
        let dy = y - self.origin[1];
        (
            dx * self.cos + dy * self.sin,
            -dx * self.sin + dy * self.cos,
        )
    }

    /// Canvas center of lattice point `(i, j)`, one unit being `step` pixels.
    fn canvas(&self, i: f32, j: f32, step: f32) -> [f32; 2] {
        [
            self.origin[0] + (i * self.cos - j * self.sin) * step,
            self.origin[1] + (i * self.sin + j * self.cos) * step,
        ]
    }
}

/// A rotated square lattice of halftone cells.
pub struct CellGrid {
    pub cell: f32,
    frame: Frame,
    imin: i32,
    jmin: i32,
    ni: usize,
    nj: usize,
    sums: Vec<f32>,
    counts: Vec<u32>,
}

/// One populated cell.
pub struct Cell {
    pub center: [f32; 2],
    pub coverage: f32,
}

impl CellGrid {
    pub fn new(map: &CoverageMap, cell: f32, angle_deg: f32) -> Self {
        let cell = cell.max(MIN_CELL);
        let frame = Frame::new(map.width, map.height, angle_deg);

        let mut imin = i32::MAX;
        let mut imax = i32::MIN;
        let mut jmin = i32::MAX;
        let mut jmax = i32::MIN;
        for [x, y] in corners(map) {
            let (fi, fj) = frame.project(x, y);
            let fi = fi / cell;
            let fj = fj / cell;
            imin = imin.min(fi.floor() as i32 - 1);
            imax = imax.max(fi.floor() as i32 + 1);
            jmin = jmin.min(fj.floor() as i32 - 1);
            jmax = jmax.max(fj.floor() as i32 + 1);
        }
        let ni = (imax - imin + 1).max(1) as usize;
        let nj = (jmax - jmin + 1).max(1) as usize;

        let mut grid = Self {
            cell,
            frame,
            imin,
            jmin,
            ni,
            nj,
            sums: vec![0.0; ni * nj],
            counts: vec![0; ni * nj],
        };
        grid.accumulate(map);
        grid
    }

    fn accumulate(&mut self, map: &CoverageMap) {
        let width = map.width as usize;
        for y in 0..map.height {
            for x in 0..map.width {
                let (fi, fj) = self.frame.project(x as f32 + 0.5, y as f32 + 0.5);
                let ii = (fi / self.cell).floor() as i32 - self.imin;
                let jj = (fj / self.cell).floor() as i32 - self.jmin;
                if ii < 0 || jj < 0 || ii as usize >= self.ni || jj as usize >= self.nj {
                    continue;
                }
                let idx = jj as usize * self.ni + ii as usize;
                self.sums[idx] += map.data[y as usize * width + x as usize];
                self.counts[idx] += 1;
            }
        }
    }

    /// Iterate over cells that received at least one source pixel.
    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        let ni = self.ni;
        (0..self.nj).flat_map(move |j| {
            (0..ni).filter_map(move |i| {
                let idx = j * ni + i;
                let count = self.counts[idx];
                if count == 0 {
                    return None;
                }
                let fi = (self.imin + i as i32) as f32 + 0.5;
                let fj = (self.jmin + j as i32) as f32 + 0.5;
                Some(Cell {
                    center: self.frame.canvas(fi, fj, self.cell),
                    coverage: self.sums[idx] / count as f32,
                })
            })
        })
    }
}

/// Parallel line bands at one angle.
pub struct LineGrid {
    pub spacing: f32,
    frame: Frame,
    kmin: i32,
    sums: Vec<f32>,
    counts: Vec<u32>,
}

impl LineGrid {
    pub fn new(map: &CoverageMap, spacing: f32, angle_deg: f32) -> Self {
        let spacing = spacing.max(MIN_CELL);
        let frame = Frame::new(map.width, map.height, angle_deg);

        let mut kmin = i32::MAX;
        let mut kmax = i32::MIN;
        for [x, y] in corners(map) {
            let (_, t) = frame.project(x, y);
            let k = (t / spacing).floor() as i32;
            kmin = kmin.min(k - 1);
            kmax = kmax.max(k + 1);
        }
        let count = (kmax - kmin + 1).max(1) as usize;
        let mut grid = Self {
            spacing,
            frame,
            kmin,
            sums: vec![0.0; count],
            counts: vec![0; count],
        };
        grid.accumulate(map);
        grid
    }

    fn accumulate(&mut self, map: &CoverageMap) {
        let width = map.width as usize;
        for y in 0..map.height {
            for x in 0..map.width {
                let (_, t) = self.frame.project(x as f32 + 0.5, y as f32 + 0.5);
                let idx = (t / self.spacing).floor() as i32 - self.kmin;
                if idx < 0 || idx as usize >= self.sums.len() {
                    continue;
                }
                let idx = idx as usize;
                self.sums[idx] += map.data[y as usize * width + x as usize];
                self.counts[idx] += 1;
            }
        }
    }

    /// Band origin in canvas coordinates.
    pub fn origin(&self) -> [f32; 2] {
        self.frame.origin
    }

    /// `(sin, cos)` of the screen angle.
    pub fn sin_cos(&self) -> (f32, f32) {
        (self.frame.sin, self.frame.cos)
    }

    /// Iterate over line bands as `(signed normal offset, mean coverage)`.
    pub fn lines(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        (0..self.sums.len()).filter_map(move |idx| {
            let count = self.counts[idx];
            if count == 0 {
                return None;
            }
            let k = self.kmin + idx as i32;
            let t = (k as f32 + 0.5) * self.spacing;
            Some((t, self.sums[idx] / count as f32))
        })
    }
}

/// One axis-aligned block of a coverage map.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub coverage: f32,
}

/// Axis-aligned cells used by the ordered and error-diffusion patterns.
///
/// The values are mutable so error diffusion can carry residuals to later
/// cells; `block` clips the last row and column to the canvas.
pub struct BlockGrid {
    pub cell: f32,
    pub cols: u32,
    pub rows: u32,
    width: f32,
    height: f32,
    values: Vec<f32>,
}

impl BlockGrid {
    pub fn new(map: &CoverageMap, cell: f32) -> Self {
        let cell = cell.max(1.0);
        let cols = (map.width as f32 / cell).ceil().max(1.0) as u32;
        let rows = (map.height as f32 / cell).ceil().max(1.0) as u32;
        Self {
            cell,
            cols,
            rows,
            width: map.width as f32,
            height: map.height as f32,
            values: map.block_average(cell, cols, rows),
        }
    }

    pub fn get(&self, i: u32, j: u32) -> f32 {
        self.values[(j * self.cols + i) as usize]
    }

    pub fn add(&mut self, i: u32, j: u32, delta: f32) {
        self.values[(j * self.cols + i) as usize] += delta;
    }

    pub fn block(&self, i: u32, j: u32) -> Block {
        let x = i as f32 * self.cell;
        let y = j as f32 * self.cell;
        Block {
            x,
            y,
            w: self.cell.min(self.width - x),
            h: self.cell.min(self.height - y),
            coverage: self.get(i, j),
        }
    }
}

fn corners(map: &CoverageMap) -> [[f32; 2]; 4] {
    [
        [0.0, 0.0],
        [map.width as f32, 0.0],
        [0.0, map.height as f32],
        [map.width as f32, map.height as f32],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_map(width: u32, height: u32) -> CoverageMap {
        CoverageMap::new(width, height, vec![1.0; width as usize * height as usize])
    }

    #[test]
    fn axis_aligned_cell_grid_has_expected_count() {
        let map = full_map(16, 16);
        let grid = CellGrid::new(&map, 4.0, 0.0);
        assert_eq!(grid.cells().count(), 16);
    }

    #[test]
    fn cell_centers_are_cell_centered() {
        let map = full_map(8, 8);
        let grid = CellGrid::new(&map, 4.0, 0.0);
        let centers: Vec<_> = grid.cells().map(|c| c.center).collect();
        assert!(centers.contains(&[2.0, 2.0]));
        assert!(centers.contains(&[6.0, 6.0]));
    }

    #[test]
    fn line_grid_reports_full_coverage() {
        let map = full_map(8, 8);
        let grid = LineGrid::new(&map, 2.0, 0.0);
        for (_, cov) in grid.lines() {
            assert!((cov - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn block_grid_clips_the_last_cell_to_the_canvas() {
        let map = full_map(10, 6);
        let grid = BlockGrid::new(&map, 4.0);
        assert_eq!((grid.cols, grid.rows), (3, 2));
        let last = grid.block(2, 1);
        assert_eq!((last.x, last.y), (8.0, 4.0));
        assert_eq!((last.w, last.h), (2.0, 2.0));
        assert!((last.coverage - 1.0).abs() < 1e-6);
    }

    #[test]
    fn block_grid_error_accumulates() {
        let map = full_map(8, 8);
        let mut grid = BlockGrid::new(&map, 4.0);
        grid.add(0, 0, 0.25);
        assert!((grid.get(0, 0) - 1.25).abs() < 1e-6);
    }
}
