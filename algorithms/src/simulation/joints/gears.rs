//! Wheels with teeth: the turn of one hinge decides the turn of another one.

use super::{Machine, add, dot, scale};

/// Two hinges that turn together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gear {
    /// The numbers of the two joints. Both are hinges.
    pub hinges: [usize; 2],
    /// Turns of the second wheel for each turn of the first one. Two wheels side by side turn in
    /// opposite directions, so their number is negative: −(teeth of the first / teeth of the second).
    pub ratio: f64,
    /// How the teeth fit into each other: the second angle when the first one is 0.
    start: f64,
}

impl Machine {
    /// Makes two hinges turn together from now on, and returns the number of the gear.
    ///
    /// # Panics
    ///
    /// If one of the joints does not exist.
    pub fn mesh(&mut self, hinges: [usize; 2], ratio: f64) -> usize {
        let [first, second] = hinges.map(|i| self.turned(i));
        self.gears.push(Gear {
            hinges,
            ratio,
            start: second - ratio * first,
        });
        self.gears.len() - 1
    }

    /// How far the second wheel is from where the first one wants it, in radians.
    #[must_use]
    pub fn gear_error(&self, gear: usize) -> f64 {
        let gear = &self.gears[gear];
        let [first, second] = gear.hinges.map(|i| self.turned(i));
        second - gear.ratio * first - gear.start
    }

    /// Turns all bodies of both hinges until the angles fit.
    ///
    /// The two sides of a hinge turn against each other. A side that belongs to both hinges, like the
    /// frame of a clock, gets the sum of both torques.
    pub(super) fn correct_gear(&mut self, number: usize) {
        let gap = self.gear_error(number);
        let Gear { hinges, ratio, .. } = self.gears[number];
        let mut torques: Vec<(usize, [f64; 3])> = Vec::with_capacity(4);
        for (hinge, share) in hinges.into_iter().zip([-ratio, 1.0]) {
            let joint = &self.joints[hinge];
            let axis = self.axes(joint, false)[0];
            for (body, sign) in joint.bodies.into_iter().zip([-share, share]) {
                let torque = scale(axis, sign);
                match torques.iter_mut().find(|(i, _)| *i == body) {
                    Some((_, sum)) => *sum = add(*sum, torque),
                    None => torques.push((body, torque)),
                }
            }
        }
        let give =
            |(i, torque): &(usize, [f64; 3])| dot(*torque, self.bodies[*i].yield_to(*torque));
        let give: f64 = torques.iter().map(give).sum();
        if give > 0.0 {
            for (body, torque) in torques {
                self.bodies[body].turn(scale(torque, -gap / give));
            }
        }
    }
}
