//! Photon mapping: light starts at the lamps, and leaves marks where it lands.
//!
//! A path from the eye can hardly find a small lamp through a glass ball, because it would have to
//! bend in exactly the right way. Light has no such problem: it starts at the lamp and lands
//! somewhere. So first, many photons fly from the lamps and are stored where they hit a matte
//! surface. Then, each pixel collects the photons around the point that it sees. Many photons in a
//! small circle mean bright light.
//!
//! The circle has to have a size, and that blurs the picture. With few photons, a small circle is
//! noisy, and a large one washes out sharp edges. Progressive photon mapping makes many small maps
//! one after the other, each with a smaller circle, and takes the average. Then both the noise and
//! the blur go to zero.
//!
//! [`Photon`], [`PhotonMap`] and [`next_radius`] know nothing about scenes, so any renderer can use
//! them. [`shoot`] and [`trace`] do both halves for the scenes of
//! [`path_tracing`](super::path_tracing).
//!
//! H. W. Jensen, *Global Illumination using Photon Maps*, 1996; C. Knaus and M. Zwicker,
//! *Progressive Photon Mapping: A Probabilistic Approach*, 2011.

use super::vector::Vec3;
use std::f64::consts::PI;

mod flight;

pub use flight::{Flight, shoot, trace};

/// Light that has landed on a matte surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Photon {
    /// Where it landed.
    pub place: Vec3,
    /// The direction in which it flew, with length 1.
    pub direction: Vec3,
    /// How much light it carries.
    pub light: Vec3,
}

/// Photons, sorted so that those around a point are found fast.
#[derive(Debug, Clone, PartialEq)]
pub struct PhotonMap {
    photons: Vec<Photon>,
    /// For each slot of the table, where its photons start. One more entry has the end.
    starts: Vec<u32>,
    radius: f64,
}

impl PhotonMap {
    /// Sorts the photons into cells for searches with this radius.
    ///
    /// A cell is as wide as the circle, so a circle never touches more than eight of them.
    ///
    /// # Panics
    ///
    /// If the radius is not positive.
    #[must_use]
    pub fn new(photons: Vec<Photon>, radius: f64) -> Self {
        assert!(radius > 0.0, "the circle needs a size");
        let slots = photons.len().next_power_of_two().max(16);
        let side = 2.0 * radius;
        let slot_of = |photon: &Photon| slot(cell(photon.place, side), slots);
        let mut starts = vec![0_u32; slots + 1];
        for photon in &photons {
            starts[slot_of(photon) + 1] += 1;
        }
        for i in 0..slots {
            starts[i + 1] += starts[i];
        }
        let mut next = starts.clone();
        let mut sorted = photons.clone();
        for photon in photons {
            let place = &mut next[slot_of(&photon)];
            sorted[*place as usize] = photon;
            *place += 1;
        }
        Self {
            photons: sorted,
            starts,
            radius,
        }
    }

    /// All photons, in the order of the cells.
    #[must_use]
    pub fn photons(&self) -> &[Photon] {
        &self.photons
    }

    /// The radius of the circle.
    #[must_use]
    pub fn radius(&self) -> f64 {
        self.radius
    }

    /// Calls `visit` for each photon around a place, with the square of its distance.
    pub fn near(&self, place: Vec3, mut visit: impl FnMut(&Photon, f64)) {
        let side = 2.0 * self.radius;
        let square = self.radius * self.radius;
        let half = Vec3::ONE * self.radius;
        let first = cell(place - half, side);
        for corner in 0..8 {
            let here = [0, 1, 2].map(|axis| first[axis] + (corner >> axis & 1));
            let slot = slot(here, self.starts.len() - 1);
            let range = self.starts[slot] as usize..self.starts[slot + 1] as usize;
            for photon in &self.photons[range] {
                let way = photon.place - place;
                let distance = way.dot(way);
                // Two cells can share a slot, and then this photon belongs to the other one.
                if distance < square && cell(photon.place, side) == here {
                    visit(photon, distance);
                }
            }
        }
    }

    /// The light that a white matte surface sends on at a place.
    ///
    /// It is the sum over the photons in the circle, divided by the area of the circle. Photons
    /// near the middle count more, up to twice as much, so the picture has no hard steps.
    #[must_use]
    pub fn light_at(&self, place: Vec3, normal: Vec3) -> Vec3 {
        let mut sum = Vec3::ZERO;
        let square = self.radius * self.radius;
        self.near(place, |photon, distance| {
            // Light on the back of a thin wall does not count.
            if photon.direction.dot(normal) < 0.0 {
                sum += photon.light * (2.0 * (1.0 - distance / square));
            }
        });
        sum * (1.0 / (PI * square * PI))
    }
}

fn cell(place: Vec3, side: f64) -> [i32; 3] {
    [place.x, place.y, place.z].map(|v| (v / side).floor() as i32)
}

fn slot([x, y, z]: [i32; 3], slots: usize) -> usize {
    let mixed = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ (z as u32).wrapping_mul(0xC2B2_AE3D);
    (mixed ^ (mixed >> 15)) as usize & (slots - 1)
}

/// The radius for the next map, after `round` maps (from 1).
///
/// The area shrinks a little slower than the number of photons grows. So both the blur of the
/// circle and the noise of the average go to zero. The factor 0.7 shares the work between them.
#[must_use]
pub fn next_radius(radius: f64, round: u32) -> f64 {
    let round = f64::from(round);
    radius * ((round + 0.7) / (round + 1.0)).sqrt()
}
