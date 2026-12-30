//! A testing machine: it bends, pulls or shears a flat bar until it breaks, and measures the force.

use super::super::rigid_body::{length, sub};
use super::pieces::{cells, seeds};
use super::{Solid, Stuff};

/// What the machine does with the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    /// Two supports below and a push from above in the middle.
    Bend,
    /// Both ends are pulled apart.
    Pull,
    /// The left half stays, and the right half is pushed down.
    Shear,
}

/// A bar in the machine. It lies along the x axis, with its middle at the origin.
#[derive(Debug, Clone)]
pub struct Machine {
    /// The bar.
    pub solid: Solid,
    /// How far the jaw has moved, in meters.
    pub way: f64,
    /// The force of the jaw in newtons, as a mean over the last call.
    pub force: f64,
    /// Speed of the jaw in m/s.
    pub speed: f64,
    load: Load,
    jaw: Vec<usize>,
}

impl Machine {
    /// A bar with a size in x, y and z in meters, out of `count` pieces. A notch is a crack in the middle
    /// from below, as a share of the height.
    #[must_use]
    pub fn new(
        load: Load,
        size: [f64; 3],
        notch: f64,
        count: usize,
        stuff: Stuff,
        seed: u64,
    ) -> Self {
        let half = size.map(|s| 0.5 * s);
        let [x, y, _] = half;
        let places = seeds(count, [-x, -y, 0.0], [x, y, 0.0], seed, |_| 1.0);
        let shapes = cells(&places, half.map(|h| -h), half, false);
        let mut solid = Solid::new(shapes, stuff);
        let middles: Vec<_> = solid.bodies.iter().map(|b| b.position).collect();
        for bond in &mut solid.bonds {
            let [a, b] = bond.ends.map(|i| middles[i]);
            if a[0] * b[0] < 0.0 && 0.5 * (a[1] + b[1]) < -y + notch * size[1] {
                bond.broken = true;
            }
        }
        let nearest = |place: [f64; 3]| {
            let far = |i: &usize| length(sub(middles[*i], place));
            (0..middles.len())
                .min_by(|a, b| far(a).total_cmp(&far(b)))
                .unwrap_or(0)
        };
        let beyond = |side: f64, x: f64| -> Vec<usize> {
            (0..middles.len())
                .filter(|&i| side * middles[i][0] > x)
                .collect()
        };
        let jaw: Vec<_> = match load {
            Load::Bend => {
                solid.grips[nearest([-0.9 * x, -y, 0.0])] = Some([Some(0.0), Some(0.0), None]);
                solid.grips[nearest([0.9 * x, -y, 0.0])] = Some([None, Some(0.0), None]);
                vec![nearest([0.0, y, 0.0])]
            }
            Load::Pull | Load::Shear => {
                let grip = if load == Load::Pull {
                    0.8 * x
                } else {
                    0.25 * x
                };
                for i in beyond(-1.0, grip) {
                    solid.grips[i] = Some([Some(0.0); 3]);
                }
                beyond(1.0, grip)
            }
        };
        // Slow against sound, so that the force is the same everywhere in the bar.
        let sound = (stuff.young / stuff.density).sqrt();
        let bond = (size[0] * size[1] / count as f64).sqrt();
        let strain = stuff.strength(bond).min(stuff.yield_stress) / stuff.young;
        let far = match load {
            Load::Bend => strain * size[0] * size[0] / (6.0 * size[1]),
            Load::Pull => strain * size[0],
            Load::Shear => 3.0 * strain * size[1],
        };
        // Metal flows for a long way, and then the force hardly changes.
        let transits = if stuff.elongation > 0.0 { 10.0 } else { 30.0 };
        Self {
            solid,
            way: 0.0,
            force: 0.0,
            speed: far * sound / (transits * size[0]),
            load,
            jaw,
        }
    }

    /// Goes on for some small steps.
    pub fn advance(&mut self, steps: usize) {
        let step = self.solid.longest_step();
        let axis = if self.load == Load::Pull { 0 } else { 1 };
        let sign = if self.load == Load::Pull { 1.0 } else { -1.0 };
        let mut sum = 0.0;
        for _ in 0..steps {
            // A roller only pushes. Everything else is clamped.
            let mut grip = if self.load == Load::Bend {
                [None; 3]
            } else {
                [Some(0.0); 3]
            };
            grip[axis] = Some(sign * self.speed);
            for &i in &self.jaw {
                self.solid.grips[i] = Some(grip);
            }
            self.solid.small_step(step, |_, _| {});
            self.way += self.speed * step;
            sum += self
                .jaw
                .iter()
                .map(|&i| sign * self.solid.reactions[i][axis])
                .sum::<f64>();
        }
        self.force = sum / steps.max(1) as f64;
    }
}
