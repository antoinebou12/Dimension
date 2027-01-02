//! Fire on a wooded mountain, and strips of wood to compare its speed.

use super::check;
use algorithms::images::erosion::mountain;
use algorithms::images::noise::{NoiseKind, Recipe, noise};
use algorithms::simulation::wildfire::{Camera, Forest, Tree};
use wasm_bindgen::prelude::*;

/// Meters between two trees.
const CELL: f32 = 5.0;

/// A mountain with trees, seen from a camera.
#[wasm_bindgen]
pub struct WildfireLab {
    forest: Forest,
    camera: Camera,
    size: [usize; 2],
}

fn layers(seed: u32) -> Recipe {
    Recipe {
        kind: NoiseKind::Layers,
        seed,
        layers: 5,
        gain: 0.45,
        warp: 0.0,
    }
}

#[wasm_bindgen]
impl WildfireLab {
    /// A mountain of `height` meters with `size` trees along each side. The picture has `width` and
    /// `rows` pixels.
    #[wasm_bindgen(constructor)]
    pub fn new(
        size: usize,
        height: f32,
        moisture: f32,
        seed: u32,
        width: usize,
        rows: usize,
    ) -> Result<WildfireLab, String> {
        check("the number of trees", size as f64, 8.0..=400.0)?;
        check("the width of the picture", width as f64, 8.0..=2000.0)?;
        check("the height of the picture", rows as f64, 8.0..=2000.0)?;
        let heights = mountain(size, &layers(seed));
        let most = heights.iter().fold(1e-9_f64, |m, h| m.max(*h));
        let ground: Vec<_> = heights.iter().map(|h| (h / most) as f32 * height).collect();
        let woods = layers(seed.wrapping_add(1));
        let tall = |i: usize| {
            let [x, y] = [i % size, i / size].map(|k| 7.0 * k as f64 / size as f64);
            let thick = noise(&woods, x, y) as f32;
            // No trees near the top, and none in some clearings.
            let high = ground[i] / height > 0.86 - 0.12 * thick;
            let spread = (i * 7907 % 101) as f32 / 101.0;
            if high || thick < 0.33 {
                0.0
            } else {
                7.0 + 11.0 * thick + 6.0 * spread
            }
        };
        let camera = Camera {
            turn: 0.0,
            tilt: 0.5,
            away: 900.0,
        };
        Ok(Self {
            forest: Forest::new(size, CELL, ground.clone(), moisture.max(0.0), tall),
            camera,
            size: [width, rows],
        })
    }

    /// Where the camera is: its turn and tilt in radians, and its distance in meters.
    #[wasm_bindgen(js_name = setCamera)]
    pub fn set_camera(&mut self, turn: f32, tilt: f32, away: f32) {
        self.camera = Camera {
            turn,
            tilt: tilt.clamp(0.05, 0.9),
            away: away.max(50.0),
        };
    }

    /// The wind in meters per second to the right and to the front of the map, and how many sparks
    /// fly.
    #[wasm_bindgen(js_name = setWeather)]
    pub fn set_weather(&mut self, right: f32, front: f32, sparks: f32) {
        self.forest.wind = [right, front];
        self.forest.sparks = sparks.max(0.0);
    }

    /// Sets trees on fire.
    pub fn light(&mut self, x: f32, z: f32, radius: f32) {
        self.forest.light([x, z], radius);
    }

    /// Cuts trees down.
    pub fn clear(&mut self, x: f32, z: f32, radius: f32) {
        self.forest.clear([x, z], radius);
    }

    /// Pours water on trees, in kilograms for a square meter.
    pub fn pour(&mut self, x: f32, z: f32, radius: f32, amount: f32) {
        self.forest.pour([x, z], radius, amount);
    }

    /// Lets the fire live for some seconds.
    pub fn step(&mut self, time: f32) {
        self.forest.step(time);
    }

    /// Moves the smoke for some seconds.
    pub fn drift(&mut self, time: f32) {
        self.forest.drift(time);
    }

    /// Trees that burn, hectares that burned, watts of the flames, and hectares of wood at first.
    pub fn numbers(&self) -> Vec<f32> {
        let forest = &self.forest;
        let wood = forest.trees().iter().filter(|tree| tree.full > 0.0).count();
        vec![
            forest.fires().len() as f32,
            forest.burnt() / 1e4,
            forest.power(),
            wood as f32 * CELL * CELL / 1e4,
        ]
    }

    /// Red, green, blue and opacity of each pixel, from the top row on.
    pub fn picture(&self, time: f32) -> Vec<u8> {
        let [width, rows] = self.size;
        self.forest.picture(self.camera, width, rows, time)
    }

    /// One pixel per tree, with increasing z down the map.
    pub fn map(&self) -> Vec<u8> {
        let mut pixels = Vec::with_capacity(self.forest.trees().len() * 4);
        for (tree, height) in self.forest.trees().iter().zip(self.forest.ground()) {
            let shade = (height * 0.28).clamp(0.0, 85.0) as u8;
            let color = if tree.burns() {
                [255, 70 + (165.0 * tree.fuel / tree.full) as u8, 18]
            } else if tree.full == 0.0 {
                [85 + shade, 78 + shade, 68 + shade]
            } else if tree.fuel == 0.0 {
                [39, 32, 33]
            } else if tree.water > tree.full {
                [42, 120, 169]
            } else {
                [26 + shade, 65 + shade + tree.tall as u8, 48 + shade / 2]
            };
            pixels.extend_from_slice(&[color[0], color[1], color[2], 255]);
        }
        pixels
    }

    /// Place on the map below a pixel, or nothing for the sky.
    pub fn pick(&self, x: f32, y: f32) -> Vec<f32> {
        let [width, rows] = self.size;
        let place = self.forest.pick(self.camera, width, rows, [x, y]);
        place.map_or(Vec::new(), |place| place.to_vec())
    }
}

/// A strip of wood on even land, lit at its left end.
#[wasm_bindgen]
pub struct FireStripLab {
    forest: Forest,
}

#[wasm_bindgen]
impl FireStripLab {
    /// The wind comes from the left, and the ground rises to the right.
    #[wasm_bindgen(constructor)]
    pub fn new(
        columns: usize,
        rows: usize,
        wind: f32,
        degrees: f32,
        moisture: f32,
    ) -> Result<FireStripLab, String> {
        check("the number of columns", columns as f64, 8.0..=1000.0)?;
        check("the number of rows", rows as f64, 1.0..=1000.0)?;
        check("the slope in degrees", f64::from(degrees), -60.0..=60.0)?;
        let rise = degrees.to_radians().tan() * CELL;
        let ground = (0..columns * rows).map(|i| (i % columns) as f32 * rise);
        let tall = |i: usize| 12.0 + (i * 7907 % 101) as f32 / 16.0;
        let mut forest = Forest::new(columns, CELL, ground.collect(), moisture.max(0.0), tall);
        forest.wind = [wind, 0.0];
        forest.sparks = 0.0;
        for row in 0..rows {
            forest.light([12.5, (row as f32 + 0.5) * CELL], 12.6);
        }
        Ok(Self { forest })
    }

    /// Lets some seconds pass.
    pub fn step(&mut self, time: f32) {
        self.forest.step(time);
    }

    /// Whether something still burns.
    pub fn burns(&self) -> bool {
        !self.forest.fires().is_empty()
    }

    /// How far the fire has come, in meters.
    pub fn front(&self) -> f32 {
        let [columns, _] = self.forest.size();
        let trees = self.forest.trees().iter().enumerate();
        let burnt = trees.filter(|(_, tree)| tree.warm >= 1.0);
        burnt.map(|(i, _)| i % columns + 1).max().unwrap_or(0) as f32 * CELL
    }

    /// For each tree: from 0 to 1 while it gets warm, from 2 to 3 while it burns down, and 4 after.
    pub fn states(&self) -> Vec<f32> {
        let state = |tree: &Tree| match (tree.warm >= 1.0, tree.fuel > 0.0) {
            (true, true) => 3.0 - tree.fuel / tree.full,
            (true, false) => 4.0,
            _ => tree.warm,
        };
        self.forest.trees().iter().map(state).collect()
    }
}

/// Meters per second of a long front, for wind from behind and a slope ahead.
#[wasm_bindgen(js_name = wildfireSpeed)]
pub fn wildfire_speed(wind: f32, degrees: f32, moisture: f32) -> f32 {
    Forest::speed(wind.max(0.0), degrees.clamp(-60.0, 60.0), moisture.max(0.0))
}
