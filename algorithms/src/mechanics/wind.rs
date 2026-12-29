//! Wind that pushes cloth and blocks.
//!
//! Air that hits a surface has to stop or turn aside, and this pushes the surface. In a second, a wind
//! that is twice as fast brings twice as much air, and each kilogram of it is twice as fast. So the
//! push grows with the *square* of the speed: `F = ½ ρ C A u²`, with the density `ρ` of the air, the
//! area `A`, and a number `C` for the shape. What counts is the speed `u` of the air as seen from the
//! surface, so something that moves with the wind feels nothing.
//!
//! Each triangle of a surface gets its own push, along its normal, from the part of `u` that goes
//! straight onto it. The rest of `u` slides along the surface and only rubs it a little.
//!
//! Left out: the surfaces do not change the wind. Nothing is sheltered behind a block, and no
//! vortices leave the edges of a flag, which in truth let it flutter even in a steady wind. Here, only
//! gusts do that.
//!
//! Sources: S. F. Hoerner, *Fluid-Dynamic Drag*, 1965, for the numbers of the shapes. G. I. Taylor,
//! *The Spectrum of Turbulence*, 1938, for gusts that drift with the wind.

use std::f64::consts::TAU;

use super::rigid_body::{RigidBody, Surface, Touch, length, resolve, sub};
use crate::robots::pose::{add, cross, dot, scaled};
use crate::simulation::cloth::Cloth;
use crate::statistic::random::Pcg32;

/// Kilograms of one cubic meter of air at 15 °C, at the height of the sea.
pub const AIR_DENSITY: f64 = 1.225;
/// Meters per second squared.
pub const GRAVITY: f64 = 9.81;

/// How well the air can push a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// The number `C` for air that comes straight onto the surface.
    pub straight: f64,
    /// The same for air that slides along it.
    pub along: f64,
}

/// A thin plate or a piece of cloth. One push counts for both of its sides.
pub const PLATE: Shape = Shape {
    straight: 1.2,
    along: 0.02,
};
/// Each side of a block. The front is pushed and the back is pulled, which is 1.05 together. This
/// number was measured, so it has the rubbing in it.
pub const BLOCK_SIDE: Shape = Shape {
    straight: 0.525,
    along: 0.0,
};

/// The push on a flat piece in newtons, on average over the next `time` seconds.
///
/// `area` is the normal of the piece, as long as its area. `air` is the velocity of the air as seen
/// from the piece. While the wind takes the piece along, the push gets smaller. The formula has the
/// exact solution for a free piece with this `mass`, so even a feather never gets faster than the wind.
///
/// ```
/// use algorithms::mechanics::wind::{PLATE, push};
///
/// // Twice the speed gives four times the push.
/// let force = |speed: f64| push([0.5, 0.0, 0.0], [speed, 0.0, 0.0], PLATE, 1.0, 0.0)[0];
/// assert!((force(20.0) / force(10.0) - 4.0).abs() < 1e-12);
/// ```
#[must_use]
pub fn push(area: [f64; 3], air: [f64; 3], shape: Shape, mass: f64, time: f64) -> [f64; 3] {
    let size = length(area);
    if size == 0.0 {
        return [0.0; 3];
    }
    let normal = scaled(area, 1.0 / size);
    let straight = scaled(normal, dot(air, normal));
    let force = |part: [f64; 3], number: f64| {
        let k = 0.5 * AIR_DENSITY * number * size * length(part);
        scaled(part, k / (1.0 + k * time / mass))
    };
    add(
        force(straight, shape.straight),
        force(sub(air, straight), shape.along),
    )
}

/// One wave of the gusts.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Eddy {
    /// Where the wave goes to, in radians per meter.
    wave: [f64; 3],
    /// The velocity at its top for gusts of 1 m/s. It is at a right angle to `wave`, so that the
    /// air neither piles up nor thins out anywhere.
    motion: [f64; 3],
    phase: f64,
}

/// A steady wind with gusts.
///
/// The gusts are a sum of waves that drift along with the wind. Larger ones are stronger: the speed in
/// an eddy goes with the third root of its size, as in real turbulence.
#[derive(Debug, Clone, PartialEq)]
pub struct Wind {
    /// The steady part in meters per second.
    pub velocity: [f64; 3],
    /// The usual size of the gusts, as a share of the steady speed.
    pub gusts: f64,
    eddies: Vec<Eddy>,
    drift: [f64; 3],
}

impl Wind {
    /// A steady wind without gusts.
    #[must_use]
    pub fn new(velocity: [f64; 3]) -> Self {
        Self::with_waves(velocity, |random| {
            let height = 2.0 * random.unit() - 1.0;
            let (sin, cos) = (TAU * random.unit()).sin_cos();
            let flat = (1.0 - height * height).sqrt();
            [flat * cos, height, flat * sin]
        })
    }

    /// The same, but its gusts only blow along X and Y and are the same for each Z.
    #[must_use]
    pub fn flat(velocity: [f64; 3]) -> Self {
        Self::with_waves(velocity, |random| {
            let (sin, cos) = (TAU * random.unit()).sin_cos();
            [cos, sin, 0.0]
        })
    }

    /// `direction` gives a random direction of length 1.
    fn with_waves(velocity: [f64; 3], direction: impl Fn(&mut Pcg32) -> [f64; 3]) -> Self {
        const COUNT: usize = 14;
        let mut random = Pcg32::new(11);
        let mut eddies: Vec<Eddy> = (0..COUNT)
            .map(|i| {
                // From 6 m down to 40 cm.
                let size = 6.0 * (0.4_f64 / 6.0).powf(i as f64 / (COUNT - 1) as f64);
                let way = direction(&mut random);
                let other = direction(&mut random);
                let mut across = cross(way, other);
                if way[2] == 0.0 {
                    across = [-way[1], way[0], 0.0];
                }
                let strength = size.cbrt() / length(across).max(1e-9);
                Eddy {
                    wave: scaled(way, TAU / size),
                    motion: scaled(across, strength),
                    phase: TAU * random.unit(),
                }
            })
            .collect();
        // The mean of sin² is one half.
        let total: f64 = eddies.iter().map(|e| 0.5 * dot(e.motion, e.motion)).sum();
        for eddy in &mut eddies {
            eddy.motion = scaled(eddy.motion, 1.0 / total.sqrt());
        }
        Self {
            velocity,
            gusts: 0.0,
            eddies,
            drift: [0.0; 3],
        }
    }

    /// Lets the gusts drift for a time.
    pub fn advance(&mut self, time: f64) {
        self.drift = add(self.drift, scaled(self.velocity, time));
    }

    /// The velocity of the air at a place.
    #[must_use]
    pub fn at(&self, place: [f64; 3]) -> [f64; 3] {
        let strength = self.gusts * length(self.velocity);
        if strength == 0.0 {
            return self.velocity;
        }
        let here = sub(place, self.drift);
        self.eddies.iter().fold(self.velocity, |sum, eddy| {
            let now = (dot(eddy.wave, here) + eddy.phase).sin();
            add(sum, scaled(eddy.motion, strength * now))
        })
    }
}

/// Changes the velocities of a cloth by the wind of `time` seconds. Its own field `air` should be 0,
/// or it feels the air twice.
///
/// It returns the pressure on each triangle in N/m², positive if the air comes from the back.
pub fn blow(cloth: &mut Cloth, wind: &Wind, shape: Shape, time: f64) -> Vec<f64> {
    let Cloth {
        positions,
        velocities,
        inverse_masses,
        triangles,
        ..
    } = cloth;
    let wide = |v: [f32; 3]| v.map(f64::from);
    // The mass that a triangle has of each of its corners: they share it by the number of triangles.
    let mut around = vec![0.0_f64; positions.len()];
    for i in triangles.iter().flatten() {
        around[*i as usize] += 1.0;
    }
    // All triangles feel the velocities from the start of the step.
    let before = velocities.clone();
    triangles
        .iter()
        .map(|t| {
            let corners = t.map(|i| i as usize);
            let [a, b, c] = corners.map(|i| wide(positions[i]));
            let area = scaled(cross(sub(b, a), sub(c, a)), 0.5);
            let middle = scaled(add(a, add(b, c)), 1.0 / 3.0);
            let own = corners
                .iter()
                .fold([0.0; 3], |sum, i| add(sum, wide(before[*i])));
            let free = corners.iter().filter(|i| inverse_masses[**i] > 0.0);
            let mass: f64 = free
                .map(|i| 1.0 / (f64::from(inverse_masses[*i]) * around[*i]))
                .sum();
            if mass == 0.0 {
                return 0.0;
            }
            let air = sub(wind.at(middle), scaled(own, 1.0 / 3.0));
            let force = push(area, air, shape, mass, time);
            for i in corners {
                let change = time * f64::from(inverse_masses[i]) / 3.0;
                for (v, f) in velocities[i].iter_mut().zip(force) {
                    *v += (change * f) as f32;
                }
            }
            dot(force, area) / dot(area, area).max(f64::MIN_POSITIVE)
        })
        .collect()
}

/// A block that slides, tips over and tumbles.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// Half of its size along its own X, Y and Z, in meters.
    pub half: [f64; 3],
    /// Its motion.
    pub body: RigidBody,
    /// The push of the wind in the last step, in newtons.
    pub force: [f64; 3],
}

/// The 12 triangles of a block by the signs of their corners, with the normals outward.
const SIDES: [[[f64; 3]; 3]; 12] = {
    const fn corner(axis: usize, sign: f64, u: f64, v: f64) -> [f64; 3] {
        match axis {
            0 => [sign, u, v],
            1 => [v, sign, u],
            _ => [u, v, sign],
        }
    }
    let mut sides = [[[0.0; 3]; 3]; 12];
    let mut i = 0;
    while i < 6 {
        let (axis, sign) = (i / 2, if i % 2 == 0 { 1.0 } else { -1.0 });
        let square = [
            corner(axis, sign, -1.0, -sign),
            corner(axis, sign, 1.0, -sign),
            corner(axis, sign, 1.0, sign),
            corner(axis, sign, -1.0, sign),
        ];
        sides[2 * i] = [square[0], square[1], square[2]];
        sides[2 * i + 1] = [square[0], square[2], square[3]];
        i += 1;
    }
    sides
};

impl Block {
    /// A block of a size in meters that stands with the middle of its bottom at a `place`.
    #[must_use]
    pub fn new(size: [f64; 3], place: [f64; 3], mass: f64) -> Self {
        let [x, y, z] = size.map(|s| s * s * mass / 12.0);
        let inertia = [[y + z, 0.0, 0.0], [0.0, x + z, 0.0], [0.0, 0.0, x + y]];
        let middle = add(place, [0.0, 0.5 * size[1], 0.0]);
        Self {
            half: size.map(|s| 0.5 * s),
            body: RigidBody::new(middle, mass, inertia),
            force: [0.0; 3],
        }
    }

    /// The place of a corner, or of any other point given in shares of the half size.
    #[must_use]
    pub fn point(&self, signs: [f64; 3]) -> [f64; 3] {
        self.body
            .to_world([0, 1, 2].map(|k| signs[k] * self.half[k]))
    }

    /// The places of its eight corners.
    #[must_use]
    pub fn corners(&self) -> [[f64; 3]; 8] {
        std::array::from_fn(|i| {
            self.point([0, 1, 2].map(|k| if i >> k & 1 == 1 { 1.0 } else { -1.0 }))
        })
    }

    /// The corners and the middle of each edge.
    fn feelers(&self) -> impl Iterator<Item = [f64; 3]> {
        (0..27)
            .map(|i| [i % 3, i / 3 % 3, i / 9].map(|k| f64::from(k) - 1.0))
            .filter(|signs| signs.iter().filter(|s| **s == 0.0).count() < 2)
            .map(|signs| self.point(signs))
    }

    fn blow(&mut self, wind: &Wind, time: f64) {
        let mut pushes = [([0.0; 3], [0.0; 3]); 12];
        for (slot, side) in pushes.iter_mut().zip(&SIDES) {
            let [a, b, c] = side.map(|signs| self.point(signs));
            let area = scaled(cross(sub(b, a), sub(c, a)), 0.5);
            let middle = scaled(add(a, add(b, c)), 1.0 / 3.0);
            let air = sub(wind.at(middle), self.body.velocity_at(middle));
            *slot = (middle, push(area, air, BLOCK_SIDE, self.body.mass(), time));
        }
        self.force = pushes.iter().fold([0.0; 3], |sum, (_, f)| add(sum, *f));
        for (place, force) in pushes {
            self.body.push(place, scaled(force, time));
        }
    }

    /// If a place is inside, the way out through the closest side: its direction and its length.
    fn way_out(&self, place: [f64; 3]) -> Option<([f64; 3], f64)> {
        let local = self.body.to_local(place);
        let depths = [0, 1, 2].map(|k| self.half[k] - local[k].abs());
        let k = (0..3).min_by(|a, b| depths[*a].total_cmp(&depths[*b]))?;
        let mut way = [0.0; 3];
        way[k] = local[k].signum();
        (depths[k] > 0.0).then(|| (self.body.direction(way), depths[k]))
    }
}

/// Blocks on a rough floor at the height 0.
#[derive(Debug, Clone, PartialEq)]
pub struct Blocks {
    /// All of them.
    pub blocks: Vec<Block>,
    /// Friction between blocks, and between a block and the floor.
    pub friction: f64,
}

impl Blocks {
    /// Moves all blocks by a step of `time` seconds, which should be at most a hundredth.
    ///
    /// Two blocks touch where a corner of one, or the middle of an edge, is in the other one.
    pub fn step(&mut self, wind: &Wind, time: f64) {
        let mut touches = Vec::new();
        for (i, block) in self.blocks.iter_mut().enumerate() {
            block.blow(wind, time);
            block.body.velocity[1] -= GRAVITY * time;
            touches.extend(
                block
                    .corners()
                    .iter()
                    .filter(|c| c[1] < 0.0)
                    .map(|c| Touch {
                        body: i,
                        other: None,
                        place: *c,
                        normal: [0.0, 1.0, 0.0],
                        depth: -c[1],
                    }),
            );
        }
        for (i, a) in self.blocks.iter().enumerate() {
            for (k, b) in self.blocks.iter().enumerate() {
                let apart = length(sub(a.body.position, b.body.position));
                if i == k || apart > length(a.half) + length(b.half) {
                    continue;
                }
                touches.extend(a.feelers().filter_map(|place| {
                    b.way_out(place).map(|(normal, depth)| Touch {
                        body: i,
                        other: Some(k),
                        place,
                        normal,
                        depth,
                    })
                }));
            }
        }
        let mut bodies: Vec<_> = self.blocks.iter().map(|b| b.body).collect();
        let surface = Surface {
            friction: self.friction,
            bounce: 0.15,
        };
        resolve(&mut bodies, &touches, surface, time, 20);
        for (block, mut body) in self.blocks.iter_mut().zip(bodies) {
            body.advance(time);
            block.body = body;
        }
    }
}

/// The wind speed that pushes with a given force on something with the front `area`, in m/s.
///
/// With the weight as the force, this is the speed at which it falls through still air. With the
/// friction as the force, it is the wind that makes it slide.
#[must_use]
pub fn speed_for(force: f64, area: f64, number: f64) -> f64 {
    (2.0 * force / (AIR_DENSITY * number * area)).sqrt()
}

/// The wind that tips over a block instead of sliding it, for its size along the wind, upward and
/// across the wind.
///
/// The wind pushes at half of the height. It has to lift the weight around the lower edge, which is
/// half of the length away.
#[must_use]
pub fn tips_at(size: [f64; 3], mass: f64) -> f64 {
    let [long, high, wide] = size;
    speed_for(
        mass * GRAVITY * long / high,
        high * wide,
        2.0 * BLOCK_SIDE.straight,
    )
}

/// The angle in radians between a hinged plate and the vertical in a steady wind.
///
/// Robert Hooke built such a plate to measure the wind. Around the hinge, the push on the plate has
/// the same lever as its weight has when it hangs out sideways, so `½ ρ C A (U cos φ)² = m g sin φ`.
#[must_use]
pub fn gauge_angle(speed: f64, mass: f64, area: f64) -> f64 {
    let q = 0.5 * AIR_DENSITY * PLATE.straight * area * speed * speed / (mass * GRAVITY);
    // sin φ = q (1 - sin² φ)
    (2.0 * q / (1.0 + (1.0 + 4.0 * q * q).sqrt())).asin()
}
