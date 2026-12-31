//! Hair on the head of a mannequin, and single hairs that hang from a bar.

use super::{V3, finite, turn};
use physics::{
    CollisionShape, Followers, Group, Hair, HairStyle, Hold, Part, RigidBody, WorldShape, scalp,
};
use std::sync::Arc;
use wasm_bindgen::prelude::*;

const STILL: [f32; 4] = [1.0, 0.0, 0.0, 0.0];

/// Hair on a body that moves as the page says.
#[wasm_bindgen]
pub struct HairLab {
    hair: Hair,
    followers: Followers,
    /// The body on which the hair grows, and one that stands still below it.
    bodies: Vec<RigidBody>,
}

fn skull() -> Part {
    let shape = CollisionShape::TaperedCapsule {
        half_height: 0.045,
        bottom: 0.062,
        top: 0.088,
    };
    Part::new(shape, [0.0, -0.045, 0.012])
}

/// Places on the skull that grow hair, and the way they grow: to the side, from a parting.
fn roots(count: usize) -> (Vec<V3>, Vec<V3>) {
    let Part { shape, at, .. } = skull();
    let WorldShape::TaperedCapsule(bone) = WorldShape::new(&shape, at, &STILL) else {
        return (Vec::new(), Vec::new());
    };
    // The hairline is high above the face and low in the neck.
    let hairy = |d: &V3| d[1] > 0.05 + 0.4 * d[2];
    let grow = |d: V3| {
        let mut far = 0.2;
        for _ in 0..24 {
            far -= bone.distance(d.map(|v| v * far));
        }
        let side = if d[0] < 0.0 { -0.45 } else { 0.45 };
        let way = [0.8 * d[0] + side, 0.8 * d[1] + 0.05, 0.5 * d[2] - 0.4];
        (d.map(|v| v * far), way)
    };
    let all = scalp((1.44 * count as f32) as usize, -0.35);
    all.into_iter().filter(hairy).map(grow).unzip()
}

#[wasm_bindgen]
impl HairLab {
    /// A mannequin with about so many simulated and drawn hairs. Each simulated one has `pieces`.
    pub fn person(guides: usize, drawn: usize, pieces: usize) -> Result<HairLab, String> {
        if !(10..=5_000).contains(&guides) || drawn > 50_000 || !(2..=200).contains(&pieces) {
            return Err(format!("not {guides} and {drawn} hairs of {pieces} pieces"));
        }
        let neck = CollisionShape::Capsule {
            radius: 0.046,
            half_height: 0.07,
        };
        let nose = Part::new(
            CollisionShape::Sphere { radius: 0.011 },
            [0.0, -0.045, 0.09],
        );
        let head = Group::new(vec![skull(), Part::new(neck, [0.0, -0.16, -0.012]), nose]);
        let head = RigidBody::kinematic([0.0; 3], CollisionShape::Group(Arc::new(head)));
        let shoulders = CollisionShape::Capsule {
            radius: 0.062,
            half_height: 0.13,
        };
        let mut chest = RigidBody::kinematic([0.0, -0.29, -0.015], shoulders);
        chest.q = turn(&[1.0, 0.0, 0.0, 1.0])?;
        let (at, way) = roots(guides);
        let hair = Hair::new(&at, &way, pieces, HairStyle::default(), &head);
        Ok(Self {
            followers: Followers::new(&hair, &roots(drawn).0),
            hair,
            bodies: vec![head, chest],
        })
    }

    /// One hair that hangs from a bar.
    pub fn single(pieces: usize) -> Result<HairLab, String> {
        if !(2..=200).contains(&pieces) {
            return Err(format!("not {pieces} pieces"));
        }
        let half_extents = [0.025, 0.01, 0.025];
        let bar = RigidBody::kinematic([0.0; 3], CollisionShape::Box { half_extents });
        let (root, down) = ([[0.0, -0.01, 0.0]], [[0.0, -1.0, 0.0]]);
        let hair = Hair::new(&root, &down, pieces, HairStyle::default(), &bar);
        Ok(Self {
            followers: Followers::new(&hair, &root),
            hair,
            bodies: vec![bar],
        })
    }

    /// Length, how far a hair stands out by itself, and radius and height of its curls, all in m, and
    /// how much hairs gather in locks, from 0 to 1.
    #[wasm_bindgen(js_name = setStyle)]
    pub fn set_style(&mut self, numbers: &[f32]) -> Result<(), String> {
        let [length, reach, curl, pitch, lock] = finite("a style", numbers)?;
        if length < 0.01
            || reach < 0.0
            || curl < 0.0
            || pitch < 1e-3
            || !(0.0..=1.0).contains(&lock)
        {
            return Err(format!("no hair looks like {numbers:?}"));
        }
        self.hair.set_style(HairStyle {
            length,
            reach,
            curl,
            pitch,
            lock,
        });
        Ok(())
    }

    /// How the hairs keep their length: `rounds`, `tether` or `exact`.
    #[wasm_bindgen(js_name = setHold)]
    pub fn set_hold(&mut self, way: &str, rounds: u32) -> Result<(), String> {
        self.hair.config.hold = match way {
            "rounds" => Hold::Rounds(rounds.min(100)),
            "tether" => Hold::Tethered(rounds.min(100)),
            "exact" => Hold::Exact,
            _ => return Err(format!("no way to hold {way}")),
        };
        Ok(())
    }

    /// Wind along x and z in m/s, and how much hairs share their speed and push each other away.
    #[wasm_bindgen(js_name = setAir)]
    pub fn set_air(&mut self, wind_x: f32, wind_z: f32, share: f32, push: f32) {
        let c = &mut self.hair.config;
        c.wind = [wind_x, 0.0, wind_z];
        (c.grid_friction, c.grid_push) = (share, push);
    }

    /// Lets the hairs stand straight out.
    pub fn comb(&mut self) {
        self.hair.comb(&self.bodies[0]);
    }

    /// Moves the body with the hair to a place and turn within `dt`, and the hair with it.
    pub fn step(&mut self, at: &[f32], turned: &[f32], dt: f32) -> Result<(), String> {
        let (at, q) = (finite::<3>("a place", at)?, turn(turned)?);
        if !(dt > 0.0 && dt < 0.1) {
            return Err(format!("{dt} is no step"));
        }
        let head = &mut self.bodies[0];
        head.v = [0, 1, 2].map(|k| (at[k] - head.x[k]) / dt);
        (head.x, head.q) = (at, q);
        let bodies: Vec<&RigidBody> = self.bodies.iter().collect();
        self.hair.step(dt, bodies[0], &bodies);
        Ok(())
    }

    /// Number of simulated hairs.
    pub fn strands(&self) -> usize {
        self.hair.strands()
    }

    /// Points of the simulated hairs.
    pub fn points(&self) -> Vec<f32> {
        self.hair.points().concat()
    }

    /// Points of the drawn hairs, with `finer` points for each piece.
    pub fn drawn(&self, finer: usize) -> Vec<f32> {
        let finer = finer.clamp(1, 16);
        self.hair
            .follow(&self.followers, &self.bodies[0], finer)
            .concat()
    }

    /// How far a hair is stretched, 1 for not at all.
    pub fn stretch(&self) -> f32 {
        self.hair.longest_stretch()
    }

    /// Triangles of a body, relative to it: 0 is the one with the hair.
    pub fn skin(&self, body: usize) -> Vec<f32> {
        let shape = self.bodies.get(body).map(|b| b.shape.triangles(40));
        shape.unwrap_or_default().concat().concat()
    }

    /// Place and turn of a body.
    pub fn pose(&self, body: usize) -> Vec<f32> {
        let b = self.bodies.get(body);
        b.map_or_else(Vec::new, |b| [&b.x[..], &b.q[..]].concat())
    }
}
