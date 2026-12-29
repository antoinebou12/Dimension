//! Bindings for the offline advanced materials path-tracing studio.

use algorithms::rendering::path_tracing::{Camera, Film, Scene, Settings, single_material_scene};
use wasm_bindgen::prelude::*;

/// Progressive path tracer showcasing rough metals, dielectrics, and random-walk subsurface scattering.
#[wasm_bindgen]
pub struct MaterialStudio {
    scene: Scene,
    camera: Camera,
    film: Film,
    side: usize,
    settings: Settings,
    paths: usize,
    pixels: Vec<u8>,
}

#[wasm_bindgen]
impl MaterialStudio {
    /// Creates a new studio render for `preset` and material parameters.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(
        side: u32,
        preset: &str,
        roughness: f64,
        ior: f64,
        mean_free_path: f64,
        bounces: u32,
    ) -> Self {
        let side = (side as usize).clamp(32, 320);
        let (scene, camera) = single_material_scene(preset, roughness, ior, mean_free_path);
        Self {
            scene,
            camera,
            film: Film::new(side, side, 7),
            side,
            settings: Settings {
                bounces: bounces.clamp(2, 16),
                ask_lamps: true,
            },
            paths: 0,
            pixels: vec![0; side * side * 3],
        }
    }

    /// Traces `count` additional ray paths across pixels in scan order.
    pub fn add(&mut self, count: u32) {
        let total = self.side * self.side;
        for _ in 0..count {
            let idx = self.paths % total;
            self.film
                .sample(idx, &self.scene, &self.camera, self.settings, |_| ());
            let srgb = self.film.color(idx).to_srgb();
            self.pixels[idx * 3..][..3].copy_from_slice(&srgb);
            self.paths += 1;
        }
    }

    /// Completed samples per pixel across the whole image.
    #[must_use]
    pub fn passes(&self) -> u32 {
        (self.paths / (self.side * self.side)) as u32
    }

    /// Packed RGB8 pixels, row by row from the top.
    #[must_use]
    pub fn pixels(&self) -> Vec<u8> {
        self.pixels.clone()
    }
}
