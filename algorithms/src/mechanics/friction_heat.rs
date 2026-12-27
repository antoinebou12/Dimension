//! Where the energy of friction goes: a table that gets warm below a puck that turns on it.
//!
//! The [`Puck`] presses equally hard everywhere, but its outer parts slide faster. So each piece of
//! the area gets a share of the heat that grows with its distance from the middle. In each step,
//! [`HeatedTable`] adds the energy that the puck has just lost, and then lets the heat spread with
//! [`Plate`].
//!
//! The energy comes from the exact formula of the puck, and the grid only says where it goes. So the
//! table holds as much heat as the puck has lost, for cells of any size and steps of any length.
//!
//! The model is a thin layer with one temperature for each cell. It takes up all of the heat: nothing
//! goes into the puck, into the air or deeper down. The heat does not change the friction. One step
//! costs O(cells).

use super::friction::{Puck, Support};
use crate::fields::diffusion::{MAX_RATE, Plate};

/// The upper layer of a table as a grid of square cells, with the puck in the middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tabletop {
    /// Cells in each row, and also the number of rows.
    pub side: usize,
    /// Width of a cell in meters.
    pub cell: f64,
    /// Energy that makes a square meter of the layer one degree warmer, in J/(m² K).
    pub capacity: f64,
    /// How quickly heat spreads in the layer (thermal diffusivity), in m²/s. With 0, it stays where
    /// it is.
    pub spreading: f64,
}

/// How warm a [`HeatedTable`] is at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Warmth {
    /// How much warmer each cell is than at the start, in degrees, row by row.
    pub rise: Vec<f64>,
    /// Seconds since the start.
    pub time: f64,
}

/// A table below a puck that turns until friction stops it.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::friction::{Puck, Support};
/// use algorithms::mechanics::friction_heat::{HeatedTable, Tabletop};
///
/// let support = Support::Ring(0.0);
/// let puck = Puck { mass: 1.0, radius: 0.1, press: 9.81, friction: 0.1, support };
/// let top = Tabletop { side: 48, cell: 0.005, capacity: 25.0, spreading: 4e-5 };
/// let mut table = HeatedTable::new(top, puck, 30.0).unwrap();
/// let mut warmth = table.cold();
/// for _ in 0..30 {
///     table.step(&mut warmth, 0.1);
/// }
/// // After 3 seconds the puck rests, and all of its energy, I ω² / 2, is in the table.
/// assert!((table.energy(&warmth) - 2.25).abs() < 1e-12);
/// ```
#[derive(Debug, Clone)]
pub struct HeatedTable {
    top: Tabletop,
    puck: Puck,
    start: f64,
    plate: Plate,
    /// The cells that the puck heats, and which part of the energy each of them gets.
    shares: Vec<(usize, f64)>,
    scratch: Vec<f64>,
}

impl HeatedTable {
    /// A table below a puck that starts with the spin `start` in radians per second.
    ///
    /// A ring that is thinner than a cell heats a band with the width of one cell. A puck on a point
    /// heats nothing.
    ///
    /// `None` if [`Puck::spin`] has no answer for this puck, if it does not fit on the table or is
    /// smaller than a cell, if cell or capacity are not larger than 0, or if the spreading is negative.
    #[must_use]
    pub fn new(top: Tabletop, puck: Puck, start: f64) -> Option<Self> {
        puck.spin(start, 0.0)?;
        let Tabletop {
            side,
            cell,
            capacity,
            spreading,
        } = top;
        // Written this way around, NaN fails as well.
        let possible = cell > 0.0 && capacity > 0.0 && spreading >= 0.0;
        let finite = [cell, capacity, spreading].iter().all(|v| v.is_finite());
        // From here on, lengths count in cells.
        let (middle, radius) = (0.5 * side as f64, puck.radius / cell);
        let fits = radius + 0.5 <= middle && radius >= 1.0;
        if !(possible && finite && fits) {
            return None;
        }
        let mut shares = vec![];
        if let Support::Ring(inner) = puck.support {
            let (center, half) = (0.5 * (1.0 + inner) * radius, 0.5 * (1.0 - inner) * radius);
            for i in 0..side * side {
                let from_middle = |k: usize| k as f64 + 0.5 - middle;
                let distance = from_middle(i % side).hypot(from_middle(i / side));
                if (distance - center).abs() <= half.max(0.5) {
                    // Friction is the same everywhere, and the way grows with the distance.
                    shares.push((i, distance));
                }
            }
            let sum: f64 = shares.iter().map(|(_, share)| share).sum();
            shares.iter_mut().for_each(|(_, share)| *share /= sum);
        }
        Some(Self {
            top,
            puck,
            start,
            plate: Plate::new(side, side),
            shares,
            scratch: vec![0.0; side * side],
        })
    }

    /// The table at the start, equally warm everywhere.
    #[must_use]
    pub fn cold(&self) -> Warmth {
        Warmth {
            rise: vec![0.0; self.scratch.len()],
            time: 0.0,
        }
    }

    /// Energy that makes one cell one degree warmer, in J/K.
    fn cell_capacity(&self) -> f64 {
        self.top.capacity * self.top.cell * self.top.cell
    }

    /// Heat in the table since the start, in joules.
    #[must_use]
    pub fn energy(&self, warmth: &Warmth) -> f64 {
        self.cell_capacity() * warmth.rise.iter().sum::<f64>()
    }

    /// Lets `step` seconds pass. `warmth` must come from [`Self::cold`] of a table with as many cells.
    ///
    /// The puck may stop in the middle of a step. If the step is too long for [`Plate::heat_explicit`],
    /// the heat spreads in several shorter ones. A step that is not larger than 0 changes nothing.
    pub fn step(&mut self, warmth: &mut Warmth, step: f64) {
        if !(step > 0.0 && step.is_finite()) {
            return;
        }
        let lost = |time| self.puck.spin(self.start, time).map_or(0.0, |s| s.lost);
        let next = warmth.time + step;
        let warmer = (lost(next) - lost(warmth.time)) / self.cell_capacity();
        for &(cell, share) in &self.shares {
            warmth.rise[cell] += warmer * share;
        }
        let rate = self.top.spreading * step / (self.top.cell * self.top.cell);
        let pieces = (rate / MAX_RATE).ceil();
        for _ in 0..pieces as usize {
            self.plate
                .heat_explicit(&mut warmth.rise, rate / pieces, &mut self.scratch);
        }
        warmth.time = next;
    }
}
