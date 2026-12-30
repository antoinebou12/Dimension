//! Draws lines, discs and filled shapes in the plane. All sizes are in meters.

use physics::flat::{Place, Vec2, sin_cos, vec2};
use render::studio::OverlayVertex;
use std::f32::consts::TAU;

use super::paint::{Mesh, Ring, Triangle};

pub type Rgb = [f32; 3];
pub type Rgba = [f32; 4];

pub const WHITE: Rgb = [1.0; 3];
pub const BLACK: Rgb = [0.02, 0.02, 0.05];

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Lighter for positive numbers, darker for negative ones.
pub fn shade(color: Rgb, by: f32) -> Rgb {
    if by >= 0.0 {
        mix(color, WHITE, by)
    } else {
        mix(color, [0.05, 0.04, 0.12], -by)
    }
}

pub fn with([r, g, b]: Rgb, opacity: f32) -> Rgba {
    [r, g, b, opacity]
}

/// Colors far apart for islands and other numbers.
pub fn number_color(number: usize) -> Rgb {
    let hue = (number as f32 * 0.618_034 + 0.58).fract() * 6.0;
    let wave = |shift: f32| {
        let h = (hue + shift) % 6.0;
        (2.0 - (h - 3.0).abs() - 1.0).clamp(-1.0, 1.0) * 0.5 + 0.5
    };
    let light = if number.is_multiple_of(2) { 0.96 } else { 0.8 };
    [wave(3.0), wave(1.0), wave(5.0)].map(|v| (0.28 + 0.72 * v) * light)
}

pub struct Ink<'a> {
    pub fills: &'a mut Vec<OverlayVertex>,
    pub lines: &'a mut Vec<OverlayVertex>,
}

fn dot(p: Vec2, color: Rgba) -> OverlayVertex {
    OverlayVertex {
        position: [p.x, p.y, 0.0],
        color,
    }
}

impl Ink<'_> {
    pub fn triangle(&mut self, corners: Triangle, colors: [Rgba; 3]) {
        self.fills
            .extend([0, 1, 2].map(|i| dot(corners[i], colors[i])));
    }

    /// Colors at the first side `ab` and at the second one `dc`.
    pub fn quad(&mut self, [a, b, c, d]: [Vec2; 4], [first, second]: [Rgba; 2]) {
        self.triangle([a, b, c], [first, first, second]);
        self.triangle([a, c, d], [first, second, second]);
    }

    pub fn segment(&mut self, a: Vec2, b: Vec2, width: f32, color: Rgba) {
        let side = (b - a).unit().left() * (0.5 * width);
        self.quad([a - side, b - side, b + side, a + side], [color; 2]);
    }

    pub fn disc(&mut self, center: Vec2, radius: f32, color: Rgba) {
        self.polygon(
            center,
            radius,
            ((14.0 + 24.0 * radius) as usize).min(40),
            color,
        );
    }

    pub fn polygon(&mut self, center: Vec2, radius: f32, sides: usize, color: Rgba) {
        let corner = |i: usize| {
            let (sin, cos) = sin_cos(TAU * i as f32 / sides as f32);
            center + vec2(cos, sin) * radius
        };
        let first = corner(0);
        let mut last = corner(1);
        for i in 2..sides {
            let next = corner(i);
            self.triangle([first, last, next], [color; 3]);
            last = next;
        }
    }

    pub fn circle(&mut self, center: Vec2, radius: f32, width: f32, color: Rgba) {
        const SIDES: usize = 28;
        let way = |i: usize| {
            let (sin, cos) = sin_cos(TAU * i as f32 / SIDES as f32);
            vec2(cos, sin)
        };
        for i in 0..SIDES {
            let (u, v) = (way(i), way(i + 1));
            let inner = radius - width;
            self.quad(
                [
                    center + u * radius,
                    center + v * radius,
                    center + v * inner,
                    center + u * inner,
                ],
                [color; 2],
            );
        }
    }

    /// A line of any width with round corners and ends.
    pub fn thick(&mut self, points: &[Vec2], width: f32, color: Rgba) {
        for w in points.windows(2) {
            self.segment(w[0], w[1], width, color);
        }
        for &p in points {
            self.polygon(p, 0.5 * width, 12, color);
        }
    }

    pub fn arrow(&mut self, from: Vec2, way: Vec2, width: f32, color: Rgba) {
        let length = way.length();
        if length < 1e-3 {
            return;
        }
        let head = (3.4 * width).min(0.6 * length);
        let along = way * (1.0 / length);
        let neck = from + way - along * head;
        self.segment(from, neck, width, color);
        let side = along.left() * (0.6 * head);
        self.triangle([neck - side, from + way, neck + side], [color; 3]);
    }

    pub fn line(&mut self, a: Vec2, b: Vec2, color: Rgba) {
        self.lines.extend([dot(a, color), dot(b, color)]);
    }

    pub fn closed(&mut self, points: &[Vec2], color: Rgba) {
        for i in 0..points.len() {
            self.line(points[i], points[(i + 1) % points.len()], color);
        }
    }

    // ---- Shapes at a place

    /// Triangles whose color goes from `low` to `high` between two heights.
    pub fn fill(&mut self, triangles: &[Triangle], at: Place, tone: &Tone) {
        for t in triangles {
            let corners = t.map(|p| at.apply(p));
            self.triangle(corners, corners.map(|p| tone.at(p.y)));
        }
    }

    /// A band along a ring, from `inner` to `outer` outside of it.
    pub fn band(&mut self, ring: &Ring, at: Place, [inner, outer]: [f32; 2], colors: [Rgba; 2]) {
        let n = ring.points.len();
        let place = |i: usize, by: f32| at.apply(ring.points[i] + ring.miters[i] * by);
        let mut last = [place(0, inner), place(0, outer)];
        for i in 1..=n {
            let next = [place(i % n, inner), place(i % n, outer)];
            self.quad([last[0], next[0], next[1], last[1]], colors);
            last = next;
        }
    }

    /// A bright line inside of the sides that face the light.
    pub fn shine(
        &mut self,
        ring: &Ring,
        at: Place,
        [near, far]: [f32; 2],
        light: Vec2,
        color: Rgb,
        strength: f32,
    ) {
        let n = ring.points.len();
        let local = at.rotation.undo(light);
        for i in 0..n {
            let lit = ring.normals[i].dot(local);
            if lit < 0.15 {
                continue;
            }
            let j = (i + 1) % n;
            let place = |k: usize, by: f32| at.apply(ring.points[k] - ring.miters[k] * by);
            let color = with(color, strength * lit);
            self.quad(
                [place(i, near), place(j, near), place(j, far), place(i, far)],
                [color; 2],
            );
        }
    }

    pub fn shadow(&mut self, mesh: &Mesh, at: Place, offset: Vec2, soft: f32, strength: f32) {
        let at = Place {
            position: at.position + offset,
            rotation: at.rotation,
        };
        let dark = with(BLACK, strength);
        let tone = Tone::plain(dark);
        self.fill(&mesh.fill, at, &tone);
        for ring in &mesh.rings {
            self.band(ring, at, [0.0, soft], [dark, with(BLACK, 0.0)]);
        }
    }
}

/// A color that gets lighter with the height.
#[derive(Clone, Copy, Debug)]
pub struct Tone {
    low: Rgba,
    high: Rgba,
    from: f32,
    per_meter: f32,
}

impl Tone {
    pub fn plain(color: Rgba) -> Self {
        Self {
            low: color,
            high: color,
            from: 0.0,
            per_meter: 0.0,
        }
    }

    pub fn new(low: Rgba, high: Rgba, [from, to]: [f32; 2]) -> Self {
        Self {
            low,
            high,
            from,
            per_meter: 1.0 / (to - from).max(1e-3),
        }
    }

    pub fn at(&self, y: f32) -> Rgba {
        let t = ((y - self.from) * self.per_meter).clamp(0.0, 1.0);
        std::array::from_fn(|i| self.low[i] + (self.high[i] - self.low[i]) * t)
    }
}
