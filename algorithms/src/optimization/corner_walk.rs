//! The simplex method as a walk from corner to corner, to see it next to
//! [`interior_point`](super::interior_point).
//!
//! If the region has only straight walls and the cost grows evenly, one of the corners is a best
//! place. At a corner with `n` unknowns, `n` walls meet. The method asks which of these walls it
//! should leave: the cost is a sum of the directions of the walls, each with a price, and a wall
//! with a negative price holds the walk back. It leaves the wall with the lowest price, and slides
//! along the edge to the next corner. If all prices are positive, no neighbor is better, and then no
//! other place is.
//!
//! This version solves small systems of equations anew at each corner, which costs O(n³). It is made
//! for few unknowns and a picture. For real programs, the crate `mathlib` has a version with a
//! table.
//!
//! Source: J. Nocedal and S. Wright, "Numerical Optimization", 2nd edition, 2006, chapter 13.

use super::interior_point::{Program, Wall};
use crate::linear::solve_in_place;

/// Why there is no walk along the corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoWalk {
    /// The start is not a corner where `n` walls meet, or it is outside of the region.
    NoCorner,
    /// A wall is round, so there are not enough corners.
    Round,
    /// The region has no end, and the cost gets lower forever.
    Endless,
    /// The walk takes too long, for example because it goes in a circle where many walls meet.
    TooLong,
}

impl std::fmt::Display for NoWalk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoCorner => "the start is not a corner of the region",
            Self::Round => "a region with round walls has places on its edge that are no corners",
            Self::Endless => "the cost gets lower forever",
            Self::TooLong => "the walk does not end",
        })
    }
}

impl std::error::Error for NoWalk {}

/// Corners from the start to the best one, both included.
///
/// `start` holds the numbers of the walls that meet at the first corner.
///
/// # Errors
/// See [`NoWalk`].
///
/// # Examples
/// ```
/// use algorithms::optimization::corner_walk::corner_walk;
/// use algorithms::optimization::interior_point::{Program, Wall};
///
/// // A triangle with the corners (0, 0), (2, 0) and (0, 1). A large x is cheap.
/// let walls = [([-1.0, 0.0], 0.0), ([0.0, -1.0], 0.0), ([1.0, 2.0], 2.0)];
/// let walls = walls.map(|(out, limit)| Wall::Straight { out, limit });
/// let program = Program { cost: [-1.0, -1.0], walls: walls.to_vec() };
/// assert_eq!(corner_walk(&program, [0, 1]), Ok(vec![[0.0, 0.0], [2.0, 0.0]]));
/// ```
pub fn corner_walk<const N: usize>(
    program: &Program<N>,
    start: [usize; N],
) -> Result<Vec<[f64; N]>, NoWalk> {
    let straight = |wall: &Wall<N>| match *wall {
        Wall::Straight { out, limit } => Ok((out, limit)),
        Wall::Round { .. } => Err(NoWalk::Round),
    };
    let walls: Vec<([f64; N], f64)> = program
        .walls
        .iter()
        .map(straight)
        .collect::<Result<_, _>>()?;
    let mut touching = start;
    let mut corners = Vec::new();
    // Each corner has N walls, so a walk that visits more places than this goes in a circle.
    for _ in 0..=walls.len() * N * 10 {
        let corner = meet(&walls, touching).ok_or(NoWalk::NoCorner)?;
        if corners.is_empty()
            && walls
                .iter()
                .any(|(out, limit)| dot(out, &corner) > limit + 1e-9)
        {
            return Err(NoWalk::NoCorner);
        }
        if corners.last() != Some(&corner) {
            corners.push(corner);
        }
        let prices = prices(&walls, touching, program.cost).ok_or(NoWalk::NoCorner)?;
        let (leave, price) = (0..N)
            .map(|i| (i, prices[i]))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .ok_or(NoWalk::NoCorner)?;
        if price >= -1e-12 {
            return Ok(corners);
        }
        let edge = edge(&walls, touching, leave).ok_or(NoWalk::NoCorner)?;
        let next = next_wall(&walls, touching, &corner, &edge).ok_or(NoWalk::Endless)?;
        touching[leave] = next;
    }
    Err(NoWalk::TooLong)
}

fn dot<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Solves for N unknowns with the directions of the touching walls as rows, or as columns.
fn solve<const N: usize>(
    walls: &[([f64; N], f64)],
    touching: [usize; N],
    columns: bool,
    mut right: [f64; N],
) -> Option<[f64; N]> {
    let mut matrix = [[0.0; N]; N];
    for (i, wall) in touching.into_iter().enumerate() {
        let (out, _) = walls.get(wall)?;
        for (j, v) in out.iter().enumerate() {
            let entry = if columns {
                &mut matrix[j][i]
            } else {
                &mut matrix[i][j]
            };
            *entry = *v;
        }
    }
    solve_in_place(matrix.as_flattened_mut(), &mut right).ok()?;
    Some(right)
}

/// The place where walls meet.
fn meet<const N: usize>(walls: &[([f64; N], f64)], touching: [usize; N]) -> Option<[f64; N]> {
    let mut limits = [0.0; N];
    for (limit, wall) in limits.iter_mut().zip(touching) {
        *limit = walls.get(wall)?.1;
    }
    solve(walls, touching, false, limits)
}

/// How hard each wall has to push so that the cost pulls nowhere: `Σ price · out = −cost`.
fn prices<const N: usize>(
    walls: &[([f64; N], f64)],
    touching: [usize; N],
    cost: [f64; N],
) -> Option<[f64; N]> {
    solve(walls, touching, true, cost.map(|c| -c))
}

/// The direction that leaves one wall and slides along all others.
fn edge<const N: usize>(
    walls: &[([f64; N], f64)],
    touching: [usize; N],
    leave: usize,
) -> Option<[f64; N]> {
    let away = std::array::from_fn(|i| if i == leave { -1.0 } else { 0.0 });
    solve(walls, touching, false, away)
}

/// The first wall in the way.
fn next_wall<const N: usize>(
    walls: &[([f64; N], f64)],
    touching: [usize; N],
    corner: &[f64; N],
    edge: &[f64; N],
) -> Option<usize> {
    let others = walls
        .iter()
        .enumerate()
        .filter(|(i, _)| !touching.contains(i));
    let in_the_way = others.filter_map(|(i, (out, limit))| {
        let closer = dot(out, edge);
        (closer > 1e-12).then(|| (i, (limit - dot(out, corner)).max(0.0) / closer))
    });
    in_the_way
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}
