//! Bindings of `algorithms::images::blue_noise` for the page about blue noise.

use algorithms::images::blue_noise::{self as blue, Darts, Dither};
use algorithms::images::picture::{brightness, lighthouse};
use algorithms::more_statistic::random::Pcg32;
use wasm_bindgen::prelude::*;

/// Points that fill a square one by one.
#[wasm_bindgen]
pub struct BlueDarts {
    darts: Darts,
    tries: Vec<blue::Try>,
    from: Option<usize>,
    thrown: usize,
}

#[wasm_bindgen]
impl BlueDarts {
    #[wasm_bindgen(constructor)]
    pub fn new(distance: f64, seed: u32) -> Self {
        Self {
            darts: Darts::new(distance.clamp(0.01, 0.5), seed.into()),
            tries: Vec::new(),
            from: None,
            thrown: 1,
        }
    }

    /// Goes on with some active points. Returns whether there was one.
    pub fn step(&mut self, times: usize) -> bool {
        for _ in 0..times {
            self.tries.clear();
            self.from = self.darts.step(&mut self.tries);
            self.thrown += self.tries.len();
            if self.from.is_none() {
                return false;
            }
        }
        true
    }

    /// x and y of all points, from 0 to 1.
    pub fn points(&self) -> Vec<f64> {
        self.darts.points().concat()
    }

    /// The points that may still have room next to them.
    pub fn active(&self) -> Vec<u32> {
        self.darts.active().to_vec()
    }

    /// The point that the last tries were around, or −1.
    pub fn from(&self) -> i32 {
        self.from.map_or(-1, |from| from as i32)
    }

    /// x, y and 1 for a free place or 0, for each try of the last step.
    pub fn tries(&self) -> Vec<f64> {
        let tries = self.tries.iter();
        tries
            .flat_map(|t| [t.place[0], t.place[1], f64::from(u8::from(t.free))])
            .collect()
    }

    /// How many places were tried so far.
    #[wasm_bindgen(getter)]
    pub fn thrown(&self) -> usize {
        self.thrown
    }
}

/// About a thousand points: `blue`, `chance`, or `jitter` for one random place in each square of a
/// grid.
#[wasm_bindgen(js_name = bluePoints)]
pub fn blue_points(kind: &str, seed: u32) -> Result<Vec<f64>, String> {
    let mut random = Pcg32::new(seed.into());
    const SIDE: usize = 32;
    let points: Vec<[f64; 2]> = match kind {
        "chance" => (0..SIDE * SIDE)
            .map(|_| [random.unit(), random.unit()])
            .collect(),
        "jitter" => (0..SIDE * SIDE)
            .map(|i| [i % SIDE, i / SIDE].map(|c| (c as f64 + random.unit()) / SIDE as f64))
            .collect(),
        "blue" => Darts::new(0.0246, seed.into()).fill(),
        _ => return Err(format!("no points are called {kind}")),
    };
    Ok(points.concat())
}

/// The waves in a set of points as `side` × `side` numbers, see `blue_noise::waves`.
#[wasm_bindgen(js_name = blueWaves)]
pub fn blue_waves(points: &[f64], side: usize) -> Vec<f64> {
    blue::waves(points.as_chunks::<2>().0, side.clamp(2, 256))
}

/// The mean of the waves over all directions.
#[wasm_bindgen(js_name = blueRings)]
pub fn blue_rings(waves: &[f64], side: usize) -> Result<Vec<f64>, String> {
    if waves.len() != side * side {
        return Err("the numbers are not a square".into());
    }
    Ok(blue::rings(waves, side))
}

/// A picture with many shades and ways to draw it with two colors.
#[wasm_bindgen]
pub struct BlueDither {
    brightness: Vec<f32>,
    width: usize,
    tile: Vec<u16>,
    white: Vec<bool>,
}

#[wasm_bindgen]
impl BlueDither {
    /// `picture` is `lighthouse` or `ramp`. The tile with the limits has 64 × 64 pixels.
    #[wasm_bindgen(constructor)]
    pub fn new(picture: &str, width: usize, height: usize) -> Result<Self, String> {
        if !(8..=1000).contains(&width) || !(8..=1000).contains(&height) {
            return Err("the size must be from 8 to 1000".into());
        }
        let shades = match picture {
            "lighthouse" => {
                let bytes = brightness(&lighthouse(width, height));
                bytes.iter().map(|b| b / 255.0).collect()
            }
            "ramp" => (0..width * height)
                .map(|i| (i % width) as f32 / (width - 1) as f32)
                .collect(),
            _ => return Err(format!("no picture is called {picture}")),
        };
        Ok(Self {
            brightness: shades,
            width,
            tile: blue::mask(64, 1),
            white: Vec::new(),
        })
    }

    /// The picture with all its shades, from 0 to 255.
    pub fn shades(&self) -> Vec<u8> {
        self.brightness.iter().map(|b| (255.0 * b) as u8).collect()
    }

    /// The limits of the tile, from 0 to 255.
    pub fn tile(&self) -> Vec<u8> {
        let count = self.tile.len();
        let byte = |&rank: &u16| (usize::from(rank) * 256 / count) as u8;
        self.tile.iter().map(byte).collect()
    }

    /// The picture with 0 for black and 1 for white. `how` is `half`, `chance`, `grid`, `blue` or
    /// `handing`.
    pub fn dither(&mut self, how: &str) -> Result<Vec<u8>, String> {
        let how = match how {
            "half" => Dither::Half,
            "chance" => Dither::Chance,
            "grid" => Dither::Grid,
            "blue" => Dither::Blue,
            "handing" => Dither::Handing,
            _ => return Err(format!("no way is called {how}")),
        };
        self.white = blue::dither(&self.brightness, self.width, how, &self.tile);
        Ok(self.white.iter().map(|&w| w.into()).collect())
    }

    /// How far the last picture is off, seen as blocks of `block` × `block` pixels, from 0 to 1.
    pub fn error(&self, block: usize) -> f64 {
        if self.white.is_empty() {
            return f64::NAN;
        }
        blue::blurred_error(&self.brightness, &self.white, self.width, block.clamp(1, 8))
    }
}
