//! The world: bodies, joints and grains, and the order of a step.

use super::FlatError;
use super::body::{Body, BodyDef, Kind};
use super::fluid::Water;
use super::grains::Grains;
use super::joint::{Joint, JointDef, Link};
use super::math::{Bounds, Vec2, vec2};
use super::pairs;
use super::soft::SoftDef;
use super::solver::{Contact, Soft, State};
use mathlib::DisjointSet;

/// Settings of the solver.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Gravity in m/s².
    pub gravity: Vec2,
    /// Parts of a step. More make stacks and joints stiffer.
    pub substeps: u32,
    /// Stiffness of contacts in swings per second.
    pub contact_hertz: f32,
    /// Damping ratio of contacts. High values push bodies apart without a bounce.
    pub contact_damping: f32,
    /// Largest speed at which overlapping bodies are pushed apart, in m/s.
    pub push_speed: f32,
    /// Stiffness of joints.
    pub joint_hertz: f32,
    /// Damping ratio of joints.
    pub joint_damping: f32,
    /// Bodies that meet slower than this do not bounce, in m/s.
    pub bounce_speed: f32,
    /// Gap at which contacts start, in meters.
    pub speculative: f32,
    /// Starts each step with the impulses of the last one.
    pub warm_start: bool,
    /// Lets bodies at rest sleep.
    pub sleep: bool,
    /// Bodies slower than this can fall asleep, in m/s.
    pub sleep_speed: f32,
    /// How long all bodies of an island must be slow, in seconds.
    pub sleep_time: f32,
    /// Fastest speed of a body in m/s.
    pub top_speed: f32,
    /// The water.
    pub water: Water,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            gravity: vec2(0.0, -9.81),
            substeps: 4,
            contact_hertz: 60.0,
            contact_damping: 10.0,
            push_speed: 3.0,
            joint_hertz: 60.0,
            joint_damping: 2.0,
            bounce_speed: 1.0,
            speculative: 0.02,
            warm_start: true,
            sleep: true,
            sleep_speed: 0.05,
            sleep_time: 0.5,
            top_speed: 200.0,
            water: Water::default(),
        }
    }
}

/// Everything that moves in the plane. The same calls always give the same result, bit by bit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct World {
    /// Settings. They may be changed at any time.
    pub settings: Settings,
    /// Bodies by number. Removed ones stay in the list with `present` false.
    pub bodies: Vec<Body>,
    /// Joints by number. Broken ones stay in the list.
    pub joints: Vec<Joint>,
    /// Water and soft bodies.
    pub grains: Grains,
    /// Seconds since the start.
    pub time: f64,
    pub(super) contacts: Vec<Contact>,
    islands: Vec<u32>,
    island_count: usize,
}

impl World {
    /// An empty world.
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    /// Adds a body and returns its number.
    pub fn add(&mut self, def: BodyDef) -> Result<usize, FlatError> {
        self.bodies.push(Body::new(def)?);
        Ok(self.bodies.len() - 1)
    }

    /// Takes a body out, with its joints. The numbers of the others stay.
    pub fn remove(&mut self, body: usize) {
        self.wake_neighbors(body);
        if let Some(b) = self.bodies.get_mut(body) {
            b.present = false;
        }
        for joint in &mut self.joints {
            joint.broken |= joint.a == Some(body) || joint.b == body;
        }
        self.contacts.retain(|c| c.a != body && c.b != body);
    }

    /// Wakes everything that touches a body.
    pub(super) fn wake_neighbors(&mut self, body: usize) {
        for c in &self.contacts {
            if c.a == body {
                self.bodies[c.b].wake();
            } else if c.b == body {
                self.bodies[c.a].wake();
            }
        }
        for joint in self.joints.iter().filter(|j| !j.broken) {
            if joint.a == Some(body) {
                self.bodies[joint.b].wake();
            } else if let (true, Some(a)) = (joint.b == body, joint.a) {
                self.bodies[a].wake();
            }
        }
    }

    /// Wakes all bodies, for example after a change of gravity.
    pub fn wake_all(&mut self) {
        for body in &mut self.bodies {
            body.wake();
        }
    }

    /// Adds a joint and returns its number.
    pub fn join(&mut self, def: JointDef) -> Result<usize, FlatError> {
        for i in def.a.into_iter().chain([def.b]) {
            if !self.bodies.get(i).is_some_and(|b| b.present) {
                return Err(FlatError::NoBody(i));
            }
        }
        if def.a == Some(def.b) {
            return Err(FlatError::SameBody);
        }
        let (a, b) = match def.link {
            Link::Hinge { at, .. } | Link::Weld { at, .. } | Link::Pull { at, .. } => (at, at),
            Link::Rod { a, b } | Link::Rope { a, b, .. } | Link::Spring { a, b, .. } => (a, b),
        };
        if !(a.is_finite() && b.is_finite()) {
            return Err(FlatError::NotFinite("joint"));
        }
        let local_a = def.a.map_or(a, |i| self.bodies[i].center().undo(a));
        let local_b = self.bodies[def.b].center().undo(b);
        let angle = self.bodies[def.b].angle - def.a.map_or(0.0, |i| self.bodies[i].angle);
        let joint = Joint::new(&def, local_a, local_b, (b - a).length(), angle);
        self.bodies[def.b].wake();
        if let Some(a) = def.a {
            self.bodies[a].wake();
        }
        self.joints.push(joint);
        Ok(self.joints.len() - 1)
    }

    /// Both anchors of a joint in the world.
    pub fn anchors(&self, joint: usize) -> [Vec2; 2] {
        let j = &self.joints[joint];
        let b = self.bodies[j.b].center().apply(j.local_b);
        let a = match (j.a, j.link) {
            (_, Link::Pull { target, .. }) => target,
            (Some(a), _) => self.bodies[a].center().apply(j.local_a),
            (None, _) => j.local_a,
        };
        [a, b]
    }

    /// Fills a box with water at rest and returns the number of new grains.
    pub fn pour(&mut self, area: Bounds, velocity: Vec2) -> usize {
        self.grains.add_water(area, velocity, &self.settings.water)
    }

    /// Adds a soft body and returns its number in [`Grains::softs`].
    pub fn add_soft(&mut self, def: &SoftDef, velocity: Vec2) -> Result<usize, FlatError> {
        def.check()?;
        Ok(self.grains.add_soft(def, velocity))
    }

    /// Contacts of the last step.
    pub fn contacts(&self) -> &[Contact] {
        &self.contacts
    }

    /// Middle of a contact point in the world.
    pub fn contact_at(&self, contact: &Contact, point: usize) -> Vec2 {
        let p = &contact.points[point];
        let a = self.bodies[contact.a].position + p.from_a;
        let b = self.bodies[contact.b].position + p.from_b;
        a.lerp(b, 0.5)
    }

    /// Island of a body in the last step. Static bodies have none.
    pub fn island(&self, body: usize) -> Option<usize> {
        let island = *self.islands.get(body)?;
        (island != u32::MAX).then_some(island as usize)
    }

    /// Number of islands in the last step.
    pub fn island_count(&self) -> usize {
        self.island_count
    }

    /// The top body at a point.
    pub fn body_at(&self, point: Vec2) -> Option<usize> {
        self.bodies.iter().rposition(|b| b.contains(point))
    }

    /// Kinetic and potential energy in joules, with zero height at the origin.
    pub fn energy(&self) -> f32 {
        let g = self.settings.gravity;
        let bodies: f32 = self
            .bodies
            .iter()
            .filter(|b| b.is_dynamic())
            .map(|b| {
                let speed = b.velocity.dot(b.velocity);
                let height = -b.gravity_scale * g.dot(b.position);
                b.mass() * (0.5 * speed + height) + 0.5 * b.inertia() * b.spin * b.spin
            })
            .sum();
        let grains: f32 = (0..self.grains.len())
            .filter_map(|i| {
                let (p, v) = (self.grains.position[i], self.grains.velocity[i]);
                Some(self.grains.mass(i)? * (0.5 * v.dot(v) - g.dot(p)))
            })
            .sum();
        bodies + grains
    }

    /// Advances the world by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        if !(dt > 0.0 && dt.is_finite()) {
            return;
        }
        let settings = self.settings;
        let substeps = settings.substeps.clamp(1, 64);
        let h = dt / substeps as f32;

        if !self.grains.is_empty() {
            self.grains.find(&self.bodies, &settings.water, dt);
            for i in 0..self.bodies.len() {
                if self.grains.touches(i) {
                    self.bodies[i].wake();
                }
            }
        }
        self.find_contacts(dt);
        self.find_islands();
        self.solve(substeps, h);

        for body in &mut self.bodies {
            (body.force, body.torque) = (Vec2::ZERO, 0.0);
            let speed = body.velocity.length() + body.spin.abs() * body.geometry.reach;
            if speed > settings.sleep_speed {
                body.still = 0.0;
            } else {
                body.still += dt;
            }
        }
        for joint in &mut self.joints {
            joint.broken |= joint.force() > joint.strength;
        }
        self.time += f64::from(dt);
    }

    /// Finds contacts and islands anew without moving anything. For a look at bodies that were put
    /// somewhere by hand.
    pub fn refresh(&mut self) {
        self.contacts.clear();
        self.find_contacts(1e-3);
        self.find_islands();
    }

    fn find_contacts(&mut self, dt: f32) {
        let settings = self.settings;
        let mut apart: Vec<(usize, usize)> = self
            .joints
            .iter()
            .filter(|j| !j.broken && !j.collide)
            .filter_map(|j| j.a.map(|a| (a.min(j.b), a.max(j.b))))
            .collect();
        apart.sort_unstable();
        let bodies = &self.bodies;
        let may_touch = |a: usize, b: usize| {
            let (x, y) = (&bodies[a], &bodies[b]);
            (x.kind == Kind::Dynamic || y.kind == Kind::Dynamic)
                && (x.collides && y.collides)
                && (x.group == 0 || x.group != y.group)
                && apart.binary_search(&(a.min(b), a.max(b))).is_err()
        };
        let margin = settings.speculative.max(1e-3);
        self.contacts = pairs::contacts(bodies, &self.contacts, margin, dt, may_touch);
        if !settings.warm_start {
            for p in self.contacts.iter_mut().flat_map(|c| &mut c.points) {
                (p.normal_impulse, p.tangent_impulse) = (0.0, 0.0);
            }
        }
    }

    /// Groups the bodies that touch or hang together, and lets a group sleep when all of it rests.
    fn find_islands(&mut self) {
        let n = self.bodies.len();
        let mut sets = DisjointSet::new(n);
        let mut busy = vec![false; n];
        let mut link = |bodies: &[Body], a: usize, b: usize| match (
            bodies[a].is_dynamic(),
            bodies[b].is_dynamic(),
        ) {
            (true, true) => sets.union(a, b),
            (true, false) => busy[a] |= bodies[b].is_active(),
            (false, true) => busy[b] |= bodies[a].is_active(),
            _ => {}
        };
        for c in &self.contacts {
            link(&self.bodies, c.a, c.b);
        }
        for joint in self.joints.iter().filter(|j| !j.broken) {
            if let Some(a) = joint.a {
                link(&self.bodies, a, joint.b);
            }
        }
        for joint in self.joints.iter().filter(|j| !j.broken) {
            busy[joint.b] |= match joint.link {
                Link::Hinge { motor, .. } => motor.is_some_and(|m| m.speed * m.torque != 0.0),
                Link::Pull { .. } => true,
                _ => false,
            };
        }

        const NONE: u32 = u32::MAX;
        let mut number = vec![NONE; n];
        self.islands.clear();
        self.islands.resize(n, NONE);
        // Whether one body is awake, and the shortest rest.
        let mut islands: Vec<(bool, f32)> = Vec::new();
        for i in (0..n).filter(|&i| self.bodies[i].is_dynamic()) {
            let root = sets.find(i);
            if number[root] == NONE {
                number[root] = islands.len() as u32;
                islands.push((false, f32::INFINITY));
            }
            self.islands[i] = number[root];
            let island = &mut islands[number[root] as usize];
            let body = &self.bodies[i];
            island.0 |= body.awake || busy[i];
            island.1 = island.1.min(if busy[i] { 0.0 } else { body.still });
        }
        self.island_count = islands.len();
        for (body, &island) in self.bodies.iter_mut().zip(&self.islands) {
            if island == NONE {
                continue;
            }
            let (awake, rest) = islands[island as usize];
            body.awake = !self.settings.sleep || awake && rest < self.settings.sleep_time;
            if !body.awake {
                (body.velocity, body.spin) = (Vec2::ZERO, 0.0);
            }
        }
        for c in &mut self.contacts {
            c.active = self.bodies[c.a].is_active() || self.bodies[c.b].is_active();
        }
    }

    fn solve(&mut self, substeps: u32, h: f32) {
        let settings = &self.settings;
        // The world itself comes last, for joints with only one body.
        let mut states: Vec<State> = self
            .bodies
            .iter()
            .map(|b| {
                let moves = b.is_dynamic() && b.awake;
                State {
                    velocity: b.velocity,
                    spin: b.spin,
                    inv_mass: if moves { 1.0 / b.mass() } else { 0.0 },
                    inv_inertia: if moves { 1.0 / b.inertia() } else { 0.0 },
                    start: b.position,
                    ..State::default()
                }
            })
            .chain([State::default()])
            .collect();
        let ground = self.bodies.len();

        let stiffest = 0.25 / h;
        let contact = Soft::new(
            settings.contact_hertz.min(stiffest),
            settings.contact_damping,
            h,
        );
        // Bodies that cannot move get stiffer contacts, so that nothing is pressed into them.
        let twice = 2.0 * settings.contact_hertz.min(stiffest);
        let wall = Soft::new(twice, settings.contact_damping, h);
        let stiff = Soft::new(
            settings.joint_hertz.min(stiffest),
            settings.joint_damping,
            h,
        );

        let mut contacts: Vec<&mut Contact> =
            self.contacts.iter_mut().filter(|c| c.active).collect();
        for c in &mut contacts {
            let (a, b) = (&states[c.a], &states[c.b]);
            let soft = if a.inv_mass == 0.0 || b.inv_mass == 0.0 {
                wall
            } else {
                contact
            };
            c.prepare(a, b, soft);
        }
        let bodies = &self.bodies;
        let mut joints: Vec<(&mut Joint, usize, usize)> = self
            .joints
            .iter_mut()
            .filter(|j| !j.broken)
            .map(|j| (j.a.unwrap_or(ground), j.b, j))
            .filter(|&(a, b, _)| {
                bodies.get(a).is_some_and(Body::is_active) || bodies[b].is_active()
            })
            .map(|(a, b, j)| (j, a, b))
            .collect();
        for (joint, a, b) in &mut joints {
            let angle = |i: usize| bodies.get(i).map_or(0.0, |b| b.angle);
            joint.prepare([&states[*a], &states[*b]], [angle(*a), angle(*b)], stiff, h);
        }

        let gravity = settings.gravity;
        for _ in 0..substeps {
            for (state, body) in states.iter_mut().zip(bodies) {
                if state.inv_mass == 0.0 {
                    continue;
                }
                let pull = gravity * body.gravity_scale + body.force * state.inv_mass;
                state.velocity = (state.velocity + pull * h) * (1.0 / (1.0 + h * body.damping));
                state.spin = (state.spin + h * state.inv_inertia * body.torque)
                    / (1.0 + h * body.spin_damping);
                let speed = state.velocity.length();
                if speed > settings.top_speed {
                    state.velocity = state.velocity * (settings.top_speed / speed);
                }
            }
            for (joint, a, b) in &joints {
                pair(&mut states, *a, *b, |a, b| joint.warm_start(a, b));
            }
            for c in &contacts {
                pair(&mut states, c.a, c.b, |a, b| c.warm_start(a, b));
            }
            for (joint, a, b) in &mut joints {
                pair(&mut states, *a, *b, |a, b| joint.solve(a, b, true));
            }
            for c in &mut contacts {
                pair(&mut states, c.a, c.b, |a, b| {
                    c.solve(a, b, h, Some(settings.push_speed));
                });
            }
            if !self.grains.is_empty() {
                self.grains
                    .substep(bodies, &mut states, &settings.water, gravity, h);
            }
            for state in &mut states {
                state.advance(h);
            }
            for (joint, a, b) in &mut joints {
                pair(&mut states, *a, *b, |a, b| joint.solve(a, b, false));
            }
            for c in &mut contacts {
                pair(&mut states, c.a, c.b, |a, b| c.solve(a, b, h, None));
            }
        }
        for c in &mut contacts {
            pair(&mut states, c.a, c.b, |a, b| {
                c.bounce(a, b, settings.bounce_speed);
            });
        }
        if !self.grains.is_empty() {
            self.grains.calm(settings.water.viscosity);
        }
        for (body, state) in self.bodies.iter_mut().zip(&states) {
            if body.is_active() {
                body.velocity = state.velocity;
                body.spin = state.spin;
                body.position = state.start + state.moved;
                body.angle += state.turn;
            }
        }
    }
}

#[inline]
fn pair(states: &mut [State], a: usize, b: usize, work: impl FnOnce(&mut State, &mut State)) {
    if let Ok([a, b]) = states.get_disjoint_mut([a, b]) {
        work(a, b);
    }
}
