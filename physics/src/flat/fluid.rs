//! Kernel of the 2D water.
//!
//! Position based fluids (Macklin and Müller 2013): each grain wants the density of a regular
//! grid of grains around it. A wall counts as if the water went on behind its surface, so that
//! the water does not get denser along the border.

use std::f32::consts::PI;

/// Reach of the kernel in distances between grains.
const REACH: f32 = 2.4;
const TABLE: usize = 48;

/// Properties of the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// Distance of two grains at rest, in meters.
    pub spacing: f32,
    /// Kilograms per square meter.
    pub density: f32,
    /// How much neighbors take over each other's speed, from 0 to 1.
    pub viscosity: f32,
    /// How much grains at the surface pull each other, from 0 to 1.
    pub cohesion: f32,
    /// Friction on bodies.
    pub friction: f32,
    /// Rounds per substep.
    pub iterations: u32,
}

impl Default for Water {
    fn default() -> Self {
        Self {
            spacing: 0.1,
            density: 1000.0,
            viscosity: 0.05,
            cohesion: 0.1,
            friction: 0.0,
            iterations: 1,
        }
    }
}

/// Kernel, normalized so that a regular grid has the density 1.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Kernel {
    pub reach: f32,
    scale: f32,
    /// Keeps lonely grains from big jumps.
    pub softening: f32,
    /// Density of the water behind a wall, by the distance to it.
    wall: [f32; TABLE + 1],
}

impl Kernel {
    pub fn new(spacing: f32) -> Self {
        let reach = REACH * spacing;
        let shape = |r: f32| {
            let q = (1.0 - r / reach).max(0.0);
            q * q * q
        };
        // Sums over a triangular grid with one grain per `spacing²`.
        let side = spacing * (2.0 / 3.0_f32.sqrt()).sqrt();
        let (mut density, mut slopes) = (0.0, 0.0);
        for i in -4_i32..=4 {
            for j in -4_i32..=4 {
                let x = side * (i as f32 + 0.5 * j as f32);
                let y = side * 0.75_f32.sqrt() * j as f32;
                let r = (x * x + y * y).sqrt();
                if (i, j) != (0, 0) && r < reach {
                    density += shape(r);
                    let q = 1.0 - r / reach;
                    let slope = 3.0 * q * q / reach;
                    slopes += slope * slope;
                }
            }
        }

        let hole = spacing / PI.sqrt();
        let step = reach / TABLE as f32;
        let mut wall = [0.0; TABLE + 1];
        let mut total = 0.0;
        for i in 0..2 * TABLE {
            let x = (i as f32 + 0.5) * step - reach;
            let column: f32 = (0..2 * TABLE)
                .map(|j| {
                    let y = (j as f32 + 0.5) * step - reach;
                    let r = (x * x + y * y).sqrt();
                    if r > hole { shape(r) } else { 0.0 }
                })
                .sum();
            total += column;
            for entry in wall.iter_mut().take((i + 1).saturating_sub(TABLE)) {
                *entry += column;
            }
        }
        Self {
            reach,
            scale: 1.0 / density,
            softening: 0.1 * slopes / (density * density),
            wall: wall.map(|w| w / total),
        }
    }

    /// Density at a distance, and its slope.
    #[inline]
    pub fn at(&self, r: f32) -> (f32, f32) {
        let q = 1.0 - r / self.reach;
        if q <= 0.0 {
            return (0.0, 0.0);
        }
        let q2 = q * q * self.scale;
        (q2 * q, -3.0 * q2 / self.reach)
    }

    /// Density of the water that a wall at a distance replaces, and its slope.
    #[inline]
    pub fn wall(&self, distance: f32) -> (f32, f32) {
        let step = self.reach / TABLE as f32;
        let at = distance.max(0.0) / step;
        let i = at as usize;
        if i >= TABLE {
            return (0.0, 0.0);
        }
        let (a, b) = (self.wall[i], self.wall[i + 1]);
        (a + (b - a) * (at - i as f32), (b - a) / step)
    }
}
