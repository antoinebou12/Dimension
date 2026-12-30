//! An arm with two links that reaches for points: the angles follow from the lengths.

use super::build::Place;
use super::document::{Document, Joined, Kind};
use crate::viewport::math::{
    Quat, Vec3, Y, Z, about, add, dot, length, mix, mul, scale, sub, turn,
};
use std::f32::consts::PI;

/// The second link stops this far before the arm would be straight.
const BENT: f32 = 0.04;

/// A robot that follows its path.
#[derive(Clone, Debug, PartialEq)]
pub struct Robot {
    pub id: u32,
    /// The upper arm, the forearm, and what sits at its end.
    arms: Vec<Limb>,
    /// Shoulder, elbow and wrist at the start.
    joints: [Vec3; 3],
}

#[derive(Clone, Debug, PartialEq)]
struct Limb {
    id: u32,
    /// Number of the joint it hangs on, at most 2.
    joint: usize,
    rest: Place,
}

impl Robot {
    /// All robots that should follow a path, or why one cannot.
    pub fn find_all(doc: &Document) -> Vec<Result<Self, (u32, String)>> {
        let wants = |n: &&std::sync::Arc<super::document::Node>| {
            matches!(n.kind, Kind::Robot { ik: true, .. })
        };
        let robots = doc.nodes.iter().filter(wants);
        robots
            .map(|n| {
                Self::find(doc, n.id).ok_or_else(|| {
                    (
                        n.id,
                        "Following a path needs an arm with two hinges in a row".to_owned(),
                    )
                })
            })
            .collect()
    }

    fn find(doc: &Document, id: u32) -> Option<Self> {
        let family = doc.family(id);
        // First object, second object and place of each joint.
        let joints: Vec<(u32, u32, Vec3)> = family
            .iter()
            .filter_map(|id| doc.node(*id))
            .filter_map(|n| match n.kind {
                Kind::Joint {
                    a: Some(a),
                    b: Some(b),
                    joint,
                    ..
                } if joint != Joined::Spring => Some((a, b, n.transform.position)),
                _ => None,
            })
            .collect();
        let root = joints
            .iter()
            .map(|j| j.0)
            .find(|a| joints.iter().all(|j| j.1 != *a))?;
        let next = |from: u32| joints.iter().find(|j| j.0 == from);
        let (shoulder, elbow) = {
            let first = next(root)?;
            (first, next(first.1)?)
        };
        let wrist = next(elbow.1);
        let end = match wrist {
            Some(j) => j.2,
            None => {
                // Without a hand, the forearm ends as far behind its middle as it starts before it.
                let middle = doc.node(elbow.1)?.transform.position;
                add(middle, sub(middle, elbow.2))
            }
        };
        let mut arms = Vec::new();
        let mut add_limb = |id: u32, joint: usize| {
            if let Some(node) = doc.node(id) {
                arms.push(Limb {
                    id,
                    joint,
                    rest: Place::of(&node.transform),
                });
            }
        };
        add_limb(shoulder.1, 0);
        add_limb(elbow.1, 1);
        let mut hands: Vec<u32> = wrist.map(|j| j.1).into_iter().collect();
        while let Some(hand) = hands.pop() {
            add_limb(hand, 2);
            hands.extend(joints.iter().filter(|j| j.0 == hand).map(|j| j.1));
        }
        let joints = [shoulder.2, elbow.2, end];
        let long =
            length(sub(joints[1], joints[0])) > 1e-3 && length(sub(joints[2], joints[1])) > 1e-3;
        (long && arms.len() < 60).then_some(Self { id, arms, joints })
    }

    pub fn links(&self) -> impl Iterator<Item = u32> + '_ {
        self.arms.iter().map(|a| a.id)
    }

    /// Where the hand should be at a time.
    fn target(&self, doc: &Document, time: f32) -> Vec3 {
        let shoulder = self.joints[0];
        let Some(Kind::Robot {
            waypoints,
            path_speed,
            ..
        }) = doc.node(self.id).map(|n| &n.kind)
        else {
            return self.joints[2];
        };
        let count = waypoints.len();
        if count == 0 {
            let wave = (0.9 * time).sin();
            let sway = [
                0.76 + 0.14 * wave,
                0.86 + 0.18 * (0.6 * time).cos(),
                0.18 * wave,
            ];
            let reach = self.lengths().iter().sum::<f32>() / 1.62;
            return add(shoulder, scale(sway, reach));
        }
        let phase = (time * path_speed).rem_euclid(count as f32);
        let from = phase as usize % count;
        let share = phase.fract();
        let eased = share * share * (3.0 - 2.0 * share);
        mix(waypoints[from], waypoints[(from + 1) % count], eased)
    }

    fn lengths(&self) -> [f32; 2] {
        [0, 1].map(|k| length(sub(self.joints[k + 1], self.joints[k])))
    }

    /// Places of the links at a time.
    pub fn poses(&self, doc: &Document, time: f32) -> Vec<(u32, Place)> {
        let shoulder = self.joints[0];
        let [upper, lower] = self.lengths();
        let way = sub(self.target(doc, time), shoulder);
        let flat = way[0].hypot(way[2]).max(0.05 * upper);
        let yaw = if way[0].hypot(way[2]) > 1e-4 {
            (-way[2]).atan2(way[0])
        } else {
            0.0
        };
        let shortest = (upper - lower).abs() + BENT;
        let reach = flat
            .hypot(way[1])
            .clamp(shortest, (upper + lower - BENT).max(shortest));
        let cos = (reach * reach - upper * upper - lower * lower) / (2.0 * upper * lower);
        let elbow = cos.clamp(-1.0, 1.0).acos();
        let lift = way[1].atan2(flat) + (lower * elbow.sin()).atan2(upper + lower * elbow.cos());
        let turns = [along(yaw, lift), along(yaw, lift - elbow)];
        let ends = {
            let elbow = add(shoulder, turn(turns[0], [upper, 0.0, 0.0]));
            [
                shoulder,
                elbow,
                add(elbow, turn(turns[1], [lower, 0.0, 0.0])),
            ]
        };
        let rest = [0, 1].map(|k| direction(sub(self.joints[k + 1], self.joints[k])));
        let place = |limb: &Limb| {
            let bone = limb.joint.min(1);
            // From the turn at the start to the turn now, about the joint.
            let q = mul(turns[bone], crate::viewport::math::inverse(rest[bone]));
            let at = add(
                ends[limb.joint],
                turn(q, sub(limb.rest.at, self.joints[limb.joint])),
            );
            (
                limb.id,
                Place {
                    at,
                    q: mul(q, limb.rest.q),
                },
            )
        };
        self.arms.iter().map(place).collect()
    }
}

/// Turns +X to a heading and an elevation.
fn along(yaw: f32, lift: f32) -> Quat {
    mul(about(Y, yaw), about(Z, lift))
}

fn direction(way: Vec3) -> Quat {
    let flat = way[0].hypot(way[2]);
    let yaw = if flat > 1e-4 * length(way) {
        (-way[2]).atan2(way[0])
    } else {
        0.0
    };
    along(yaw, way[1].atan2(flat))
}

/// Velocity and spin that bring a body from one place to another in `dt` seconds.
pub fn drive(from: &Place, to: &Place, dt: f32) -> [Vec3; 2] {
    let [mut w, x, y, z] = mul(to.q, crate::viewport::math::inverse(from.q));
    let mut axis = [x, y, z];
    if w < 0.0 {
        w = -w;
        axis = scale(axis, -1.0);
    }
    let sin = dot(axis, axis).sqrt();
    let angle = 2.0 * sin.atan2(w).min(PI);
    let spin = if sin > 1e-9 {
        scale(axis, angle / (sin * dt))
    } else {
        [0.0; 3]
    };
    [scale(sub(to.at, from.at), 1.0 / dt), spin]
}
