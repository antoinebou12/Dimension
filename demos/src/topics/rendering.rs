//! Bindings of `algorithms::rendering` for its pages.

use algorithms::rendering::line;
use algorithms::rendering::microfacet::{Profile, Surface, width_of};
use algorithms::rendering::path_tracing::{
    Camera, Film, Material, Scene, Settings, Shape, Step, cornell_box,
};
use algorithms::rendering::rasterizer::{Canvas, Corner, STEPS_PER_PIXEL, Samples, Triangle, mix};
use algorithms::rendering::vector::{Vec3, vec3};
use algorithms::statistic::Pcg32;
use wasm_bindgen::prelude::*;

/// The same number for every visitor and every test.
const SEED: u64 = 1;

fn check_side(side: u32) -> Result<usize, String> {
    if (1..=1024).contains(&side) {
        Ok(side as usize)
    } else {
        Err(format!("a side must have 1 to 1024 pixels, got {side}"))
    }
}

/// A square picture of a room that gets better with every call of `add`.
#[wasm_bindgen]
pub struct PathTracer {
    scene: Scene,
    camera: Camera,
    film: Film,
    side: usize,
    /// How to look for light in the left and in the right half.
    settings: [Settings; 2],
    paths: usize,
    pixels: Vec<u8>,
}

#[wasm_bindgen]
impl PathTracer {
    /// Each half of the picture can ask the lamp or only trust in chance.
    #[wasm_bindgen(constructor)]
    pub fn new(side: u32, bounces: u32, left_asks: bool, right_asks: bool) -> Result<Self, String> {
        let side = check_side(side)?;
        let (scene, camera) = cornell_box();
        Ok(Self {
            scene,
            camera,
            film: Film::new(side, side, SEED),
            side,
            settings: [left_asks, right_asks].map(|ask_lamps| Settings { bounces, ask_lamps }),
            paths: 0,
            pixels: vec![0; 3 * side * side],
        })
    }

    fn settings_at(&self, index: usize) -> Settings {
        self.settings[2 * (index % self.side) / self.side]
    }

    /// Sends this many more paths, one per pixel and pixel after pixel.
    pub fn add(&mut self, count: u32) {
        for _ in 0..count {
            let index = self.paths % (self.side * self.side);
            let settings = self.settings_at(index);
            self.film
                .sample(index, &self.scene, &self.camera, settings, |_| ());
            self.pixels[3 * index..][..3].copy_from_slice(&self.film.color(index).to_srgb());
            self.paths += 1;
        }
    }

    /// Number of paths per pixel that all pixels have.
    pub fn passes(&self) -> u32 {
        (self.paths / (self.side * self.side)) as u32
    }

    /// Red, green and blue of each pixel, row by row from the top.
    pub fn pixels(&self) -> Vec<u8> {
        self.pixels.clone()
    }

    /// The noise of the left half, of the right half and of all pixels, as a part of the average
    /// brightness.
    pub fn noise(&self) -> Vec<f64> {
        let pixels = 0..self.side * self.side;
        let half = |k| {
            let here = pixels
                .clone()
                .filter(move |i| 2 * (i % self.side) / self.side == k);
            self.film.noise(here)
        };
        vec![half(0), half(1), self.film.noise(pixels.clone())]
    }

    /// The first paths of a pixel, exactly as in the picture.
    ///
    /// For each path: red, green, blue, the number of steps, and then 8 numbers for each step. They
    /// are the kind, the start, the end, and the brightness that the pixel gets. The kind tells
    /// where the step ends: 0 on a rough surface, 1 on a mirror, 2 on glass, 3 on the lamp, 4 on
    /// the lamp that was asked, and 5 outside of the room.
    #[wasm_bindgen(js_name = pathsOf)]
    pub fn paths_of(&self, x: u32, y: u32, skip: u32, count: u32) -> Result<Vec<f32>, String> {
        let (x, y) = (x as usize, y as usize);
        if x >= self.side || y >= self.side {
            return Err(format!("no pixel ({x}, {y})"));
        }
        let index = y * self.side + x;
        let mut film = Film::new(self.side, self.side, SEED);
        let mut out = Vec::new();
        for path in 0..skip + count {
            let mut steps = Vec::new();
            let settings = self.settings_at(index);
            let light = film.sample(index, &self.scene, &self.camera, settings, |step| {
                let (kind, from, to, light) = match step {
                    Step::Hit {
                        from,
                        to,
                        material,
                        light,
                    } => {
                        let kind = match material {
                            Material::Diffuse(Vec3::ZERO) => 3.0,
                            Material::Mirror(_) | Material::RoughMetal { .. } => 1.0,
                            Material::Glass(_) | Material::Dielectric { .. } => 2.0,
                            _ => 0.0,
                        };
                        (kind, from, to, light)
                    }
                    Step::Scattered { from, to } => (2.0, from, to, Vec3::ZERO),
                    Step::Asked { from, lamp, light } => (4.0, from, lamp, light),
                    Step::Miss { ray, light } => {
                        (5.0, ray.origin, ray.origin + ray.direction, light)
                    }
                };
                let numbers = [from.x, from.y, from.z, to.x, to.y, to.z, light.brightness()];
                steps.push(kind);
                steps.extend(numbers.map(|v| v as f32));
            });
            if path >= skip {
                out.extend([light.x, light.y, light.z, steps.len() as f64 / 8.0].map(|v| v as f32));
                out.append(&mut steps);
            }
        }
        Ok(out)
    }

    /// The flat pieces of the room: 4 corners and a color each, so 15 numbers. A lamp is white.
    pub fn walls(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for object in self.scene.objects() {
            if let Some(corners) = object.shape.corners() {
                let color = match object.material {
                    Material::Diffuse(color) if object.emission == Vec3::ZERO => color,
                    _ => Vec3::ONE,
                };
                for v in corners.into_iter().chain([color]) {
                    out.extend(<[f64; 3]>::from(v).map(|c| c as f32));
                }
            }
        }
        out
    }

    /// The balls of the room: center, radius, and 1 for glass or 0 for a mirror.
    pub fn balls(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for object in self.scene.objects() {
            if let Shape::Sphere { center, radius } = object.shape {
                let glass = f64::from(u8::from(matches!(object.material, Material::Glass(_))));
                out.extend([center.x, center.y, center.z, radius, glass].map(|v| v as f32));
            }
        }
        out
    }
}

fn samples(count: u32) -> Result<Samples, String> {
    match count {
        1 => Ok(Samples::One),
        4 => Ok(Samples::Four),
        8 => Ok(Samples::Eight),
        _ => Err(format!(
            "a pixel can have 1, 4 or 8 sample points, not {count}"
        )),
    }
}

/// The points in a pixel that decide about its color, from 0 to 1. Two numbers each.
#[wasm_bindgen(js_name = samplePoints)]
pub fn sample_points(count: u32) -> Result<Vec<f32>, String> {
    let points = samples(count)?.points().iter().flatten();
    Ok(points.map(|&v| 0.5 + v as f32 / 16.0).collect())
}

/// What a triangle does with each pixel. `corners` has x and y of the three corners in pixels.
///
/// Five numbers for each pixel: the three edge functions at its center in square pixels, 1 if the
/// center belongs to the triangle, and the part of its sample points inside. Empty if the triangle
/// has no area.
#[wasm_bindgen(js_name = rasterTriangle)]
pub fn raster_triangle(
    corners: &[f32],
    width: u32,
    height: u32,
    sample_count: u32,
) -> Result<Vec<f32>, String> {
    let (width, height) = (check_side(width)?, check_side(height)?);
    let points = samples(sample_count)?.points();
    let &[ax, ay, bx, by, cx, cy] = corners else {
        return Err(format!("expected 6 numbers, got {}", corners.len()));
    };
    let Some(triangle) = Triangle::new([[ax, ay], [bx, by], [cx, cy]]) else {
        return Ok(Vec::new());
    };
    let square = (STEPS_PER_PIXEL * STEPS_PER_PIXEL) as f32;
    let mut out = Vec::with_capacity(5 * width * height);
    for y in 0..height {
        for x in 0..width {
            let at = |[dx, dy]: [i64; 2]| {
                let place = |v: usize, d: i64| (16 * v as i64 + 8 + d) * (STEPS_PER_PIXEL / 16);
                triangle.edge_values(place(x, dx), place(y, dy))
            };
            let center = at([0, 0]);
            let inside = points.iter().filter(|&&p| triangle.owns(at(p))).count();
            out.extend(center.map(|v| v as f32 / square));
            out.push(f32::from(u8::from(triangle.owns(center))));
            out.push(inside as f32 / points.len() as f32);
        }
    }
    Ok(out)
}

/// The pixels of Bresenham's line: x, y and the error before the next step.
#[wasm_bindgen(js_name = linePixels)]
pub fn line_pixels(x0: i32, y0: i32, x1: i32, y1: i32) -> Result<Vec<i32>, String> {
    if [x0, y0, x1, y1].iter().any(|v| v.abs() > 4096) {
        return Err("the line is too long".to_owned());
    }
    let mut out = Vec::new();
    line::draw_line([x0, y0], [x1, y1], |x, y, error| {
        out.extend([x, y, error as i32]);
    });
    Ok(out)
}

/// A turning cube on a floor, all with a checkerboard texture.
#[wasm_bindgen]
pub struct RasterScene {
    canvas: Canvas,
    width: usize,
    height: usize,
}

/// A flat piece with four corners, and how many fields its checkerboard has.
struct Tile {
    corners: [Vec3; 4],
    fields: f32,
    colors: [[f32; 3]; 2],
}

#[wasm_bindgen]
impl RasterScene {
    /// An empty picture. `sample_count` is 1, 4 or 8.
    #[wasm_bindgen(constructor)]
    pub fn new(width: u32, height: u32, sample_count: u32) -> Result<Self, String> {
        let (width, height) = (check_side(width)?, check_side(height)?);
        let canvas = Canvas::new(width, height, samples(sample_count)?, [0.0; 3]);
        Ok(Self {
            canvas,
            width,
            height,
        })
    }

    /// Draws the scene. Without `perspective`, the texture is mixed in the picture instead of on
    /// the surface.
    pub fn draw(&mut self, angle: f64, perspective: bool) {
        self.canvas.clear([0.86, 0.9, 0.95]);
        for tile in tiles(angle) {
            let corners = tile.corners.map(|p| self.project(p, perspective));
            let (u, v) = ([0.0, 1.0, 1.0, 0.0], [0.0, 0.0, 1.0, 1.0]);
            for t in [[0, 1, 2], [0, 2, 3]] {
                self.canvas.draw(t.map(|i| corners[i]), |weights| {
                    let field = |c: [f32; 4]| (mix(weights, t.map(|i| c[i])) * tile.fields) as i32;
                    tile.colors[((field(u) + field(v)) % 2) as usize]
                });
            }
        }
    }

    /// The camera looks down a little, and the middle of the scene is 5.2 away.
    fn project(&self, p: Vec3, perspective: bool) -> Corner {
        const NEAR: f64 = 1.0;
        let (sin, cos) = 0.42_f64.sin_cos();
        let (up, away) = (cos * p.y - sin * p.z, 5.2 - sin * p.y - cos * p.z);
        let scale = 1.45 * self.height as f64 / away;
        Corner {
            x: (0.5 * self.width as f64 + p.x * scale) as f32,
            y: (0.5 * self.height as f64 - up * scale) as f32,
            depth: (1.0 - NEAR / away) as f32,
            w: if perspective { away as f32 } else { 1.0 },
        }
    }

    /// Red, green and blue of each pixel from 0 to 255.
    pub fn pixels(&self) -> Vec<u8> {
        (0..self.width * self.height)
            .flat_map(|i| self.canvas.color(i % self.width, i / self.width))
            .map(|v| (255.0 * v + 0.5) as u8)
            .collect()
    }

    /// The z-buffer: 0 at the front plane, 1 far away, and infinity where nothing is.
    pub fn depths(&self) -> Vec<f32> {
        (0..self.width * self.height)
            .map(|i| self.canvas.depth(i % self.width, i / self.width))
            .collect()
    }
}

/// The floor, and the six sides of a cube that is turned by an angle.
fn tiles(angle: f64) -> Vec<Tile> {
    let (sin, cos) = angle.sin_cos();
    let turn = |x: f64, y: f64, z: f64| vec3(cos * x + sin * z, y, cos * z - sin * x);
    let corner = |s: [f64; 3]| turn(0.85 * s[0], 0.85 * s[1] - 0.15, 0.85 * s[2]);
    let floor = [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]];
    let mut out = vec![Tile {
        corners: floor.map(|[x, z]| vec3(3.0 * x, -1.0, 3.0 * z)),
        fields: 8.0,
        colors: [[0.62, 0.66, 0.7], [0.8, 0.83, 0.86]],
    }];
    for (axis, light) in [(0, 0.75), (1, 1.0), (2, 0.88)] {
        for side in [-1.0, 1.0] {
            let corners = floor.map(|[a, b]| {
                let mut s = [0.0; 3];
                (s[axis], s[(axis + 1) % 3], s[(axis + 2) % 3]) = (side, a, b);
                corner(s)
            });
            out.push(Tile {
                corners,
                fields: 4.0,
                colors: [[0.05, 0.43, 0.99], [1.0, 1.0, 1.0]].map(|c| c.map(|v| v * light)),
            });
        }
    }
    out
}

fn surface(color: &[f64], roughness: f64, metalness: f64) -> Result<Surface, String> {
    let numbers = color.iter().chain([&roughness, &metalness]);
    if color.len() != 3 || !numbers.clone().all(|v| (0.0..=1.0).contains(v)) {
        let numbers: Vec<_> = numbers.collect();
        return Err(format!("all numbers must be from 0 to 1, got {numbers:?}"));
    }
    Ok(Surface {
        color: vec3(color[0], color[1], color[2]),
        roughness,
        metalness,
    })
}

/// A ball under a simple sky and one small lamp, to look at a material.
#[wasm_bindgen]
pub struct MaterialBall {
    side: usize,
    surface: Surface,
    lamp: Vec3,
    random: Pcg32,
    sums: Vec<Vec3>,
    pixels: Vec<u8>,
    paths: usize,
}

#[wasm_bindgen]
impl MaterialBall {
    /// `color` has three numbers from 0 to 1. The lamp stands at an angle to the right and upward.
    #[wasm_bindgen(constructor)]
    pub fn new(
        side: u32,
        color: &[f64],
        roughness: f64,
        metalness: f64,
        lamp_right: f64,
        lamp_up: f64,
    ) -> Result<Self, String> {
        let side = check_side(side)?;
        let ((sin, cos), (up, level)) = (lamp_right.sin_cos(), lamp_up.sin_cos());
        Ok(Self {
            side,
            surface: surface(color, roughness, metalness)?,
            lamp: vec3(sin * level, up, cos * level),
            random: Pcg32::new(SEED),
            sums: vec![Vec3::ZERO; side * side],
            pixels: vec![0; 3 * side * side],
            paths: 0,
        })
    }

    /// Adds this many more samples of the sky, pixel after pixel.
    pub fn add(&mut self, count: u32) {
        for _ in 0..count {
            let index = self.paths % (self.side * self.side);
            let samples = self.paths / (self.side * self.side) + 1;
            let light = self.sample(index);
            self.sums[index] += light;
            let mean = self.sums[index] * (1.0 / samples as f64);
            self.pixels[3 * index..][..3].copy_from_slice(&mean.to_srgb());
            self.paths += 1;
        }
    }

    fn sample(&mut self, index: usize) -> Vec3 {
        let place = |v: usize, random: f64| 2.3 * ((v as f64 + random) / self.side as f64 - 0.5);
        let x = place(index % self.side, self.random.unit());
        let y = -place(index / self.side, self.random.unit());
        let square = x * x + y * y;
        if square >= 1.0 {
            return sky(vec3(x, y, -2.0).unit()) * 0.6;
        }
        // The ball has the radius 1, and the eye is far away in front of it.
        let normal = vec3(x, y, (1.0 - square).sqrt());
        let (a, b) = normal.frame();
        let local = |v: Vec3| vec3(v.dot(a), v.dot(b), v.dot(normal));
        let view = local(vec3(0.0, 0.0, 1.0));
        let lamp = local(self.lamp);
        let direct = self.surface.reflect(view, lamp) * lamp.z.max(0.0) * 2.4;
        let world = |v: Vec3| a * v.x + b * v.y + normal * v.z;
        direct
            + self
                .surface
                .sample_sky(view, &mut self.random, |v| sky(world(v)))
    }

    /// Samples per pixel that all pixels have.
    pub fn passes(&self) -> u32 {
        (self.paths / (self.side * self.side)) as u32
    }

    /// Red, green and blue of each pixel, row by row from the top.
    pub fn pixels(&self) -> Vec<u8> {
        self.pixels.clone()
    }
}

/// Bright at the horizon, blue above, and a dark ground with a sharp line between both.
fn sky(direction: Vec3) -> Vec3 {
    let up = direction.y;
    if up < 0.0 {
        return vec3(0.16, 0.14, 0.12) * (1.0 + 1.5 * (1.0 + up).powi(6));
    }
    let high = up.sqrt();
    vec3(0.95, 0.93, 0.9) * (1.0 - high) + vec3(0.16, 0.36, 0.78) * high
}

/// How bright a rough metal looks from each direction of one plane, for light at an angle to the
/// normal. `count` angles from −90° to 90°.
#[wasm_bindgen(js_name = reflectionLobe)]
pub fn reflection_lobe(angle: f64, roughness: f64, count: u32) -> Result<Vec<f64>, String> {
    let metal = surface(&[1.0; 3], roughness, 1.0)?;
    let at = |angle: f64| vec3(angle.sin(), 0.0, angle.cos());
    let place = |i: u32| (f64::from(i) / f64::from(count.max(2) - 1) - 0.5) * std::f64::consts::PI;
    let brightness = |i| metal.reflect(at(place(i)), at(angle)).x;
    Ok((0..count).map(brightness).collect())
}

/// The part of the light that comes back from a white metal, for light at an angle to the normal.
#[wasm_bindgen(js_name = reflectedTotal)]
pub fn reflected_total(angle: f64, roughness: f64) -> Result<f64, String> {
    if !(-1.57..=1.57).contains(&angle) {
        return Err(format!("the light must come from above, not at {angle}"));
    }
    let metal = surface(&[1.0; 3], roughness, 1.0)?;
    Ok(metal
        .total_reflected(vec3(angle.sin(), 0.0, angle.cos()), 64)
        .x)
}

/// A cut through a rough surface that is 2 long.
#[wasm_bindgen]
pub struct RoughProfile(Profile);

#[wasm_bindgen]
impl RoughProfile {
    /// A chain of `mirrors` pieces with random slopes.
    #[wasm_bindgen(constructor)]
    pub fn new(roughness: f64, mirrors: u32) -> Result<Self, String> {
        if !(1..=10_000).contains(&mirrors) || !(0.0..=1.0).contains(&roughness) {
            return Err(format!("no surface with {mirrors} mirrors and {roughness}"));
        }
        let mut random = Pcg32::new(3);
        let width = width_of(roughness);
        Ok(Self(Profile::new(width, mirrors, 2.0, &mut random)))
    }

    /// x and height of each corner, from left to right.
    pub fn corners(&self) -> Vec<f64> {
        self.0.corners().iter().flatten().copied().collect()
    }

    /// The way of light that comes from an angle and aims at a place on the middle line. Points
    /// with x and height. The last point is outside, one unit after the last mirror.
    pub fn follow(&self, angle: f64, x: f64) -> Vec<f64> {
        let (sin, cos) = angle.sin_cos();
        let start = [x + 3.0 * sin, 3.0 * cos];
        let (mut points, out) = self.0.follow(start, [-sin, -cos], 100);
        let last = points[points.len() - 1];
        points.push([last[0] + out[0], last[1] + out[1]]);
        points.into_iter().flatten().collect()
    }
}
