//! Smooth randomness for clouds, stone and mountains.
//!
//! Every function here gives the same number for the same place and `seed`, without storing
//! anything. It gets its random numbers from a [hash](https://en.wikipedia.org/wiki/Hash_function)
//! of the corners of a grid, so the picture may be as large as you like.
//!
//! Sources: K. Perlin, *Improving Noise*, 2002; S. Gustavson, *Simplex noise demystified*, 2005;
//! S. Worley, *A Cellular Texture Basis Function*, 1996; F. K. Musgrave in *Texturing and
//! Modeling*, 2003, about layers and ridges; K. Perlin, *An Image Synthesizer*, 1985, about marble;
//! A. Lagae and others, *Procedural Noise using Sparse Gabor Convolution*, 2009, about stripes.

use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2, TAU};

/// The kinds of noise that [`noise`] knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseKind {
    /// [`value_noise`]: random heights.
    Value,
    /// [`perlin_noise`]: random slopes.
    Perlin,
    /// [`simplex_noise`]: random slopes on triangles.
    Simplex,
    /// [`worley_noise`]: distance to the closest point.
    Cells,
    /// [`worley_noise`]: how much farther the second point is.
    Cracks,
    /// [`layers`] of Perlin noise.
    Layers,
    /// [`ridges`] of Perlin noise.
    Ridges,
    /// [`Layers`](Self::Layers), pushed around by other layers.
    Warped,
    /// A random number for each tiny square, so that neighbors have nothing in common.
    Snow,
    /// [`billows`] of Perlin noise.
    Billows,
    /// Straight waves, pushed around by [`billows`].
    Marble,
    /// Rings around a line, pushed around by [`layers`].
    Wood,
    /// [`block_noise`]: how much farther the second point is.
    Blocks,
    /// [`stripe_noise`]: many small pieces of a wave.
    Stripes,
    /// [`voronoi_smooth`]: Voronoi distance with smooth polynomial-exp blending between cells.
    VoronoiSmooth,
    /// [`caustics_noise`]: sharp underwater caustic web from dual-layer cellular ridges.
    Caustics,
    /// [`curl_noise_magnitude`]: magnitude of the divergence-free 2D curl flow.
    Curl,
    /// [`alligator_noise`]: layered cellular ridges useful for rock, bark, and rugged terrain.
    Alligator,
    /// [`hex_noise`]: hexagonal tiling distance to edge.
    HexCells,
    /// [`tileable_fbm`]: seamlessly periodic fractal Brownian motion with zero edge seams.
    Tileable,
}

/// Mixes the numbers of a corner so well that neighbors have nothing in common.
const fn hash(x: i64, y: i64, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393);
    h = h.wrapping_add((y as u32).wrapping_mul(668_265_263));
    h = h.wrapping_add(seed.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 15)).wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(3_266_489_917);
    h ^ (h >> 16)
}

/// A random number from 0 to 1 for a corner of the grid.
fn random(x: i64, y: i64, seed: u32) -> f64 {
    f64::from(hash(x, y, seed)) / f64::from(u32::MAX)
}

/// The height at `(dx, dy)` from a corner, on a plane through the corner with a random slope.
fn slope(x: i64, y: i64, dx: f64, dy: f64, seed: u32) -> f64 {
    const D: f64 = FRAC_1_SQRT_2;
    const WAYS: [(f64, f64); 8] = [
        (1.0, 0.0),
        (D, D),
        (0.0, 1.0),
        (-D, D),
        (-1.0, 0.0),
        (-D, -D),
        (0.0, -1.0),
        (D, -D),
    ];
    let (sx, sy) = WAYS[(hash(x, y, seed) >> 29) as usize];
    sx * dx + sy * dy
}

/// From 0 to 1 without a corner or a sudden bend at the ends: `6t⁵ − 15t⁴ + 10t³`.
#[must_use]
pub fn smooth_step(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn between(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Mixes what `corner(x, y, dx, dy)` says at the four corners of the square around a place.
fn mix_corners(x: f64, y: f64, corner: impl Fn(i64, i64, f64, f64) -> f64) -> f64 {
    let (left, top) = (x.floor(), y.floor());
    let (dx, dy) = (x - left, y - top);
    let (i, j) = (left as i64, top as i64);
    let row = |b: i64| {
        let dy = dy - b as f64;
        between(
            corner(i, j + b, dx, dy),
            corner(i + 1, j + b, dx - 1.0, dy),
            smooth_step(dx),
        )
    };
    between(row(0), row(1), smooth_step(dy))
}

/// Random heights at the corners of a grid with a smooth way between them, from 0 to 1.
#[must_use]
pub fn value_noise(x: f64, y: f64, seed: u32) -> f64 {
    mix_corners(x, y, |i, j, _, _| random(i, j, seed))
}

/// Random slopes at the corners of a grid, where the height is zero. From −1 to 1.
#[must_use]
pub fn perlin_noise(x: f64, y: f64, seed: u32) -> f64 {
    // The middle of a square is the farthest from all corners, at a distance of 1 / √2.
    SQRT_2 * mix_corners(x, y, |i, j, dx, dy| slope(i, j, dx, dy, seed))
}

/// Like [`perlin_noise`], but on triangles. Only three corners count, and no direction stands out.
#[must_use]
pub fn simplex_noise(x: f64, y: f64, seed: u32) -> f64 {
    // Pushing the plane along its diagonal turns squares into pairs of equal triangles.
    const PUSH: f64 = 0.366_025_403_784_438_6; // (√3 − 1) / 2
    const PULL: f64 = 0.211_324_865_405_187_13; // (3 − √3) / 6
    // The largest possible sum of the three corners is 1 / 99.204.
    const SCALE: f64 = 99.204;

    let push = (x + y) * PUSH;
    let (i, j) = ((x + push).floor(), (y + push).floor());
    let pull = (i + j) * PULL;
    let (dx, dy) = (x - (i - pull), y - (j - pull));
    let corner = |a: i64, b: i64| {
        let back = (a + b) as f64 * PULL;
        let (dx, dy) = (dx - a as f64 + back, dy - b as f64 + back);
        let reach = (0.5 - dx * dx - dy * dy).max(0.0);
        reach.powi(4) * slope(i as i64 + a, j as i64 + b, dx, dy, seed)
    };
    let middle = if dx > dy { corner(1, 0) } else { corner(0, 1) };
    SCALE * (corner(0, 0) + middle + corner(1, 1))
}

/// Distances to the closest and to the second closest point, with one random point in each square.
#[must_use]
pub fn worley_noise(x: f64, y: f64, seed: u32) -> (f64, f64) {
    closest_two(x, y, seed, f64::hypot)
}

/// Like [`worley_noise`], but the distance is the larger one of both directions, across and along.
/// All places with the same distance to a point form a square around it.
#[must_use]
pub fn block_noise(x: f64, y: f64, seed: u32) -> (f64, f64) {
    closest_two(x, y, seed, |dx, dy| dx.abs().max(dy.abs()))
}

fn closest_two(x: f64, y: f64, seed: u32, distance: impl Fn(f64, f64) -> f64) -> (f64, f64) {
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    let (mut first, mut second) = (f64::INFINITY, f64::INFINITY);
    // The point of a neighbor is at most 1.81 away, and squares three steps away start at 2.
    for b in j - 2..=j + 2 {
        for a in i - 2..=i + 2 {
            let px = a as f64 + random(a, b, seed);
            let py = b as f64 + random(a, b, seed ^ 0x5bd1_e995);
            let d = distance(px - x, py - y);
            if d < first {
                (first, second) = (d, first);
            } else if d < second {
                second = d;
            }
        }
    }
    (first, second)
}

/// Many small pieces of a wave at random places, some of them upside down.
///
/// Each piece fades out at the distance 1. `mix` from 0 to 1 says how much the directions of the
/// waves differ: 0 gives stripes, and 1 gives waves in every direction. The result is mostly
/// between −1 and 1, and cut off there.
///
/// The paper lets the waves fade out as a bell curve. The one here reaches zero, so nothing jumps.
#[must_use]
pub fn stripe_noise(x: f64, y: f64, seed: u32, mix: f64) -> f64 {
    const PIECES: u32 = 4;
    /// Waves on the way from one side of a square to the other.
    const WAVES: f64 = 2.5;
    /// The direction in which all waves go when `mix` is zero.
    const WAY: f64 = 0.5;
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    let mut sum = 0.0;
    for b in j - 1..=j + 1 {
        for a in i - 1..=i + 1 {
            for piece in 0..PIECES {
                let chance =
                    |which: u32| random(a, b, seed.wrapping_add(101 * (4 * piece + which)));
                let (dx, dy) = (x - a as f64 - chance(0), y - b as f64 - chance(1));
                let near = 1.0 - dx * dx - dy * dy;
                if near > 0.0 {
                    let (sin, cos) = (WAY + mix * PI * (chance(2) - 0.5)).sin_cos();
                    let strength = 2.0 * chance(3) - 1.0;
                    sum += strength * near.powi(3) * (TAU * WAVES * (cos * dx + sin * dy)).cos();
                }
            }
        }
    }
    // The strengths have the variance 1/3, half of the wave's square is left on average, and the
    // square of the fading adds up to π/7. About one place in 20 is above twice the usual size.
    let usual = (f64::from(PIECES) / 3.0 * 0.5 * PI / 7.0).sqrt();
    (sum / (2.0 * usual)).clamp(-1.0, 1.0)
}

/// Adds up `count` pictures of `part`. Each has details of half the size and `gain` times the
/// strength of the one before. The sum is divided by the sum of all strengths.
fn add_layers(count: u32, gain: f64, part: impl Fn(f64, u32) -> f64) -> f64 {
    let (mut sum, mut all) = (0.0, 0.0);
    let (mut strength, mut detail) = (1.0, 1.0);
    for layer in 0..count.max(1) {
        sum += strength * part(detail, layer.wrapping_mul(7919));
        all += strength;
        strength *= gain;
        // Perlin noise is zero at each corner. With exactly 2, the corners of all layers meet.
        detail *= 2.03;
    }
    sum / all
}

/// Layers of [`perlin_noise`], from large hills to small stones. From −1 to 1.
///
/// Its usual name is fractal Brownian motion, or fBm.
#[must_use]
pub fn layers(x: f64, y: f64, seed: u32, count: u32, gain: f64) -> f64 {
    add_layers(count, gain, |f, s| {
        perlin_noise(x * f, y * f, seed.wrapping_add(s))
    })
}

/// Layers of [`perlin_noise`] folded at zero, which gives sharp ridges. From 0 to 1.
#[must_use]
pub fn ridges(x: f64, y: f64, seed: u32, count: u32, gain: f64) -> f64 {
    add_layers(count, gain, |f, s| {
        (1.0 - perlin_noise(x * f, y * f, seed.wrapping_add(s)).abs()).powi(2)
    })
}

/// Layers of [`perlin_noise`] folded at zero to the other side, which gives round lumps with sharp
/// valleys between them. From 0 to 1. Its usual name is turbulence.
#[must_use]
pub fn billows(x: f64, y: f64, seed: u32, count: u32, gain: f64) -> f64 {
    add_layers(count, gain, |f, s| {
        perlin_noise(x * f, y * f, seed.wrapping_add(s)).abs()
    })
}

/// Smooth Voronoi cell distance using exponential soft-min blending (Inigo Quilez), from 0 to 1.
#[must_use]
pub fn voronoi_smooth(x: f64, y: f64, seed: u32, smoothness: f64) -> f64 {
    let k = smoothness.max(0.05) * 8.0;
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    let mut sum = 0.0;
    for b in j - 2..=j + 2 {
        for a in i - 2..=i + 2 {
            let px = a as f64 + random(a, b, seed);
            let py = b as f64 + random(a, b, seed ^ 0x5bd1_e995);
            let d = (px - x).hypot(py - y);
            sum += (-k * d).exp();
        }
    }
    if sum > 1e-12 {
        (-(sum.ln()) / k).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// Underwater caustic light web formed by raising dual offset Worley distances to a sharp power.
#[must_use]
pub fn caustics_noise(x: f64, y: f64, seed: u32) -> f64 {
    let a = worley_noise(x, y, seed).0;
    let b = worley_noise(x * 1.37 + 3.1, y * 1.37 - 1.7, seed ^ 0x9e37_79b9).0;
    let web = (0.5 * (a + b)).clamp(0.0, 1.0);
    web.powf(2.6).clamp(0.0, 1.0)
}

/// Speed magnitude of a 2D divergence-free curl field derived from finite differences of Perlin noise.
#[must_use]
pub fn curl_noise_magnitude(x: f64, y: f64, seed: u32) -> f64 {
    const E: f64 = 0.02;
    let dy = (perlin_noise(x, y + E, seed) - perlin_noise(x, y - E, seed)) / (2.0 * E);
    let dx = (perlin_noise(x + E, y, seed) - perlin_noise(x - E, y, seed)) / (2.0 * E);
    // Curl of scalar potential psi is (dpsi/dy, -dpsi/dx).
    (dy.hypot(dx) * 0.28).clamp(0.0, 1.0)
}

/// Layered cellular ridges (`F2 - F1` folded across octaves), suited for stone, bark, and cracked soil.
#[must_use]
pub fn alligator_noise(x: f64, y: f64, seed: u32, count: u32, gain: f64) -> f64 {
    add_layers(count, gain, |f, s| {
        let (first, second) = worley_noise(x * f, y * f, seed.wrapping_add(s));
        (second - first).clamp(0.0, 1.0)
    })
}

/// Hexagonal grid edge distance in `[0, 1]`, modulated slightly by a per-hex hash value.
#[must_use]
pub fn hex_noise(x: f64, y: f64, seed: u32) -> f64 {
    const S_Y: f64 = 1.732_050_807_568_877_2; // sqrt(3)
    let px = x;
    let py = y;
    // Two offset rectangular lattices tile the plane into regular hexagons.
    let (ax, ay) = ((px).rem_euclid(1.0) - 0.5, (py).rem_euclid(S_Y) - 0.5 * S_Y);
    let (bx, by) = (
        (px + 0.5).rem_euclid(1.0) - 0.5,
        (py + 0.5 * S_Y).rem_euclid(S_Y) - 0.5 * S_Y,
    );
    let da = ax * ax + ay * ay;
    let db = bx * bx + by * by;
    let (gx, gy, cell_x, cell_y) = if da < db {
        (ax, ay, px.floor() as i64, (py / S_Y).floor() as i64 * 2)
    } else {
        (
            bx,
            by,
            (px + 0.5).floor() as i64,
            ((py + 0.5 * S_Y) / S_Y).floor() as i64 * 2 + 1,
        )
    };
    let hx = gx.abs();
    let hy = gy.abs();
    // Distance to nearest hexagon edge (flat-top orientation, inradius = 0.5).
    let edge = 0.5 - hx.max(hx * 0.5 + hy * (0.5 * S_Y));
    let shade = 0.65 + 0.35 * random(cell_x, cell_y, seed);
    (edge * 2.0 * shade).clamp(0.0, 1.0)
}

/// Seamless periodic 2D Perlin noise whose corner hashes wrap modulo `period` in both axes.
#[must_use]
pub fn tileable_perlin(x: f64, y: f64, period: i64, seed: u32) -> f64 {
    let p = period.max(1);
    let (left, top) = (x.floor(), y.floor());
    let (dx, dy) = (x - left, y - top);
    let (i, j) = (left as i64, top as i64);
    let wrap = |v: i64| v.rem_euclid(p);
    let row = |b: i64| {
        let dy = dy - b as f64;
        between(
            slope(wrap(i), wrap(j + b), dx, dy, seed),
            slope(wrap(i + 1), wrap(j + b), dx - 1.0, dy, seed),
            smooth_step(dx),
        )
    };
    SQRT_2 * between(row(0), row(1), smooth_step(dy))
}

/// Seamlessly tileable fractal Brownian motion with integer octave frequencies modulo `period`.
#[must_use]
pub fn tileable_fbm(x: f64, y: f64, period: i64, seed: u32, count: u32, gain: f64) -> f64 {
    let p = period.max(1);
    let (mut sum, mut all) = (0.0, 0.0);
    let (mut strength, mut freq) = (1.0, 1i64);
    for layer in 0..count.max(1) {
        let f = freq as f64;
        sum += strength
            * tileable_perlin(
                x * f,
                y * f,
                p * freq,
                seed.wrapping_add(layer.wrapping_mul(7919)),
            );
        all += strength;
        strength *= gain;
        freq = freq.saturating_mul(2);
    }
    (0.5 + 0.5 * sum / all).clamp(0.0, 1.0)
}

/// How to build the noise of [`noise`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recipe {
    /// Which noise.
    pub kind: NoiseKind,
    /// Another number gives another picture.
    pub seed: u32,
    /// Number of layers, for the kinds that have some.
    pub layers: u32,
    /// Strength of each layer compared to the one before, from 0 to 1.
    pub gain: f64,
    /// How far [`NoiseKind::Warped`], [`NoiseKind::Marble`] and [`NoiseKind::Wood`] push each place,
    /// in squares of the grid. For [`NoiseKind::Stripes`], how much the directions differ, up to 1.
    pub warp: f64,
}

/// Any [`NoiseKind`] as a brightness or height from 0 to 1.
#[must_use]
pub fn noise(recipe: &Recipe, x: f64, y: f64) -> f64 {
    let Recipe {
        kind,
        seed,
        layers: count,
        gain,
        warp,
    } = *recipe;
    let signed = match kind {
        NoiseKind::Value => return value_noise(x, y, seed),
        NoiseKind::Cells => return worley_noise(x, y, seed).0.min(1.0),
        NoiseKind::Cracks => {
            let (first, second) = worley_noise(x, y, seed);
            return (second - first).min(1.0);
        }
        NoiseKind::Ridges => return ridges(x, y, seed, count, gain),
        NoiseKind::Billows => return billows(x, y, seed, count, gain),
        NoiseKind::Snow => {
            const FINE: f64 = 40.0;
            return random((x * FINE).floor() as i64, (y * FINE).floor() as i64, seed);
        }
        NoiseKind::Blocks => {
            let (first, second) = block_noise(x, y, seed);
            return (second - first).min(1.0);
        }
        NoiseKind::Wood => {
            // A trunk that lies almost along the picture, so that the cut shows long ovals.
            let rings = (0.35 * x - 1.3).hypot(1.6 * y - 4.1);
            let place = (2.0 * rings + warp * layers(x, y, seed, count, gain)).rem_euclid(1.0);
            // A tree grows fast in spring and slowly in summer: bright first, then darker.
            const SPRING: f64 = 0.8;
            return if place < SPRING {
                1.0 - place / SPRING
            } else {
                (place - SPRING) / (1.0 - SPRING)
            };
        }
        NoiseKind::Marble => {
            // Lines at an angle, bent by the lumps.
            (TAU * (0.4 * x + 0.25 * y + warp * billows(x, y, seed, count, gain))).sin()
        }
        NoiseKind::Stripes => stripe_noise(x, y, seed, warp.clamp(0.0, 1.0)),
        NoiseKind::VoronoiSmooth => return voronoi_smooth(x, y, seed, warp.clamp(0.1, 4.0)),
        NoiseKind::Caustics => return caustics_noise(x, y, seed),
        NoiseKind::Curl => return curl_noise_magnitude(x, y, seed),
        NoiseKind::Alligator => return alligator_noise(x, y, seed, count, gain),
        NoiseKind::HexCells => return hex_noise(x, y, seed),
        NoiseKind::Tileable => return tileable_fbm(x, y, 4, seed, count, gain),
        NoiseKind::Perlin => perlin_noise(x, y, seed),
        NoiseKind::Simplex => simplex_noise(x, y, seed),
        NoiseKind::Layers => layers(x, y, seed, count, gain),
        NoiseKind::Warped => {
            let push = |way: u32| warp * layers(x, y, seed.wrapping_add(way), count, gain);
            layers(x + push(1009), y + push(2003), seed, count, gain)
        }
    };
    0.5 + 0.5 * signed
}

/// Noise along a line from random heights or random slopes at whole numbers.
///
/// With `slopes`, the numbers are how steep the line is at each point, and its height there is
/// zero. Otherwise, they are the heights. Places outside of the points get the value of the end.
///
/// ```
/// use algorithms::images::noise::line_noise;
///
/// assert_eq!(line_noise(&[0.0, 1.0], 0.5, false), 0.5);
/// // Up from the left and up to the right: both meet at zero.
/// assert_eq!(line_noise(&[1.0, 1.0], 0.5, true), 0.0);
/// // Up from the left and down to the right: a hill.
/// assert_eq!(line_noise(&[1.0, -1.0], 0.5, true), 0.5);
/// ```
#[must_use]
pub fn line_noise(points: &[f64], x: f64, slopes: bool) -> f64 {
    let Some(last) = points.len().checked_sub(1) else {
        return 0.0;
    };
    let x = x.clamp(0.0, last as f64);
    let left = (x as usize).min(last.saturating_sub(1));
    let t = x - left as f64;
    let (a, b) = (points[left], points[(left + 1).min(last)]);
    if slopes {
        between(a * t, b * (t - 1.0), smooth_step(t))
    } else {
        between(a, b, smooth_step(t))
    }
}
