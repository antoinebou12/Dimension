//! A small floating island made of soft blobs, to try out the renderer without any download.
//!
//! Real scenes come from photos: a program moves millions of blobs until they look like the photos,
//! as the module `splat_fitting` does it with one picture. Here, code puts the blobs in
//! place. Flat ones cover the surfaces like scales, long ones become blades of grass and branches,
//! and the light of the sun is part of their color.

use super::gaussian_splatting::Blob;
use super::vector::{Vec3, vec3};
use crate::more_statistic::Pcg32;
use crate::more_statistic::distributions::normal;
use std::f64::consts::TAU;

const UP: Vec3 = vec3(0.0, 1.0, 0.0);
/// The way to the sun.
const SUN: Vec3 = vec3(0.55, 0.72, 0.42);
const RADIUS: f64 = 1.75;
const POND: Vec3 = vec3(0.45, 0.0, 0.85);
const TREE: Vec3 = vec3(-0.65, 0.1, -0.3);
const CROWN: Vec3 = vec3(-0.62, 1.68, -0.27);
const HOUSE: Vec3 = vec3(0.78, 0.12, -0.55);

/// An island with a tree, a house and a pond: about 9000 blobs around the origin, 2 units in every
/// direction. The same blobs every time.
///
/// # Examples
///
/// ```
/// let blobs = algorithms::rendering::splat_scene::island();
/// assert!((7000..12_000).contains(&blobs.len()));
/// ```
#[must_use]
pub fn island() -> Vec<Blob> {
    let mut painter = Painter {
        random: Pcg32::new(11),
        blobs: Vec::new(),
    };
    painter.ground();
    painter.rock();
    painter.pond();
    painter.house();
    let trunk = TREE - UP * 0.1;
    painter.branch(trunk, UP, 0.9, 0.085, 3);
    painter.crown();
    for (x, z, size) in [
        (-0.35, 1.2, 0.15),
        (-0.17, 1.36, 0.09),
        (1.38, 0.42, 0.12),
        (-1.25, 0.62, 0.11),
    ] {
        painter.stone(vec3(x, height(x, z), z), size);
    }
    painter.blobs
}

/// The height of the ground: a gentle hill, with a hollow for the pond.
fn height(x: f64, z: f64) -> f64 {
    let far = x.hypot(z) / RADIUS;
    let hill = 0.14 * (1.0 - far * far) + 0.03 * (3.0 * x).sin() * (2.6 * z + 1.0).cos();
    hill - 0.22 * in_pond(x, z)
}

/// 1 in the middle of the pond, 0 outside, with a soft border.
fn in_pond(x: f64, z: f64) -> f64 {
    let far = ((x - POND.x) / 0.72).hypot((z - POND.z) / 0.5);
    smooth((1.15 - far) / 0.35)
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn blend(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// How much sun reaches a point under the tree. The crown is a ball, with a soft shadow.
fn sunlight(point: Vec3) -> f64 {
    let way = CROWN - point;
    let sun = SUN.unit();
    let along = way.dot(sun);
    if along < 0.0 {
        return 1.0;
    }
    let miss = (way - sun * along).length();
    smooth((miss - 0.35) / 0.6)
}

struct Painter {
    random: Pcg32,
    blobs: Vec<Blob>,
}

impl Painter {
    /// A number between −`size` and `size`.
    fn around(&mut self, size: f64) -> f64 {
        size * (2.0 * self.random.unit() - 1.0)
    }

    fn direction(&mut self) -> Vec3 {
        let [x, y, z] = [0; 3].map(|_| normal(&mut self.random, 0.0, 1.0));
        vec3(x, y, z).unit()
    }

    /// Adds a blob whose second axis points along `axis`.
    fn blob(&mut self, center: Vec3, axis: Vec3, size: [f64; 3], color: Vec3, opacity: f64) {
        // The shortest turn from (0, 1, 0) to the axis. Straight down, any half turn is right.
        let axis = axis.unit();
        let turn = if axis.y < -0.9999 {
            [0.0, 1.0, 0.0, 0.0]
        } else {
            [1.0 + axis.y, axis.z, 0.0, -axis.x]
        };
        self.blobs.push(Blob {
            center: <[f64; 3]>::from(center).map(|v| v as f32),
            size: size.map(|v| v as f32),
            turn: turn.map(|v| v as f32),
            color: <[f64; 3]>::from(color).map(|v| v.clamp(0.0, 1.0) as f32),
            opacity: opacity as f32,
        });
    }

    /// A flat scale of a surface. The light depends on the angle to the sun, and a little chance
    /// makes neighbors differ.
    fn scale(&mut self, center: Vec3, normal: Vec3, size: f64, color: Vec3) {
        let normal = (normal.unit() + self.direction() * 0.12).unit();
        let sun = normal.dot(SUN.unit()).max(0.0) * sunlight(center);
        let sky = 0.5 + 0.5 * normal.y;
        let light = vec3(0.46, 0.48, 0.53) * (0.7 + 0.3 * sky) + vec3(0.72, 0.66, 0.54) * sun;
        let own = 1.0 + self.around(0.1);
        self.blob(
            center,
            normal,
            [size, 0.12 * size, size],
            color * light * own,
            0.93,
        );
    }

    fn ground(&mut self) {
        // Points on a spiral with the golden angle cover a disc evenly.
        let count = 1700;
        for i in 0..count {
            let far = RADIUS * ((f64::from(i) + 0.5) / f64::from(count)).sqrt();
            let angle = 2.399_963 * f64::from(i);
            let (x, z) = (far * angle.cos(), far * angle.sin());
            let up = vec3(
                height(x - 0.02, z) - height(x + 0.02, z),
                0.04,
                height(x, z - 0.02) - height(x, z + 0.02),
            );
            let patch = 0.5 + 0.5 * (2.3 * x + 1.0).sin() * (3.1 * z).cos();
            let grass = blend(vec3(0.36, 0.62, 0.2), vec3(0.56, 0.72, 0.26), patch);
            let color = blend(grass, vec3(0.86, 0.76, 0.52), 1.6 * in_pond(x, z));
            let at = vec3(x, height(x, z), z);
            self.scale(at, up, 0.042, color);
            // Not on the sand, and not in the house.
            let free =
                in_pond(x, z) < 0.05 && ((x - HOUSE.x).abs() > 0.45 || (z - HOUSE.z).abs() > 0.36);
            if free && self.random.unit() < 0.62 {
                let lean = UP + vec3(self.around(0.35), 0.0, self.around(0.35));
                let long = 0.03 + 0.03 * self.random.unit();
                let own = 0.75 + 0.5 * self.random.unit();
                let light = 0.55 + 0.6 * sunlight(at);
                self.blob(
                    at + UP * long,
                    lean,
                    [0.007, long, 0.007],
                    grass * (own * light),
                    0.9,
                );
            }
        }
    }

    /// The side of the island, which gets thin toward the bottom.
    fn rock(&mut self) {
        let rows = 18;
        for row in 0..rows {
            let down = (f64::from(row) + 0.5) / f64::from(rows);
            let narrow = (1.0 - down * down).powf(0.8) * (1.0 - 0.45 * down);
            let count = (88.0 * narrow) as u32 + 5;
            for i in 0..count {
                let angle = TAU * (f64::from(i) + 0.5 * f64::from(row % 2)) / f64::from(count);
                let bumps = 0.07 * (5.0 * angle + 6.0 * down).sin()
                    + 0.05 * (9.0 * angle - 8.0 * down).cos();
                let far = RADIUS * narrow * (1.0 + bumps * smooth(4.0 * down));
                let out = vec3(angle.cos(), 0.0, angle.sin());
                let layer = (17.0 * down + 0.8 * (3.0 * angle).sin()).sin();
                let earth = blend(vec3(0.6, 0.42, 0.28), vec3(0.72, 0.65, 0.58), 3.0 * down);
                self.scale(
                    out * far - UP * (0.02 + 1.3 * down),
                    out - UP * (0.2 + 0.9 * down),
                    0.064,
                    earth * (1.0 + 0.14 * layer),
                );
            }
        }
    }

    /// Large and clear blobs, so the sand below stays visible.
    fn pond(&mut self) {
        for i in 0..110 {
            let far = ((f64::from(i) + 0.5) / 110.0).sqrt();
            let angle = 2.399_963 * f64::from(i);
            let (x, z) = (
                POND.x + 0.7 * far * angle.cos(),
                POND.z + 0.48 * far * angle.sin(),
            );
            let own = 1.0 + self.around(0.08);
            let color = blend(vec3(0.12, 0.42, 0.62), vec3(0.3, 0.66, 0.76), far) * own;
            self.blob(vec3(x, 0.035, z), UP, [0.08, 0.004, 0.08], color, 0.42);
        }
        // The sun on small waves.
        for _ in 0..26 {
            let (x, z) = (POND.x + self.around(0.42), POND.z + self.around(0.26));
            self.blob(
                vec3(x, 0.045, z),
                UP,
                [0.035, 0.003, 0.006],
                vec3(1.0, 1.0, 0.96),
                0.75,
            );
        }
    }

    /// Covers a flat piece with scales. `color` gets the place, from 0 to 1 in both directions.
    fn panel(&mut self, corner: Vec3, u: Vec3, v: Vec3, color: impl Fn(f64, f64) -> Option<Vec3>) {
        let size = 0.036;
        let [across, along] = [u, v].map(|side| (side.length() / size).round().max(1.0));
        let normal = u.cross(v);
        for i in 0..(across * along) as u32 {
            let i = f64::from(i);
            let s = (i % across + 0.5) / across;
            let t = ((i / across).floor() + 0.5) / along;
            if let Some(color) = color(s, t) {
                self.scale(corner + u * s + v * t, normal, 0.55 * size, color);
            }
        }
    }

    fn house(&mut self) {
        let (half, deep, tall, roof) = (0.36, 0.27, 0.38, 0.3);
        let at = |x: f64, y: f64, z: f64| HOUSE + vec3(x, y, z);
        let wall = vec3(0.94, 0.88, 0.78);
        let wood = vec3(0.45, 0.28, 0.17);
        let glass = vec3(0.98, 0.78, 0.36);
        let window = |s: f64, t: f64, left: f64, right: f64| {
            let [s, t] = [(s - left) / (right - left), (t - 0.42) / 0.38];
            let inside = (0.0..1.0).contains(&s) && (0.0..1.0).contains(&t);
            let frame = !(0.12..0.88).contains(&s) || !(0.12..0.88).contains(&t);
            inside.then_some(if frame { wood } else { glass })
        };
        let up = UP * tall;
        let [x, z] = [vec3(2.0 * half, 0.0, 0.0), vec3(0.0, 0.0, 2.0 * deep)];
        // The front has a door between two windows.
        self.panel(at(-half, 0.0, deep), x, up, |s, t| {
            let door = ((0.41..0.59).contains(&s) && t < 0.72).then_some(wood);
            let windows = window(s, t, 0.1, 0.33).or(window(s, t, 0.67, 0.9));
            Some(door.or(windows).unwrap_or(wall))
        });
        self.panel(at(half, 0.0, -deep), x * -1.0, up, |s, t| {
            Some(window(s, t, 0.35, 0.65).unwrap_or(wall))
        });
        self.panel(at(half, 0.0, deep), z * -1.0, up, |s, t| {
            Some(window(s, t, 0.3, 0.7).unwrap_or(wall))
        });
        self.panel(at(-half, 0.0, -deep), z, up, |s, t| {
            Some(window(s, t, 0.3, 0.7).unwrap_or(wall))
        });
        // Two triangles below the roof.
        for (corner, side) in [(at(half, tall, deep), -1.0), (at(-half, tall, -deep), 1.0)] {
            self.panel(corner, z * side, UP * roof, |s, t| {
                ((s - 0.5).abs() < 0.5 * (1.0 - t)).then_some(wall)
            });
        }
        // The roof is a bit larger than the house, and has rows of tiles.
        let over = 0.07;
        let tiles = |s: f64, t: f64| {
            let row = (t * 9.0).floor();
            let light = if (t * 9.0).fract() < 0.3 { 0.72 } else { 1.0 };
            let column = (s * 14.0 + 0.5 * (row % 2.0)).fract();
            Some(vec3(0.82, 0.3, 0.2) * light * if column < 0.16 { 0.85 } else { 1.0 })
        };
        let ridge = roof + 0.02;
        let low = -over * roof / deep;
        for side in [1.0, -1.0] {
            let corner = at(-side * (half + over), tall + low, side * (deep + over));
            self.panel(
                corner,
                vec3(side * 2.0 * (half + over), 0.0, 0.0),
                vec3(0.0, ridge - low, -side * (deep + over)),
                tiles,
            );
        }
        // The chimney.
        for (dx, dz) in [(0.0, 0.05), (0.05, 0.0), (0.0, -0.05), (-0.05, 0.0)] {
            let out = vec3(dx, 0.0, dz);
            let side = out.cross(UP);
            let corner = at(0.2, tall + 0.14, -0.1) + out + side;
            self.panel(corner, side * -2.0, UP * 0.26, |_, _| {
                Some(vec3(0.62, 0.42, 0.36))
            });
        }
    }

    /// A branch out of long blobs, which splits into thinner ones.
    fn branch(&mut self, from: Vec3, way: Vec3, length: f64, radius: f64, level: u32) {
        let way = way.unit();
        let pieces = 4;
        let bend = self.direction() * 0.12;
        let mut at = from;
        let mut to = way;
        for i in 0..pieces {
            let step = length / f64::from(pieces);
            let middle = at + to * (0.5 * step);
            let thick = radius * (1.0 - 0.3 * f64::from(i) / f64::from(pieces));
            // Several strands around the middle, so that one side is in the sun.
            let (u, v) = to.frame();
            let strands = if level == 3 { 7 } else { 3 };
            for k in 0..strands {
                let angle = TAU * f64::from(k) / f64::from(strands) + self.around(0.3);
                let out = u * angle.cos() + v * angle.sin();
                let light = 0.55 + 0.75 * out.dot(SUN.unit()).max(0.0) + self.around(0.12);
                let along = to + self.direction() * 0.06;
                self.blob(
                    middle + out * (0.62 * thick),
                    along,
                    [0.42 * thick, 0.42 * step, 0.42 * thick],
                    vec3(0.42, 0.29, 0.2) * light,
                    0.95,
                );
            }
            at += to * step;
            to = (to + bend).unit();
        }
        if level > 0 {
            let (u, v) = to.frame();
            let start = TAU * self.random.unit();
            for k in 0..3 {
                let angle = start + TAU * f64::from(k) / 3.0 + self.around(0.4);
                let out = u * angle.cos() + v * angle.sin();
                let next = to + out * (0.65 + self.around(0.15)) + UP * 0.1;
                self.branch(at, next, 0.52 * length, 0.6 * radius, level - 1);
            }
        }
    }

    /// Leaves in many round clouds, dark inside and bright at the side of the sun.
    fn crown(&mut self) {
        for i in 0..42 {
            // A spiral over a ball covers it evenly.
            let y = 1.0 - 2.0 * (f64::from(i) + 0.5) / 42.0;
            let angle = 2.399_963 * f64::from(i);
            let flat = (1.0 - y * y).sqrt();
            let out = vec3(flat * angle.cos(), y, flat * angle.sin());
            let far = 0.5 + 0.16 * self.random.unit();
            let cloud = CROWN + vec3(out.x * far * 1.15, out.y * far * 0.8, out.z * far * 1.15);
            let hue = self.random.unit();
            for _ in 0..54 {
                let from_cloud = self.direction();
                let at = cloud + from_cloud * (0.24 * self.random.unit().cbrt());
                let way = at - CROWN;
                let deep = (way.length() / 0.8).min(1.0);
                let sun = way.unit().dot(SUN.unit());
                let light = 0.42 + 0.3 * deep + 0.42 * smooth(0.5 + 0.6 * sun) * deep;
                let color = blend(vec3(0.93, 0.36, 0.13), vec3(1.0, 0.72, 0.2), hue)
                    * (light + self.around(0.1));
                let facing = (way.unit() + self.direction() * 0.9).unit();
                self.blob(at, facing, [0.037, 0.006, 0.025], color, 0.9);
            }
        }
        // Some leaves have fallen.
        for _ in 0..90 {
            let (x, z) = (TREE.x + self.around(0.95), TREE.z + self.around(0.95));
            if x.hypot(z) > 0.95 * RADIUS {
                continue;
            }
            let color = blend(
                vec3(0.86, 0.36, 0.14),
                vec3(0.95, 0.68, 0.22),
                self.random.unit(),
            );
            let at = vec3(x, height(x, z) + 0.05, z);
            let facing = UP + self.direction() * 0.4;
            let light = 0.6 + 0.4 * sunlight(at);
            self.blob(at, facing, [0.03, 0.005, 0.02], color * light, 0.9);
        }
    }

    fn stone(&mut self, center: Vec3, size: f64) {
        let count = 90;
        for i in 0..count {
            let y = 1.0 - 2.0 * (f64::from(i) + 0.5) / f64::from(count);
            let angle = 2.399_963 * f64::from(i);
            let flat = (1.0 - y * y).sqrt();
            let out = vec3(flat * angle.cos(), y, flat * angle.sin());
            let at = center + vec3(out.x, 0.7 * out.y, 0.85 * out.z) * size;
            self.scale(at, out, 0.21 * size, vec3(0.62, 0.62, 0.64));
        }
    }
}
