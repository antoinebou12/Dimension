//! Bindings of the ways to find light: multiple importance sampling and photon mapping.

use algorithms::rendering::light_methods::{Method, Painting};
use algorithms::rendering::path_tracing::mis::{FlatPoint, Heuristic, Search};
use algorithms::rendering::path_tracing::{
    Camera, Material, Scene, Shape, caustics, cornell_box, hidden_lamp, plates,
};
use algorithms::rendering::photon_mapping::{PhotonMap, shoot};
use algorithms::rendering::vector::{Vec3, vec3};
use algorithms::statistic::Pcg32;
use wasm_bindgen::prelude::*;

/// The same number for every visitor and every test.
const SEED: u64 = 1;
/// Blue for light that a ray to the lamp has found, and orange for a ray along the reflection.
const FINDERS: [Vec3; 2] = [vec3(0.98, 0.35, 0.03), vec3(0.02, 0.2, 0.95)];

fn scene_of(name: &str, options: &[f64]) -> Result<(Scene, Camera), String> {
    match (name, options) {
        ("plates", &[roughness, size]) => Ok(plates(roughness, size)),
        ("caustics", &[turn]) => Ok(caustics(turn)),
        ("room", []) => Ok(cornell_box()),
        ("hidden", []) => Ok(hidden_lamp()),
        _ => Err(format!("no scene {name} with {options:?}")),
    }
}

fn search_of(name: &str) -> Result<Search, String> {
    match name {
        "surface" => Ok(Search::Surface),
        "lamp" => Ok(Search::Lamp),
        "balance" => Ok(Search::Both(Heuristic::Balance)),
        "power" => Ok(Search::Both(Heuristic::Power)),
        _ => Err(format!("no way to look for light is called {name}")),
    }
}

/// A picture that grows, for a thread of its own.
#[wasm_bindgen]
pub struct LightPainter {
    painting: Painting,
    pixels: usize,
}

#[wasm_bindgen]
impl LightPainter {
    /// `method` is `surface`, `lamp`, `balance` or `power` for paths, or `photons` or `progressive`
    /// with the number of photons and the radius in `numbers`.
    ///
    /// Paths with the number 1 only look for light straight from a lamp, and all of them send two
    /// rays per pixel in each round.
    #[wasm_bindgen(constructor)]
    pub fn new(
        scene: &str,
        options: &[f64],
        method: &str,
        numbers: &[f64],
        width: usize,
        height: usize,
    ) -> Result<Self, String> {
        let method = match (method, numbers) {
            ("photons" | "progressive", &[count, radius]) if radius > 0.0 => Method::Photons {
                count: count as u32,
                radius,
                progressive: method == "progressive",
            },
            (_, []) => Method::paths(search_of(method)?),
            (_, &[1.0]) => Method::Paths {
                search: search_of(method)?,
                bounces: 1,
                paths: if matches!(method, "surface" | "lamp") {
                    2
                } else {
                    1
                },
            },
            _ => return Err(format!("no method {method} with {numbers:?}")),
        };
        if !(1..=1024).contains(&width) || !(1..=1024).contains(&height) {
            return Err(format!("no picture with {width} × {height} pixels"));
        }
        Ok(Self {
            painting: Painting::new(scene_of(scene, options)?, [width, height], method, SEED),
            pixels: width * height,
        })
    }

    /// Works on this many more pixels.
    pub fn paint(&mut self, count: usize) {
        self.painting.paint(count);
    }

    /// Rounds that are complete.
    pub fn rounds(&self) -> u32 {
        self.painting.rounds()
    }

    /// Red, green and blue of each pixel, row by row from the top. `finders` shows who has found
    /// the light instead: orange for rays along the reflection, and blue for rays to the lamp.
    pub fn picture(&self, finders: bool) -> Vec<u8> {
        let color = |index| {
            if !finders {
                return self.painting.color(index);
            }
            let [surface, lamp] = self.painting.finders(index);
            let all = surface + lamp;
            if all <= 0.0 {
                return Vec3::ONE * 0.012;
            }
            let share = lamp / all;
            let hue = FINDERS[0] * (1.0 - share) + FINDERS[1] * share;
            hue * (0.03 + 1.3 * all.min(1.0).powf(0.6))
        };
        (0..self.pixels)
            .flat_map(|index| color(index).to_srgb())
            .collect()
    }

    /// The noise as a part of the brightness, the radius of the circle, and the number of photons
    /// in the map.
    pub fn numbers(&self) -> Vec<f64> {
        let map = self.painting.map();
        vec![
            self.painting.noise(),
            map.map_or(0.0, PhotonMap::radius),
            map.map_or(0.0, |map| map.photons().len() as f64),
        ]
    }

    /// Looks at the photon map at a place of the picture, where the lower and the upper edge are at
    /// y = −1 and 1.
    ///
    /// First the light from the photons, then the circle as 48 points in the picture, and then the
    /// photons in it: their place in the picture, their place in the circle with a radius of 1, and
    /// how much each one counts. Nothing if there is no map or no matte surface.
    pub fn circle(&self, x: f64, y: f64) -> Vec<f32> {
        let (scene, camera) = self.painting.stage();
        let ray = camera.ray(x, y);
        let (Some(map), Some((distance, object))) = (self.painting.map(), scene.hit(&ray)) else {
            return Vec::new();
        };
        if !matches!(object.material, Material::Diffuse(color) if color != Vec3::ZERO) {
            return Vec::new();
        }
        let place = ray.origin + ray.direction * distance;
        let normal = object.shape.normal(place);
        let (a, b) = normal.frame();
        let radius = map.radius();
        let mut out = vec![map.light_at(place, normal).brightness() as f32];
        for i in 0..48 {
            let (sin, cos) = (f64::from(i) / 48.0 * std::f64::consts::TAU).sin_cos();
            let edge = place + (a * cos + b * sin) * radius;
            out.extend(camera.place_of(edge).map(|v| v as f32));
        }
        map.near(place, |photon, square| {
            let way = (photon.place - place) * (1.0 / radius);
            let [px, py] = camera.place_of(photon.place);
            let weight = 1.0 - square / (radius * radius);
            out.extend([px, py, way.dot(a), way.dot(b), weight].map(|v| v as f32));
        });
        out
    }
}

/// One point of rough metal in a flat world, and a lamp above it.
#[wasm_bindgen]
pub struct MetalPoint(FlatPoint);

const SEARCHES: [&str; 4] = ["surface", "lamp", "balance", "power"];

#[wasm_bindgen]
impl MetalPoint {
    /// Angles are in radians, from the normal of the metal towards +x.
    #[wasm_bindgen(constructor)]
    pub fn new(view: f64, roughness: f64, x: f64, y: f64, radius: f64) -> Result<Self, String> {
        let numbers = [view, roughness, x, y, radius];
        if numbers.iter().any(|v| !v.is_finite()) || radius <= 0.0 {
            return Err(format!("no such point: {numbers:?}"));
        }
        Ok(Self(FlatPoint {
            view,
            roughness,
            lamp: [x, y],
            radius,
        }))
    }

    /// The angle, the way (1 for the lamp), the weight and the light of random rays.
    pub fn rays(&self, search: &str, pairs: u32, seed: u32) -> Result<Vec<f64>, String> {
        let mut random = Pcg32::new(u64::from(seed));
        let rays = self.0.rays(search_of(search)?, pairs, &mut random);
        Ok(rays
            .iter()
            .flat_map(|ray| {
                [
                    ray.angle,
                    f64::from(u8::from(ray.to_lamp)),
                    ray.weight,
                    ray.light,
                ]
            })
            .collect())
    }

    /// For `count` angles from −90° to 90°: the chance of a ray along the reflection, the chance of
    /// a ray to the lamp, and the weight of the first one.
    pub fn chances(&self, count: u32, search: &str) -> Result<Vec<f64>, String> {
        let search = search_of(search)?;
        let angle =
            |i: u32| (f64::from(i) / f64::from(count.max(2) - 1) - 0.5) * std::f64::consts::PI;
        Ok((0..count)
            .map(angle)
            .flat_map(|angle| {
                let (surface, lamp) = (
                    self.0.chance_by_surface(angle),
                    self.0.chance_by_lamp(angle),
                );
                let weight = match search {
                    Search::Both(heuristic) => heuristic.weight(surface, lamp),
                    Search::Surface => 1.0,
                    Search::Lamp => 0.0,
                };
                [surface, lamp, weight]
            })
            .collect())
    }

    /// The noise of one pair of rays as a part of the light, for all four ways to look: along the
    /// reflection, to the lamp, and both with the two heuristics.
    pub fn noise(&self) -> Vec<f64> {
        let of = |name| {
            search_of(name).map_or(f64::NAN, |search| {
                let [light, noise] = self.0.light_and_noise(search);
                noise / light
            })
        };
        SEARCHES.map(of).to_vec()
    }

    /// The exact light.
    pub fn light(&self) -> f64 {
        self.0.light_and_noise(Search::Lamp)[0]
    }
}

fn numbers_of(v: Vec3) -> [f32; 3] {
    <[f64; 3]>::from(v).map(|v| v as f32)
}

/// Photons on their way through the scene with the glass ball and the ring.
#[wasm_bindgen]
pub struct PhotonFlights {
    scene: Scene,
    random: Pcg32,
}

#[wasm_bindgen]
impl PhotonFlights {
    #[wasm_bindgen(constructor)]
    pub fn new(turn: f64) -> Self {
        Self {
            scene: caustics(turn).0,
            random: Pcg32::new(SEED),
        }
    }

    /// Sends photons from the lamp. For each straight piece of their ways, 12 numbers: the photon,
    /// the start, the end, what is there (0 paint, 1 metal, 2 glass, 3 nothing), 1 if the photon is
    /// stored there, and its color.
    pub fn shoot(&mut self, count: u32) -> Vec<f32> {
        let mut out = Vec::new();
        shoot(
            &self.scene,
            count.min(100_000),
            &mut self.random,
            |flight| {
                let kind = match flight.material {
                    None => 3.0,
                    Some(Material::Mirror(_) | Material::RoughMetal { .. }) => 1.0,
                    Some(Material::Glass(_)) => 2.0,
                    Some(_) => 0.0,
                };
                out.push(flight.photon as f32);
                out.extend(numbers_of(flight.from));
                out.extend(numbers_of(flight.to));
                out.extend([kind, f32::from(u8::from(flight.stored))]);
                out.extend(numbers_of(flight.light * (1.0 / flight.light.largest())));
            },
        );
        out
    }

    /// The lamp, the glass ball and the ring: center and radius each, and half of the height of the
    /// ring at the end.
    pub fn things(&self) -> Vec<f32> {
        let mut out = Vec::new();
        let lamp = self.scene.lamps().iter().map(|lamp| lamp.shape);
        let glass = self.scene.objects().iter().filter_map(|object| {
            matches!(object.material, Material::Glass(_)).then_some(object.shape)
        });
        for ball in lamp.chain(glass) {
            let (center, radius) = ball.surrounding_ball();
            out.extend(numbers_of(center));
            out.push(radius as f32);
        }
        for object in self.scene.objects() {
            if let Shape::Tube {
                center,
                radius,
                half,
            } = object.shape
            {
                out.extend(numbers_of(center));
                out.extend([radius as f32, half as f32]);
            }
        }
        out
    }
}
