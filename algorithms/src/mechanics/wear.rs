//! Two bodies that rub on each other: both wear, and a part of what they lose sticks to the other.
//!
//! Archard's law says how much is lost: twice the load or twice the way takes twice the volume,
//! and a body that is twice as hard loses half of it. Applied to every small cell of the contact,
//! the pressure takes the place of the load. The pressure comes from an elastic foundation, a bed
//! of springs that do not know of each other: where the bodies overlap more, they press harder.
//!
//! Some of the loose material sticks to the other body as a film. Rubbing also carries the film
//! away, the more the thicker it is, so the film grows until gain and loss are equal.
//!
//! The bodies are grids of heights. A grid that is one cell deep gives a cut through the bodies in
//! 2D. One step moves the block by one cell and costs O(cells of the block).
//!
//! Sources:
//! - J. F. Archard, "Contact and Rubbing of Flat Surfaces", Journal of Applied Physics, 1953.
//! - K. L. Johnson, "Contact Mechanics", 1985, section 4.3, for the elastic foundation.
//! - N. Fillot, I. Iordanoff, Y. Berthier, "Wear modeling and the third body concept", Wear, 2007,
//!   for the balance of a layer between material that comes and material that goes.

use std::error::Error;
use std::fmt;

/// Input that cannot rub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WearError {
    /// The heights do not fill the grid of the block, or a grid is empty.
    Size,
    /// The block is larger than the plate.
    TooLarge,
    /// A number is negative, infinite or not a number. Sizes and hardness must not be zero either.
    Value(&'static str),
}

impl fmt::Display for WearError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size => write!(f, "the heights do not fill the grid"),
            Self::TooLarge => write!(f, "the block is larger than the plate"),
            Self::Value(name) => write!(f, "{name} is out of range"),
        }
    }
}

impl Error for WearError {}

/// Volume that a body loses by Archard's law, in mm³.
///
/// `load` is in newtons, `way` in millimeters and `hardness` in N/mm² (the same as MPa). The
/// coefficient has no unit. It is measured, and lies between 10⁻⁸ and 10⁻² for most pairs.
///
/// # Examples
/// ```
/// use algorithms::mechanics::wear::archard;
///
/// // Mild steel that slides on steel for a kilometer under 20 N.
/// let lost = archard(1e-4, 20.0, 1e6, 1500.0);
/// assert!((lost - 1.333).abs() < 1e-3);
/// ```
#[must_use]
pub fn archard(coefficient: f64, load: f64, way: f64, hardness: f64) -> f64 {
    coefficient * load * way / hardness
}

/// Volume that a body loses by the energy law, in mm³: `coefficient · friction · load · way`.
///
/// Archard's law counts load times way. This law counts the work of friction, so the same load and
/// the same way take more from a pair with more friction. The coefficient is a volume per work, in
/// mm³ per N·mm. For coatings and steel, a measured line fits it well, but steel loses nothing before
/// a certain amount of work, which this function leaves out.
///
/// Source: S. Fouvry, T. Liskiewicz, P. Kapsa, S. Hannel, E. Sauger, "An energy description of wear
/// mechanisms and its applications to oscillating sliding contacts", Wear, 2003, equations 1 to 3.
///
/// # Examples
/// ```
/// use algorithms::mechanics::wear::{archard, energy_coefficient, energy_wear};
///
/// // Both laws agree at a friction of 0.4, and only there.
/// let coefficient = energy_coefficient(1e-4, 1500.0, 0.4);
/// let [same, more] = [0.4, 0.8].map(|friction| energy_wear(coefficient, friction, 20.0, 1e6));
/// assert!((same / archard(1e-4, 20.0, 1e6, 1500.0) - 1.0).abs() < 1e-12);
/// assert!((more / same - 2.0).abs() < 1e-12);
/// ```
#[must_use]
pub fn energy_wear(coefficient: f64, friction: f64, load: f64, way: f64) -> f64 {
    coefficient * friction * load * way
}

/// Coefficient of the energy law that gives the same wear as Archard's `coefficient` for a pair with
/// this friction, in mm³ per N·mm.
#[must_use]
pub fn energy_coefficient(coefficient: f64, hardness: f64, friction: f64) -> f64 {
    coefficient / (hardness * friction)
}

/// What a body is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    /// Hardness in N/mm².
    pub hardness: f64,
    /// Wear coefficient of Archard's law.
    pub coefficient: f64,
    /// Share of the lost material that sticks to the other body, from 0 to 1.
    pub sticks: f64,
}

impl Material {
    /// Depth that the body loses per pressure and way.
    pub(super) fn rate(&self) -> f64 {
        self.coefficient / self.hardness
    }

    pub(super) fn check(&self) -> Result<(), WearError> {
        if !(self.hardness.is_finite() && self.hardness > 0.0) {
            return Err(WearError::Value("the hardness"));
        }
        if !(self.coefficient.is_finite() && self.coefficient >= 0.0) {
            return Err(WearError::Value("the wear coefficient"));
        }
        if !(0.0..=1.0).contains(&self.sticks) {
            return Err(WearError::Value("the share that sticks"));
        }
        Ok(())
    }
}

/// What happened to one surface so far, cell by cell, in millimeters.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    /// Cells per row.
    pub width: usize,
    /// Depth that the body has lost.
    pub worn: Vec<f64>,
    /// Thickness of the film from the other body.
    pub film: Vec<f64>,
    /// Volume that the body has lost, in mm³.
    pub lost: f64,
}

impl Surface {
    fn new(width: usize, depth: usize) -> Self {
        Self {
            width,
            worn: vec![0.0; width * depth],
            film: vec![0.0; width * depth],
            lost: 0.0,
        }
    }

    /// How far the surface of a cell has moved into the body, with the film on top.
    #[inline]
    fn change(&self, i: usize) -> f64 {
        self.worn[i] - self.film[i]
    }
}

/// A block that slides on a plate.
#[derive(Debug, Clone)]
pub struct Rubbing {
    /// Material of the block and of the plate. Use [`Rubbing::set_materials`] to change them.
    materials: [Material; 2],
    /// Force that presses the block on the plate, in newtons.
    load: f64,
    /// Pressure per millimeter of overlap, in N/mm³.
    stiffness: f64,
    /// Pressure times way after which 63 % of a film is gone, in N/mm.
    hold: f64,
    /// Height of the underside of the block above its lowest point, before any wear.
    shape: Vec<f64>,
    block: Surface,
    plate: Surface,
    /// Edge of a cell in millimeters.
    cell: f64,
    /// Cell of the plate under the first cell of the block.
    place: [usize; 2],
    way: f64,
    /// How far the block is lifted against the plate, so that the springs carry the load.
    lift: f64,
    overlap: Vec<f64>,
    pressure: Vec<f64>,
}

impl Rubbing {
    /// Puts a block on a new plate, in the middle.
    ///
    /// `shape` holds the height of the underside of the block for each cell, row by row, with
    /// `size` = `[cells per row, rows]`. `plate` is the size of the plate in the same way.
    ///
    /// # Errors
    /// [`WearError`] if a size does not fit or a number is out of range.
    ///
    /// # Examples
    /// ```
    /// use algorithms::mechanics::wear::{Material, Rubbing};
    ///
    /// let soft = Material { hardness: 200.0, coefficient: 1e-3, sticks: 0.5 };
    /// let hard = Material { hardness: 800.0, ..soft };
    /// // A flat block of 4 × 4 mm that slides back and forth under 10 N.
    /// let mut pair = Rubbing::new(&[0.0; 16], [4, 4], [12, 6], 1.0, [soft, hard])?;
    /// pair.set_load(10.0)?;
    /// for _ in 0..100 {
    ///     pair.slide_to([8, 1]);
    ///     pair.slide_to([0, 1]);
    /// }
    /// // The hard plate loses a quarter of what the soft block loses.
    /// assert!((pair.block().lost / pair.plate().lost - 4.0).abs() < 1e-9);
    /// # Ok::<(), algorithms::mechanics::wear::WearError>(())
    /// ```
    pub fn new(
        shape: &[f64],
        size: [usize; 2],
        plate: [usize; 2],
        cell: f64,
        materials: [Material; 2],
    ) -> Result<Self, WearError> {
        if shape.is_empty() || Some(shape.len()) != size[0].checked_mul(size[1]) {
            return Err(WearError::Size);
        }
        if size[0] > plate[0] || size[1] > plate[1] {
            return Err(WearError::TooLarge);
        }
        if !(cell.is_finite() && cell > 0.0) {
            return Err(WearError::Value("the size of a cell"));
        }
        if !shape.iter().all(|height| height.is_finite()) {
            return Err(WearError::Value("a height"));
        }
        let mut pair = Self {
            materials,
            load: 1.0,
            stiffness: 1e4,
            hold: 100.0,
            shape: shape.to_vec(),
            block: Surface::new(size[0], size[1]),
            plate: Surface::new(plate[0], plate[1]),
            cell,
            place: [(plate[0] - size[0]) / 2, (plate[1] - size[1]) / 2],
            way: 0.0,
            lift: 0.0,
            overlap: vec![0.0; shape.len()],
            pressure: vec![0.0; shape.len()],
        };
        pair.set_materials(materials)?;
        pair.press(0.0);
        Ok(pair)
    }

    /// Changes the materials of the block and the plate. What is worn stays worn.
    ///
    /// # Errors
    /// [`WearError::Value`] if a number is out of range.
    pub fn set_materials(&mut self, materials: [Material; 2]) -> Result<(), WearError> {
        materials.iter().try_for_each(Material::check)?;
        self.materials = materials;
        Ok(())
    }

    /// Sets the force on the block in newtons.
    ///
    /// # Errors
    /// [`WearError::Value`] if the load is not positive.
    pub fn set_load(&mut self, load: f64) -> Result<(), WearError> {
        if !(load.is_finite() && load > 0.0) {
            return Err(WearError::Value("the load"));
        }
        self.load = load;
        self.press(0.0);
        Ok(())
    }

    /// Sets the pressure per millimeter of overlap in N/mm³. Soft bodies touch in more places.
    ///
    /// # Errors
    /// [`WearError::Value`] if the stiffness is not positive.
    pub fn set_stiffness(&mut self, stiffness: f64) -> Result<(), WearError> {
        if !(stiffness.is_finite() && stiffness > 0.0) {
            return Err(WearError::Value("the stiffness"));
        }
        self.stiffness = stiffness;
        self.press(0.0);
        Ok(())
    }

    /// Sets how well a film holds: the pressure times way after which 63 % of it is gone, in N/mm.
    ///
    /// # Errors
    /// [`WearError::Value`] if the number is not positive.
    pub fn set_hold(&mut self, hold: f64) -> Result<(), WearError> {
        if !(hold.is_finite() && hold > 0.0) {
            return Err(WearError::Value("the hold"));
        }
        self.hold = hold;
        Ok(())
    }

    /// Slides the block to a cell of the plate and wears both on the way.
    ///
    /// `place` is the cell under the first cell of the block. The block stops at the edge of the
    /// plate. Returns the number of steps.
    pub fn slide_to(&mut self, place: [usize; 2]) -> usize {
        let from = self.place;
        let to = [0, 1].map(|axis| place[axis].min(self.farthest()[axis]));
        let steps = from[0].abs_diff(to[0]).max(from[1].abs_diff(to[1]));
        for step in 1..=steps {
            // The nearest cell to the straight line. Both numbers stay small, so nothing overflows.
            let next = [0, 1].map(|axis| {
                let way = from[axis].abs_diff(to[axis]) * step;
                let way = (2 * way + steps) / (2 * steps);
                if to[axis] > from[axis] {
                    from[axis] + way
                } else {
                    from[axis] - way
                }
            });
            let sideways = [0, 1].map(|axis| next[axis].abs_diff(self.place[axis]) as f64);
            self.place = next;
            self.rub(self.cell * sideways[0].hypot(sideways[1]));
        }
        steps
    }

    /// The largest place that keeps the block on the plate.
    #[must_use]
    pub fn farthest(&self) -> [usize; 2] {
        let rows = |surface: &Surface| surface.worn.len() / surface.width;
        [
            self.plate.width - self.block.width,
            rows(&self.plate) - rows(&self.block),
        ]
    }

    /// Finds the pressure in every cell, so that all of it together carries the load.
    ///
    /// The bodies also give way while they wear during this step, which lowers the pressure. With
    /// `p = stiffness · (overlap − rate · p · way)` the step cannot take away more than the overlap,
    /// so no load and no step is too large. Solved for `p`, it is a softer spring.
    fn press(&mut self, way: f64) {
        let rate = self.materials[0].rate() + self.materials[1].rate();
        let stiffness = self.stiffness / (1.0 + self.stiffness * rate * way);
        let width = self.block.width;
        for (z, row) in self.overlap.chunks_exact_mut(width).enumerate() {
            let below = (self.place[1] + z) * self.plate.width + self.place[0];
            for (x, overlap) in row.iter_mut().enumerate() {
                let i = z * width + x;
                *overlap = -(self.shape[i] + self.block.change(i)) - self.plate.change(below + x);
            }
        }
        let total = self.load / (stiffness * self.cell * self.cell);
        self.lift = lift(&self.overlap, total, self.lift);
        for (pressure, overlap) in self.pressure.iter_mut().zip(&self.overlap) {
            *pressure = stiffness * (overlap - self.lift).max(0.0);
        }
    }

    /// Wears both bodies while the block moves by `way` to its present place.
    fn rub(&mut self, way: f64) {
        self.press(way);
        self.way += way;
        let area = self.cell * self.cell;
        let [block, plate] = self.materials;
        let width = self.block.width;
        for (i, &pressure) in self.pressure.iter().enumerate() {
            if pressure <= 0.0 {
                continue;
            }
            let below = (self.place[1] + i / width) * self.plate.width + self.place[0] + i % width;
            let work = pressure * way;
            let gone = [block.rate() * work, plate.rate() * work];
            self.block.worn[i] += gone[0];
            self.plate.worn[below] += gone[1];
            self.block.lost += gone[0] * area;
            self.plate.lost += gone[1] * area;
            // d film / d work = sticks · rate − film / hold, solved exactly for this step.
            let stays = (-work / self.hold).exp();
            let film = |old: f64, from: Material| {
                let limit = from.sticks * from.rate() * self.hold;
                limit + (old - limit) * stays
            };
            self.plate.film[below] = film(self.plate.film[below], block);
            self.block.film[i] = film(self.block.film[i], plate);
        }
    }

    /// Thickness at which the film on the plate, and the film on the block, stop growing.
    #[must_use]
    pub fn film_limits(&self) -> [f64; 2] {
        self.materials
            .map(|from| from.sticks * from.rate() * self.hold)
    }

    /// Volume of the films on the block and on the plate, in mm³.
    #[must_use]
    pub fn stuck(&self) -> [f64; 2] {
        let area = self.cell * self.cell;
        [&self.block, &self.plate].map(|surface| surface.film.iter().sum::<f64>() * area)
    }

    /// Volume that left the contact as dust, in mm³: what was lost and does not stick anywhere.
    #[must_use]
    pub fn debris(&self) -> f64 {
        let [on_block, on_plate] = self.stuck();
        self.block.lost + self.plate.lost - on_block - on_plate
    }

    /// The underside of the block.
    #[must_use]
    pub fn block(&self) -> &Surface {
        &self.block
    }

    /// The plate.
    #[must_use]
    pub fn plate(&self) -> &Surface {
        &self.plate
    }

    /// Cell of the plate under the first cell of the block.
    #[must_use]
    pub fn place(&self) -> [usize; 2] {
        self.place
    }

    /// The way that the block has gone, in millimeters.
    #[must_use]
    pub fn way(&self) -> f64 {
        self.way
    }

    /// Pressure under each cell of the block in N/mm², row by row.
    #[must_use]
    pub fn pressure(&self) -> &[f64] {
        &self.pressure
    }

    /// Height of the lowest point of the new block above the new plate. It sinks while both wear.
    #[must_use]
    pub fn height(&self) -> f64 {
        self.lift
    }

    /// Height of the underside of a cell of the block above its lowest point when it was new.
    #[must_use]
    pub fn underside(&self, i: usize) -> f64 {
        self.shape[i] + self.block.change(i)
    }
}

/// Finds the `lift` for which the parts of the overlaps above it sum to `total`.
///
/// The sum falls as the lift grows, and it is a chain of straight pieces that bends one way only.
/// Newton's method therefore never jumps past the answer after its first step, and it is done as
/// soon as the same cells touch as before.
fn lift(overlaps: &[f64], total: f64, start: f64) -> f64 {
    let mut lift = start;
    let mut before = 0;
    loop {
        let (mut sum, mut count) = (0.0, 0);
        for &overlap in overlaps {
            if overlap > lift {
                sum += overlap;
                count += 1;
            }
        }
        if count == 0 {
            // The start was too high. As if all cells touched, which is never too high.
            (sum, count) = (overlaps.iter().sum(), overlaps.len());
        }
        lift = (sum - total) / count as f64;
        if count == before {
            return lift;
        }
        before = count;
    }
}
