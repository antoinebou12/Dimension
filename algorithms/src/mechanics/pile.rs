//! Many bodies that fall, stack, and fall asleep.
//!
//! Each step does four things. It looks for contacts, and lets go of the ones that are not needed
//! (see [`Keep`]). It finds the islands of bodies that touch each other, and skips the ones where
//! nothing moves. Then it divides the step into small parts. In each part, it goes through the
//! contacts: each one takes away the speed with which both surfaces run into each other, and friction
//! takes away the sliding (*sequential impulses*). Then all bodies move on a bit. Many small parts
//! with one round each are better than many rounds for the whole step.
//!
//! The force of a contact is kept for the next step (*warm starting*), so that a stack stands with
//! few rounds.
//!
//! Simplified: the search looks at all pairs of bodies, and fast bodies can pass through thin ones. The
//! air slows down a spin a bit, so that balls come to rest.
//!
//! E. Catto, *Iterative Dynamics with Temporal Coherence*, 2005. M. Macklin and others, *Small Steps
//! in Physics Simulation*, 2019.

pub mod shape;

use super::manifolds::{RawContact, across, area, four, islands, patches};
use super::rigid_body::{RigidBody, length, sub};
use crate::robots::pose::{add, dot, scaled};
use shape::{Shape, touch, touch_floor};
use std::collections::HashMap;

/// A gap up to this many meters already counts as a contact, but only stops a body that is too fast.
const MARGIN: f64 = 2e-3;
/// Contacts with an overlap or a gap up to this many meters are at rest.
const SLOP: f64 = 2e-4;
/// The share of the overlap that goes away in each part of a step.
const PULL_APART: f64 = 0.1;
/// Two bodies that overlap move apart at most this fast, in m/s.
const PUSH_OUT: f64 = 0.5;
/// Slower hits than this do not bounce, in m/s.
const NO_BOUNCE: f64 = 0.4;
/// A contact is the same one as before if it moved less than this on its body, in meters.
const SAME: f64 = 0.02;
/// Four contacts stay as long as none is deeper than them by this many meters.
const LOYAL: f64 = 5e-4;
/// And as long as they have this share of the area that four others would have.
const NEARLY: f64 = 0.9;
/// Slower than this in m/s for so many seconds, and a body is calm.
const CALM: (f64, f64) = (0.03, 0.5);
/// The share of the spin that the air takes in one second.
const DRAG: f64 = 0.5;

/// Which contacts the solver gets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Keep {
    /// All of them.
    All,
    /// At most [`four`] for each pair of bodies.
    Four,
    /// At most four for each patch, see [`patches`]: with a reach in meters and an angle in radians.
    /// All things that never move count as one body.
    Patches(f64, f64),
}

/// A body of the pile.
#[derive(Debug, Clone)]
pub struct Body {
    /// Its shape.
    pub shape: Shape,
    /// Its place and its motion. Without a mass, it never moves.
    pub rigid: RigidBody,
    /// Whether it is skipped until something wakes it.
    pub asleep: bool,
    /// The smallest number of a body in its island. A fixed body has its own number.
    pub island: usize,
    /// For how many seconds it has been calm.
    calm: f64,
    reach: f64,
}

impl Body {
    /// Whether it never moves.
    #[must_use]
    pub fn fixed(&self) -> bool {
        self.rigid.mass() == 0.0
    }

    fn idle(&self) -> bool {
        self.asleep || self.fixed()
    }
}

/// A place where a body touches another one or the floor.
#[derive(Debug, Clone, Copy)]
pub struct Contact {
    /// The body that is pushed along the normal.
    pub body: usize,
    /// The one that is pushed the other way, or none for the floor.
    pub other: Option<usize>,
    /// Where they touch.
    pub point: RawContact,
    /// The number of its patch in this step.
    pub patch: usize,
    /// When it was chosen for the solver, counted from 0, or none if the solver does not get it.
    pub order: Option<usize>,
    /// Its force in the last step in newtons.
    pub push: f64,
    rub: [f64; 2],
    /// The place, seen from the body.
    spot: [f64; 3],
}

impl Contact {
    /// Takes over the force of another one.
    fn take(&mut self, other: &Contact) {
        self.push += other.push;
        self.rub = [0, 1].map(|k| self.rub[k] + other.rub[k]);
        self.order = self.order.or(other.order);
    }
}

/// See the [module](self).
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::pile::{Keep, Pile, shape::Shape};
///
/// let mut pile = Pile::new(Keep::Four);
/// pile.add(Shape::cuboid([0.1, 0.1, 0.1]), [0.0, 0.5, 0.0], 500.0);
/// for _ in 0..240 {
///     pile.step(1.0 / 120.0);
/// }
/// assert!((pile.bodies[0].rigid.position[1] - 0.1).abs() < 1e-3);
/// assert!(pile.bodies[0].asleep);
/// ```
#[derive(Debug, Clone)]
pub struct Pile {
    /// All bodies.
    pub bodies: Vec<Body>,
    /// All contacts of the last step, also the ones that the solver did not get.
    pub contacts: Vec<Contact>,
    /// Which contacts the solver gets.
    pub keep: Keep,
    /// In how many small parts it divides a step. It goes through all contacts in each part.
    pub rounds: usize,
    /// The sideways force is at most this share of the push.
    pub friction: f64,
    /// The share of the speed that comes back when something bounces.
    pub bounce: f64,
    /// Everything stays in the xy plane.
    pub flat: bool,
    /// Whether islands may fall asleep.
    pub sleep: bool,
    /// Lets the floor and all fixed bodies connect islands. A mistake that wakes everything up.
    pub floor_connects: bool,
    /// Acceleration along y in m/s².
    pub gravity: f64,
}

/// A contact, ready for the rounds.
struct Row {
    contact: usize,
    island: usize,
    body: usize,
    other: Option<usize>,
    /// The same place, seen from the body and from the other one.
    spots: [[f64; 3]; 2],
    /// How deep it was at the start of the step.
    depth: f64,
    place: [f64; 3],
    /// The normal and two directions across it, and for each one the mass that a push has to move.
    ways: [([f64; 3], f64); 3],
    /// The speed along the normal that is wanted.
    goal: f64,
    /// The speed with which both ran into each other at first.
    hit: f64,
    push: f64,
    rub: [f64; 2],
}

impl Pile {
    /// An empty floor at the height 0.
    #[must_use]
    pub fn new(keep: Keep) -> Self {
        Self {
            bodies: Vec::new(),
            contacts: Vec::new(),
            keep,
            rounds: 10,
            friction: 0.6,
            bounce: 0.1,
            flat: false,
            sleep: true,
            floor_connects: false,
            gravity: -9.81,
        }
    }

    /// Adds a body at rest and returns its number. The density is in kg/m³. With 0, it never moves.
    pub fn add(&mut self, shape: Shape, place: [f64; 3], density: f64) -> usize {
        let shape = if self.flat { shape.sliced() } else { shape };
        let mut rigid = shape.body(place, density);
        if self.flat && density > 0.0 {
            // So heavy to turn out of the plane that it does not.
            let own = rigid.mass() * shape.reach().powi(2);
            let mut probe = rigid;
            probe.twist([0.0, 0.0, 1.0]);
            let around = 1.0 / probe.spin[2];
            let huge = 1e9 * own;
            let inertia = [[huge, 0.0, 0.0], [0.0, huge, 0.0], [0.0, 0.0, around]];
            rigid = RigidBody::new(place, rigid.mass(), inertia);
        }
        let number = self.bodies.len();
        self.bodies.push(Body {
            reach: shape.reach(),
            shape,
            rigid,
            asleep: false,
            island: number,
            calm: 0.0,
        });
        number
    }

    /// Does one step of time in seconds.
    pub fn step(&mut self, time: f64) {
        self.find();
        self.group(time);
        self.solve(time);
    }

    /// Looks for all contacts and chooses the ones for the solver.
    pub fn find(&mut self) {
        let mut before = Vec::new();
        let mut found = Vec::new();
        for contact in std::mem::take(&mut self.contacts) {
            let idle = |i: usize| self.bodies[i].idle();
            if idle(contact.body) && contact.other.is_none_or(idle) {
                // Nothing moved here.
                found.push(contact);
            } else if contact.order.is_some() {
                before.push(contact);
            }
        }
        let new = found.len();
        for (i, a) in self.bodies.iter().enumerate() {
            if !a.idle() {
                let floor = touch_floor((&a.shape, &a.rigid), MARGIN);
                found.extend(floor.into_iter().map(|p| self.contact(i, None, p)));
            }
            for (j, b) in self.bodies.iter().enumerate().take(i) {
                let far = length(sub(a.rigid.position, b.rigid.position));
                if (a.idle() && b.idle()) || far > a.reach + b.reach + MARGIN {
                    continue;
                }
                // The one that is pushed has to be able to move.
                let (own, other) = if a.fixed() { (j, i) } else { (i, j) };
                let place = |i: usize| (&self.bodies[i].shape, &self.bodies[i].rigid);
                let points = touch(place(own), place(other), MARGIN);
                found.extend(
                    points
                        .into_iter()
                        .map(|p| self.contact(own, Some(other), p)),
                );
            }
        }
        // Each contact of the step before hands its force to the nearest one now, so nothing is lost
        // when a corner comes or goes.
        for old in &before {
            let same = found[new..].iter_mut();
            let same = same.filter(|c| (c.body, c.other) == (old.body, old.other));
            let near = same.min_by(|a, b| apart(a, old).total_cmp(&apart(b, old)));
            if let Some(near) = near.filter(|c| apart(c, old) < SAME) {
                near.take(old);
            }
        }
        self.contacts = found;
        self.choose();
    }

    fn contact(&self, body: usize, other: Option<usize>, point: RawContact) -> Contact {
        Contact {
            body,
            other,
            point,
            patch: 0,
            order: None,
            push: 0.0,
            rub: [0.0; 2],
            spot: self.bodies[body].rigid.to_local(point.pos),
        }
    }

    /// The numbers of all contacts in each patch.
    fn groups(&self) -> Vec<Vec<usize>> {
        let mut pairs: Vec<((usize, usize), Vec<usize>)> = Vec::new();
        let mut known = HashMap::new();
        let pool = matches!(self.keep, Keep::Patches(..));
        for (i, contact) in self.contacts.iter().enumerate() {
            let other = contact.other.filter(|o| !pool || !self.bodies[*o].fixed());
            let key = (contact.body, other.map_or(0, |o| o + 1));
            let place = *known.entry(key).or_insert_with(|| {
                pairs.push((key, Vec::new()));
                pairs.len() - 1
            });
            pairs[place].1.push(i);
        }
        let all = pairs.into_iter().map(|(_, members)| members);
        let Keep::Patches(reach, angle) = self.keep else {
            return all.collect();
        };
        all.flat_map(|members| {
            let points: Vec<_> = members.iter().map(|i| self.contacts[*i].point).collect();
            let groups = patches(&points, reach, angle).into_iter();
            groups.map(move |group| group.iter().map(|k| members[*k]).collect())
        })
        .collect()
    }

    fn choose(&mut self) {
        for (number, members) in self.groups().into_iter().enumerate() {
            for i in &members {
                self.contacts[*i].patch = number;
            }
            let kept = if self.keep == Keep::All || members.len() <= 4 {
                (0..members.len()).collect()
            } else {
                self.chosen(&members)
            };
            for (k, i) in members.iter().enumerate() {
                self.contacts[*i].order = kept.iter().position(|chosen| *chosen == k);
            }
            // The ones that are left out hand over their force too.
            for i in &members {
                let old = self.contacts[*i];
                if old.order.is_none() {
                    let far = |k: &usize| apart(&self.contacts[members[*k]], &old);
                    let near = kept.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
                    if let Some(near) = near {
                        self.contacts[members[*near]].take(&old);
                    }
                    (self.contacts[*i].push, self.contacts[*i].rub) = (0.0, [0.0; 2]);
                }
            }
        }
    }

    /// The four contacts for the solver. The ones of the last step stay if they are nearly as good,
    /// because each change shakes the pile a bit.
    fn chosen(&self, members: &[usize]) -> Vec<usize> {
        let depth = |k: &usize| self.contacts[members[*k]].point.depth;
        let depths: Vec<_> = (0..members.len()).map(|k| depth(&k)).collect();
        let points = self.plane(members);
        let best = four(&points, &depths);
        let order = |k: &usize| self.contacts[members[*k]].order;
        let mut held: Vec<_> = (0..members.len()).filter(|k| order(k).is_some()).collect();
        held.sort_by_key(order);
        let covered = |set: &[usize]| area(&set.iter().map(|k| points[*k]).collect::<Vec<_>>());
        let deep = held.iter().map(depth).fold(f64::NEG_INFINITY, f64::max);
        let good = held.len() == best.len()
            && covered(&held) > NEARLY * covered(&best)
            && deep + LOYAL > depths[best[0]];
        if good { held } else { best }
    }

    /// The places of some contacts on the plane across the first normal.
    #[must_use]
    pub fn plane(&self, members: &[usize]) -> Vec<[f64; 2]> {
        let first = &self.contacts[members[0]].point;
        let sides = across(first.normal);
        let place = |i: &usize| sides.map(|side| dot(self.contacts[*i].point.pos, side));
        members.iter().map(place).collect()
    }

    /// Wakes all bodies of an island.
    pub fn wake(&mut self, island: usize) {
        for body in self.bodies.iter_mut().filter(|b| b.island == island) {
            (body.asleep, body.calm) = (false, 0.0);
        }
    }

    /// Finds the islands, wakes the ones that were hit, and lets calm ones sleep. The time in
    /// seconds is the one since the last step.
    pub fn group(&mut self, time: f64) {
        let count = self.bodies.len();
        let fixed = |i: usize| self.bodies[i].fixed();
        // The last number is the floor and everything that is fixed.
        let node = |i: Option<usize>| i.filter(|i| !fixed(*i)).unwrap_or(count);
        let links = self.contacts.iter().map(|c| (c.body, node(c.other)));
        let links = links.filter(|(_, other)| self.floor_connects || *other < count);
        let island = islands(count + 1, links);
        let mut awake = vec![false; count + 1];
        let mut calm = vec![f64::INFINITY; count + 1];
        for (body, island) in self.bodies.iter_mut().zip(&island) {
            body.island = *island;
            if body.fixed() || body.asleep {
                continue;
            }
            let speed = length(body.rigid.velocity) + body.reach * length(body.rigid.spin);
            body.calm = if speed < CALM.0 {
                body.calm + time
            } else {
                0.0
            };
            awake[*island] = true;
            calm[*island] = calm[*island].min(body.calm);
        }
        for body in self.bodies.iter_mut().filter(|body| !body.fixed()) {
            if body.asleep && awake[body.island] {
                (body.asleep, body.calm) = (false, 0.0);
            } else if self.sleep && calm[body.island] > CALM.1 {
                body.asleep = true;
                body.rigid.velocity = [0.0; 3];
                body.rigid.spin = [0.0; 3];
            }
        }
    }

    /// Moves all bodies that are awake, in as many small parts as there are rounds.
    pub fn solve(&mut self, time: f64) {
        let part = time / self.rounds as f64;
        let mut rows: Vec<Row> = (0..self.contacts.len())
            .filter(|i| self.contacts[*i].order.is_some())
            .filter(|i| !self.bodies[self.contacts[*i].body].asleep)
            .map(|i| self.row(i, part))
            .collect();
        rows.sort_by_key(|row| row.island);
        for _ in 0..self.rounds {
            for body in self.bodies.iter_mut().filter(|body| !body.idle()) {
                body.rigid.velocity[1] += self.gravity * part;
                body.rigid.spin = scaled(body.rigid.spin, 1.0 - DRAG * part);
            }
            for row in &mut rows {
                row.aim(&self.bodies, part);
                row.start(&mut self.bodies);
            }
            for row in &mut rows {
                row.relax(&mut self.bodies, self.friction);
            }
            self.advance(part);
            // Pushing bodies apart must not leave any speed behind, or a pile would never rest. The
            // way back is important too: with the same order each time, a push goes around the rim
            // of a drum again and again, and the drum wobbles like a coin.
            for row in rows.iter_mut().rev() {
                row.goal = row.goal.min(0.0);
                row.relax(&mut self.bodies, self.friction);
            }
        }
        for row in &mut rows {
            if row.hit > NO_BOUNCE && row.push > 0.0 {
                row.goal = self.bounce * row.hit;
                row.relax(&mut self.bodies, self.friction);
            }
            let contact = &mut self.contacts[row.contact];
            contact.push = row.push / part;
            contact.rub = row.rub.map(|rub| rub / part);
        }
    }

    fn row(&self, number: usize, part: f64) -> Row {
        let contact = &self.contacts[number];
        let RawContact { pos, normal, depth } = contact.point;
        let (body, other) = (contact.body, contact.other);
        let gives = |way: [f64; 3]| {
            let give = |i: usize| self.bodies[i].rigid.give(pos, way);
            (way, 1.0 / (give(body) + other.map_or(0.0, give)))
        };
        let [u, v] = across(normal);
        let mut row = Row {
            contact: number,
            island: self.bodies[body].island,
            body,
            other,
            spots: [
                self.bodies[body].rigid.to_local(pos),
                other.map_or(pos, |o| self.bodies[o].rigid.to_local(pos)),
            ],
            depth,
            place: pos,
            ways: [gives(normal), gives(u), gives(v)],
            goal: 0.0,
            hit: 0.0,
            push: contact.push * part,
            rub: contact.rub.map(|rub| rub * part),
        };
        row.hit = -dot(row.speed(&self.bodies), normal);
        row
    }

    fn advance(&mut self, time: f64) {
        for body in self.bodies.iter_mut().filter(|body| !body.idle()) {
            if self.flat {
                body.rigid.velocity[2] = 0.0;
                body.rigid.spin = [0.0, 0.0, body.rigid.spin[2]];
            }
            body.rigid.advance(time);
        }
    }

    /// The largest speed in m/s with which two surfaces still run into each other after the last
    /// step, over all contacts and not only the ones that the solver got.
    #[must_use]
    pub fn left_over(&self) -> f64 {
        let awake = |c: &&Contact| c.point.depth >= 0.0 && !self.bodies[c.body].asleep;
        let into = |c: &Contact| {
            let at = |i: usize| self.bodies[i].rigid.velocity_at(c.point.pos);
            let own = sub(at(c.body), c.other.map_or([0.0; 3], at));
            -dot(own, c.point.normal)
        };
        let all = self.contacts.iter().filter(awake).map(into);
        all.fold(0.0, f64::max)
    }

    /// The area in m² of all patches with at least three contacts, with all contacts and with the
    /// ones that were kept.
    #[must_use]
    pub fn areas(&self) -> [f64; 2] {
        let mut sum = [0.0; 2];
        for members in self.groups() {
            let points = self.plane(&members);
            let kept = members.iter().zip(&points);
            let kept = kept.filter(|(i, _)| self.contacts[**i].order.is_some());
            let kept: Vec<_> = kept.map(|(_, p)| *p).collect();
            if points.len() > 2 {
                sum[0] += area(&points);
                sum[1] += area(&kept);
            }
        }
        sum
    }

    /// The energy of all bodies in joules. It is zero if their centers are at rest on the floor.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let each = self.bodies.iter().map(|body| &body.rigid);
        each.map(|b| b.energy() - b.mass() * self.gravity * b.position[1])
            .sum()
    }
}

/// How far apart two contacts are on their body.
fn apart(a: &Contact, b: &Contact) -> f64 {
    length(sub(a.spot, b.spot))
}

impl Row {
    fn speed(&self, bodies: &[Body]) -> [f64; 3] {
        let at = |i: usize| bodies[i].rigid.velocity_at(self.place);
        let own = at(self.body);
        self.other.map_or(own, |other| sub(own, at(other)))
    }

    fn apply(&self, bodies: &mut [Body], impulse: [f64; 3]) {
        bodies[self.body].rigid.push(self.place, impulse);
        if let Some(other) = self.other {
            bodies[other].rigid.push(self.place, scaled(impulse, -1.0));
        }
    }

    /// Finds out how deep both are now, and which speed is wanted for the next part of the step.
    fn aim(&mut self, bodies: &[Body], part: f64) {
        self.place = bodies[self.body].rigid.to_world(self.spots[0]);
        let other = |o: usize| bodies[o].rigid.to_world(self.spots[1]);
        let apart = sub(self.place, self.other.map_or(self.spots[1], other));
        let depth = self.depth - dot(apart, self.ways[0].0);
        self.goal = if depth < -SLOP {
            // May still go on until the gap is nearly closed.
            (depth + SLOP) / part
        } else {
            (PULL_APART * (depth - SLOP) / part).clamp(0.0, PUSH_OUT)
        };
    }

    /// Starts with the push of the part before.
    fn start(&self, bodies: &mut [Body]) {
        let [(normal, _), (u, _), (v, _)] = self.ways;
        let across = add(scaled(u, self.rub[0]), scaled(v, self.rub[1]));
        self.apply(bodies, add(scaled(normal, self.push), across));
    }

    /// Changes both speeds so that this contact is right.
    fn relax(&mut self, bodies: &mut [Body], friction: f64) {
        let [(normal, mass), across @ ..] = self.ways;
        let now = self.speed(bodies);
        let wanted = [0, 1].map(|k| self.rub[k] - across[k].1 * dot(now, across[k].0));
        let size = wanted[0].hypot(wanted[1]);
        let most = friction * self.push;
        let share = if size > most { most / size } else { 1.0 };
        let rub = wanted.map(|x| x * share);
        let change = [0, 1].map(|k| scaled(across[k].0, rub[k] - self.rub[k]));
        self.rub = rub;
        self.apply(bodies, add(change[0], change[1]));

        let missing = self.goal - dot(self.speed(bodies), normal);
        let more = (mass * missing).max(-self.push);
        self.push += more;
        self.apply(bodies, scaled(normal, more));
    }
}

/// The turn that lays the z axis of a shape along y, so that a drum stands on its flat side.
pub const UPRIGHT: [f64; 4] = [
    std::f64::consts::FRAC_1_SQRT_2,
    -std::f64::consts::FRAC_1_SQRT_2,
    0.0,
    0.0,
];
