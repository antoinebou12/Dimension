//! Clouds that form, grow and rain, in a slice of the sky.
//!
//! Air that rises comes under less pressure, gets wider, and cools by about one degree for every
//! hundred meters. Cold air can hold less vapor, so at some height the vapor turns into droplets, and
//! you see a cloud. This sets heat free, the air stays warmer than the air around it, and rises on.
//! Droplets that join become rain. It falls, partly dries on its way, and cools the air below.
//!
//! The flow is the grid of [`super::stable_fluids`], with four numbers that travel along: heat, vapor,
//! droplets and rain.
//!
//! # Sources
//!
//! Hädrich, Makowski, Pałubicki, Banuti, Pirk, Michels, *Stormscapes: Simulating Cloud Dynamics in the
//! Now*, 2020. Kessler, *On the Distribution and Continuity of Water Substance in Atmospheric
//! Circulations*, 1969, for the rain.

use super::stable_fluids::Fluid;
use crate::statistic::Pcg32;

mod picture;

const GRAVITY: f32 = 9.81;
/// Joules that one kilogram of vapor sets free when it turns into droplets.
const LATENT: f32 = 2.5e6;
/// Joules that heat one kilogram of air by one kelvin, at constant pressure.
const CAPACITY: f32 = 1005.0;
/// Gas constant of dry air, for one kilogram.
const DRY: f32 = 287.0;
/// Gas constant of vapor.
const VAPOR: f32 = 461.5;
/// Pressure at the ground in pascals.
pub const GROUND: f32 = 101_325.0;
/// Kelvins at 0 °C.
pub const ZERO: f32 = 273.15;
/// So many cells above the ground share the heat of the sun.
const MIXED: usize = 3;
/// How fast rain falls, in meters per second.
const FALL: f32 = 8.0;
/// Height in meters where the air has lost most of its vapor.
const DRY_AIR: f32 = 9000.0;

/// How much vapor air can hold, in kilograms for each kilogram of air (Tetens 1930, Bolton 1980).
#[must_use]
pub fn most_vapor(kelvins: f32, pressure: f32) -> f32 {
    let celsius = (kelvins - ZERO).max(-100.0);
    let vapor = 611.2 * (17.67 * celsius / (celsius + 243.5)).exp();
    0.622 * vapor / (pressure - 0.378 * vapor).max(1000.0)
}

/// A piece of air. Water counts in kilograms for each kilogram of air.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Air {
    /// The temperature in kelvins that it would have at the ground. It does not change when the air
    /// rises or sinks (potential temperature).
    pub warmth: f32,
    /// Water that you cannot see.
    pub vapor: f32,
    /// Water in small droplets that float.
    pub cloud: f32,
    /// Water in large drops that fall.
    pub rain: f32,
}

impl Air {
    /// Its real temperature in kelvins, under a pressure in pascals.
    #[must_use]
    pub fn kelvins(&self, pressure: f32) -> f32 {
        self.warmth * cooling(pressure)
    }

    /// Lets vapor turn into droplets and back, droplets into rain, and rain into vapor.
    pub fn change(&mut self, pressure: f32, time: f32) {
        // Droplets join by themselves if there are many, and rain catches them on its way.
        let join =
            (1e-3 * (self.cloud - 1e-3).max(0.0) + 2.2 * self.cloud * self.rain.powf(0.875)) * time;
        let join = join.min(self.cloud);
        self.cloud -= join;
        self.rain += join;

        let most = most_vapor(self.kelvins(pressure), pressure);
        let kelvins = self.kelvins(pressure);
        // Droplets set heat free, and warmer air can hold more. This term counts both at once.
        let brake = 1.0 + LATENT * LATENT * most / (CAPACITY * VAPOR * kelvins * kelvins);
        let formed = ((self.vapor - most) / brake).max(-self.cloud);
        self.cloud += formed;
        let dried = if self.vapor < most && self.cloud <= 0.0 {
            let dry = 1.0 - self.vapor / most;
            (1.1e-6 * dry * (self.rain / 1e-3).powf(0.73) * time).min(self.rain)
        } else {
            0.0
        };
        self.rain -= dried;
        self.vapor += dried - formed;
        self.warmth += LATENT / CAPACITY * (formed - dried) / cooling(pressure);
    }
}

/// How much colder air gets under a pressure than it is at the ground, as a factor.
fn cooling(pressure: f32) -> f32 {
    (pressure / GROUND).powf(DRY / CAPACITY)
}

/// The air of a day, before the sun does anything.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Climate {
    /// Temperature at the ground in °C.
    pub celsius: f32,
    /// How much of the vapor that it can hold is in the air at the ground, from 0 to 1.
    pub humidity: f32,
    /// How much colder it gets with each kilometer of height.
    pub drop: f32,
    /// Height in meters where it stops getting colder. Clouds cannot grow far beyond this lid. On a
    /// fine day, it is at 2 or 3 km. Without one, it is at the end of the weather, near 10 km.
    pub lid: f32,
}

impl Climate {
    /// Temperature at a height in kelvins.
    #[must_use]
    pub fn kelvins(&self, height: f32) -> f32 {
        self.celsius + ZERO - self.drop / 1000.0 * height.min(self.lid)
    }

    /// Pressure at a height in pascals: the weight of the air above it.
    #[must_use]
    pub fn pressure(&self, height: f32) -> f32 {
        let ground = self.celsius + ZERO;
        let drop = (self.drop / 1000.0).max(1e-4);
        let low = GROUND * (self.kelvins(height) / ground).powf(GRAVITY / (DRY * drop));
        low * (-GRAVITY * (height - self.lid).max(0.0) / (DRY * self.kelvins(self.lid))).exp()
    }

    /// The air at a height.
    #[must_use]
    pub fn air(&self, height: f32) -> Air {
        let [kelvins, pressure] = [self.kelvins(height), self.pressure(height)];
        let ground = self.humidity * most_vapor(self.celsius + ZERO, GROUND);
        // Near the ground, the air is well mixed. Higher up, it is drier.
        let share = self.humidity * (1.0 - 0.6 * (height / DRY_AIR).min(1.0));
        Air {
            warmth: kelvins / cooling(pressure),
            vapor: ground.min(share * most_vapor(kelvins, pressure)),
            cloud: 0.0,
            rain: 0.0,
        }
    }

    /// The temperature in °C at which fog would form at the ground.
    #[must_use]
    pub fn dew_point(&self) -> f32 {
        let vapor = self.humidity * 611.2 * (17.67 * self.celsius / (self.celsius + 243.5)).exp();
        let log = (vapor / 611.2).ln();
        243.5 * log / (17.67 - log)
    }

    /// A bubble of air from the ground that is a bit warmer and gets pushed up to 12 km without mixing.
    /// Gives its height, its temperature, that of the air around it, and its droplets, every so many
    /// meters. Returns an empty path if the step is not finite or cannot advance
    /// the height at 12 km with single-precision arithmetic.
    #[must_use]
    pub fn bubble(&self, warmer: f32, step: f32) -> Vec<[f32; 4]> {
        if !step.is_finite() || 12_000.0 + step <= 12_000.0 {
            return Vec::new();
        }
        let mut air = self.air(0.0);
        air.warmth += warmer;
        let mut way = Vec::new();
        let mut height = 0.0;
        while height <= 12_000.0 {
            let pressure = self.pressure(height);
            // No time to rain.
            air.change(pressure, 0.0);
            let kelvins = air.kelvins(pressure);
            way.push([height, kelvins, self.kelvins(height), air.cloud]);
            height += step;
        }
        way
    }
}

/// A slice of the sky above some land.
#[derive(Debug, Clone)]
pub struct Sky {
    /// The air as it flows.
    pub flow: Fluid,
    /// The day.
    pub climate: Climate,
    cell: f32,
    /// Warmth, vapor, droplets and rain of each cell.
    pub warmth: Vec<f32>,
    /// See [`Air::vapor`].
    pub vapor: Vec<f32>,
    /// See [`Air::cloud`].
    pub cloud: Vec<f32>,
    /// See [`Air::rain`].
    pub rain: Vec<f32>,
    /// Air and pressure of each row, before the day begins.
    calm: Vec<(Air, f32)>,
    /// Watts of the sun for each square meter of ground that is flat.
    pub sun: f32,
    /// First cell of air in each column.
    ground: Vec<usize>,
    /// Height of the ground in each column, in rows from the lower end of the grid.
    slope: Vec<f32>,
    /// How much of the sun each column turns into heat, around 1.
    warm: Vec<f32>,
    /// Millimeters of rain in each column so far.
    pub fallen: Vec<f32>,
    random: Pcg32,
}

impl Sky {
    /// Calm air on `columns` × `rows` cells with a side of `cell` meters. `land` gives the height of
    /// the ground in meters, and `wind` blows to the right in meters per second.
    #[must_use]
    pub fn new(
        columns: usize,
        rows: usize,
        cell: f32,
        climate: Climate,
        wind: f32,
        land: impl Fn(f32) -> f32,
    ) -> Self {
        let mut flow = Fluid::tunnel(columns, rows, cell, wind);
        let slope: Vec<_> = (0..columns)
            .map(|k| 1.0 + (land((k as f32 - 0.5) * cell) / cell).max(0.0))
            .collect();
        let ground: Vec<_> = slope
            .iter()
            .map(|height| (height.round() as usize).min(rows - 2))
            .collect();
        flow.set_solid(|i| i / columns < ground[i % columns]);
        // With steps of ten seconds, more would tear the flow apart.
        flow.swirl = 0.005;
        let calm: Vec<_> = (0..rows)
            .map(|row| {
                let height = (row as f32 - 0.5).max(0.0) * cell;
                (climate.air(height), climate.pressure(height))
            })
            .collect();
        let each = |value: fn(&Air) -> f32| -> Vec<f32> {
            (0..columns * rows)
                .map(|i| value(&calm[i / columns].0))
                .collect()
        };
        let mut random = Pcg32::new(4);
        let mut warm = vec![0.8; columns];
        for _ in 0..12 {
            // Fields, woods and villages take up more or less heat.
            let [middle, wide, more] = std::array::from_fn(|_| random.unit_f32());
            for (k, share) in warm.iter_mut().enumerate() {
                let away = (k as f32 / columns as f32 - middle) / (0.02 + 0.04 * wide);
                *share += 1.6 * (more - 0.35) * (-away * away).exp();
            }
        }
        Self {
            warmth: each(|air| air.warmth),
            vapor: each(|air| air.vapor),
            cloud: vec![0.0; columns * rows],
            rain: vec![0.0; columns * rows],
            flow,
            climate,
            cell,
            calm,
            sun: 0.0,
            ground,
            slope,
            warm,
            fallen: vec![0.0; columns],
            random,
        }
    }

    /// Number of columns and rows.
    #[must_use]
    pub fn size(&self) -> [usize; 2] {
        self.flow.size()
    }

    /// Side of a cell in meters.
    #[must_use]
    pub fn cell(&self) -> f32 {
        self.cell
    }

    /// Air of one cell.
    #[must_use]
    pub fn air(&self, i: usize) -> Air {
        Air {
            warmth: self.warmth[i],
            vapor: self.vapor[i],
            cloud: self.cloud[i],
            rain: self.rain[i],
        }
    }

    /// Temperature of a cell in °C.
    #[must_use]
    pub fn celsius(&self, i: usize) -> f32 {
        self.air(i).kelvins(self.calm[i / self.size()[0]].1) - ZERO
    }

    /// Warms the air around a place in meters by some kelvins, and makes it wetter by a share.
    pub fn heat(&mut self, [x, y]: [f32; 2], radius: f32, kelvins: f32, wetter: f32) {
        let columns = self.size()[0];
        for i in 0..self.warmth.len() {
            let away = [(i % columns) as f32, (i / columns) as f32].map(|k| (k - 0.5) * self.cell);
            let far = ((away[0] - x).powi(2) + (away[1] - y).powi(2)) / (radius * radius);
            if far < 4.0 && self.flow.is_open(i) {
                let share = (-far).exp();
                self.warmth[i] += kelvins * share;
                self.vapor[i] *= 1.0 + wetter * share;
            }
        }
    }

    /// Lets some seconds pass. Ten are a good size.
    pub fn step(&mut self, time: f32) {
        self.shine(time);
        let [columns, rows] = self.size();
        let (warmth, vapor, cloud, rain) = (&self.warmth, &self.vapor, &self.cloud, &self.rain);
        let calm = &self.calm;
        self.flow.lift(time, |i| {
            let calm = &calm[i / columns].0;
            let light = (warmth[i] - calm.warmth) / calm.warmth + 0.61 * (vapor[i] - calm.vapor);
            GRAVITY * (light - cloud[i] - rain[i])
        });
        // Waves must not come back from the upper end of the picture.
        for row in rows * 5 / 6..rows {
            let slower =
                1.0 - (time / 60.0).min(1.0) * (row as f32 / rows as f32 - 5.0 / 6.0) * 6.0;
            for speed in &mut self.flow.up[row * columns..(row + 1) * columns] {
                *speed *= slower;
            }
        }
        self.flow.add_forces(time);
        self.flow.move_velocity(time);
        self.flow.project(24);
        for values in [
            &mut self.warmth,
            &mut self.vapor,
            &mut self.cloud,
            &mut self.rain,
        ] {
            self.flow.carry(values, time);
        }
        self.fall(time);
        for i in columns..columns * (rows - 1) {
            if !self.flow.is_open(i) {
                continue;
            }
            let mut air = self.air(i);
            air.change(self.calm[i / columns].1, time);
            [self.warmth[i], self.vapor[i], self.cloud[i], self.rain[i]] =
                [air.warmth, air.vapor, air.cloud, air.rain];
        }
        // The air that comes in from the left is still calm.
        for row in 1..rows {
            let (i, air) = (row * columns, self.calm[row].0);
            [self.warmth[i], self.vapor[i], self.cloud[i], self.rain[i]] =
                [air.warmth, air.vapor, 0.0, 0.0];
        }
    }

    /// The sun warms the ground, and the ground gives heat and vapor to the lowest air. Clouds make
    /// shade. At night, the ground gets cold instead, and clouds keep it warm.
    fn shine(&mut self, time: f32) {
        let [columns, rows] = self.size();
        for column in 1..columns - 1 {
            let water: f32 = (self.ground[column]..rows - 1)
                .map(|row| self.cloud[row * columns + column])
                .sum();
            let shade = (-0.08 * water * self.cell).exp();
            let heat = self.sun * shade * self.warm[column].max(0.0) * time;
            // Two thirds of the heat warm the air, and one third turns water into vapor. Whirls that
            // are too small for the grid mix it into the lowest cells.
            let mass = 1.2 * self.cell * MIXED as f32;
            for row in self.ground[column]..(self.ground[column] + MIXED).min(rows - 1) {
                let i = row * columns + column;
                let heat = heat * (1.0 + 1.2 * (self.random.unit_f32() - 0.5));
                self.warmth[i] += 0.66 * heat / (mass * CAPACITY);
                self.vapor[i] += 0.34 * heat.max(0.0) / (mass * LATENT);
            }
        }
    }

    fn fall(&mut self, time: f32) {
        let [columns, rows] = self.size();
        let share = (FALL * time / self.cell).min(1.0);
        for column in 1..columns {
            let low = self.ground[column];
            for row in low..rows - 1 {
                let i = row * columns + column;
                let falls = share * self.rain[i];
                self.rain[i] -= falls;
                if row == low {
                    // One kilogram on a square meter is one millimeter.
                    self.fallen[column] += falls * 1.2 * self.cell;
                } else {
                    self.rain[i - columns] += falls;
                }
            }
        }
    }
}
