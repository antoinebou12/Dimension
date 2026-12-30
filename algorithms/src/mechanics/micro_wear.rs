//! Wear at the peaks that really touch.
//!
//! A rough body lies on a hard, smooth plate, and only its highest peaks touch. There, the pressure
//! grows until the material yields, which is at about its hardness. So the area that really touches
//! is the load divided by the hardness, however large the body looks. When the body slides, each
//! small spot wears by Archard's law with its own pressure. The peaks get flat, more of them touch,
//! and the pressure falls. All spots together still lose what the law says for the whole body.
//!
//! The body is a grid of heights, and each cell is a spring that yields at the hardness. The plate
//! goes down until the cells above it carry the load. A coat of paint may lie on top, with a
//! hardness and a wear coefficient of its own. It disappears on the peaks and stays in the valleys.
//!
//! What is left out: the peaks do not feel each other, new roughness does not appear, and the dust
//! leaves at once. A rub costs a few passes over all cells.
//!
//! Sources:
//! - F. P. Bowden, D. Tabor, "The Area of Contact between Stationary and between Moving Surfaces",
//!   Proceedings of the Royal Society A, 1939, for the area that yields.
//! - J. F. Archard, "Contact and Rubbing of Flat Surfaces", Journal of Applied Physics, 1953.
//! - J. A. Greenwood, J. B. P. Williamson, "Contact of nominally flat surfaces", Proceedings of the
//!   Royal Society A, 1966, for the peaks. See [`rough_contact`](super::rough_contact).

use super::rough_contact::{Contact, Grid, RoughSurface};
use super::wear::{Material, WearError};

/// What a rough body is made of, from the outside to the inside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skin {
    /// The body. What sticks to the plate is not followed, so [`Material::sticks`] has no effect.
    pub body: Material,
    /// The paint on top of it.
    pub paint: Material,
    /// Thickness of the paint, or 0 without paint.
    pub thickness: f64,
    /// Pressure per depth that a peak is pressed in, before it yields.
    pub stiffness: f64,
}

/// One rub of a body on the plate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rub {
    /// Force on the body.
    pub load: f64,
    /// Way that it slides.
    pub way: f64,
    /// Area of a cell.
    pub cell: f64,
}

impl Skin {
    /// Finds the pressure in each cell, so that all of them together carry the load, and returns the
    /// height of the plate.
    ///
    /// `fresh` holds the heights of the body without paint, and `worn` what each cell has lost. The
    /// cells also give way while they wear during this rub. With `p = stiffness · (depth − rate · p ·
    /// way)` a cell cannot lose more than its depth under the plate, so no way is too long.
    ///
    /// If the load is more than all cells can carry at their hardness, the pressure rises above it.
    pub fn press(&self, fresh: &[f64], worn: &[f64], rub: &Rub, pressure: &mut Vec<f64>) -> f64 {
        // Height, spring and limit of each cell.
        let [paint, body] = [&self.paint, &self.body].map(|top| {
            let spring = self.stiffness / (1.0 + self.stiffness * top.rate() * rub.way);
            (spring, top.hardness)
        });
        let cell = |(fresh, worn): (&f64, &f64)| {
            let (spring, limit) = if *worn < self.thickness { paint } else { body };
            (fresh + self.thickness - worn, spring, limit)
        };
        let cells = || fresh.iter().zip(worn).map(cell);
        let wanted = rub.load / rub.cell;
        let most: f64 = cells().map(|(_, _, limit)| limit).sum();
        let rise = (wanted / most).max(1.0);

        // Nothing touches at the higher end, and everything yields at the lower one.
        let mut high = cells().map(|c| c.0).fold(f64::MIN, f64::max);
        let mut low = cells()
            .map(|(height, spring, limit)| height - rise * limit / spring)
            .fold(high, f64::min);
        // If all cells that touch yield, their number is known, and the lowest of them is the place
        // to start.
        let yielding = (wanted / (rise * most) * fresh.len() as f64) as usize;
        pressure.clear();
        pressure.extend(cells().map(|c| c.0));
        let mut plate = low;
        if let Some(last) = pressure.len().checked_sub(1) {
            let (_, start, _) =
                pressure.select_nth_unstable_by(yielding.min(last), |a, b| b.total_cmp(a));
            plate = (*start - body.1 / body.0).max(low);
        }
        for _ in 0..200 {
            let (mut carried, mut slope) = (0.0, 0.0);
            for (height, spring, limit) in cells() {
                let force = spring * (height - plate);
                if force >= rise * limit {
                    carried += rise * limit;
                } else if force > 0.0 {
                    carried += force;
                    slope += spring;
                }
            }
            if (carried - wanted).abs() <= 1e-13 * wanted {
                break;
            }
            if carried > wanted {
                low = plate;
            } else {
                high = plate;
            }
            // The load is made of straight pieces, so Newton's method hits as soon as it is on the
            // right one. Halving brings it there.
            let next = plate + (carried - wanted) / slope;
            plate = if next > low && next < high {
                next
            } else {
                0.5 * (low + high)
            };
            if high - low <= f64::EPSILON * high.abs().max(low.abs()) {
                break;
            }
        }
        pressure.clear();
        pressure.extend(
            cells().map(|(height, spring, limit)| {
                (spring * (height - plate)).clamp(0.0, rise * limit)
            }),
        );
        plate
    }

    /// Presses, and then takes from each cell what Archard's law says for its own pressure. Returns
    /// the height of the plate.
    pub fn rub(&self, fresh: &[f64], worn: &mut [f64], rub: &Rub, pressure: &mut Vec<f64>) -> f64 {
        let plate = self.press(fresh, worn, rub, pressure);
        for (worn, pressure) in worn.iter_mut().zip(pressure) {
            if *pressure > 0.0 {
                *worn += self.gone(*worn, *pressure * rub.way);
            }
        }
        plate
    }

    /// Depth that a cell loses for a pressure times way. If the paint runs out, the rest of the way
    /// wears the body.
    fn gone(&self, worn: f64, work: f64) -> f64 {
        let left = self.thickness - worn;
        if left <= 0.0 {
            return self.body.rate() * work;
        }
        let paint = self.paint.rate() * work;
        if paint <= left {
            return paint;
        }
        left + self.body.rate() * (work - left / self.paint.rate())
    }
}

/// A rough body that rubs on a hard, smooth plate.
///
/// All lengths have the same unit, and a hardness is a force per length squared. With newtons and
/// millimeters, that is N/mm², the same as MPa.
///
/// # Examples
/// ```
/// use algorithms::mechanics::micro_wear::MicroWear;
/// use algorithms::mechanics::wear::{Material, archard};
///
/// let steel = Material { hardness: 2000.0, coefficient: 1e-3, sticks: 0.0 };
/// // Four peaks with different heights, on cells of 0.01 mm.
/// let mut body = MicroWear::new(&[4e-3, 1e-3, 3e-3, 2e-3], 2, 0.01, steel)?;
/// body.set_load(0.1)?;
/// body.rub(1.0);
/// let [_, lost] = body.volumes();
/// assert!((lost / archard(1e-3, 0.1, 1.0, 2000.0) - 1.0).abs() < 1e-9);
/// // The lowest one never touched.
/// assert_eq!(body.worn()[1], 0.0);
/// # Ok::<(), algorithms::mechanics::wear::WearError>(())
/// ```
#[derive(Debug, Clone)]
pub struct MicroWear {
    skin: Skin,
    width: usize,
    /// Edge of a cell.
    cell: f64,
    fresh: Vec<f64>,
    worn: Vec<f64>,
    pressure: Vec<f64>,
    load: f64,
    way: f64,
    work: f64,
    plate: f64,
    lowest: f64,
}

impl MicroWear {
    /// Takes the heights of a body, row by row with `width` cells per row of the size `cell`.
    ///
    /// # Errors
    /// [`WearError`] if the heights do not fill the rows, or if a number is out of range.
    pub fn new(
        heights: &[f64],
        width: usize,
        cell: f64,
        body: Material,
    ) -> Result<Self, WearError> {
        if heights.is_empty() || width == 0 || !heights.len().is_multiple_of(width) {
            return Err(WearError::Size);
        }
        if !heights.iter().all(|height| height.is_finite()) {
            return Err(WearError::Value("a height"));
        }
        if !(cell.is_finite() && cell > 0.0) {
            return Err(WearError::Value("the size of a cell"));
        }
        body.check()?;
        let count = heights.len() as f64;
        let mean = heights.iter().sum::<f64>() / count;
        let spread = heights.iter().map(|h| (h - mean).powi(2)).sum::<f64>() / count;
        // Peaks yield early. A flat body has no peaks, and there the number hardly matters.
        let give = (0.02 * spread.sqrt()).max(1e-6 * cell);
        let mut new = Self {
            skin: Skin {
                body,
                paint: body,
                thickness: 0.0,
                stiffness: body.hardness / give,
            },
            width,
            cell,
            fresh: heights.to_vec(),
            worn: vec![0.0; heights.len()],
            pressure: Vec::new(),
            load: 0.01 * body.hardness * count * cell * cell,
            way: 0.0,
            work: 0.0,
            plate: 0.0,
            lowest: f64::INFINITY,
        };
        new.rest();
        Ok(new)
    }

    /// Takes the heights of a [`RoughSurface`] at the points of a grid with square cells. Valleys
    /// below `floor` are filled up.
    ///
    /// # Errors
    /// As in [`MicroWear::new`], and if the cells are not square.
    pub fn from_peaks(
        surface: &RoughSurface,
        floor: f64,
        grid: &Grid,
        body: Material,
    ) -> Result<Self, WearError> {
        if grid.step[0] != grid.step[1] {
            return Err(WearError::Value("the size of a cell"));
        }
        let free = surface.heights(f64::INFINITY, floor, grid);
        Self::new(&free, grid.size[0], grid.step[0], body)
    }

    /// Puts a fresh coat of paint on the body, equally thick everywhere. The body gets new too.
    ///
    /// # Errors
    /// [`WearError::Value`] if a number is out of range, or if the paint is too soft for the load.
    pub fn paint(&mut self, thickness: f64, paint: Material) -> Result<(), WearError> {
        paint.check()?;
        if !(thickness.is_finite() && thickness >= 0.0) {
            return Err(WearError::Value("the thickness of the paint"));
        }
        let skin = Skin {
            paint,
            thickness,
            ..self.skin
        };
        self.check_load(&skin, self.load)?;
        self.skin = skin;
        self.worn.fill(0.0);
        (self.way, self.work, self.lowest) = (0.0, 0.0, f64::INFINITY);
        self.rest();
        Ok(())
    }

    fn check_load(&self, skin: &Skin, load: f64) -> Result<(), WearError> {
        let mut softest = skin.body.hardness;
        if skin.thickness > 0.0 {
            softest = softest.min(skin.paint.hardness);
        }
        if load > 0.0 && load <= softest * self.visible_area() {
            Ok(())
        } else {
            Err(WearError::Value("the load"))
        }
    }

    /// Sets the force that presses the body on the plate.
    ///
    /// # Errors
    /// [`WearError::Value`] if it is not positive, or if the body would be crushed because even its
    /// whole visible area is too small to carry it.
    pub fn set_load(&mut self, load: f64) -> Result<(), WearError> {
        self.check_load(&self.skin, load)?;
        self.load = load;
        self.rest();
        Ok(())
    }

    /// Sets the pressure per depth before a peak yields.
    ///
    /// # Errors
    /// [`WearError::Value`] if it is not positive.
    pub fn set_stiffness(&mut self, stiffness: f64) -> Result<(), WearError> {
        if !(stiffness.is_finite() && stiffness > 0.0) {
            return Err(WearError::Value("the stiffness"));
        }
        self.skin.stiffness = stiffness;
        self.rest();
        Ok(())
    }

    /// Slides the body by a way that is not negative. One long rub takes the same volume as many
    /// short ones.
    pub fn rub(&mut self, way: f64) {
        let rub = self.now(way);
        let plate = self
            .skin
            .rub(&self.fresh, &mut self.worn, &rub, &mut self.pressure);
        self.way += way;
        self.work += self.load * way;
        self.lowest = self.lowest.min(plate);
        self.rest();
    }

    /// Finds the pressure of the body at rest.
    fn rest(&mut self) {
        let rub = self.now(0.0);
        self.plate = self
            .skin
            .press(&self.fresh, &self.worn, &rub, &mut self.pressure);
    }

    fn now(&self, way: f64) -> Rub {
        Rub {
            load: self.load,
            way,
            cell: self.cell * self.cell,
        }
    }

    /// What touches at the moment: the number of separate spots, their area and the load.
    #[must_use]
    pub fn contact(&self) -> Contact {
        let cell = self.cell * self.cell;
        let touching = self.pressure.iter().filter(|p| **p > 0.0).count();
        Contact {
            peaks: self.spots() as f64,
            area: touching as f64 * cell,
            load: self.pressure.iter().sum::<f64>() * cell,
        }
    }

    /// Groups of touching cells that share an edge.
    fn spots(&self) -> usize {
        let mut open: Vec<bool> = self.pressure.iter().map(|p| *p > 0.0).collect();
        let mut waiting = Vec::new();
        let mut spots = 0;
        for start in 0..open.len() {
            if !std::mem::replace(&mut open[start], false) {
                continue;
            }
            spots += 1;
            waiting.push(start);
            while let Some(i) = waiting.pop() {
                let x = i % self.width;
                let near = [
                    (x > 0).then(|| i - 1),
                    (x + 1 < self.width).then_some(i + 1),
                    i.checked_sub(self.width),
                    (i + self.width < open.len()).then_some(i + self.width),
                ];
                for next in near.into_iter().flatten() {
                    if std::mem::replace(&mut open[next], false) {
                        waiting.push(next);
                    }
                }
            }
        }
        spots
    }

    /// The area that one sees, with all valleys.
    #[must_use]
    pub fn visible_area(&self) -> f64 {
        self.fresh.len() as f64 * self.cell * self.cell
    }

    /// Volumes of paint and of the body that are gone, added up over all cells.
    #[must_use]
    pub fn volumes(&self) -> [f64; 2] {
        let sum = self.worn.iter().fold([0.0; 2], |[paint, body], worn| {
            let coat = worn.min(self.skin.thickness);
            [paint + coat, body + worn - coat]
        });
        sum.map(|depth| depth * self.cell * self.cell)
    }

    /// Load times way that Archard's law asks for to take away volumes of paint and of the body. For
    /// [`MicroWear::volumes`] it has to be [`MicroWear::work`].
    ///
    /// A material that does not wear has no answer, and gives a number that is not finite.
    #[must_use]
    pub fn work_for(&self, volumes: [f64; 2]) -> f64 {
        let materials = [&self.skin.paint, &self.skin.body];
        let work = |(volume, material): (f64, &Material)| {
            if volume == 0.0 {
                0.0
            } else {
                volume / material.rate()
            }
        };
        volumes.into_iter().zip(materials).map(work).sum()
    }

    /// Sum of load times way so far.
    #[must_use]
    pub fn work(&self) -> f64 {
        self.work
    }

    /// The way so far.
    #[must_use]
    pub fn way(&self) -> f64 {
        self.way
    }

    /// The force on the body.
    #[must_use]
    pub fn load(&self) -> f64 {
        self.load
    }

    /// Height of the plate at the moment.
    #[must_use]
    pub fn plate(&self) -> f64 {
        self.plate
    }

    /// The lowest height at which the plate has rubbed so far, and infinity before the first rub.
    /// Exactly the places that were higher have lost something.
    #[must_use]
    pub fn lowest(&self) -> f64 {
        self.lowest
    }

    /// Cells per row.
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// The materials.
    #[must_use]
    pub fn skin(&self) -> &Skin {
        &self.skin
    }

    /// Pressure in each cell at the moment.
    #[must_use]
    pub fn pressure(&self) -> &[f64] {
        &self.pressure
    }

    /// Depth that each cell has lost, of paint and of the body.
    #[must_use]
    pub fn worn(&self) -> &[f64] {
        &self.worn
    }

    /// Height of the new body in each cell, without paint.
    #[must_use]
    pub fn fresh(&self) -> &[f64] {
        &self.fresh
    }

    /// Height of the surface at the moment, with the paint that is left.
    pub fn heights(&self) -> impl Iterator<Item = f64> + '_ {
        let cells = self.fresh.iter().zip(&self.worn);
        cells.map(|(fresh, worn)| fresh + self.skin.thickness - worn)
    }

    /// Thickness of the paint that is left in each cell.
    pub fn paint_left(&self) -> impl Iterator<Item = f64> + '_ {
        let left = |worn: &f64| (self.skin.thickness - worn).max(0.0);
        self.worn.iter().map(left)
    }
}
