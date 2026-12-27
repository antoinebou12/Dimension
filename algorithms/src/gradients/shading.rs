//! From the picture of a ball back to its light and its material.
//!
//! A renderer turns a scene into a picture. Here, the whole renderer runs on a [`Tape`], so the
//! difference between its picture and a given one has a slope for each number of the scene. Gradient
//! descent then changes the scene until both pictures match. Forward along the same tape, one pass
//! shows how a single number of the scene changes every pixel.
//!
//! The picture shows a ball from the front, without perspective, under one distant light. The
//! reflection is the one of [`microfacet`](crate::rendering::microfacet), written with tape
//! numbers.
//!
//! Sources:
//! - M. Loper and M. Black, "OpenDR: An Approximate Differentiable Renderer", 2014, for the idea.
//! - S. Zhao, W. Jakob and T.-M. Li, "Physics-Based Differentiable Rendering", course notes, 2020.
//! - B. Walter and others, "Microfacet Models for Refraction through Rough Surfaces", 2007, for the
//!   reflection.

use super::tape::{Tape, Var};
use crate::optimization::descent::Adam;
use crate::rendering::microfacet::Surface;
use crate::rendering::vector::vec3;
use std::f64::consts::PI;

/// What the surface is made of. The program knows this, and does not have to find it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    /// Sends light into all directions alike, as chalk does.
    Matte,
    /// The same below a clear coat. The coat reflects 4% in the color of the light.
    Plastic,
    /// Only reflects at the surface, in its own color.
    Metal,
}

/// The unknown numbers: two angles of the light, its strength in red, green and blue, the color of
/// the surface, and its roughness.
pub const UNKNOWNS: usize = 9;

/// Limits for each number, so that a step cannot leave what makes sense.
const LIMITS: [[f64; 2]; UNKNOWNS] = [
    [-2.9, 2.9],
    [-1.5, 1.5],
    [0.05, 12.0],
    [0.05, 12.0],
    [0.05, 12.0],
    [0.01, 1.0],
    [0.01, 1.0],
    [0.01, 1.0],
    [0.15, 1.0],
];

/// The direction in which a pixel sees the ball: `x`, `y` and `z` of its normal, or `None` beside
/// the ball. Pixels go row by row from the top.
#[must_use]
pub fn normals(side: usize) -> Vec<Option<[f64; 3]>> {
    let place = |i: usize| (2.0 * i as f64 + 1.0) / side as f64 - 1.0;
    let mut out = Vec::with_capacity(side * side);
    for row in 0..side {
        for column in 0..side {
            // A narrow border around the ball.
            let (x, y) = (1.04 * place(column), -1.04 * place(row));
            let rest = 1.0 - x * x - y * y;
            out.push((rest > 1e-3).then(|| [x, y, rest.sqrt()]));
        }
    }
    out
}

/// The direction to the light for an angle to the right and one up.
#[must_use]
pub fn direction(right: f64, up: f64) -> [f64; 3] {
    let (across, height) = (up.cos(), up.sin());
    [right.sin() * across, height, right.cos() * across]
}

/// Draws the ball with tape numbers. Each pixel of the ball has red, green and blue.
#[must_use]
pub fn draw<'t>(
    scene: &[Var<'t>; UNKNOWNS],
    material: Material,
    normals: &[[f64; 3]],
) -> Vec<[Var<'t>; 3]> {
    let tape = scene[0].tape();
    let [right, up, ..] = *scene;
    let (light, color, roughness) = (&scene[2..5], &scene[5..8], scene[8]);

    // What is the same for all pixels. The eye looks along (0, 0, 1).
    let across = up.cos();
    let to_light = [right.sin() * across, up.sin(), right.cos() * across];
    let both = (to_light[2] * 2.0 + 2.0).sqrt(); // Length of the light plus the eye.
    let width = roughness.square().square();
    let edge = (-both * 0.5 + 1.0).powi(5); // Schlick's rise at a flat angle.
    let base: [Var; 3] = std::array::from_fn(|c| match material {
        Material::Metal => color[c],
        _ => tape.input(0.04),
    });
    let mirror: [Var; 3] = std::array::from_fn(|c| base[c] + (-base[c] + 1.0) * edge);

    let black = tape.input(0.0);
    normals
        .iter()
        .map(|&[x, y, z]| {
            let lit = to_light[0] * x + to_light[1] * y + to_light[2] * z;
            if lit.value <= 1e-6 {
                return [black; 3];
            }
            let inner = match material {
                Material::Matte => Some(lit * (1.0 / PI)),
                Material::Metal => None,
                Material::Plastic => {
                    let passes = (-(-lit + 1.0).powi(5) + 1.0) * 0.96;
                    let seen = 0.96 * (1.0 - (1.0 - z).powi(5));
                    Some(lit * passes * (seen / PI))
                }
            };
            let shine = (material != Material::Matte).then(|| {
                let half = (lit + z) / both;
                let spread = half.square() * (width - 1.0) + 1.0;
                let mirrors = width / (spread.square() * PI);
                let tilt = (1.0 - z * z) / (z * z);
                let hidden_eye = (width * tilt + 1.0).sqrt();
                let hidden_light = (width * (lit.powi(-2) - 1.0) + 1.0).sqrt();
                let visible = (hidden_eye + hidden_light) * (2.0 * z);
                mirrors / visible
            });
            std::array::from_fn(|c| {
                let inner = inner.map(|part| color[c] * part);
                let shine = shine.map(|part| mirror[c] * part);
                let total = match (inner, shine) {
                    (Some(a), Some(b)) => a + b,
                    (Some(a), None) | (None, Some(a)) => a,
                    (None, None) => black,
                };
                total * light[c]
            })
        })
        .collect()
}

/// Draws the ball with plain numbers and the reflection of the page about microfacets.
///
/// # Examples
/// ```
/// use algorithms::gradients::shading::{Material, normals, picture};
///
/// let ball: Vec<_> = normals(32).into_iter().flatten().collect();
/// // White light from the right on a red ball.
/// let scene = [0.8, 0.3, 3.0, 3.0, 3.0, 0.8, 0.1, 0.1, 0.4];
/// let pixels = picture(&scene, Material::Matte, &ball);
/// assert!(pixels.iter().all(|[red, green, _]| red >= green));
/// ```
#[must_use]
pub fn picture(scene: &[f64; UNKNOWNS], material: Material, normals: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let [right, up, r, g, b, red, green, blue, roughness] = *scene;
    let [lx, ly, lz] = direction(right, up);
    let surface = Surface {
        color: vec3(red, green, blue),
        roughness,
        metalness: f64::from(u8::from(material == Material::Metal)),
    };
    let to_light = vec3(lx, ly, lz);
    let draw = |&[x, y, z]: &[f64; 3]| {
        let normal = vec3(x, y, z);
        let lit = normal.dot(to_light);
        if lit <= 1e-6 {
            return [0.0; 3];
        }
        let reflected = if material == Material::Matte {
            surface.color * (1.0 / PI)
        } else {
            // The reflection wants both directions seen from the surface.
            let (side, front) = normal.frame();
            let local =
                |v: crate::rendering::vector::Vec3| vec3(v.dot(side), v.dot(front), v.dot(normal));
            surface.reflect(local(vec3(0.0, 0.0, 1.0)), local(to_light))
        };
        let light = reflected * vec3(r, g, b) * lit;
        [light.x, light.y, light.z]
    };
    normals.iter().map(draw).collect()
}

/// Mean square of the difference between two pictures, on a tape.
#[must_use]
pub fn difference<'t>(picture: &[[Var<'t>; 3]], target: &[[f64; 3]]) -> Var<'t> {
    let pixels = picture.iter().flatten().zip(target.iter().flatten());
    let squares = pixels.map(|(pixel, goal)| (*pixel - *goal).square());
    let sum = squares.reduce(|a, b| a + b).expect("a picture has pixels");
    sum * (1.0 / (3 * target.len()) as f64)
}

/// Pixels that share one tape.
const PART: usize = 32;

/// Changes a scene until its picture looks like the target.
#[derive(Debug, Clone)]
pub struct SceneFit {
    /// The current guess, in the order of [`UNKNOWNS`].
    pub scene: [f64; UNKNOWNS],
    material: Material,
    normals: Vec<[f64; 3]>,
    target: Vec<[f64; 3]>,
    descent: Adam,
    tape: Tape,
    /// The smallest difference so far, and its scene.
    best: (f64, [f64; UNKNOWNS]),
    /// Factor for the length of the steps.
    care: f64,
}

impl SceneFit {
    /// Starts from a guess.
    ///
    /// # Panics
    ///
    /// If the target does not have one pixel for each normal, or no pixel at all.
    #[must_use]
    pub fn new(
        start: [f64; UNKNOWNS],
        material: Material,
        normals: Vec<[f64; 3]>,
        target: Vec<[f64; 3]>,
    ) -> Self {
        assert_eq!(normals.len(), target.len(), "one pixel for each normal");
        assert!(!target.is_empty(), "a picture has pixels");
        Self {
            scene: start,
            material,
            normals,
            target,
            descent: Adam::new(UNKNOWNS),
            tape: Tape::new(),
            best: (f64::INFINITY, start),
            care: 1.0,
        }
    }

    /// The difference to the target, and its slope for each number.
    ///
    /// The difference is a sum over all pixels, so it can be cut into parts with a tape for each. A
    /// small tape stays in the cache of the processor, and that is faster than one large tape.
    pub fn slope(&mut self) -> (f64, [f64; UNKNOWNS]) {
        let mut all = (0.0, [0.0; UNKNOWNS]);
        for (normals, target) in self.normals.chunks(PART).zip(self.target.chunks(PART)) {
            self.tape.clear();
            let scene = self.tape.inputs(self.scene);
            let off = difference(&draw(&scene, self.material, normals), target);
            let slopes = self.tape.backward(off);
            let share = target.len() as f64 / self.target.len() as f64;
            all.0 += share * off.value;
            for (sum, number) in all.1.iter_mut().zip(scene) {
                *sum += share * slopes.of(number);
            }
        }
        all
    }

    /// One step downhill. Returns the difference before the step.
    ///
    /// The valley of a small, bright highlight is narrow, and a step can jump out of it. Then the
    /// search goes back to its best scene and continues with steps of half the length.
    pub fn step(&mut self, rate: f64) -> f64 {
        let (off, slope) = self.slope();
        if off < self.best.0 {
            self.best = (off, self.scene);
        } else if off > 4.0 * self.best.0 + 1e-4 {
            self.scene = self.best.1;
            self.care *= 0.5;
            self.descent = Adam::new(UNKNOWNS);
            return off;
        }
        self.descent.step(&mut self.scene, &slope, self.care * rate);
        for (number, [low, high]) in self.scene.iter_mut().zip(LIMITS) {
            *number = number.clamp(low, high);
        }
        off
    }

    /// How each pixel changes with one number of the scene: a picture of slopes.
    ///
    /// # Panics
    ///
    /// If there is no such number.
    pub fn influence(&mut self, number: usize) -> Vec<[f64; 3]> {
        let mut all = Vec::with_capacity(self.normals.len());
        for normals in self.normals.chunks(PART) {
            self.tape.clear();
            let scene = self.tape.inputs(self.scene);
            let pixels = draw(&scene, self.material, normals);
            let slopes = self.tape.forward(scene[number]);
            all.extend(pixels.iter().map(|p| p.map(|v| slopes.of(v))));
        }
        all
    }
}
