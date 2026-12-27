//! Finds all pairs of points that are near each other, without comparing every point with every
//! other one.
//!
//! Space is cut into cubes as large as the distance that matters, so the neighbors of a point are in
//! its own cell or in one of the 26 cells around it. The cells have no borders, and a hash function
//! gives each one a place in a small table. The points are sorted by that place with a counting
//! sort, so all points of a cell lie side by side in memory. Building the table and finding the
//! pairs both take a time that grows with the number of points only.

/// A table that leads from a place in space to the points nearby.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::hash_grid::HashGrid;
///
/// let points = [[0.0, 0.0, 0.0], [0.9, 0.0, 0.0], [5.0, 0.0, 0.0]];
/// let mut grid = HashGrid::default();
/// grid.rebuild(&points, 1.0);
/// let mut near = Vec::new();
/// grid.visit_near(points[0], |i| near.push(i));
/// near.sort();
/// assert_eq!(near, [0, 1]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct HashGrid {
    /// One divided by the size of a cell.
    scale: f32,
    /// How many bits of the hash to drop, so that the rest fits the table.
    shift: u32,
    /// Where the points of each slot start in `entries`. One more at the end, so that a slot always
    /// stops where the next one starts.
    starts: Vec<u32>,
    entries: Vec<Entry>,
    codes: Vec<u32>,
}

/// A point in the sorted list, next to the code of its cell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Entry {
    code: u32,
    point: u32,
}

/// The cell itself and half of the cells around it. Together with the same steps in the other
/// direction, they are all 27 cells.
const HALF: [[i32; 3]; 14] = [
    [0, 0, 0],
    [1, 0, 0],
    [-1, 1, 0],
    [0, 1, 0],
    [1, 1, 0],
    [-1, -1, 1],
    [0, -1, 1],
    [1, -1, 1],
    [-1, 0, 1],
    [0, 0, 1],
    [1, 0, 1],
    [-1, 1, 1],
    [0, 1, 1],
    [1, 1, 1],
];

/// Puts the last ten bits of each coordinate of a cell into one number.
///
/// Cells that are neighbors always get different codes. Cells that are 1024 cells apart may share
/// one, and a test of the distance sorts their points out.
#[inline]
fn code(cell: [i32; 3]) -> u32 {
    let [x, y, z] = cell.map(|c| c as u32 & 1023);
    x | (y << 10) | (z << 20)
}

/// Rounds down. The conversion to a whole number cuts off, which is wrong below zero only.
#[inline]
fn floor(x: f32) -> i32 {
    let cut = x as i32;
    cut.wrapping_sub(i32::from(x < cut as f32))
}

impl HashGrid {
    /// The cell of a place.
    #[inline]
    #[must_use]
    pub fn cell(&self, place: [f32; 3]) -> [i32; 3] {
        place.map(|x| floor(x * self.scale))
    }

    /// The place of a cell in the table.
    #[inline]
    #[must_use]
    pub fn slot(&self, cell: [i32; 3]) -> usize {
        self.slot_of_code(code(cell))
    }

    /// Multiplies with 2³² divided by the golden ratio and keeps the highest bits, which spreads
    /// neighbors over the whole table (Knuth).
    #[inline]
    fn slot_of_code(&self, code: u32) -> usize {
        (code.wrapping_mul(0x9e37_79b1) >> self.shift) as usize
    }

    /// Sorts the points into cells of the given size. Uses its memory again from call to call.
    ///
    /// # Panics
    ///
    /// If the size is not positive, or if there are more than 2³⁰ points.
    pub fn rebuild(&mut self, points: &[[f32; 3]], cell_size: f32) {
        assert!(cell_size > 0.0, "a cell needs a size");
        assert!(points.len() <= 1 << 30, "too many points for 32 bits");
        self.scale = 1.0 / cell_size;
        let slots = points.len().next_power_of_two().max(2);
        self.shift = 32 - slots.trailing_zeros();

        self.starts.clear();
        self.starts.resize(slots + 1, 0);
        self.codes.clear();
        for point in points {
            let code = code(self.cell(*point));
            self.codes.push(code);
            let slot = self.slot_of_code(code);
            self.starts[slot] += 1;
        }
        // Now each number is the size of a slot. Add them up, so that each is the end of its slot.
        let mut end = 0;
        for start in &mut self.starts {
            end += *start;
            *start = end;
        }
        // Fill the slots from the back. In the end, each number is the start of its slot.
        self.entries.clear();
        self.entries.resize(points.len(), Entry::default());
        for (point, &code) in self.codes.iter().enumerate().rev() {
            let slot = self.slot_of_code(code);
            self.starts[slot] -= 1;
            self.entries[self.starts[slot] as usize] = Entry {
                code,
                point: point as u32,
            };
        }
    }

    /// The points of a cell. The slot can also hold points of other cells with the same hash.
    #[inline]
    fn points_in(&self, code: u32) -> impl Iterator<Item = u32> + '_ {
        let slot = self.slot_of_code(code);
        let range = self.starts[slot] as usize..self.starts[slot + 1] as usize;
        let entries = self.entries[range].iter();
        entries.filter(move |e| e.code == code).map(|e| e.point)
    }

    /// Calls `visit` for each point in the 27 cells around a place, and once for each point.
    ///
    /// All points that are nearer than the size of a cell are among them. Some are further away.
    pub fn visit_near(&self, place: [f32; 3], mut visit: impl FnMut(u32)) {
        if self.entries.is_empty() {
            return;
        }
        let cell = self.cell(place);
        for i in 0..27 {
            let step = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
            let near = [0, 1, 2].map(|k| cell[k].wrapping_add(step[k]));
            self.points_in(code(near)).for_each(&mut visit);
        }
    }

    /// Calls `visit` for each pair of points that is not further apart than `reach`, and returns how
    /// many distances it measured. `points` are the same as in [`rebuild`](Self::rebuild).
    ///
    /// # Panics
    ///
    /// If `reach` is larger than a cell. Then a neighbor could be two cells away.
    pub fn visit_pairs(
        &self,
        points: &[[f32; 3]],
        reach: f32,
        mut visit: impl FnMut(u32, u32),
    ) -> usize {
        assert!(reach * self.scale <= 1.0 + 1e-6, "a cell is too small");
        let mut tested = 0;
        for &Entry { point: i, .. } in &self.entries {
            let here = points[i as usize];
            let cell = self.cell(here);
            for (k, step) in HALF.iter().enumerate() {
                let near = [0, 1, 2].map(|k| cell[k].wrapping_add(step[k]));
                for j in self.points_in(code(near)) {
                    // Points of the same cell meet twice, so only one of the two times counts.
                    if k == 0 && j <= i {
                        continue;
                    }
                    tested += 1;
                    let there = points[j as usize];
                    let d = [0, 1, 2].map(|k| there[k] - here[k]);
                    if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= reach * reach {
                        visit(i, j);
                    }
                }
            }
        }
        tested
    }

    /// The first position of each slot in the sorted list, and the length of the list at the end.
    #[must_use]
    pub fn starts(&self) -> &[u32] {
        &self.starts
    }

    /// The numbers of the points, sorted by slot.
    pub fn sorted(&self) -> impl Iterator<Item = u32> + '_ {
        self.entries.iter().map(|e| e.point)
    }
}
