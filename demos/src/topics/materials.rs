//! Bindings of `algorithms::rendering::path_tracing` for the page about materials.

use algorithms::rendering::path_tracing::{
    Base, Camera, Collected, Film, MEASURED, Material, Medium, Object, Ray, Scene, Settings, Shape,
    Step, fresnel, furnace, gallery, sample_scene, trace,
};
use algorithms::rendering::vector::{Vec3, vec3};
use algorithms::statistic::Pcg32;
use wasm_bindgen::prelude::*;

/// Chance ends all paths before this.
const SETTINGS: Settings = Settings {
    bounces: 1000,
    ask_lamps: true,
};
/// Numbers per pixel that go from one thread to another.
const PARTS: usize = 5;

fn check_size(width: u32, height: u32) -> Result<(usize, usize), String> {
    let good = 1..=1024;
    if good.contains(&width) && good.contains(&height) {
        Ok((width as usize, height as usize))
    } else {
        Err(format!(
            "a side must have 1 to 1024 pixels, got {width} × {height}"
        ))
    }
}

/// The names of the measured materials, in the order of the table.
#[wasm_bindgen(js_name = measuredMaterials)]
#[must_use]
pub fn measured_materials() -> Vec<String> {
    MEASURED.iter().map(|real| real.name.to_owned()).collect()
}

/// A material by its name on the page. Lengths inside of it are in millimeters.
fn material(name: &str, roughness: f64, index: f64) -> Result<Material, String> {
    if !(0.0..=1.0).contains(&roughness) || !(1.0..=4.0).contains(&index) {
        return Err(format!(
            "no surface with roughness {roughness} and index {index}"
        ));
    }
    if let Some(real) = MEASURED.iter().find(|real| real.name == name) {
        return Ok(Material::Dielectric {
            index: real.index,
            roughness,
            inside: real.medium,
        });
    }
    let filled = |inside| Material::Dielectric {
        index,
        roughness,
        inside,
    };
    Ok(match name {
        "mirror" => Material::Mirror(vec3(0.97, 0.96, 0.92)),
        "gold" => Material::RoughMetal {
            color: vec3(1.0, 0.77, 0.34),
            roughness,
        },
        "copper" => Material::RoughMetal {
            color: vec3(0.95, 0.64, 0.54),
            roughness,
        },
        "glass" => filled(Medium::CLEAR),
        "green-glass" => filled(Medium::tinted(vec3(0.058, 0.009, 0.04))),
        "wax" => filled(Medium {
            scattering: vec3(1.2, 1.0, 0.8),
            absorption: vec3(0.002, 0.008, 0.035),
        }),
        "pottery" => Material::Coated {
            base: Base::Paint(vec3(0.05, 0.22, 0.62)),
            index,
            roughness,
        },
        "car-paint" => Material::Coated {
            base: Base::Metal {
                color: vec3(0.78, 0.06, 0.09),
                roughness: 0.55,
            },
            index,
            roughness,
        },
        "thin-glass" => Material::ThinGlass(index),
        "bubble" => Material::Film {
            index,
            thickness: [620.0, 160.0],
        },
        "paper" => Material::Diffuse(vec3(0.8, 0.8, 0.78)),
        _ => return Err(format!("no material “{name}”")),
    })
}

/// One of the threads that work on a picture. Each one needs its own seed.
#[wasm_bindgen]
pub struct MaterialStudio {
    scene: Scene,
    camera: Camera,
    film: Film,
    size: usize,
    next: usize,
}

#[wasm_bindgen]
impl MaterialStudio {
    /// `what` is `gallery`, `furnace`, or the name of a material for a large ball and a block of
    /// it. The ball has a radius of `millimeters`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        what: &str,
        roughness: f64,
        index: f64,
        millimeters: f64,
        width: u32,
        height: u32,
        seed: u32,
    ) -> Result<Self, String> {
        let (width, height) = check_size(width, height)?;
        if !(0.01..=10_000.0).contains(&millimeters) {
            return Err(format!("no ball with a radius of {millimeters} mm"));
        }
        let (scene, camera) = match what {
            "gallery" => {
                let (scene, camera, _) = gallery();
                (scene, camera)
            }
            "furnace" => furnace(),
            name => sample_scene(material(name, roughness, index)?, millimeters),
        };
        let size = width * height;
        Ok(Self {
            scene,
            camera,
            film: Film::new(width, height, u64::from(seed)),
            size,
            // Each thread starts at another place, so the first picture appears sooner.
            next: ((f64::from(seed) * 0.618_034).fract() * size as f64) as usize,
        })
    }

    /// Sends this many more paths, pixel after pixel.
    pub fn add(&mut self, count: u32) {
        for _ in 0..count {
            self.film
                .sample(self.next, &self.scene, &self.camera, SETTINGS, |_| ());
            self.next = (self.next + 1) % self.size;
        }
    }

    /// What all pixels have collected so far, for [`MaterialPicture::update`].
    #[must_use]
    pub fn collected(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(PARTS * self.size);
        for index in 0..self.size {
            let Collected {
                light,
                squares,
                paths,
            } = self.film.collected(index);
            out.extend([light.x, light.y, light.z, squares, f64::from(paths)].map(|v| v as f32));
        }
        out
    }
}

/// The picture that all threads make together.
#[wasm_bindgen]
pub struct MaterialPicture {
    width: usize,
    height: usize,
    /// What each thread has collected.
    parts: Vec<Vec<f32>>,
    film: Film,
}

#[wasm_bindgen]
impl MaterialPicture {
    /// An empty picture for the light of several threads.
    #[wasm_bindgen(constructor)]
    pub fn new(width: u32, height: u32, threads: u32) -> Result<Self, String> {
        let (width, height) = check_size(width, height)?;
        Ok(Self {
            width,
            height,
            parts: vec![Vec::new(); threads.min(64) as usize],
            film: Film::new(width, height, 0),
        })
    }

    /// Takes everything that one thread has collected since its start.
    pub fn update(&mut self, thread: u32, collected: Vec<f32>) -> Result<(), String> {
        if collected.len() != PARTS * self.width * self.height {
            return Err(format!(
                "{} numbers do not fit to the picture",
                collected.len()
            ));
        }
        let part = self.parts.get_mut(thread as usize);
        *part.ok_or_else(|| format!("no thread {thread}"))? = collected;
        Ok(())
    }

    /// Adds up what all threads have collected. Call this after the last [`Self::update`].
    pub fn combine(&mut self) {
        self.film = Film::new(self.width, self.height, 0);
        for part in &self.parts {
            for (index, &[r, g, b, squares, paths]) in part.as_chunks().0.iter().enumerate() {
                let more = Collected {
                    light: vec3(f64::from(r), f64::from(g), f64::from(b)),
                    squares: f64::from(squares),
                    paths: paths as u32,
                };
                self.film.add(index, more);
            }
        }
    }

    /// Red, green and blue of each pixel, row by row from the top.
    #[must_use]
    pub fn pixels(&self) -> Vec<u8> {
        let pixels = 0..self.width * self.height;
        pixels.flat_map(|i| self.film.color(i).to_srgb()).collect()
    }

    /// The number of paths that every pixel has at least.
    #[must_use]
    pub fn paths(&self) -> u32 {
        let pixels = 0..self.width * self.height;
        pixels
            .map(|i| self.film.collected(i).paths)
            .min()
            .unwrap_or(0)
    }

    /// The noise, as a part of the average brightness. It needs two paths per pixel.
    #[must_use]
    pub fn noise(&self) -> f64 {
        self.film.noise(0..self.width * self.height)
    }

    /// The darkest and the brightest pixel, where the average is 1.
    #[must_use]
    pub fn range(&self) -> Vec<f64> {
        let values = (0..self.width * self.height).map(|i| self.film.color(i).brightness());
        let (mut low, mut high, mut sum) = (f64::INFINITY, 0.0_f64, 0.0);
        for v in values {
            (low, high, sum) = (low.min(v), high.max(v), sum + v);
        }
        let mean = sum / (self.width * self.height) as f64;
        vec![low / mean, high / mean]
    }
}

/// The names of the balls in the gallery, from left to right and from the front to the back.
#[wasm_bindgen(js_name = galleryNames)]
#[must_use]
pub fn gallery_names() -> Vec<String> {
    gallery().2.into_iter().map(|ball| ball.name).collect()
}

/// Where the balls are in a picture: x, y and the radius, all divided by the height of the picture.
#[wasm_bindgen(js_name = galleryPlaces)]
#[must_use]
pub fn gallery_places(aspect: f64) -> Vec<f64> {
    let (_, camera, balls) = gallery();
    let mut out = Vec::new();
    for ball in balls {
        let [x, y] = camera.place_of(ball.center);
        let [_, top] = camera.place_of(ball.center + vec3(0.0, ball.radius, 0.0));
        out.extend([0.5 * (aspect + x), 0.5 * (1.0 - y), 0.5 * (top - y)]);
    }
    out
}

/// Half of the width and of the height of the plate in the side view, in millimeters.
const PLATE: [f64; 2] = [20.0, 8.0];

/// Where a path has ended.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// Reflected by the surface, without having been inside.
    Reflected,
    /// Out again on the side of the lamp, after a way inside.
    Back,
    /// Out on another side.
    Through,
    /// The light is gone.
    Swallowed,
}

/// Many paths of light through a plate, seen from the side.
#[wasm_bindgen]
pub struct MaterialPaths {
    /// For each path: how it ends, the number of points, and then x and y of the points.
    lines: Vec<f32>,
    /// The part of the light for each way to end.
    shares: [f64; 4],
    /// Points where the light has changed its direction inside, per path.
    turns: f64,
    /// The angle between the light and the normal of the side that it meets first.
    angle: Option<f64>,
}

#[wasm_bindgen]
impl MaterialPaths {
    /// Sends `count` paths along a `line` and keeps what the first `shown` of them do.
    ///
    /// `line` has x and y of the lamp and of the point it aims at, in millimeters. The plate has
    /// its middle at (0, 0). `color` is 0, 1 or 2 for red, green or blue light.
    #[wasm_bindgen(constructor)]
    pub fn new(
        name: &str,
        roughness: f64,
        index: f64,
        color: usize,
        line: &[f64],
        count: u32,
        shown: u32,
    ) -> Result<Self, String> {
        let &[x, y, tx, ty] = line else {
            return Err(format!("expected 4 numbers, got {}", line.len()));
        };
        let way = vec3(tx - x, ty - y, 0.0);
        if way.length() < 1e-6 || color > 2 {
            return Err("the light needs a direction and a color".to_owned());
        }
        let plate = Shape::Block {
            center: Vec3::ZERO,
            // So deep that the light never gets out toward the viewer.
            half: vec3(PLATE[0], PLATE[1], 1e5),
        };
        let stuff = one_color(material(name, roughness, index)?, color);
        let scene = Scene::new(vec![Object::new(plate, stuff)], Vec3::ONE);
        let ray = Ray {
            origin: vec3(x, y, 0.0),
            direction: way.unit(),
        };
        let first_side = scene
            .hit(&ray)
            .map(|(t, object)| object.shape.normal(ray.origin + ray.direction * t));
        let mut out = Self {
            lines: Vec::new(),
            shares: [0.0; 4],
            turns: 0.0,
            angle: first_side.map(|side| (-side.dot(ray.direction)).acos().to_degrees()),
        };
        let mut random = Pcg32::new(7);
        for i in 0..count {
            out.follow(&scene, ray, first_side, i < shown, &mut random);
        }
        let all = f64::from(count.max(1));
        out.shares = out.shares.map(|share| share / all);
        out.shares[End::Swallowed as usize] = 1.0 - out.shares.iter().sum::<f64>();
        out.turns /= all;
        Ok(out)
    }

    fn follow(
        &mut self,
        scene: &Scene,
        ray: Ray,
        first_side: Option<Vec3>,
        shown: bool,
        random: &mut Pcg32,
    ) {
        let mut points = vec![ray.origin];
        let (mut hits, mut end) = (0, End::Swallowed);
        let mut turns = 0;
        let light = trace(scene, ray, SETTINGS, random, |step| match step {
            Step::Hit { to, .. } => {
                hits += 1;
                points.push(to);
            }
            Step::Scattered { to, .. } => {
                turns += 1;
                points.push(to);
            }
            Step::Miss { ray, .. } => {
                points.push(ray.origin + ray.direction * 100.0);
                let same_side = first_side.is_none_or(|side| ray.direction.dot(side) > 0.0);
                end = match (same_side, hits) {
                    (true, 0..=1) => End::Reflected,
                    (true, _) => End::Back,
                    (false, _) => End::Through,
                };
            }
            Step::Asked { .. } => {}
        });
        self.turns += f64::from(turns);
        if end != End::Swallowed {
            self.shares[end as usize] += light.x;
        }
        if shown {
            self.lines.push(end as u8 as f32);
            self.lines.push(points.len() as f32);
            self.lines
                .extend(points.iter().flat_map(|p| [p.x as f32, p.y as f32]));
        }
    }

    /// For each path: 0 for reflected, 1 for back out, 2 for through or 3 for swallowed, the number
    /// of points, and then x and y of the points.
    #[must_use]
    pub fn lines(&self) -> Vec<f32> {
        self.lines.clone()
    }

    /// The parts of the light that are reflected, come back, go through and are swallowed.
    #[must_use]
    pub fn shares(&self) -> Vec<f64> {
        self.shares.to_vec()
    }

    /// The angle in degrees at which the light meets the plate, or nothing if it misses.
    #[must_use]
    pub fn angle(&self) -> Option<f64> {
        self.angle
    }

    /// How often the light changes its direction inside, as an average over all paths.
    #[must_use]
    pub fn turns(&self) -> f64 {
        self.turns
    }
}

/// The material for light of one color only: all three numbers become the one of that color.
fn one_color(material: Material, color: usize) -> Material {
    let only = |v: Vec3| Vec3::ONE * <[f64; 3]>::from(v)[color];
    match material {
        Material::Mirror(v) => Material::Mirror(only(v)),
        Material::Diffuse(v) => Material::Diffuse(only(v)),
        Material::RoughMetal { color, roughness } => Material::RoughMetal {
            color: only(color),
            roughness,
        },
        Material::Dielectric {
            index,
            roughness,
            inside,
        } => Material::Dielectric {
            index,
            roughness,
            inside: Medium {
                scattering: only(inside.scattering),
                absorption: only(inside.absorption),
            },
        },
        other => other,
    }
}

/// Half of the width and of the height of the plate, in millimeters.
#[wasm_bindgen(js_name = plateSize)]
#[must_use]
pub fn plate_size() -> Vec<f64> {
    PLATE.to_vec()
}

/// The average way until light scatters and until it is swallowed, in millimeters, for one color.
/// Both are infinite in clear glass, and the list is empty for things that light cannot get into.
#[wasm_bindgen(js_name = freePaths)]
pub fn free_paths(name: &str, color: usize) -> Result<Vec<f64>, String> {
    let Some(inside) = material(name, 0.0, 1.5)?.inside() else {
        return Ok(Vec::new());
    };
    let of = |v: Vec3| <[f64; 3]>::from(v).get(color).map(|events| 1.0 / events);
    Ok([of(inside.scattering), of(inside.absorption)]
        .into_iter()
        .flatten()
        .collect())
}

/// The index of refraction of a measured material, or nothing if the page can choose it.
#[wasm_bindgen(js_name = measuredIndex)]
#[must_use]
pub fn measured_index(name: &str) -> Option<f64> {
    MEASURED
        .iter()
        .find(|real| real.name == name)
        .map(|real| real.index)
}

/// What a smooth surface does with light that comes at `degrees` from outside: the part that it
/// reflects, the angle inside, and the angle inside beyond which no light gets out again.
#[wasm_bindgen(js_name = smoothSurface)]
#[must_use]
pub fn smooth_surface(degrees: f64, index: f64) -> Vec<f64> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let inside = (sin / index).asin().to_degrees();
    let limit = (1.0 / index).asin().to_degrees();
    vec![fresnel(cos, 1.0 / index), inside, limit]
}
