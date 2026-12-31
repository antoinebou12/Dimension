//! What a body is made of: how heavy it is, how it slides, bounces and breaks, and how it looks.

use super::document::{Color, Node, Pattern, Physics};
use super::paint::Tint;
use parse::json::{FromJson, ToJson};
use physics::flat::{Vec2, sin_cos, vec2};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Matter {
    /// Only the numbers of the body count.
    #[default]
    Plain,
    Steel,
    Wood,
    Ice,
    Rubber,
    Glass,
    Stone,
    Foam,
    Paper,
}

/// Value, label and icon for the inspector.
pub const CHOICES: &[[&str; 3]] = &[
    ["plain", "Plain", "paint"],
    ["steel", "Steel", "metal"],
    ["wood", "Wood", "wood"],
    ["ice", "Ice", "snow"],
    ["rubber", "Rubber", "rubber"],
    ["glass", "Glass", "glass"],
    ["stone", "Stone", "stone"],
    ["foam", "Foam", "foam"],
    ["paper", "Paper", "paper"],
];

/// How a body falls apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crack {
    /// Lumps, smaller next to the hit.
    Lumps,
    /// Long splinters along the grain.
    Splinters,
    /// Long shards that point away from the hit.
    Shards,
}

struct Facts {
    /// Kilograms per square meter, as if everything were 1 m deep.
    density: f32,
    friction: f32,
    bounce: f32,
    rolling: f32,
    /// Loss of speed in air per second, which only light things feel.
    damping: f32,
    /// Speed of a hit in m/s that breaks it.
    strength: Option<f32>,
    pieces: u32,
    color: Option<[u8; 3]>,
    pattern: Pattern,
    opacity: f32,
}

impl Matter {
    fn facts(self) -> Facts {
        let first = Physics::default();
        let usual = Facts {
            density: first.density,
            friction: first.friction,
            bounce: first.bounce,
            rolling: first.rolling,
            damping: first.damping,
            strength: None,
            pieces: 8,
            color: None,
            pattern: Pattern::Plain,
            opacity: 1.0,
        };
        match self {
            Self::Plain => usual,
            Self::Steel => Facts {
                density: 7800.0,
                friction: 0.35,
                bounce: 0.2,
                rolling: 0.01,
                color: Some([0x8f, 0xa1, 0xb8]),
                pattern: Pattern::Steel,
                ..usual
            },
            Self::Wood => Facts {
                density: 650.0,
                friction: 0.55,
                bounce: 0.15,
                strength: Some(12.0),
                pieces: 5,
                color: Some([0xc9, 0x8d, 0x54]),
                pattern: Pattern::Wood,
                ..usual
            },
            Self::Ice => Facts {
                density: 917.0,
                friction: 0.03,
                bounce: 0.05,
                rolling: 0.01,
                strength: Some(5.0),
                pieces: 9,
                color: Some([0xa6, 0xdb, 0xf7]),
                pattern: Pattern::Ice,
                opacity: 0.92,
                ..usual
            },
            Self::Rubber => Facts {
                density: 1100.0,
                friction: 1.1,
                bounce: 0.8,
                rolling: 0.02,
                color: Some([0xe4, 0x4f, 0x4f]),
                pattern: Pattern::Rubber,
                ..usual
            },
            Self::Glass => Facts {
                density: 2500.0,
                friction: 0.3,
                bounce: 0.15,
                rolling: 0.01,
                strength: Some(3.0),
                pieces: 16,
                color: Some([0xa9, 0xee, 0xf5]),
                pattern: Pattern::Glass,
                opacity: 0.6,
                ..usual
            },
            Self::Stone => Facts {
                density: 2600.0,
                friction: 0.75,
                bounce: 0.05,
                rolling: 0.03,
                strength: Some(14.0),
                pieces: 7,
                color: Some([0x93, 0x97, 0xa3]),
                pattern: Pattern::Stone,
                ..usual
            },
            Self::Foam => Facts {
                density: 90.0,
                friction: 0.6,
                bounce: 0.05,
                rolling: 0.08,
                damping: 0.4,
                color: Some([0xf3, 0xe3, 0xc3]),
                pattern: Pattern::Foam,
                ..usual
            },
            Self::Paper => Facts {
                density: 80.0,
                friction: 0.45,
                bounce: 0.0,
                rolling: 0.05,
                damping: 1.6,
                strength: Some(6.0),
                pieces: 4,
                color: Some([0xf8, 0xf5, 0xec]),
                pattern: Pattern::Paper,
                ..usual
            },
        }
    }

    /// From 0 to 1, as it is on the screen.
    pub fn color(self) -> Option<[f32; 3]> {
        self.facts().color.map(|c| c.map(|v| f32::from(v) / 255.0))
    }

    /// Makes a body of this. Its shape, place, speed and motion stay.
    pub fn give(self, node: &mut Node) {
        let facts = self.facts();
        let first = Physics::default();
        node.physics = Physics {
            material: self,
            density: facts.density,
            friction: facts.friction,
            bounce: facts.bounce,
            rolling: facts.rolling,
            damping: facts.damping,
            spin_damping: facts.damping,
            breaks: facts.strength.is_some(),
            strength: facts.strength.unwrap_or(first.strength),
            pieces: facts.pieces,
            ..node.physics
        };
        let look = &mut node.material;
        (look.pattern, look.opacity) = (facts.pattern, facts.opacity);
        // A plain body keeps the color that it has.
        look.color = facts.color.map_or(look.color, Color);
    }

    pub fn crack(self) -> Crack {
        match self {
            Self::Wood => Crack::Splinters,
            Self::Glass | Self::Ice => Crack::Shards,
            _ => Crack::Lumps,
        }
    }
}

/// Always the same numbers from 0 to 1 for the same place.
pub fn chance(number: u32, which: u32) -> f32 {
    let mut h = number.wrapping_mul(0x9e37_79b9) ^ which.wrapping_mul(0x85eb_ca6b) ^ 0x2545_f491;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    h as f32 / u32::MAX as f32
}

fn bar(a: Vec2, b: Vec2, width: f32) -> Vec<Vec2> {
    let side = (b - a).unit().left() * (0.5 * width);
    vec![a - side, b - side, b + side, a + side]
}

fn blob(center: Vec2, radius: f32, corners: u32, number: u32) -> Vec<Vec2> {
    (0..corners)
        .map(|k| {
            let (sin, cos) = sin_cos(TAU * (k as f32 + 0.6 * chance(number, k)) / corners as f32);
            center + vec2(cos, 0.8 * sin) * radius
        })
        .collect()
}

/// Places of a grid that covers the box, with their numbers. Large boxes get wider steps.
fn grid(half: Vec2, step: f32, most: f32) -> (f32, impl Iterator<Item = (Vec2, u32, bool)>) {
    let step = step.max((4.0 * half.x * half.y / most).sqrt());
    let (nx, ny) = (
        (half.x / step).ceil() as i32 + 1,
        (half.y / (0.866 * step)).ceil() as i32,
    );
    let all = (-ny..=ny).flat_map(move |y| {
        (-nx..=nx).map(move |x| {
            let odd = y.rem_euclid(2) == 1;
            let shift = if odd { 0.5 } else { 0.0 };
            let at = vec2(x as f32 + shift, 0.866 * y as f32) * step;
            (at, (x + 512) as u32 * 1031 + (y + 512) as u32, odd)
        })
    });
    (step, all)
}

/// Convex polygons that make the box look like the material, from the back to the front.
pub fn marks(pattern: Pattern, middle: Vec2, half: Vec2) -> Vec<(Tint, Vec<Vec2>)> {
    use Tint::{Own, Shade};
    let mut out: Vec<(Tint, Vec<Vec2>)> = Vec::new();
    let small = half.x.min(half.y);
    let reach = half.x + half.y;
    // From one side of the box to the other one, leaning to the right.
    let slanted = |x: f32, width: f32| {
        let lean = vec2(0.55 * half.y, half.y) * 1.02;
        let c = middle + vec2(x, 0.0);
        let side = vec2(0.5 * width, 0.0);
        vec![
            c - lean - side,
            c - lean + side,
            c + lean + side,
            c + lean - side,
        ]
    };
    match pattern {
        Pattern::Steel => {
            let step = (0.9 * small).clamp(0.12, 0.9);
            let count = (reach / step).ceil() as i32;
            for k in -count..=count {
                let x = (k as f32 + 0.3 * chance(k.unsigned_abs(), 1)) * step;
                out.push((Shade(0.16), slanted(x, 0.34 * step)));
                out.push((Shade(0.3), slanted(x + 0.27 * step, 0.07 * step)));
            }
            let rows = ((2.0 * half.y / 0.045) as u32).clamp(3, 60);
            for k in 0..rows {
                let y = -1.0 + 2.0 * (k as f32 + chance(k, 2)) / rows as f32;
                let (from, long) = (2.4 * chance(k, 3) - 1.4, 0.3 + 0.9 * chance(k, 4));
                let on = |x: f32| middle + vec2(x * half.x, y * half.y);
                let shade = if k % 3 == 0 { 0.22 } else { -0.1 };
                out.push((Shade(shade), bar(on(from), on(from + long), 0.007)));
            }
        }
        Pattern::Ice => {
            let step = (0.8 * small).clamp(0.16, 0.8);
            let count = (reach / step).ceil() as i32;
            for k in -count..=count {
                let n = (k + 512) as u32;
                let x = (k as f32 + 0.5 * chance(n, 5)) * step;
                if chance(n, 6) > 0.35 {
                    out.push((Shade(0.34), slanted(x, (0.1 + 0.25 * chance(n, 7)) * step)));
                }
            }
            // Cracks that branch once.
            let (step, places) = grid(half, 0.55, 40.0);
            for (at, n, _) in places {
                let mut p = middle + at + vec2(chance(n, 8) - 0.5, chance(n, 9) - 0.5) * step;
                let mut angle = TAU * chance(n, 10);
                for k in 0..4 {
                    angle += 1.1 * (chance(n, 11 + k) - 0.5);
                    let (sin, cos) = sin_cos(angle);
                    let next = p + vec2(cos, sin) * (step * (0.14 + 0.16 * chance(n, 20 + k)));
                    out.push((Shade(0.8), bar(p, next, 0.011 - 0.002 * k as f32)));
                    if k == 1 {
                        let (sin, cos) = sin_cos(angle + 0.9);
                        let twig = p + vec2(cos, sin) * (0.2 * step);
                        out.push((Shade(0.8), bar(p, twig, 0.007)));
                    }
                    p = next;
                }
            }
        }
        Pattern::Rubber => {
            let (step, places) = grid(half, (0.32 * small).clamp(0.07, 0.16), 900.0);
            for (at, _, odd) in places {
                let lean = if odd { 1.0 } else { -1.0 };
                let way = vec2(0.3 * lean, 0.2) * step;
                let c = middle + at;
                out.push((Shade(-0.22), bar(c - way, c + way, 0.2 * step)));
            }
        }
        Pattern::Glass => {
            let wide = (0.5 * small).min(0.5);
            let first = -0.35 * half.x;
            out.push((Shade(0.75), slanted(first, 0.55 * wide)));
            out.push((Shade(0.75), slanted(first + 0.55 * wide, 0.16 * wide)));
            let step = 3.2;
            let count = (half.x / step) as i32 + 1;
            for k in (-count..=count).filter(|k| *k != 0) {
                out.push((Shade(0.6), slanted(first + k as f32 * step, 0.4 * wide)));
            }
        }
        Pattern::Stone => {
            let (step, places) = grid(half, (0.6 * small).clamp(0.1, 0.24), 420.0);
            for (at, n, _) in places {
                let jitter = vec2(chance(n, 1) - 0.5, chance(n, 2) - 0.5) * step;
                let size = step * (0.12 + 0.4 * chance(n, 3).powi(2));
                let shade = [-0.16, 0.13, -0.08, 0.2, 0.07][(n % 5) as usize];
                out.push((Shade(shade), blob(middle + at + jitter, size, 7, n)));
            }
        }
        Pattern::Foam => {
            let (step, places) = grid(half, (0.4 * small).clamp(0.06, 0.13), 900.0);
            for (at, n, _) in places {
                let jitter = vec2(chance(n, 1) - 0.5, chance(n, 2) - 0.5) * (0.16 * step);
                let c = middle + at + jitter;
                out.push((Shade(0.55), blob(c, 0.47 * step, 8, n)));
            }
        }
        Pattern::Paper => {
            let step = (0.45 * small).clamp(0.05, 0.13);
            let rows = (2.0 * half.y / step) as i32;
            for k in 1..rows {
                let y = half.y - k as f32 * step;
                let [a, b] = [-1.0, 1.0].map(|x| middle + vec2(x * half.x, y));
                out.push((Own([0xa9, 0xc7, 0xe8]), bar(a, b, 0.012)));
            }
            if half.x > 1.6 * step {
                let x = -half.x + (0.24 * half.x).min(0.2);
                let [a, b] = [-1.0, 1.0].map(|y| middle + vec2(x, y * half.y));
                out.push((Own([0xf0, 0x8a, 0x8a]), bar(a, b, 0.014)));
            }
        }
        _ => {}
    }
    out
}
