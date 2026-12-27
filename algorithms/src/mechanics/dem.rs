//! Grains: sand, seeds or pills as balls that touch, the discrete element method.
//!
//! Each grain is a body of its own. Where two of them overlap a little, a spring pushes them apart,
//! and a second spring holds them sideways until it pulls harder than friction allows. Then the
//! contact slips. Newton's law moves and turns every grain, thousands of steps per second. Nobody
//! programs the arch that blocks an outlet, it follows from the contacts.
//!
//! The method is from Cundall and Strack, *A discrete numerical model for granular assemblies*,
//! 1979, and the springs are from Hertz and from Mindlin, *Compliance of elastic bodies in
//! contact*, 1949. All grains are balls whose centers stay in one plane, like marbles between two
//! panes of glass that they do not feel. A step costs O(n) for n grains.

use crate::more_statistic::Pcg32;
use std::collections::VecDeque;
use std::f64::consts::{PI, TAU};
use std::fmt;

/// What grains and walls are made of, in kilograms, meters and seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    /// Young's modulus in pascals. Softer grains allow longer steps.
    pub young: f64,
    /// Poisson's ratio, from 0 to 0.5.
    pub poisson: f64,
    /// Mass per volume.
    pub density: f64,
    /// Part of the speed that is left after a straight bounce, from 0.15 to 1. This is the
    /// coefficient of restitution.
    pub bounce: f64,
    /// Coefficient of friction μ: largest sideways force divided by the normal force.
    pub friction: f64,
}

/// A number of the material, a grain or a hopper that is not possible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Impossible(pub &'static str);

impl fmt::Display for Impossible {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is not possible", self.0)
    }
}

impl std::error::Error for Impossible {}

/// The two forces in a contact, in newtons.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Touch {
    /// Pushes the two apart. Dry grains never pull, so it is not negative.
    pub normal: f64,
    /// Acts along the contact, against the shift between the two surfaces.
    pub sideways: f64,
    /// Whether friction is at its limit.
    pub slips: bool,
}

/// Turns the overlap of two balls into forces (Hertz and Mindlin, with damping).
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::dem::{ContactLaw, Material};
///
/// let rubber = Material { young: 2e6, poisson: 0.3, density: 1000.0, bounce: 0.5, friction: 0.5 };
/// let law = ContactLaw::between(&rubber, [0.01, 0.004], [0.01, 0.004]);
/// let force = |overlap| law.force(overlap, 0.0, &mut 0.0, 0.0, 0.0).normal;
/// // Four times the overlap gives eight times the force, because 4^1.5 = 8.
/// assert!((force(4e-4) / force(1e-4) - 8.0).abs() < 1e-9);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactLaw {
    /// 4/3·E*·√R*, so that the normal force is this times overlap^1.5.
    pub(super) normal: f64,
    /// 8·G*·√R*, so that the sideways stiffness is this times √overlap.
    pub(super) sideways: f64,
    pub(super) normal_damping: f64,
    pub(super) sideways_damping: f64,
    pub(super) friction: f64,
}

impl ContactLaw {
    /// The law between two balls, each given by its radius and mass.
    #[must_use]
    pub fn between(material: &Material, [r, m]: [f64; 2], [s, n]: [f64; 2]) -> Self {
        let damping = damping(material.bounce);
        Self::new(material, damping, r * s / (r + s), m * n / (m + n))
    }

    /// The law between a ball and a flat wall that does not move.
    #[must_use]
    pub fn with_wall(material: &Material, [radius, mass]: [f64; 2]) -> Self {
        Self::new(material, damping(material.bounce), radius, mass)
    }

    /// `radius` and `mass` are those of the pair: 1/R* = 1/r + 1/s, and the same for the mass.
    fn new(material: &Material, damping: f64, radius: f64, mass: f64) -> Self {
        let Material { young, poisson, .. } = *material;
        // Both sides have the same material, which gives the factors 2 and 4.
        let stiff = young / (2.0 * (1.0 - poisson * poisson));
        let shear = young / (4.0 * (1.0 + poisson) * (2.0 - poisson));
        let normal = 4.0 / 3.0 * stiff * radius.sqrt();
        let sideways = 8.0 * shear * radius.sqrt();
        // Damping that grows with the fourth root of the overlap takes the same part of any speed
        // (Tsuji, Tanaka and Ishida, 1992).
        Self {
            normal,
            sideways,
            normal_damping: 5.0_f64.sqrt() * damping * (normal * mass).sqrt(),
            sideways_damping: 2.0 * (5.0_f64 / 6.0).sqrt() * damping * (sideways * mass).sqrt(),
            friction: material.friction,
        }
    }

    /// The forces at an overlap above zero.
    ///
    /// `closing` is the speed with which the overlap grows, and `slip` the sideways speed of one
    /// surface over the other. `slide` is the memory of the contact: how far the sideways spring is
    /// stretched. It starts at 0 when the two touch, and this function moves it on by `time`.
    #[inline]
    pub fn force(
        &self,
        overlap: f64,
        closing: f64,
        slide: &mut f64,
        slip: f64,
        time: f64,
    ) -> Touch {
        let root = overlap.sqrt();
        let quarter = root.sqrt();
        let push = self.normal * overlap * root + self.normal_damping * quarter * closing;
        let normal = push.max(0.0);

        *slide += slip * time;
        let stiffness = self.sideways * root;
        let pull = -stiffness * *slide - self.sideways_damping * quarter * slip;
        let limit = self.friction * normal;
        let slips = pull.abs() > limit;
        let sideways = if slips { limit.copysign(pull) } else { pull };
        if slips {
            // The spring slides along and stays as long as friction can hold it.
            *slide = -sideways / stiffness;
        }
        Touch {
            normal,
            sideways,
            slips,
        }
    }

    /// How stiff the contact is against more overlap.
    fn stiffness(&self, overlap: f64) -> f64 {
        1.5 * self.normal * overlap.sqrt()
    }
}

/// How much damping a bounce needs, as a part of the damping at which nothing swings any more.
///
/// Antypov and Elliott (2011) turn the damped spring of Hertz into a linear one. That one lets go
/// when its force reaches zero, and then exp(−2·d·acos(d) / √(1 − d²)) of the speed is left for a
/// damping d. There is no formula for the other direction, so this halves an interval.
fn damping(bounce: f64) -> f64 {
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for _ in 0..50 {
        let d = 0.5 * (low + high);
        let left = (-2.0 * d * d.acos() / (1.0 - d * d).sqrt()).exp();
        *(if left > bounce { &mut low } else { &mut high }) = d;
    }
    low
}

/// A ball that can move in the plane and turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grain {
    /// Center in meters.
    pub place: [f64; 2],
    /// Speed of the center.
    pub speed: [f64; 2],
    /// How far it has turned, counterclockwise, in radians.
    pub angle: f64,
    /// Radians per second.
    pub spin: f64,
    /// Radius.
    pub radius: f64,
}

impl Grain {
    /// A grain at rest.
    #[must_use]
    pub fn new(place: [f64; 2], radius: f64) -> Self {
        Self {
            place,
            speed: [0.0; 2],
            angle: 0.0,
            spin: 0.0,
            radius,
        }
    }
}

/// Two grains that touch or soon could, or a grain and a wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// Index of the first grain.
    pub a: usize,
    /// Index of the second grain. From the number of grains on, it is a wall.
    pub b: usize,
    /// Average normal force during the last call of [`Grains::advance`].
    pub force: f64,
    law: ContactLaw,
    slide: f64,
}

/// Grains and straight walls.
#[derive(Debug, Clone)]
pub struct Grains {
    /// The grains. You may move them, but not add or remove any.
    pub grains: Vec<Grain>,
    /// Both ends of each wall. A wall may move slowly, but its speed gives no push.
    pub walls: Vec<[[f64; 2]; 2]>,
    /// Acceleration of all grains.
    pub gravity: [f64; 2],
    material: Material,
    /// Coefficient of friction between a grain and a wall.
    wall_friction: f64,
    damping: f64,
    masses: Vec<f64>,
    /// All pairs that are close, sorted by their indices.
    contacts: Vec<Contact>,
    /// Where grains and walls were when the list of contacts was made.
    listed: (Vec<[f64; 2]>, Vec<[[f64; 2]; 2]>),
    /// Indices of the grains from left to right.
    order: Vec<usize>,
    /// Force and torque on each grain.
    forces: Vec<[f64; 3]>,
    /// Pairs count as close up to this gap.
    gap: f64,
    time_step: f64,
    deepest: f64,
}

/// The time step is made for grains that all six neighbors press this part of the radius deep. In a
/// hard hit of only two grains, the overlap may be many times deeper, because nothing else pushes.
const SQUEEZED: f64 = 0.1;

impl Grains {
    /// Puts grains between walls, with gravity downwards.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if a number of the material or a radius is out of range.
    pub fn new(
        material: Material,
        grains: Vec<Grain>,
        walls: Vec<[[f64; 2]; 2]>,
    ) -> Result<Self, Impossible> {
        let positive = |x: f64| x.is_finite() && x > 0.0;
        if !(positive(material.young) && positive(material.density)) {
            return Err(Impossible("this stiffness or density"));
        }
        if !(0.0..=0.5).contains(&material.poisson) || !(0.15..=1.0).contains(&material.bounce) {
            return Err(Impossible("this Poisson's ratio or bounce"));
        }
        if !(0.0..=10.0).contains(&material.friction) {
            return Err(Impossible("this friction"));
        }
        if !grains.iter().all(|g| positive(g.radius)) {
            return Err(Impossible("a grain without a size"));
        }
        let mass = |g: &Grain| material.density * 4.0 / 3.0 * PI * g.radius.powi(3);
        let masses: Vec<f64> = grains.iter().map(mass).collect();
        // Let S be the stiffness of a contact with a wall. The fastest swing in a dense packing,
        // where all six neighbors go and turn the other way, has ω = 4.6·√(S / m) at most, and the
        // contacts damp it by the ratio z = 3.6·damping (both from the matrix of a hexagonal
        // packing, for every Poisson's ratio). Then symplectic Euler is stable up to a step of
        // 2 / ω·(√(1 + z²) − z).
        let damping = damping(material.bounce);
        let z = 3.6 * damping;
        let longest = grains.iter().zip(&masses).map(|(g, &mass)| {
            let law = ContactLaw::new(&material, damping, g.radius, mass);
            let slowest = (mass / law.stiffness(SQUEEZED * g.radius)).sqrt();
            2.0 / 4.6 * (z.hypot(1.0) - z) * slowest
        });
        let time_step = longest.fold(f64::MAX, f64::min);
        let largest = grains.iter().map(|g| g.radius).fold(0.0, f64::max);
        let smallest = grains.iter().map(|g| g.radius).fold(f64::MAX, f64::min);
        Ok(Self {
            gravity: [0.0, -9.81],
            wall_friction: material.friction,
            material,
            damping,
            masses,
            contacts: Vec::new(),
            listed: Default::default(),
            order: (0..grains.len()).collect(),
            forces: vec![[0.0; 3]; grains.len()],
            // A large grain among small ones would else have half of the box on its list.
            gap: 0.7 * largest.min(1.3 * smallest),
            time_step,
            deepest: 0.0,
            grains,
            walls,
        })
    }

    /// Mass of each grain.
    #[must_use]
    pub fn masses(&self) -> &[f64] {
        &self.masses
    }

    /// The longest step that is taken, in seconds. It follows from stiffness and mass.
    #[must_use]
    pub fn time_step(&self) -> f64 {
        self.time_step
    }

    /// Changes the friction of all contacts, also of those with walls.
    pub fn set_friction(&mut self, friction: f64) {
        self.material.friction = friction;
        self.wall_friction = friction;
        for contact in &mut self.contacts {
            contact.law.friction = friction;
        }
    }

    /// Changes the friction between grains and walls only.
    pub fn set_wall_friction(&mut self, friction: f64) {
        self.wall_friction = friction;
        for contact in &mut self.contacts {
            if contact.b >= self.grains.len() {
                contact.law.friction = friction;
            }
        }
    }

    /// Moves everything by `time` seconds in equal steps. Returns the number of steps.
    pub fn advance(&mut self, time: f64) -> usize {
        let steps = (time / self.time_step).ceil().max(1.0) as usize;
        for contact in &mut self.contacts {
            contact.force = 0.0;
        }
        self.deepest = 0.0;
        for _ in 0..steps {
            self.step(time / steps as f64, 1.0 / steps as f64);
        }
        steps
    }

    /// The contacts that carry a force.
    pub fn contacts(&self) -> impl Iterator<Item = &Contact> {
        self.contacts.iter().filter(|c| c.force > 0.0)
    }

    /// The place where the other side of a contact is: a center, or the nearest point of a wall.
    #[must_use]
    pub fn other_side(&self, contact: &Contact) -> [f64; 2] {
        match self.grains.get(contact.b) {
            Some(grain) => grain.place,
            None => nearest(
                self.grains[contact.a].place,
                self.walls[contact.b - self.grains.len()],
            ),
        }
    }

    /// The deepest overlap during the last call of [`advance`](Self::advance), as a part of the
    /// radius of the smaller grain.
    #[must_use]
    pub fn deepest(&self) -> f64 {
        self.deepest
    }

    /// Energy of moving, turning and height. The energy in the springs is not part of it.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let one = |(g, m): (&Grain, &f64)| {
            let moving = g.speed[0].powi(2) + g.speed[1].powi(2);
            let turning = 0.4 * (g.radius * g.spin).powi(2);
            let height = self.gravity[0] * g.place[0] + self.gravity[1] * g.place[1];
            m * (0.5 * (moving + turning) - height)
        };
        self.grains.iter().zip(&self.masses).map(one).sum()
    }

    /// One step of `time` seconds. `share` is its part of the whole call of `advance`.
    fn step(&mut self, time: f64, share: f64) {
        if self.is_stale() {
            self.list();
        }
        let grains = &mut self.grains;
        for (force, mass) in self.forces.iter_mut().zip(&self.masses) {
            *force = [mass * self.gravity[0], mass * self.gravity[1], 0.0];
        }
        for contact in &mut self.contacts {
            let a = &grains[contact.a];
            let other = grains.get(contact.b);
            let (to, reach, small) = match other {
                Some(b) => (b.place, a.radius + b.radius, a.radius.min(b.radius)),
                None => {
                    let wall = self.walls[contact.b - grains.len()];
                    (nearest(a.place, wall), a.radius, a.radius)
                }
            };
            let way = [to[0] - a.place[0], to[1] - a.place[1]];
            let square = way[0] * way[0] + way[1] * way[1];
            if square >= reach * reach || square == 0.0 {
                contact.slide = 0.0; // they let go, and the contact forgets
                continue;
            }
            let distance = square.sqrt();
            self.deepest = self.deepest.max((reach - distance) / small);
            // From a to b, and the same turned to the left.
            let normal = [way[0] / distance, way[1] / distance];
            let along = [-normal[1], normal[0]];
            // How far the contact is away from both centers.
            let arm = distance * a.radius / reach;
            let (speed, spins) = match other {
                Some(b) => (b.speed, a.spin * arm + b.spin * (distance - arm)),
                None => ([0.0; 2], a.spin * distance),
            };
            let away = [speed[0] - a.speed[0], speed[1] - a.speed[1]];
            let closing = -(away[0] * normal[0] + away[1] * normal[1]);
            let slip = away[0] * along[0] + away[1] * along[1] - spins;
            let slide = &mut contact.slide;
            let touch = (contact.law).force(reach - distance, closing, slide, slip, time);
            contact.force += share * touch.normal;

            let push = [0, 1].map(|k| touch.normal * normal[k] + touch.sideways * along[k]);
            let force = &mut self.forces[contact.a];
            force[0] -= push[0];
            force[1] -= push[1];
            force[2] -= touch.sideways * if other.is_some() { arm } else { distance };
            if other.is_some() {
                let force = &mut self.forces[contact.b];
                force[0] += push[0];
                force[1] += push[1];
                force[2] -= touch.sideways * (distance - arm);
            }
        }
        // Symplectic Euler: first the speeds, then the places with the new speeds.
        for ((grain, force), mass) in grains.iter_mut().zip(&self.forces).zip(&self.masses) {
            grain.speed[0] += time * force[0] / mass;
            grain.speed[1] += time * force[1] / mass;
            // The moment of inertia of a ball is 2/5·m·r².
            grain.spin += time * force[2] / (0.4 * mass * grain.radius * grain.radius);
            grain.place[0] += time * grain.speed[0];
            grain.place[1] += time * grain.speed[1];
            grain.angle += time * grain.spin;
        }
    }

    /// Whether something moved so far that a pair which is not in the list could touch.
    fn is_stale(&self) -> bool {
        let far = |a: [f64; 2], b: [f64; 2]| {
            let [x, y] = [a[0] - b[0], a[1] - b[1]];
            x * x + y * y > 0.25 * self.gap * self.gap
        };
        let (places, walls) = &self.listed;
        places.len() != self.grains.len()
            || self
                .grains
                .iter()
                .zip(places)
                .any(|(g, p)| far(g.place, *p))
            || self
                .walls
                .iter()
                .zip(walls)
                .any(|(w, l)| (0..2).any(|i| far(w[i], l[i])))
    }

    /// Lists all pairs that are close. It sorts the grains by x, so that each one only has to look
    /// at the few that come next.
    fn list(&mut self) {
        let grains = &self.grains;
        let left = |i: &usize| grains[*i].place[0];
        self.order
            .sort_unstable_by(|i, j| left(i).total_cmp(&left(j)));
        let widest = grains.iter().map(|g| g.radius).fold(0.0, f64::max);
        let mut pairs = Vec::with_capacity(self.contacts.len() + grains.len());
        for (k, &i) in self.order.iter().enumerate() {
            let g = &grains[i];
            let close = |[x, y]: [f64; 2], radius: f64| {
                let ([dx, dy], reach) = ([x - g.place[0], y - g.place[1]], radius + self.gap);
                dx * dx + dy * dy < reach * reach
            };
            for &j in &self.order[k + 1..] {
                let h = &grains[j];
                if h.place[0] - g.place[0] > g.radius + widest + self.gap {
                    break;
                }
                if close(h.place, g.radius + h.radius) {
                    pairs.push((i.min(j), i.max(j)));
                }
            }
            for (w, wall) in self.walls.iter().enumerate() {
                if close(nearest(g.place, *wall), g.radius) {
                    pairs.push((i, grains.len() + w));
                }
            }
        }
        // Both lists are sorted, so one walk along them finds the pairs that were close before. They
        // keep their memory.
        pairs.sort_unstable();
        let mut old = std::mem::take(&mut self.contacts).into_iter().peekable();
        let contacts = pairs.into_iter().map(|(a, b)| {
            while old.next_if(|o| (o.a, o.b) < (a, b)).is_some() {}
            let same = old.next_if(|o| (o.a, o.b) == (a, b));
            same.unwrap_or_else(|| Contact {
                a,
                b,
                force: 0.0,
                law: self.law(a, b),
                slide: 0.0,
            })
        });
        self.contacts = contacts.collect();
        self.listed.0.clear();
        self.listed.0.extend(self.grains.iter().map(|g| g.place));
        self.listed.1.clone_from(&self.walls);
    }

    /// The law between a grain and another one, or a wall.
    fn law(&self, a: usize, b: usize) -> ContactLaw {
        let (r, m) = (self.grains[a].radius, self.masses[a]);
        let Some(other) = self.grains.get(b) else {
            let mut law = ContactLaw::new(&self.material, self.damping, r, m);
            law.friction = self.wall_friction;
            return law;
        };
        let (s, n) = (other.radius, self.masses[b]);
        let (radius, mass) = (r * s / (r + s), m * n / (m + n));
        ContactLaw::new(&self.material, self.damping, radius, mass)
    }
}

/// The point of a wall that is nearest to a place.
#[inline]
fn nearest([x, y]: [f64; 2], [from, to]: [[f64; 2]; 2]) -> [f64; 2] {
    let way = [to[0] - from[0], to[1] - from[1]];
    let along = (x - from[0]) * way[0] + (y - from[1]) * way[1];
    let square = (way[0] * way[0] + way[1] * way[1]).max(f64::MIN_POSITIVE);
    let part = (along / square).clamp(0.0, 1.0);
    [from[0] + part * way[0], from[1] + part * way[1]]
}

/// A funnel full of grains. What falls out comes back in at the top.
#[derive(Debug, Clone)]
pub struct Hopper {
    /// The grains in the funnel. Its walls are two slopes, two upright walls and a lid.
    pub inside: Grains,
    random: Pcg32,
    /// Half of the opening, now and where it is going.
    opening: [f64; 2],
    clock: f64,
    /// Seconds for which it still shakes.
    shaking: f64,
    passed: usize,
    /// When the last grains came out.
    recent: VecDeque<f64>,
}

/// Radius of the middle grain of a hopper. The others are up to a tenth smaller or larger, so
/// that they do not form a crystal.
pub const RADIUS: f64 = 0.01;
/// Half of the width between the upright walls.
pub const HALF_WIDTH: f64 = 0.28;
/// Upper end of the walls. The slopes go down at 45° and would meet at height 0.
pub const TOP: f64 = 0.49;
/// Grains that come back start at this height.
const DROP: f64 = 0.45;
/// Below this height, a grain has left.
const BOTTOM: f64 = -0.11;
/// The slopes get longer or shorter with this speed at most, in meters per second.
const GATE: f64 = 0.1;
/// Largest acceleration and turns per second of the shaking.
const SHAKE: [f64; 2] = [35.0, 12.0];
/// Seconds over which the flow is counted.
const WINDOW: f64 = 2.0;

impl Hopper {
    /// Soft rubber. Glass is 35 000 times stiffer and would need more than 100 times as many steps.
    pub const RUBBER: Material = Material {
        young: 2e6,
        poisson: 0.3,
        density: 1000.0,
        bounce: 0.5,
        friction: 0.5,
    };

    /// Fills a hopper with soft rubber balls. `opening` is the width of the hole in meters.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if there is no space for so many grains, or the opening does not fit.
    pub fn new(count: usize, opening: f64, friction: f64, seed: u64) -> Result<Self, Impossible> {
        let half = half_opening(opening)?;
        let mut random = Pcg32::new(seed);
        let largest = 1.1 * RADIUS;
        // Rows of grains from the outlet to the top, shifted so that each lies in a gap below.
        let mut grains = Vec::with_capacity(count);
        let mut row = 0;
        while grains.len() < count {
            let y = half + largest + f64::from(row) * 1.75 * largest;
            if y > DROP - 2.0 * largest {
                return Err(Impossible("so many grains"));
            }
            // A slope of 45° is closer than it looks from the side.
            let free =
                HALF_WIDTH.min(y) - if y < HALF_WIDTH + largest { 1.5 } else { 1.0 } * largest;
            let mut x = -free + f64::from(row % 2) * largest;
            while x <= free && grains.len() < count {
                let radius = RADIUS * (0.9 + 0.2 * random.unit());
                grains.push(Grain::new([x, y], radius));
                x += 2.01 * largest;
            }
            row += 1;
        }
        let rubber = Material {
            friction,
            ..Self::RUBBER
        };
        Ok(Self {
            inside: Grains::new(rubber, grains, walls(half).to_vec())?,
            random,
            opening: [half; 2],
            clock: 0.0,
            shaking: 0.0,
            passed: 0,
            recent: VecDeque::new(),
        })
    }

    /// Moves everything by `time` seconds, and puts grains that fell out back in at the top.
    pub fn advance(&mut self, time: f64) {
        let [now, goal] = self.opening;
        self.opening[0] = now + (goal - now).clamp(-GATE * time, GATE * time);
        self.inside.walls.copy_from_slice(&walls(self.opening[0]));
        // The hopper stands still in this picture, so the shaking acts on the grains.
        self.inside.gravity[0] = if self.shaking > 0.0 {
            SHAKE[0] * (TAU * SHAKE[1] * self.shaking).sin()
        } else {
            0.0
        };
        self.inside.advance(time);
        self.shaking = (self.shaking - time).max(0.0);
        self.clock += time;

        for i in 0..self.inside.grains.len() {
            if self.inside.grains[i].place[1] < BOTTOM {
                self.bring_back(i);
            }
        }
        while self
            .recent
            .front()
            .is_some_and(|t| *t < self.clock - WINDOW)
        {
            self.recent.pop_front();
        }
    }

    /// Puts a grain in at the top, at a place where it touches nothing. If there is none, it waits.
    fn bring_back(&mut self, index: usize) {
        let grains = &mut self.inside.grains;
        let radius = grains[index].radius;
        for _ in 0..8 {
            let x = (HALF_WIDTH - 1.2 * radius) * (2.0 * self.random.unit() - 1.0);
            let free = |g: &Grain| (g.place[0] - x).hypot(g.place[1] - DROP) > g.radius + radius;
            if grains.iter().all(free) {
                let angle = grains[index].angle;
                grains[index] = Grain::new([x, DROP], radius);
                grains[index].angle = angle;
                self.passed += 1;
                self.recent.push_back(self.clock);
                return;
            }
        }
        // It waits below the picture, and tries again next time.
        grains[index].speed = [0.0; 2];
    }

    /// Opens or closes the hole slowly to a width in meters.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if the width does not fit.
    pub fn set_opening(&mut self, opening: f64) -> Result<(), Impossible> {
        self.opening[1] = half_opening(opening)?;
        Ok(())
    }

    /// Shakes the hopper from side to side for a quarter of a second. During that time, it does not
    /// listen, because starting again in the middle would push all grains to one side.
    pub fn shake(&mut self) {
        if self.shaking <= 0.0 {
            self.shaking = 3.0 / SHAKE[1];
        }
    }

    /// How far the hopper is pushed to the side by the shaking, in meters.
    #[must_use]
    pub fn shift(&self) -> f64 {
        SHAKE[0] / (TAU * SHAKE[1]).powi(2) * (TAU * SHAKE[1] * self.shaking).sin()
    }

    /// How many grains came out until now.
    #[must_use]
    pub fn passed(&self) -> usize {
        self.passed
    }

    /// Grains per second, during the last two seconds.
    #[must_use]
    pub fn flow(&self) -> f64 {
        self.recent.len() as f64 / WINDOW.min(self.clock.max(0.1))
    }

    /// Whether no grain came out for a second.
    #[must_use]
    pub fn is_blocked(&self) -> bool {
        self.clock > 1.0 && self.recent.back().is_none_or(|t| *t < self.clock - 1.0)
    }
}

fn half_opening(opening: f64) -> Result<f64, Impossible> {
    let half = 0.5 * opening;
    if (1.3 * RADIUS..=0.9 * HALF_WIDTH).contains(&half) {
        Ok(half)
    } else {
        Err(Impossible("this opening"))
    }
}

/// Both slopes of a funnel with half of the opening, the upright walls above them, and a lid.
fn walls(half: f64) -> [[[f64; 2]; 2]; 5] {
    let slope = |side: f64| [[side * HALF_WIDTH, HALF_WIDTH], [side * half, half]];
    let upright = |side: f64| [[side * HALF_WIDTH, TOP], [side * HALF_WIDTH, HALF_WIDTH]];
    let lid = [[-HALF_WIDTH, TOP], [HALF_WIDTH, TOP]];
    [slope(-1.0), slope(1.0), upright(-1.0), upright(1.0), lid]
}
