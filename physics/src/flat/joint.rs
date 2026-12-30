//! Joints between two bodies, or between a body and the world.

use super::math::{Rot, Vec2, turning};
use super::solver::{Soft, State};

/// Turns a hinge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motor {
    /// Wanted spin of the second body against the first one, in radians per second.
    pub speed: f32,
    /// Largest torque in newton meters.
    pub torque: f32,
}

/// A spring and its damper, by how fast it swings. This does not depend on the masses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// Swings per second.
    pub hertz: f32,
    /// 0 swings forever, and 1 comes to rest without swinging.
    pub damping: f32,
}

/// What a joint does. Points are in the world at the time when the joint is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Link {
    /// Both bodies turn around one point.
    Hinge {
        /// The point.
        at: Vec2,
        /// Smallest and largest angle, from the angle at the start.
        limits: Option<[f32; 2]>,
        /// Turns it.
        motor: Option<Motor>,
        /// Lets the point give way, for example as the suspension of a wheel.
        spring: Option<Spring>,
    },
    /// Both bodies move as one.
    Weld {
        /// The point.
        at: Vec2,
        /// Lets the bodies bend against each other.
        spring: Option<Spring>,
    },
    /// Keeps the distance of two points.
    Rod {
        /// Point of the first body.
        a: Vec2,
        /// Point of the second body.
        b: Vec2,
    },
    /// Keeps two points from going farther apart than `length`.
    Rope {
        /// Point of the first body.
        a: Vec2,
        /// Point of the second body.
        b: Vec2,
        /// Length, or the distance of the points.
        length: Option<f32>,
    },
    /// Pulls and pushes two points to a distance.
    Spring {
        /// Point of the first body.
        a: Vec2,
        /// Point of the second body.
        b: Vec2,
        /// Length at rest, or the distance of the points.
        length: Option<f32>,
        /// Stiffness and damping.
        spring: Spring,
    },
    /// Pulls a point of the second body to a target, for example to the mouse.
    Pull {
        /// Point of the body.
        at: Vec2,
        /// Where it should go. It may be changed at any time.
        target: Vec2,
        /// Stiffness and damping.
        spring: Spring,
        /// Largest force in newtons.
        force: f32,
    },
}

/// Everything about a new joint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointDef {
    /// First body, or `None` for the world.
    pub a: Option<usize>,
    /// Second body.
    pub b: usize,
    /// What it does.
    pub link: Link,
    /// Whether the two bodies collide with each other.
    pub collide: bool,
    /// Force in newtons at which it breaks.
    pub strength: f32,
}

impl JointDef {
    /// A joint that never breaks, between bodies that do not collide.
    pub fn new(a: Option<usize>, b: usize, link: Link) -> Self {
        Self {
            a,
            b,
            link,
            collide: false,
            strength: f32::INFINITY,
        }
    }
}

/// A joint in a world.
#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    /// First body, or `None` for the world.
    pub a: Option<usize>,
    /// Second body.
    pub b: usize,
    /// What it does. Stiffness, motors, limits and the target may be changed at any time.
    pub link: Link,
    /// Whether the two bodies collide with each other.
    pub collide: bool,
    /// Force in newtons at which it breaks.
    pub strength: f32,
    /// A broken joint does nothing any more.
    pub broken: bool,
    /// Anchor in the frame of the first body, from its center of mass, or in the world.
    pub(super) local_a: Vec2,
    /// Anchor in the frame of the second body, from its center of mass.
    pub(super) local_b: Vec2,
    pub(super) length: f32,
    pub(super) angle: f32,
    impulse: Vec2,
    turn: f32,
    lower: f32,
    upper: f32,
    prepared: Prepared,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Prepared {
    ra: Vec2,
    rb: Vec2,
    /// From the center of the first body to the one of the second.
    centers: Vec2,
    angle: f32,
    /// One over the inverse inertias.
    turn_mass: f32,
    stiff: Soft,
    spring: Soft,
    h: f32,
}

impl Joint {
    pub(super) fn new(
        def: &JointDef,
        local_a: Vec2,
        local_b: Vec2,
        distance: f32,
        angle: f32,
    ) -> Self {
        let length = match def.link {
            Link::Rope { length, .. } | Link::Spring { length, .. } => {
                length.unwrap_or(distance).max(0.0)
            }
            _ => distance,
        };
        Self {
            a: def.a,
            b: def.b,
            link: def.link,
            collide: def.collide,
            strength: def.strength,
            broken: false,
            local_a,
            local_b,
            length,
            angle,
            impulse: Vec2::ZERO,
            turn: 0.0,
            lower: 0.0,
            upper: 0.0,
            prepared: Prepared::default(),
        }
    }

    /// Whether it is a line between two points, which a blade can cross.
    pub fn is_line(&self) -> bool {
        matches!(
            self.link,
            Link::Rod { .. } | Link::Rope { .. } | Link::Spring { .. }
        )
    }

    /// Force on the second body in newtons during the last step.
    pub fn force(&self) -> f32 {
        if self.prepared.h > 0.0 {
            self.impulse.length() / self.prepared.h
        } else {
            0.0
        }
    }

    pub(super) fn prepare(
        &mut self,
        [a, b]: [&State; 2],
        [angle_a, angle_b]: [f32; 2],
        stiff: Soft,
        h: f32,
    ) {
        let turning = a.inv_inertia + b.inv_inertia;
        let spring = match self.link {
            Link::Hinge { spring, .. } | Link::Weld { spring, .. } => spring,
            Link::Spring { spring, .. } | Link::Pull { spring, .. } => Some(spring),
            Link::Rod { .. } | Link::Rope { .. } => None,
        };
        let anchor_a = if self.a.is_some() {
            Rot::new(angle_a).apply(self.local_a)
        } else {
            // The world has no center, so the anchor takes its place.
            Vec2::ZERO
        };
        let center_a = if self.a.is_some() {
            a.start
        } else if let Link::Pull { target, .. } = self.link {
            target
        } else {
            self.local_a
        };
        self.prepared = Prepared {
            ra: anchor_a,
            rb: Rot::new(angle_b).apply(self.local_b),
            centers: b.start - center_a,
            angle: angle_b - angle_a - self.angle,
            turn_mass: if turning > 0.0 { 1.0 / turning } else { 0.0 },
            stiff,
            spring: spring.map_or(stiff, |s| Soft::new(s.hertz, s.damping, h)),
            h,
        };
    }

    pub(super) fn warm_start(&self, a: &mut State, b: &mut State) {
        let p = &self.prepared;
        // With the anchors where they are now. Old ones would feed energy into a tight chain.
        a.push(-self.impulse, a.turned.apply(p.ra));
        b.push(self.impulse, b.turned.apply(p.rb));
        turn_both(a, b, self.turn + self.lower - self.upper);
    }

    /// From the anchor of the first body to the one of the second.
    fn line(&self, a: &State, b: &State) -> Vec2 {
        let p = &self.prepared;
        p.centers + (b.moved - a.moved) + (b.turned.apply(p.rb) - a.turned.apply(p.ra))
    }

    pub(super) fn solve(&mut self, a: &mut State, b: &mut State, bias: bool) {
        let p = self.prepared;
        let hard = if bias { p.stiff } else { Soft::HARD };
        match self.link {
            Link::Hinge {
                limits,
                motor,
                spring,
                ..
            } => {
                match motor {
                    Some(motor) => {
                        let most = p.h * motor.torque;
                        let wanted = -p.turn_mass * (b.spin - a.spin - motor.speed);
                        let new = (self.turn + wanted).clamp(-most, most);
                        turn_both(a, b, new - self.turn);
                        self.turn = new;
                    }
                    None => self.turn = 0.0,
                }
                if let Some([low, high]) = limits {
                    let angle = p.angle + b.turn - a.turn;
                    let spin = b.spin - a.spin;
                    let new = one_way(self.lower, angle - low, spin, p.turn_mass, hard, p.h);
                    turn_both(a, b, new - self.lower);
                    self.lower = new;
                    let spin = b.spin - a.spin;
                    let new = one_way(self.upper, high - angle, -spin, p.turn_mass, hard, p.h);
                    turn_both(a, b, self.upper - new);
                    self.upper = new;
                } else {
                    (self.lower, self.upper) = (0.0, 0.0);
                }
                let soft = if spring.is_some() { p.spring } else { hard };
                self.solve_point(a, b, soft, f32::INFINITY);
            }
            Link::Weld { spring, .. } => {
                let soft = if spring.is_some() { p.spring } else { hard };
                let angle = p.angle + b.turn - a.turn;
                let push = -p.turn_mass * soft.mass * (b.spin - a.spin + soft.rate * angle)
                    - soft.impulse * self.turn;
                self.turn += push;
                turn_both(a, b, push);
                self.solve_point(a, b, hard, f32::INFINITY);
            }
            Link::Pull { force, .. } => {
                // A little friction in the air, so that the body does not spin around the mouse.
                let calm = Soft::new(0.5, 0.1, p.h);
                let push = -p.turn_mass * calm.mass * (b.spin - a.spin) - calm.impulse * self.turn;
                self.turn += push;
                turn_both(a, b, push);
                self.solve_point(a, b, p.spring, p.h * force);
            }
            Link::Rod { .. } | Link::Rope { .. } | Link::Spring { .. } => {
                self.solve_line(a, b, hard);
            }
        }
    }

    fn solve_point(&mut self, a: &mut State, b: &mut State, soft: Soft, most: f32) {
        let p = &self.prepared;
        let error = self.line(a, b);
        let (ra, rb) = (a.turned.apply(p.ra), b.turned.apply(p.rb));
        let speed = b.velocity + turning(b.spin, rb) - a.velocity - turning(a.spin, ra);
        let wanted = speed + error * soft.rate;

        let mass = a.inv_mass + b.inv_mass;
        let (ia, ib) = (a.inv_inertia, b.inv_inertia);
        let xx = mass + ia * ra.y * ra.y + ib * rb.y * rb.y;
        let xy = -ia * ra.x * ra.y - ib * rb.x * rb.y;
        let yy = mass + ia * ra.x * ra.x + ib * rb.x * rb.x;
        let det = xx * yy - xy * xy;
        if det <= 0.0 {
            return;
        }
        let x = Vec2 {
            x: (yy * wanted.x - xy * wanted.y) / det,
            y: (xx * wanted.y - xy * wanted.x) / det,
        };
        let mut new = self.impulse * (1.0 - soft.impulse) - x * soft.mass;
        let size = new.length();
        if size > most {
            new = new * (most / size);
        }
        let push = new - self.impulse;
        self.impulse = new;
        a.push(-push, ra);
        b.push(push, rb);
    }

    fn solve_line(&mut self, a: &mut State, b: &mut State, hard: Soft) {
        let p = &self.prepared;
        let line = self.line(a, b);
        let length = line.length();
        let along = line.unit();
        let (ra, rb) = (a.turned.apply(p.ra), b.turned.apply(p.rb));
        let (arm_a, arm_b) = (ra.cross(along), rb.cross(along));
        let k =
            a.inv_mass + b.inv_mass + a.inv_inertia * arm_a * arm_a + b.inv_inertia * arm_b * arm_b;
        if k <= 0.0 {
            return;
        }
        let speed =
            (b.velocity + turning(b.spin, rb) - a.velocity - turning(a.spin, ra)).dot(along);
        let old = self.impulse.dot(along);
        let new = match self.link {
            // A rope only pulls: its impulse keeps the ends from going apart.
            Link::Rope { .. } => -one_way(-old, self.length - length, -speed, 1.0 / k, hard, p.h),
            Link::Spring { .. } => p.spring.next(old, length - self.length, speed, 1.0 / k),
            _ => hard.next(old, length - self.length, speed, 1.0 / k),
        };
        let push = along * (new - old);
        self.impulse = along * new;
        a.push(-push, ra);
        b.push(push, rb);
    }
}

fn turn_both(a: &mut State, b: &mut State, impulse: f32) {
    a.spin -= a.inv_inertia * impulse;
    b.spin += b.inv_inertia * impulse;
}

/// New impulse of a constraint that only pushes, for the gap `gap` that must not get negative.
#[inline]
pub(super) fn one_way(old: f32, gap: f32, speed: f32, mass: f32, soft: Soft, h: f32) -> f32 {
    let new = if gap > 0.0 {
        // It may still close the gap within this step.
        old - mass * (speed + gap / h)
    } else {
        soft.next(old, gap, speed, mass)
    };
    new.max(0.0)
}
