//! A suction cup: why it holds, how it leaks, and how it comes off from one side.
//!
//! A suction cup does not pull. When it is pressed flat, most of the air below it leaves. Then the
//! rubber wants its old shape back, the space below it grows, and the little air that is left gets
//! thin. The air outside keeps its full pressure and presses the cup onto the plate. So no cup holds
//! more than the pressure of the air on its area, which is about 10 N for each square centimeter.
//!
//! The dome is a paraboloid of height `x`, with the volume `V = ½ A x` below it. Boyle's law gives the
//! pressure of the air in it, `p V = n`, where `n` only grows by leaks. The dome is a spring with the
//! stiffness `K` that wants the height `x₀`. A pull `F` straight up is in balance with it if
//! `F + K (x₀ - x) = ½ A Δp`. The half is `dV/dx`, so the work of the pressure is counted exactly. The
//! other half of `Δp A` acts on the rim, and the rim presses on the plate with `Δp A - F` in total.
//!
//! A pull to the side acts at the height of the handle and turns the cup over. It takes push away from
//! one side of the rim and adds it to the other one. Where the push would get below zero, the rim
//! lifts, because a rim can only push. There the air rushes in.
//!
//! Left out: the cup changes its shape in the simplest way only, its inertia does not count, and the
//! gap below the rim stays the same however hard the rim presses.
//!
//! Sources: R. Boyle, 1662, for the pressure. B. J. Hamrock and others, *Fundamentals of Fluid Film
//! Lubrication*, 2004, for the flow of a gas through a thin gap.

use std::f64::consts::PI;

/// Pressure of the air outside in pascals, at the height of the sea.
pub const OUTSIDE: f64 = 101_325.0;
/// Viscosity of air at 15 °C in pascal seconds.
const AIR: f64 = 1.8e-5;
/// Air can not enter through an opening faster than about this, in meters per second.
const FASTEST: f64 = 200.0;

/// The cup itself. All lengths are in meters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cup {
    /// From the middle to the rim.
    pub radius: f64,
    /// Height of the dome when nothing acts on it.
    pub dome: f64,
    /// Stiffness of the dome in newtons per meter.
    pub stiffness: f64,
    /// Height above the plate of the place where one pulls.
    pub handle: f64,
    /// Width of the rim that touches the plate.
    pub lip: f64,
    /// How hard one meter of the rim pushes back for each meter that it is pressed in, in N/m².
    pub lip_stiffness: f64,
    /// Friction between the rim and the plate.
    pub friction: f64,
    /// The gap that the roughness of the plate leaves below the rim.
    pub gap: f64,
}

impl Cup {
    /// A cup of soft rubber on clean glass, with a dome that is a fifth of its radius high.
    #[must_use]
    pub fn new(radius: f64) -> Self {
        Self {
            radius,
            dome: 0.2 * radius,
            // It takes about half of the pressure of the air to press it flat.
            stiffness: 0.47 * OUTSIDE * PI * radius * radius / (0.2 * radius),
            handle: 0.6 * radius,
            lip: 0.08 * radius,
            lip_stiffness: 3e6,
            friction: 0.8,
            gap: 1e-6,
        }
    }

    /// The area below it in square meters.
    #[must_use]
    pub fn area(&self) -> f64 {
        PI * self.radius * self.radius
    }

    /// The volume below a dome of some height.
    #[must_use]
    pub fn volume(&self, dome: f64) -> f64 {
        0.5 * self.area() * dome
    }
}

/// A pull at the handle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pull {
    /// In newtons.
    pub force: f64,
    /// Between the pull and the direction straight away from the plate, in radians.
    pub angle: f64,
}

/// How the rim lies on the plate.
///
/// `angle` in its functions is the direction from the middle of the cup, and 0 is where the pull goes
/// to. This side is pressed down, and the opposite one lifts first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rim {
    /// Half of the angle that touches: π for the whole rim, and less if one side is open.
    pub touching: f64,
    /// The push along the rim is `steady + tilting · cos(angle)` in newtons per meter.
    steady: f64,
    tilting: f64,
    lip_stiffness: f64,
}

impl Rim {
    /// Spreads a push and a turning moment along the rim, or `None` if the cup turns over.
    fn new(cup: &Cup, push: f64, moment: f64) -> Option<Self> {
        if push <= 0.0 {
            return None;
        }
        let r = cup.radius;
        let ratio = moment / (push * r);
        if ratio <= 0.5 {
            return Some(Self {
                touching: PI,
                steady: push / (2.0 * PI * r),
                tilting: moment / (PI * r * r),
                lip_stiffness: cup.lip_stiffness,
            });
        }
        if ratio >= 0.999 {
            return None;
        }
        // The ratio only falls with the angle that touches, so halving finds it.
        let lever = |b: f64| (b - b.sin() * b.cos()) / (2.0 * (b.sin() - b * b.cos()));
        let (mut low, mut high) = (1e-3, PI);
        for _ in 0..50 {
            let middle = 0.5 * (low + high);
            if lever(middle) > ratio {
                low = middle;
            } else {
                high = middle;
            }
        }
        let touching = 0.5 * (low + high);
        let tilting = push / (2.0 * r * (touching.sin() - touching * touching.cos()));
        Some(Self {
            touching,
            steady: -tilting * touching.cos(),
            tilting,
            lip_stiffness: cup.lip_stiffness,
        })
    }

    /// The push on the plate in newtons for each meter of the rim.
    #[must_use]
    pub fn push(&self, angle: f64) -> f64 {
        (self.steady + self.tilting * angle.cos()).max(0.0)
    }

    /// How far the rim has lifted, in meters.
    #[must_use]
    pub fn lift(&self, angle: f64) -> f64 {
        (-self.steady - self.tilting * angle.cos()).max(0.0) / self.lip_stiffness
    }
}

/// What a cup does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// The whole rim touches.
    Holds,
    /// The rim touches, but the cup moves along the plate.
    Slides,
    /// One side of the rim has lifted, and air comes in.
    Opens,
    /// The cup is off.
    Off,
}

/// A cup that was pressed onto a plate.
///
/// ```
/// use algorithms::mechanics::suction_cup::{Cup, Hold, OUTSIDE, SuctionCup};
///
/// let cup = Cup::new(0.04);
/// let mut held = SuctionCup::press(cup, 0.1);
/// held.pull.force = 300.0;
/// assert_eq!(held.hold(), Hold::Holds);
/// // Nothing can hold more than the pressure of the air on the area of the cup.
/// held.pull.force = OUTSIDE * cup.area();
/// assert_eq!(held.hold(), Hold::Off);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SuctionCup {
    /// The cup.
    pub cup: Cup,
    /// The pull on it.
    pub pull: Pull,
    /// Pressure times volume of the air below the cup, in joules. Only a leak changes it.
    pub air: f64,
    /// Seconds since it was pressed on.
    pub time: f64,
}

impl SuctionCup {
    /// Presses a cup down until only the share `left` of the air below it is still there, and lets go.
    #[must_use]
    pub fn press(cup: Cup, left: f64) -> Self {
        Self {
            cup,
            pull: Pull {
                force: 0.0,
                angle: 0.0,
            },
            air: left.clamp(0.0, 1.0) * OUTSIDE * cup.volume(cup.dome),
            time: 0.0,
        }
    }

    /// The part of the pull that goes straight away from the plate, and the part along it.
    #[must_use]
    pub fn parts(&self) -> [f64; 2] {
        let (sin, cos) = self.pull.angle.sin_cos();
        [self.pull.force * cos, self.pull.force * sin]
    }

    /// The height of the dome where all forces are in balance.
    #[must_use]
    pub fn dome(&self) -> f64 {
        let Cup {
            stiffness: k, dome, ..
        } = self.cup;
        // F + K (x₀ - x) = ½ A (p₀ - n / (½ A x)), times x.
        let b = self.parts()[0] + k * dome - 0.5 * self.cup.area() * OUTSIDE;
        (b + (b * b + 4.0 * k * self.air).sqrt()) / (2.0 * k)
    }

    /// Pressure of the air below the cup in pascals.
    #[must_use]
    pub fn pressure(&self) -> f64 {
        let volume = self.cup.volume(self.dome());
        if volume > 0.0 { self.air / volume } else { 0.0 }
    }

    /// How hard the air outside presses the cup onto the plate, in newtons: `Δp A`.
    #[must_use]
    pub fn suction(&self) -> f64 {
        (OUTSIDE - self.pressure()) * self.cup.area()
    }

    /// How the rim lies on the plate, or `None` if the cup is off.
    #[must_use]
    pub fn rim(&self) -> Option<Rim> {
        let [away, along] = self.parts();
        Rim::new(&self.cup, self.suction() - away, along * self.cup.handle)
    }

    /// Whether the cup holds.
    #[must_use]
    pub fn hold(&self) -> Hold {
        let [away, along] = self.parts();
        match self.rim() {
            None => Hold::Off,
            Some(rim) if rim.touching < PI => Hold::Opens,
            Some(_) if along > self.cup.friction * (self.suction() - away) => Hold::Slides,
            Some(_) => Hold::Holds,
        }
    }

    /// How fast air comes in, as pressure times volume, in watts.
    ///
    /// Air flows through the thin gap like a thick fluid. It gets thinner on its way, so the *squares*
    /// of the pressures count: `L g³ (p₀² - p²) / (24 η w)` for a rim with the length `L`, the width
    /// `w` and the gap `g`. Where the rim has lifted, the opening is so high that only the speed of
    /// sound limits the flow.
    #[must_use]
    pub fn leak(&self) -> f64 {
        const PARTS: usize = 72;
        let Some(rim) = self.rim() else {
            return 0.0;
        };
        let inside = self.pressure();
        if inside >= OUTSIDE {
            return 0.0;
        }
        let part = 2.0 * PI * self.cup.radius / PARTS as f64;
        let drive = (OUTSIDE * OUTSIDE - inside * inside) / (24.0 * AIR * self.cup.lip);
        // Near the outer pressure, the speed goes to zero too.
        let speed = FASTEST * (1.0 - inside / OUTSIDE).sqrt();
        (0..PARTS)
            .map(|i| {
                let angle = 2.0 * PI * (i as f64 + 0.5) / PARTS as f64;
                let gap = self.cup.gap + rim.lift(angle);
                part * (drive * gap.powi(3)).min(speed * OUTSIDE * gap)
            })
            .sum()
    }

    /// Seconds until the cup would be full of air, if the leak stayed as it is now.
    #[must_use]
    pub fn fills_in(&self) -> f64 {
        let missing = OUTSIDE * self.cup.volume(self.dome()) - self.air;
        missing.max(0.0) / self.leak()
    }

    /// Lets air leak in for some seconds. Nothing happens once the cup is off.
    pub fn step(&mut self, time: f64) {
        let mut left = time;
        while left > 0.0 {
            let part = left.min(0.02 * self.fills_in());
            // A leak that takes forever makes `part` infinite or not a number.
            if self.hold() == Hold::Off || !part.is_finite() || part <= 0.0 {
                break;
            }
            self.air += part * self.leak();
            self.time += part;
            left -= part;
            if self.fills_in() < 1e-9 {
                break;
            }
        }
    }

    /// Seconds from now until one side opens or the cup comes off, for the pull as it is.
    ///
    /// It is infinite if the pull is too weak for that, even when the cup is full of air.
    #[must_use]
    pub fn holds_for(&self) -> f64 {
        let mut cup = *self;
        let closed = |cup: &Self| matches!(cup.hold(), Hold::Holds | Hold::Slides);
        let start = self.time;
        for _ in 0..2000 {
            let step = 0.01 * cup.fills_in();
            if !closed(&cup) {
                return cup.time - start;
            }
            if !step.is_finite() || cup.suction() < 1e-3 {
                break;
            }
            cup.air += step * cup.leak();
            cup.time += step;
        }
        f64::INFINITY
    }

    /// The pulls in newtons, under an angle in radians, at which one side of the rim opens and at which
    /// the cup starts to slide. The smaller one counts.
    #[must_use]
    pub fn limits(&self, angle: f64) -> [f64; 2] {
        let find = |fails: &dyn Fn(&Self) -> bool| {
            let mut cup = *self;
            let (mut low, mut high) = (0.0, 20.0 * OUTSIDE * self.cup.area());
            for _ in 0..50 {
                let force = 0.5 * (low + high);
                cup.pull = Pull { force, angle };
                if fails(&cup) {
                    high = force;
                } else {
                    low = force;
                }
            }
            low
        };
        let opens = |cup: &Self| cup.rim().is_none_or(|rim| rim.touching < PI);
        let slides = |cup: &Self| {
            let [away, along] = cup.parts();
            along > cup.cup.friction * (cup.suction() - away)
        };
        [find(&opens), find(&slides)]
    }
}
