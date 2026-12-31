//! Collision pipeline: finds contacts between all bodies and particles of a [`PhysicsState`].
//!
//! 1. **Broad phase** — a BVH over the bounding boxes finds the pairs that are close.
//! 2. **Narrow phase** — one exact routine per pair of shapes computes up to four contact points.
//! 3. **Matching** — a contact that existed in the previous step keeps its impulse, so the solver
//!    starts from an almost correct answer.
//!
//! Boxes grow by the distance the body can travel in the step. The contacts found that way are
//! *speculative*: they do nothing until the gap closes, but stop fast bodies from tunneling.

use crate::body::{CollisionShape, RigidBody, WorldShape};
use crate::body_constraint::RigidContactConstraint;
use crate::math_util::{V3, len, len_sq, mul_add, rotate_inv, sub};
use crate::particle_solver::ParticleContact;
use crate::soft_contact::{SoftContact, SoftContactFinder};
use crate::state::PhysicsState;
use collision::{
    Aabb, BvhTree, Manifold, PlacedPolyhedron, capsule_capsule, capsule_half_space, capsule_obb,
    capsule_polyhedron, obb_half_space, obb_obb, polyhedron_half_space, polyhedron_polyhedron,
    sphere_capsule, sphere_half_space, sphere_obb, sphere_polyhedron, sphere_sphere,
};
use std::collections::HashSet;

/// Computes the contact between two placed shapes, or `None` if they are more than `margin` apart.
///
/// The normal points from `a` toward `b`. Two half-spaces never collide.
#[must_use]
pub fn collide(a: &WorldShape, b: &WorldShape, margin: f32) -> Option<Manifold> {
    use WorldShape::{Box, Capsule, Compound, HalfSpace, HeightField, Polyhedron, Sphere};
    match (a, b) {
        (Sphere(a), Sphere(b)) => sphere_sphere(a, b, margin),
        (Sphere(a), Capsule(b)) => sphere_capsule(a, b, margin),
        (Sphere(a), Box(b)) => sphere_obb(a, b, margin),
        (Sphere(a), HalfSpace(b)) => sphere_half_space(a, b, margin),
        (Capsule(a), Capsule(b)) => capsule_capsule(a, b, margin),
        (Capsule(a), Box(b)) => capsule_obb(a, b, margin),
        (Capsule(a), HalfSpace(b)) => capsule_half_space(a, b, margin),
        (Box(a), Box(b)) => obb_obb(a, b, margin),
        (Box(a), HalfSpace(b)) => obb_half_space(a, b, margin),
        (Sphere(a), Polyhedron(b)) => sphere_polyhedron(a, b, margin),
        (Capsule(a), Polyhedron(b)) => capsule_polyhedron(a, b, margin),
        (Box(a), Polyhedron(b)) => polyhedron_polyhedron(&PlacedPolyhedron::from_obb(a), b, margin),
        (Polyhedron(a), Polyhedron(b)) => polyhedron_polyhedron(a, b, margin),
        (Polyhedron(a), HalfSpace(b)) => polyhedron_half_space(a, b, margin),
        (HalfSpace(_) | HeightField(_), HalfSpace(_) | HeightField(_)) => None,
        (Compound(parts), other) => {
            let all = parts.iter().map(|p| Polyhedron(p.clone()));
            all.filter_map(|p| collide(&p, other, margin))
                .max_by(|a, b| a.depth().total_cmp(&b.depth()))
        }
        (Sphere(_) | Capsule(_) | Box(_) | Polyhedron(_), HeightField(_)) => {
            let mut deepest: Option<Manifold> = None;
            collide_parts(a, b, margin, &mut |m| {
                if deepest.is_none_or(|d| m.depth() > d.depth()) {
                    deepest = Some(*m);
                }
            });
            deepest
        }
        // The remaining pairs are listed above the other way round.
        _ => collide(b, a, margin).map(Manifold::flipped),
    }
}

/// Like [`collide`], but calls `found` for each pair of convex parts that touches.
fn collide_parts(a: &WorldShape, b: &WorldShape, margin: f32, found: &mut dyn FnMut(&Manifold)) {
    use WorldShape::{Box, Capsule, Compound, HeightField, Polyhedron, Sphere};
    let near = |p: &PlacedPolyhedron, other: &WorldShape| match other.aabb() {
        Some(bounds) => grow(p.aabb(), margin).intersects(&bounds),
        None => true,
    };
    match (a, b) {
        (Compound(parts), _) => {
            for p in parts.iter().filter(|p| near(p, b)) {
                collide_parts(&Polyhedron(p.clone()), b, margin, found);
            }
        }
        (_, Compound(parts)) => {
            for p in parts.iter().filter(|p| near(p, a)) {
                collide_parts(a, &Polyhedron(p.clone()), margin, found);
            }
        }
        (Sphere(ball), HeightField(ground)) => ground.touch_sphere(ball, margin, found),
        (Capsule(capsule), HeightField(ground)) => ground.touch_capsule(capsule, margin, found),
        (Polyhedron(solid), HeightField(ground)) => ground.touch_polyhedron(solid, margin, found),
        (Box(solid), HeightField(ground)) => {
            ground.touch_polyhedron(&PlacedPolyhedron::from_obb(solid), margin, found);
        }
        (HeightField(_), Sphere(_) | Capsule(_) | Polyhedron(_) | Box(_)) => {
            collide_parts(b, a, margin, &mut |m| found(&m.flipped()));
        }
        _ => {
            if let Some(manifold) = collide(a, b, margin) {
                found(&manifold);
            }
        }
    }
}

/// Finds the contacts of each step. Keep one per simulation.
#[derive(Clone, Debug, Default)]
pub struct CollisionPipeline {
    ignored: HashSet<(usize, usize)>,
    pairs: Vec<(usize, usize)>,
    soft: SoftContactFinder,
}

impl CollisionPipeline {
    /// Creates a pipeline in which every pair of bodies can collide.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets two bodies pass through each other, as parts connected by a joint usually should.
    pub fn ignore_pair(&mut self, a: usize, b: usize) {
        self.ignored.insert((a.min(b), a.max(b)));
    }

    pub(crate) fn ignored(&self) -> &HashSet<(usize, usize)> {
        &self.ignored
    }

    pub(crate) fn set_ignored(&mut self, pairs: &HashSet<(usize, usize)>) {
        self.ignored.clone_from(pairs);
    }

    /// Candidate pairs of the last broad phase, sorted, before the exact tests.
    #[must_use]
    pub fn candidate_pairs(&self) -> &[(usize, usize)] {
        &self.pairs
    }

    /// Replaces `contacts` by the contacts of the current poses.
    ///
    /// `dt` is the length of the coming step.
    pub fn update_rigid(
        &mut self,
        state: &PhysicsState,
        contacts: &mut Vec<RigidContactConstraint>,
        dt: f32,
    ) {
        let bodies = &state.rigid_bodies;
        let shapes: Vec<WorldShape> = bodies.iter().map(RigidBody::world_shape).collect();
        let margins: Vec<f32> = bodies.iter().map(|b| margin(state, b, dt)).collect();
        self.broad_phase(bodies, &shapes, &margins);

        let old = std::mem::take(contacts);
        let mut start = 0;
        for &(i, j) in &self.pairs {
            // Both lists are sorted by pair, so one pass lines them up.
            while start < old.len() && (old[start].body_a, old[start].body_b) < (i, j) {
                start += 1;
            }
            let count = old[start..]
                .iter()
                .take_while(|c| (c.body_a, c.body_b) == (i, j))
                .count();
            let before = &old[start..start + count];

            if is_still(&bodies[i]) && is_still(&bodies[j]) {
                contacts.extend_from_slice(before);
                continue;
            }
            let reach = margins[i] + margins[j];
            let first = contacts.len();
            collide_parts(&shapes[i], &shapes[j], reach, &mut |manifold: &Manifold| {
                contacts.extend(RigidContactConstraint::from_manifold(
                    (i, &bodies[i]),
                    (j, &bodies[j]),
                    manifold,
                ));
            });
            reuse_impulses(&mut contacts[first..], before, &bodies[i], &bodies[j]);
        }
    }

    fn broad_phase(&mut self, bodies: &[RigidBody], shapes: &[WorldShape], margins: &[f32]) {
        let boxes: Vec<(usize, Aabb)> = shapes
            .iter()
            .zip(margins)
            .enumerate()
            .filter_map(|(i, (s, m))| Some((i, grow(s.aabb()?, *m))))
            .collect();
        self.pairs.clear();
        let (pairs, ignored) = (&mut self.pairs, &self.ignored);
        let mut add = |i: usize, j: usize| {
            let pair = (i.min(j), i.max(j));
            let fixed = bodies[i].is_kinematic() && bodies[j].is_kinematic();
            if !fixed && bodies[i].may_touch(&bodies[j]) && !ignored.contains(&pair) {
                pairs.push(pair);
            }
        };
        BvhTree::build(&boxes).for_each_pair(&mut add);
        for (p, shape) in shapes.iter().enumerate() {
            if let WorldShape::HalfSpace(plane) = shape {
                for (i, b) in &boxes {
                    // Lowest corner of the box as seen from the plane.
                    let low = [0, 1, 2].map(|k| {
                        if plane.normal[k] > 0.0 {
                            b.min[k]
                        } else {
                            b.max[k]
                        }
                    });
                    if plane.signed_distance(low) <= margins[p] {
                        add(*i, p);
                    }
                }
            }
        }
        // A fixed order makes runs repeatable and lets old contacts be matched in one pass.
        pairs.sort_unstable();
    }

    /// Finds which particles may touch rigid bodies or each other in the coming step.
    ///
    /// Only particles with a radius collide. Vertices of soft bodies ignore each other here; see
    /// [`update_soft`](Self::update_soft).
    pub fn update_particles(
        &self,
        state: &PhysicsState,
        contacts: &mut Vec<ParticleContact>,
        pairs: &mut Vec<(usize, usize)>,
        dt: f32,
    ) {
        contacts.clear();
        pairs.clear();
        let extra = state.config.contact_margin + len(state.config.gravity) * dt * dt;
        let balls: Vec<(usize, Aabb)> = state
            .particles
            .iter()
            .enumerate()
            .filter(|(_, p)| p.radius > 0.0)
            .map(|(i, p)| {
                let r = p.radius + extra + len(p.v) * dt;
                (i, Aabb::new(p.x.map(|c| c - r), p.x.map(|c| c + r)))
            })
            .collect();
        if balls.is_empty() {
            return;
        }

        // Fluids are dense, so their own pairs are left to the fluid solver. They get a tree of
        // their own, which is only asked for the surroundings of other particles.
        let mut owner = vec![usize::MAX; state.particles.len()];
        for (s, body) in state.soft_bodies.iter().enumerate() {
            owner[body.particle_offset..body.particle_offset + body.num_vertices].fill(s);
        }
        let first_fluid = state.soft_bodies.len();
        for (f, fluid) in state.fluids.iter().enumerate() {
            owner[fluid.range()].fill(first_fluid + f);
        }
        let is_fluid = |i: usize| owner[i] != usize::MAX && owner[i] >= first_fluid;
        let (fluid_balls, solid_balls): (Vec<_>, Vec<_>) =
            balls.iter().cloned().partition(|(i, _)| is_fluid(*i));
        // Particles of soft bodies leave each other alone here, see `update_soft`.
        let loose = solid_balls.iter().any(|(i, _)| owner[*i] == usize::MAX);
        let bodies = state.rigid_bodies.len();
        let solid = Balls::new(&solid_balls, bodies, loose);
        let fluid = Balls::new(&fluid_balls, bodies + solid_balls.len(), false);

        for (body, b) in state.rigid_bodies.iter().enumerate() {
            let shape = b.world_shape();
            let mut add = |particle: usize| {
                if state.particles[particle].inv_mass > 0.0 || !b.is_kinematic() {
                    contacts.push(ParticleContact { particle, body });
                }
            };
            match shape.aabb() {
                Some(bounds) => {
                    let margin = margin(state, b, dt);
                    let bounds = grow(bounds, margin);
                    // The bounds of a terrain hold all the air over its valleys.
                    let mut add = |particle: usize| {
                        let p = &state.particles[particle];
                        let reach = p.radius + extra + len(p.v) * dt + margin;
                        match &shape {
                            WorldShape::HeightField(land) if !land.near(p.x, reach) => {}
                            _ => add(particle),
                        }
                    };
                    solid.for_each_overlap(&bounds, &mut add);
                    fluid.for_each_overlap(&bounds, &mut add);
                }
                None => {
                    for (particle, ball) in &balls {
                        let p = &state.particles[*particle];
                        let reach = 0.5 * (ball.max[0] - ball.min[0]);
                        if shape.closest(p.x).0 <= reach {
                            add(*particle);
                        }
                    }
                }
            }
        }

        let mut add = |i: usize, j: usize| {
            let soft = |k: usize| owner[k] < first_fluid;
            if owner[i] == usize::MAX || (owner[i] != owner[j] && !(soft(i) && soft(j))) {
                pairs.push((i.min(j), i.max(j)));
            }
        };
        if let (true, Some(tree)) = (loose, &solid.tree) {
            tree.for_each_pair(&mut add);
        }
        if !fluid_balls.is_empty() {
            for (i, ball) in &solid_balls {
                fluid.for_each_overlap(ball, |j| add(*i, j));
            }
        }
        between_fluids(state, &fluid_balls, &mut add);
        pairs.sort_unstable();
    }

    /// Finds which vertices of soft bodies may touch the surface of another soft body.
    pub fn update_soft(&mut self, state: &PhysicsState, contacts: &mut Vec<SoftContact>, dt: f32) {
        self.soft.update(state, contacts, dt);
    }
}

/// Pairs of drops from two fluids. Only those where the bounds of both overlap can be close.
fn between_fluids(
    state: &PhysicsState,
    balls: &[(usize, Aabb)],
    mut add: impl FnMut(usize, usize),
) {
    if state.fluids.len() < 2 {
        return;
    }
    let place = |i: usize| balls.partition_point(|(k, _)| *k < i);
    let whole = |fluid: &crate::fluid::Fluid| {
        let own = &balls[place(fluid.range().start)..place(fluid.range().end)];
        let bounds = own.iter().map(|(_, ball)| *ball).reduce(|a, b| Aabb {
            min: [0, 1, 2].map(|k| a.min[k].min(b.min[k])),
            max: [0, 1, 2].map(|k| a.max[k].max(b.max[k])),
        });
        bounds.map(|bounds| (own, bounds))
    };
    let parts: Vec<_> = state.fluids.iter().filter_map(whole).collect();
    let near = |all: &[(usize, Aabb)], bounds: &Aabb| -> Vec<(usize, Aabb)> {
        let close = all.iter().filter(|(_, ball)| ball.intersects(bounds));
        close.cloned().collect()
    };
    for (k, (own, bounds)) in parts.iter().enumerate() {
        for (others, theirs) in parts[k + 1..].iter().filter(|p| p.1.intersects(bounds)) {
            let (own, others) = (near(own, theirs), near(others, bounds));
            let others = Balls::new(&others, own.len(), false);
            for (i, ball) in &own {
                others.for_each_overlap(ball, |j| add(*i, j));
            }
        }
    }
}

/// Bounds of particles. A tree of them takes longer to build than a few queries without one.
struct Balls<'a> {
    all: &'a [(usize, Aabb)],
    tree: Option<BvhTree<usize>>,
}

impl<'a> Balls<'a> {
    fn new(all: &'a [(usize, Aabb)], queries: usize, needs_tree: bool) -> Self {
        let tree = (needs_tree || queries > 32).then(|| BvhTree::build(all));
        Self { all, tree }
    }

    fn for_each_overlap(&self, bounds: &Aabb, mut visit: impl FnMut(usize)) {
        if let Some(tree) = &self.tree {
            return tree.for_each_overlap(bounds, visit);
        }
        for (i, _) in self.all.iter().filter(|(_, ball)| ball.intersects(bounds)) {
            visit(*i);
        }
    }
}

/// Whether it needs no new contacts with others that are still. A platform that moves does: it
/// has to wake what is in its way.
fn is_still(b: &RigidBody) -> bool {
    b.sleeping || b.is_kinematic() && b.v == [0.0; 3] && b.omega == [0.0; 3]
}

/// How far any point of the body can travel in the coming step, plus the contact margin.
fn margin(state: &PhysicsState, b: &RigidBody, dt: f32) -> f32 {
    let config = &state.config;
    let fall = if b.is_kinematic() || b.sleeping {
        0.0
    } else {
        len(config.gravity) * dt
    };
    let spin = match b.shape {
        // Turning a ball about its center moves nothing.
        CollisionShape::Sphere { .. } | CollisionShape::HalfSpace => 0.0,
        _ => len(b.omega) * b.shape.bounding_radius(),
    };
    0.5 * config.contact_margin + (len(b.v) + fall + spin) * dt
}

fn grow(b: Aabb, by: f32) -> Aabb {
    Aabb::new(b.min.map(|c| c - by), b.max.map(|c| c + by))
}

/// Contact point without the rounding radius: it stays put while a ball or capsule rolls.
fn core_point(c: &RigidContactConstraint, a: &RigidBody) -> V3 {
    mul_add(c.r_a, rotate_inv(&a.q, c.normal), c.round_a)
}

fn reuse_impulses(
    new: &mut [RigidContactConstraint],
    old: &[RigidContactConstraint],
    a: &RigidBody,
    b: &RigidBody,
) {
    let size = a.shape.bounding_radius().min(b.shape.bounding_radius());
    let reach = (0.2 * size).powi(2);
    let mut small = [false; 4 * collision::MAX_MANIFOLD_POINTS];
    let mut large = Vec::new();
    let used = match small.get_mut(..old.len()) {
        Some(few) => few,
        None => {
            large.resize(old.len(), false);
            &mut large[..]
        }
    };
    for c in new {
        let point = core_point(c, a);
        let nearest = old
            .iter()
            .zip(used.iter())
            .enumerate()
            .filter(|(_, (_, used))| !**used)
            .map(|(k, (o, _))| (k, len_sq(sub(core_point(o, a), point))))
            .min_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((k, _)) = nearest.filter(|(_, distance)| *distance <= reach) {
            used[k] = true;
            c.warm_start_from(&old[k]);
        }
    }
}
