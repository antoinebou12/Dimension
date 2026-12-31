//! Figures of joined bodies that fall limp, follow an animation, or do a bit of both.

use crate::body::{CollisionShape, RigidBody};
use crate::joint::{Joint, PoseDrive, Spring};
use crate::math_util::{
    Quat, V3, add, conjugate, cross, dot, len, mul_add, normalize_or, rotate, rotation_vector,
    scale, sub, turn,
};
use crate::world::PhysicsWorld;
use mathlib::math3d::{QUAT_IDENTITY, quat_mul, quat_normalize};

/// Place and orientation of each bone in the world.
pub type Pose = Vec<([f32; 3], [f32; 4])>;

/// One part of a figure, described in the pose in which it is built.
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    /// Number of the bone that carries it, which comes earlier in the list.
    pub parent: Option<usize>,
    /// Its two ends. The joint to the parent sits at the first one.
    pub ends: [[f32; 3]; 2],
    /// Radius of the flesh around it.
    pub radius: f32,
    /// Mass in kg.
    pub mass: f32,
    /// How far it can swing toward its own side and forward, in radians.
    pub swing: [f32; 2],
    /// How far it can twist about its own axis, in radians.
    pub twist: [f32; 2],
    /// Only bends about this axis, between two angles, like a knee.
    pub hinge: Option<([f32; 3], [f32; 2])>,
}

/// Bodies and joints that make up a figure.
///
/// # Examples
///
/// ```
/// use physics::{PhysicsWorld, Ragdoll};
/// let mut world = PhysicsWorld::new();
/// world.add_ground(0.0);
/// let figure = Ragdoll::human(&mut world, [0.0, 0.5, 0.0], 1.8);
/// for _ in 0..240 {
///     world.step(1.0 / 60.0);
/// }
/// let head = &world.state.rigid_bodies[figure.bodies[2]];
/// assert!(head.x[1] < 0.6); // nobody holds it, so it lies on the floor
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Ragdoll {
    /// Index of the body of each bone.
    pub bodies: Vec<usize>,
    /// Index of the joint that holds each bone, or `None` for the root.
    pub joints: Vec<Option<usize>>,
    /// The bone that carries each bone.
    pub parents: Vec<Option<usize>>,
    /// Weight of each bone, to bring it back after it was steered from outside.
    masses: Vec<(f32, [f32; 9])>,
}

/// Turns the y axis onto `to` the short way.
fn from_y(to: V3) -> Quat {
    let y = [0.0, 1.0, 0.0];
    let c = dot(y, to);
    if c < -0.9999 {
        return [0.0, 1.0, 0.0, 0.0];
    }
    let [a, b, d] = cross(y, to);
    quat_normalize(&[1.0 + c, a, b, d])
}

impl Ragdoll {
    /// Adds a figure to the world.
    pub fn new(world: &mut PhysicsWorld, bones: &[Bone]) -> Self {
        let mut figure = Self {
            bodies: Vec::new(),
            joints: Vec::new(),
            parents: bones.iter().map(|b| b.parent).collect(),
            masses: Vec::new(),
        };
        for bone in bones {
            let [a, b] = bone.ends;
            let long = sub(b, a);
            let shape = CollisionShape::Capsule {
                radius: bone.radius,
                half_height: 0.5 * len(long),
            };
            let axis = normalize_or(long, [0.0, 1.0, 0.0]);
            let body = RigidBody::new(scale(add(a, b), 0.5), bone.mass, shape)
                .with_orientation(from_y(axis));
            figure.masses.push((body.inv_mass, body.inv_inertia));
            let me = world.add_body(body);
            let joint = bone.parent.map(|parent| {
                let carrier = figure.bodies[parent];
                let joint = match bone.hinge {
                    Some((axis, [low, high])) => {
                        let hinge = world.joint(me, carrier, a, axis).hinge();
                        hinge.with_limits(low, high)
                    }
                    None => {
                        let joint = world.joint(me, carrier, a, axis);
                        joint.swing_twist(bone.swing, bone.twist)
                    }
                };
                world.add_joint(joint)
            });
            figure.bodies.push(me);
            figure.joints.push(joint);
        }
        // Parts that share a neighbor overlap at the joint.
        for (i, p) in figure.parents.iter().enumerate() {
            for (j, q) in figure.parents.iter().enumerate().skip(i + 1) {
                if p.is_some() && p == q || p.is_some_and(|p| figure.parents[p] == Some(j)) {
                    let [a, b] = [figure.bodies[i], figure.bodies[j]];
                    world.pipeline.ignore_pair(a, b);
                }
            }
        }
        figure
    }

    /// Adds a standing person that looks along z. The feet are at `at`.
    ///
    /// The bones are: hips, chest, head, then for the left and the right side (negative and
    /// positive x): upper arm, forearm, thigh, shin.
    pub fn human(world: &mut PhysicsWorld, at: [f32; 3], height: f32) -> Self {
        Self::new(world, &Self::human_bones(at, height))
    }

    /// The bones of [`human`](Self::human).
    #[must_use]
    pub fn human_bones(at: [f32; 3], height: f32) -> Vec<Bone> {
        let s = height / 1.8;
        let place = |x: f32, y: f32| add(at, [x * s, y * s, 0.0]);
        let bone = |parent: Option<usize>, ends: [[f32; 2]; 2], radius: f32, mass: f32| Bone {
            parent,
            ends: ends.map(|[x, y]| place(x, y)),
            radius: radius * s,
            mass: mass * s * s * s,
            swing: [0.5, 0.5],
            twist: [-0.4, 0.4],
            hinge: None,
        };
        let mut bones = vec![
            bone(None, [[0.0, 0.93], [0.0, 1.0]], 0.14, 14.0),
            bone(Some(0), [[0.0, 1.12], [0.0, 1.34]], 0.15, 26.0),
            Bone {
                swing: [0.6, 0.6],
                twist: [-1.0, 1.0],
                ..bone(Some(1), [[0.0, 1.55], [0.0, 1.68]], 0.1, 5.0)
            },
        ];
        for side in [-1.0, 1.0] {
            let first = bones.len();
            bones.push(Bone {
                swing: [1.5, 1.7],
                twist: [-0.8, 0.8],
                ..bone(
                    Some(1),
                    [[0.23 * side, 1.4], [0.26 * side, 1.13]],
                    0.05,
                    2.5,
                )
            });
            bones.push(Bone {
                hinge: Some(([1.0, 0.0, 0.0], [-2.4, 0.05])),
                ..bone(
                    Some(first),
                    [[0.26 * side, 1.1], [0.28 * side, 0.82]],
                    0.042,
                    1.6,
                )
            });
            bones.push(Bone {
                swing: [0.7, 1.4],
                twist: [-0.4, 0.4],
                ..bone(
                    Some(0),
                    [[0.1 * side, 0.88], [0.11 * side, 0.52]],
                    0.075,
                    8.0,
                )
            });
            bones.push(Bone {
                hinge: Some(([1.0, 0.0, 0.0], [-0.05, 2.4])),
                ..bone(
                    Some(first + 2),
                    [[0.11 * side, 0.48], [0.11 * side, 0.08]],
                    0.058,
                    4.0,
                )
            });
        }
        bones
    }

    /// Where the bones are now.
    #[must_use]
    pub fn pose(&self, world: &PhysicsWorld) -> Pose {
        let bodies = &world.state.rigid_bodies;
        let place = |&i: &usize| (bodies[i].x, bodies[i].q);
        self.bodies.iter().map(place).collect()
    }

    /// Hard keying: the bones follow a pose exactly in the next step, and nothing can stop them.
    pub fn key(&self, world: &mut PhysicsWorld, pose: &Pose, dt: f32) {
        for (&i, target) in self.bodies.iter().zip(pose) {
            let b = &mut world.state.rigid_bodies[i];
            (b.inv_mass, b.inv_inertia) = (0.0, [0.0; 9]);
            [b.v, b.omega] = toward(b, target, dt);
            b.wake();
        }
    }

    /// Soft keying: gives each bone the velocity that leads to the pose. Collisions still count.
    ///
    /// A `strength` of 1 aims at the pose in the next step, less than 1 lets it lag behind.
    pub fn chase(&self, world: &mut PhysicsWorld, pose: &Pose, strength: f32, dt: f32) {
        self.loosen(world);
        let gravity = world.state.config.gravity_vector();
        for (&i, target) in self.bodies.iter().zip(pose) {
            let b = &mut world.state.rigid_bodies[i];
            let [v, omega] = toward(b, target, dt);
            b.v = mul_add(b.v, sub(v, b.v), strength);
            b.omega = mul_add(b.omega, sub(omega, b.omega), strength);
            b.force = mul_add(b.force, gravity, -strength * b.gravity_scale / b.inv_mass);
            b.wake();
        }
    }

    /// Motors in the joints turn the bones to a pose, each with at most `max` N·m. The figure has to
    /// keep its balance by itself.
    pub fn drive(&self, world: &mut PhysicsWorld, pose: &Pose, spring: Spring, max: f32) {
        self.loosen(world);
        for (i, joint) in self.joints.iter().enumerate() {
            let (Some(joint), Some(parent)) = (joint, self.parents[i]) else {
                continue;
            };
            let joint = world.joint_mut(*joint);
            let target = relative(joint, &pose[i].1, &pose[parent].1);
            joint.drive_pose(Some(PoseDrive {
                target,
                spring,
                max,
            }));
        }
    }

    /// Lets go of everything, so that the figure falls limp.
    pub fn release(&self, world: &mut PhysicsWorld) {
        self.loosen(world);
        for joint in self.joints.iter().flatten() {
            world.joint_mut(*joint).drive_pose(None);
        }
    }

    /// Makes the joints hard to move, like in a doll that keeps its pose a little.
    pub fn stiffen(&self, world: &mut PhysicsWorld, friction: f32) {
        for joint in self.joints.iter().flatten() {
            let joint = world.joint_mut(*joint);
            for k in 3..6 {
                if let Some(axis) = joint.axis_mut(k) {
                    axis.drive = if friction > 0.0 {
                        crate::Drive::Friction { max: friction }
                    } else {
                        crate::Drive::Off
                    };
                }
            }
        }
    }

    fn loosen(&self, world: &mut PhysicsWorld) {
        for (&i, (inv_mass, inv_inertia)) in self.bodies.iter().zip(&self.masses) {
            let b = &mut world.state.rigid_bodies[i];
            (b.inv_mass, b.inv_inertia) = (*inv_mass, *inv_inertia);
        }
    }
}

/// Velocities that bring a body to a place in `dt`.
fn toward(b: &RigidBody, (x, q): &(V3, Quat), dt: f32) -> [V3; 2] {
    let turn = quat_mul(q, &conjugate(&b.q));
    [sub(*x, b.x), rotation_vector(&turn)].map(|d| scale(d, 1.0 / dt))
}

/// Orientation of the frame of A seen from the frame of B, for two orientations of the bodies.
fn relative(joint: &Joint, a: &Quat, b: &Quat) -> Quat {
    let [a, b] = [quat_mul(a, &joint.frame_a.q), quat_mul(b, &joint.frame_b.q)];
    quat_normalize(&quat_mul(&conjugate(&b), &a))
}

/// Bones in a tree. Each one has a place and an orientation in the world.
///
/// The place of a bone is best the joint to its parent. Then neighbors stay together when they turn.
#[derive(Clone, Debug, PartialEq)]
pub struct Skeleton {
    /// The bone that carries each bone. It comes earlier in the list.
    pub parents: Vec<Option<usize>>,
    /// The pose in which both skeletons fit onto each other.
    pub rest: Pose,
}

impl Skeleton {
    /// Places all bones from their places relative to the parents.
    #[must_use]
    pub fn place(&self, local: &Pose) -> Pose {
        let mut out: Pose = Vec::with_capacity(local.len());
        for (i, (at, q)) in local.iter().enumerate() {
            let placed = match self.parents[i].map(|p| out[p]) {
                Some((x, turned)) => (add(x, rotate(&turned, *at)), quat_mul(&turned, q)),
                None => (*at, *q),
            };
            out.push((placed.0, quat_normalize(&placed.1)));
        }
        out
    }

    /// Places of all bones relative to their parents.
    #[must_use]
    pub fn local(&self, pose: &Pose) -> Pose {
        let seen = |(i, (x, q)): (usize, &(V3, Quat))| match self.parents[i].map(|p| pose[p]) {
            Some((from, turned)) => {
                let back = conjugate(&turned);
                (rotate(&back, sub(*x, from)), quat_mul(&back, q))
            }
            None => (*x, *q),
        };
        pose.iter().enumerate().map(seen).collect()
    }
}

/// Carries poses between a skeleton with many bones, for the picture, and one with few, for the
/// simulation.
///
/// # Examples
///
/// ```
/// use physics::{Skeleton, SkeletonMap};
/// let turn = [1.0, 0.0, 0.0, 0.0];
/// let chain = |ys: &[f32]| Skeleton {
///     parents: (0..ys.len()).map(|i| i.checked_sub(1)).collect(),
///     rest: ys.iter().map(|y| ([0.0, *y, 0.0], turn)).collect(),
/// };
/// // A spine with four bones is one bone in the simulation.
/// let (fine, coarse) = (chain(&[0.0, 0.1, 0.2, 0.3]), chain(&[0.0, 0.3]));
/// let map = SkeletonMap::new(fine.clone(), coarse.clone(), vec![(0, 0), (3, 1)]);
/// assert_eq!(map.to_coarse(&fine.rest), coarse.rest);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct SkeletonMap {
    fine: Skeleton,
    coarse: Skeleton,
    /// For each coarse bone: its fine one, and the way from there to it.
    down: Vec<Option<(usize, V3, Quat)>>,
    /// For each fine bone: its coarse one, and the way from there to it.
    up: Vec<Option<(usize, V3, Quat)>>,
}

/// Place of `b` as seen from `a`.
fn seen_from(a: &(V3, Quat), b: &(V3, Quat)) -> (V3, Quat) {
    let back = conjugate(&a.1);
    (rotate(&back, sub(b.0, a.0)), quat_mul(&back, &b.1))
}

fn place_on(a: &(V3, Quat), at: V3, q: &Quat) -> (V3, Quat) {
    (
        add(a.0, rotate(&a.1, at)),
        quat_normalize(&quat_mul(&a.1, q)),
    )
}

impl SkeletonMap {
    /// Pairs bones of both skeletons, `(fine, coarse)`, by their rest poses.
    #[must_use]
    pub fn new(fine: Skeleton, coarse: Skeleton, pairs: Vec<(usize, usize)>) -> Self {
        let mut down = vec![None; coarse.rest.len()];
        let mut up = vec![None; fine.rest.len()];
        for (f, c) in pairs {
            let (at, q) = seen_from(&fine.rest[f], &coarse.rest[c]);
            down[c] = Some((f, at, q));
            let (at, q) = seen_from(&coarse.rest[c], &fine.rest[f]);
            up[f] = Some((c, at, q));
        }
        Self {
            fine,
            coarse,
            down,
            up,
        }
    }

    /// The pose of the simulated figure for a pose of the drawn one.
    #[must_use]
    pub fn to_coarse(&self, fine: &Pose) -> Pose {
        let local = self.coarse.local(&self.coarse.rest);
        let mut out: Pose = Vec::with_capacity(self.down.len());
        for (i, from) in self.down.iter().enumerate() {
            let placed = match (from, self.coarse.parents[i]) {
                (Some((f, at, q)), _) => place_on(&fine[*f], *at, q),
                (None, Some(p)) => place_on(&out[p], local[i].0, &local[i].1),
                (None, None) => local[i],
            };
            out.push(placed);
        }
        out
    }

    /// The pose of the drawn figure for a pose of the simulated one.
    ///
    /// Bones without a partner, such as fingers, keep their place relative to the parent as in
    /// `animated`. A row of them between two bones with partners, such as a spine, shares the bend
    /// among its joints. Then it swings and stretches a bit so that it ends at the right place.
    #[must_use]
    pub fn to_fine(&self, coarse: &Pose, animated: &Pose) -> Pose {
        let local = self.fine.local(animated);
        let mut out: Pose = Vec::with_capacity(self.up.len());
        for i in 0..self.up.len() {
            let placed = match (&self.up[i], self.fine.parents[i]) {
                (Some((c, at, q)), _) => place_on(&coarse[*c], *at, q),
                (None, Some(p)) => place_on(&out[p], local[i].0, &local[i].1),
                (None, None) => local[i],
            };
            out.push(placed);
            if self.up[i].is_some() {
                self.bend_row(&mut out, i);
            }
        }
        out
    }

    /// Leads the bones between bone `end` and its next relative with a partner to `end`.
    fn bend_row(&self, out: &mut Pose, end: usize) {
        let mut row = Vec::new();
        let mut at = self.fine.parents[end];
        while let Some(i) = at.filter(|i| self.up[*i].is_none()) {
            row.insert(0, i);
            at = self.fine.parents[i];
        }
        let (Some(_), Some(&last)) = (at, row.last()) else {
            return;
        };
        // Where `end` would be if the row did not know about it.
        let (rest, rest_turn) = seen_from(&self.fine.rest[last], &self.fine.rest[end]);
        let loose = place_on(&out[last], rest, &rest_turn);
        // Each joint takes the same share of the bend.
        let bend = rotation_vector(&quat_mul(&out[end].1, &conjugate(&loose.1)));
        let share = 1.0 / (row.len() + 1) as f32;
        let mut places: Vec<V3> = row.iter().map(|i| out[*i].0).collect();
        places.push(loose.0);
        let foot = places[0];
        let mut x = foot;
        for (k, &i) in row.iter().enumerate() {
            let turned = turn(&QUAT_IDENTITY, scale(bend, share * (k + 1) as f32));
            out[i] = (x, quat_normalize(&quat_mul(&turned, &out[i].1)));
            x = add(x, rotate(&turned, sub(places[k + 1], places[k])));
        }
        // Swing and stretch the row so that its end comes to `end`.
        let (hangs, goal) = (sub(x, foot), sub(out[end].0, foot));
        let (long, wide) = (len(hangs), len(goal));
        if long < 1e-6 || wide < 1e-6 {
            return;
        }
        let [a, b] = [scale(hangs, 1.0 / long), scale(goal, 1.0 / wide)];
        let [x, y, z] = cross(a, b);
        let c = dot(a, b);
        if c < -0.999 {
            return;
        }
        let swing = quat_normalize(&[1.0 + c, x, y, z]);
        for i in row {
            let (p, q) = out[i];
            let moved = rotate(&swing, scale(sub(p, foot), wide / long));
            out[i] = (add(foot, moved), quat_normalize(&quat_mul(&swing, &q)));
        }
    }
}
