//! What happened in a step: who touched whom, who entered a sensor, who moved and who fell asleep.

use crate::body::RigidBody;
use crate::body_constraint::RigidContactConstraint;
use crate::math_util::{V3, dot, len, sub};
use crate::state::PhysicsState;

/// Two bodies that met faster than [`Events::hit_speed`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// Index of the first body.
    pub a: usize,
    /// Index of the second body.
    pub b: usize,
    /// Where they met.
    pub point: [f32; 3],
    /// Unit normal from B toward A.
    pub normal: [f32; 3],
    /// How fast they approached each other, in m/s.
    pub speed: f32,
    /// Impulse of the whole contact during the step, in N·s.
    pub impulse: f32,
}

/// Lists that [`PhysicsWorld::step`](crate::PhysicsWorld::step) fills anew.
///
/// # Examples
///
/// ```
/// use physics::PhysicsWorld;
/// let mut world = PhysicsWorld::new();
/// let floor = world.add_ground(0.0);
/// let ball = world.add_sphere([0.0, 1.0, 0.0], 0.2, 1.0);
/// let hit = (0..60).find_map(|_| {
///     world.step(1.0 / 60.0);
///     world.events.hits.first().copied()
/// });
/// let hit = hit.unwrap();
/// assert_eq!((hit.a, hit.b), (floor, ball));
/// // Measured at the start of the step, so gravity had a little less time.
/// assert!((hit.speed - (2.0_f32 * 9.81 * 0.8).sqrt()).abs() < 0.3);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Events {
    /// Pairs of bodies that started to touch, the smaller index first.
    pub touched: Vec<(usize, usize)>,
    /// Pairs that no longer touch.
    pub parted: Vec<(usize, usize)>,
    /// Those of `touched` that met with some speed, for sounds and damage.
    pub hits: Vec<Hit>,
    /// A sensor and the body that entered it.
    pub entered: Vec<(usize, usize)>,
    /// A sensor and the body that left it.
    pub left: Vec<(usize, usize)>,
    /// Bodies that may have moved, so only these need to be drawn anew.
    pub moved: Vec<usize>,
    /// Bodies that fell asleep.
    pub slept: Vec<usize>,
    /// Bodies that woke up.
    pub woke: Vec<usize>,
    /// Slower meetings than this (m/s) are not in `hits`.
    pub hit_speed: f32,
    touching: Vec<(usize, usize)>,
    inside: Vec<(usize, usize)>,
    sleeping: Vec<bool>,
    speeds: Vec<f32>,
}

impl Default for Events {
    fn default() -> Self {
        Self {
            touched: Vec::new(),
            parted: Vec::new(),
            hits: Vec::new(),
            entered: Vec::new(),
            left: Vec::new(),
            moved: Vec::new(),
            slept: Vec::new(),
            woke: Vec::new(),
            hit_speed: 1.0,
            touching: Vec::new(),
            inside: Vec::new(),
            sleeping: Vec::new(),
            speeds: Vec::new(),
        }
    }
}

/// Pairs of a sorted list that are not in another sorted list.
fn missing(from: &[(usize, usize)], other: &[(usize, usize)], out: &mut Vec<(usize, usize)>) {
    out.clear();
    let new = from.iter().filter(|p| other.binary_search(p).is_err());
    out.extend(new);
}

fn arms(c: &RigidContactConstraint, bodies: &[RigidBody]) -> [V3; 2] {
    [
        bodies[c.body_a].to_world(c.r_a),
        bodies[c.body_b].to_world(c.r_b),
    ]
}

impl Events {
    /// Pairs of bodies that touch at the moment, sorted.
    #[must_use]
    pub fn touching(&self) -> &[(usize, usize)] {
        &self.touching
    }

    /// Whether two bodies touch at the moment.
    #[must_use]
    pub fn touch(&self, a: usize, b: usize) -> bool {
        self.touching.binary_search(&(a.min(b), a.max(b))).is_ok()
    }

    pub(crate) fn before(&mut self, bodies: &[RigidBody], contacts: &[RigidContactConstraint]) {
        self.speeds.clear();
        self.speeds.extend(contacts.iter().map(|c| {
            let [pa, pb] = arms(c, bodies);
            let (a, b) = (&bodies[c.body_a], &bodies[c.body_b]);
            -dot(c.normal, sub(a.velocity_at(pa), b.velocity_at(pb)))
        }));
    }

    pub(crate) fn after(
        &mut self,
        state: &PhysicsState,
        contacts: &[RigidContactConstraint],
        inside: &[(usize, usize)],
    ) {
        let bodies = &state.rigid_bodies;
        let before = std::mem::take(&mut self.touching);
        self.hits.clear();
        let mut start = 0;
        // Contacts are sorted by pair.
        for group in contacts.chunk_by(|x, y| (x.body_a, x.body_b) == (y.body_a, y.body_b)) {
            let speeds = &self.speeds[start..start + group.len()];
            start += group.len();
            let (a, b) = (group[0].body_a, group[0].body_b);
            let pushes = group.iter().any(|c| c.total[0] > 0.0);
            let known = before.binary_search(&(a, b)).is_ok();
            // A body that trembles a little has not left.
            let near = || {
                group.iter().any(|c| {
                    let [pa, pb] = arms(c, bodies);
                    dot(c.normal, sub(pa, pb)) < state.config.contact_margin
                })
            };
            if !(pushes || known && near()) {
                continue;
            }
            self.touching.push((a, b));
            let speed = speeds.iter().copied().fold(0.0, f32::max);
            if !known && speed >= self.hit_speed {
                let strongest = group
                    .iter()
                    .max_by(|x, y| x.total[0].total_cmp(&y.total[0]));
                let c = strongest.expect("a group is not empty");
                self.hits.push(Hit {
                    a,
                    b,
                    point: arms(c, bodies)[0],
                    normal: c.normal,
                    speed,
                    impulse: group.iter().map(|c| len(c.step_impulse())).sum(),
                });
            }
        }
        missing(&self.touching, &before, &mut self.touched);
        missing(&before, &self.touching, &mut self.parted);

        missing(inside, &self.inside, &mut self.entered);
        missing(&self.inside, inside, &mut self.left);
        self.inside.clear();
        self.inside.extend_from_slice(inside);

        self.moved.clear();
        self.slept.clear();
        self.woke.clear();
        self.sleeping.resize(bodies.len(), false);
        for (i, (b, slept)) in bodies.iter().zip(&mut self.sleeping).enumerate() {
            let rests = b.sleeping || b.is_kinematic() && b.v == [0.0; 3] && b.omega == [0.0; 3];
            if !rests {
                self.moved.push(i);
            }
            if b.sleeping && !*slept {
                self.slept.push(i);
            }
            if !b.sleeping && *slept {
                self.woke.push(i);
            }
            *slept = b.sleeping;
        }
    }
}
