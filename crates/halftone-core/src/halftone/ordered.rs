//! Clustered ordered (Bayer) dithering.
//!
//! Each `cell x cell` block is compared against a threshold from a Bayer
//! matrix. A passing block becomes a filled rectangle. This is the vector
//! analogue of ordered dithering and keeps the shape count bounded by the
//! number of blocks.

use crate::coverage::CoverageMap;
use crate::shape::Geometry;

use super::grid::BlockGrid;

const BAYER4: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

const BAYER8: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// Threshold in `0..1` for block `(i, j)` from the requested Bayer matrix.
pub(crate) fn bayer_threshold(i: u32, j: u32, matrix_size: u8) -> f32 {
    if matrix_size != 4 {
        (BAYER8[(j % 8) as usize][(i % 8) as usize] as f32 + 0.5) / 64.0
    } else {
        (BAYER4[(j % 4) as usize][(i % 4) as usize] as f32 + 0.5) / 16.0
    }
}

/// Render the ordered dither.
pub fn render(map: &CoverageMap, cell: f32, matrix_size: u8) -> Vec<Geometry> {
    let grid = BlockGrid::new(map, cell);
    let mut out = Vec::new();

    for j in 0..grid.rows {
        for i in 0..grid.cols {
            if grid.get(i, j) > bayer_threshold(i, j, matrix_size) {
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
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_produces_nothing() {
        let map = CoverageMap::new(16, 16, vec![0.0; 256]);
        assert!(render(&map, 4.0, 8).is_empty());
    }

    #[test]
    fn black_produces_one_rect_per_block() {
        let map = CoverageMap::new(16, 16, vec![1.0; 256]);
        assert_eq!(render(&map, 4.0, 8).len(), 16);
    }

    #[test]
    fn matrix_size_changes_pattern() {
        let map = CoverageMap::new(16, 16, vec![0.4; 256]);
        let four = render(&map, 4.0, 4);
        let eight = render(&map, 4.0, 8);
        assert!(!four.is_empty());
        assert!(!eight.is_empty());
    }
}
