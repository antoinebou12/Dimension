//! A ball that hits a body out of pieces, and the parts that fall to the floor.
//!
//! While something is hit, all of its pieces move in steps of less than a microsecond. Afterwards, pieces
//! that still hold together are one [rigid body](RigidBody), until a part hits the floor hard enough.
//!
//! Simplified: parts that fall on each other do not crack, and they only feel corners, so two edges can
//! cross.

use super::super::ogc_3d::closest_on_triangle;
use super::super::rigid_body::{RigidBody, Surface, Touch, length, resolve, sub};
use super::pieces::{Piece, cells, seeds};
use super::{Solid, Stuff};
use crate::robots::pose::{add, cross, dot, scaled};
use std::f64::consts::PI;

/// The longest step between hits, in seconds.
const LONG: f64 = 1.0 / 240.0;
/// A hit ends when nothing was touched and nothing broke for this long.
const QUIET: f64 = 3e-4;
/// The longest hit by the ball, and by the floor.
const LONGEST: [f64; 2] = [5e-3, 1e-3];
/// How fast vibrations end after a hit, in 1/s. In reality, this takes some hundred times longer.
const CALM: f64 = 3500.0;
/// A part that was just hit does not crack again for this long, in seconds.
const SPARED: f64 = 0.03;
/// A hit starts this long before two things touch. Otherwise they would bounce first, in seconds.
const EARLY: f64 = 1e-6;
/// Stiffness of the floor below one corner, in N/m.
const FLOOR: f64 = 5e6;
const SURFACE: Surface = Surface {
    friction: 0.45,
    bounce: 0.15,
};
/// How fast a part that touches something stops to turn, in 1/s. A splinter on its tip has no other brake.
const ROLLING: f64 = 5.0;

/// What goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Nothing moves.
    Still,
    /// The ball or some parts move as rigid bodies.
    Loose,
    /// Stress runs through a part that was hit.
    Hit,
}

/// Where the energy of the ball is, in joules.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Energies {
    /// The ball before the hit.
    pub before: f64,
    /// The ball now.
    pub ball: f64,
    /// The motion of the pieces.
    pub motion: f64,
    /// Stored in the bonds.
    pub elastic: f64,
    /// Used up by cracks and by metal that has flowed.
    pub cracks: f64,
}

impl Energies {
    /// What became heat in the contact and in vibrations.
    #[must_use]
    pub fn lost(&self) -> f64 {
        self.before - self.ball - self.motion - self.elastic - self.cracks
    }
}

/// Pieces that hold together.
#[derive(Debug, Clone)]
struct Part {
    body: RigidBody,
    /// Each piece with its place and its turn in the part.
    members: Vec<(usize, [f64; 3], [f64; 4])>,
    reach: f64,
    /// How long it has not moved.
    rest: f64,
    /// How long it can not crack.
    spared: f64,
}

impl Part {
    fn sleeps(&self) -> bool {
        self.body.mass() <= 0.0 || self.rest > 0.15
    }
}

/// a · b for quaternions, and with `back` the inverse of a.
fn turned([w, x, y, z]: [f64; 4], [q, i, j, k]: [f64; 4], back: bool) -> [f64; 4] {
    let s = if back { -1.0 } else { 1.0 };
    let (x, y, z) = (s * x, s * y, s * z);
    [
        w * q - x * i - y * j - z * k,
        w * i + x * q + y * k - z * j,
        w * j - x * k + y * q + z * i,
        w * k + x * j - y * i + z * q,
    ]
}

/// A body, a ball and a floor at height 0.
#[derive(Debug, Clone)]
pub struct Crash {
    /// The body.
    pub solid: Solid,
    /// The ball and its radius.
    pub ball: Option<(RigidBody, f64)>,
    /// Half of the width of the room, whose walls stop everything.
    pub room: f64,
    /// Downwards, in m/s².
    pub gravity: f64,
    phase: Phase,
    parts: Vec<Part>,
    /// For each piece, the plane of each side, and how far its corners are from its center.
    planes: Vec<Vec<([f64; 3], f64)>>,
    reach: Vec<f64>,
    triangles: Vec<Vec<[[f64; 3]; 3]>>,
    /// The pieces in the current hit, how long it lasts, and since when nothing happens.
    hit: Vec<usize>,
    lasts: [f64; 2],
    /// The height of the floor for the current hit: a body at rest is a little below 0.
    floor: f64,
    energies: Energies,
    counts: bool,
}

impl Crash {
    /// A body at rest.
    #[must_use]
    pub fn new(solid: Solid) -> Self {
        let plane = |shape: &Piece, corners: &[usize]| {
            let at = |i: usize| shape.points[corners[i]];
            let wide = (1..corners.len() - 1).fold([0.0; 3], |sum, i| {
                add(sum, cross(sub(at(i), at(0)), sub(at(i + 1), at(0))))
            });
            let normal = scaled(wide, 1.0 / length(wide));
            let far = (0..corners.len()).map(|i| dot(normal, at(i)));
            (normal, far.fold(f64::MIN, f64::max))
        };
        let shapes = solid.shapes.iter();
        let planes = shapes
            .clone()
            .map(|s| s.sides.iter().map(|side| plane(s, &side.corners)).collect())
            .collect();
        let reach = shapes
            .map(|s| s.points.iter().map(|&p| length(p)).fold(0.0, f64::max))
            .collect();
        let triangles = solid
            .shapes
            .iter()
            .map(|s| s.triangles().collect())
            .collect();
        let mut new = Self {
            solid,
            triangles,
            ball: None,
            room: 1.0,
            gravity: 9.81,
            phase: Phase::Still,
            parts: Vec::new(),
            planes,
            reach,
            hit: Vec::new(),
            lasts: [0.0; 2],
            floor: 0.0,
            energies: Energies::default(),
            counts: false,
        };
        new.glue(&(0..new.solid.bodies.len()).collect::<Vec<_>>(), 0.0);
        new
    }

    /// What goes on.
    #[must_use]
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The number of parts that do not hold together.
    #[must_use]
    pub fn parts(&self) -> usize {
        self.solid.parts().iter().max().map_or(0, |m| m + 1)
    }

    /// Where the energy of the ball went in its first hit.
    #[must_use]
    pub fn energies(&self) -> Energies {
        self.energies
    }

    /// Throws a ball with a place, a speed, a radius and a mass.
    pub fn shoot(&mut self, from: [f64; 3], velocity: [f64; 3], radius: f64, mass: f64) {
        let mut ball = RigidBody::ball(from, radius, mass);
        ball.velocity = velocity;
        let before = ball.energy();
        self.ball = Some((ball, radius));
        self.energies = Energies {
            before,
            ball: before,
            ..Energies::default()
        };
        self.counts = true;
        for part in &mut self.parts {
            part.spared = 0.0;
        }
        if self.phase == Phase::Still {
            self.phase = Phase::Loose;
        }
    }

    /// The place where a ray meets the body first.
    #[must_use]
    pub fn aim(&self, origin: [f64; 3], direction: [f64; 3]) -> Option<[f64; 3]> {
        let mut nearest = f64::INFINITY;
        for (body, planes) in self.solid.bodies.iter().zip(&self.planes) {
            let (from, way) = (body.to_local(origin), body.back(direction));
            let (mut enter, mut leave) = (0.0_f64, nearest);
            for &(normal, limit) in planes {
                let (speed, gap) = (dot(normal, way), limit - dot(normal, from));
                if speed < 0.0 {
                    enter = enter.max(gap / speed);
                } else if speed > 0.0 {
                    leave = leave.min(gap / speed);
                } else if gap < 0.0 {
                    leave = f64::NEG_INFINITY;
                }
            }
            if enter < leave {
                nearest = enter;
            }
        }
        nearest
            .is_finite()
            .then(|| add(origin, scaled(direction, nearest)))
    }

    /// Goes on by up to `steps` tiny steps in a hit, and by one long one otherwise, but not by more
    /// than `most` seconds. Returns the seconds that have passed.
    pub fn advance(&mut self, most: f64, steps: usize) -> f64 {
        match self.phase {
            Phase::Hit => self.crack(most, steps),
            Phase::Loose => self.fall(most.min(LONG)),
            Phase::Still => most,
        }
    }

    /// Stress runs through the pieces that are hit.
    fn crack(&mut self, most: f64, steps: usize) -> f64 {
        let step = self.solid.longest_step();
        let mut time = 0.0;
        for _ in 0..steps {
            if time >= most {
                break;
            }
            let before = self.solid.cracks;
            let (triangles, reach, hit) = (&self.triangles, &self.reach, &self.hit);
            let ball = &mut self.ball;
            let (hertz, floor) = (hertz(&self.solid.stuff), self.floor);
            let mut touched = false;
            self.solid.small_step(step, |shapes, bodies| {
                for &i in hit {
                    let body = &mut bodies[i];
                    if body.position[1] < floor + reach[i] {
                        for &corner in &shapes[i].points {
                            press(body, corner, floor, step);
                        }
                    }
                    let Some((ball, radius)) = ball else { continue };
                    let far = length(sub(ball.position, body.position));
                    if far > *radius + reach[i] {
                        continue;
                    }
                    let center = body.to_local(ball.position);
                    let (place, normal, gap) = nearest(&triangles[i], center);
                    let depth = *radius - gap;
                    if depth > 0.0 {
                        let force = hertz * radius.sqrt() * depth.powf(1.5);
                        let place = body.to_world(place);
                        let impulse = scaled(body.direction(normal), force * step);
                        ball.push(place, impulse);
                        body.push(place, scaled(impulse, -1.0));
                        touched = true;
                    }
                }
            });
            if let Some((ball, _)) = &mut self.ball {
                ball.advance(step);
            }
            time += step;
            self.lasts[0] += step;
            self.lasts[1] += step;
            if touched || self.solid.cracks > before {
                self.lasts[1] = 0.0;
            }
            if self.lasts[1] > QUIET && self.calm_down(step) {
                self.finish_hit();
                break;
            }
        }
        if self.counts {
            self.count();
        }
        time
    }

    /// Slows down the vibrations of each part after every 16 steps. Tells whether the hit is over.
    fn calm_down(&mut self, step: f64) -> bool {
        if !((self.lasts[1] / step) as usize).is_multiple_of(16) {
            return false;
        }
        let share = 1.0 - (-16.0 * step * CALM).exp();
        for pieces in self.groups(&self.hit) {
            let bodies = &mut self.solid.bodies;
            let whole = RigidBody::merge(pieces.iter().map(|&i| &bodies[i]));
            let held = pieces.iter().any(|&i| self.solid.grips[i].is_some());
            for &i in &pieces {
                let place = bodies[i].position;
                let (goal, spin) = if held {
                    ([0.0; 3], [0.0; 3])
                } else {
                    (whole.velocity_at(place), whole.spin)
                };
                let body = &mut bodies[i];
                body.velocity = add(body.velocity, scaled(sub(goal, body.velocity), share));
                body.spin = add(body.spin, scaled(sub(spin, body.spin), share));
            }
        }
        let longest = LONGEST[usize::from(!self.counts)];
        self.lasts[0] > longest || self.solid.elastic_energy() < 0.01 * self.energies.before
    }

    /// The pieces in `among` that hold together, for each part.
    fn groups(&self, among: &[usize]) -> Vec<Vec<usize>> {
        let names = self.solid.parts();
        let mut groups = vec![Vec::new(); names.iter().max().map_or(0, |m| m + 1)];
        for &i in among {
            groups[names[i]].push(i);
        }
        groups.retain(|g| !g.is_empty());
        groups
    }

    fn count(&mut self) {
        self.energies = Energies {
            ball: self.ball.as_ref().map_or(0.0, |(b, _)| b.energy()),
            motion: self.solid.motion(),
            elastic: self.solid.elastic_energy(),
            cracks: self.solid.crack_energy(),
            ..self.energies
        };
    }

    fn finish_hit(&mut self) {
        if self.counts {
            self.count();
            self.counts = false;
        }
        let hit = std::mem::take(&mut self.hit);
        self.glue(&hit, SPARED);
        self.phase = Phase::Loose;
    }

    /// Makes one rigid body out of all pieces in `among` that hold together.
    fn glue(&mut self, among: &[usize], spared: f64) {
        for pieces in self.groups(among) {
            let all = &self.solid.bodies;
            let mut body = RigidBody::merge(pieces.iter().map(|&i| &all[i]));
            if pieces.iter().any(|&i| self.solid.grips[i].is_some()) {
                body = RigidBody::new(body.position, 0.0, [[0.0; 3]; 3]);
            }
            let member = |&i: &usize| (i, body.to_local(all[i].position), all[i].orientation());
            let far = |&i: &usize| length(sub(all[i].position, body.position)) + self.reach[i];
            self.parts.push(Part {
                reach: pieces.iter().map(far).fold(0.0, f64::max),
                members: pieces.iter().map(member).collect(),
                body,
                rest: 0.0,
                spared,
            });
        }
    }

    /// Everything moves as rigid bodies for up to `most` seconds.
    fn fall(&mut self, most: f64) -> f64 {
        let (time, struck) = self.next_hit(most);
        for part in self.parts.iter_mut().filter(|p| !p.sleeps()) {
            part.body.advance(time);
            part.spared -= time;
        }
        if let Some((ball, _)) = &mut self.ball {
            ball.advance(time);
        }
        self.place_pieces();
        if let Some(k) = struck {
            let part = self.parts.swap_remove(k);
            self.hit = part.members.iter().map(|m| m.0).collect();
            self.solid.wake(self.hit.clone());
            let corners = self.hit.iter().flat_map(|&i| {
                let body = &self.solid.bodies[i];
                self.solid.shapes[i]
                    .points
                    .iter()
                    .map(|&p| body.to_world(p)[1])
            });
            self.floor = corners.fold(0.0, f64::min);
            if let (true, Some((ball, _))) = (self.counts, &self.ball) {
                // Gravity has changed it on the way.
                self.energies.before = ball.energy();
            }
            self.lasts = [0.0; 2];
            self.phase = Phase::Hit;
            return time;
        }
        self.bump(time.max(1e-5));
        let ball_rests = self
            .ball
            .as_ref()
            .is_none_or(|(b, _)| length(b.velocity) < 0.02);
        if ball_rests && self.parts.iter().all(Part::sleeps) {
            self.phase = Phase::Still;
        }
        time
    }

    /// When the ball or the floor hits a part hard enough to break it, and which one.
    fn next_hit(&self, most: f64) -> (f64, Option<usize>) {
        // A hit with speed v makes a stress of density · sound · v. Bending makes it larger.
        let Stuff { young, density, .. } = self.solid.stuff;
        let stress = self
            .solid
            .stuff
            .strength(0.01)
            .min(self.solid.stuff.yield_stress);
        let limit = 0.4 * stress / (young * density).sqrt();
        let mut first = (most, None);
        for (k, part) in self.parts.iter().enumerate() {
            if part.members.len() < 2 || part.spared > 0.0 {
                continue;
            }
            if let Some((ball, radius)) = &self.ball {
                let way = sub(part.body.position, ball.position);
                let speed = sub(ball.velocity, part.body.velocity);
                let fast = length(speed);
                if fast > limit && length(way) < part.reach + radius + fast * first.0 {
                    for &(i, ..) in &part.members {
                        let body = &self.solid.bodies[i];
                        let far = length(sub(ball.position, body.position));
                        if far > self.reach[i] + radius + fast * first.0 {
                            continue;
                        }
                        let center = body.to_local(ball.position);
                        let (_, normal, gap) = nearest(&self.triangles[i], center);
                        let closing = -dot(body.direction(normal), speed);
                        let time = ((gap - radius) / fast - EARLY).max(0.0);
                        if closing > limit && time < first.0 {
                            // A step to the place where they touch at the earliest.
                            first = (time, (time < EARLY).then_some(k));
                        }
                    }
                }
            }
            if part.sleeps() || part.body.position[1] - part.reach > 0.1 {
                continue;
            }
            for &(i, ..) in &part.members {
                for &corner in &self.solid.shapes[i].points {
                    let place = self.solid.bodies[i].to_world(corner);
                    let speed = -part.body.velocity_at(place)[1];
                    if speed > limit.max(0.3) {
                        let time = (place[1] / speed - EARLY).max(0.0);
                        if time < first.0 {
                            first = (time, (time < EARLY).then_some(k));
                        }
                    }
                }
            }
        }
        if first.1.is_none() {
            first.0 = first.0.max(0.5 * EARLY);
        }
        first
    }

    fn place_pieces(&mut self) {
        for part in self.parts.iter().filter(|p| !p.sleeps()) {
            let turn = part.body.orientation();
            for &(i, place, own) in &part.members {
                let body = &mut self.solid.bodies[i];
                body.position = part.body.to_world(place);
                body.set_orientation(turned(turn, own, false));
                body.spin = part.body.spin;
                body.velocity = part.body.velocity_at(body.position);
            }
        }
    }

    /// Gravity and contacts between rigid parts.
    fn bump(&mut self, step: f64) {
        let mut bodies: Vec<_> = self.parts.iter().map(|part| part.body).collect();
        bodies.extend(self.ball.iter().map(|(b, _)| *b));
        for (body, part) in bodies.iter_mut().zip(&self.parts) {
            if part.sleeps() {
                *body = RigidBody::new(body.position, 0.0, [[0.0; 3]; 3]);
            } else {
                body.velocity[1] -= self.gravity * step;
            }
        }
        if let Some((_, radius)) = self.ball {
            let last = bodies.len() - 1;
            let ball = &mut bodies[last];
            ball.velocity[1] -= self.gravity * step;
            if ball.position[1] < radius + 1e-3 {
                // Rolling takes a little energy.
                let slower = (-0.8 * step).exp();
                ball.velocity = [
                    slower * ball.velocity[0],
                    ball.velocity[1],
                    slower * ball.velocity[2],
                ];
                ball.spin = scaled(ball.spin, slower);
            }
        }
        let touches = self.touches(&bodies);
        // Overlaps are taken away by a motion of their own. As a part of the speed, it would make
        // everything that lies on the floor hop again and again.
        let mut apart = bodies.clone();
        for body in &mut apart {
            (body.velocity, body.spin) = ([0.0; 3], [0.0; 3]);
        }
        let smooth = Surface {
            friction: 0.0,
            bounce: 0.0,
        };
        resolve(&mut apart, &touches, smooth, step, 8);
        let flat: Vec<_> = touches.iter().map(|t| Touch { depth: 0.0, ..*t }).collect();
        let pushes = resolve(&mut bodies, &flat, SURFACE, step, 8);
        for (body, apart) in bodies.iter_mut().zip(&mut apart) {
            apart.advance(step);
            body.position = apart.position;
            body.set_orientation(apart.orientation());
        }
        let slower = (-ROLLING * step).exp();
        let mut touched = vec![false; bodies.len()];
        for touch in &touches {
            for k in [Some(touch.body), touch.other].into_iter().flatten() {
                touched[k] = true;
            }
        }
        let parts = bodies.iter_mut().zip(touched).take(self.parts.len());
        for (body, _) in parts.filter(|(_, touched)| *touched) {
            body.spin = scaled(body.spin, slower);
        }
        for (touch, push) in touches.iter().zip(pushes) {
            for k in [Some(touch.body), touch.other].into_iter().flatten() {
                if let Some(part) = self.parts.get_mut(k)
                    && push > 0.2 * part.body.mass()
                {
                    part.rest = 0.0;
                }
            }
        }
        for (part, body) in self.parts.iter_mut().zip(&bodies) {
            if part.sleeps() {
                continue;
            }
            part.body = *body;
            let fast = length(body.velocity) + part.reach * length(body.spin);
            part.rest = match fast {
                ..0.05 => part.rest + step,
                // One slip does not wake a part that has been calm for long.
                ..0.1 => (part.rest - 2.0 * step).max(0.0),
                _ => 0.0,
            };
            if part.rest > 0.15 {
                part.body.velocity = [0.0; 3];
                part.body.spin = [0.0; 3];
            }
        }
        if let (Some((ball, _)), Some(new)) = (&mut self.ball, bodies.last()) {
            *ball = *new;
        }
    }

    fn touches(&self, bodies: &[RigidBody]) -> Vec<Touch> {
        let mut found = Vec::new();
        let walls = [
            ([0.0, 1.0, 0.0], 0.0),
            ([1.0, 0.0, 0.0], -self.room),
            ([-1.0, 0.0, 0.0], -self.room),
            ([0.0, 0.0, 1.0], -self.room),
            ([0.0, 0.0, -1.0], -self.room),
        ];
        for (k, part) in self.parts.iter().enumerate().filter(|(_, p)| !p.sleeps()) {
            for &(normal, limit) in &walls {
                if dot(normal, part.body.position) - part.reach > limit {
                    continue;
                }
                for &(i, ..) in &part.members {
                    for &corner in &self.solid.shapes[i].points {
                        let place = self.solid.bodies[i].to_world(corner);
                        let depth = limit - dot(normal, place);
                        if depth > 0.0 {
                            found.push(Touch {
                                body: k,
                                other: None,
                                place,
                                normal,
                                depth,
                            });
                        }
                    }
                }
            }
        }
        for (a, part) in self.parts.iter().enumerate() {
            for (b, other) in self.parts.iter().enumerate().skip(a + 1) {
                let near = length(sub(part.body.position, other.body.position));
                if near < part.reach + other.reach && !(part.sleeps() && other.sleeps()) {
                    self.touch_parts([a, b], &mut found);
                }
            }
            if let Some((ball, radius)) = &self.ball {
                let number = bodies.len() - 1;
                for &(i, ..) in &part.members {
                    let body = &self.solid.bodies[i];
                    if length(sub(ball.position, body.position)) > radius + self.reach[i] {
                        continue;
                    }
                    let center = body.to_local(ball.position);
                    let (place, normal, gap) = nearest(&self.triangles[i], center);
                    if gap < *radius {
                        found.push(Touch {
                            body: number,
                            other: Some(a),
                            place: body.to_world(place),
                            normal: body.direction(normal),
                            depth: radius - gap,
                        });
                    }
                }
            }
        }
        if let Some((ball, radius)) = &self.ball {
            for &(normal, limit) in &walls {
                let depth = limit + radius - dot(normal, ball.position);
                if depth > 0.0 {
                    let place = sub(ball.position, scaled(normal, *radius));
                    let body = bodies.len() - 1;
                    found.push(Touch {
                        body,
                        other: None,
                        place,
                        normal,
                        depth,
                    });
                }
            }
        }
        found
    }

    /// Corners of pieces of one part that are inside of a piece of the other part.
    fn touch_parts(&self, ends: [usize; 2], found: &mut Vec<Touch>) {
        let bodies = &self.solid.bodies;
        let [a, b] = ends.map(|k| &self.parts[k]);
        for &(i, ..) in &a.members {
            let far = length(sub(bodies[i].position, b.body.position));
            if far > self.reach[i] + b.reach {
                continue;
            }
            for &(j, ..) in &b.members {
                let far = length(sub(bodies[i].position, bodies[j].position));
                if far > self.reach[i] + self.reach[j] {
                    continue;
                }
                for ([i, j], [body, other]) in [([i, j], ends), ([j, i], [ends[1], ends[0]])] {
                    for &corner in &self.solid.shapes[i].points {
                        let place = bodies[i].to_world(corner);
                        let own = bodies[j].to_local(place);
                        let mut best = (f64::NEG_INFINITY, [0.0; 3]);
                        for &(normal, limit) in &self.planes[j] {
                            let out = dot(normal, own) - limit;
                            if out > best.0 {
                                best = (out, normal);
                            }
                            if out > -2e-5 {
                                break;
                            }
                        }
                        if best.0 < -2e-5 {
                            found.push(Touch {
                                body,
                                other: Some(other),
                                place,
                                normal: bodies[j].direction(best.1),
                                depth: -best.0,
                            });
                        }
                    }
                }
            }
        }
    }
}

/// Pushes a corner of a piece out of the floor, with friction.
fn press(body: &mut RigidBody, corner: [f64; 3], floor: f64, step: f64) {
    let place = body.to_world(corner);
    let depth = floor - place[1];
    if depth <= 0.0 {
        return;
    }
    let [x, y, z] = body.velocity_at(place);
    // The floor swallows a part of the motion.
    let push = (depth * FLOOR * (1.0 - 0.3 * y.clamp(-1.0, 1.0))).max(0.0) * step;
    let slide = x.hypot(z);
    let rub = -SURFACE.friction * push / slide.max(0.01);
    body.push(place, [rub * x, push, rub * z]);
}

/// 4/3 of the stiffness of steel against the material (Hertz, 1882).
fn hertz(stuff: &Stuff) -> f64 {
    let soft = |young: f64, poisson: f64| (1.0 - poisson * poisson) / young;
    4.0 / 3.0 / (soft(210e9, 0.3) + soft(stuff.young, stuff.poisson))
}

/// The place on a piece that is nearest to `center`, the direction from there and the distance. The
/// distance is negative inside. The sides of a vase are bent, so this looks at their triangles.
fn nearest(triangles: &[[[f64; 3]; 3]], center: [f64; 3]) -> ([f64; 3], [f64; 3], f64) {
    let mut best = (f64::INFINITY, [0.0; 3], [0.0; 3]);
    let mut sign = -1.0;
    for &[a, b, c] in triangles {
        let [u, v, w] = closest_on_triangle(center, [a, b, c]);
        let place = add(add(scaled(a, u), scaled(b, v)), scaled(c, w));
        let away = sub(center, place);
        let far = dot(away, away);
        let outward = cross(sub(b, a), sub(c, a));
        if far < best.0 {
            best = (far, place, outward);
        }
        if dot(sub(center, a), outward) > 0.0 {
            sign = 1.0;
        }
    }
    let (_, place, outward) = best;
    let away = sub(center, place);
    let far = length(away);
    if far < 1e-12 {
        return (place, scaled(outward, 1.0 / length(outward)), 0.0);
    }
    (place, scaled(away, sign / far), sign * far)
}

/// How large the pieces are around a place, compared to those far away.
fn finer(near: Option<[f64; 3]>, wide: f64) -> impl Fn([f64; 3]) -> f64 {
    move |place| {
        near.map_or(1.0, |near| {
            0.35 + (length(sub(place, near)) / wide).min(1.0)
        })
    }
}

/// A window pane, 30 cm wide and high and 5 mm thick, that is held on the left and on the right. The
/// pieces around `near` are smaller.
#[must_use]
pub fn pane(stuff: Stuff, count: usize, seed: u64, near: Option<[f64; 3]>) -> Crash {
    let (low, high) = ([-0.15, 0.08, -0.0025], [0.15, 0.38, 0.0025]);
    let near = near.map(|[x, y, _]| [x, y, 0.0]);
    let flat = [[low[0], low[1], 0.0], [high[0], high[1], 0.0]];
    let places = seeds(count, flat[0], flat[1], seed, finer(near, 0.12));
    let shapes = cells(&places, low, high, false);
    let held: Vec<_> = shapes
        .iter()
        .map(|s| s.points.iter().any(|p| p[0].abs() > 0.1499))
        .collect();
    let mut solid = Solid::new(shapes, stuff);
    for (grip, held) in solid.grips.iter_mut().zip(held) {
        *grip = held.then_some([Some(0.0); 3]);
    }
    Crash::new(solid)
}

/// A block with 12 cm wide sides that stands on the floor.
#[must_use]
pub fn block(stuff: Stuff, count: usize, seed: u64, near: Option<[f64; 3]>) -> Crash {
    let (low, high) = ([-0.06, 0.0, -0.06], [0.06, 0.12, 0.06]);
    let places = seeds(count, low, high, seed, finer(near, 0.1));
    Crash::new(Solid::new(cells(&places, low, high, false), stuff))
}

/// A vase without a bottom, 22 cm high, with a wall of 4 mm.
#[must_use]
pub fn vase(stuff: Stuff, count: usize, seed: u64, near: Option<[f64; 3]>) -> Crash {
    const RADIUS: f64 = 0.06;
    const HEIGHT: f64 = 0.22;
    let half = PI * RADIUS;
    let near = near.map(|[x, y, z]| [z.atan2(x) * RADIUS, y, 0.0]);
    // Around the back, the strip closes. So the place that is hit goes to its middle.
    let shift = near.map_or(0.0, |near| near[0]);
    let near = near.map(|near| [0.0, near[1], 0.0]);
    let places = seeds(
        count,
        [-half, 0.0, 0.0],
        [half, HEIGHT, 0.0],
        seed,
        finer(near, 0.1),
    );
    let mut shapes = cells(&places, [-half, 0.0, -0.002], [half, HEIGHT, 0.002], true);
    for p in shapes.iter_mut().flat_map(|s| &mut s.points) {
        let share = p[1] / HEIGHT;
        let belly = 0.62 + 0.5 * (PI * (0.85 * share + 0.1)).sin().powi(2) + 0.25 * share.powi(6);
        let (sine, cosine) = ((p[0] + shift) / RADIUS).sin_cos();
        let far = RADIUS * belly - p[2];
        *p = [far * cosine, p[1], far * sine];
    }
    Crash::new(Solid::new(shapes, stuff))
}
