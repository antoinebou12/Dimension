//! A tank of water on a cart, in one of the scenes.

use super::{GpuPlan, pass_words, write_words};
use algorithms::statistic::Pcg32;
use physics::gpu::{Block, GpuFluid, GpuTank, TankMotion, Write};
use std::f32::consts::{PI, TAU};
use wasm_bindgen::prelude::*;

/// A wall that goes back and forth: how far, and in how many seconds.
#[derive(Clone, Copy)]
struct Beat {
    far: f32,
    seconds: f32,
}

/// The tank follows the hand of the user like a heavy cart.
#[derive(Default)]
struct Cart {
    place: f32,
    speed: f32,
    /// Seconds for which somebody still shakes it.
    shaking: f32,
}

impl Cart {
    /// Speed that it gains per second on the way to `goal`.
    fn step(&mut self, goal: f32, time: f32) -> f32 {
        let goal = if self.shaking > 0.0 {
            1.3 * (5.2 * self.shaking).sin()
        } else {
            goal
        };
        self.shaking = (self.shaking - time).max(0.0);
        let pull = (9.0 * (goal - self.place) - 6.0 * self.speed).clamp(-9.0, 9.0);
        self.speed += pull * time;
        self.place += self.speed * time;
        pull
    }
}

/// A scene for `physics::gpu::GpuFluid`.
#[wasm_bindgen]
pub struct GpuWater {
    world: GpuFluid,
    beat: Option<Beat>,
    cart: Cart,
    motion: TankMotion,
    writes: Vec<Write>,
}

/// The tank of a scene and its beat.
fn scene(name: &str, count: usize) -> Option<(GpuTank, Option<Beat>)> {
    let tank = |size, blocks: &[Block]| GpuTank::new(size, blocks.to_vec(), count);
    let dam = tank([16.0, 8.0, 8.0], &[[[0.0; 3], [5.4, 5.6, 8.0]]]);
    Some(match name {
        "dam" => (dam, None),
        "pillar" => {
            let pillar = Some([10.2, 4.0, 1.0]);
            (GpuTank { pillar, ..dam }, None)
        }
        "waves" => {
            let beat = Beat {
                far: 0.75,
                seconds: 2.5,
            };
            (
                tank([20.0, 6.0, 6.4], &[[[0.0; 3], [20.0, 2.4, 6.4]]]),
                Some(beat),
            )
        }
        "splash" => {
            let pool = [[0.0; 3], [11.0, 1.4, 11.0]];
            let cube = [[3.6, 3.4, 3.6], [7.4, 7.2, 7.4]];
            let tank = tank([11.0, 8.5, 11.0], &[pool, cube]);
            (GpuTank { deep: 4.0, ..tank }, None)
        }
        "drop" => {
            let tank = tank([4.0, 5.0, 2.0], &[[[0.5, 3.0, 0.5], [1.5, 4.0, 1.5]]]);
            let pillar = Some([2.5, 1.0, 0.5]);
            (GpuTank { pillar, ..tank }, None)
        }
        _ => return None,
    })
}

#[wasm_bindgen]
impl GpuWater {
    /// `dam`, `pillar`, `waves` or `splash` with about so many particles, or `drop` for a small
    /// cube that falls next to a pillar.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, count: usize) -> Result<Self, String> {
        if !(1..=1_000_000).contains(&count) {
            return Err(format!("not a number of particles: {count}"));
        }
        let (tank, beat) = scene(name, count).ok_or_else(|| format!("no scene {name}"))?;
        let mut random = Pcg32::new(5);
        Ok(Self {
            world: GpuFluid::new(tank, || random.unit_f32()),
            beat,
            cart: Cart::default(),
            motion: TankMotion::default(),
            writes: Vec::new(),
        })
    }

    /// What to create on the card. It can be taken once.
    pub fn plan(&mut self) -> GpuPlan {
        GpuPlan(self.world.take_plan())
    }

    /// Shakes the tank for a while.
    pub fn shake(&mut self) {
        self.cart.shaking = 2.4;
    }

    /// The passes of the next step, in which the tank wants to go to `goal`. The page has to send
    /// the [`writes`](Self::writes) before.
    pub fn step(&mut self, goal: f32) -> Vec<u32> {
        let time = self.world.tank().step;
        self.motion.pull[0] = self.cart.step(goal, time);
        if let Some(Beat { far, seconds }) = self.beat {
            let (sin, cos) = (TAU * self.world.steps() as f32 * time / seconds).sin_cos();
            self.motion.wall = 0.5 * far * (1.0 - cos);
            self.motion.wall_speed = PI * far * sin / seconds;
        }
        let (tank, passes) = self.world.step(self.motion);
        self.writes.push(tank);
        pass_words(&passes)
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
        self.world.tank().step
    }

    /// Numbers of the two buffers with the particles, the current one first.
    pub fn drops(&self) -> Vec<usize> {
        self.world.drops().to_vec()
    }

    /// Mean speed in m/s, density compared with calm water, mean height, and how many particles are
    /// outside of the tank, or nowhere at all.
    pub fn measure(&self, drops: &[f32]) -> Vec<f64> {
        let tank = self.world.tank();
        let slack = 0.5 * tank.cell;
        let (mut sums, mut lost) = ([0.0; 3], 0);
        let drops = drops.as_chunks::<20>().0;
        for drop in drops {
            let speed = tank.cell * drop[4].hypot(drop[5]).hypot(drop[6]);
            let place = tank.place([drop[0], drop[1], drop[2]]);
            let inside = place
                .iter()
                .zip(tank.size)
                .all(|(&x, side)| x > -slack && x < side + slack);
            if !(inside && speed < 1000.0) {
                lost += 1;
                continue;
            }
            let own = [speed, drop[3] / GpuTank::FULL, place[1]];
            for (sum, x) in sums.iter_mut().zip(own) {
                *sum += f64::from(x);
            }
        }
        let rest = (drops.len() - lost).max(1) as f64;
        sums.into_iter()
            .map(|sum| sum / rest)
            .chain([lost as f64])
            .collect()
    }

    /// Number of particles.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.world.count()
    }

    /// Nodes of the grid.
    #[wasm_bindgen(getter)]
    pub fn nodes(&self) -> usize {
        self.world.tank().nodes().iter().product()
    }

    /// Parts of a step.
    #[wasm_bindgen(getter)]
    pub fn substeps(&self) -> u32 {
        self.world.tank().substeps()
    }

    /// Side of a cell in meters.
    #[wasm_bindgen(getter)]
    pub fn cell(&self) -> f32 {
        self.world.tank().cell
    }

    /// Particles in a cell of calm water.
    #[wasm_bindgen(getter)]
    pub fn full(&self) -> f32 {
        GpuTank::FULL
    }

    /// The place on the card where the lower corner of the tank is, in meters.
    #[wasm_bindgen(getter)]
    pub fn corner(&self) -> f32 {
        -self.world.tank().place([0.0; 3])[0]
    }

    /// Where the cart is.
    #[wasm_bindgen(getter)]
    pub fn cart(&self) -> f32 {
        self.cart.place
    }

    /// Where the left wall is, if it moves.
    #[wasm_bindgen(getter)]
    pub fn wall(&self) -> Option<f32> {
        self.beat.map(|_| self.motion.wall)
    }

    /// Inner sides of the tank.
    pub fn size(&self) -> Vec<f32> {
        self.world.tank().size.to_vec()
    }

    /// `x`, `z` and radius of the pillar, or nothing.
    pub fn pillar(&self) -> Option<Vec<f32>> {
        self.world.tank().pillar.map(|pillar| pillar.to_vec())
    }

    /// Lower and upper corner of the first block of water.
    pub fn block(&self) -> Vec<f32> {
        self.world.tank().blocks[0].concat()
    }
}
