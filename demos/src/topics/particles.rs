//! Bindings of `algorithms::rendering::particles` for the page about particles.

use algorithms::rendering::particles::{
    Landing, Obstacle, Particles, Rules, Source, flakes, puffs,
};
use wasm_bindgen::prelude::*;

const BALL: Obstacle = Obstacle {
    center: [1.15, 0.5, -0.1],
    radius: 0.5,
};

/// The rules for each kind of particles, without wind.
fn preset(name: &str) -> Result<Rules, String> {
    let rules = Rules {
        source: Source::Disk(0.3),
        place: [0.0, 0.02, 0.0],
        life: [0.7, 1.5],
        speed: [0.0, 0.5, 0.0],
        spread: 0.25,
        pull: [0.0, 2.6, 0.0],
        drag: 1.6,
        wind: [0.0; 3],
        swirl: 0.55,
        swirl_size: 0.16,
        landing: Landing::Slide,
    };
    Ok(match name {
        "fire" => rules,
        "smoke" => Rules {
            source: Source::Disk(0.13),
            life: [3.0, 5.5],
            speed: [0.0, 0.9, 0.0],
            spread: 0.12,
            pull: [0.0, 0.28, 0.0],
            drag: 0.8,
            swirl: 0.34,
            swirl_size: 0.24,
            ..rules
        },
        "sparks" => Rules {
            source: Source::Disk(0.03),
            place: [-0.9, 0.75, 0.0],
            life: [0.5, 1.9],
            speed: [2.6, 1.9, 0.0],
            spread: 1.5,
            pull: [0.0, -9.8, 0.0],
            drag: 0.25,
            swirl: 1.2,
            swirl_size: 0.2,
            landing: Landing::Bounce(0.42),
            ..rules
        },
        "snow" => Rules {
            source: Source::Box([2.6, 0.15, 2.0]),
            place: [0.0, 2.75, 0.0],
            life: [5.0, 9.0],
            speed: [0.0, -0.5, 0.0],
            spread: 0.1,
            pull: [0.0, -1.1, 0.0],
            drag: 2.0,
            swirl: 0.4,
            swirl_size: 0.35,
            landing: Landing::Stay,
            ..rules
        },
        _ => return Err(format!("no particles are called {name}")),
    })
}

/// A pool of particles and the order to draw them.
#[wasm_bindgen]
pub struct ParticlePool {
    pool: Particles,
    rules: Rules,
    order: Vec<u32>,
}

#[wasm_bindgen]
impl ParticlePool {
    /// `kind` is `fire`, `smoke`, `sparks` or `snow`.
    #[wasm_bindgen(constructor)]
    pub fn new(kind: &str, count: usize) -> Result<Self, String> {
        let rules = preset(kind)?;
        let mut pool = Particles::new(count.clamp(1, 400_000), rules, 1);
        pool.fly_ahead(Some(BALL));
        Ok(Self {
            pool,
            rules,
            order: Vec::new(),
        })
    }

    /// The speed of the wind along x, and how strong the swirls are compared to the usual ones.
    #[wasm_bindgen(js_name = setAir)]
    pub fn set_air(&mut self, wind: f32, swirls: f32) {
        self.pool.set_rules(Rules {
            wind: [wind, 0.0, 0.0],
            swirl: swirls * self.rules.swirl,
            ..self.rules
        });
    }

    /// Moves all particles.
    pub fn step(&mut self, dt: f32) {
        self.pool.step(dt, Some(BALL));
    }

    /// Finds the order from far to near, for a camera that looks in this direction.
    pub fn sort(&mut self, x: f32, y: f32, z: f32) {
        self.order = self.pool.far_to_near([x, y, z]);
    }

    /// Goes back to the order of the pool.
    pub fn unsort(&mut self) {
        self.order.clear();
    }

    /// For the graphics card, 8 numbers for each particle: place, age from 0 to 1, speed, and a
    /// random number.
    pub fn data(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(8 * self.pool.count());
        let (places, speeds) = (self.pool.places(), self.pool.speeds());
        let (ages, seeds) = (self.pool.ages(), self.pool.seeds());
        let mut add = |i: usize| {
            let ([x, y, z], [u, v, w]) = (places[i], speeds[i]);
            out.extend_from_slice(&[x, y, z, ages[i], u, v, w, seeds[i]]);
        };
        if self.order.is_empty() {
            (0..places.len()).for_each(add);
        } else {
            self.order.iter().for_each(|&i| add(i as usize));
        }
        out
    }

    /// The ball in the way: its middle and its radius.
    pub fn ball(&self) -> Vec<f32> {
        let [x, y, z] = BALL.center;
        vec![x, y, z, BALL.radius]
    }

    /// New particles per second.
    pub fn rate(&self) -> f64 {
        let [short, long] = self.rules.life;
        self.pool.count() as f64 * 2.0 / f64::from(short + long)
    }
}

/// A sheet of 4 × 4 pictures with `side` pixels each, and two bytes per pixel: `puffs` or `flakes`.
#[wasm_bindgen(js_name = particleSheet)]
pub fn particle_sheet(kind: &str, side: usize) -> Result<Vec<u8>, String> {
    let side = side.clamp(8, 256);
    match kind {
        "puffs" => Ok(puffs(side)),
        "flakes" => Ok(flakes(side)),
        _ => Err(format!("no pictures are called {kind}")),
    }
}
