//! Bindings of `algorithms::rendering::clouds` for the page about clouds.

use algorithms::rendering::clouds::{Cube, Ray, Weather, march};
use wasm_bindgen::prelude::*;

/// The cube of noise, and one ray through a slice of the clouds.
#[wasm_bindgen]
pub struct CloudNoise {
    cube: Cube,
}

#[wasm_bindgen]
impl CloudNoise {
    #[wasm_bindgen(constructor)]
    pub fn new(side: usize) -> Self {
        Self {
            cube: Cube::new(side.clamp(8, 128), 3),
        }
    }

    /// Four bytes for each place of the cube, x first.
    pub fn bytes(&self) -> Vec<u8> {
        self.cube.bytes()
    }

    /// The density from 0 to 1 in an upright plane that is `wide` heights of the layer wide, row by
    /// row from the top.
    pub fn slice(
        &self,
        width: usize,
        height: usize,
        wide: f64,
        cover: f64,
        detail: f64,
    ) -> Vec<f32> {
        let weather = Weather { cover, detail };
        let (width, height) = (width.clamp(1, 1024), height.clamp(1, 1024));
        let at = |i: usize| {
            let x = ((i % width) as f64 + 0.5) / width as f64 * wide;
            let y = 1.0 - ((i / width) as f64 + 0.5) / height as f64;
            weather.density(&self.cube, [x, y, 0.0]) as f32
        };
        (0..width * height).map(at).collect()
    }

    /// Walks along a ray in that plane. For each step: x, y, the density from 0 to 1, the part of the
    /// sunlight that arrives, the part of the light that is left, and the light that the step gives.
    ///
    /// `ray` has the start, the direction and the length, `thick` is the loss of light per height of
    /// the layer at full density, and `sun` is the angle of the sun above the horizon.
    #[allow(clippy::too_many_arguments)]
    pub fn walk(
        &self,
        ray: &[f64],
        steps: usize,
        sun: f64,
        sun_steps: usize,
        thick: f64,
        cover: f64,
        detail: f64,
    ) -> Result<Vec<f64>, String> {
        let &[x, y, along, up, length] = ray else {
            return Err("a ray has five numbers".to_owned());
        };
        let weather = Weather { cover, detail };
        let ray = Ray {
            from: [x, y, 0.0],
            way: [along, up, 0.0],
            length,
        };
        let density = |p| thick * weather.density(&self.cube, p);
        let sun = [sun.cos(), sun.sin(), 0.0];
        let walk = march(density, &ray, steps.min(256), sun, sun_steps.min(32), 0.14);
        let numbers = walk.iter().flat_map(|step| {
            let density = step.density / thick;
            [
                step.place[0],
                step.place[1],
                density,
                step.sun,
                step.left,
                step.gives,
            ]
        });
        Ok(numbers.collect())
    }
}
