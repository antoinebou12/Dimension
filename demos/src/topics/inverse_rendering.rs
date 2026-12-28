//! Bindings of `algorithms::gradients` for the page about inverse rendering.

use algorithms::gradients::outline::{
    Method, Point, Probe, ShapeFit, coverage, difference, edge_slope, hard, soft, soft_slope,
};
use algorithms::gradients::photometric::{
    Patch, Photo, find_patches, heights, patches_of, photograph,
};
use algorithms::gradients::shading::{Material, SceneFit, UNKNOWNS, normals, picture};
use algorithms::gradients::tape::Tape;
use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::normal;
use algorithms::rendering::vector::vec3;
use std::f64::consts::TAU;
use wasm_bindgen::prelude::*;

fn material_of(name: &str) -> Result<Material, String> {
    match name {
        "matte" => Ok(Material::Matte),
        "plastic" => Ok(Material::Plastic),
        "metal" => Ok(Material::Metal),
        _ => Err(format!("unknown material {name}")),
    }
}

fn scene_of(given: &[f64]) -> Result<[f64; UNKNOWNS], String> {
    match <[f64; UNKNOWNS]>::try_from(given) {
        Ok(scene) if scene.iter().all(|v| v.is_finite()) && scene[8] > 0.0 => Ok(scene),
        _ => Err(format!("a scene has {UNKNOWNS} finite numbers")),
    }
}

/// A picture of a ball, and the search for the scene that made it.
#[wasm_bindgen]
pub struct SceneSearch {
    /// Which pixels of the square show the ball.
    ball: Vec<bool>,
    normals: Vec<[f64; 3]>,
    material: Material,
    target: Vec<[f64; 3]>,
    fit: SceneFit,
    steps: usize,
}

#[wasm_bindgen]
impl SceneSearch {
    /// Pictures have `side` × `side` pixels. A scene has two angles of the light in radians, three
    /// numbers for the light, three for the color and the roughness.
    #[wasm_bindgen(constructor)]
    pub fn new(side: usize, material: &str, truth: &[f64], start: &[f64]) -> Result<Self, String> {
        if !(8..=256).contains(&side) {
            return Err("a picture has from 8 to 256 pixels on each side".into());
        }
        let material = material_of(material)?;
        let all = normals(side);
        let ball = all.iter().map(Option::is_some).collect();
        let normals: Vec<_> = all.into_iter().flatten().collect();
        let target = picture(&scene_of(truth)?, material, &normals);
        Ok(Self {
            fit: SceneFit::new(scene_of(start)?, material, normals.clone(), target.clone()),
            ball,
            normals,
            material,
            target,
            steps: 0,
        })
    }

    /// Steps downhill. Returns the root of the mean square of the difference before the last one.
    pub fn step(&mut self, count: usize, rate: f64) -> f64 {
        let mut off = 0.0;
        for _ in 0..count {
            off = self.fit.step(rate.clamp(0.0, 1.0));
        }
        self.steps += count;
        off.sqrt()
    }

    #[wasm_bindgen(getter)]
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// The numbers of the current guess.
    pub fn scene(&self) -> Vec<f64> {
        self.fit.scene.to_vec()
    }

    /// The root of the mean square of the difference now, and its slope for each number. The slope
    /// belongs to the mean square itself.
    pub fn slope(&mut self) -> Vec<f64> {
        let (off, slope) = self.fit.slope();
        [off.sqrt()].into_iter().chain(slope).collect()
    }

    /// Red, green, blue and opacity for the target or for the current guess.
    pub fn picture(&self, target: bool) -> Vec<u8> {
        if target {
            self.colors(&self.target)
        } else {
            self.colors(&picture(&self.fit.scene, self.material, &self.normals))
        }
    }

    fn colors(&self, pixels: &[[f64; 3]]) -> Vec<u8> {
        let mut pixels = pixels.iter();
        let color = |&on_ball: &bool| {
            let Some(&[r, g, b]) = on_ball.then(|| pixels.next()).flatten() else {
                return [0; 4];
            };
            let [r, g, b] = vec3(r, g, b).to_srgb();
            [r, g, b, 255]
        };
        self.ball.iter().flat_map(color).collect()
    }

    /// How much too bright each pixel is now. Beside the ball, it is 0.
    pub fn difference(&self) -> Vec<f32> {
        let now = picture(&self.fit.scene, self.material, &self.normals);
        let off = now.iter().zip(&self.target).map(|(a, b)| {
            let sum: f64 = a.iter().zip(b).map(|(a, b)| a - b).sum();
            sum / 3.0
        });
        self.on_square(off)
    }

    /// How much brighter each pixel gets for each unit of one number of the scene.
    pub fn influence(&mut self, number: usize) -> Result<Vec<f32>, String> {
        let slopes = self.influence_of(number)?;
        Ok(self.on_square(slopes.iter().map(|p| p.iter().sum::<f64>() / 3.0)))
    }

    /// How strongly each pixel wants one number of the scene to grow. Negative: to shrink.
    pub fn pull(&mut self, number: usize) -> Result<Vec<f32>, String> {
        let slopes = self.influence_of(number)?;
        let now = picture(&self.fit.scene, self.material, &self.normals);
        let pulls = slopes.iter().zip(&now).zip(&self.target);
        Ok(self.on_square(
            pulls.map(|((s, p), t)| (0..3).map(|c| 2.0 * (t[c] - p[c]) * s[c]).sum::<f64>()),
        ))
    }

    fn influence_of(&mut self, number: usize) -> Result<Vec<[f64; 3]>, String> {
        if number >= UNKNOWNS {
            return Err("there is no such number".into());
        }
        Ok(self.fit.influence(number))
    }

    /// Puts one number for each pixel of the ball into the square picture.
    fn on_square(&self, mut numbers: impl Iterator<Item = f64>) -> Vec<f32> {
        let number = |&on_ball: &bool| on_ball.then(|| numbers.next()).flatten();
        let all = self.ball.iter().map(number);
        all.map(|number| number.unwrap_or(0.0) as f32).collect()
    }
}

/// Reads corners as x and y each.
fn shape_of(corners: &[f64]) -> Result<Vec<Point>, String> {
    let (points, rest) = corners.as_chunks::<2>();
    if rest.is_empty() && points.len() >= 3 && corners.iter().all(|v| v.is_finite()) {
        Ok(points.to_vec())
    } else {
        Err("a shape needs at least three corners with x and y".into())
    }
}

fn side_of(side: usize) -> Result<usize, String> {
    if (1..=128).contains(&side) {
        Ok(side)
    } else {
        Err("a picture has from 1 to 128 pixels on each side".into())
    }
}

/// Reads the way to find slopes: `hard`, `soft` or `edges`.
fn method_of(name: &str, blur: f64, probes: usize) -> Result<Method, String> {
    match name {
        "hard" => Ok(Method::Hard),
        "soft" if (0.05..=20.0).contains(&blur) => Ok(Method::Soft(blur)),
        "edges" if (1..=1000).contains(&probes) => Ok(Method::Edges(probes)),
        _ => Err(format!("unknown method {name}")),
    }
}

/// Draws a shape with the pixels of one method. Each pixel is from 0 to 1.
#[wasm_bindgen(js_name = outlinePicture)]
pub fn outline_picture(
    corners: &[f64],
    side: usize,
    method: &str,
    blur: f64,
) -> Result<Vec<f64>, String> {
    let shape = shape_of(corners)?;
    let side = side_of(side)?;
    Ok(match method_of(method, blur, 1)? {
        Method::Hard => hard(&shape, side),
        Method::Edges(_) => coverage(&shape, side),
        Method::Soft(blur) => {
            let tape = Tape::silent();
            let corners: Vec<_> = shape.iter().map(|p| tape.inputs(*p)).collect();
            let picture = soft(&corners, side, blur);
            picture.iter().map(|pixel| pixel.value).collect()
        }
    })
}

/// Moves one number of a shape between the two places in `way`, and compares the picture with the
/// target at `count` places. Each row has the place, and the difference with hard, exact and soft pixels.
#[wasm_bindgen(js_name = outlineCurve)]
pub fn outline_curve(
    corners: &[f64],
    number: usize,
    way: &[f64],
    count: usize,
    target: &[f64],
    side: usize,
    blur: f64,
) -> Result<Vec<f64>, String> {
    let mut corners = corners.to_vec();
    let &[from, to] = way else {
        return Err("a way has two ends".into());
    };
    if number >= corners.len() || target.len() != side * side {
        return Err("no such number, or a target of another size".into());
    }
    let mut out = Vec::new();
    let count = count.clamp(2, 2000);
    for i in 0..count {
        let place = from + (to - from) * i as f64 / (count - 1) as f64;
        corners[number] = place;
        out.push(place);
        for method in ["hard", "edges", "soft"] {
            let picture = outline_picture(&corners, side, method, blur)?;
            out.push(difference(&picture, target));
        }
    }
    Ok(out)
}

/// The slope of the difference for one number of a shape: from the change of the exact picture,
/// from points on the edges, and with soft pixels. Then the points: x, y, the direction out of the
/// shape, and the slope for each.
#[wasm_bindgen(js_name = outlineSlopes)]
pub fn outline_slopes(
    corners: &[f64],
    number: usize,
    target: &[f64],
    side: usize,
    blur: f64,
    probes: usize,
    seed: u32,
) -> Result<Vec<f64>, String> {
    let shape = shape_of(corners)?;
    let side = side_of(side)?;
    method_of("soft", blur, 1)?;
    if number >= corners.len() || target.len() != side * side {
        return Err("no such number, or a target of another size".into());
    }
    let at = |change: f64| {
        let mut moved = shape.clone();
        moved.as_flattened_mut()[number] += change;
        difference(&coverage(&moved, side), target)
    };
    let exact = (at(1e-4) - at(-1e-4)) / 2e-4;
    let picture = coverage(&shape, side);
    let random = &mut Pcg32::new(u64::from(seed));
    let probes = probes.clamp(1, 1000);
    let (slopes, points) = edge_slope(&shape, &picture, target, side, probes, Some(random));
    let soft = soft_slope(&shape, target, side, blur).1;
    let first = [
        exact,
        slopes.as_flattened()[number],
        soft.as_flattened()[number],
    ];
    let row = |p: &Probe| [p.place[0], p.place[1], p.out[0], p.out[1], p.slope];
    Ok(first
        .into_iter()
        .chain(points.iter().flat_map(row))
        .collect())
}

/// A shape that moves its corners until it looks like the target.
#[wasm_bindgen]
pub struct OutlineSearch {
    fit: ShapeFit,
    method: Method,
}

#[wasm_bindgen]
impl OutlineSearch {
    /// `method` is `hard`, `soft` or `edges`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        start: &[f64],
        target: &[f64],
        side: usize,
        method: &str,
        blur: f64,
        probes: usize,
    ) -> Result<Self, String> {
        let side = side_of(side)?;
        if target.len() != side * side {
            return Err("the target has another size".into());
        }
        Ok(Self {
            fit: ShapeFit::new(shape_of(start)?, target.to_vec(), side),
            method: method_of(method, blur, probes)?,
        })
    }

    /// Moves each corner by about `rate` pixels. Returns the difference of the exact picture.
    pub fn step(&mut self, rate: f64) -> f64 {
        self.fit.step(self.method, rate.clamp(0.0, 5.0));
        self.fit.off()
    }

    /// The corners now.
    pub fn shape(&self) -> Vec<f64> {
        self.fit.shape.as_flattened().to_vec()
    }

    /// Where each corner wants to go: against its slope.
    pub fn pulls(&mut self) -> Vec<f64> {
        let slopes = self.fit.slope(self.method).into_flattened();
        slopes.into_iter().map(|s| -s).collect()
    }
}

/// A painted relief, photos of it, and what can be found out from them.
#[wasm_bindgen]
pub struct PhotoStudio {
    side: usize,
    heights: Vec<f64>,
    patches: Vec<Patch>,
    photos: Vec<Photo>,
    found: Vec<Option<Patch>>,
    found_heights: Vec<f64>,
}

#[wasm_bindgen]
impl PhotoStudio {
    /// A relief of `side` × `side` pixels: a flower with six leaves, and painted stripes that have
    /// nothing to do with its shape.
    #[wasm_bindgen(constructor)]
    pub fn new(side: usize) -> Result<Self, String> {
        if !(8..=200).contains(&side) {
            return Err("the relief has from 8 to 200 pixels on each side".into());
        }
        let place = |i: usize| (2.0 * i as f64 + 1.0) / side as f64 - 1.0;
        let (mut heights, mut paint) = (Vec::new(), Vec::new());
        for row in 0..side {
            for column in 0..side {
                let (x, y) = (place(column), -place(row));
                let (far, angle) = (x.hypot(y), y.atan2(x));
                let edge = 0.62 + 0.16 * (6.0 * angle).cos();
                let leaf = 0.5 - 0.5 * ((far - edge) / 0.09).tanh();
                let bud = 0.09 * (-(far / 0.17).powi(4)).exp();
                let height = leaf * 0.16 * (1.0 - 0.5 * far) + bud;
                // Heights count in pixels, like the distance between neighbors.
                heights.push(height * 0.5 * side as f64);
                let stripe = ((x + 0.6 * y) * 2.5).rem_euclid(1.0) < 0.5;
                paint.push(if stripe { 0.85 } else { 0.45 });
            }
        }
        Ok(Self {
            side,
            patches: patches_of(&heights, &paint, side),
            heights,
            photos: Vec::new(),
            found: Vec::new(),
            found_heights: Vec::new(),
        })
    }

    /// Takes `count` photos. The lights stand in a circle around the camera and are tilted away
    /// from it by `tilt` degrees. Each pixel has an error of about `noise`.
    pub fn shoot(&mut self, count: usize, tilt: f64, noise: f64, seed: u32) {
        let mut random = Pcg32::new(u64::from(seed));
        let (across, front) = tilt.clamp(0.0, 89.0).to_radians().sin_cos();
        self.photos = (0..count.min(16))
            .map(|i| {
                let around = TAU * (i as f64 / count as f64 + 0.125);
                let light = [across * around.cos(), across * around.sin(), front];
                let mut photo = photograph(&self.patches, light);
                for pixel in &mut photo.pixels {
                    *pixel = (*pixel + normal(&mut random, 0.0, noise.clamp(0.0, 1.0))).max(0.0);
                }
                photo
            })
            .collect();
        // What is darker than this can be shadow with noise.
        let dark = 0.02 + 3.0 * noise.clamp(0.0, 1.0);
        self.found = if self.photos.is_empty() {
            vec![None; self.patches.len()]
        } else {
            find_patches(&self.photos, dark)
        };
        self.found_heights = heights(&self.found, self.side);
    }

    /// One photo as gray bytes.
    pub fn photo(&self, number: usize) -> Vec<u8> {
        let pixels = self.photos.get(number).map_or(&[][..], |p| &p.pixels);
        pixels.iter().map(|&v| gray(v)).collect()
    }

    /// The direction to the light of a photo.
    pub fn light(&self, number: usize) -> Vec<f64> {
        self.photos
            .get(number)
            .map_or(Vec::new(), |p| p.light.to_vec())
    }

    /// For each pixel of the photos: x, y and z of the normal and the brightness that were found,
    /// or four zeros.
    pub fn found(&self) -> Vec<f32> {
        let row = |patch: &Option<Patch>| match patch {
            Some(Patch {
                normal: [x, y, z],
                brightness,
            }) => [*x as f32, *y as f32, *z as f32, *brightness as f32],
            None => [0.0; 4],
        };
        self.found.iter().flat_map(row).collect()
    }

    /// Heights in pixels: the true ones or the ones from the photos, both with the mean 0.
    pub fn heights(&self, truth: bool) -> Vec<f32> {
        let list = if truth {
            &self.heights
        } else {
            &self.found_heights
        };
        let mean = list.iter().sum::<f64>() / list.len().max(1) as f64;
        list.iter().map(|h| (h - mean) as f32).collect()
    }

    /// Typical error of the direction in degrees, of the brightness as a part of 1, and of the
    /// height in pixels, and the part of the pixels without an answer.
    pub fn errors(&self) -> Vec<f64> {
        let (mut angle, mut paint, mut count) = (0.0, 0.0, 0.0);
        for (truth, found) in self.patches.iter().zip(&self.found) {
            if let Some(found) = found {
                let cos: f64 = truth
                    .normal
                    .iter()
                    .zip(found.normal)
                    .map(|(a, b)| a * b)
                    .sum();
                angle += cos.clamp(-1.0, 1.0).acos().powi(2);
                paint += (truth.brightness - found.brightness).powi(2);
                count += 1.0;
            }
        }
        let [truth, found] = [true, false].map(|which| self.heights(which));
        let height = truth.iter().zip(&found).map(|(a, b)| f64::from(a - b));
        let all = self.patches.len() as f64;
        vec![
            (angle / f64::max(count, 1.0)).sqrt().to_degrees(),
            (paint / f64::max(count, 1.0)).sqrt(),
            (height.map(|d| d * d).sum::<f64>() / all).sqrt(),
            1.0 - count / all,
        ]
    }
}

/// A brightness as a byte for the screen.
fn gray(value: f64) -> u8 {
    vec3(value, value, value).to_srgb()[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRUTH: [f64; 9] = [0.7, 0.5, 4.0, 3.5, 2.5, 0.7, 0.25, 0.1, 0.35];
    const START: [f64; 9] = [0.0, 0.0, 2.0, 2.0, 2.0, 0.5, 0.5, 0.5, 0.6];

    #[test]
    fn pictures_have_one_entry_for_each_pixel() {
        let mut search = SceneSearch::new(32, "plastic", &TRUTH, &START).unwrap();
        assert!(search.step(3, 0.03) > 0.0);
        assert_eq!(search.picture(true).len(), 4 * 32 * 32);
        assert_eq!(search.difference().len(), 32 * 32);
        // The pulls of all pixels together are the slope, with the other sign.
        let slope = search.slope();
        let ball = search.normals.len() as f64;
        for number in 0..UNKNOWNS {
            let sum: f64 = search
                .pull(number)
                .unwrap()
                .iter()
                .map(|v| f64::from(*v))
                .sum();
            assert!((sum / (3.0 * ball) + slope[number + 1]).abs() < 1e-5);
        }
        assert!(search.influence(UNKNOWNS).is_err());
    }

    #[test]
    fn photos_give_the_relief_back() {
        let mut studio = PhotoStudio::new(64).unwrap();
        studio.shoot(3, 40.0, 0.0, 1);
        let [angle, paint, _, holes] = studio.errors()[..] else {
            unreachable!()
        };
        assert!(angle < 1e-3 && paint < 1e-9, "{angle} {paint}");
        assert!(holes < 0.1);
        studio.shoot(2, 40.0, 0.0, 1);
        assert_eq!(studio.errors()[3], 1.0);
        studio.shoot(0, 40.0, 0.0, 1);
        assert_eq!(studio.photo(0).len(), 0);
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(SceneSearch::new(32, "glass", &TRUTH, &START).is_err());
        assert!(SceneSearch::new(32, "matte", &TRUTH[..8], &START).is_err());
        assert!(SceneSearch::new(2, "matte", &TRUTH, &START).is_err());
        assert!(outline_picture(&[0.0; 4], 8, "hard", 1.0).is_err());
        assert!(outline_picture(&[0.0; 6], 8, "oil", 1.0).is_err());
        assert!(OutlineSearch::new(&[0.0; 6], &[0.0; 9], 4, "hard", 1.0, 1).is_err());
        assert!(PhotoStudio::new(1).is_err());
    }
}
