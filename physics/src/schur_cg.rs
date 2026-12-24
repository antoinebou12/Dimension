//! Conjugate gradient solver that treats all ball joints as one linear system.
//!
//! Gauss–Seidel passes an impulse along a chain one joint per sweep, so long chains stretch.
//! Conjugate gradient solves `(J M⁻¹ Jᵀ + ε) λ = b` for the whole chain at once. The matrix is
//! never built: one product spreads the impulses to the bodies (`M⁻¹ Jᵀ λ`) and reads back the
//! speeds at the joints (`J ·`), which costs O(joints).

use crate::body_constraint::PositionalConstraint;
use crate::math_util::{V3, add, cross, len_sq, mat_vec, mul_add, rotate, scale, sub};
use crate::rigid_solver::SolverBody;
use crate::state::PhysicsConfig;

/// Keeps the system solvable when joints are redundant.
const REGULARIZATION: f32 = 1e-9;

struct Row {
    a: usize,
    b: usize,
    arm_a: V3,
    arm_b: V3,
    softness: f32,
}

fn dot_all(a: &[V3], b: &[V3]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| x[0] * y[0] + x[1] * y[1] + x[2] * y[2])
        .sum()
}

/// `(J M⁻¹ Jᵀ + softness) x`. `twist` is scratch memory with one velocity per body.
fn apply(rows: &[Row], bodies: &[SolverBody], x: &[V3], twist: &mut [(V3, V3)], out: &mut [V3]) {
    twist.fill(([0.0; 3], [0.0; 3]));
    for (r, &p) in rows.iter().zip(x) {
        let (v, w) = &mut twist[r.a];
        *v = add(*v, p);
        *w = add(*w, cross(r.arm_a, p));
        let (v, w) = &mut twist[r.b];
        *v = sub(*v, p);
        *w = sub(*w, cross(r.arm_b, p));
    }
    for (t, b) in twist.iter_mut().zip(bodies) {
        *t = (scale(t.0, b.inv_mass), mat_vec(&b.inv_inertia, t.1));
    }
    for ((r, &p), o) in rows.iter().zip(x).zip(out) {
        let (va, wa) = twist[r.a];
        let (vb, wb) = twist[r.b];
        let speed = sub(add(va, cross(wa, r.arm_a)), add(vb, cross(wb, r.arm_b)));
        *o = mul_add(speed, p, r.softness);
    }
}

/// Finds the impulses that stop all ball joints from separating, and applies them.
///
/// `gamma` is the share of the current position error to remove within the substep `h`.
pub(crate) fn solve_ball_joints(
    joints: &mut [PositionalConstraint],
    bodies: &mut [SolverBody],
    config: &PhysicsConfig,
    h: f32,
    gamma: f32,
) {
    if joints.is_empty() {
        return;
    }
    let rows: Vec<Row> = joints
        .iter()
        .map(|c| Row {
            a: c.body_a,
            b: c.body_b,
            arm_a: rotate(&bodies[c.body_a].q, c.r_a),
            arm_b: rotate(&bodies[c.body_b].q, c.r_b),
            softness: REGULARIZATION + c.compliance / (h * h),
        })
        .collect();

    let mut residual: Vec<V3> = rows
        .iter()
        .zip(joints.iter())
        .map(|(r, c)| {
            let (a, b) = (&bodies[r.a], &bodies[r.b]);
            let error = sub(add(a.x, r.arm_a), add(b.x, r.arm_b));
            let speed = sub(a.velocity_at(r.arm_a), b.velocity_at(r.arm_b));
            let share = if c.compliance > 0.0 { 1.0 } else { gamma };
            let rhs = mul_add(speed, error, share / h);
            scale(mul_add(rhs, c.lambda_accum, c.compliance / (h * h)), -1.0)
        })
        .collect();

    let mut lambda = vec![[0.0; 3]; rows.len()];
    let mut direction = residual.clone();
    let mut image = lambda.clone();
    let mut twist = vec![([0.0; 3], [0.0; 3]); bodies.len()];
    let mut error = dot_all(&residual, &residual);
    for _ in 0..config.cg_max_iter {
        if error <= config.cg_tolerance {
            break;
        }
        apply(&rows, bodies, &direction, &mut twist, &mut image);
        let curvature = dot_all(&direction, &image);
        if curvature <= f32::MIN_POSITIVE {
            break;
        }
        let step = error / curvature;
        for i in 0..rows.len() {
            lambda[i] = mul_add(lambda[i], direction[i], step);
            residual[i] = mul_add(residual[i], image[i], -step);
        }
        let next = residual.iter().map(|r| len_sq(*r)).sum::<f32>();
        for (d, r) in direction.iter_mut().zip(&residual) {
            *d = mul_add(*r, *d, next / error);
        }
        error = next;
    }

    for ((r, c), p) in rows.iter().zip(joints).zip(lambda) {
        c.lambda_accum = add(c.lambda_accum, p);
        bodies[r.a].push(p, r.arm_a, 1.0);
        bodies[r.b].push(p, r.arm_b, -1.0);
    }
}
