//! Lightning that grows by itself, piece by piece, where the electric field pulls most.
//!
//! Air does not conduct, until a strong field tears it apart. Then a thin channel appears, and it
//! changes the field around it: the pull is strongest at its tips. So the next piece most likely
//! grows at a tip, but never surely, and this makes branches. The same rule makes frost, moss,
//! cracks and the Lichtenberg figures in plastic (dielectric breakdown, Niemeyer 1984).
//!
//! The usual way solves an equation for the whole field after each piece. Here, each piece is a
//! small charge, and its effect on every free cell is known. So a new piece only adds one number to
//! each of them (Kim 2007).
//!
//! The ground is a mirror: under each charge, there is one of the opposite sign. Metal that stands on
//! the ground gets as much charge as it takes to have the voltage of the ground.
//!
//! # Sources
//!
//! Kim, Sewall, Sud, Lin, *Fast Simulation of Laplacian Growth*, 2007. Niemeyer, Pietronero,
//! Wiesmann, *Fractal Dimension of Dielectric Breakdown*, 1984.

use crate::statistic::Pcg32;

/// Radius of a charge, in cells. Its voltage is 1 there.
const RADIUS: f32 = 0.5;

/// One piece of the bolt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// Its cell: to the right, up from the ground, and to the front.
    pub cell: [i32; 3],
    /// The piece that it grew from. The first one has itself.
    pub from: usize,
}

/// What the bolt has reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The ground.
    Ground,
    /// A piece of metal.
    Metal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    Air,
    /// A place where the bolt could grow.
    Spot,
    Bolt,
    Metal,
}

/// A bolt of lightning in a box of cells.
///
/// # Examples
///
/// ```
/// use algorithms::fields::lightning::{Bolt, Hit};
///
/// // A sheet of air, 40 cells wide and high, with a mast in the middle.
/// let mut bolt = Bolt::new([40, 40, 1], 6, 7);
/// bolt.set_ground(0.05);
/// bolt.add_metal([20, 0, 0], 12);
/// bolt.start([20, 39, 0]);
/// assert_eq!(bolt.grow(1000), Some(Hit::Metal));
/// // The way of the current, from the cloud to the mast.
/// let way = bolt.way(bolt.pieces().len() - 1);
/// assert_eq!(bolt.pieces()[way[0]].cell, [20, 39, 0]);
/// ```
#[derive(Debug, Clone)]
pub struct Bolt {
    size: [usize; 3],
    picky: i32,
    /// Voltage of the storm for each cell of height, and whether there is a ground.
    storm: Option<f32>,
    cells: Vec<Cell>,
    metal: Vec<[i32; 3]>,
    /// Charge of each piece of metal, now and when the spots last heard of it.
    charges: Vec<[f32; 2]>,
    /// Voltage at each piece of metal without its own charges.
    outside: Vec<f32>,
    pieces: Vec<Piece>,
    spots: Vec<Piece>,
    /// Voltage at each spot from the storm and the bolt, and from the metal.
    voltage: Vec<[f32; 2]>,
    chances: Vec<f32>,
    random: Pcg32,
}

impl Bolt {
    /// Calm air. With a depth of 1, everything is flat.
    ///
    /// `picky` says how much the bolt prefers a strong pull: with 0 it grows anywhere, with 1 as often
    /// as the pull is strong, and with 10 almost only at the best tip.
    #[must_use]
    pub fn new(size: [usize; 3], picky: i32, seed: u64) -> Self {
        let size = size.map(|n| n.max(1));
        Self {
            size,
            picky,
            storm: None,
            cells: vec![Cell::Air; size.iter().product()],
            metal: Vec::new(),
            charges: Vec::new(),
            outside: Vec::new(),
            pieces: Vec::new(),
            spots: Vec::new(),
            voltage: Vec::new(),
            chances: Vec::new(),
            random: Pcg32::new(seed),
        }
    }

    /// Puts a ground below the first row, with a storm above it whose voltage grows by `storm` with
    /// each cell of height. Call it before [`Bolt::start`].
    pub fn set_ground(&mut self, storm: f32) {
        self.storm = Some(storm);
        self.outside = self.metal.iter().map(|m| storm * height(*m)).collect();
    }

    /// Puts a rod of metal on a cell, so many cells high. Call it before [`Bolt::start`].
    pub fn add_metal(&mut self, foot: [i32; 3], tall: usize) {
        for up in 0..tall as i32 {
            let cell = [foot[0], foot[1] + up, foot[2]];
            if let Some(i) = self.index(cell)
                && self.cells[i] == Cell::Air
            {
                self.cells[i] = Cell::Metal;
                self.metal.push(cell);
                self.charges.push([0.0; 2]);
                self.outside.push(self.storm.unwrap_or(0.0) * height(cell));
            }
        }
    }

    /// Lets the bolt begin in a cell.
    pub fn start(&mut self, cell: [i32; 3]) {
        self.settle();
        self.tell_spots();
        if self.index(cell).is_some() {
            let from = self.pieces.len();
            self.add(Piece { cell, from });
        }
    }

    /// Every piece so far, in the order in which they came.
    #[must_use]
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// Every place where the bolt could grow, with its chance to be next.
    pub fn spots(&self) -> impl Iterator<Item = ([i32; 3], f32)> {
        let sum = self.chances.iter().sum::<f32>().max(f32::MIN_POSITIVE);
        let chances = self.chances.iter().map(move |c| c / sum);
        self.spots.iter().map(|s| s.cell).zip(chances)
    }

    /// The pieces from the first one to this one: the way that the current takes.
    #[must_use]
    pub fn way(&self, mut end: usize) -> Vec<usize> {
        let mut way = vec![end];
        while let Some(piece) = self.pieces.get(end)
            && piece.from != end
        {
            end = piece.from;
            way.push(end);
        }
        way.reverse();
        way
    }

    /// How many pieces grew out of each piece, and out of those. Thick channels feed many.
    #[must_use]
    pub fn feeds(&self) -> Vec<u32> {
        let mut feeds = vec![1; self.pieces.len()];
        for (i, piece) in self.pieces.iter().enumerate().rev() {
            if piece.from != i {
                feeds[piece.from] += feeds[i];
            }
        }
        feeds
    }

    /// How branched the bolt is: about 1 for a line and 2 for a full disc. Around each piece, it counts
    /// the others within two distances, and gives the power with which their number grows
    /// (correlation dimension). It needs some dozens of pieces.
    #[must_use]
    pub fn dimension(&self) -> Option<f64> {
        let [near, far] = [3.5_f64, 14.0];
        let mut pairs = [0_u32; 2];
        for (i, a) in self.pieces.iter().enumerate() {
            for b in &self.pieces[..i] {
                let squared: i32 = (0..3).map(|k| (a.cell[k] - b.cell[k]).pow(2)).sum();
                pairs[0] += u32::from(squared <= (near * near) as i32);
                pairs[1] += u32::from(squared <= (far * far) as i32);
            }
        }
        let [few, many] = pairs.map(f64::from);
        (self.pieces.len() >= 40).then(|| (many / few).ln() / (far / near).ln())
    }

    /// Voltage at any place. The ground and the metal have 0.
    #[must_use]
    pub fn voltage(&self, place: [f32; 3]) -> f32 {
        let bolt = self.pieces.iter().map(|p| self.effect(p.cell, place));
        let metal = self.metal.iter().zip(&self.charges);
        let metal = metal.map(|(cell, q)| q[0] * self.effect(*cell, place));
        self.storm.unwrap_or(0.0) * (place[1] + 0.5) + bolt.sum::<f32>() + metal.sum::<f32>()
    }

    /// Grows by up to `count` pieces, and stops when it hits something.
    pub fn grow(&mut self, count: usize) -> Option<Hit> {
        (0..count).find_map(|_| self.step())
    }

    /// Grows by one piece.
    pub fn step(&mut self) -> Option<Hit> {
        self.weigh();
        let chosen = self.choose()?;
        let piece = self.spots.swap_remove(chosen);
        self.voltage.swap_remove(chosen);
        self.chances.swap_remove(chosen);
        let metal = self.metal.contains(&piece.cell);
        self.add(piece);
        match (metal, self.storm) {
            (true, _) => Some(Hit::Metal),
            (_, Some(_)) if piece.cell[1] == 0 => Some(Hit::Ground),
            _ => None,
        }
    }

    /// The chance of each spot: how much lower its voltage is than at the worst one, to a power.
    fn weigh(&mut self) {
        let [mut low, mut high] = [f32::INFINITY, f32::NEG_INFINITY];
        for [bolt, metal] in &self.voltage {
            low = low.min(bolt + metal);
            high = high.max(bolt + metal);
        }
        let scale = 1.0 / (high - low).max(1e-9);
        let picky = self.picky;
        self.chances.clear();
        let all = self.voltage.iter();
        self.chances
            .extend(all.map(|[bolt, metal]| (scale * (high - bolt - metal)).powi(picky)));
    }

    fn choose(&mut self) -> Option<usize> {
        let sum = self.chances.iter().sum::<f32>();
        let mut left = sum * self.random.unit_f32();
        let found = self.chances.iter().position(|chance| {
            left -= chance;
            left < 0.0
        });
        // With a single spot, nothing is lower than the worst one.
        found.or_else(|| self.spots.len().checked_sub(1))
    }

    fn add(&mut self, piece: Piece) {
        let Piece { cell, .. } = piece;
        if let Some(i) = self.index(cell) {
            self.cells[i] = Cell::Bolt;
        }
        let me = self.pieces.len();
        self.pieces.push(piece);
        let mirror = self.storm.is_some();
        for (spot, voltage) in self.spots.iter().zip(&mut self.voltage) {
            voltage[0] += effect(cell, spot.cell.map(|k| k as f32), mirror);
        }
        for (metal, outside) in self.metal.iter().zip(&mut self.outside) {
            *outside += effect(cell, metal.map(|k| k as f32), mirror);
        }
        self.settle();
        let largest = self.charges.iter().fold(0.0_f32, |m, q| m.max(q[0].abs()));
        if (self.charges.iter()).any(|q| (q[0] - q[1]).abs() > 0.01 * largest) {
            self.tell_spots();
        }

        for near in 0..27 {
            let step = [near % 3 - 1, near / 3 % 3 - 1, near / 9 - 1];
            let next = std::array::from_fn(|k| cell[k] + step[k]);
            let Some(i) = self.index(next) else { continue };
            if !matches!(self.cells[i], Cell::Air | Cell::Metal) {
                continue;
            }
            self.cells[i] = Cell::Spot;
            let place = next.map(|k| k as f32);
            let storm = self.storm.unwrap_or(0.0) * height(next);
            let bolt = self.pieces.iter().map(|p| self.effect(p.cell, place));
            let voltage = [storm + bolt.sum::<f32>(), self.metal_voltage(place)];
            self.spots.push(Piece {
                cell: next,
                from: me,
            });
            self.voltage.push(voltage);
        }
    }

    /// Corrects the charges until each piece of metal has the voltage 0 (Gauss-Seidel).
    fn settle(&mut self) {
        for _ in 0..200 {
            if self.correct() < 1e-3 {
                break;
            }
        }
    }

    /// One round of corrections. Gives the largest one.
    fn correct(&mut self) -> f32 {
        let mut largest = 0.0_f32;
        for i in 0..self.metal.len() {
            let place = self.metal[i].map(|k| k as f32);
            let mut others = self.outside[i];
            for (j, cell) in self.metal.iter().enumerate() {
                if j != i {
                    others += self.charges[j][0] * self.effect(*cell, place);
                }
            }
            let charge = -others / self.effect(self.metal[i], place);
            largest = largest.max((charge - self.charges[i][0]).abs());
            self.charges[i][0] = charge;
        }
        largest
    }

    fn tell_spots(&mut self) {
        for charge in &mut self.charges {
            charge[1] = charge[0];
        }
        for i in 0..self.spots.len() {
            self.voltage[i][1] = self.metal_voltage(self.spots[i].cell.map(|k| k as f32));
        }
    }

    fn metal_voltage(&self, place: [f32; 3]) -> f32 {
        let all = self.metal.iter().zip(&self.charges);
        all.map(|(cell, q)| q[1] * self.effect(*cell, place)).sum()
    }

    fn effect(&self, charge: [i32; 3], place: [f32; 3]) -> f32 {
        effect(charge, place, self.storm.is_some())
    }

    fn index(&self, cell: [i32; 3]) -> Option<usize> {
        let [columns, rows, _] = self.size;
        let inside = (0..3).all(|k| (0..self.size[k] as i32).contains(&cell[k]));
        let [x, y, z] = cell.map(|k| k as usize);
        inside.then(|| x + columns * (y + rows * z))
    }
}

/// Height of the middle of a cell above the ground.
fn height(cell: [i32; 3]) -> f32 {
    cell[1] as f32 + 0.5
}

/// Voltage from one charge, and from its mirror image in the ground if there is one.
#[must_use]
pub fn effect(charge: [i32; 3], place: [f32; 3], mirror: bool) -> f32 {
    let [x, y, z] = std::array::from_fn(|k| place[k] - charge[k] as f32);
    let side = x * x + z * z;
    let up = place[1] + charge[1] as f32 + 1.0;
    let real = RADIUS / (side + y * y).max(RADIUS * RADIUS).sqrt();
    let image = RADIUS / (side + up * up).max(RADIUS * RADIUS).sqrt();
    if mirror { real - image } else { real }
}
