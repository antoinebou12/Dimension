//! Wood on a grid with air around it: flames, smoke, and pieces that fall when the rest is gone.

use super::{CHAR_HEAT, COLD, RADIATION, Wood, between, ramp};
use crate::simulation::stable_fluids::Fluid;
use crate::statistic::Pcg32;

/// How many kilograms of air one kilogram of the gas needs to burn.
const AIR_FOR_GAS: f32 = 4.0;
/// Joules from one kilogram of the gas.
const GAS_HEAT: f32 = 1.2e7;
/// Kelvins that a flame has to reach above the cold air. If the oxygen that is left cannot make it
/// so hot, it goes out. A real flame needs about 1500, but a cell also has the air next to it.
const FLAME: [f32; 2] = [800.0, 1200.0];
/// Joules that heat one kilogram of air by one kelvin.
const AIR_CAPACITY: f32 = 1100.0;
/// Watts that hot air gives to a square meter of wood for each kelvin of difference.
const TOUCH: f32 = 25.0;
/// How much of the light from behind one meter of flame swallows, and how strongly it shines.
const THICK: f32 = 1.4;
const GRAVITY: f32 = 9.81;
/// Share of its speed that the air loses in a second. In a flat slice, whirls would live far longer
/// than in space, where they break up into smaller ones.
const CALM: f32 = 1.0;
/// Directions in which each side of the wood looks.
const RAYS: usize = 8;

/// A side of the wood that touches air.
#[derive(Debug, Clone, Copy)]
struct Side {
    wood: usize,
    air: usize,
    /// Direction from the wood to the air.
    out: [f32; 2],
    /// Heat that shines on it, in W/m².
    light: f32,
}

/// A fire above a floor, seen from the side. All numbers are for a slice of one meter.
///
/// The air moves in real time, but the wood lives `pace` times faster, or nobody would wait for a
/// log. In each second, the air still gets the gas of only one second of wood. So the flames have
/// their true size.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::burning::Fire;
///
/// let mut fire = Fire::new(60, 50, 0.01);
/// fire.add(0.1, |[x, y]| (x - 0.3).hypot(y - 0.05) / 0.05);
/// for _ in 0..240 {
///     fire.torch([0.22, 0.03], 0.03);
///     fire.step(1.0 / 60.0);
/// }
/// assert!(fire.power() > 1000.0);
/// ```
#[derive(Debug, Clone)]
pub struct Fire {
    /// The air. Its cells with wood are solid.
    pub air: Fluid,
    /// How much hotter than cold air each cell is, in kelvins.
    pub heat: Vec<f32>,
    /// Share of the air that is gas from the wood.
    pub gas: Vec<f32>,
    /// How much of the oxygen is used up, from 0 to 1.
    pub used: Vec<f32>,
    /// How many seconds pass for the wood in one second.
    pub pace: f32,
    /// Speed of the wind to the right.
    pub wind: f32,
    /// Height of an iron grate that carries the logs, so that air can come from below. 0 is none.
    pub grate: f32,
    cell: f32,
    wood: Vec<Wood>,
    /// Number of the log that a cell belongs to, and 0 for air.
    log: Vec<u16>,
    logs: u16,
    /// How far a cell is from the middle of its log: 1 is the bark.
    pub(super) grain: Vec<f32>,
    sides: Vec<Side>,
    /// Where the gas of each cell with wood comes out: a number in `sides`.
    outlet: Vec<usize>,
    flow: Vec<f32>,
    covered: bool,
    changed: bool,
    power: f32,
    random: Pcg32,
}

impl Fire {
    /// Air above a floor, without wood.
    ///
    /// # Panics
    ///
    /// If there are less than 3 columns or rows.
    #[must_use]
    pub fn new(columns: usize, rows: usize, cell: f32) -> Self {
        let mut air = Fluid::open_air(columns, rows, cell);
        air.swirl = 1.5;
        let count = columns * rows;
        Self {
            air,
            heat: vec![0.0; count],
            gas: vec![0.0; count],
            used: vec![0.0; count],
            pace: 60.0,
            wind: 0.0,
            grate: 0.0,
            cell,
            wood: vec![Wood::new(0.0); count],
            log: vec![0; count],
            logs: 0,
            grain: vec![1.0; count],
            sides: Vec::new(),
            outlet: vec![0; count],
            flow: vec![0.0; count],
            covered: false,
            changed: false,
            power: 0.0,
            random: Pcg32::new(1),
        }
    }

    /// Cells inside the border.
    fn inner(&self) -> impl Iterator<Item = usize> + use<> {
        let [columns, rows] = self.air.size();
        (1..rows - 1).flat_map(move |row| row * columns + 1..(row + 1) * columns - 1)
    }

    /// Cells whose middle is near a place.
    fn near(&self, [x, y]: [f32; 2], radius: f32) -> impl Iterator<Item = usize> + use<> {
        let ([columns, _], cell) = (self.air.size(), self.cell);
        self.inner().filter(move |i| {
            let [u, v] = [i % columns, i / columns].map(|k| (k as f32 + 0.5) * cell);
            (u - x).hypot(v - y) < radius
        })
    }

    /// Adds a log. `shape` tells how far a place is from the middle of the log, and below 1 it is
    /// inside. The floor is at the height 0, one cell above the lower border of the grid.
    pub fn add(&mut self, moisture: f32, shape: impl Fn([f32; 2]) -> f32) {
        self.logs += 1;
        let [columns, _] = self.air.size();
        for i in self.inner() {
            let x = ((i % columns) as f32 + 0.5) * self.cell;
            let y = ((i / columns) as f32 - 0.5) * self.cell;
            let from_middle = shape([x, y]);
            if self.log[i] == 0 && from_middle < 1.0 {
                self.log[i] = self.logs;
                self.wood[i] = Wood::new(moisture);
                self.grain[i] = from_middle;
            }
        }
        self.changed = true;
    }

    /// The wood in a cell.
    #[must_use]
    pub fn wood(&self, cell: usize) -> Option<&Wood> {
        (self.log[cell] > 0).then(|| &self.wood[cell])
    }

    fn all_wood(&self) -> impl Iterator<Item = &Wood> {
        let pairs = self.wood.iter().zip(&self.log);
        pairs.filter(|(_, log)| **log > 0).map(|(wood, _)| wood)
    }

    /// Kilograms of dry wood and char.
    #[must_use]
    pub fn mass(&self) -> f32 {
        let masses = self.all_wood().map(|w| w.fresh + w.char);
        masses.sum::<f32>() * self.cell * self.cell
    }

    /// Temperature of the hottest wood in kelvins.
    #[must_use]
    pub fn hottest(&self) -> f32 {
        self.all_wood().map(|w| w.temperature).fold(COLD, f32::max)
    }

    /// Heat of the flames in watts.
    #[must_use]
    pub fn power(&self) -> f32 {
        self.power
    }

    /// The glass box that [`Fire::cover`] puts over the fire: its left side, its right side and its
    /// top, in meters.
    #[must_use]
    pub fn glass(&self) -> [f32; 3] {
        let [columns, rows] = self.air.size();
        [columns / 4, columns - columns / 4, 5 * rows / 8].map(|k| k as f32 * self.cell)
    }

    /// Puts a glass box over the fire, so that no fresh air comes in, or takes it away.
    pub fn cover(&mut self, covered: bool) {
        self.changed |= self.covered != covered;
        self.covered = covered;
    }

    /// Holds the flame of a gas burner at a place, in meters from the lower left corner.
    pub fn torch(&mut self, place: [f32; 2], radius: f32) {
        for i in self.near(place, radius) {
            if self.log[i] == 0 {
                self.heat[i] = self.heat[i].max(1100.0);
                self.gas[i] = self.gas[i].max(0.1);
            }
        }
    }

    /// Pours water on a place: this many kilograms for each cubic meter.
    pub fn pour(&mut self, place: [f32; 2], radius: f32, amount: f32) {
        for i in self.near(place, radius) {
            self.heat[i] *= 0.7;
            if self.log[i] > 0 {
                self.wood[i].water += amount;
                self.wood[i].warm(0.0, 0.0);
            }
        }
    }

    /// Lets a short time pass.
    pub fn step(&mut self, time: f32) {
        if self.changed {
            self.fall();
            self.find_sides();
        }
        self.look_around();
        self.warm_wood(time);
        self.burn_gas(time);
        self.move_air(time);
    }

    /// Finds the sides of the wood, and the shortest way out for its gas.
    fn find_sides(&mut self) {
        let [columns, _] = self.air.size();
        let (log, covered) = (&self.log, self.covered);
        let [left, right, top] = self.glass().map(|m| (m / self.cell) as usize);
        let glass = |i: usize| {
            let (column, row) = (i % columns, i / columns);
            let side = (column == left || column == right) && row <= top;
            covered && (side || row == top && (left..right).contains(&column))
        };
        self.air.set_solid(|i| log[i] > 0 || glass(i));
        self.sides.clear();
        self.outlet.fill(usize::MAX);
        let mut queue = Vec::new();
        for wood in self.inner().filter(|&i| log[i] > 0) {
            for (air, out) in [
                (wood + 1, [1.0, 0.0]),
                (wood - 1, [-1.0, 0.0]),
                (wood + columns, [0.0, 1.0]),
                (wood - columns, [0.0, -1.0]),
            ] {
                if self.air.is_open(air) {
                    self.outlet[wood] = self.sides.len();
                    let light = RADIATION * COLD.powi(4);
                    self.sides.push(Side {
                        wood,
                        air,
                        out,
                        light,
                    });
                }
            }
            if self.outlet[wood] < usize::MAX {
                queue.push(wood);
            }
        }
        let mut next = 0;
        while let Some(&i) = queue.get(next) {
            next += 1;
            for j in [i + 1, i - 1, i + columns, i - columns] {
                if log[j] > 0 && self.outlet[j] == usize::MAX {
                    self.outlet[j] = self.outlet[i];
                    queue.push(j);
                }
            }
        }
        // All sides look around at once, so that a new shape does not start in the dark.
        self.look_with(1.0);
    }

    fn look_around(&mut self) {
        self.look_with(0.15);
    }

    /// Each side looks into some directions, and adds up what glows there. For a slice of something
    /// long, the directions count evenly if their sine is spread evenly. Few of them are enough,
    /// because the earlier ones still count: `fresh` is the share of the new ones.
    fn look_with(&mut self, fresh: f32) {
        let [columns, _] = self.air.size();
        let shift = self.random.unit_f32();
        let mut sides = std::mem::take(&mut self.sides);
        for side in &mut sides {
            let [x, y] = side.out;
            let start = [
                (side.wood % columns) as f32 + 0.5 + 0.51 * x,
                (side.wood / columns) as f32 + 0.5 + 0.51 * y,
            ];
            let mut sum = 0.0;
            for ray in 0..RAYS {
                let along = 2.0 * (ray as f32 + shift) / RAYS as f32 - 1.0;
                let up = (1.0 - along * along).sqrt();
                sum += self.look(start, [x * up - y * along, y * up + x * along]);
            }
            side.light += fresh * (sum / RAYS as f32 - side.light);
        }
        self.sides = sides;
    }

    /// Heat that comes from a direction, in W/m².
    fn look(&self, start: [f32; 2], way: [f32; 2]) -> f32 {
        let [columns, rows] = self.air.size();
        let share = THICK * self.cell;
        let (mut sum, mut clear) = (0.0, 1.0);
        let mut at = [start[0] + 0.5 * way[0], start[1] + 0.5 * way[1]];
        loop {
            let (column, row) = (at[0].max(0.0) as usize, at[1].max(0.0) as usize);
            if column == 0 || row == 0 || column >= columns - 1 || row >= rows - 1 {
                return sum + clear * RADIATION * COLD.powi(4);
            }
            let i = row * columns + column;
            if self.log[i] > 0 {
                return sum + clear * RADIATION * self.wood[i].temperature.powi(4);
            }
            if self.heat[i] > 300.0 {
                sum += clear * share * RADIATION * (COLD + self.heat[i]).powi(4);
                clear *= 1.0 - share;
            }
            at = [at[0] + way[0], at[1] + way[1]];
        }
    }

    /// Heat goes through the wood and across its sides, and gas comes out. The flows are divided by
    /// how far they would overshoot (implicit steps), because wood that is almost gone holds hardly
    /// any heat.
    fn warm_wood(&mut self, time: f32) {
        let [columns, _] = self.air.size();
        let slow = self.pace * time;
        self.flow.fill(0.0);
        for i in self.inner().filter(|&i| self.log[i] > 0) {
            for j in [i + 1, i + columns] {
                if self.log[j] > 0 {
                    let (from, to) = (&self.wood[i], &self.wood[j]);
                    let least = from.capacity().min(to.capacity());
                    let conductivity = from.conductivity().max(to.conductivity());
                    let over = 4.0 * slow * conductivity / (self.cell.powi(2) * least);
                    let flow = between(from, to) / self.cell.powi(2) / (1.0 + over);
                    self.flow[i] -= flow;
                    self.flow[j] += flow;
                }
            }
        }
        for side in &self.sides {
            let (wood, air) = (&mut self.wood[side.wood], side.air);
            let growth = TOUCH + 4.0 * 0.9 * RADIATION * wood.temperature.powi(3);
            let over = 3.0 * slow * growth / (self.cell * wood.capacity());
            let touch = TOUCH * (COLD + self.heat[air] - wood.temperature) / (1.0 + over);
            let shine = 0.9 * (side.light - RADIATION * wood.temperature.powi(4)) / (1.0 + over);
            let glow = wood.glow(1.0 / self.cell, 1.0 - self.used[air], slow) / slow;
            self.flow[side.wood] += (touch + shine) / self.cell + glow / (1.0 + over);
            let mass = density(self.heat[air]) * self.cell;
            self.heat[air] = (self.heat[air] - touch * time / (mass * AIR_CAPACITY)).max(0.0);
            // Char takes eight thirds of its mass in oxygen, and air has 23 % of it.
            let needed = glow / CHAR_HEAT * self.cell * time * 8.0 / 3.0 / 0.23;
            self.used[air] = (self.used[air] + needed / mass).min(1.0);
        }
        for i in self.inner() {
            if self.log[i] == 0 {
                continue;
            }
            let leaving = self.wood[i].warm(self.flow[i] * slow, slow);
            if let Some(side) = self.sides.get(self.outlet[i]) {
                let [gas, steam] = leaving.map(|mass| mass / self.pace);
                let air = side.air;
                let all = gas + steam + density(self.heat[air]);
                let warmth = self.wood[i].temperature - COLD;
                self.heat[air] += (gas + steam) / all * (warmth - self.heat[air]);
                self.gas[air] += (gas - (gas + steam) * self.gas[air]) / all;
                // Steam has no oxygen, like air that is used up.
                self.used[air] += (steam - (gas + steam) * self.used[air]) / all;
            }
            if self.wood[i].is_gone() {
                (self.log[i], self.grain[i]) = (0, 1.0);
                self.changed = true;
            }
        }
    }

    /// The gas burns where it is hot and has air. Flames lose much of their heat as light.
    fn burn_gas(&mut self, time: f32) {
        let share = -(-time / 0.06_f32).exp_m1();
        let mut burnt_mass = 0.0;
        for i in self.inner() {
            let heat = self.heat[i];
            if heat < 200.0 {
                continue;
            }
            let oxygen = (1.0 - self.used[i]) / AIR_FOR_GAS;
            let flame = heat + oxygen * GAS_HEAT / AIR_CAPACITY;
            let burns = ramp(heat, 250.0, 450.0) * ramp(flame, FLAME[0], FLAME[1]);
            let burnt = share * burns * oxygen.min(self.gas[i]);
            self.gas[i] -= burnt;
            self.used[i] += AIR_FOR_GAS * burnt;
            burnt_mass += burnt * density(heat);
            let hot = COLD + heat + burnt * GAS_HEAT / AIR_CAPACITY;
            // Hot air loses heat with temperature⁵: four from the light, and one because it is thin.
            // This is the exact answer, so that no time step cools it too much.
            let loss = 4.0 * THICK * RADIATION / (353.0 * AIR_CAPACITY);
            self.heat[i] = (hot.powi(-4) + 4.0 * loss * time).powf(-0.25) - COLD;
        }
        let power = burnt_mass * GAS_HEAT * self.cell * self.cell / time;
        self.power += 0.1 * (power - self.power);
    }

    fn move_air(&mut self, time: f32) {
        // Air must not get cold only because it flows along wood. So the wood has the same values.
        for side in &self.sides {
            for values in [&mut self.heat, &mut self.gas, &mut self.used] {
                values[side.wood] = values[side.air];
            }
        }
        let [columns, rows] = self.air.size();
        let heat = &self.heat;
        self.air
            .lift(time, |i| GRAVITY * heat[i] / (COLD + heat[i]));
        if self.wind != 0.0 && !self.covered {
            for row in 1..rows - 1 {
                self.air.right[row * columns + 1] = self.wind;
                self.air.right[(row + 1) * columns - 1] = self.wind;
            }
        }
        let slower = 1.0 - CALM * time;
        for speed in self.air.right.iter_mut().chain(&mut self.air.up) {
            *speed *= slower;
        }
        self.air.step(time, 30);
        for values in [&mut self.heat, &mut self.gas, &mut self.used] {
            self.air.carry(values, time);
        }
    }

    /// Lets each piece go down by one cell if nothing carries it.
    fn fall(&mut self) {
        self.changed = false;
        let [columns, rows] = self.air.size();
        // Number of the piece of each cell. Fire can split a log into several.
        let mut piece = vec![0_usize; self.log.len()];
        let mut count = 0;
        let mut stack = Vec::new();
        for first in self.inner() {
            if self.log[first] == 0 || piece[first] > 0 {
                continue;
            }
            count += 1;
            piece[first] = count;
            stack.push(first);
            while let Some(i) = stack.pop() {
                for j in [i + 1, i - 1, i + columns, i - columns] {
                    if self.log[j] == self.log[i] && piece[j] == 0 {
                        piece[j] = count;
                        stack.push(j);
                    }
                }
            }
        }
        // What is on the floor or on the grate lies, and so does everything on something that lies.
        let grate = (self.grate / self.cell).round() as usize + 1;
        let mut lies = vec![false; count + 1];
        let mut found = true;
        while found {
            found = false;
            for i in self.inner().filter(|&i| piece[i] > 0) {
                let below = i - columns;
                let held = below < columns || i / columns == grate || lies[piece[below]];
                if !lies[piece[i]] && held {
                    lies[piece[i]] = true;
                    found = true;
                }
            }
        }
        for i in columns..columns * (rows - 1) {
            if piece[i] > 0 && !lies[piece[i]] {
                let below = i - columns;
                self.wood.swap(i, below);
                self.log.swap(i, below);
                self.grain.swap(i, below);
                for values in [&mut self.heat, &mut self.gas, &mut self.used] {
                    values.swap(i, below);
                }
                self.changed = true;
            }
        }
    }
}

/// Kilograms of air in a cubic meter. Hot air is thin.
fn density(heat: f32) -> f32 {
    353.0 / (COLD + heat)
}
