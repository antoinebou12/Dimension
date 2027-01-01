//! What a shape looks like in its own frame: rounded outlines, triangles inside, and its pattern.

use super::document::{Kind, Node, Pattern};
use super::matter::marks;
use super::shape::{extent, rounded, shapes};
use physics::flat::{Shape, Vec2, region_parts, sin_cos, vec2};
use std::f32::consts::{PI, TAU};

pub type Triangle = [Vec2; 3];

/// A closed line around a part, counterclockwise, or around a hole, clockwise.
#[derive(Clone, Debug, Default)]
pub struct Ring {
    pub points: Vec<Vec2>,
    /// From each point outside, so long that a border along them has the same width everywhere.
    pub miters: Vec<Vec2>,
    /// Unit vector outside of the side that starts at each point.
    pub normals: Vec<Vec2>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tint {
    /// Lighter or darker than the color of the shape, from -1 to 1.
    Shade(f32),
    Own([u8; 3]),
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub rings: Vec<Ring>,
    pub fill: Vec<Triangle>,
    pub marks: Vec<(Tint, Vec<Triangle>)>,
}

impl Mesh {
    pub fn new(node: &Node, round: f32) -> Self {
        // Rounding an excavated lip would move the exported and visible profile off the collider.
        let round = match &node.kind {
            Kind::Hills { offsets, .. } if !offsets.is_empty() => 0.0,
            _ => round,
        };
        let mut mesh = Self::default();
        let mut parts: Vec<Vec<Vec2>> = Vec::new();
        for shape in shapes(node) {
            let rings = borders(&shape, round);
            let points = rings.concat();
            parts.extend(
                region_parts(&rings)
                    .iter()
                    .map(|part| part.iter().map(|&i| points[i]).collect()),
            );
            mesh.rings.extend(rings.into_iter().map(Ring::new));
        }
        mesh.fill = parts.iter().flat_map(|part| fan(part)).collect();
        for (tint, polygon) in pattern(node) {
            let triangles: Vec<Triangle> = parts
                .iter()
                .map(|part| clip(polygon.clone(), part))
                .flat_map(|p| fan(&p).collect::<Vec<_>>())
                .collect();
            match mesh.marks.last_mut() {
                _ if triangles.is_empty() => {}
                Some((last, all)) if *last == tint => all.extend(triangles),
                _ => mesh.marks.push((tint, triangles)),
            }
        }
        mesh
    }
}

impl Ring {
    fn new(points: Vec<Vec2>) -> Self {
        let n = points.len();
        let normals: Vec<Vec2> = (0..n)
            .map(|i| (points[(i + 1) % n] - points[i]).unit().right())
            .collect();
        let miters = (0..n)
            .map(|i| {
                let (a, b) = (normals[(i + n - 1) % n], normals[i]);
                (a + b) * (1.0 / (1.0 + a.dot(b)).max(0.4))
            })
            .collect();
        Self {
            points,
            miters,
            normals,
        }
    }
}

fn borders(shape: &Shape, round: f32) -> Vec<Vec<Vec2>> {
    let one = match shape {
        Shape::Circle { center, radius } => disc(*center, *radius, sides(*radius)),
        Shape::Capsule { a, b, radius } => {
            let half = sides(*radius) / 2;
            let way = (*b - *a).unit();
            let turn = |t: f32| {
                let (sin, cos) = sin_cos(t);
                way * cos + way.left() * sin
            };
            let cap = |center: Vec2, from: f32| {
                (0..=half).map(move |i| center + turn(from + PI * i as f32 / half as f32) * *radius)
            };
            cap(*b, -0.5 * PI).chain(cap(*a, 0.5 * PI)).collect()
        }
        Shape::Polygon { .. } | Shape::Region { .. } => {
            let rings = shape.rings();
            return rings.iter().map(|ring| rounded(ring, round)).collect();
        }
    };
    vec![one]
}

/// Corners that a circle needs to look round.
fn sides(radius: f32) -> usize {
    ((18.0 + 34.0 * radius.sqrt()) as usize).clamp(16, 96) & !1
}

pub fn disc(center: Vec2, radius: f32, count: usize) -> Vec<Vec2> {
    (0..count)
        .map(|i| {
            let (sin, cos) = sin_cos(TAU * i as f32 / count as f32);
            center + vec2(cos, sin) * radius
        })
        .collect()
}

fn fan(points: &[Vec2]) -> impl Iterator<Item = Triangle> + use<'_> {
    (2..points.len()).map(|i| [points[0], points[i - 1], points[i]])
}

/// The part of a convex polygon inside of another one.
fn clip(mut polygon: Vec<Vec2>, inside: &[Vec2]) -> Vec<Vec2> {
    for i in 0..inside.len() {
        let (a, b) = (inside[i], inside[(i + 1) % inside.len()]);
        let side = |p: Vec2| (b - a).cross(p - a);
        let mut kept = Vec::with_capacity(polygon.len() + 1);
        for k in 0..polygon.len() {
            let (p, q) = (polygon[k], polygon[(k + 1) % polygon.len()]);
            let (sp, sq) = (side(p), side(q));
            if sp >= 0.0 {
                kept.push(p);
            }
            if (sp >= 0.0) != (sq >= 0.0) {
                kept.push(p.lerp(q, sp / (sp - sq)));
            }
        }
        polygon = kept;
        if polygon.len() < 3 {
            return Vec::new();
        }
    }
    polygon
}

/// Convex polygons from the back to the front.
fn pattern(node: &Node) -> Vec<(Tint, Vec<Vec2>)> {
    use Tint::{Own, Shade};
    let material = &node.material;
    let own = extent(node);
    let (middle, half) = if material.extent == [0.0; 2] {
        (own.min.lerp(own.max, 0.5), (own.max - own.min) * 0.5)
    } else {
        let scaled = |pair: [f32; 2]| node.transform.scaled(pair.into());
        (scaled(material.middle), scaled(material.extent))
    };
    let at = |x: f32, y: f32| middle + vec2(x * half.x, y * half.y);
    let radius = half.x.min(half.y);
    let round = |x: f32, y: f32, r: f32, count: usize| disc(at(x, y), r * radius, count);
    let bar = |a: Vec2, b: Vec2, width: f32| {
        let side = (b - a).unit().left() * (0.5 * width);
        vec![a - side, b - side, b + side, a + side]
    };
    let ray = |angle: f32, r: f32| {
        let (sin, cos) = sin_cos(angle);
        middle + vec2(cos, sin) * (r * radius)
    };
    let mut out: Vec<(Tint, Vec<Vec2>)> = Vec::new();
    match material.pattern {
        // Without a mark nobody would see a ball turn.
        Pattern::Plain => {
            if matches!(node.kind, Kind::Circle { .. }) {
                out.push((Shade(-0.16), bar(middle, ray(0.0, 0.78), 0.1 * radius)));
                out.push((Shade(-0.16), round(0.0, 0.0, 0.13, 16)));
            }
        }
        Pattern::Stripes => {
            let step = (0.45 * radius).clamp(0.08, 0.6);
            let reach = half.x + half.y;
            let count = (reach / step).ceil() as i32;
            for k in -count..count {
                let c = middle + vec2((2 * k) as f32 * 0.5 * step * 1.4, 0.0);
                let way = vec2(half.y, half.y) * 1.1;
                out.push((Shade(0.16), bar(c - way, c + way, 0.5 * step)));
            }
        }
        Pattern::Dots => {
            let step = (0.55 * radius).clamp(0.1, 0.5);
            let (nx, ny) = ((half.x / step) as i32 + 1, (half.y / step) as i32 + 1);
            for y in -ny..=ny {
                for x in -nx..=nx {
                    let shift = if y % 2 == 0 { 0.0 } else { 0.5 };
                    let c = middle + vec2((x as f32 + shift) * step, y as f32 * step * 0.87);
                    out.push((Shade(0.2), disc(c, 0.22 * step, 12)));
                }
            }
        }
        Pattern::Wood => {
            let count = ((half.y * 2.0 / 0.11).round() as i32).clamp(2, 40);
            for k in 1..count {
                let y = -1.0 + 2.0 * k as f32 / count as f32;
                let (from, to) = if k % 2 == 0 {
                    (-1.0, 0.45)
                } else {
                    (-0.6, 1.0)
                };
                out.push((Shade(-0.13), bar(at(from, y), at(to, y), 0.018)));
            }
            out.push((
                Shade(-0.2),
                disc(at(0.45, 0.25), 0.05_f32.min(0.3 * radius), 14),
            ));
        }
        Pattern::Brick => {
            let rows = ((half.y * 2.0 / 0.25).round() as i32).clamp(2, 60);
            let height = 2.0 * half.y / rows as f32;
            for row in 0..rows {
                let y = -half.y + row as f32 * height;
                if row > 0 {
                    let side = vec2(half.x, 0.0);
                    let c = middle + vec2(0.0, y);
                    out.push((Shade(-0.22), bar(c - side, c + side, 0.025)));
                }
                let step = 2.2 * height;
                let count = (half.x / step) as i32 + 1;
                for k in -count..=count {
                    let x = (k as f32 + if row % 2 == 0 { 0.0 } else { 0.5 }) * step;
                    if x.abs() < half.x {
                        let c = middle + vec2(x, y);
                        out.push((Shade(-0.22), bar(c, c + vec2(0.0, height), 0.025)));
                    }
                }
            }
        }
        Pattern::Crate => {
            let w = 0.3 * radius;
            let [a, b, c, d] = [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
            out.push((Shade(-0.18), vec![a, b, c, d]));
            out.push((Shade(-0.02), bar(a, c, 0.9 * w)));
            for (p, q) in [(a, b), (b, c), (c, d), (d, a)] {
                let into = (q - p).unit().left() * (0.5 * w);
                out.push((Shade(0.1), bar(p + into, q + into, w)));
            }
        }
        Pattern::Wheel => {
            out.push((Shade(-0.35), round(0.0, 0.0, 0.7, 32)));
            out.push((Own([0xd9, 0xde, 0xea]), round(0.0, 0.0, 0.62, 32)));
            for k in 0..5 {
                let angle = TAU * (k as f32 + 0.5) / 5.0;
                let c = ray(angle, 0.38);
                out.push((Own([0x7b, 0x86, 0xa0]), disc(c, 0.13 * radius, 12)));
            }
            out.push((Own([0x4a, 0x54, 0x6e]), round(0.0, 0.0, 0.14, 16)));
        }
        Pattern::Melon => {
            out.push((Own([0xe9, 0xf5, 0xc9]), round(0.0, 0.0, 0.9, 48)));
            out.push((Own([0xff, 0x5a, 0x66]), round(0.0, 0.0, 0.82, 48)));
            out.push((Own([0xff, 0x74, 0x78]), round(0.0, 0.0, 0.5, 40)));
            for k in 0..15 {
                let (r, angle) = if k < 10 {
                    (0.62, TAU * k as f32 / 10.0)
                } else {
                    (0.32, TAU * (k as f32 + 0.5) / 5.0)
                };
                let c = ray(angle, r);
                let way = (c - middle).unit() * (0.05 * radius);
                out.push((Own([0x3b, 0x22, 0x2c]), seed(c, way)));
            }
        }
        Pattern::Citrus => {
            out.push((Shade(0.75), round(0.0, 0.0, 0.88, 44)));
            for k in 0..9 {
                let (from, to) = (TAU * k as f32 / 9.0, TAU * (k + 1) as f32 / 9.0);
                let center = ray(0.5 * (from + to), 0.07);
                let arc = (0..=5).map(|i| {
                    let t = from + (to - from) * (0.07 + 0.86 * i as f32 / 5.0);
                    ray(t, 0.8)
                });
                out.push((Shade(0.16), std::iter::once(center).chain(arc).collect()));
            }
        }
        Pattern::Kiwi => {
            out.push((Own([0x9b, 0xc9, 0x3c]), round(0.0, 0.0, 0.9, 44)));
            out.push((Own([0xb7, 0xdc, 0x57]), round(0.0, 0.0, 0.6, 36)));
            out.push((Own([0xf3, 0xf6, 0xd0]), round(0.0, 0.0, 0.24, 24)));
            for k in 0..14 {
                let c = ray(TAU * k as f32 / 14.0, if k % 2 == 0 { 0.4 } else { 0.47 });
                let way = (c - middle).unit() * (0.055 * radius);
                out.push((Own([0x26, 0x20, 0x1c]), seed(c, way)));
            }
        }
        Pattern::Face => {
            let dark = Own([0x24, 0x1f, 0x33]);
            for side in [-1.0, 1.0] {
                let eye = middle + vec2(side * 0.34, 0.2) * radius;
                out.push((Own([0xff, 0xff, 0xff]), disc(eye, 0.21 * radius, 20)));
                out.push((
                    dark,
                    disc(eye + vec2(0.04, -0.02) * radius, 0.11 * radius, 16),
                ));
            }
            for k in 0..6 {
                let on = |k: i32| ray(PI * (1.2 + 0.6 * k as f32 / 6.0), 0.5);
                out.push((dark, bar(on(k), on(k + 1), 0.07 * radius)));
            }
        }
        other => return marks(other, middle, half),
    }
    out
}

fn seed(center: Vec2, way: Vec2) -> Vec<Vec2> {
    let side = way.left() * 0.55;
    let corner = |a: f32, b: f32| center + way * a + side * b;
    vec![
        corner(-1.2, 0.0),
        corner(-0.3, -0.9),
        corner(0.6, -0.8),
        corner(1.0, 0.0),
        corner(0.6, 0.8),
        corner(-0.3, 0.9),
    ]
}
