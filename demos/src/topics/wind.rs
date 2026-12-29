//! Bindings of `algorithms::mechanics::wind`.

use algorithms::mechanics::rigid_body::length;
use algorithms::mechanics::wind::{
    self, BLOCK_SIDE, Block, Blocks, GRAVITY, PLATE, Wind, speed_for, tips_at,
};
use algorithms::simulation::cloth::Cloth;
use wasm_bindgen::prelude::*;

/// Seconds of one step.
const STEP: f64 = 1.0 / 240.0;

/// A block as it was at the start.
struct Start {
    size: [f64; 3],
    place: [f64; 3],
    mass: f64,
}

/// A piece of cloth on a pole and some blocks on the ground, in the wind.
#[wasm_bindgen]
pub struct WindLab {
    wind: Wind,
    cloth: Cloth,
    /// Where the cloth was at the start, and its inverse masses for 1 kg/m².
    first: (Vec<[f32; 3]>, Vec<f32>),
    pressures: Vec<f64>,
    blocks: Blocks,
    starts: Vec<Start>,
    left: f64,
    side: bool,
    /// A block farther away than this along X or Z comes back.
    border: [f64; 2],
}

#[wasm_bindgen]
impl WindLab {
    /// With `side`, everything moves in the plane of X and Y only: a ribbon on a pole and three blocks.
    /// Otherwise, it is a flag and more blocks.
    #[wasm_bindgen(constructor)]
    pub fn new(side: bool) -> Self {
        // A foam of 20 kg/m³, an empty box of cardboard, and a wood of 500 kg/m³.
        let foam = |x: f64, z: f64| ([0.2; 3], [x, 0.0, z], 0.16);
        let carton = |x: f64, z: f64| ([0.2, 0.5, 0.2], [x, 0.0, z], 0.4);
        let wood = |x: f64, z: f64| ([0.25; 3], [x, 0.0, z], 7.8);
        let (cloth, blocks, border) = if side {
            let mut ribbon = Cloth::sheet(3, 25, 0.05, 1.0);
            for (i, x) in ribbon.positions.iter_mut().enumerate() {
                *x = [
                    -1.9,
                    2.3 - 0.05 * (i / 3) as f32,
                    0.05 * (i % 3) as f32 - 0.05,
                ];
            }
            (0..3).for_each(|i| ribbon.pin(i));
            let blocks = vec![foam(-0.6, 0.0), carton(0.4, 0.0), wood(1.4, 0.0)];
            (ribbon, blocks, [2.5, 1e9])
        } else {
            let (columns, rows, spacing) = (25, 17, 0.0625);
            let mut flag = Cloth::sheet(columns, rows, spacing, 1.0);
            for (i, x) in flag.positions.iter_mut().enumerate() {
                let (row, column) = (i / columns, i % columns);
                *x = [
                    -1.5 + spacing * column as f32,
                    2.5 - spacing * row as f32,
                    0.0,
                ];
            }
            (0..rows).for_each(|row| flag.pin(row * columns));
            let blocks = vec![
                foam(-0.5, 1.0),
                foam(0.0, 1.45),
                foam(-0.2, -0.9),
                carton(0.6, 1.0),
                carton(0.45, -1.3),
                wood(1.2, -0.7),
            ];
            (flag, blocks, [2.6, 2.6])
        };
        let mut lab = Self {
            wind: if side {
                Wind::flat([0.0; 3])
            } else {
                Wind::new([0.0; 3])
            },
            first: (cloth.positions.clone(), cloth.inverse_masses.clone()),
            pressures: vec![0.0; cloth.triangles.len()],
            cloth,
            blocks: Blocks {
                blocks: Vec::new(),
                friction: 0.5,
            },
            starts: blocks
                .into_iter()
                .map(|(size, place, mass)| Start { size, place, mass })
                .collect(),
            left: 0.0,
            side,
            border,
        };
        lab.cloth.air = 0.0;
        lab.cloth.substeps = 4;
        lab.cloth.bend_compliance = 0.3;
        lab.set(6.0, 0.0, 0.2, 0.15);
        lab.reset();
        lab
    }

    /// Puts the cloth and all blocks back.
    pub fn reset(&mut self) {
        self.cloth.positions.clone_from(&self.first.0);
        self.cloth.velocities.fill([0.0; 3]);
        self.put_back();
    }

    /// Puts only the blocks back.
    #[wasm_bindgen(js_name = putBack)]
    pub fn put_back(&mut self) {
        let new = |s: &Start| Block::new(s.size, s.place, s.mass);
        self.blocks.blocks = self.starts.iter().map(new).collect();
    }

    /// Speed of the wind in m/s, the angle that it comes from in radians, how strong the gusts are as
    /// a share of the speed, and the weight of the cloth in kg/m².
    pub fn set(&mut self, speed: f64, angle: f64, gusts: f64, density: f64) {
        let finite = |x: f64| if x.is_finite() { x } else { 0.0 };
        let (sin, cos) = finite(angle).sin_cos();
        let speed = finite(speed).clamp(0.0, 60.0);
        self.wind.velocity = [speed * cos, 0.0, speed * sin];
        self.wind.gusts = finite(gusts).clamp(0.0, 1.0);
        let light = 1.0 / finite(density).clamp(0.02, 5.0) as f32;
        for (w, first) in self.cloth.inverse_masses.iter_mut().zip(&self.first.1) {
            *w = first * light;
        }
    }

    pub fn step(&mut self, seconds: f64) {
        if !seconds.is_finite() {
            return;
        }
        self.left += seconds.clamp(0.0, 0.05);
        while self.left >= STEP {
            self.left -= STEP;
            self.wind.advance(STEP);
            self.pressures = wind::blow(&mut self.cloth, &self.wind, PLATE, STEP);
            self.cloth.step(STEP as f32);
            self.blocks.step(&self.wind, STEP);
            if self.side {
                // The contacts are solved one after the other, which turns a block a tiny bit.
                for block in &mut self.blocks.blocks {
                    let body = &mut block.body;
                    (body.position[2], body.velocity[2]) = (0.0, 0.0);
                    (body.spin[0], body.spin[1]) = (0.0, 0.0);
                }
            }
        }
        let [x, z] = self.border;
        for (block, start) in self.blocks.blocks.iter_mut().zip(&self.starts) {
            let p = block.body.position;
            if p[0].abs() > x || p[2].abs() > z {
                *block = Block::new(start.size, start.place, start.mass);
            }
        }
    }

    /// The velocity of the air at some places, three numbers each.
    pub fn air(&self, places: &[f64]) -> Vec<f64> {
        let (places, _) = places.as_chunks::<3>();
        places.iter().flat_map(|p| self.wind.at(*p)).collect()
    }

    /// Places of the particles of the cloth.
    pub fn cloth(&self) -> Vec<f32> {
        self.cloth.positions.as_flattened().to_vec()
    }

    pub fn triangles(&self) -> Vec<u32> {
        self.cloth.triangles.as_flattened().to_vec()
    }

    /// The push of the wind on each particle in N/m², without its direction.
    pub fn pressures(&self) -> Vec<f32> {
        let mut sums = vec![(0.0_f32, 0.0_f32); self.cloth.positions.len()];
        for (t, p) in self.cloth.triangles.iter().zip(&self.pressures) {
            for i in t {
                let sum = &mut sums[*i as usize];
                *sum = (sum.0 + p.abs() as f32, sum.1 + 1.0);
            }
        }
        sums.into_iter().map(|(sum, n)| sum / n.max(1.0)).collect()
    }

    /// For each triangle of the cloth, its middle and the force on it in newtons.
    pub fn pushes(&self) -> Vec<f64> {
        let one = |(t, p): (&[u32; 3], &f64)| {
            let [a, b, c] = t.map(|i| self.cloth.positions[i as usize].map(f64::from));
            let (u, v) = (
                [0, 1, 2].map(|k| b[k] - a[k]),
                [0, 1, 2].map(|k| c[k] - a[k]),
            );
            let part = |i: usize, k: usize| 0.5 * p * (u[i] * v[k] - u[k] * v[i]);
            let middle = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0);
            let [x, y, z] = middle;
            [x, y, z, part(1, 2), part(2, 0), part(0, 1)]
        };
        let all = self.cloth.triangles.iter().zip(&self.pressures);
        all.flat_map(one).collect()
    }

    /// For each block: its middle, its turn as a quaternion (w, x, y, z), its half size, and the push
    /// of the wind in newtons.
    pub fn blocks(&self) -> Vec<f64> {
        let one = |b: &Block| {
            let mut out = b.body.position.to_vec();
            out.extend(b.body.orientation());
            out.extend(b.half);
            out.extend(b.force);
            out
        };
        self.blocks.blocks.iter().flat_map(one).collect()
    }

    /// For each block: its mass in kg, its front in m², its size in m, and the wind speeds at which it
    /// starts to slide and to tip over.
    #[wasm_bindgen(js_name = blockLimits)]
    pub fn block_limits(&self) -> Vec<f64> {
        let one = |s: &Start| {
            let front = s.size[1] * s.size[2];
            let rub = self.blocks.friction * s.mass * GRAVITY;
            let slides = speed_for(rub, front, 2.0 * BLOCK_SIDE.straight);
            let [x, y, z] = s.size;
            [s.mass, front, x, y, z, slides, tips_at(s.size, s.mass)]
        };
        self.starts.iter().flat_map(one).collect()
    }

    /// The push of a wind on an area of one of the blocks, in newtons, for its middle speed.
    #[wasm_bindgen(js_name = blockPush)]
    pub fn block_push(&self, front: f64, speed: f64) -> f64 {
        length(wind::push(
            [front, 0.0, 0.0],
            [speed, 0.0, 0.0],
            wind::Shape {
                straight: 2.0 * BLOCK_SIDE.straight,
                along: 0.0,
            },
            1.0,
            0.0,
        ))
    }
}
