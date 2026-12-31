//! In which directions a hand is quick, in which it is strong, and where it gets stuck.
//!
//! If the joints move with speeds whose squares add up to 1, the speeds of the hand fill an
//! ellipsoid. It is long where small turns move the hand far. For forces, the same directions count,
//! but the lengths turn around: where the hand is quick, it is weak. In some poses, the ellipsoid
//! becomes flat. Then no motion of the joints moves the hand in that direction. Close to such a
//! *singular* pose, the joints have to move very fast, and [damping](joint_speeds) trades a small
//! error of the hand for calm joints.
//!
//! Sources: T. Yoshikawa, "Manipulability of Robotic Mechanisms", 1985; Y. Nakamura and H.
//! Hanafusa, "Inverse Kinematic Solutions with Singularity Robustness for Robot Manipulator
//! Control", 1986; C. Wampler, "Manipulator Inverse Kinematic Solutions Based on Vector Formulations
//! and Damped Least-Squares Methods", 1986.

use super::chain::Chain;
use super::pose::{Matrix, Pose, add, scaled};
use crate::linear::solve_in_place;

/// The three main directions of a hand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipsoid {
    /// Directions of length 1, at right angles to each other.
    pub axes: [[f64; 3]; 3],
    /// Half the length of the ellipsoid along each of them, from the longest to the shortest.
    pub sizes: [f64; 3],
}

impl Ellipsoid {
    /// The speeds of the hand, in m/s for each rad/s of the joints. `columns` are the speeds of the
    /// hand while a single joint moves.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::manipulability::Ellipsoid;
    ///
    /// let speeds = Ellipsoid::of_speeds(&[[0.0, 0.5, 0.0], [2.0, 0.0, 0.0]]);
    /// assert_eq!(speeds.sizes, [2.0, 0.5, 0.0]);
    /// ```
    #[must_use]
    pub fn of_speeds(columns: &[[f64; 3]]) -> Self {
        let (squares, axes) = main_axes(&squared(columns, 0.0));
        Self {
            axes,
            sizes: squares.map(|size| size.max(0.0).sqrt()),
        }
    }

    /// The forces of the hand, in N for each N·m of the joints. The axes stay, and the sizes are 1
    /// divided by those of the speeds. A flat direction can hold any force.
    #[must_use]
    pub fn of_forces(&self) -> Self {
        Self {
            axes: self.axes,
            sizes: self.sizes.map(f64::recip),
        }
    }

    /// Yoshikawa's measure: the volume of the ellipsoid without the factor 4π/3. It is 0 in a
    /// singular pose.
    #[must_use]
    pub fn measure(&self) -> f64 {
        self.sizes.iter().product()
    }
}

/// J Jᵀ with `extra` added to its diagonal.
fn squared(columns: &[[f64; 3]], extra: f64) -> Matrix {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let sum: f64 = columns.iter().map(|c| c[i] * c[j]).sum();
            sum + if i == j { extra } else { 0.0 }
        })
    })
}

/// Eigenvalues of a symmetric matrix from the largest to the smallest, and their directions.
///
/// Jacobi's method: turn the frame so that one number beside the diagonal becomes 0, and repeat.
#[must_use]
pub fn main_axes(matrix: &Matrix) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut m = *matrix;
    let mut axes = Pose::IDENTITY.turn;
    for round in 0..30 {
        let (p, q) = [(0, 1), (0, 2), (1, 2)][round % 3];
        if m[p][q].abs() < 1e-300 {
            continue;
        }
        let angle = 0.5 * (2.0 * m[p][q]).atan2(m[p][p] - m[q][q]);
        let (sin, cos) = angle.sin_cos();
        let mix = |a: f64, b: f64| (cos * a + sin * b, cos * b - sin * a);
        for row in &mut m {
            (row[p], row[q]) = mix(row[p], row[q]);
        }
        for column in 0..3 {
            (m[p][column], m[q][column]) = mix(m[p][column], m[q][column]);
            (axes[p][column], axes[q][column]) = mix(axes[p][column], axes[q][column]);
        }
    }
    let mut order = [0, 1, 2];
    order.sort_by(|a, b| m[*b][*b].total_cmp(&m[*a][*a]));
    (order.map(|i| m[i][i]), order.map(|i| axes[i]))
}

/// Speeds of the joints that move the hand with `speed`, by damped least squares.
///
/// This is `Jᵀ (J Jᵀ + λ² I)⁻¹ v`. It is the smallest sum of the squared error of the hand and λ²
/// times the squared speeds of the joints. Along an axis of the ellipsoid with size σ, the joints
/// need the speed 1 / σ without damping, and σ / (σ² + λ²) with damping, which is never more than
/// 1 / (2 λ).
///
/// Returns `None` in a singular pose without damping, where no speed is large enough.
#[must_use]
pub fn joint_speeds(columns: &[[f64; 3]], speed: [f64; 3], damping: f64) -> Option<Vec<f64>> {
    let mut matrix = squared(columns, damping * damping).concat();
    let mut force = speed;
    solve_in_place(&mut matrix, &mut force).ok()?;
    let along = |c: &[f64; 3]| c[0] * force[0] + c[1] * force[1] + c[2] * force[2];
    Some(columns.iter().map(along).collect())
}

/// The speed of the hand while a single joint moves, for each joint.
fn shifts(chain: &Chain, positions: &[f64]) -> Vec<[f64; 3]> {
    let columns = chain.jacobian(positions);
    columns.iter().map(|c| [c[0], c[1], c[2]]).collect()
}

/// Walks with the hand to a point, in at most `rounds` damped steps. If the point is out of reach, the
/// arm ends as close to it as it can. A step that would lead away from the point is not taken, and the
/// next one is damped more. Without that, a stretched arm would swing back and forth.
#[must_use]
pub fn reach(chain: &Chain, positions: &[f64], to: [f64; 3], rounds: usize) -> Vec<f64> {
    /// The largest turn of a joint in one round, in radians.
    const MOST: f64 = 0.2;
    /// The least damping, and the one where nothing moves any more.
    const DAMPING: [f64; 2] = [0.01, 1e3];
    let miss = |at: &[f64]| add(to, scaled(chain.hand(at).place, -1.0));
    let size = |miss: [f64; 3]| miss.iter().map(|m| m * m).sum::<f64>();
    let mut positions = positions.to_vec();
    let mut left = miss(&positions);
    let mut damping = DAMPING[0];
    for _ in 0..rounds {
        let Some(step) = joint_speeds(&shifts(chain, &positions), left, damping) else {
            break;
        };
        let largest = step.iter().fold(MOST, |m, s| m.max(s.abs()));
        let next: Vec<f64> = positions
            .iter()
            .zip(step)
            .map(|(position, step)| position + step * MOST / largest)
            .collect();
        let then = miss(&next);
        if size(then) < size(left) {
            (positions, left) = (next, then);
            damping = (0.5 * damping).max(DAMPING[0]);
        } else if damping < DAMPING[1] {
            damping *= 3.0;
        } else {
            break;
        }
    }
    positions
}

/// How strongly a drive damps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Damping {
    /// Always the same, also 0.
    Constant(f64),
    /// None while the shortest axis of the ellipsoid is longer than `near`. Below that, it grows up
    /// to `most` at the singular pose.
    Near {
        /// Length of the axis in m/s for each rad/s.
        near: f64,
        /// The damping where the axis has no length.
        most: f64,
    },
}

impl Damping {
    /// The damping for the length of the shortest axis.
    #[must_use]
    pub fn at(self, shortest: f64) -> f64 {
        match self {
            Self::Constant(damping) => damping,
            Self::Near { near, most } => most * (1.0 - (shortest / near).powi(2)).max(0.0).sqrt(),
        }
    }
}

/// One moment of a [`drive`].
#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    /// Positions of the joints.
    pub positions: Vec<f64>,
    /// Speeds of the joints that the hand needs now, in rad/s.
    pub speeds: Vec<f64>,
    /// Distance between the hand and its place on the line, in meters.
    pub error: f64,
    /// Length of the shortest axis of the ellipsoid.
    pub shortest: f64,
}

/// Moves the hand along a straight line, in `steps` steps of `dt` seconds.
///
/// The arm starts at `positions`, which should have the hand at `from`. Every step asks for the speed
/// of the line plus a correction of the error, and turns the joints with the speeds that
/// [`joint_speeds`] finds. No joint gets more than `limit` rad/s: if one needs more, all get slower.
#[must_use]
pub fn drive(
    chain: &Chain,
    positions: &[f64],
    [from, to]: [[f64; 3]; 2],
    (steps, dt): (usize, f64),
    damping: Damping,
    limit: f64,
) -> Vec<Moment> {
    /// Share of the error that goes away in a second, if nothing stands against it.
    const PULL: f64 = 5.0;
    let mut positions = positions.to_vec();
    let way = add(to, scaled(from, -1.0));
    let speed = scaled(way, 1.0 / (steps as f64 * dt));
    let mut moments = Vec::with_capacity(steps + 1);
    for step in 0..=steps {
        let wanted = add(from, scaled(way, step as f64 / steps as f64));
        let hand = chain.hand(&positions).place;
        let miss = add(wanted, scaled(hand, -1.0));
        let columns = shifts(chain, &positions);
        let shortest = Ellipsoid::of_speeds(&columns).sizes[2];
        let asked = add(speed, scaled(miss, PULL));
        let mut speeds = joint_speeds(&columns, asked, damping.at(shortest))
            .unwrap_or_else(|| vec![0.0; columns.len()]);
        let fastest = speeds.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        if fastest > limit {
            for speed in &mut speeds {
                *speed *= limit / fastest;
            }
        }
        moments.push(Moment {
            positions: positions.clone(),
            speeds: speeds.clone(),
            error: miss.iter().map(|x| x * x).sum::<f64>().sqrt(),
            shortest,
        });
        for (position, speed) in positions.iter_mut().zip(&speeds) {
            *position += speed * dt;
        }
    }
    moments
}
