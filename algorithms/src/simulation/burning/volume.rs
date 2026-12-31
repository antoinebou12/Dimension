//! Finite lengths of square timber and a buoyant plume in three dimensions.

use super::{COLD, RADIATION, Wood, between, ramp};

mod view;

const N: usize = 40;
const H: usize = 44;
const LAYER: usize = N * N;
const COUNT: usize = LAYER * H;
const CELL: f32 = 0.014;
const DT: f32 = 0.02;
const PACE: f32 = 75.0;
const GAS_HEAT: f32 = 1.2e7;

fn index(x: usize, y: usize, z: usize) -> usize {
    y * LAYER + z * N + x
}

fn neighbors(i: usize) -> [usize; 6] {
    [i - 1, i + 1, i - N, i + N, i - LAYER, i + LAYER]
}

#[derive(Clone, Copy, Default)]
struct Air {
    heat: f32,
    fuel: f32,
    spent: f32,
}

impl Air {
    fn mix(&mut self, other: Self, weight: f32) {
        self.heat += weight * other.heat;
        self.fuel += weight * other.fuel;
        self.spent += weight * other.spent;
    }
}

/// A small crib of crossed timbers in open air. Cells are 14 mm cubes.
/// Heat conducts through six faces. Gas drifts upward and mixes with air
/// from the sides, with no pressure solve or motion of the timbers.
pub struct Fire3 {
    wood: Vec<Wood>,
    timber: Vec<u8>,
    cells: Vec<usize>,
    air: Vec<Air>,
    next: Vec<Air>,
    heat: Vec<f32>,
    time: f32,
    power: f32,
}

impl Fire3 {
    /// Builds one to four layers of three timbers. Moisture is water mass
    /// divided by dry mass. Alternate layers run along x and z.
    #[must_use]
    pub fn new(layers: usize, moisture: f32) -> Self {
        let mut fire = Self {
            wood: vec![Wood::new(moisture.clamp(0.0, 1.0)); COUNT],
            timber: vec![0; COUNT],
            cells: Vec::new(),
            air: vec![Air::default(); COUNT],
            next: vec![Air::default(); COUNT],
            heat: vec![0.0; COUNT],
            time: 0.0,
            power: 0.0,
        };
        for layer in 0..layers.clamp(1, 4) {
            for start in [9, 18, 27] {
                for a in 5..35 {
                    for b in start..start + 4 {
                        for y in 4 + 4 * layer..8 + 4 * layer {
                            let i = if layer % 2 == 0 {
                                index(a, y, b)
                            } else {
                                index(b, y, a)
                            };
                            fire.timber[i] = 1 + layer as u8;
                            fire.cells.push(i);
                        }
                    }
                }
            }
        }
        fire
    }

    /// Remaining dry wood and char in kilograms.
    #[must_use]
    pub fn mass(&self) -> f32 {
        self.cells
            .iter()
            .map(|&i| self.wood[i].fresh + self.wood[i].char)
            .sum::<f32>()
            * CELL.powi(3)
    }

    /// Char in kilograms.
    #[must_use]
    pub fn char_mass(&self) -> f32 {
        self.cells.iter().map(|&i| self.wood[i].char).sum::<f32>() * CELL.powi(3)
    }

    /// Heat release from burning gas in watts, excluding the burner.
    #[must_use]
    pub fn power(&self) -> f32 {
        self.power
    }

    /// Seconds elapsed for the air. Wood reactions and conduction run 75 times faster.
    #[must_use]
    pub fn seconds(&self) -> f32 {
        self.time
    }

    /// One 20 ms step. Wind in m/s blows along x. A lit burner heats the
    /// space below the first layer, offset from the center along x in meters.
    pub fn step(&mut self, wind: f32, burner: Option<f32>) {
        self.time += DT;
        if let Some(offset) = burner {
            let center = 20.0 + offset.clamp(-0.15, 0.15) / CELL;
            for z in 14..26 {
                for x in 3..37 {
                    let r2 = (x as f32 + 0.5 - center).powi(2) + (z as f32 - 19.5).powi(2);
                    if r2 < 30.0 {
                        self.air[index(x, 3, z)].heat = 1450.0 - 12.0 * r2;
                    }
                }
            }
        }
        self.warm();
        self.drift(wind.clamp(-0.15, 0.15));
    }

    fn warm(&mut self) {
        let dt = DT * PACE;
        for &i in &self.cells {
            let w = self.wood[i];
            let mut heat = 0.0;
            let mut oxygen = 0.0;
            for j in neighbors(i) {
                if self.timber[j] != 0 {
                    let other = &self.wood[j];
                    let k = w.conductivity().max(other.conductivity());
                    let limit = 6.0 * dt * k / w.capacity().min(other.capacity());
                    heat += dt * between(other, &w) / (CELL * CELL + limit);
                } else {
                    let air = self.air[j];
                    let hot = COLD + air.heat.min(1600.0);
                    // Linearize the fourth-power flux as a conductance. Limit
                    // the six exchanges together as a cell runs out of wood.
                    let k = 25.0
                        + 0.22
                            * RADIATION
                            * (hot + w.temperature)
                            * (hot * hot + w.temperature * w.temperature);
                    heat += dt * k * (hot - w.temperature) / (CELL + 6.0 * dt * k / w.capacity());
                    oxygen += 1.0 - air.spent;
                }
            }
            self.heat[i] = heat + self.wood[i].glow(oxygen / CELL, 1.0, dt) * 0.25;
        }
        for &i in &self.cells {
            let [gas, steam] = self.wood[i].warm(self.heat[i], dt);
            if gas + steam > 0.0 {
                let open = neighbors(i)
                    .into_iter()
                    .filter(|&j| self.timber[j] == 0)
                    .count();
                if open > 0 {
                    let share = 1.0 / (PACE * open as f32);
                    for j in neighbors(i) {
                        if self.timber[j] == 0 {
                            let air = &mut self.air[j];
                            air.fuel += gas * share;
                            air.spent = (air.spent + steam * share).min(1.0);
                        }
                    }
                }
            }
        }
        self.cells.retain(|&i| {
            if self.wood[i].is_gone() {
                self.timber[i] = 0;
                false
            } else {
                true
            }
        });
    }

    fn drift(&mut self, wind: f32) {
        self.next.fill(Air::default());
        let mut burned = 0.0;
        let gust = (self.time * 5.3).sin();
        for y in 1..H - 1 {
            let sway = (self.time * 7.0 - y as f32 * 0.39).sin();
            let dx = wind * DT / CELL + sway * 0.08;
            let dz = (self.time * 4.1 - y as f32 * 0.24).cos() * 0.08;
            for z in 1..N - 1 {
                for x in 1..N - 1 {
                    let i = index(x, y, z);
                    let mut a = self.air[i];
                    if a.heat < 0.1 && a.fuel < 1e-6 && a.spent < 1e-5 {
                        continue;
                    }
                    let burn =
                        a.fuel.min((1.0 - a.spent) * 0.25) * 0.42 * ramp(a.heat, 230.0, 460.0);
                    burned += burn;
                    a.fuel -= burn;
                    a.spent = (a.spent + 4.0 * burn) * 0.975;
                    a.heat += burn * GAS_HEAT / 1100.0;
                    a.heat /= 1.015 + 0.09 * (a.heat / 1500.0).powi(3);
                    // Buoyant drift plus symmetric mixing. The outgoing fractions
                    // sum to at most one. Solid faces reflect the blocked fraction.
                    let lift = (0.42 + 0.04 * gust) * a.heat / (a.heat + 300.0);
                    let weights = [
                        (-dx).max(0.0),
                        dx.max(0.0),
                        (-dz).max(0.0),
                        dz.max(0.0),
                        0.0,
                        lift,
                    ];
                    let mut left = 1.0;
                    for (j, w) in neighbors(i).into_iter().zip(weights) {
                        if self.timber[j] == 0 {
                            self.next[j].mix(a, w + 0.025);
                            left -= w + 0.025;
                        }
                    }
                    self.next[i].mix(a, left);
                }
            }
        }
        // Treat excess hot air at blocked faces as vented. Oxygen depletion
        // is a fraction, and heat is relative to the ambient temperature.
        for a in &mut self.next {
            a.spent = a.spent.min(1.0);
            a.heat = a.heat.min(1800.0);
        }
        std::mem::swap(&mut self.air, &mut self.next);
        self.power += 0.1 * (burned * GAS_HEAT * CELL.powi(3) / DT - self.power);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn air_mixes_around_the_stack_without_negative_fuel_or_oxygen() {
        let mut f = Fire3::new(4, 0.08);
        for n in 0..160 {
            f.step(if n < 80 { 0.15 } else { -0.15 }, Some(0.0));
            assert!(f.air.iter().all(|a| (0.0..=1.0).contains(&a.spent)
                && (0.0..=1800.0).contains(&a.heat)
                && a.fuel.is_finite()
                && a.fuel >= 0.0));
        }
        assert!(f.air[20 * LAYER..].iter().any(|a| a.heat > 100.0));
    }
}
