//! Direct solver that treats all rigid joints as one linear system.
//!
//! Gauss–Seidel passes a push along a chain one joint per sweep. With a heavy ball on light links,
//! hundreds of sweeps would be too few, and the chain stretches like rubber. This solver finds the
//! exact impulses `λ` that stop all joints from coming apart, `(J M⁻¹ Jᵀ) λ = −J v`, no matter how
//! different the masses are.
//!
//! Two joints share an entry of the matrix only if they hold the same body. In a good order, the
//! matrix of a chain is a narrow band, and that of a tree is not much wider. Cholesky's method
//! never fills in anything outside of that band, so the cost grows with the number of joints and
//! not with its cube.
//!
//! One danger is left. A light link under a large pull vibrates like a short string. If it does so
//! faster than the time steps can follow, each step makes it worse. [`JointSystem::steady`] makes
//! such links harder to turn, just as much as the steps need. It changes nothing about the way of
//! the heavy ball.
//!
//! - D. Baraff, *Linear-Time Dynamics using Lagrange Multipliers* (1996), for solving joints
//!   directly.
//! - E. Cuthill and J. McKee, *Reducing the bandwidth of sparse symmetric matrices* (1969), for the
//!   order.
//! - S. Andrews, M. Teichmann and P. Kry, *Geometric Stiffness for Real-time Constrained Multibody
//!   Dynamics* (2017), for the light links.

use crate::body::inverse;
use crate::math_util::{
    Mat3, V3, add, any_perpendicular, cross, dot, len, mat_vec, mul_add, rotate, scale, sub, turn,
};
use crate::rigid_solver::{RigidConstraints, Softness, SolverBody, wrap_angle};

/// Largest cost of the factors of one group of joints, in multiplications. A larger group is left
/// to Gauss–Seidel.
const MOST_WORK: usize = 1_500_000;
/// A row that others already imply, like in a closed loop of hinges, keeps less than this share of
/// its diagonal. It gets no impulse.
const REDUNDANT: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Ball(usize),
    Hinge(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Joint {
    source: Source,
    ends: [usize; 2],
    /// Which ends can move. Only through those do joints act on each other.
    free: [bool; 2],
    rows: usize,
}

/// How much a body resists turning at least, so that its joints do not make it vibrate too fast.
#[derive(Clone, Copy, Debug, Default)]
struct Need {
    inertia: f32,
    /// The longest lever, times its pull.
    lever: V3,
}

/// One scalar equation. Body B gets the opposite of `linear` and of its arm.
#[derive(Clone, Copy, Debug, Default)]
struct Row {
    linear: V3,
    arms: [V3; 2],
    /// Inverse inertia times arm.
    turns: [V3; 2],
    error: f32,
}

/// The joints of a world, in the order of the matrix. Keeps its memory from step to step.
#[derive(Default)]
pub(crate) struct JointSystem {
    joints: Vec<Joint>,
    /// As they were given, to see whether anything has changed.
    given: Vec<Joint>,
    /// First row of each joint.
    starts: Vec<usize>,
    /// Joint and an earlier one that holds the same body, with the side of that body.
    shared: Vec<[usize; 4]>,
    rows: Vec<Row>,
    /// First column of each row that may be other than zero.
    left: Vec<usize>,
    /// Where the row begins in `factor`, minus `left`.
    at: Vec<usize>,
    factor: Vec<f64>,
    side: Vec<f64>,
    balls: Vec<bool>,
    hinges: Vec<bool>,
    /// For each body.
    needs: Vec<Need>,
    /// Bodies that are harder to turn now, and what they were before.
    steadied: Vec<(usize, Mat3)>,
}

impl JointSystem {
    /// Whether the system solves this ball joint, so that nobody else has to.
    pub fn has_ball(&self, i: usize) -> bool {
        self.balls.get(i).copied().unwrap_or(false)
    }

    pub fn has_hinge(&self, i: usize) -> bool {
        self.hinges.get(i).copied().unwrap_or(false)
    }

    /// Takes no joints, and leaves them all to others.
    pub fn clear(&mut self) {
        self.given.clear();
        self.joints.clear();
        self.shared.clear();
        self.balls.clear();
        self.hinges.clear();
        self.steadied.clear();
    }

    /// First column of each row of the factor, and the rows one after the other.
    pub fn factor(&self) -> (&[usize], &[f64]) {
        (&self.left, &self.factor)
    }

    /// Finds out which joints hang together. Call it once per step.
    pub fn collect(&mut self, constraints: &RigidConstraints<'_>, bodies: &[SolverBody]) {
        self.steadied.clear();
        let free = |i: usize| bodies[i].inv_mass > 0.0;
        let moves = |a: usize, b: usize| a != b && (free(a) || free(b));
        let balls = constraints.balls.iter().enumerate();
        let balls = balls
            .filter(|(_, c)| c.compliance <= 0.0 && moves(c.body_a, c.body_b))
            .map(|(i, c)| Joint {
                source: Source::Ball(i),
                ends: [c.body_a, c.body_b],
                free: [free(c.body_a), free(c.body_b)],
                rows: 3,
            });
        let hinges = constraints.hinges.iter().enumerate();
        let hinges = hinges
            .filter(|(_, c)| !c.disabled && c.compliance <= 0.0 && moves(c.body_a, c.body_b))
            .map(|(i, c)| Joint {
                source: Source::Hinge(i),
                ends: [c.body_a, c.body_b],
                free: [free(c.body_a), free(c.body_b)],
                rows: if c.limits.is_some_and(|[low, high]| low >= high) {
                    6
                } else {
                    5
                },
            });
        let given: Vec<Joint> = balls.chain(hinges).collect();
        if given == self.given
            && self.balls.len() == constraints.balls.len()
            && self.hinges.len() == constraints.hinges.len()
        {
            return;
        }
        self.balls = vec![false; constraints.balls.len()];
        self.hinges = vec![false; constraints.hinges.len()];
        self.arrange(&given, bodies.len());
        self.given = given;
    }

    /// Orders the joints so that those which share a body are close to each other.
    fn arrange(&mut self, given: &[Joint], bodies: usize) {
        // A body that cannot move passes nothing on.
        let mut on_body: Vec<Vec<usize>> = vec![Vec::new(); bodies];
        for (j, joint) in given.iter().enumerate() {
            for (end, free) in joint.ends.into_iter().zip(joint.free) {
                if free {
                    on_body[end].push(j);
                }
            }
        }
        let near = |j: usize| {
            let ends = given[j].ends.into_iter();
            ends.flat_map(|e| &on_body[e])
                .copied()
                .filter(move |&k| k != j)
        };
        let degree: Vec<usize> = (0..given.len()).map(|j| near(j).count()).collect();
        // Walks through a group, layer by layer, and in each layer from the loosest joint on.
        let walk = |first: usize, seen: &mut [bool]| {
            let mut order = vec![first];
            seen[first] = true;
            let mut next = 0;
            while next < order.len() {
                let begin = order.len();
                for k in near(order[next]) {
                    if !std::mem::replace(&mut seen[k], true) {
                        order.push(k);
                    }
                }
                order[begin..].sort_by_key(|&k| (degree[k], k));
                next += 1;
            }
            order
        };

        self.joints.clear();
        self.shared.clear();
        self.starts.clear();
        self.left.clear();
        let mut seen = vec![false; given.len()];
        let mut place = vec![usize::MAX; given.len()];
        for j in 0..given.len() {
            if seen[j] {
                continue;
            }
            // The last joint of a walk is at the end of the group, a good place to start from.
            let mut trial = seen.clone();
            let far = *walk(j, &mut trial).last().unwrap_or(&j);
            let mut order = walk(far, &mut seen);
            order.reverse();

            let begin = (self.joints.len(), self.shared.len(), self.left.len());
            let mut work = 0;
            for &k in &order {
                let joint = given[k];
                let here = self.joints.len();
                let row = self.left.len();
                place[k] = here;
                let mut left = row;
                for (side, end) in joint.ends.into_iter().enumerate() {
                    for &other in on_body.get(end).into_iter().flatten() {
                        let before = place[other];
                        if before < here && before >= begin.0 {
                            let its = usize::from(given[other].ends[1] == end);
                            self.shared.push([here, before, side, its]);
                            left = left.min(self.starts[before]);
                        }
                    }
                }
                self.joints.push(joint);
                self.starts.push(row);
                self.left.extend((0..joint.rows).map(|_| left));
                work += joint.rows * (row + joint.rows - left).pow(2) / 2;
            }
            if work > MOST_WORK {
                self.joints.truncate(begin.0);
                self.starts.truncate(begin.0);
                self.shared.truncate(begin.1);
                self.left.truncate(begin.2);
                order.iter().for_each(|&k| place[k] = usize::MAX);
                continue;
            }
            for joint in &self.joints[begin.0..] {
                match joint.source {
                    Source::Ball(i) => self.balls[i] = true,
                    Source::Hinge(i) => self.hinges[i] = true,
                }
            }
        }
        self.at.clear();
        let mut size = 0;
        for (i, left) in self.left.iter().enumerate() {
            self.at.push(size);
            size += i + 1 - left;
        }
        self.factor.resize(size, 0.0);
        self.rows.resize(self.left.len(), Row::default());
        self.side.resize(self.left.len(), 0.0);
    }

    /// Undoes [`steady`](Self::steady).
    pub fn release(&mut self, bodies: &mut [SolverBody]) {
        for (i, inv_inertia) in self.steadied.drain(..) {
            bodies[i].inv_inertia = inv_inertia;
        }
    }

    /// Makes light bodies between strong pulls harder to turn, for a substep of length `h`.
    ///
    /// Two pulls `f` at levers of length `r` turn a body back like a spring with stiffness `Σ f r`.
    /// Steps of length `h` can follow the vibration if its inertia is at least `h² Σ f r`.
    pub fn steady(
        &mut self,
        constraints: &RigidConstraints<'_>,
        bodies: &mut [SolverBody],
        h: f32,
    ) {
        if self.joints.is_empty() {
            return;
        }
        self.needs.clear();
        self.needs.resize(bodies.len(), Need::default());
        for joint in &self.joints {
            let (impulse, arms) = match joint.source {
                Source::Ball(i) => {
                    let c = &constraints.balls[i];
                    (c.lambda_accum, [c.r_a, c.r_b])
                }
                Source::Hinge(i) => {
                    let c = &constraints.hinges[i];
                    let [x, y, z, ..] = c.lambda_accum;
                    ([x, y, z], [c.r_a, c.r_b])
                }
            };
            let pull = len(impulse);
            for (end, arm) in joint.ends.into_iter().zip(arms) {
                let need = &mut self.needs[end];
                need.inertia += h * pull * len(arm);
                if pull * len(arm) > len(need.lever) {
                    need.lever = scale(arm, pull);
                }
            }
        }
        for (i, (need, body)) in self.needs.iter().zip(bodies).enumerate() {
            let inv = body.inv_inertia;
            // The inertia is nowhere less than one over the sum of this diagonal.
            if need.inertia * (inv[0] + inv[4] + inv[8]) <= 1.0 || body.inv_mass == 0.0 {
                continue;
            }
            let Some(mut inertia) = inverse(&inv) else {
                continue;
            };
            let lever = rotate(&body.q, need.lever);
            let u = any_perpendicular(scale(lever, 1.0 / len(lever)));
            let w = scale(cross(lever, u), 1.0 / len(lever));
            let along = |p: V3, q: V3| dot(p, mat_vec(&inertia, q));
            let (a, b, c) = (along(u, u), along(u, w), along(w, w));
            let least = 0.5 * (a + c) - (0.5 * (a - c)).hypot(b);
            if need.inertia > least {
                for k in [0, 4, 8] {
                    inertia[k] += need.inertia - least;
                }
                if let Some(inverse) = inverse(&inertia) {
                    self.steadied.push((i, inv));
                    body.inv_inertia = inverse;
                }
            }
        }
    }

    /// Computes the factors for the present poses.
    pub fn prepare(&mut self, constraints: &RigidConstraints<'_>, bodies: &[SolverBody]) {
        if self.joints.is_empty() {
            return;
        }
        for (joint, &start) in self.joints.iter().zip(&self.starts) {
            let [a, b] = joint.ends.map(|i| &bodies[i]);
            let rows = &mut self.rows[start..start + joint.rows];
            fill(rows, joint.source, constraints, a, b);
        }
        self.factor.fill(0.0);
        for (joint, &start) in self.joints.iter().zip(&self.starts) {
            let mass = joint.ends.map(|i| bodies[i].inv_mass);
            for i in start..start + joint.rows {
                for j in start..=i {
                    let (p, q) = (&self.rows[i], &self.rows[j]);
                    let felt = f64::from(dot(p.linear, q.linear) * (mass[0] + mass[1]))
                        + f64::from(dot(p.arms[0], q.turns[0]))
                        + f64::from(dot(p.arms[1], q.turns[1]));
                    self.factor[self.at[i] + j - self.left[i]] += felt;
                }
            }
        }
        for &[later, before, side, its] in &self.shared {
            let mass = bodies[self.joints[later].ends[side]].inv_mass;
            let sign = if side == its { 1.0 } else { -1.0 };
            let (i, j) = (self.starts[later], self.starts[before]);
            for i in i..i + self.joints[later].rows {
                for j in j..j + self.joints[before].rows {
                    let (p, q) = (&self.rows[i], &self.rows[j]);
                    let felt = f64::from(dot(p.linear, q.linear) * mass)
                        + f64::from(dot(p.arms[side], q.turns[its]));
                    self.factor[self.at[i] + j - self.left[i]] += sign * felt;
                }
            }
        }
        self.factorize();
    }

    /// Replaces the matrix by its Cholesky factor, row by row.
    fn factorize(&mut self) {
        for i in 0..self.left.len() {
            let left = self.left[i];
            let (done, rest) = self.factor.split_at_mut(self.at[i]);
            let row = &mut rest[..=i - left];
            for j in left..i {
                let from = self.left[j].max(left);
                let other = &done[self.at[j] + from - self.left[j]..=self.at[j] + j - self.left[j]];
                let (known, last) = other.split_at(j - from);
                let sum: f64 = row[from - left..j - left]
                    .iter()
                    .zip(known)
                    .map(|(x, y)| x * y)
                    .sum();
                row[j - left] = (row[j - left] - sum) / last[0];
            }
            // A little give keeps rows that nearly repeat each other from huge impulses.
            let whole = row[i - left];
            let kept = whole - row[..i - left].iter().map(|x| x * x).sum::<f64>();
            row[i - left] = if kept > REDUNDANT * whole {
                (kept + REDUNDANT * whole).sqrt()
            } else {
                f64::INFINITY
            };
        }
    }

    /// Solves for the right side that is in `side`, and leaves the result there.
    fn substitute(&mut self) {
        let n = self.left.len();
        let row = |i: usize| &self.factor[self.at[i]..=self.at[i] + i - self.left[i]];
        for i in 0..n {
            let (known, last) = row(i).split_at(i - self.left[i]);
            let sum: f64 = known
                .iter()
                .zip(&self.side[self.left[i]..i])
                .map(|(l, x)| l * x)
                .sum();
            self.side[i] = (self.side[i] - sum) / last[0];
        }
        for i in (0..n).rev() {
            let (known, last) = row(i).split_at(i - self.left[i]);
            let x = self.side[i] / last[0];
            self.side[i] = x;
            for (l, y) in known.iter().zip(&mut self.side[self.left[i]..i]) {
                *y -= l * x;
            }
        }
    }

    /// Changes the impulses so that no joint comes apart, and applies them to the speeds.
    pub fn solve(
        &mut self,
        constraints: &mut RigidConstraints<'_>,
        bodies: &mut [SolverBody],
        soft: Softness,
    ) {
        if self.joints.is_empty() {
            return;
        }
        for (joint, &start) in self.joints.iter().zip(&self.starts) {
            let [a, b] = joint.ends.map(|i| &bodies[i]);
            for i in start..start + joint.rows {
                let r = &self.rows[i];
                let speed =
                    dot(r.linear, sub(a.v, b.v)) + dot(r.arms[0], a.w) - dot(r.arms[1], b.w);
                self.side[i] = f64::from(-(speed + soft.bias_rate * r.error));
            }
        }
        self.substitute();
        for (joint, &start) in self.joints.iter().zip(&self.starts) {
            let lambda = impulses(joint.source, constraints);
            let rows = start..start + joint.rows;
            for ((r, x), l) in self.rows[rows.clone()]
                .iter()
                .zip(&self.side[rows])
                .zip(lambda)
            {
                let change = soft.mass_scale * *x as f32 - soft.impulse_scale * *l;
                *l += change;
                let [a, b] = joint.ends;
                let a = &mut bodies[a];
                a.v = mul_add(a.v, r.linear, change * a.inv_mass);
                a.w = mul_add(a.w, r.turns[0], change);
                let b = &mut bodies[b];
                b.v = mul_add(b.v, r.linear, -change * b.inv_mass);
                b.w = mul_add(b.w, r.turns[1], -change);
            }
        }
    }

    /// The bodies of all joints.
    pub fn ends(&self) -> impl Iterator<Item = usize> + '_ {
        self.joints.iter().flat_map(|j| j.ends)
    }

    /// Moves the bodies the shortest way, weighed by their masses, to where the joints hold.
    pub fn project(&mut self, constraints: &RigidConstraints<'_>, bodies: &mut [SolverBody]) {
        if self.joints.is_empty() {
            return;
        }
        self.prepare(constraints, bodies);
        for (side, row) in self.side.iter_mut().zip(&self.rows) {
            *side = f64::from(-row.error);
        }
        self.substitute();
        for (joint, &start) in self.joints.iter().zip(&self.starts) {
            let [a, b] = joint.ends;
            let (mut push, mut twist) = ([0.0; 3], [[0.0; 3]; 2]);
            for i in start..start + joint.rows {
                let (r, x) = (&self.rows[i], self.side[i] as f32);
                push = mul_add(push, r.linear, x);
                twist = [0, 1].map(|k| mul_add(twist[k], r.turns[k], x));
            }
            let a = &mut bodies[a];
            a.x = mul_add(a.x, push, a.inv_mass);
            a.q = turn(&a.q, twist[0]);
            let b = &mut bodies[b];
            b.x = mul_add(b.x, push, -b.inv_mass);
            b.q = turn(&b.q, scale(twist[1], -1.0));
        }
    }

    /// Adds what the last [`project`](Self::project) pushed to the impulses of the joints, for a
    /// substep of length `h`.
    pub fn credit(&self, constraints: &mut RigidConstraints<'_>, h: f32) {
        for (joint, &start) in self.joints.iter().zip(&self.starts) {
            let lambda = impulses(joint.source, constraints);
            for (l, x) in lambda.iter_mut().zip(&self.side[start..start + joint.rows]) {
                *l += *x as f32 / h;
            }
        }
    }
}

fn impulses<'a>(source: Source, constraints: &'a mut RigidConstraints<'_>) -> &'a mut [f32] {
    match source {
        Source::Ball(i) => &mut constraints.balls[i].lambda_accum,
        Source::Hinge(i) => &mut constraints.hinges[i].lambda_accum,
    }
}

/// Evaluates the equations of a joint at the present poses.
fn fill(
    rows: &mut [Row],
    source: Source,
    constraints: &RigidConstraints<'_>,
    a: &SolverBody,
    b: &SolverBody,
) {
    let mut point = |r_a: V3, r_b: V3| {
        let (arm_a, arm_b) = (rotate(&a.q, r_a), rotate(&b.q, r_b));
        let error = sub(add(a.x, arm_a), add(b.x, arm_b));
        for (k, row) in rows.iter_mut().enumerate().take(3) {
            let mut axis = [0.0; 3];
            axis[k] = 1.0;
            (row.linear, row.error) = (axis, error[k]);
            row.arms = [cross(arm_a, axis), cross(arm_b, axis)];
        }
    };
    match source {
        Source::Ball(i) => {
            let c = &constraints.balls[i];
            point(c.r_a, c.r_b);
        }
        Source::Hinge(i) => {
            let c = &constraints.hinges[i];
            if c.disabled {
                rows.fill(Row::default());
                return;
            }
            point(c.r_a, c.r_b);
            let f = c.frame(&a.q, &b.q);
            for (row, axis) in rows[3..].iter_mut().zip([f.swing[0], f.swing[1], f.axis]) {
                *row = Row {
                    arms: [axis; 2],
                    error: dot(f.misalignment, axis),
                    ..Row::default()
                };
            }
            if let (Some(row), Some([angle, _])) = (rows.get_mut(5), c.limits) {
                row.error = wrap_angle(f.angle - angle);
            }
        }
    }
    for row in rows {
        row.turns = [
            mat_vec(&a.inv_inertia, row.arms[0]),
            mat_vec(&b.inv_inertia, row.arms[1]),
        ];
    }
}
