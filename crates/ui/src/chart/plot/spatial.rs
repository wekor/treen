//! Small plots use a sorted stripe. Dense clouds use a bounded screen-space grid.
use gpui::*;
pub(super) type Marker = (Point<Pixels>, usize, usize);
const RADIUS: Pixels = px(8.);
const EMPTY: u32 = u32::MAX;
pub(super) struct SpatialIndex {
    points: Vec<Marker>,
    grid: Option<Grid>,
}
struct Grid {
    origin: Point<Pixels>,
    cell: Pixels,
    columns: usize,
    rows: usize,
    heads: Vec<u32>,
    next: Vec<u32>,
}
impl Grid {
    fn cell(&self, p: Point<Pixels>) -> (usize, usize) {
        let column = ((p.x - self.origin.x) / self.cell) as usize;
        let row = ((p.y - self.origin.y) / self.cell) as usize;
        (column.min(self.columns - 1), row.min(self.rows - 1))
    }
}
impl SpatialIndex {
    pub(super) fn new(mut points: Vec<Marker>, bounds: Bounds<Pixels>) -> Self {
        if points.len() < 512 || points.len() >= EMPTY as usize {
            points.sort_by_key(|p| p.0.x);
            return Self { points, grid: None };
        }
        let cell = (RADIUS * 2.).max(bounds.size.width.max(bounds.size.height) / 256.);
        let columns = (bounds.size.width / cell) as usize + 1;
        let rows = (bounds.size.height / cell) as usize + 1;
        let mut grid = Grid {
            origin: bounds.origin,
            cell,
            columns,
            rows,
            heads: vec![EMPTY; columns * rows],
            next: Vec::with_capacity(points.len()),
        };
        for (i, p) in points.iter().enumerate() {
            let (x, y) = grid.cell(p.0);
            grid.next
                .push(std::mem::replace(&mut grid.heads[y * columns + x], i as u32));
        }
        Self {
            points,
            grid: Some(grid),
        }
    }
    pub(super) fn nearest(&self, at: Point<Pixels>) -> Option<(usize, Option<usize>)> {
        let mut result = None;
        let mut distance = 64.;
        let mut consider = |&(center, row, slot): &Marker| {
            let d = f32::from(center.x - at.x).powi(2) + f32::from(center.y - at.y).powi(2);
            if d < distance
                || (d == distance
                    && result.is_none_or(|(r, s)| (Some(slot), std::cmp::Reverse(row)) > (s, std::cmp::Reverse(r))))
            {
                result = Some((row, Some(slot)));
                distance = d;
            }
        };
        if let Some(g) = &self.grid {
            let delta = point(RADIUS, RADIUS);
            let (left, top) = g.cell(at - delta);
            let (right, bottom) = g.cell(at + delta);
            for y in top..=bottom {
                for x in left..=right {
                    let mut i = g.heads[y * g.columns + x];
                    while i != EMPTY {
                        consider(&self.points[i as usize]);
                        i = g.next[i as usize];
                    }
                }
            }
        } else {
            let first = self.points.partition_point(|p| p.0.x < at.x - RADIUS);
            self.points[first..]
                .iter()
                .take_while(|p| p.0.x <= at.x + RADIUS)
                .for_each(consider);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::SpatialIndex;
    use gpui::{Bounds, point, px, size};

    #[test]
    fn grid_and_stripe_agree_on_edges_ties_and_dense_columns() {
        let at = |x, y| point(px(x), px(y));
        let bounds = Bounds::new(at(10., 20.), size(px(400.), px(240.)));
        let mut cloud = vec![(at(26., 36.), 0, 0), (at(26., 36.), 1, 4)];
        let small = SpatialIndex::new(cloud.clone(), bounds);
        cloud.extend((2..5000).map(|i| (at(110., i as f32 / 25. + 20.), i, 1)));
        let big = SpatialIndex::new(cloud, bounds);
        for x in [17., 18., 26., 34., 35.] {
            let p = at(x, 36.);
            assert_eq!(big.nearest(p), small.nearest(p));
        }
        assert_eq!(big.nearest(at(26., 36.)), Some((1, Some(4))));
        assert_eq!(big.nearest(at(110., 60.)), Some((1000, Some(1))));
        assert_eq!(big.nearest(at(200., 60.)), None);
    }
}
