//! Cellular automata: falling sand with interacting elements and Conway's Game of Life.
//!
//! Both simulations store the world on a flat row-major grid of bytes with zero heap churn per
//! step. They illustrate the two classic update orders for cellular automata:
//!
//! - [`FallingSand`] updates **in place** from bottom to top with an alternating left/right
//!   column sweep and a 1-byte `updated` tick stamp so a moving grain never jumps twice in one
//!   step and piles do not lean to one side.
//! - [`GameOfLife`] updates **synchronously** into a second buffer (`next`) so every cell sees
//!   the exact same generation of its eight Moore neighbors.

use crate::statistic::random::Pcg32;

/// Materials that occupy a cell in [`FallingSand`].
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    /// Open air.
    Empty = 0,
    /// Heavy granular material that piles and sinks through water.
    Sand = 1,
    /// Liquid that falls, spreads horizontally, and extinguishes fire into steam.
    Water = 2,
    /// Solid immovable barrier.
    Stone = 3,
    /// Solid flammable barrier that fire slowly consumes.
    Wood = 4,
    /// Rising short-lived flame that ignites nearby wood.
    Fire = 5,
    /// Rising gas produced when water meets fire; condenses back into water near the top.
    Steam = 6,
}

impl Element {
    /// Total number of distinct elements in the enum.
    pub const COUNT: usize = 7;

    /// Converts a raw grid byte into an [`Element`], defaulting unknown values to [`Element::Empty`].
    #[must_use]
    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Sand,
            2 => Self::Water,
            3 => Self::Stone,
            4 => Self::Wood,
            5 => Self::Fire,
            6 => Self::Steam,
            _ => Self::Empty,
        }
    }
}

/// Deterministic spatial hash in `0..16` for subtle grain shading without storing extra bytes.
#[inline]
fn shade_hash(col: usize, row: usize, phase: u32) -> i32 {
    let mut mixed = (col as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((row as u32).wrapping_mul(668_265_263))
        .wrapping_add(phase.wrapping_mul(1_442_695_041));
    mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
    (((mixed ^ (mixed >> 16)) & 15) as i32) - 8
}

#[inline]
fn clamp_channel(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

/// Falling sand cellular automaton with sand, water, stone, wood, fire, and steam.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::cellular::{Element, FallingSand};
///
/// let mut world = FallingSand::new(16, 16, 7);
/// world.set(8, 2, Element::Sand);
/// for _ in 0..20 {
///     world.step();
/// }
/// assert_eq!(world.get(8, 15), Element::Sand);
/// ```
#[derive(Clone, Debug)]
pub struct FallingSand {
    width: usize,
    height: usize,
    cells: Vec<u8>,
    updated: Vec<u8>,
    tick: u8,
    rng: Pcg32,
}

impl FallingSand {
    /// Creates an empty simulation grid of `width * height` cells with a deterministic seed.
    #[must_use]
    pub fn new(width: usize, height: usize, seed: u64) -> Self {
        let len = width.saturating_mul(height);
        Self {
            width,
            height,
            cells: vec![Element::Empty as u8; len],
            updated: vec![0; len],
            tick: 0,
            rng: Pcg32::new(seed),
        }
    }

    /// Grid width in cells.
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// Grid height in cells.
    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// Raw row-major cell array storing [`Element`] discriminants.
    #[must_use]
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }

    /// Replaces every cell with [`Element::Empty`].
    pub fn clear(&mut self) {
        self.cells.fill(Element::Empty as u8);
        self.updated.fill(0);
    }

    #[inline]
    fn in_bounds(&self, col: usize, row: usize) -> bool {
        col < self.width && row < self.height
    }

    #[inline]
    fn index(&self, col: usize, row: usize) -> usize {
        row * self.width + col
    }

    /// Reads the element at `(col, row)`, returning [`Element::Stone`] outside the grid.
    #[must_use]
    pub fn get(&self, col: usize, row: usize) -> Element {
        if self.in_bounds(col, row) {
            Element::from_u8(self.cells[self.index(col, row)])
        } else {
            Element::Stone
        }
    }

    /// Writes `element` at `(col, row)` if it lies inside the grid.
    pub fn set(&mut self, col: usize, row: usize, element: Element) {
        if self.in_bounds(col, row) {
            let idx = self.index(col, row);
            self.cells[idx] = element as u8;
            self.updated[idx] = self.tick;
        }
    }

    /// Paints a filled disk centered at `(center_x, center_y)` with the given `radius`.
    ///
    /// When painting sand or water, skips cells occupied by stone or wood unless erasing with
    /// [`Element::Empty`] so users can pour smoothly inside containers.
    pub fn paint(&mut self, center_x: i32, center_y: i32, radius: i32, element: Element) {
        let clamped_radius = radius.max(0);
        let radius_sq = clamped_radius * clamped_radius;
        for dy in -clamped_radius..=clamped_radius {
            let row_i = center_y + dy;
            if row_i < 0 || row_i >= self.height as i32 {
                continue;
            }
            for dx in -clamped_radius..=clamped_radius {
                if dx * dx + dy * dy > radius_sq {
                    continue;
                }
                let col_i = center_x + dx;
                if col_i < 0 || col_i >= self.width as i32 {
                    continue;
                }
                let idx = self.index(col_i as usize, row_i as usize);
                let current = Element::from_u8(self.cells[idx]);
                if matches!(element, Element::Sand | Element::Water | Element::Fire)
                    && matches!(current, Element::Stone | Element::Wood)
                {
                    continue;
                }
                self.cells[idx] = element as u8;
                self.updated[idx] = self.tick;
            }
        }
    }

    /// Clears the grid and builds one of the built-in scenes: `"hourglass"`, `"waterfall"`, or
    /// `"sandpile"`.
    pub fn load_preset(&mut self, name: &str) {
        self.clear();
        let w = self.width as i32;
        let h = self.height as i32;
        if w < 16 || h < 16 {
            return;
        }
        let mid_x = w / 2;
        let mid_y = h / 2;

        match name {
            "sandpile" => {
                // Stone dish at the bottom and a tall central column of sand.
                self.draw_line(
                    mid_x - w / 3,
                    h - 6,
                    mid_x + w / 3,
                    h - 6,
                    2,
                    Element::Stone,
                );
                self.draw_line(
                    mid_x - w / 3,
                    h - 6,
                    mid_x - w / 3 - 4,
                    h - 20,
                    2,
                    Element::Stone,
                );
                self.draw_line(
                    mid_x + w / 3,
                    h - 6,
                    mid_x + w / 3 + 4,
                    h - 20,
                    2,
                    Element::Stone,
                );
                for row in 8..(h - 14) {
                    for col in (mid_x - 8)..=(mid_x + 8) {
                        if col >= 0 && col < w {
                            self.set(col as usize, row as usize, Element::Sand);
                        }
                    }
                }
            }
            "waterfall" => {
                // Stepped stone ledges on the left with a sand dune and water source.
                self.draw_line(6, h / 4 + 2, w / 3, h / 4 + 10, 2, Element::Stone);
                self.draw_line(w / 4, mid_y + 2, w / 2 + 6, mid_y + 10, 2, Element::Stone);
                // Catch basin on bottom-left and wooden bridge on the right.
                self.draw_line(10, h - 4, w - 10, h - 4, 2, Element::Stone);
                self.draw_line(10, h - 4, 10, h - 20, 2, Element::Stone);
                self.draw_line(w - 10, h - 4, w - 10, h - 20, 2, Element::Stone);
                self.draw_line(w / 2 + 8, mid_y + 14, w - 14, mid_y + 6, 2, Element::Wood);
                self.draw_line(w / 2 + 12, h - 22, w - 18, h - 14, 2, Element::Wood);

                // Water pool ready to cascade off the top ledge.
                for row in 6..(h / 4) {
                    for col in 8..(w / 3 - 4) {
                        self.set(col as usize, row as usize, Element::Water);
                    }
                }
                // Small sand mound on the middle ledge.
                for row in (mid_y - 12)..(mid_y + 2) {
                    let spread = (row - (mid_y - 12)).min(10);
                    for col in (w / 3 - spread)..=(w / 3 + spread) {
                        if col > 0 && col < w {
                            self.set(col as usize, row as usize, Element::Sand);
                        }
                    }
                }
                // Fire sparks on the lower wooden bridge for immediate steam interaction.
                for col in (w / 2 + 18)..(w / 2 + 30) {
                    if col > 0 && col < w && mid_y + 10 < h {
                        self.set(col as usize, (mid_y + 9) as usize, Element::Fire);
                    }
                }
            }
            _ => {
                // Default "hourglass": funnel walls, narrow throat, sand above, water pool below.
                let half_top = (w / 4).max(10);
                let throat = 3;
                self.draw_line(
                    mid_x - half_top,
                    10,
                    mid_x - throat,
                    mid_y,
                    2,
                    Element::Stone,
                );
                self.draw_line(
                    mid_x + half_top,
                    10,
                    mid_x + throat,
                    mid_y,
                    2,
                    Element::Stone,
                );
                self.draw_line(
                    mid_x - throat,
                    mid_y,
                    mid_x - half_top,
                    h - 8,
                    2,
                    Element::Stone,
                );
                self.draw_line(
                    mid_x + throat,
                    mid_y,
                    mid_x + half_top,
                    h - 8,
                    2,
                    Element::Stone,
                );
                self.draw_line(
                    mid_x - half_top,
                    h - 8,
                    mid_x + half_top,
                    h - 8,
                    2,
                    Element::Stone,
                );
                // Side wood baffles inside the lower chamber.
                self.draw_line(
                    mid_x - half_top + 6,
                    mid_y + h / 5,
                    mid_x - 6,
                    mid_y + h / 5 + 4,
                    1,
                    Element::Wood,
                );
                self.draw_line(
                    mid_x + half_top - 6,
                    mid_y + h / 5,
                    mid_x + 6,
                    mid_y + h / 5 + 4,
                    1,
                    Element::Wood,
                );
                // Fill upper funnel with sand.
                for row in 12..(mid_y - 2) {
                    let frac = (mid_y - row) as f32 / (mid_y - 10) as f32;
                    let span =
                        ((half_top as f32 - throat as f32) * frac + throat as f32) as i32 - 3;
                    for col in (mid_x - span)..=(mid_x + span) {
                        if col > 0 && col < w && row > 0 && row < h {
                            self.set(col as usize, row as usize, Element::Sand);
                        }
                    }
                }
                // Shallow water pool at the bottom so falling sand sinks right through it.
                for row in (h - 19)..(h - 10) {
                    for col in (mid_x - half_top + 4)..(mid_x + half_top - 4) {
                        if col > 0
                            && col < w
                            && self.get(col as usize, row as usize) == Element::Empty
                        {
                            self.set(col as usize, row as usize, Element::Water);
                        }
                    }
                }
            }
        }
    }

    fn draw_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, radius: i32, element: Element) {
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let px = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32;
            let py = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32;
            self.paint(px, py, radius, element);
        }
    }

    #[inline]
    fn swap(&mut self, first: usize, second: usize) {
        self.cells.swap(first, second);
        self.updated[first] = self.tick;
        self.updated[second] = self.tick;
    }

    #[inline]
    fn set_idx(&mut self, idx: usize, element: Element) {
        self.cells[idx] = element as u8;
        self.updated[idx] = self.tick;
    }

    /// Advances the automaton by one simulation step.
    pub fn step(&mut self) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        if self.tick == 0 {
            self.updated.fill(0);
            self.tick = 1;
        }

        let left_to_right = (self.tick & 1) == 0;
        let w = self.width;
        let h = self.height;

        // Bottom-to-top scan lets falling particles settle cleanly without leaving gaps.
        for row in (0..h).rev() {
            for offset in 0..w {
                let col = if left_to_right {
                    offset
                } else {
                    w - 1 - offset
                };
                let idx = row * w + col;
                if self.updated[idx] == self.tick {
                    continue;
                }
                match Element::from_u8(self.cells[idx]) {
                    Element::Sand => self.step_sand(col, row, idx),
                    Element::Water => self.step_water(col, row, idx),
                    Element::Fire => self.step_fire(col, row, idx),
                    Element::Steam => self.step_steam(col, row, idx),
                    Element::Empty | Element::Stone | Element::Wood => {}
                }
            }
        }
    }

    fn step_sand(&mut self, col: usize, row: usize, idx: usize) {
        if row + 1 >= self.height {
            return;
        }
        let down = self.index(col, row + 1);
        let below = Element::from_u8(self.cells[down]);
        if below == Element::Empty || (below == Element::Water && self.updated[down] != self.tick) {
            self.swap(idx, down);
            return;
        }

        let first_dir: i32 = if (self.rng.next_u32() & 1) == 0 {
            -1
        } else {
            1
        };
        for dir in [first_dir, -first_dir] {
            let next_col = col as i32 + dir;
            if next_col < 0 || next_col >= self.width as i32 {
                continue;
            }
            let target = self.index(next_col as usize, row + 1);
            let target_el = Element::from_u8(self.cells[target]);
            if target_el == Element::Empty
                || (target_el == Element::Water && self.updated[target] != self.tick)
            {
                self.swap(idx, target);
                return;
            }
        }
    }

    fn step_water(&mut self, col: usize, row: usize, idx: usize) {
        // React with adjacent fire first: both turn into rising steam.
        for (nc, nr) in self.neighbors4(col, row) {
            let n_idx = self.index(nc, nr);
            if Element::from_u8(self.cells[n_idx]) == Element::Fire {
                self.set_idx(idx, Element::Steam);
                self.set_idx(n_idx, Element::Steam);
                return;
            }
        }

        if row + 1 < self.height {
            let down = self.index(col, row + 1);
            if Element::from_u8(self.cells[down]) == Element::Empty {
                self.swap(idx, down);
                return;
            }
            let first_dir: i32 = if (self.rng.next_u32() & 1) == 0 {
                -1
            } else {
                1
            };
            for dir in [first_dir, -first_dir] {
                let next_col = col as i32 + dir;
                if next_col >= 0 && next_col < self.width as i32 {
                    let target = self.index(next_col as usize, row + 1);
                    if Element::from_u8(self.cells[target]) == Element::Empty {
                        self.swap(idx, target);
                        return;
                    }
                }
            }
        }

        // Disperse sideways up to three empty cells so water levels out rapidly.
        let first_dir: i32 = if (self.rng.next_u32() & 1) == 0 {
            -1
        } else {
            1
        };
        for dir in [first_dir, -first_dir] {
            let mut dest = None;
            for step in 1..=3 {
                let next_col = col as i32 + dir * step;
                if next_col < 0 || next_col >= self.width as i32 {
                    break;
                }
                let candidate = self.index(next_col as usize, row);
                if Element::from_u8(self.cells[candidate]) == Element::Empty {
                    dest = Some(candidate);
                } else {
                    break;
                }
            }
            if let Some(target) = dest {
                self.swap(idx, target);
                return;
            }
        }
    }

    fn step_fire(&mut self, col: usize, row: usize, idx: usize) {
        for (nc, nr) in self.neighbors4(col, row) {
            let n_idx = self.index(nc, nr);
            let neighbor = Element::from_u8(self.cells[n_idx]);
            if neighbor == Element::Water {
                self.set_idx(idx, Element::Steam);
                self.set_idx(n_idx, Element::Steam);
                return;
            }
            if neighbor == Element::Wood && self.rng.below(12) == 0 {
                self.set_idx(n_idx, Element::Fire);
            }
        }

        if self.rng.below(18) == 0 {
            let replacement = if self.rng.below(4) == 0 {
                Element::Steam
            } else {
                Element::Empty
            };
            self.set_idx(idx, replacement);
            return;
        }

        // Flicker upward or diagonally upward into empty air.
        if row > 0 {
            let drift = (self.rng.below(3) as i32) - 1;
            let next_col = col as i32 + drift;
            if next_col >= 0 && next_col < self.width as i32 {
                let up = self.index(next_col as usize, row - 1);
                if Element::from_u8(self.cells[up]) == Element::Empty {
                    self.swap(idx, up);
                }
            }
        }
    }

    fn step_steam(&mut self, col: usize, row: usize, idx: usize) {
        // Condense slowly at the ceiling or dissipate over time.
        if row == 0 {
            if self.rng.below(60) == 0 {
                self.set_idx(idx, Element::Water);
            } else if self.rng.below(20) == 0 {
                self.set_idx(idx, Element::Empty);
            }
            return;
        }
        if self.rng.below(240) == 0 {
            self.set_idx(idx, Element::Empty);
            return;
        }

        let up = self.index(col, row - 1);
        let above = Element::from_u8(self.cells[up]);
        if above == Element::Empty || (above == Element::Water && self.updated[up] != self.tick) {
            self.swap(idx, up);
            return;
        }

        let first_dir: i32 = if (self.rng.next_u32() & 1) == 0 {
            -1
        } else {
            1
        };
        for dir in [first_dir, -first_dir] {
            let next_col = col as i32 + dir;
            if next_col >= 0 && next_col < self.width as i32 {
                let target = self.index(next_col as usize, row - 1);
                if Element::from_u8(self.cells[target]) == Element::Empty {
                    self.swap(idx, target);
                    return;
                }
                let side = self.index(next_col as usize, row);
                if Element::from_u8(self.cells[side]) == Element::Empty {
                    self.swap(idx, side);
                    return;
                }
            }
        }
    }

    fn neighbors4(&self, col: usize, row: usize) -> [(usize, usize); 4] {
        let left = col.saturating_sub(1);
        let right = (col + 1).min(self.width - 1);
        let up = row.saturating_sub(1);
        let down = (row + 1).min(self.height - 1);
        [(left, row), (right, row), (col, up), (col, down)]
    }

    /// Counts how many cells hold each [`Element`], indexed by `element as usize`.
    #[must_use]
    pub fn counts(&self) -> [u32; Element::COUNT] {
        let mut counts = [0u32; Element::COUNT];
        for &raw in &self.cells {
            counts[Element::from_u8(raw) as usize] += 1;
        }
        counts
    }

    /// Renders the grid as tightly packed RGBA pixels (4 bytes per cell).
    #[must_use]
    pub fn rgba(&self, dark: bool) -> Vec<u8> {
        let mut out = vec![255u8; self.cells.len() * 4];
        let bg = if dark { [16, 20, 28] } else { [244, 246, 250] };
        let phase = self.tick as u32;

        for row in 0..self.height {
            for col in 0..self.width {
                let idx = row * self.width + col;
                let shade = shade_hash(col, row, 0);
                let base = match Element::from_u8(self.cells[idx]) {
                    Element::Empty => bg,
                    Element::Sand => [226 + shade, 184 + shade, 98 + shade / 2],
                    Element::Water => {
                        let shimmer = shade_hash(col, row, phase / 3) / 2;
                        [52 + shimmer, 134 + shimmer, 224 + shimmer]
                    }
                    Element::Stone => [102 + shade, 108 + shade, 118 + shade],
                    Element::Wood => {
                        let grain = ((row % 3) as i32 - 1) * 8 + shade / 2;
                        [138 + grain, 92 + grain, 56 + grain / 2]
                    }
                    Element::Fire => {
                        let flicker = shade_hash(col, row, phase);
                        [245, (120 + flicker * 6).clamp(60, 220), 28]
                    }
                    Element::Steam => {
                        let mist = if dark { 188 + shade * 2 } else { 196 + shade };
                        [mist - 6, mist, mist + 10]
                    }
                };
                let px = idx * 4;
                out[px] = clamp_channel(base[0]);
                out[px + 1] = clamp_channel(base[1]);
                out[px + 2] = clamp_channel(base[2]);
            }
        }
        out
    }
}

/// Birth/survival rule family for [`GameOfLife`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifeRule {
    /// Conway's Life (B3/S23): born with 3 neighbors, survives with 2 or 3.
    Conway,
    /// HighLife (B36/S23): like Conway, plus birth with 6 neighbors (supports replicators).
    HighLife,
    /// Seeds (B2/S): born with 2 neighbors, never survives; produces explosive waves.
    Seeds,
}

impl LifeRule {
    /// Parses a rule name (`"conway"`, `"highlife"`, or `"seeds"`).
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name {
            "highlife" => Self::HighLife,
            "seeds" => Self::Seeds,
            _ => Self::Conway,
        }
    }

    /// Returns whether a cell with `neighbors` alive Moore neighbors is alive next generation.
    #[must_use]
    pub fn next_state(self, alive: bool, neighbors: u8) -> bool {
        match self {
            Self::Conway => {
                if alive {
                    neighbors == 2 || neighbors == 3
                } else {
                    neighbors == 3
                }
            }
            Self::HighLife => {
                if alive {
                    neighbors == 2 || neighbors == 3
                } else {
                    neighbors == 3 || neighbors == 6
                }
            }
            Self::Seeds => !alive && neighbors == 2,
        }
    }
}

/// Synchronous double-buffered 2D cellular automaton supporting Conway's Life, HighLife, and Seeds.
///
/// Live cells store their age in `1..=255` so visualizers can color newly born cells differently
/// from long-lived structures without changing the binary birth/survival rule.
#[derive(Clone, Debug)]
pub struct GameOfLife {
    width: usize,
    height: usize,
    cells: Vec<u8>,
    next: Vec<u8>,
    generation: u64,
    wrap: bool,
    rule: LifeRule,
}

impl GameOfLife {
    /// Creates an empty dead grid of `width * height` cells using Conway's B3/S23 rule.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        let len = width.saturating_mul(height);
        Self {
            width,
            height,
            cells: vec![0; len],
            next: vec![0; len],
            generation: 0,
            wrap: true,
            rule: LifeRule::Conway,
        }
    }

    /// Grid width in cells.
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// Grid height in cells.
    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// Number of generations elapsed since the last clear or stamp.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Raw row-major age grid (`0` = dead, `1..=255` = alive).
    #[must_use]
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }

    /// Count of currently living cells.
    #[must_use]
    pub fn alive_count(&self) -> usize {
        self.cells.iter().filter(|&&age| age > 0).count()
    }

    /// Enables or disables toroidal wrapping at the grid edges.
    pub fn set_wrap(&mut self, wrap: bool) {
        self.wrap = wrap;
    }

    /// Changes the birth/survival rule.
    pub fn set_rule(&mut self, rule: LifeRule) {
        self.rule = rule;
    }

    /// Returns whether the cell at `(col, row)` is alive.
    #[must_use]
    pub fn is_alive(&self, col: usize, row: usize) -> bool {
        col < self.width && row < self.height && self.cells[row * self.width + col] > 0
    }

    /// Clears all cells and resets the generation counter to zero.
    pub fn clear(&mut self) {
        self.cells.fill(0);
        self.next.fill(0);
        self.generation = 0;
    }

    /// Sets the cell at `(col, row)` to alive (`1`) or dead (`0`).
    pub fn set(&mut self, col: usize, row: usize, alive: bool) {
        if col < self.width && row < self.height {
            self.cells[row * self.width + col] = u8::from(alive);
        }
    }

    /// Flips the state of the cell at `(col, row)`.
    pub fn toggle(&mut self, col: usize, row: usize) {
        if col < self.width && row < self.height {
            let idx = row * self.width + col;
            self.cells[idx] = u8::from(self.cells[idx] == 0);
        }
    }

    /// Number of living cells among the eight around `(col, row)`.
    #[must_use]
    pub fn neighbors(&self, col: usize, row: usize) -> u8 {
        let mut count = 0u8;
        for dy in -1..=1i32 {
            let nr = if self.wrap {
                (row as i32 + dy).rem_euclid(self.height as i32) as usize
            } else {
                let signed = row as i32 + dy;
                if signed < 0 || signed >= self.height as i32 {
                    continue;
                }
                signed as usize
            };
            for dx in -1..=1i32 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nc = if self.wrap {
                    (col as i32 + dx).rem_euclid(self.width as i32) as usize
                } else {
                    let signed = col as i32 + dx;
                    if signed < 0 || signed >= self.width as i32 {
                        continue;
                    }
                    signed as usize
                };
                if self.cells[nr * self.width + nc] > 0 {
                    count += 1;
                }
            }
        }
        count
    }

    /// Advances the entire grid synchronously by one generation.
    pub fn step(&mut self) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        for row in 0..self.height {
            for col in 0..self.width {
                let idx = row * self.width + col;
                let age = self.cells[idx];
                let neighbors = self.neighbors(col, row);
                let stays_alive = self.rule.next_state(age > 0, neighbors);
                self.next[idx] = if stays_alive {
                    age.saturating_add(1).max(1)
                } else {
                    0
                };
            }
        }
        std::mem::swap(&mut self.cells, &mut self.next);
        self.generation += 1;
    }

    /// Stamps a classic pattern centered around `(center_x, center_y)`.
    ///
    /// Supported patterns: `"gun"` (Gosper Glider Gun), `"pulsar"`, `"r-pentomino"`, `"glider"`,
    /// `"blinker"`, and `"random"`.
    pub fn stamp(&mut self, pattern: &str, center_x: usize, center_y: usize, seed: u64) {
        match pattern {
            "random" => {
                let mut rng = Pcg32::new(seed);
                for cell in &mut self.cells {
                    *cell = u8::from(rng.below(4) == 0);
                }
                self.generation = 0;
            }
            "blinker" => {
                self.place_coords(&[(0, -1), (0, 0), (0, 1)], center_x, center_y);
            }
            "glider" => {
                self.place_coords(
                    &[(0, -1), (1, 0), (-1, 1), (0, 1), (1, 1)],
                    center_x,
                    center_y,
                );
            }
            "r-pentomino" => {
                self.place_coords(
                    &[(0, -1), (1, -1), (-1, 0), (0, 0), (0, 1)],
                    center_x,
                    center_y,
                );
            }
            "pulsar" => {
                let quadrant = [
                    (2, 1),
                    (3, 1),
                    (4, 1),
                    (1, 2),
                    (1, 3),
                    (1, 4),
                    (6, 2),
                    (6, 3),
                    (6, 4),
                    (2, 6),
                    (3, 6),
                    (4, 6),
                ];
                let mut coords = Vec::with_capacity(quadrant.len() * 4);
                for (qx, qy) in quadrant {
                    coords.push((qx, qy));
                    coords.push((-qx, qy));
                    coords.push((qx, -qy));
                    coords.push((-qx, -qy));
                }
                self.place_coords(&coords, center_x, center_y);
            }
            _ => {
                // Classic 36x9 Gosper Glider Gun.
                let gun = [
                    (0, 4),
                    (0, 5),
                    (1, 4),
                    (1, 5),
                    (10, 4),
                    (10, 5),
                    (10, 6),
                    (11, 3),
                    (11, 7),
                    (12, 2),
                    (12, 8),
                    (13, 2),
                    (13, 8),
                    (14, 5),
                    (15, 3),
                    (15, 7),
                    (16, 4),
                    (16, 5),
                    (16, 6),
                    (17, 5),
                    (20, 2),
                    (20, 3),
                    (20, 4),
                    (21, 2),
                    (21, 3),
                    (21, 4),
                    (22, 1),
                    (22, 5),
                    (24, 0),
                    (24, 1),
                    (24, 5),
                    (24, 6),
                    (34, 2),
                    (34, 3),
                    (35, 2),
                    (35, 3),
                ];
                let shifted: Vec<(i32, i32)> =
                    gun.iter().map(|&(gx, gy)| (gx - 18, gy - 4)).collect();
                self.place_coords(&shifted, center_x, center_y);
            }
        }
    }

    fn place_coords(&mut self, coords: &[(i32, i32)], center_x: usize, center_y: usize) {
        for &(dx, dy) in coords {
            let col = center_x as i32 + dx;
            let row = center_y as i32 + dy;
            if col >= 0 && col < self.width as i32 && row >= 0 && row < self.height as i32 {
                self.cells[row as usize * self.width + col as usize] = 1;
            }
        }
    }

    /// Renders the grid as tightly packed RGBA pixels (4 bytes per cell).
    ///
    /// Newborn cells glow brightly and fade toward a calmer blue/teal as they age.
    #[must_use]
    pub fn rgba(&self, dark: bool) -> Vec<u8> {
        let mut out = vec![255u8; self.cells.len() * 4];
        let dead = if dark {
            [15u8, 20, 29]
        } else {
            [244u8, 246, 250]
        };
        let grid_line = if dark {
            [22u8, 28, 39]
        } else {
            [234u8, 238, 244]
        };

        for row in 0..self.height {
            for col in 0..self.width {
                let idx = row * self.width + col;
                let age = self.cells[idx];
                let px = idx * 4;
                if age == 0 {
                    let base = if (row + col) & 1 == 0 {
                        dead
                    } else {
                        grid_line
                    };
                    out[px] = base[0];
                    out[px + 1] = base[1];
                    out[px + 2] = base[2];
                } else {
                    let t = (age.min(40) as f32) / 40.0;
                    if dark {
                        out[px] = (245.0 * (1.0 - t) + 56.0 * t) as u8;
                        out[px + 1] = (190.0 * (1.0 - t) + 189.0 * t) as u8;
                        out[px + 2] = (72.0 * (1.0 - t) + 248.0 * t) as u8;
                    } else {
                        out[px] = (232.0 * (1.0 - t) + 24.0 * t) as u8;
                        out[px + 1] = (118.0 * (1.0 - t) + 104.0 * t) as u8;
                        out[px + 2] = (46.0 * (1.0 - t) + 196.0 * t) as u8;
                    }
                }
            }
        }
        out
    }
}
