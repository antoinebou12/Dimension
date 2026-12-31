//! Thousands of balls and boxes in one of the scenes.

use super::scenes::{BALLS, Scene, ball};
use super::{GpuPlan, pass_words, write_words};
use physics::gpu::{GpuRigid, GpuRules, Write};
use physics::{CollisionShape, RigidBody};
use wasm_bindgen::prelude::*;

/// Radius, mass and speed of a ball that somebody throws.
const THROWN: [f32; 3] = [1.5, 500.0, 19.0];

/// A scene for `physics::gpu::GpuRigid`.
#[wasm_bindgen]
pub struct GpuBodies {
    scene: Scene,
    world: GpuRigid,
    writes: Vec<Write>,
    thrown: usize,
}

#[wasm_bindgen]
impl GpuBodies {
    /// `rain`, `pyramid`, `towers`, `drum` or a `stack` with about so many bodies, or `crash` for a
    /// few in empty space.
    #[wasm_bindgen(constructor)]
    pub fn new(scene: &str, count: usize, substeps: u32) -> Result<Self, String> {
        if !(1..=100_000).contains(&count) {
            return Err(format!("not a number of bodies: {count}"));
        }
        let scene = Scene::new(scene, count).ok_or_else(|| format!("no scene {scene}"))?;
        let rules = GpuRules {
            substeps,
            ..scene.rules
        };
        let world = GpuRigid::new(&scene.bodies, scene.big, rules)
            .ok_or("the card only knows balls and boxes")?;
        Ok(Self {
            scene,
            world,
            writes: Vec::new(),
            thrown: 0,
        })
    }

    /// What to create on the card. It can be taken once.
    pub fn plan(&mut self) -> GpuPlan {
        GpuPlan(self.world.take_plan())
    }

    /// Parts of a step in which the contacts push.
    #[wasm_bindgen(js_name = setSubsteps)]
    pub fn set_substeps(&mut self, substeps: u32) {
        let rules = GpuRules {
            substeps,
            ..*self.world.rules()
        };
        self.writes.push(self.world.set_rules(rules));
    }

    /// Throws a heavy ball from the eye at `from` along a line of sight. It starts on the way to
    /// the scene, which is `far` away.
    pub fn throw(&mut self, from: &[f32], way: &[f32], far: f32) -> Result<(), String> {
        let (Ok(from), Ok(way)) = (<[f32; 3]>::try_from(from), <[f32; 3]>::try_from(way)) else {
            return Err("a place and a direction need three numbers each".to_owned());
        };
        let length = way.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !(length > 0.0 && far.is_finite()) {
            return Err("no direction".to_owned());
        }
        let [radius, mass, speed] = THROWN;
        let way = way.map(|x| x / length);
        let mut place = [0, 1, 2].map(|k| from[k] + 0.68 * far * way[k]);
        place[1] = place[1].max(radius + 0.1);
        // A little upward, against the fall on the way.
        let speed = [speed * way[0], speed * way[1] + 3.0, speed * way[2]];
        let body = RigidBody::new(place, mass, ball(radius)).with_velocity(speed, [0.0; 3]);
        let at = self.scene.big - BALLS + self.thrown % BALLS;
        self.thrown += 1;
        self.writes
            .extend(self.world.replace(at, &[body]).into_iter().flatten());
        Ok(())
    }

    /// The passes of the next step. The page has to send the [`writes`](Self::writes) before.
    pub fn step(&mut self) -> Vec<u32> {
        if let Some(drum) = &self.scene.drum {
            let time = self.world.steps() as f32 * self.world.rules().step;
            let moved = self.world.replace(drum.first, &drum.at(time));
            self.writes.extend(moved.into_iter().flatten());
        }
        pass_words(&self.world.step())
    }

    /// What has changed since the last time.
    pub fn writes(&mut self) -> Vec<u32> {
        write_words(std::mem::take(&mut self.writes))
    }

    /// Steps so far.
    #[wasm_bindgen(getter)]
    pub fn steps(&self) -> usize {
        self.world.steps()
    }

    /// Length of a step in seconds.
    #[wasm_bindgen(getter)]
    pub fn pace(&self) -> f32 {
        self.world.rules().step
    }

    /// Numbers of the buffers with the bodies, with their shapes, and with what a step found.
    pub fn results(&self) -> Vec<usize> {
        self.world.results().to_vec()
    }

    /// Reads what the card found in the step number `steps`: contacts, colors, contacts that wait
    /// for a color, and the deepest overlap in meters.
    pub fn learn(&mut self, found: &[u32], steps: usize) -> Vec<f64> {
        let found = self.world.learn(found, steps);
        let counts = [found.contacts, found.colors, found.waiting].map(f64::from);
        [counts.as_slice(), &[f64::from(found.depth)]].concat()
    }

    /// Mean speed of the bodies, and how many of them are below the floor, or nowhere at all.
    pub fn motion(&self, bodies: &[f32]) -> Vec<f64> {
        let (mut sum, mut lost) = (0.0, 0);
        let bodies = &bodies.as_chunks::<16>().0[self.scene.big..];
        for body in bodies {
            let speed = body[8].hypot(body[9]).hypot(body[10]);
            if speed < 1000.0 && body[1] > -0.05 {
                sum += f64::from(speed);
            } else {
                lost += 1;
            }
        }
        let rest = bodies.len() - lost;
        vec![sum / rest.max(1) as f64, lost as f64]
    }

    /// How many small bodies there are.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.scene.bodies.len() - self.scene.big
    }

    /// Color of each body, as a number.
    pub fn kinds(&self) -> Vec<u32> {
        self.scene.kinds.clone()
    }

    /// Ranges of bodies with one shape: 1 for balls or 0 for boxes, the first one, and how many.
    pub fn parts(&self) -> Vec<u32> {
        self.scene.parts.concat()
    }

    /// Where to look from: the middle, half of the width and of the height, two angles, how far the
    /// shadows go, and where the picture may cut the walls.
    pub fn view(&self) -> Vec<f32> {
        self.scene.view.to_vec()
    }

    /// Place, half sides and quaternion of the small boxes, for a picture without a card.
    pub fn boxes(&self) -> Vec<f32> {
        let mut all = Vec::new();
        for body in &self.scene.bodies[self.scene.big..] {
            if let CollisionShape::Box { half_extents } = body.shape {
                all.extend(body.x.iter().chain(&half_extents).chain(&body.q));
            }
        }
        all
    }
}
