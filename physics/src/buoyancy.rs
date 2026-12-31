//! Water that carries bodies: pressure, waves and resistance on the wet part of the skin.
//!
//! Nothing here knows the law of Archimedes. Pressure grows with depth, so it pushes harder on the
//! lower side of a body than on the upper one, and the sum over the skin is his law.

use crate::body::{RigidBody, inverse};
use crate::math_util::{
    V3, add, cross, dot, len, mat_vec, mul_add, normalize_or, rotate, scale, sub,
};
use std::f32::consts::TAU;

/// Corners around a round shape.
const SIDES: usize = 16;

/// A long row of waves.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Wave {
    /// Height of a crest above the still water, in meters.
    pub height: f32,
    /// Distance between two crests, in meters.
    pub length: f32,
    /// Where they go, as an angle from the x axis toward z.
    pub toward: f32,
}

/// Water below a level, with waves and a current.
///
/// # Examples
///
/// ```
/// use physics::{PhysicsWorld, Water};
/// let mut world = PhysicsWorld::new();
/// world.water = Some(Water::new(0.0));
/// // A raft of wood with 600 kg/m³ floats with 60 % of its height in the water.
/// let raft = world.add_box([0.0, 0.3, 0.0], [1.0, 0.25, 1.0], 1200.0);
/// for _ in 0..900 {
///     world.step(1.0 / 60.0);
/// }
/// assert!((world.state.rigid_bodies[raft].x[1] + 0.05).abs() < 0.01);
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Water {
    /// Height of the still surface.
    pub level: f32,
    /// Weight of a cubic meter, in kg.
    pub density: f32,
    /// Velocity of the current, in m/s.
    pub flow: [f32; 3],
    /// Resistance of a wall that moves against the water. About 1 for a flat plate.
    pub drag: f32,
    /// Resistance of a wall that slides along the water.
    pub friction: f32,
    /// How fast a body at the surface calms down by making ripples, in m/s. Deep down there are
    /// none.
    pub ripples: f32,
    /// Rows of waves, which add up.
    pub waves: Vec<Wave>,
    /// Seconds since the start, for the waves.
    pub time: f32,
}

/// Force on a wet piece of the skin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WetPatch {
    /// Its center.
    pub at: [f32; 3],
    /// Pressure force in N.
    pub pressure: [f32; 3],
    /// Resistance in N.
    pub drag: [f32; 3],
    /// Torque of the pressure about the center of mass. The pressure acts below the center of the
    /// patch, where the water is deeper.
    pub torque: [f32; 3],
}

impl Water {
    /// Still fresh water below `level`.
    #[must_use]
    pub fn new(level: f32) -> Self {
        Self {
            level,
            density: 1000.0,
            flow: [0.0; 3],
            drag: 1.0,
            friction: 0.02,
            ripples: 2.0,
            waves: Vec::new(),
            time: 0.0,
        }
    }

    /// Adds a row of waves.
    #[must_use]
    pub fn with_wave(mut self, height: f32, length: f32, toward: f32) -> Self {
        self.waves.push(Wave {
            height,
            length,
            toward,
        });
        self
    }

    /// Height of the surface at a place. Long waves are faster than short ones.
    #[must_use]
    pub fn height(&self, x: f32, z: f32, gravity: f32) -> f32 {
        let waves = self.waves.iter().map(|w| {
            let k = TAU / w.length.max(1e-3);
            let (sin, cos) = w.toward.sin_cos();
            w.height * (k * (x * cos + z * sin) - (gravity.max(0.0) * k).sqrt() * self.time).sin()
        });
        self.level + waves.sum::<f32>()
    }

    /// The wet part of a body's skin with the forces on it.
    #[must_use]
    pub fn wet_patches(&self, body: &RigidBody, gravity: f32) -> Vec<WetPatch> {
        let mut out = Vec::new();
        self.each_patch(body, gravity, &mut |w| out.push(*w));
        out
    }

    /// Adds the forces of the water to all bodies and moves the waves on.
    pub fn carry(&mut self, bodies: &mut [RigidBody], gravity: [f32; 3], dt: f32) {
        let g = -gravity[1];
        let highest = self.level + self.waves.iter().map(|w| w.height.abs()).sum::<f32>();
        let still = self.waves.is_empty() && self.flow == [0.0; 3];
        for b in bodies.iter_mut() {
            let low = b.x[1] - b.shape.bounding_radius();
            if b.is_kinematic() || b.sensor || low > highest || !low.is_finite() {
                continue;
            }
            if b.sleeping {
                if still {
                    continue;
                }
                b.wake();
            }
            let mut sums = [[0.0; 3]; 4];
            self.each_patch(b, g, &mut |w| {
                sums[0] = add(sums[0], w.pressure);
                sums[1] = add(sums[1], w.torque);
                sums[2] = add(sums[2], w.drag);
                sums[3] = add(sums[3], cross(sub(w.at, b.x), w.drag));
            });
            let [push, tilt, drag, twist] = sums;
            // The resistance must not take more energy than the motion has.
            let v = sub(b.v, self.flow);
            let power = -(dot(drag, v) + dot(twist, b.omega));
            let spin = inverse(&b.inv_inertia_world()).unwrap_or([0.0; 9]);
            let energy = 0.5 * (dot(v, v) / b.inv_mass + dot(b.omega, mat_vec(&spin, b.omega)));
            let keep = (energy / (dt * power).max(1e-9)).min(1.0);
            b.force = add(b.force, mul_add(push, drag, keep));
            b.torque = add(b.torque, mul_add(tilt, twist, keep));
        }
        self.time += dt;
    }

    fn each_patch(&self, body: &RigidBody, gravity: f32, found: &mut dyn FnMut(&WetPatch)) {
        let skin = body.shape.triangles(SIDES);
        let six = skin.iter().map(|[a, b, c]| dot(*a, cross(*b, *c)));
        let volume = six.sum::<f32>() / 6.0;
        // A round shape with corners is a little too small.
        let fuller = if volume > 0.0 {
            body.shape.volume() / volume
        } else {
            1.0
        };
        for t in &skin {
            let t = t.map(|p| add(body.x, rotate(&body.q, p)));
            let deep = t.map(|p| self.height(p[0], p[2], gravity) - p[1]);
            for (corners, deep) in wet_pieces(t, deep) {
                found(&self.on_patch(body, gravity * fuller, corners, deep));
            }
        }
    }

    fn on_patch(&self, body: &RigidBody, gravity: f32, t: [V3; 3], deep: [f32; 3]) -> WetPatch {
        let area = scale(cross(sub(t[1], t[0]), sub(t[2], t[0])), 0.5);
        let out = normalize_or(area, [0.0; 3]);
        let at = scale(add(add(t[0], t[1]), t[2]), 1.0 / 3.0);
        let weight = self.density * gravity;
        let sum = deep[0] + deep[1] + deep[2];
        // Exact integrals of the pressure and its lever arm over the triangle.
        let arm = (0..3).fold([0.0; 3], |s, i| {
            mul_add(s, sub(t[i], body.x), (sum + deep[i]) / 12.0)
        });
        let u = sub(body.velocity_at(at), self.flow);
        let into = dot(u, out);
        let along = mul_add(u, out, -into);
        let half = 0.5 * self.density * len(area);
        // Behind a body, the water pulls about half as hard as it pushes in front.
        let side = if into > 0.0 { 1.0 } else { 0.5 };
        let ripples = self.ripples * (-sum).exp();
        let stop = -half * self.drag * side * into * (into.abs() + ripples);
        let rub = -half * self.friction * (len(along) + ripples);
        WetPatch {
            at,
            pressure: scale(area, -weight * sum / 3.0),
            torque: scale(cross(arm, area), -weight),
            drag: mul_add(scale(out, stop), along, rub),
        }
    }
}

/// The parts of a triangle that are under water, each with the depth of its corners.
fn wet_pieces(t: [V3; 3], deep: [f32; 3]) -> impl Iterator<Item = ([V3; 3], [f32; 3])> {
    let mut corners = [([0.0; 3], 0.0); 4];
    let mut count = 0;
    let mut put = |p: (V3, f32)| {
        corners[count] = p;
        count += 1;
    };
    for i in 0..3 {
        let j = (i + 1) % 3;
        if deep[i] > 0.0 {
            put((t[i], deep[i]));
        }
        if (deep[i] > 0.0) != (deep[j] > 0.0) {
            let s = deep[i] / (deep[i] - deep[j]);
            put((mul_add(t[i], sub(t[j], t[i]), s), 0.0));
        }
    }
    (2..count).map(move |k| {
        let c = [corners[0], corners[k - 1], corners[k]];
        (c.map(|p| p.0), c.map(|p| p.1))
    })
}
