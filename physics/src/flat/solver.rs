//! Soft contacts with small steps (Catto, "Solver2D", 2024, and Box2D v3).
//!
//! Each step is cut into substeps. A substep moves the bodies with soft constraints, which push
//! overlapping bodies apart gently, and then solves the speeds once more without this push, so
//! that it adds no energy.

use super::math::{Rot, Vec2, turning};
use std::f32::consts::TAU;

/// Factors of a soft constraint for one substep.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Soft {
    /// Speed per error.
    pub rate: f32,
    /// Share of the mass that the constraint uses.
    pub mass: f32,
    /// Share of the old impulse that it gives back.
    pub impulse: f32,
}

impl Soft {
    pub const HARD: Self = Self {
        rate: 0.0,
        mass: 1.0,
        impulse: 0.0,
    };

    pub fn new(hertz: f32, damping: f32, h: f32) -> Self {
        if hertz <= 0.0 {
            return Self {
                rate: 0.0,
                mass: 0.0,
                impulse: 1.0,
            };
        }
        let omega = TAU * hertz;
        let a1 = 2.0 * damping + h * omega;
        let a2 = h * omega * a1;
        let a3 = 1.0 / (1.0 + a2);
        Self {
            rate: omega / a1,
            mass: a2 * a3,
            impulse: a3,
        }
    }

    /// New impulse for an error that should become zero.
    #[inline]
    pub fn next(self, old: f32, error: f32, speed: f32, mass: f32) -> f32 {
        old - mass * self.mass * (speed + self.rate * error) - self.impulse * old
    }
}

/// What the solver knows about a body.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct State {
    pub velocity: Vec2,
    pub spin: f32,
    /// Way and turn since the start of the step.
    pub moved: Vec2,
    pub turn: f32,
    pub turned: Rot,
    pub inv_mass: f32,
    pub inv_inertia: f32,
    /// Center of mass at the start of the step.
    pub start: Vec2,
}

impl State {
    #[inline]
    pub fn push(&mut self, impulse: Vec2, at: Vec2) {
        self.velocity += impulse * self.inv_mass;
        self.spin += self.inv_inertia * at.cross(impulse);
    }

    #[inline]
    pub fn advance(&mut self, h: f32) {
        self.moved += self.velocity * h;
        self.turn += self.spin * h;
        self.turned = Rot::new(self.turn);
    }
}

/// One point of a contact.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContactPoint {
    /// From the center of the first body, at the start of the step.
    pub from_a: Vec2,
    /// From the center of the second body.
    pub from_b: Vec2,
    /// Gap at the start of the step, negative if the bodies overlap.
    pub separation: f32,
    /// Push along the normal per substep in newton seconds.
    pub normal_impulse: f32,
    /// Friction per substep.
    pub tangent_impulse: f32,
    /// Corners that made the point.
    pub feature: u32,
    pub(super) most: f32,
    /// Speed along the normal before the step.
    pub(super) approach: f32,
    /// Gap without the parts that change with the rotation.
    pub(super) base: f32,
    pub(super) normal_mass: f32,
    pub(super) tangent_mass: f32,
}

impl ContactPoint {
    pub(super) fn new(from_a: Vec2, from_b: Vec2, separation: f32, feature: u32) -> Self {
        Self {
            from_a,
            from_b,
            separation,
            feature,
            ..Self::default()
        }
    }
}

/// Two parts that touch or nearly touch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Contact {
    pub(super) key: u64,
    /// First body.
    pub a: usize,
    /// Second body.
    pub b: usize,
    /// Unit normal from the first to the second body.
    pub normal: Vec2,
    /// Friction of the pair while the second body slides along the tangent, which is the normal
    /// turned clockwise, and against it.
    pub friction: [f32; 2],
    /// Bounce of the pair.
    pub restitution: f32,
    /// Largest rolling torque per newton of load, in meters.
    pub rolling: f32,
    /// Speed of the second surface along the tangent, against the first one.
    pub belt: f32,
    pub(super) points: [ContactPoint; 2],
    pub(super) count: usize,
    pub(super) active: bool,
    pub(super) rolling_impulse: f32,
    pub(super) rolling_mass: f32,
    pub(super) soft: Soft,
}

impl Contact {
    /// The points, one or two.
    pub fn points(&self) -> &[ContactPoint] {
        &self.points[..self.count]
    }

    /// Whether the bodies push each other.
    pub fn is_touching(&self) -> bool {
        self.points()
            .iter()
            .any(|p| p.normal_impulse > 0.0 || p.separation < 0.0)
    }

    /// Impulse of the hit in this step, in newton seconds. It is 0 for bodies that only rest on
    /// each other.
    pub fn blow(&self) -> f32 {
        let met = self.points().iter().filter(|p| p.most > 0.0);
        met.map(|p| p.normal_mass * (-p.approach).max(0.0)).sum()
    }

    /// Takes over the impulses of the same points in the last step.
    pub(super) fn continue_from(&mut self, old: &Self) {
        self.rolling_impulse = old.rolling_impulse;
        for p in &mut self.points[..self.count] {
            if let Some(q) = old.points().iter().find(|q| q.feature == p.feature) {
                p.normal_impulse = q.normal_impulse;
                p.tangent_impulse = q.tangent_impulse;
            }
        }
    }

    pub(super) fn prepare(&mut self, a: &State, b: &State, soft: Soft) {
        let (n, t) = (self.normal, self.normal.right());
        self.soft = soft;
        let mass = a.inv_mass + b.inv_mass;
        let turning_mass = a.inv_inertia + b.inv_inertia;
        self.rolling_mass = if turning_mass > 0.0 {
            1.0 / turning_mass
        } else {
            0.0
        };
        for p in &mut self.points[..self.count] {
            let along = |d: Vec2| {
                let (ra, rb) = (p.from_a.cross(d), p.from_b.cross(d));
                let k = mass + a.inv_inertia * ra * ra + b.inv_inertia * rb * rb;
                if k > 0.0 { 1.0 / k } else { 0.0 }
            };
            p.normal_mass = along(n);
            p.tangent_mass = along(t);
            p.base = p.separation - (p.from_b - p.from_a).dot(n);
            p.approach = speed_at(a, b, p).dot(n);
            p.most = 0.0;
        }
    }

    pub(super) fn warm_start(&self, a: &mut State, b: &mut State) {
        let (n, t) = (self.normal, self.normal.right());
        for p in self.points() {
            let impulse = n * p.normal_impulse + t * p.tangent_impulse;
            a.push(-impulse, p.from_a);
            b.push(impulse, p.from_b);
        }
        a.spin -= a.inv_inertia * self.rolling_impulse;
        b.spin += b.inv_inertia * self.rolling_impulse;
    }

    pub(super) fn solve(&mut self, a: &mut State, b: &mut State, h: f32, push: Option<f32>) {
        let (n, t) = (self.normal, self.normal.right());
        let load: f32 = self.points().iter().map(|p| p.normal_impulse).sum();

        if self.rolling > 0.0 {
            let most = self.rolling * load;
            let new =
                (self.rolling_impulse - self.rolling_mass * (b.spin - a.spin)).clamp(-most, most);
            let push = new - self.rolling_impulse;
            self.rolling_impulse = new;
            a.spin -= a.inv_inertia * push;
            b.spin += b.inv_inertia * push;
        }

        for p in &mut self.points[..self.count] {
            let speed = speed_at(a, b, p).dot(t) + self.belt;
            let [forth, back] = self.friction.map(|f| f * p.normal_impulse);
            let new = (p.tangent_impulse - p.tangent_mass * speed).clamp(-forth, back);
            let impulse = t * (new - p.tangent_impulse);
            p.tangent_impulse = new;
            a.push(-impulse, p.from_a);
            b.push(impulse, p.from_b);
        }

        // The normal comes last, because overlaps are worse than a bit of slip.
        for p in &mut self.points[..self.count] {
            let way = b.moved - a.moved + b.turned.apply(p.from_b) - a.turned.apply(p.from_a);
            let gap = way.dot(n) + p.base;
            let speed = speed_at(a, b, p).dot(n);
            let old = p.normal_impulse;
            let new = if gap > 0.0 {
                old - p.normal_mass * (speed + gap / h)
            } else if let Some(fastest) = push {
                let bias = (self.soft.rate * gap).max(-fastest);
                old - p.normal_mass * self.soft.mass * (speed + bias) - self.soft.impulse * old
            } else {
                old - p.normal_mass * speed
            }
            .max(0.0);
            p.normal_impulse = new;
            p.most = p.most.max(new);
            let impulse = n * (new - old);
            a.push(-impulse, p.from_a);
            b.push(impulse, p.from_b);
        }
    }

    /// Gives back a share of the speed at which the bodies met.
    pub(super) fn bounce(&mut self, a: &mut State, b: &mut State, threshold: f32) {
        if self.restitution == 0.0 {
            return;
        }
        let n = self.normal;
        for p in &mut self.points[..self.count] {
            if p.approach > -threshold || p.most == 0.0 {
                continue;
            }
            let speed = speed_at(a, b, p).dot(n);
            let old = p.normal_impulse;
            let new = (old - p.normal_mass * (speed + self.restitution * p.approach)).max(0.0);
            p.normal_impulse = new;
            let impulse = n * (new - old);
            a.push(-impulse, p.from_a);
            b.push(impulse, p.from_b);
        }
    }
}

/// Speed of the second body against the first one at a point.
#[inline]
fn speed_at(a: &State, b: &State, p: &ContactPoint) -> Vec2 {
    b.velocity + turning(b.spin, p.from_b) - a.velocity - turning(a.spin, p.from_a)
}
