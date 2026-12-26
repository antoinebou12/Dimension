//! Gaussian splatting: pictures of a scene that is made of soft, colored blobs.
//!
//! Each blob is a Gaussian in 3D, long and thin or flat like a leaf, with one color and an opacity.
//! From the camera, it looks almost exactly like a Gaussian in 2D, an ellipse with a soft border.
//! So a picture needs no rays and no triangles: project every blob, sort them by depth, and blend
//! the ellipses from front to back. The work grows with the pixels that the ellipses cover.
//!
//! Kerbl, Kopanas, Leimkühler and Drettakis, *3D Gaussian Splatting for Real-Time Radiance Field
//! Rendering*, 2023. The projection comes from Zwicker, Pfister, van Baar and Gross, *Surface
//! Splatting*, 2001. The paper of 2023 gives a blob another color from each side, with spherical
//! harmonics, and draws on a graphics card in tiles. Here, a blob has one color, and one thread
//! draws one ellipse after the other.

use crate::structures::sorting::radix_sort;
use std::ops::Range;

/// One soft blob: an ellipsoid that is strongest in the middle and fades out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blob {
    /// The middle.
    pub center: [f32; 3],
    /// The standard deviations along the three axes of the blob. At three times this distance, only
    /// 1% of its strength is left.
    pub size: [f32; 3],
    /// How the axes are turned, as a quaternion w, x, y, z. Its length does not matter.
    pub turn: [f32; 4],
    /// Red, green and blue from 0 to 1, as they go to the screen.
    pub color: [f32; 3],
    /// How much of the light from behind the middle stops, from 0 to 1.
    pub opacity: f32,
}

impl Blob {
    /// The three axes of the ellipsoid as arrows from its middle to its surface.
    ///
    /// They are the columns of the matrix R·S: the turn R, with each column times its size.
    #[must_use]
    pub fn axes(&self) -> [[f32; 3]; 3] {
        let [w, x, y, z] = self.turn;
        let double = 2.0 / (w * w + x * x + y * y + z * z).max(f32::MIN_POSITIVE);
        let columns = [
            [
                1.0 - double * (y * y + z * z),
                double * (x * y + w * z),
                double * (x * z - w * y),
            ],
            [
                double * (x * y - w * z),
                1.0 - double * (x * x + z * z),
                double * (y * z + w * x),
            ],
            [
                double * (x * z + w * y),
                double * (y * z - w * x),
                1.0 - double * (x * x + y * y),
            ],
        ];
        [0, 1, 2].map(|i| columns[i].map(|v| v * self.size[i]))
    }

    /// The covariance matrix Σ = R·S·Sᵀ·Rᵀ, formula 6 of the paper.
    ///
    /// Any turn and any sizes give a valid matrix this way. That is why the paper stores them, and
    /// not the matrix itself: a learning step on its six numbers could break it.
    #[must_use]
    pub fn covariance(&self) -> [[f32; 3]; 3] {
        let axes = self.axes();
        [0, 1, 2].map(|i| [0, 1, 2].map(|j| axes.iter().map(|axis| axis[i] * axis[j]).sum()))
    }
}

/// Where the picture is taken from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The place of the camera.
    pub eye: [f32; 3],
    /// The directions to the right, down and forward in the picture. This is the matrix W, which
    /// turns the world into the view of the camera.
    pub view: [[f32; 3]; 3],
    /// Pixels per unit of length at the distance 1.
    pub focal: f32,
    /// Size of the picture in pixels.
    pub width: usize,
    /// Size of the picture in pixels.
    pub height: usize,
    /// Blobs that are closer than this are left out.
    pub near: f32,
}

/// What is left of a blob on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Splat {
    /// The middle in pixels, from the upper left corner of the picture.
    pub center: [f32; 2],
    /// The entries xx, xy and yy of the covariance matrix in 2D, in square pixels.
    pub covariance: [f32; 3],
    /// Distance from the camera, along its view.
    pub depth: f32,
}

impl Splat {
    /// The strength at a pixel: 1 in the middle, and e^(−1/2) at one standard deviation.
    #[must_use]
    pub fn at(&self, pixel: [f32; 2]) -> f32 {
        let [x, y] = [0, 1].map(|i| pixel[i] - self.center[i]);
        let [xx, xy, yy] = self.covariance;
        let square = (yy * x * x - 2.0 * xy * x * y + xx * y * y) / (xx * yy - xy * xy);
        (-0.5 * square).exp()
    }
}

impl Camera {
    /// Looks at a target from a distance. The camera goes around it by `yaw`, and up by `pitch`,
    /// both in radians. `focal` is the distance from the eye to the screen, counted in heights of
    /// the picture. With 1, the camera sees 53 degrees from the top to the bottom.
    #[must_use]
    pub fn orbit(
        target: [f32; 3],
        distance: f32,
        [yaw, pitch]: [f32; 2],
        focal: f32,
        [width, height]: [usize; 2],
    ) -> Self {
        let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
        let back = [sy * cp, sp, cy * cp];
        Self {
            eye: [0, 1, 2].map(|i| target[i] + distance * back[i]),
            view: [
                [cy, 0.0, -sy],
                [sy * sp, -cp, cy * sp],
                back.map(|v: f32| -v),
            ],
            focal: focal * height as f32,
            width,
            height,
            near: 0.05 * distance,
        }
    }

    /// Turns a direction of the world into right, down and forward.
    fn turn(&self, v: [f32; 3]) -> [f32; 3] {
        self.view.map(|row| dot(row, v))
    }

    /// A point of the world as seen from the camera: right, down and forward.
    #[must_use]
    pub fn to_view(&self, point: [f32; 3]) -> [f32; 3] {
        self.turn([0, 1, 2].map(|i| point[i] - self.eye[i]))
    }

    /// The pixel of a point, or nothing if the point is behind the camera or too close.
    #[must_use]
    pub fn project(&self, point: [f32; 3]) -> Option<[f32; 2]> {
        let [x, y, z] = self.to_view(point);
        (z > self.near).then(|| {
            [
                0.5 * self.width as f32 + self.focal * x / z,
                0.5 * self.height as f32 + self.focal * y / z,
            ]
        })
    }

    /// How far the pixel of a point moves if the point moves: the matrix J of the derivatives.
    ///
    /// The point is given as right, down and forward. The first row is for the pixel to the right,
    /// and the second one for the pixel down.
    #[must_use]
    pub fn jacobian(&self, [x, y, z]: [f32; 3]) -> [[f32; 3]; 2] {
        let scale = self.focal / z;
        [[scale, 0.0, -scale * x / z], [0.0, scale, -scale * y / z]]
    }

    /// The ellipse of a blob on the screen, or nothing if the blob is behind the camera, too close,
    /// or far outside of the picture.
    ///
    /// Perspective bends space, and a bent Gaussian is not a Gaussian any more. But near the middle
    /// of the blob, the derivative J of the perspective is a good replacement, and a matrix only
    /// stretches and turns. This gives Σ′ = J·W·Σ·Wᵀ·Jᵀ, formula 5 of the paper. The code first
    /// moves the three axes to the screen, and then multiplies them. So the matrix is right even
    /// for a blob without any thickness.
    #[must_use]
    pub fn splat(&self, blob: &Blob) -> Option<Splat> {
        let center = self.project(blob.center)?;
        // Far outside of the picture, J is a bad replacement, and the ellipses would get huge.
        let size = [self.width, self.height].map(|v| v as f32);
        if !(0..2).all(|i| center[i] > -size[i] && center[i] < 2.0 * size[i]) {
            return None;
        }
        let middle = self.to_view(blob.center);
        let jacobian = self.jacobian(middle);
        let axes = blob.axes().map(|axis| {
            let seen = self.turn(axis);
            jacobian.map(|row| dot(row, seen))
        });
        let entry = |i: usize, j: usize| axes.iter().map(|a| a[i] * a[j]).sum::<f32>();
        let covariance = [entry(0, 0), entry(0, 1), entry(1, 1)];
        covariance.iter().all(|v| v.is_finite()).then_some(Splat {
            center,
            covariance,
            depth: middle[2],
        })
    }
}

#[inline]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// How to draw the blobs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// Makes all blobs smaller or larger. 1 leaves them as they are.
    pub scale: f32,
    /// Without sorting, the blobs are blended in the order of the list, which gives a wrong picture.
    pub sorted: bool,
    /// Draws the ellipse at one standard deviation without a soft border.
    pub solid: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            scale: 1.0,
            sorted: true,
            solid: false,
        }
    }
}

/// Everything that the inner loop needs to know about a splat.
#[derive(Debug, Clone, Copy)]
struct Brush {
    splat: Splat,
    color: [f32; 3],
    opacity: f32,
    /// Where it ends, as the square of a distance in standard deviations.
    reach: f32,
}

impl Brush {
    /// Nothing if the blob is invisible, or outside of the picture.
    fn new(blob: &Blob, camera: &Camera, style: Style) -> Option<Self> {
        let mut splat = camera.splat(blob)?;
        let covariance = splat.covariance.map(|v| v * style.scale * style.scale);
        let (wide, fade) = widen(covariance);
        let opacity = blob.opacity.clamp(0.0, 1.0) * fade;
        let opacity = if style.solid && opacity > 0.0 {
            splat.covariance = covariance;
            1.0
        } else {
            splat.covariance = wide;
            opacity
        };
        if opacity <= VISIBLE {
            return None;
        }
        let reach = if style.solid {
            1.0
        } else {
            square_reach(opacity)
        };
        let [xx, _, yy] = splat.covariance;
        let inside = |middle: f32, variance: f32, size: usize| {
            let radius = (reach * variance).sqrt();
            middle + radius > 0.0 && middle - radius < size as f32
        };
        let [x, y] = splat.center;
        (inside(x, xx, camera.width) && inside(y, yy, camera.height)).then_some(Self {
            splat,
            color: blob.color,
            opacity,
            reach,
        })
    }
}

/// Draws pictures, and keeps its memory from one picture to the next.
///
/// # Examples
///
/// ```
/// use algorithms::rendering::gaussian_splatting::{Blob, Camera, Renderer, Style};
///
/// let ball = |x, z, color| Blob {
///     center: [x, 0.0, z],
///     size: [0.5; 3],
///     turn: [1.0, 0.0, 0.0, 0.0],
///     color,
///     opacity: 0.9,
/// };
/// // The red one is in front, but comes last in the list.
/// let blobs = [ball(0.0, -1.0, [0.0, 0.0, 1.0]), ball(0.0, 1.0, [1.0, 0.0, 0.0])];
/// let camera = Camera::orbit([0.0; 3], 6.0, [0.0, 0.0], 1.0, [64, 48]);
/// let mut renderer = Renderer::default();
/// renderer.draw(&blobs, &camera, Style::default());
/// let [red, _, blue, _] = renderer.pixels()[24 * 64 + 32];
/// assert!(red > 0.8 && blue < 0.1);
/// ```
#[derive(Debug, Clone, Default)]
pub struct Renderer {
    /// Red, green, blue, and the part of the light from behind that still gets through.
    pixels: Vec<[f32; 4]>,
    brushes: Vec<Brush>,
    depths: Vec<f32>,
    order: Vec<u32>,
    buffer: Vec<u32>,
}

/// A change of less than one step out of 255 is invisible.
const VISIBLE: f32 = 1.0 / 255.0;

/// The width of a pixel, as a variance. A box with the side 1 has the variance 1/12, and Yu and
/// others (*Mip-Splatting*, 2023) use this rounded value.
const PIXEL: f32 = 0.1;

impl Renderer {
    /// Draws the blobs over nothing, and returns how many of them are in the picture.
    pub fn draw(&mut self, blobs: &[Blob], camera: &Camera, style: Style) -> usize {
        self.pixels.clear();
        self.pixels
            .resize(camera.width * camera.height, [0.0, 0.0, 0.0, 1.0]);
        self.brushes.clear();
        let brushes = blobs.iter().filter_map(|b| Brush::new(b, camera, style));
        self.brushes.extend(brushes);

        self.depths.clear();
        let depths = self.brushes.iter().map(|brush| brush.splat.depth);
        self.depths.extend(depths);
        if style.sorted {
            sort_by_depth(&self.depths, &mut self.order, &mut self.buffer);
        } else {
            self.order.clear();
            self.order.extend(0..self.brushes.len() as u32);
        }
        for &i in &self.order {
            let brush = &self.brushes[i as usize];
            let size = [camera.width, camera.height];
            blend(&mut self.pixels, size, brush, style.solid);
        }
        self.brushes.len()
    }

    /// The picture, row by row from the top. Each pixel has red, green and blue, already multiplied
    /// by how much the blobs cover, and the part of the background that is still visible.
    #[must_use]
    pub fn pixels(&self) -> &[[f32; 4]] {
        &self.pixels
    }

    /// The places of the drawn blobs in the order of the last picture, first the nearest one.
    /// They count only the blobs that are in the picture.
    #[must_use]
    pub fn order(&self) -> &[u32] {
        &self.order
    }
}

/// Makes an ellipse a little wider, so that it never falls between two pixels. The second result
/// says how much fainter it must get: its area before, divided by its area after.
///
/// This is the 2D filter of Mip-Splatting. Without it, tiny blobs flicker. A blob
/// without any size gets the factor 0.
fn widen([xx, xy, yy]: [f32; 3]) -> ([f32; 3], f32) {
    let area = |xx: f32, yy: f32| (xx * yy - xy * xy).max(0.0).sqrt();
    let wide = [xx + PIXEL, xy, yy + PIXEL];
    (wide, area(xx, yy) / area(wide[0], wide[2]))
}

/// The square of the distance, in standard deviations, where a blob with this opacity gets
/// invisible: the solution of opacity · e^(−d²/2) = 1/255.
fn square_reach(opacity: f32) -> f32 {
    2.0 * (opacity / VISIBLE).ln()
}

/// Puts the numbers from 0 to the length of `depths` into `order`, first the one with the smallest
/// depth.
///
/// Each depth becomes a whole number in the high bits, and its place in the list goes into the low
/// bits. So a plain [`radix_sort`] of 32-bit numbers moves both together. With 8000 blobs, there
/// are 19 bits for the depth, so blobs closer together than 1/500 000 of the whole depth can end up
/// in the wrong order. The buffer is scratch space.
///
/// # Panics
///
/// If there are more than 2²⁴ depths.
///
/// # Examples
///
/// ```
/// use algorithms::rendering::gaussian_splatting::sort_by_depth;
///
/// let mut order = Vec::new();
/// sort_by_depth(&[3.0, 1.0, 2.0], &mut order, &mut Vec::new());
/// assert_eq!(order, [1, 2, 0]);
/// ```
pub fn sort_by_depth(depths: &[f32], order: &mut Vec<u32>, buffer: &mut Vec<u32>) {
    assert!(depths.len() <= 1 << 24, "too many blobs");
    let bits = usize::BITS - depths.len().leading_zeros();
    let steps = u32::MAX >> bits;
    let low = depths.iter().copied().fold(f32::INFINITY, f32::min);
    let high = depths.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let scale = steps as f32 / (high - low).max(f32::MIN_POSITIVE);
    order.clear();
    order.extend(depths.iter().zip(0..).map(|(depth, place)| {
        // The rounding of f32 can lead to one step too many.
        let step = ((depth - low) * scale) as u32;
        (step.min(steps) << bits) | place
    }));
    radix_sort(order, buffer);
    let mask = (1 << bits) - 1;
    order.iter_mut().for_each(|key| *key &= mask);
}

/// Blends one ellipse behind everything that is in the picture already.
///
/// This is formula 3 of the paper: each blob adds its color, times its opacity at this pixel, times
/// the light that the blobs in front of it have let through.
fn blend(pixels: &mut [[f32; 4]], size: [usize; 2], brush: &Brush, solid: bool) {
    let Brush {
        splat,
        color: [r, g, b],
        opacity,
        reach,
    } = brush;
    let Some(footprint) = Footprint::new(splat.center, splat.covariance, *reach, size) else {
        return;
    };
    for row in footprint.rows() {
        let (mut weight, mut factor) = (opacity * row.weight, row.factor);
        for pixel in &mut pixels[row.pixels] {
            let light = pixel[3];
            // Behind a solid part of the picture, nothing is visible any more.
            if light > 0.5 * VISIBLE {
                let part = light * if solid { 1.0 } else { weight };
                pixel[0] += part * r;
                pixel[1] += part * g;
                pixel[2] += part * b;
                pixel[3] = light - part;
            }
            weight *= factor;
            factor *= footprint.change;
        }
    }
}

/// The pixels that an ellipse covers, with the values of its Gaussian.
///
/// In one row, a Gaussian in 2D is a Gaussian in x. Its middle moves from row to row, and its
/// variance stays the same. From one pixel to the next, it changes by a factor, and this factor
/// changes by a constant factor. So two multiplications for each pixel replace the exponential
/// function.
#[derive(Debug, Clone, Copy)]
pub(super) struct Footprint {
    center: [f32; 2],
    reach: f32,
    /// The variance in y, and the variance in x inside of one row.
    variances: [f32; 2],
    /// How far the middle of a row moves to the right from one row to the next.
    slope: f32,
    size: [usize; 2],
    /// The constant factor.
    pub change: f32,
}

/// The covered pixels in one row of the picture.
pub(super) struct Row {
    /// Their places in the list of all pixels.
    pub pixels: Range<usize>,
    /// The value at the first pixel. In the middle of the ellipse, the value is 1.
    pub weight: f32,
    /// Leads from the value of the first pixel to the second one.
    pub factor: f32,
}

impl Footprint {
    /// The ellipse ends at `reach`, the square of the distance in standard deviations. Nothing if
    /// the ellipse has no area.
    #[inline]
    pub fn new(
        center: [f32; 2],
        [xx, xy, yy]: [f32; 3],
        reach: f32,
        size: [usize; 2],
    ) -> Option<Self> {
        let slope = xy / yy;
        let inside = xx - slope * xy;
        (yy > 0.0 && inside > 0.0).then(|| Self {
            center,
            reach,
            variances: [yy, inside],
            slope,
            size,
            change: quick_exp(-1.0 / inside),
        })
    }

    /// Goes through all rows from the top.
    #[inline]
    pub fn rows(&self) -> impl Iterator<Item = Row> + use<> {
        let Self {
            center: [cx, cy],
            reach,
            variances: [yy, inside],
            slope,
            size: [width, height],
            ..
        } = *self;
        let half = (reach * yy).sqrt();
        whole_pixels(cy - half, cy + half, height).map(move |row| {
            let dy = row as f32 + 0.5 - cy;
            let from_y = dy * dy / yy;
            let middle = cx + slope * dy;
            let half = ((reach - from_y).max(0.0) * inside).sqrt();
            let columns = whole_pixels(middle - half, middle + half, width);
            let dx = columns.start as f32 + 0.5 - middle;
            Row {
                pixels: row * width + columns.start..row * width + columns.end,
                weight: quick_exp(-0.5 * (from_y + dx * dx / inside)),
                factor: quick_exp(-(dx + 0.5) / inside),
            }
        })
    }
}

/// The pixels whose middle lies between two places, and inside of the picture.
#[inline]
fn whole_pixels(from: f32, to: f32, size: usize) -> Range<usize> {
    // The conversion to usize turns negative numbers into 0.
    let end = ((to + 0.5) as usize).min(size);
    ((from + 0.5) as usize).min(end)..end
}

/// Writes a picture as red, green, blue and full opacity from 0 to 255, over a background.
pub fn to_bytes(pixels: &[[f32; 4]], background: [f32; 3], bytes: &mut Vec<u8>) {
    let byte = |own: f32, light: f32, behind: f32| (255.0 * (own + light * behind) + 0.5) as u8;
    let [red, green, blue] = background;
    bytes.resize(4 * pixels.len(), 0);
    for (bytes, [r, g, b, light]) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
        *bytes = [
            byte(*r, *light, red),
            byte(*g, *light, green),
            byte(*b, *light, blue),
            255,
        ];
    }
}

/// e to the power of x, for x from −80 to 80. The result is off by less than 0.01%.
///
/// The function of the standard library is exact, but slow in the browser. This one uses the format
/// of an `f32`: a power of 2 only changes the bits of its exponent. The first terms of the Taylor
/// series do the part between two powers of 2.
#[inline]
fn quick_exp(x: f32) -> f32 {
    let power = std::f32::consts::LOG2_E * x.clamp(-80.0, 80.0);
    let whole = (power + 0.5).floor();
    let rest = std::f32::consts::LN_2 * (power - whole);
    let part = 1.0 + rest * (1.0 + rest * (0.5 + rest * (1.0 / 6.0 + rest * (1.0 / 24.0))));
    f32::from_bits(((whole as i32 + 127) << 23) as u32) * part
}
