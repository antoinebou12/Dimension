//! The same scene as a photo, a cartoon, a drawing, a print, a painting and a small computer game.
//!
//! All styles start with the same notes about each pixel: which thing is there, where it is, which
//! way it faces, its color, and how much light it gets. A style is a rule that turns these notes into
//! marks. Some only need the light. Strokes need the place, so that they stick to the thing. A
//! painting only needs the finished photo.
//!
//! A. Gooch and others, *A Non-Photorealistic Lighting Model for Automatic Technical Illustration*,
//! 1998; E. Praun and others, *Real-Time Hatching*, 2001; M. Kuwahara and others, *Processing of
//! RI-Angiocardiographic Images*, 1976.

use super::path_tracing::{Camera, Ray, Shape};
use super::vector::{Vec3, vec3};

/// Red, green and blue from 0 to 1, as on the screen.
type Color = [f32; 3];

const PAPER: Color = [0.96, 0.94, 0.89];
const INK: Color = [0.13, 0.13, 0.17];
/// Which way the strokes of each layer run around round things.
const AXES: [Vec3; 4] = [
    vec3(0.22, 0.96, 0.15),
    vec3(0.86, 0.32, 0.4),
    vec3(-0.45, 0.5, 0.74),
    vec3(0.7, -0.6, 0.39),
];
/// The same on flat things, as an angle.
const ANGLES: [f64; 4] = [0.5, -0.6, 1.4, 0.0];
/// Each layer of strokes starts when it is darker than this.
const LAYERS: [f32; 4] = [0.86, 0.6, 0.38, 0.18];
/// Cyan, magenta, yellow and black, with the angles of their dots in degrees.
const PRINT: [(Color, f32); 4] = [
    ([0.0, 0.63, 0.88], 15.0),
    ([0.88, 0.1, 0.5], 75.0),
    ([1.0, 0.9, 0.08], 0.0),
    ([0.1, 0.1, 0.11], 45.0),
];
/// An order of 16 pixels in which neighbors are far apart.
const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// How to draw. The number of each one is the size of its marks in pixels, if nothing else is said.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Style {
    /// Color times light.
    Photo,
    /// A few steps of light. The number says how many.
    Cartoon(f32),
    /// Sides that face the lamp are warm, and the other ones are cold. The number from 0 to 1 is the
    /// strength.
    WarmCold(f32),
    /// Pen strokes that stick to the things, and cross where it is dark.
    Strokes(f32),
    /// Dots of four inks, as in a newspaper.
    Dots(f32),
    /// Flat spots of paint with sharp edges.
    Oil(f32),
    /// Large pixels with few colors.
    Pixels(f32),
}

/// What is known about one pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Note {
    /// 0 is the wall behind everything.
    thing: u8,
    place: Vec3,
    normal: Vec3,
    flat: bool,
    color: Color,
    /// From 0 to 1.
    light: f32,
    shine: f32,
    /// 1 if it faces the lamp, and −1 if it looks away.
    facing: f32,
}

/// The notes about all pixels of a picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Notes {
    width: usize,
    height: usize,
    notes: Vec<Note>,
    /// The length of one pixel in the scene at a distance of 1.
    pixel: f64,
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// The things on the table, with their colors.
fn still_life() -> [(Shape, Color); 9] {
    let ball = |x, y, z, radius| Shape::Sphere {
        center: vec3(x, y, z),
        radius,
    };
    let block = |x, y, z, a, b, c| Shape::Block {
        center: vec3(x, y, z),
        half: vec3(a, b, c),
    };
    let grape = [0.45, 0.3, 0.62];
    [
        (block(0.0, -0.1, 0.0, 1.9, 0.1, 1.35), [0.86, 0.72, 0.55]),
        (ball(-0.72, 0.46, 0.18, 0.46), [0.9, 0.3, 0.2]),
        (block(0.42, 0.3, -0.42, 0.42, 0.3, 0.32), [0.95, 0.74, 0.2]),
        (
            Shape::Tube {
                center: vec3(0.42, 0.88, -0.42),
                radius: 0.2,
                half: 0.28,
            },
            [0.16, 0.6, 0.6],
        ),
        (ball(0.42, 1.27, -0.42, 0.23), [0.93, 0.9, 0.82]),
        (ball(0.52, 0.17, 0.62, 0.17), grape),
        (ball(0.86, 0.17, 0.52, 0.17), grape),
        (ball(0.72, 0.17, 0.86, 0.17), grape),
        (ball(0.7, 0.44, 0.67, 0.17), grape),
    ]
}

impl Notes {
    /// Looks at a still life from an angle around it and above it. The lamp has the direction `sun`.
    #[must_use]
    pub fn still_life(width: usize, height: usize, [yaw, pitch]: [f64; 2], sun: Vec3) -> Self {
        let things = still_life();
        let target = vec3(0.0, 0.42, 0.0);
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let angle = 0.52_f64;
        let camera = Camera::new(target + vec3(sy * cp, sp, cy * cp) * 5.2, target, angle);
        let sun = sun.unit();
        let find = |ray: &Ray| {
            let mut nearest = None;
            let mut limit = f64::INFINITY;
            for (index, (shape, _)) in things.iter().enumerate() {
                if let Some(distance) = shape.hit(ray, limit) {
                    limit = distance;
                    nearest = Some((index, distance));
                }
            }
            nearest
        };
        let one = |index: usize| {
            let x = (index % width) as f64 + 0.5 - 0.5 * width as f64;
            let y = 0.5 * height as f64 - (index / width) as f64 - 0.5;
            let half = 0.5 * height as f64;
            let ray = camera.ray(x / half, y / half);
            let Some((which, distance)) = find(&ray) else {
                let light = (0.72 + 0.16 * y / half) as f32;
                return Note {
                    thing: 0,
                    place: ray.origin + ray.direction * 7.0,
                    normal: -ray.direction,
                    flat: true,
                    color: [0.62, 0.74, 0.8],
                    light,
                    shine: 0.0,
                    facing: 0.0,
                };
            };
            let (shape, color) = things[which];
            let place = ray.origin + ray.direction * distance;
            let outside = shape.normal(place);
            // A pipe is so thin that you can see its inside.
            let normal = if outside.dot(ray.direction) > 0.0 {
                -outside
            } else {
                outside
            };
            let facing = normal.dot(sun);
            let to_sun = Ray {
                origin: place + normal * 1e-6,
                direction: sun,
            };
            let lit = facing > 0.0
                && !(things.iter()).any(|(shape, _)| shape.hit(&to_sun, f64::INFINITY).is_some());
            let direct = if lit { facing } else { 0.0 };
            let sky = 0.5 + 0.5 * normal.y;
            let mirror = ray.direction.reflect(normal).dot(sun).max(0.0);
            let flat = matches!(shape, Shape::Block { .. });
            let shine = if lit && !flat { mirror.powi(40) } else { 0.0 };
            Note {
                thing: which as u8 + 1,
                place,
                normal,
                flat,
                color,
                light: (0.1 + 0.2 * sky + 0.72 * direct).min(1.0) as f32,
                shine: shine as f32,
                facing: facing as f32,
            }
        };
        Self {
            width,
            height,
            notes: (0..width * height).map(one).collect(),
            pixel: (0.5 * angle).tan() * 2.0 / height as f64,
        }
    }

    /// A strip of paper that gets brighter from the left to the right, to see the marks of a style.
    #[must_use]
    pub fn ramp(width: usize, height: usize, color: Color) -> Self {
        let pixel = 1.0 / 260.0;
        let one = |index: usize| {
            let share = (index % width) as f32 / (width - 1).max(1) as f32;
            Note {
                thing: 1,
                place: vec3((index % width) as f64, -((index / width) as f64), 0.0) * pixel,
                normal: vec3(0.0, 0.0, 1.0),
                flat: true,
                color,
                light: share,
                shine: 0.0,
                facing: 2.0 * share - 1.0,
            }
        };
        Self {
            width,
            height,
            notes: (0..width * height).map(one).collect(),
            pixel,
        }
    }

    /// Draws the picture: red, green and blue from 0 to 255 for each pixel. With `ink`, a dark line
    /// runs around each thing.
    #[must_use]
    pub fn draw(&self, style: Style, ink: bool) -> Vec<u8> {
        let mut picture = match style {
            Style::Photo => self.each(photo),
            Style::Cartoon(steps) => self.each(|note| cartoon(note, steps)),
            Style::WarmCold(strength) => self.each(|note| warm_cold(note, strength)),
            Style::Strokes(size) => self.strokes(size),
            Style::Dots(size) => self.dots(size),
            Style::Oil(size) => self.oil(size as usize),
            Style::Pixels(size) => self.pixels(size as usize),
        };
        if ink {
            let step = if let Style::Pixels(size) = style {
                size.max(1.0) as usize
            } else {
                1
            };
            self.lines(&mut picture, step);
        }
        (picture.iter().flatten())
            .map(|v| (255.0 * v.clamp(0.0, 1.0) + 0.5) as u8)
            .collect()
    }

    fn each(&self, color: impl Fn(&Note) -> Color) -> Vec<Color> {
        self.notes.iter().map(color).collect()
    }

    /// The pixel to the right or below, if it belongs to the same thing.
    fn next(&self, index: usize, down: bool) -> Option<&Note> {
        let there = if down {
            index + self.width
        } else if (index + 1).is_multiple_of(self.width) {
            return None;
        } else {
            index + 1
        };
        let own = &self.notes[index];
        (self.notes.get(there))
            .filter(|note| note.thing == own.thing && note.normal.dot(own.normal) > 0.8)
    }

    fn strokes(&self, size: f32) -> Vec<Color> {
        // The still life is about five units away, so this many pixels lie between two strokes.
        let gap = f64::from(size.max(1.0)) * self.pixel * if self.is_flat() { 1.0 } else { 5.2 };
        let mark = |index: usize, note: &Note| {
            let tone = note.light + note.shine;
            let mut dark = 0.0_f32;
            for layer in 0..4 {
                // Darker places get thicker strokes, up to the next layer.
                let half = 0.36 * ((LAYERS[layer] - tone) / 0.34).clamp(0.0, 1.0);
                if half <= 0.0 {
                    continue;
                }
                let axis = if note.flat {
                    let (a, b) = note.normal.frame();
                    let (sin, cos) = ANGLES[layer].sin_cos();
                    a * cos + b * sin
                } else {
                    AXES[layer]
                };
                let at = |note: &Note| note.place.dot(axis) / gap;
                let here = at(note);
                let change: f64 = [false, true]
                    .into_iter()
                    .filter_map(|down| self.next(index, down))
                    .map(|next| (at(next) - here).abs())
                    .sum();
                let far = ((here - here.round()).abs()) as f32;
                let wide = (change as f32).max(1e-3);
                // If the strokes are closer than the pixels, only their average can be seen.
                let share = if wide > 0.6 {
                    2.0 * half
                } else {
                    ((half - far) / wide + 0.5).clamp(0.0, 1.0)
                };
                dark = dark.max(share);
            }
            mix(PAPER, INK, 0.9 * dark)
        };
        (self.notes.iter().enumerate())
            .map(|(index, note)| mark(index, note))
            .collect()
    }

    /// True for a strip of paper.
    fn is_flat(&self) -> bool {
        self.notes.first().is_none_or(|note| note.thing == 1)
    }

    fn dots(&self, size: f32) -> Vec<Color> {
        let size = size.max(2.0);
        let photo = self.each(photo);
        let turns = PRINT.map(|(_, angle)| angle.to_radians().sin_cos());
        let mark = |index: usize| {
            let (x, y) = ((index % self.width) as f32, (index / self.width) as f32);
            let mut color = PAPER;
            for (ink, (paint, _)) in PRINT.into_iter().enumerate() {
                let (sin, cos) = turns[ink];
                // The middle of the dot next to this pixel, on a grid that is turned.
                let turned = [cos * x + sin * y, cos * y - sin * x];
                let [u, v] = turned.map(|v| (v / size).round() * size);
                let middle = [cos * u - sin * v, cos * v + sin * u];
                let limit = [self.width as f32 - 1.0, self.height as f32 - 1.0];
                let [i, j] = [0, 1].map(|k| middle[k].round().clamp(0.0, limit[k]) as usize);
                let amount = inks(photo[i + self.width * j])[ink];
                // The dot covers this part of its cell.
                let radius = size * (amount / std::f32::consts::PI).sqrt() * (1.0 + 0.25 * amount);
                let far = (x - middle[0]).hypot(y - middle[1]);
                let share = (radius - far + 0.5).clamp(0.0, 1.0) * f32::from(amount > 0.004);
                for (color, paint) in color.iter_mut().zip(paint) {
                    *color *= 1.0 - share * (1.0 - paint);
                }
            }
            color
        };
        (0..photo.len()).map(mark).collect()
    }

    /// The filter of Kuwahara: of the four squares around a pixel, take the one with the most even
    /// color, and paint the pixel with its average.
    fn oil(&self, size: usize) -> Vec<Color> {
        let photo = self.each(photo);
        let (width, height) = (self.width, self.height);
        // The sum of everything above and to the left, so that each square needs four numbers.
        let mut sums = vec![[0.0_f64; 4]; (width + 1) * (height + 1)];
        for y in 0..height {
            let mut row = [0.0; 4];
            for x in 0..width {
                let color = photo[x + width * y].map(f64::from);
                let squares = color.iter().map(|v| v * v).sum();
                let values = [color[0], color[1], color[2], squares];
                for k in 0..4 {
                    row[k] += values[k];
                    sums[(x + 1) + (width + 1) * (y + 1)][k] =
                        sums[(x + 1) + (width + 1) * y][k] + row[k];
                }
            }
        }
        let square = |x0: usize, x1: usize, y0: usize, y1: usize| {
            let at = |x: usize, y: usize| sums[x + (width + 1) * y];
            let count = ((x1 - x0) * (y1 - y0)) as f64;
            let [a, b, c, d] = [at(x1, y1), at(x0, y1), at(x1, y0), at(x0, y0)];
            let mean = [0, 1, 2, 3].map(|k| (a[k] - b[k] - c[k] + d[k]) / count);
            let spread = mean[3] - mean[..3].iter().map(|v| v * v).sum::<f64>();
            (spread, [0, 1, 2].map(|k| mean[k] as f32))
        };
        let mark = |index: usize| {
            let (x, y) = (index % width, index / width);
            let (left, top) = (x.saturating_sub(size), y.saturating_sub(size));
            let (right, low) = ((x + size + 1).min(width), (y + size + 1).min(height));
            [
                square(left, x + 1, top, y + 1),
                square(x, right, top, y + 1),
                square(left, x + 1, y, low),
                square(x, right, y, low),
            ]
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(PAPER, |(_, color)| color)
        };
        (0..photo.len()).map(mark).collect()
    }

    /// The average of each square, with five steps for each color. An even pattern of pixels decides
    /// which ones are rounded up.
    fn pixels(&self, size: usize) -> Vec<Color> {
        let size = size.max(1);
        let photo = self.each(photo);
        let columns = self.width.div_ceil(size);
        let mut sums = vec![[0.0_f32; 4]; columns * self.height.div_ceil(size)];
        let cell = |index: usize| [index % self.width, index / self.width].map(|v| v / size);
        for (index, color) in photo.iter().enumerate() {
            let [i, j] = cell(index);
            let sum = &mut sums[i + columns * j];
            for k in 0..3 {
                sum[k] += color[k];
            }
            sum[3] += 1.0;
        }
        let mark = |index: usize| {
            let [i, j] = cell(index);
            let sum = sums[i + columns * j];
            let order = (f32::from(BAYER[i % 4 + 4 * (j % 4)]) + 0.5) / 16.0;
            [0, 1, 2].map(|k| (4.0 * sum[k] / sum[3] + order).floor() / 4.0)
        };
        (0..photo.len()).map(mark).collect()
    }

    /// Darkens pixels where the thing or the direction of the surface changes.
    fn lines(&self, picture: &mut [Color], step: usize) {
        let of = |x: usize, y: usize| {
            // For large pixels, one place in the middle speaks for all of them.
            let middle = |v: usize, most: usize| (v / step * step + step / 2).min(most - 1);
            &self.notes[middle(x, self.width) + self.width * middle(y, self.height)]
        };
        let differ = |a: &Note, b: &Note| a.thing != b.thing || a.normal.dot(b.normal) < 0.5;
        for y in 0..self.height {
            for x in 0..self.width {
                let own = of(x, y);
                let [left, up] = [x.saturating_sub(step), y.saturating_sub(step)];
                let mut share = 0.0_f32;
                if differ(own, of(left, y)) || differ(own, of(x, up)) {
                    share = 1.0;
                } else if step == 1 {
                    let (right, low) = ((x + 1).min(self.width - 1), (y + 1).min(self.height - 1));
                    if differ(own, of(right, y)) || differ(own, of(x, low)) {
                        share = 0.75;
                    } else if differ(own, of(right, low)) || differ(own, of(left, up)) {
                        share = 0.4;
                    }
                }
                let color = &mut picture[x + self.width * y];
                *color = mix(*color, INK, 0.9 * share);
            }
        }
    }
}

fn photo(note: &Note) -> Color {
    note.color
        .map(|v| v * (0.1 + note.light) + 0.55 * note.shine)
}

fn cartoon(note: &Note, steps: f32) -> Color {
    let steps = steps.max(1.0);
    let step = (note.light.min(0.999) * steps).floor() / (steps - 1.0).max(1.0);
    if note.shine > 0.35 {
        return [1.0; 3];
    }
    note.color.map(|v| v * (0.42 + 0.68 * step))
}

fn warm_cold(note: &Note, strength: f32) -> Color {
    if note.thing == 0 {
        return [0.93, 0.93, 0.94];
    }
    let warm = [0.62, 0.5, 0.0].map(|v| v * strength);
    let cold = [0.0, 0.06, 0.6].map(|v| v * strength);
    let t = 0.5 + 0.5 * note.facing;
    // Without its light, a thing would lose its form at strength 0. So a little is left.
    [0, 1, 2].map(|k| {
        let color = note.color[k];
        t * (warm[k] + 0.75 * color) + (1.0 - t) * (cold[k] + 0.28 * color) + 0.6 * note.shine
    })
}

/// How much of each ink a color needs. Black replaces what the other three have in common.
fn inks(color: Color) -> [f32; 4] {
    let color = color.map(|v| v.clamp(0.0, 1.0));
    let light = color.iter().copied().fold(0.0, f32::max);
    if light <= 0.0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let [c, m, y] = color.map(|v| 1.0 - v / light);
    [c, m, y, 1.0 - light]
}
