//! Hilbert-curve traversal for Riemersma dithering.
//!
//! Riemersma diffuses error along a space-filling curve so neighbouring cells
//! stay spatially close. The curve is generated over the next power-of-two
//! square and points outside the grid are skipped, which avoids storing an
//! ordering vector.

/// Visit every cell of a `cols` x `rows` grid once, in Hilbert-curve order.
pub fn visit(cols: u32, rows: u32, mut visit: impl FnMut(u32, u32)) {
    if cols == 0 || rows == 0 {
        return;
    }
    let size = cols.max(rows).next_power_of_two() as u64;
    for distance in 0..size * size {
        let (x, y) = point(size, distance);
        if x < cols && y < rows {
            visit(x, y);
        }
    }
}

/// Map a position on the curve to a point in a `size` x `size` square.
fn point(size: u64, distance: u64) -> (u32, u32) {
    let mut x = 0u64;
    let mut y = 0u64;
    let mut t = distance;
    let mut step = 1u64;
    while step < size {
        let rx = 1 & (t / 2);
        let ry = 1 & (t ^ rx);
        rotate(step, &mut x, &mut y, rx, ry);
        x += step * rx;
        y += step * ry;
        t /= 4;
        step *= 2;
    }
    (x as u32, y as u32)
}

fn rotate(size: u64, x: &mut u64, y: &mut u64, rx: u64, ry: u64) {
    if ry == 0 {
        if rx == 1 {
            *x = size - 1 - *x;
            *y = size - 1 - *y;
        }
        std::mem::swap(x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(cols: u32, rows: u32) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        visit(cols, rows, |x, y| out.push((x, y)));
        out
    }

    #[test]
    fn visits_every_cell_once() {
        for (cols, rows) in [(1, 1), (2, 2), (3, 5), (8, 8), (5, 2)] {
            let points = order(cols, rows);
            assert_eq!(points.len(), (cols * rows) as usize, "{cols}x{rows}");
            let mut sorted = points.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), points.len(), "{cols}x{rows} duplicated");
        }
    }

    #[test]
    fn consecutive_points_are_adjacent() {
        let points = order(8, 8);
        for pair in points.windows(2) {
            let dx = pair[0].0.abs_diff(pair[1].0);
            let dy = pair[0].1.abs_diff(pair[1].1);
            assert_eq!(dx + dy, 1, "{:?} -> {:?}", pair[0], pair[1]);
        }
    }

    #[test]
    fn empty_grid_visits_nothing() {
        assert!(order(0, 4).is_empty());
        assert!(order(4, 0).is_empty());
    }
}
