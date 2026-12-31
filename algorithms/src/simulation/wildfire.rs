//! Fire that runs over a wooded mountain.
//!
//! The map has squares with one tree each. A burning tree gives a part of its heat to the trees
//! around it. Each tree first loses its water, then gets hot, and then burns as well. Wind and slope
//! lean the flames to one side, so the heat lands farther ahead there. Sparks fly with the wind and
//! light new fires.
//!
//! How fast it runs follows two rules of thumb from real fires: about a tenth of the speed of the
//! wind (Cruz and Alexander 2019), and twice as fast for every 10° uphill (McArthur 1967).
//!
//! # Sources
//!
//! Hädrich, Banuti, Pałubicki, Pirk, Michels, *Fire in Paradise: Mesoscale Simulation of Wildfires*,
//! 2021, for trees that heat each other.

use crate::statistic::Pcg32;

mod picture;

pub use picture::Camera;

/// Joules from one kilogram of dry needles and twigs.
const HEAT: f32 = 1.8e7;
/// Joules that boil one kilogram of water away, from cold.
const STEAM: f32 = 2.6e6;
/// Joules that bring one kilogram of dry needles to the temperature where they burn.
const LIGHT: f32 = 5.0e5;
/// Seconds that a tree burns with flames.
const BURNS: f32 = 60.0;
/// Share of the heat that goes to trees nearby. The rest rises into the sky.
const SHARE: f32 = 0.5;
/// Share of this heat that comes from the glowing ground. It does not lean with the flames.
const GLOW: f32 = 0.4;
/// How wide the heat of one tree spreads, in meters.
const WIDE: f32 = 7.0;
/// How far the flames lean: meters for each m/s of wind, and for a slope of 45°. These two numbers
/// are chosen so that the fire follows the rules of thumb above.
const LEAN: [f32; 2] = [5.5, 65.0];
/// How far the heat of one part of the flame reaches, in squares.
const REACH: i32 = 4;

/// One tree and the ground below it. Masses are kilograms for a square meter of the map.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tree {
    /// Needles and twigs that can burn.
    pub fuel: f32,
    /// How much of that there was before the fire. 0 for bare ground.
    pub full: f32,
    /// Water in it.
    pub water: f32,
    /// Heat that it has taken up since its water is gone, from 0 to 1 when it catches fire.
    pub warm: f32,
    /// Its height in meters.
    pub tall: f32,
}

impl Tree {
    /// Whether there are flames.
    #[must_use]
    pub fn burns(&self) -> bool {
        self.warm >= 1.0 && self.fuel > 0.0
    }
}

/// A round cloud of smoke.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Puff {
    /// Its middle in meters: right, up, front.
    pub place: [f32; 3],
    /// Its radius in meters.
    pub size: f32,
    /// Seconds since it left the fire.
    pub age: f32,
    /// How much light it holds back at first, from 0 to 1.
    pub dense: f32,
}

impl Puff {
    const LIFE: f32 = 26.0;

    fn thick(&self) -> f32 {
        let old = self.age / Self::LIFE;
        self.dense * (1.0 - old).max(0.0) * (self.age / 0.8).min(1.0)
    }
}

/// A piece of wooded land with fires.
#[derive(Debug, Clone)]
pub struct Forest {
    columns: usize,
    rows: usize,
    cell: f32,
    ground: Vec<f32>,
    sunny: Vec<[f32; 2]>,
    trees: Vec<Tree>,
    /// Wind to the right and to the front, in meters per second.
    pub wind: [f32; 2],
    /// How many sparks fly, 1 for the usual number.
    pub sparks: f32,
    fires: Vec<usize>,
    heat: Vec<f32>,
    landed: Vec<usize>,
    smoke: Vec<Puff>,
    random: Pcg32,
}

impl Forest {
    /// Land from its heights in meters, row by row, on squares with a side of `cell` meters. `tree`
    /// says how tall the tree on each square is, and 0 leaves it bare. `moisture` is the water in the
    /// trees, as a share of their dry mass.
    ///
    /// # Panics
    ///
    /// If the number of heights is not a multiple of `columns`.
    #[must_use]
    pub fn new(
        columns: usize,
        cell: f32,
        ground: Vec<f32>,
        moisture: f32,
        tree: impl Fn(usize) -> f32,
    ) -> Self {
        let rows = ground.len() / columns;
        assert_eq!(
            ground.len(),
            columns * rows,
            "the rows have the same length"
        );
        let trees = (0..ground.len()).map(|i| {
            let tall = tree(i).max(0.0);
            // A tree of 15 m has two kilograms of needles and twigs above each square meter.
            let fuel = 2.0 * (tall / 15.0).min(2.0);
            Tree {
                fuel,
                full: fuel,
                water: moisture * fuel,
                warm: 0.0,
                tall,
            }
        });
        let mut forest = Self {
            columns,
            rows,
            cell,
            sunny: Vec::new(),
            trees: trees.collect(),
            heat: vec![0.0; ground.len()],
            ground,
            wind: [0.0; 2],
            sparks: 1.0,
            fires: Vec::new(),
            landed: Vec::new(),
            smoke: Vec::new(),
            random: Pcg32::new(1),
        };
        forest.sunny = forest.sunshine();
        forest
    }

    /// How fast a long line of fire runs over even land, in meters per second. The wind blows from
    /// behind, and the ground rises ahead of the fire. 0 if it goes out.
    #[must_use]
    pub fn speed(wind: f32, degrees: f32, moisture: f32) -> f32 {
        let (columns, rows, cell) = (90, 12, 5.0);
        let rise = degrees.to_radians().tan() * cell;
        let ground = (0..columns * rows).map(|i| (i % columns) as f32 * rise);
        let mut forest = Self::new(columns, cell, ground.collect(), moisture, |_| 15.0);
        forest.wind = [wind, 0.0];
        forest.sparks = 0.0;
        for row in 0..rows {
            forest.light([12.5, (row as f32 + 0.5) * cell], 12.6);
        }
        let middle = rows / 2 * columns;
        let passed = |forest: &Self, column: usize| forest.trees[middle + column].warm >= 1.0;
        let (mut time, mut start) = (0.0, 0.0);
        while !forest.fires.is_empty() {
            forest.step(2.0);
            time += 2.0;
            if !passed(&forest, 20) {
                start = time;
            }
            if passed(&forest, 80) {
                return 60.0 * cell / (time - start);
            }
        }
        0.0
    }

    /// Number of columns and rows.
    #[must_use]
    pub fn size(&self) -> [usize; 2] {
        [self.columns, self.rows]
    }

    /// Side of a square in meters.
    #[must_use]
    pub fn cell(&self) -> f32 {
        self.cell
    }

    /// Height of the ground of each square, in meters.
    #[must_use]
    pub fn ground(&self) -> &[f32] {
        &self.ground
    }

    /// Every tree, row by row.
    #[must_use]
    pub fn trees(&self) -> &[Tree] {
        &self.trees
    }

    /// The squares with flames.
    #[must_use]
    pub fn fires(&self) -> &[usize] {
        &self.fires
    }

    /// The squares where a spark came down in the last step and made a new fire.
    #[must_use]
    pub fn landed(&self) -> &[usize] {
        &self.landed
    }

    /// Watts of all flames.
    #[must_use]
    pub fn power(&self) -> f32 {
        let burning = self.fires.iter().map(|&i| self.trees[i].full);
        burning.sum::<f32>() * HEAT / BURNS * self.cell * self.cell
    }

    /// Square meters that have burned or are burning.
    #[must_use]
    pub fn burnt(&self) -> f32 {
        let burnt = self.trees.iter().filter(|t| t.full > 0.0 && t.warm >= 1.0);
        burnt.count() as f32 * self.cell * self.cell
    }

    /// Sets fire to all trees around a place in meters.
    pub fn light(&mut self, place: [f32; 2], radius: f32) {
        for i in self.around(place, radius) {
            self.catch(i);
        }
    }

    /// Takes all trees around a place away. Fire cannot cross bare ground, but sparks can.
    pub fn clear(&mut self, place: [f32; 2], radius: f32) {
        for i in self.around(place, radius) {
            if self.trees[i].warm < 1.0 {
                self.trees[i] = Tree::default();
            }
        }
    }

    /// Pours water on all trees around a place, in kilograms for a square meter. Flames go out if it
    /// is more than a kilogram.
    pub fn pour(&mut self, place: [f32; 2], radius: f32, amount: f32) {
        for i in self.around(place, radius) {
            let tree = &mut self.trees[i];
            tree.water += amount;
            if tree.burns() && tree.water > 1.0 {
                // What is left of the tree is as good as new, only smaller.
                tree.full = tree.fuel;
                tree.warm = 0.0;
            } else if !tree.burns() && tree.warm < 1.0 {
                tree.warm = 0.0;
            }
        }
        let trees = &self.trees;
        self.fires.retain(|&i| trees[i].burns());
    }

    /// Lets some seconds pass. Two are a good size.
    pub fn step(&mut self, time: f32) {
        self.heat.fill(0.0);
        for k in 0..self.fires.len() {
            self.send_heat(self.fires[k]);
        }
        self.landed.clear();
        self.throw_sparks(time);

        let mut fires = std::mem::take(&mut self.fires);
        fires.retain(|&i| {
            let tree = &mut self.trees[i];
            tree.fuel -= tree.full / BURNS * time;
            tree.fuel = tree.fuel.max(0.0);
            tree.burns()
        });
        self.fires = fires;

        for i in 0..self.trees.len() {
            if self.heat[i] == 0.0 || self.trees[i].fuel == 0.0 || self.trees[i].warm >= 1.0 {
                continue;
            }
            let tree = &mut self.trees[i];
            let mut heat = self.heat[i] * time;
            let boiled = (heat / STEAM).min(tree.water);
            tree.water -= boiled;
            heat -= boiled * STEAM;
            tree.warm += heat / (LIGHT * tree.full);
            if tree.warm >= 1.0 {
                self.catch(i);
            }
        }
    }

    /// Moves the smoke, and adds new smoke above the fires. This has a clock of its own, because a
    /// forest burns for an hour, and its smoke is gone in a minute.
    pub fn drift(&mut self, time: f32) {
        for puff in &mut self.smoke {
            puff.age += time;
            let rise = 3.0 + 15.0 * (-puff.age / 7.0).exp();
            puff.place[0] += self.wind[0] * time;
            puff.place[1] += rise * time;
            puff.place[2] += self.wind[1] * time;
            puff.size += 3.2 * time;
        }
        self.smoke.retain(|puff| puff.age < Puff::LIFE);
        let fires = self.fires.len();
        let wanted = 16.0 * time * (fires as f32 / 50.0).min(1.0);
        let count = wanted as usize + usize::from(self.random.unit_f32() < wanted.fract());
        for _ in 0..count {
            let i = self.fires[self.random.below(fires as u32) as usize];
            let (x, z) = (i % self.columns, i / self.columns);
            self.smoke.push(Puff {
                place: [
                    (x as f32 + 0.5) * self.cell,
                    self.ground[i] + 1.2 * self.trees[i].tall,
                    (z as f32 + 0.5) * self.cell,
                ],
                size: 8.0 + 12.0 * self.random.unit_f32(),
                age: 0.0,
                dense: 0.35 + 0.3 * (fires as f32 / 400.0).min(1.0),
            });
        }
    }

    fn catch(&mut self, i: usize) {
        let tree = &mut self.trees[i];
        if tree.fuel > 0.0 && !self.fires.contains(&i) {
            tree.warm = 1.0;
            tree.water = 0.0;
            self.fires.push(i);
        }
    }

    /// Where the tip of the flame of a tree is, in meters from its foot.
    fn lean(&self, i: usize) -> [f32; 2] {
        let slope = self.slope(i);
        std::array::from_fn(|k| LEAN[0] * self.wind[k] + LEAN[1] * slope[k])
    }

    /// How much the ground rises to the right and to the front, for each meter.
    fn slope(&self, i: usize) -> [f32; 2] {
        let (x, y) = (i % self.columns, i / self.columns);
        let rise = |low: usize, high: usize, steps: usize| {
            (self.ground[high] - self.ground[low]) / (steps.max(1) as f32 * self.cell)
        };
        let (left, right) = (x.saturating_sub(1), (x + 1).min(self.columns - 1));
        let (back, front) = (y.saturating_sub(1), (y + 1).min(self.rows - 1));
        [
            rise(
                y * self.columns + left,
                y * self.columns + right,
                right - left,
            ),
            rise(
                back * self.columns + x,
                front * self.columns + x,
                front - back,
            ),
        ]
    }

    fn send_heat(&mut self, i: usize) {
        let tip = self.lean(i).map(|m| m / self.cell);
        let wide = WIDE / self.cell;
        let power = SHARE * self.trees[i].full * HEAT / BURNS;
        let strength = power / (std::f32::consts::TAU * wide * wide);
        // The flame lies over all the ground between its foot and its tip.
        let parts = 1 + (tip[0].hypot(tip[1]) / wide) as usize;
        let place = [(i % self.columns) as f32, (i / self.columns) as f32];
        for part in 0..=parts {
            let (share, strength) = match part {
                0 => (0.0, GLOW * strength),
                _ => (
                    (part as f32 - 0.5) / parts as f32,
                    (1.0 - GLOW) * strength / parts as f32,
                ),
            };
            let [x, y] = std::array::from_fn(|k| place[k] + share * tip[k]);
            let near = |middle: f32, count: usize| {
                let low = middle.round() as i32 - REACH;
                let inside =
                    low.clamp(0, count as i32)..(low + 2 * REACH + 1).clamp(0, count as i32);
                inside.map(move |k| {
                    (
                        k as usize,
                        (-0.5 * ((k as f32 - middle) / wide).powi(2)).exp(),
                    )
                })
            };
            for (row, front) in near(y, self.rows) {
                for (column, right) in near(x, self.columns) {
                    self.heat[row * self.columns + column] += strength * front * right;
                }
            }
        }
    }

    /// Sparks rise with the hot air, fly with the wind for some seconds and light dry trees.
    fn throw_sparks(&mut self, time: f32) {
        let speed = self.wind[0].hypot(self.wind[1]);
        for k in 0..self.fires.len() {
            if self.random.unit_f32() > self.sparks * 1e-4 * speed * time {
                continue;
            }
            let flight = -15.0 * self.random.unit_f32().max(1e-6).ln();
            let i = self.fires[k];
            let [mut x, mut y] = [(i % self.columns) as f32, (i / self.columns) as f32];
            x += (self.wind[0] + 2.0 * (self.random.unit_f32() - 0.5)) * flight / self.cell;
            y += (self.wind[1] + 2.0 * (self.random.unit_f32() - 0.5)) * flight / self.cell;
            if !(0.0..self.columns as f32).contains(&x) || !(0.0..self.rows as f32).contains(&y) {
                continue;
            }
            let i = y as usize * self.columns + x as usize;
            let tree = self.trees[i];
            // A spark is small. It only lights what is dry.
            let dry = 1.0 - tree.water / (0.6 * tree.full.max(1e-6));
            if tree.warm < 1.0 && tree.fuel > 0.0 && self.random.unit_f32() < dry {
                // One tree alone goes out. The dry ground around it burns as well.
                let place = [x, y].map(|k| (k.floor() + 0.5) * self.cell);
                self.light(place, 1.5 * self.cell);
                self.landed.push(i);
            }
        }
    }

    fn around(&self, place: [f32; 2], radius: f32) -> Vec<usize> {
        let [x, y] = place.map(|m| m / self.cell - 0.5);
        let reach = radius / self.cell;
        let range = |middle: f32, count: usize| {
            let low = (middle - reach).ceil().max(0.0) as usize;
            low..((middle + reach).floor() + 1.0).clamp(0.0, count as f32) as usize
        };
        let mut found = Vec::new();
        for row in range(y, self.rows) {
            for column in range(x, self.columns) {
                if (column as f32 - x).hypot(row as f32 - y) <= reach {
                    found.push(row * self.columns + column);
                }
            }
        }
        found
    }
}
