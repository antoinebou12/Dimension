//! A height map: a table of heights that becomes a surface of triangles with light and lines of equal
//! height.

/// A table with one height for each corner of a square grid.
///
/// The corner in column `i` and row `j` lies at x = `i * spacing` and y = `j * spacing`. In all lists, it
/// has the number `j * columns + i`.
///
/// # Examples
///
/// ```
/// use mathlib::noise::HeightMap;
///
/// // A plane that rises by 1 for each step to the right leans to the left.
/// let map = HeightMap::from_fn(3, 3, 1.0, |x, _| x);
/// let [x, _, z] = map.normal(1, 1);
/// assert!((x + 0.5_f64.sqrt()).abs() < 1e-12 && (z - 0.5_f64.sqrt()).abs() < 1e-12);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct HeightMap {
    columns: usize,
    rows: usize,
    spacing: f64,
    heights: Vec<f64>,
}

impl HeightMap {
    /// Asks for the height at each corner of a grid with at least two columns and two rows.
    #[must_use]
    pub fn from_fn(
        columns: usize,
        rows: usize,
        spacing: f64,
        height: impl Fn(f64, f64) -> f64,
    ) -> Self {
        let mut map = Self {
            columns: columns.max(2),
            rows: rows.max(2),
            spacing,
            heights: Vec::new(),
        };
        let place = |k| map.place(k);
        map.heights = (0..map.columns * map.rows)
            .map(place)
            .map(|[x, y]| height(x, y))
            .collect();
        map
    }

    /// Corners in each row.
    #[must_use]
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// Corners in each column.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// All heights, row by row.
    #[must_use]
    pub fn heights(&self) -> &[f64] {
        &self.heights
    }

    fn place(&self, corner: usize) -> [f64; 2] {
        [corner % self.columns, corner / self.columns].map(|n| n as f64 * self.spacing)
    }

    /// Two triangles for each square of the grid, as numbers of corners, counterclockwise from above.
    #[must_use]
    pub fn triangles(&self) -> Vec<[usize; 3]> {
        let n = self.columns;
        (0..(self.rows - 1) * n)
            .filter(|k| (k + 1) % n != 0)
            .flat_map(|k| [[k, k + 1, k + n], [k + 1, k + n + 1, k + n]])
            .collect()
    }

    /// How much the ground rises along x and along y, from the neighbors on both sides. At the edge, one
    /// neighbor is missing, and the corner itself takes its place.
    ///
    /// # Panics
    ///
    /// If the grid has no such corner.
    #[must_use]
    pub fn slope(&self, column: usize, row: usize) -> [f64; 2] {
        assert!(column < self.columns && row < self.rows, "no such corner");
        let around = |at: usize, count: usize| (at.saturating_sub(1), (at + 1).min(count - 1));
        let (left, right) = around(column, self.columns);
        let (front, back) = around(row, self.rows);
        let height = |i: usize, j: usize| self.heights[j * self.columns + i];
        [
            (height(right, row) - height(left, row)) / ((right - left) as f64 * self.spacing),
            (height(column, back) - height(column, front)) / ((back - front) as f64 * self.spacing),
        ]
    }

    /// The direction of length 1 that points straight away from the ground.
    ///
    /// # Panics
    ///
    /// If the grid has no such corner.
    #[must_use]
    pub fn normal(&self, column: usize, row: usize) -> [f64; 3] {
        let [x, y] = self.slope(column, row);
        unit([-x, -y, 1.0])
    }

    /// The light at each corner, from 0 to 1. `sun` points to the sun, and its length does not matter. The
    /// ground throws no shadows.
    #[must_use]
    pub fn light(&self, sun: [f64; 3]) -> Vec<f64> {
        let sun = unit(sun);
        (0..self.heights.len())
            .map(|k| {
                let normal = self.normal(k % self.columns, k / self.columns);
                let part: f64 = normal.iter().zip(sun).map(|(n, s)| n * s).sum();
                part.max(0.0)
            })
            .collect()
    }

    /// The line of equal height, in pieces with x and y of both ends. Each triangle has at most one piece.
    #[must_use]
    pub fn contour(&self, level: f64) -> Vec<[f64; 4]> {
        let above = |k: usize| self.heights[k] >= level;
        let crossing = |a: usize, b: usize| {
            let t = (level - self.heights[a]) / (self.heights[b] - self.heights[a]);
            let (from, to) = (self.place(a), self.place(b));
            [0, 1].map(|c| from[c] + t * (to[c] - from[c]))
        };
        let piece = |[a, b, c]: [usize; 3]| {
            let mut ends = [(a, b), (b, c), (c, a)]
                .into_iter()
                .filter(|&(p, q)| above(p) != above(q))
                .map(|(p, q)| crossing(p, q));
            let ([x0, y0], [x1, y1]) = (ends.next()?, ends.next()?);
            Some([x0, y0, x1, y1])
        };
        self.triangles().into_iter().filter_map(piece).collect()
    }

    /// A soft brush: adds `amount` at (x, y), and less and less until `radius`. The heights under the brush
    /// stay from 0 to 1.
    pub fn raise(&mut self, x: f64, y: f64, radius: f64, amount: f64) {
        for corner in 0..self.heights.len() {
            let [a, b] = self.place(corner);
            let part = 1.0 - ((a - x).powi(2) + (b - y).powi(2)) / (radius * radius);
            if part > 0.0 {
                let height = &mut self.heights[corner];
                *height = (*height + amount * part * part).clamp(0.0, 1.0);
            }
        }
    }
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let length = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    v.map(|x| x / length)
}
