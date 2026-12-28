//! Gaussians: the bell curve and its ellipse, and pictures made of soft blobs.

use algorithms::images::picture::lighthouse;
use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::{normal, normal_cdf};
use algorithms::more_statistic::gaussian::{
    Ellipse, Gaussian, PinBoard, share_inside, share_within,
};
use algorithms::more_statistic::statistics::Summary;
use algorithms::rendering::gaussian_splatting::{
    Blob, Camera, Renderer, Splat, Style, sort_by_depth, to_bytes,
};
use algorithms::rendering::splat_fitting::{Fitter, Patch};
use algorithms::rendering::splat_scene::island;
use wasm_bindgen::prelude::*;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn bell(mean: f64, deviation: f64) -> Result<Gaussian<1>, String> {
    Gaussian::new([mean], [[deviation * deviation]]).map_err(text)
}

/// The height of a bell curve at many places.
#[wasm_bindgen(js_name = gaussianHeights)]
pub fn gaussian_heights(mean: f64, deviation: f64, places: &[f64]) -> Result<Vec<f64>, String> {
    let bell = bell(mean, deviation)?;
    Ok(places.iter().map(|&x| bell.density([x])).collect())
}

/// The share of all values below `x`.
#[wasm_bindgen(js_name = gaussianBelow)]
pub fn gaussian_below(mean: f64, deviation: f64, x: f64) -> f64 {
    normal_cdf((x - mean) / deviation)
}

/// The shares within a number of standard deviations: for a bell curve, and for an ellipse in 2D.
#[wasm_bindgen(js_name = gaussianShares)]
pub fn gaussian_shares(deviations: f64) -> Vec<f64> {
    vec![share_within(deviations), share_inside(deviations)]
}

/// Balls on a board of pins, with the bell curve that they come close to.
#[wasm_bindgen(js_name = GaussianBoard)]
pub struct GaussianBoard {
    board: PinBoard,
    bell: Gaussian<1>,
    summary: Summary,
    random: Pcg32,
}

#[wasm_bindgen(js_class = GaussianBoard)]
impl GaussianBoard {
    /// `right` is the chance to fall to the right of a pin.
    #[wasm_bindgen(constructor)]
    pub fn new(rows: usize, right: f64) -> Result<Self, String> {
        if rows > 32 {
            return Err(format!("a board has at most 32 rows, got {rows}"));
        }
        let board = PinBoard::new(rows, right);
        Ok(Self {
            bell: board.bell().map_err(text)?,
            board,
            summary: Summary::default(),
            random: Pcg32::new(1),
        })
    }

    /// Drops more balls. Returns the path of each one, with one bit for each row from bit 0 on.
    pub fn drop(&mut self, balls: usize) -> Vec<u32> {
        let ball = |_| {
            let path = self.board.drop_ball(&mut self.random);
            self.summary.add(path.count_ones().into());
            path
        };
        (0..balls).map(ball).collect()
    }

    /// The number of balls, the mean and the standard deviation of their bins, and then the mean
    /// and the standard deviation of the theory.
    pub fn summary(&self) -> Vec<f64> {
        let [[variance]] = self.bell.covariance();
        vec![
            self.summary.count() as f64,
            self.summary.mean(),
            self.summary.deviation(),
            self.bell.mean()[0],
            variance.sqrt(),
        ]
    }

    /// The share of all balls that the theory expects at each place, counted in bins.
    pub fn heights(&self, places: &[f64]) -> Vec<f64> {
        places.iter().map(|&x| self.bell.density([x])).collect()
    }
}

/// A Gaussian in 2D around (0, 0).
#[wasm_bindgen(js_name = GaussianHill)]
pub struct GaussianHill {
    hill: Gaussian<2>,
}

#[wasm_bindgen(js_class = GaussianHill)]
impl GaussianHill {
    /// Takes the three different entries of the covariance matrix.
    #[wasm_bindgen(constructor)]
    pub fn new(xx: f64, xy: f64, yy: f64) -> Result<Self, String> {
        let hill = Gaussian::new([0.0; 2], [[xx, xy], [xy, yy]]).map_err(text)?;
        Ok(Self { hill })
    }

    /// Takes the end of the long axis, and the length of the short one.
    #[wasm_bindgen(js_name = fromAxes)]
    pub fn from_axes(x: f64, y: f64, short: f64) -> Result<Self, String> {
        let long = x.hypot(y);
        let ellipse = Ellipse {
            radii: [long, short],
            direction: [x / long, y / long],
        };
        let hill = Gaussian::new([0.0; 2], ellipse.covariance()).map_err(text)?;
        Ok(Self { hill })
    }

    /// The entries xx, xy and yy of the covariance matrix.
    pub fn covariance(&self) -> Vec<f64> {
        let [[xx, xy], [_, yy]] = self.hill.covariance();
        vec![xx, xy, yy]
    }

    /// Both radii of the ellipse at one standard deviation, and the direction of the long one.
    pub fn ellipse(&self) -> Vec<f64> {
        let Ellipse { radii, direction } = Ellipse::of(self.hill.covariance());
        [radii, direction].concat()
    }

    /// The heights on a grid of `side` × `side` points from −`reach` to `reach`, row by row.
    pub fn heights(&self, side: usize, reach: f64) -> Vec<f64> {
        let place = |i: usize| reach * (2.0 * i as f64 / (side - 1) as f64 - 1.0);
        let grid = (0..side * side).map(|i| [place(i % side), place(i / side)]);
        grid.map(|point| self.hill.density(point)).collect()
    }

    /// Random points as x, y and the distance from the middle in standard deviations.
    pub fn points(&self, count: usize) -> Vec<f64> {
        let mut random = Pcg32::new(1);
        let mut out = Vec::with_capacity(3 * count);
        for _ in 0..count {
            let point = self.hill.sample(&mut random);
            out.extend(point);
            out.push(self.hill.squared_distance(point).sqrt());
        }
        out
    }
}

/// Two bell curves together: mean and standard deviation of the sum of two random numbers, then
/// mean and standard deviation of the product of both curves, and the factor in front of it.
#[wasm_bindgen(js_name = gaussianPair)]
pub fn gaussian_pair(
    mean_a: f64,
    deviation_a: f64,
    mean_b: f64,
    deviation_b: f64,
) -> Result<Vec<f64>, String> {
    let (a, b) = (bell(mean_a, deviation_a)?, bell(mean_b, deviation_b)?);
    let sum = a.plus(&b).map_err(text)?;
    let (factor, product) = a.times(&b).map_err(text)?;
    let numbers = |g: &Gaussian<1>| [g.mean()[0], g.covariance()[0][0].sqrt()];
    let mut out = [numbers(&sum), numbers(&product)].concat();
    out.push(factor);
    Ok(out)
}

/// Takes a fixed number of numbers out of a list.
fn exactly<const N: usize>(name: &str, values: &[f32]) -> Result<[f32; N], String> {
    let wrong = |_| format!("{name} needs {N} numbers, got {}", values.len());
    values.try_into().map_err(wrong)
}

fn picture_size(width: usize, height: usize) -> Result<[usize; 2], String> {
    match width.checked_mul(height) {
        Some(1..=4_000_000) => Ok([width, height]),
        _ => Err(format!("cannot draw {width} times {height} pixels")),
    }
}

/// A small island out of thousands of blobs.
#[wasm_bindgen(js_name = SplatScene)]
pub struct SplatScene {
    size: [usize; 2],
    blobs: Vec<Blob>,
    renderer: Renderer,
}

#[wasm_bindgen(js_class = SplatScene)]
impl SplatScene {
    /// Takes the size of the picture in pixels.
    #[wasm_bindgen(constructor)]
    pub fn new(width: usize, height: usize) -> Result<Self, String> {
        Ok(Self {
            size: picture_size(width, height)?,
            blobs: island(),
            renderer: Renderer::default(),
        })
    }

    /// The number of blobs.
    pub fn count(&self) -> usize {
        self.blobs.len()
    }

    /// Draws the next pictures with another number of pixels.
    pub fn resize(&mut self, width: usize, height: usize) -> Result<(), String> {
        self.size = picture_size(width, height)?;
        Ok(())
    }

    /// Draws the island. `view` has the angles around and up, and the distance. `scale` makes all
    /// blobs larger or smaller.
    pub fn draw(
        &mut self,
        view: &[f32],
        scale: f32,
        sorted: bool,
        solid: bool,
        background: &[f32],
    ) -> Result<Vec<u8>, String> {
        let [yaw, pitch, distance] = exactly("a view", view)?;
        let background = exactly("a color", background)?;
        // In a narrow picture, everything gets smaller, so that the island still fits.
        let narrow = (self.size[0] as f32 / self.size[1] as f32 / 1.1).min(1.0);
        let target = [0.0, 0.6, 0.0];
        let camera = Camera::orbit(target, distance, [yaw, pitch], 1.7 * narrow, self.size);
        let style = Style {
            scale,
            sorted,
            solid,
        };
        self.renderer.draw(&self.blobs, &camera, style);
        let mut bytes = Vec::new();
        to_bytes(self.renderer.pixels(), background, &mut bytes);
        Ok(bytes)
    }
}

/// One blob in front of a camera at (0, 0, 0), which looks along −z.
#[wasm_bindgen(js_name = SplatLens)]
pub struct SplatLens {
    blob: Blob,
    camera: Camera,
    splat: Splat,
}

#[wasm_bindgen(js_class = SplatLens)]
impl SplatLens {
    /// Takes the middle of the blob, its three sizes, its quaternion w, x, y, z, and the size of
    /// the picture.
    #[wasm_bindgen(constructor)]
    pub fn new(
        center: &[f32],
        size: &[f32],
        turn: &[f32],
        width: usize,
        height: usize,
    ) -> Result<Self, String> {
        let blob = Blob {
            center: exactly("a place", center)?,
            size: exactly("a size", size)?,
            turn: exactly("a quaternion", turn)?,
            color: [0.0; 3],
            opacity: 1.0,
        };
        let size = picture_size(width, height)?;
        let camera = Camera::orbit([0.0, 0.0, -1.0], 1.0, [0.0; 2], 1.0, size);
        let splat = camera
            .splat(&blob)
            .ok_or("the camera cannot see the blob")?;
        Ok(Self {
            blob,
            camera,
            splat,
        })
    }

    /// The three axes of the blob, as arrows from its middle.
    pub fn axes(&self) -> Vec<f32> {
        self.blob.axes().concat()
    }

    /// The covariance matrix in 3D, row by row.
    pub fn covariance(&self) -> Vec<f32> {
        self.blob.covariance().concat()
    }

    /// The matrix J·W with two rows and three columns: how far the pixel moves if the blob moves.
    #[wasm_bindgen(js_name = toScreen)]
    pub fn to_screen(&self) -> Vec<f32> {
        let jacobian = self.camera.jacobian(self.camera.to_view(self.blob.center));
        let view = self.camera.view;
        let entry = |row: [f32; 3], j: usize| (0..3).map(|k| row[k] * view[k][j]).sum::<f32>();
        let rows = jacobian.map(|row| [0, 1, 2].map(|j| entry(row, j)));
        rows.concat()
    }

    /// The splat: its middle, the entries xx, xy and yy of its covariance matrix, both radii at one
    /// standard deviation, and the direction of the long one.
    pub fn splat(&self) -> Vec<f32> {
        let [xx, xy, yy] = self.splat.covariance.map(f64::from);
        let Ellipse { radii, direction } = Ellipse::of([[xx, xy], [xy, yy]]);
        let mut out = [&self.splat.center[..], &self.splat.covariance].concat();
        out.extend([radii, direction].concat().iter().map(|&v| v as f32));
        out
    }

    /// Random points of the blob: x, y and z, then the pixel of each point, projected on its own,
    /// and the strength of the splat there.
    pub fn points(&self, count: usize) -> Vec<f32> {
        let mut random = Pcg32::new(1);
        let axes = self.blob.axes();
        let mut out = Vec::with_capacity(6 * count);
        for _ in 0..count {
            let steps = [0; 3].map(|_| normal(&mut random, 0.0, 1.0) as f32);
            let along = |i: usize| (0..3).map(|k| axes[k][i] * steps[k]).sum::<f32>();
            let point = [0, 1, 2].map(|i| self.blob.center[i] + along(i));
            if let Some(pixel) = self.camera.project(point) {
                out.extend(point);
                out.extend(pixel);
                out.push(self.splat.at(pixel));
            }
        }
        out
    }
}

/// Four large blobs behind each other. In the list, the one that is far away at first comes first.
#[wasm_bindgen(js_name = SplatRow)]
pub struct SplatRow {
    blobs: Vec<Blob>,
    camera: Camera,
    renderer: Renderer,
}

#[wasm_bindgen(js_class = SplatRow)]
impl SplatRow {
    /// Takes the size of the picture, the angles around and up, and the opacity of all blobs.
    #[wasm_bindgen(constructor)]
    pub fn new(
        width: usize,
        height: usize,
        yaw: f32,
        pitch: f32,
        opacity: f32,
    ) -> Result<Self, String> {
        let blob = |x, y, z, color| Blob {
            center: [x, y, z],
            size: [0.5; 3],
            turn: [1.0, 0.0, 0.0, 0.0],
            color,
            opacity,
        };
        let size = picture_size(width, height)?;
        Ok(Self {
            blobs: vec![
                blob(0.75, 0.3, -1.8, [0.16, 0.42, 0.85]),
                blob(0.25, -0.25, -0.6, [0.12, 0.66, 0.42]),
                blob(-0.25, 0.25, 0.6, [0.96, 0.74, 0.16]),
                blob(-0.75, -0.3, 1.8, [0.86, 0.24, 0.2]),
            ],
            camera: Camera::orbit([0.0; 3], 7.5, [yaw, pitch], 1.8, size),
            renderer: Renderer::default(),
        })
    }

    /// Red, green and blue of each blob from 0 to 1.
    pub fn colors(&self) -> Vec<f32> {
        self.blobs.iter().flat_map(|blob| blob.color).collect()
    }

    /// The picture with red, green, blue and full opacity for each pixel.
    pub fn draw(&mut self, sorted: bool, background: &[f32]) -> Result<Vec<u8>, String> {
        let background = exactly("a color", background)?;
        let style = Style {
            sorted,
            ..Style::default()
        };
        self.renderer.draw(&self.blobs, &self.camera, style);
        let mut bytes = Vec::new();
        to_bytes(self.renderer.pixels(), background, &mut bytes);
        Ok(bytes)
    }

    /// What happens in one pixel, blob by blob in the order of blending: the number of the blob,
    /// its distance, how much light it stops here, and how much light arrives at it.
    pub fn pixel(&self, x: f32, y: f32, sorted: bool) -> Vec<f32> {
        let splat = |blob: &Blob| self.camera.splat(blob);
        let splats: Vec<Splat> = self.blobs.iter().filter_map(splat).collect();
        let mut order: Vec<u32> = (0..splats.len() as u32).collect();
        if sorted {
            let depths: Vec<f32> = splats.iter().map(|splat| splat.depth).collect();
            sort_by_depth(&depths, &mut order, &mut Vec::new());
        }
        let mut light = 1.0;
        let mut out = Vec::new();
        for i in order {
            let splat = splats[i as usize];
            let strength = self.blobs[i as usize].opacity * splat.at([x, y]);
            out.extend([i as f32, splat.depth, strength, light]);
            light *= 1.0 - strength;
        }
        out
    }
}

/// Blobs that learn to look like a picture.
#[wasm_bindgen(js_name = SplatFit)]
pub struct SplatFit {
    size: [usize; 2],
    fitter: Fitter,
}

#[wasm_bindgen(js_class = SplatFit)]
impl SplatFit {
    /// Starts with some blobs at random places. Their number can grow up to `most`.
    #[wasm_bindgen(constructor)]
    pub fn new(width: usize, height: usize, start: usize, most: usize) -> Result<Self, String> {
        let size = picture_size(width, height)?;
        if start == 0 || start.max(most) > 10_000 {
            return Err(format!("cannot learn with {start} to {most} blobs"));
        }
        let mut fitter = Fitter::new(&lighthouse(width, height), size, start, most, 1);
        fitter.draw();
        Ok(Self { size, fitter })
    }

    /// Learns for some steps. Returns the typical difference before each step, where 255 is the
    /// difference between black and white.
    pub fn learn(&mut self, steps: usize) -> Vec<f32> {
        let error = |_| 255.0 * self.fitter.step().sqrt();
        (0..steps).map(error).collect()
    }

    /// The number of steps so far.
    pub fn steps(&self) -> usize {
        self.fitter.steps()
    }

    /// The picture to learn, with red, green and blue for each pixel.
    pub fn target(&self) -> Vec<u8> {
        lighthouse(self.size[0], self.size[1])
    }

    /// The picture out of blobs, with red, green, blue and full opacity for each pixel.
    pub fn picture(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        to_bytes(self.fitter.picture(), [0.0; 3], &mut bytes);
        bytes
    }

    /// Nine numbers for each blob: x, y, both sizes in pixels, the angle, red, green and blue from
    /// 0 to 1, and the opacity.
    pub fn blobs(&self) -> Vec<f32> {
        let numbers = |patch: &Patch| {
            let ([x, y], [long, short], [r, g, b]) = (patch.center, patch.size, patch.color);
            [x, y, long, short, patch.angle, r, g, b, patch.opacity]
        };
        self.fitter.patches().iter().flat_map(numbers).collect()
    }
}
