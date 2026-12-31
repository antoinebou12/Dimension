//! A person of eleven bones that follows an animation or falls.

use super::{V3, WorldLab, finite};
use physics::{Pose, Ragdoll, Skeleton, SkeletonMap, Spring};
use std::f32::consts::TAU;
use wasm_bindgen::prelude::*;

const HEIGHT: f32 = 1.8;
const COUNT: usize = 11;
/// Numbers of the bones on the side of negative x. The other side has 4 more.
const ARM: usize = 3;
const FOREARM: usize = 4;
const THIGH: usize = 5;
const SHIN: usize = 6;

pub struct Doll {
    figure: Ragdoll,
    clip: Clip,
}

/// Movements as angles of the joints.
struct Clip {
    skeleton: Skeleton,
    /// The joint of each bone, as seen from its parent and from the bone.
    joints: Vec<[V3; 2]>,
}

type Quat = [f32; 4];

fn times(a: Quat, b: Quat) -> Quat {
    let ([a, b, c, d], [e, f, g, h]) = (a, b);
    [
        a * e - b * f - c * g - d * h,
        a * f + b * e + c * h - d * g,
        a * g - b * h + c * e + d * f,
        a * h + b * g - c * f + d * e,
    ]
}

fn about(axis: usize, angle: f32) -> Quat {
    let (sin, cos) = (0.5 * angle).sin_cos();
    let mut q = [cos, 0.0, 0.0, 0.0];
    q[axis + 1] = sin;
    q
}

fn rotate(q: Quat, v: V3) -> V3 {
    let [w, x, y, z] = q;
    let [_, a, b, c] = times(times(q, [0.0, v[0], v[1], v[2]]), [w, -x, -y, -z]);
    [a, b, c]
}

fn minus(a: V3, b: V3) -> V3 {
    [0, 1, 2].map(|k| a[k] - b[k])
}

fn plus(a: V3, b: V3) -> V3 {
    [0, 1, 2].map(|k| a[k] + b[k])
}

/// Angles for a moment of a movement: for each bone the turns about x, then about z.
fn angles(kind: &str, t: f32) -> ([[f32; 2]; COUNT], V3) {
    let mut a = [[0.0; 2]; COUNT];
    let mut hips = [0.0; 3];
    match kind {
        "walk" => {
            let phase = TAU * 0.9 * t;
            for (side, sign) in [(0, 1.0), (4, -1.0)] {
                let s = sign * phase.sin();
                let lift = (sign * phase.cos()).max(0.0);
                a[THIGH + side][0] = -0.12 - 0.5 * s;
                a[SHIN + side][0] = 0.18 + 0.75 * lift;
                a[ARM + side][0] = 0.5 * s;
                a[FOREARM + side][0] = -0.55 + 0.25 * s;
            }
            a[1][1] = 0.05 * phase.sin();
            hips[1] = 0.025 * (2.0 * phase).cos() - 0.02;
        }
        "wave" => {
            a[ARM + 4][1] = 1.45;
            a[FOREARM + 4] = [-1.2 + 0.6 * (TAU * 1.3 * t).sin(), 0.0];
            a[ARM][1] = -0.12;
            a[FOREARM][0] = -0.3;
            a[2][1] = 0.15 * (TAU * 0.4 * t).sin();
        }
        "jump" => {
            let up = 0.5 - 0.5 * (TAU * 0.9 * t).cos();
            for (side, sign) in [(0, -1.0), (4, 1.0)] {
                a[ARM + side][1] = sign * (0.1 + 1.35 * up);
                a[THIGH + side][1] = sign * 0.42 * up;
            }
            hips[1] = 0.22 * (up - up * up) - 0.05 * up;
        }
        _ => {}
    }
    (a, hips)
}

impl Clip {
    fn new(figure: &Ragdoll, rest: Pose, height: f32) -> Self {
        let skeleton = Skeleton {
            parents: figure.parents.clone(),
            rest,
        };
        let bones = Ragdoll::human_bones([0.0; 3], height);
        let joints = bones.iter().map(|b| [b.ends[0]; 2]).collect();
        let mut clip = Self { skeleton, joints };
        // The bones stand straight up at rest, but some of them are turned.
        for i in 0..COUNT {
            let seen = |bone: usize, p: V3| {
                let (x, [w, a, b, c]) = clip.skeleton.rest[bone];
                rotate([w, -a, -b, -c], minus(p, x))
            };
            let at = clip.joints[i][0];
            let parent = clip.skeleton.parents[i].unwrap_or(i);
            clip.joints[i] = [seen(parent, at), seen(i, at)];
        }
        clip
    }

    /// All bones at a moment, with the feet at `at`.
    fn pose(&self, kind: &str, t: f32, at: V3) -> Pose {
        let (angles, hips) = angles(kind, t);
        let mut local = self.skeleton.local(&self.skeleton.rest);
        for (i, (x, q)) in local.iter_mut().enumerate() {
            // In world directions of the resting figure, seen from the parent.
            let base = self.skeleton.parents[i].map_or([1.0, 0.0, 0.0, 0.0], |p| {
                let [w, a, b, c] = self.skeleton.rest[p].1;
                [w, -a, -b, -c]
            });
            let turn = times(about(2, angles[i][1]), about(0, angles[i][0]));
            let [w, a, b, c] = base;
            *q = times(times(times(base, turn), [w, -a, -b, -c]), *q);
            // The bone turns about its joint, not about its middle.
            *x = if self.skeleton.parents[i].is_some() {
                minus(self.joints[i][0], rotate(*q, self.joints[i][1]))
            } else {
                plus(plus(*x, hips), at)
            };
        }
        self.skeleton.place(&local)
    }
}

fn flat(pose: &Pose) -> Vec<f32> {
    let one = |(x, q): &(V3, Quat)| [x.as_slice(), q.as_slice()].concat();
    pose.iter().flat_map(one).collect()
}

#[wasm_bindgen]
impl WorldLab {
    /// Adds a person of 1.8 m that looks along z. Returns the number of the first of its 11 bodies:
    /// hips, chest, head, then upper arm, forearm, thigh and shin of both sides.
    #[wasm_bindgen(js_name = addDoll)]
    pub fn add_doll(&mut self, feet: &[f32]) -> Result<usize, String> {
        let feet = finite::<3>("a place", feet)?;
        let figure = Ragdoll::human(&mut self.world, feet, HEIGHT);
        let rest = figure.pose(&self.world);
        let rest = rest.iter().map(|(x, q)| (minus(*x, feet), *q)).collect();
        let first = figure.bodies[0];
        let clip = Clip::new(&figure, rest, HEIGHT);
        self.doll = Some(Doll { figure, clip });
        Ok(first)
    }

    /// Tells the doll how to follow a movement in the next step. `clip` is `walk`, `wave`, `jump` or
    /// `stand`, at a time in seconds and with the feet at a place. `way` is `keyed`, `chased` with a
    /// strength from 0 to 1, `driven` by motors with at most `strength` N·m, or `limp`. `hold` is how
    /// firmly the hips of a driven doll are carried along, from 0 to 1. Without it, the doll falls.
    #[wasm_bindgen(js_name = moveDoll)]
    #[allow(clippy::too_many_arguments)]
    pub fn move_doll(
        &mut self,
        way: &str,
        clip: &str,
        time: f32,
        feet: &[f32],
        strength: f32,
        hold: f32,
        dt: f32,
    ) -> Result<(), String> {
        let feet = finite("a place", feet)?;
        let Some(doll) = &self.doll else {
            return Ok(());
        };
        let world = &mut self.world;
        let pose = |t: f32| doll.clip.pose(clip, t, feet);
        match way {
            "keyed" => doll.figure.key(world, &pose(time + dt), dt),
            "chased" => {
                let strength = strength.clamp(0.0, 1.0);
                doll.figure.chase(world, &pose(time + dt), strength, dt);
            }
            "driven" => {
                let spring = Spring::Tuned {
                    hertz: 8.0,
                    ratio: 1.0,
                };
                let goal = pose(time + dt);
                doll.figure.drive(world, &goal, spring, strength.max(0.0));
                if hold > 0.0 {
                    let hips = &mut world.state.rigid_bodies[doll.figure.bodies[0]];
                    let (x, q) = goal[0];
                    let [w, a, b, c] = hips.q;
                    let turn = times(q, [w, -a, -b, -c]);
                    // A small turn is twice the vector part of its quaternion.
                    let side = 2.0 * turn[0].signum() / dt;
                    let way = minus(x, hips.x);
                    for k in 0..3 {
                        hips.v[k] += hold.min(1.0) * (way[k] / dt - hips.v[k]);
                        hips.omega[k] += hold.min(1.0) * (side * turn[k + 1] - hips.omega[k]);
                    }
                    hips.wake();
                }
            }
            "limp" => doll.figure.release(world),
            _ => return Err(format!("unknown way {way}")),
        }
        Ok(())
    }

    /// The pose of the movement at a time, seven numbers for each bone.
    #[wasm_bindgen(js_name = clipPose)]
    pub fn clip_pose(&self, clip: &str, time: f32, feet: &[f32]) -> Result<Vec<f32>, String> {
        let feet = finite("a place", feet)?;
        let pose = |d: &Doll| flat(&d.clip.pose(clip, time, feet));
        Ok(self.doll.as_ref().map(pose).unwrap_or_default())
    }
}

/// A skeleton for the picture with 19 bones and its partner for the simulation with 11.
#[wasm_bindgen]
pub struct DollMap {
    clip: Clip,
    map: SkeletonMap,
    fine: Skeleton,
    /// For each fine bone whether it has a partner, and its two ends as seen from its joint.
    bones: Vec<(bool, [V3; 2])>,
}

#[wasm_bindgen]
impl DollMap {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let mut world = physics::PhysicsWorld::new();
        let figure = Ragdoll::human(&mut world, [0.0; 3], HEIGHT);
        let rest = figure.pose(&world);
        let clip = Clip::new(&figure, rest, HEIGHT);
        // (parent, coarse partner, where the bone starts, where it ends)
        type Row = (Option<usize>, Option<usize>, V3, V3);
        let at = |x: f32, y: f32| [x, y, 0.0];
        let mut rows: Vec<Row> = vec![
            (None, Some(0), at(0.0, 0.93), at(0.0, 1.03)),
            (Some(0), None, at(0.0, 1.03), at(0.0, 1.12)),
            (Some(1), None, at(0.0, 1.12), at(0.0, 1.21)),
            (Some(2), None, at(0.0, 1.21), at(0.0, 1.3)),
            (Some(3), Some(1), at(0.0, 1.3), at(0.0, 1.42)),
            (Some(4), None, at(0.0, 1.42), at(0.0, 1.55)),
            (Some(5), Some(2), at(0.0, 1.55), at(0.0, 1.76)),
        ];
        for (side, first) in [(-1.0, 3), (1.0, 7)] {
            let x = |v: f32| v * side;
            let k = rows.len();
            rows.extend([
                (Some(4), None, at(x(0.02), 1.42), at(x(0.21), 1.42)),
                (Some(k), Some(first), at(x(0.23), 1.41), at(x(0.26), 1.11)),
                (
                    Some(k + 1),
                    Some(first + 1),
                    at(x(0.26), 1.1),
                    at(x(0.28), 0.82),
                ),
                (Some(k + 2), None, at(x(0.28), 0.8), at(x(0.285), 0.66)),
                (Some(0), Some(first + 2), at(x(0.1), 0.88), at(x(0.11), 0.5)),
                (
                    Some(k + 4),
                    Some(first + 3),
                    at(x(0.11), 0.48),
                    at(x(0.11), 0.08),
                ),
            ]);
        }
        let turn = [1.0, 0.0, 0.0, 0.0];
        let fine = Skeleton {
            parents: rows.iter().map(|r| r.0).collect(),
            rest: rows.iter().map(|r| (r.2, turn)).collect(),
        };
        let pairs = rows.iter().enumerate();
        let pairs = pairs.filter_map(|(i, r)| Some((i, r.1?))).collect();
        let map = SkeletonMap::new(fine.clone(), clip.skeleton.clone(), pairs);
        let bones = rows
            .iter()
            .map(|r| (r.1.is_some(), [[0.0; 3], minus(r.3, r.2)]));
        Self {
            clip,
            map,
            fine: fine.clone(),
            bones: bones.collect(),
        }
    }

    /// Which bones of the picture have a partner in the simulation.
    pub fn partners(&self) -> Vec<u8> {
        self.bones.iter().map(|b| u8::from(b.0)).collect()
    }

    /// Both ends of all bones of the picture, for a pose of the 11 bones of the simulation. The bones
    /// without a partner keep the pose of the movement.
    pub fn drawn(&self, bodies: &[f32]) -> Vec<f32> {
        let coarse: Pose = bodies
            .as_chunks::<7>()
            .0
            .iter()
            .map(|&[x, y, z, w, i, j, k]| ([x, y, z], [w, i, j, k]))
            .collect();
        if coarse.len() != self.clip.skeleton.rest.len() {
            return Vec::new();
        }
        self.ends(&self.map.to_fine(&coarse, &self.fine.rest))
    }

    /// The pose of the 11 bones for a moment of a movement, carried from the many bones to the few.
    pub fn coarse(&self, clip: &str, time: f32) -> Vec<f32> {
        let coarse = self.clip.pose(clip, time, [0.0; 3]);
        let fine = self.map.to_fine(&coarse, &self.fine.rest);
        flat(&self.map.to_coarse(&fine))
    }
}

impl DollMap {
    fn ends(&self, pose: &Pose) -> Vec<f32> {
        let bones = pose.iter().zip(&self.bones);
        bones
            .flat_map(|((x, q), (_, ends))| ends.map(|p| plus(*x, rotate(*q, p))).concat())
            .collect()
    }
}
