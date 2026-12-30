//! Smoothing kernels: how much a particle counts at a distance.
//!
//! A fluid made of particles has no value between them. A kernel spreads each particle over a small
//! round spot, and the sum of all spots is a smooth field, for example the density. The spot is
//! highest in the middle and ends at the radius h, so only near particles matter. Its volume is 1,
//! or the mass would change with the radius. Each kernel here is cheap and has one property that
//! the others lack.

use std::f64::consts::{PI, TAU};

/// The form of a kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// Needs no square root, because it only uses the square of the distance. Good for the density.
    /// Its slope is 0 in the middle, so particles that are very close would not push each other.
    Poly6,
    /// Has a pointed top. Its slope is steepest in the middle, so it is good for the pressure.
    Spiky,
    /// Has a Laplacian that is never negative. Good for friction, which must not make anything
    /// faster. Its middle is infinitely high.
    Viscosity,
    /// Two polynomials of degree three, close to a bell curve. The classic one of astronomy.
    CubicSpline,
    /// As smooth as the cubic spline, but it does not let particles stick together in pairs.
    WendlandC2,
}

impl Shape {
    /// All shapes in this module.
    pub const ALL: [Self; 5] = [
        Self::Poly6,
        Self::Spiky,
        Self::Viscosity,
        Self::CubicSpline,
        Self::WendlandC2,
    ];

    /// Value, slope and second derivative at `q`, the distance as a part of the radius.
    fn at(self, q: f64, dimensions: usize) -> [f64; 3] {
        let p = 1.0 - q;
        match self {
            Self::Poly6 => {
                let s = 1.0 - q * q;
                let bend = 6.0 * s * (4.0 * q * q - s);
                [s * s * s, -6.0 * q * s * s, bend]
            }
            Self::Spiky => [p * p * p, -3.0 * p * p, 6.0 * p],
            // Found backwards: start with the Laplacian 1 − q and integrate twice.
            Self::Viscosity if dimensions == 2 => [
                q * q / 4.0 - q * q * q / 9.0 - 5.0 / 36.0 - q.ln() / 6.0,
                q / 2.0 - q * q / 3.0 - 1.0 / (6.0 * q),
                0.5 - 2.0 * q / 3.0 + 1.0 / (6.0 * q * q),
            ],
            Self::Viscosity => [
                -0.5 * q * q * q + q * q + 0.5 / q - 1.0,
                -1.5 * q * q + 2.0 * q - 0.5 / (q * q),
                -3.0 * q + 2.0 + 1.0 / (q * q * q),
            ],
            Self::CubicSpline if q < 0.5 => [
                6.0 * q * q * (q - 1.0) + 1.0,
                18.0 * q * q - 12.0 * q,
                36.0 * q - 12.0,
            ],
            Self::CubicSpline => [2.0 * p * p * p, -6.0 * p * p, 12.0 * p],
            Self::WendlandC2 => [
                p * p * p * p * (1.0 + 4.0 * q),
                -20.0 * q * p * p * p,
                -20.0 * p * p * (1.0 - 4.0 * q),
            ],
        }
    }

    /// The factor that makes the volume 1 for a radius of 1.
    fn factor(self, dimensions: usize) -> f64 {
        let (in_2d, in_3d) = match self {
            Self::Poly6 => (4.0, 315.0 / 64.0),
            Self::Spiky => (10.0, 15.0),
            Self::Viscosity => (40.0, 7.5),
            Self::CubicSpline => (40.0 / 7.0, 8.0),
            Self::WendlandC2 => (7.0, 10.5),
        };
        (if dimensions == 2 { in_2d } else { in_3d }) / PI
    }
}

/// A kernel with a radius, in 2D or 3D.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::kernels::{Kernel, Shape};
///
/// let kernel = Kernel::new(Shape::Poly6, 0.1, 3);
/// assert!(kernel.weight(0.02) > kernel.weight(0.08));
/// assert_eq!(kernel.weight(0.1), 0.0);
/// // All of the mass is inside.
/// assert!((kernel.volume(1000) - 1.0).abs() < 1e-5);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kernel {
    shape: Shape,
    radius: f64,
    dimensions: usize,
    scale: f64,
}

impl Kernel {
    /// Makes a kernel that ends at `radius`.
    ///
    /// # Panics
    ///
    /// If the radius is not positive, or if `dimensions` is not 2 or 3.
    #[must_use]
    pub fn new(shape: Shape, radius: f64, dimensions: usize) -> Self {
        assert!(radius > 0.0, "a kernel needs a radius");
        assert!(matches!(dimensions, 2 | 3), "only for 2D and 3D");
        Self {
            shape,
            radius,
            dimensions,
            scale: shape.factor(dimensions) / radius.powi(dimensions as i32),
        }
    }

    /// Value `k` of the shape, divided by the radius for each derivative.
    fn scaled(&self, distance: f64, k: i32) -> f64 {
        let q = distance / self.radius;
        if q >= 1.0 {
            return 0.0;
        }
        self.scale * self.shape.at(q, self.dimensions)[k as usize] / self.radius.powi(k)
    }

    /// How much a particle counts at a distance, in 1 / m² or 1 / m³.
    #[must_use]
    pub fn weight(&self, distance: f64) -> f64 {
        self.scaled(distance, 0)
    }

    /// How fast the weight changes with the distance. It is negative, because the weight falls.
    ///
    /// The gradient is this number times the direction away from the particle.
    #[must_use]
    pub fn slope(&self, distance: f64) -> f64 {
        self.scaled(distance, 1)
    }

    /// The Laplacian: how much the average around a place differs from the value there.
    #[must_use]
    pub fn laplacian(&self, distance: f64) -> f64 {
        let around = (self.dimensions - 1) as f64 / distance;
        self.scaled(distance, 2) + around * self.scaled(distance, 1)
    }

    /// Adds up the kernel over rings or shells from the middle to the radius. The result is 1.
    #[must_use]
    pub fn volume(&self, rings: usize) -> f64 {
        let width = self.radius / rings as f64;
        let ring = |i: usize| {
            let r = (i as f64 + 0.5) * width;
            let size = if self.dimensions == 2 {
                TAU * r
            } else {
                2.0 * TAU * r * r
            };
            self.weight(r) * size * width
        };
        (0..rings).map(ring).sum()
    }

    /// The density at a place in the plane, for particles of the same mass: mass × sum of weights.
    #[must_use]
    pub fn density(&self, particles: &[[f64; 2]], mass: f64, place: [f64; 2]) -> f64 {
        let weight = |p: &[f64; 2]| self.weight((p[0] - place[0]).hypot(p[1] - place[1]));
        mass * particles.iter().map(weight).sum::<f64>()
    }
}

/// The particles in a box from (0, 0) to `size`, and after them the mirror images of those that are
/// closer than `reach` to a wall.
///
/// Without them, the density next to a wall is too low, because half of the neighbors are missing.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::kernels::with_mirror_images;
///
/// let all = with_mirror_images(&[[1.0, 0.5], [5.0, 5.0]], [10.0, 10.0], 2.0);
/// // The one in the corner is behind both walls, and behind the corner.
/// assert_eq!(all[2..], [[-1.0, 0.5], [1.0, -0.5], [-1.0, -0.5]]);
/// ```
#[must_use]
pub fn with_mirror_images(particles: &[[f64; 2]], size: [f64; 2], reach: f64) -> Vec<[f64; 2]> {
    let mut all = particles.to_vec();
    for k in 0..2 {
        for i in 0..all.len() {
            for wall in [0.0, size[k]] {
                let mut mirrored = all[i];
                mirrored[k] = 2.0 * wall - mirrored[k];
                if (mirrored[k] - wall).abs() < reach {
                    all.push(mirrored);
                }
            }
        }
    }
    all
}
