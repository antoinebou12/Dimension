//! A few parts to slice, and the two ways to build them: from blocks, and by turning a line.

use super::Mesh;
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Corners around the round parts.
const AROUND: usize = 36;

/// Parts to try. They stand on z = 0 and are about 30 mm high. Most of them are hard to print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// A round pot with a thick rim, open at the top.
    Pot,
    /// A bridge on two legs, with a block that hangs from its middle. One leg is hollow.
    Arch,
    /// An L with a square hole in the upright plate.
    Bracket,
    /// A figure from a game of chess.
    Pawn,
    /// A ball that is empty inside, without any opening.
    HollowBall,
    /// A ball that was pushed into a block. Their surfaces go through each other.
    Overlap,
}

impl Part {
    /// All parts with their names.
    pub const ALL: [(&'static str, Self); 6] = [
        ("pot", Self::Pot),
        ("arch", Self::Arch),
        ("bracket", Self::Bracket),
        ("pawn", Self::Pawn),
        ("hollow-ball", Self::HollowBall),
        ("overlap", Self::Overlap),
    ];

    /// Finds a part by its name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let found = Self::ALL.iter().find(|(known, _)| *known == name)?;
        Some(found.1)
    }

    /// The surface of the part.
    #[must_use]
    pub fn mesh(self) -> Mesh {
        match self {
            Self::Pot => pot(),
            Self::Arch => arch(),
            Self::Bracket => bracket(),
            Self::Pawn => pawn(),
            Self::HollowBall => {
                let mut ball = Mesh::ball(15.0, 15.0);
                // The surface of the hole looks inward, so its line runs the other way.
                let mut inside = half_circle(10.0, 15.0);
                inside.reverse();
                ball.append(&Mesh::revolve(&inside, AROUND));
                ball
            }
            Self::Overlap => {
                let mut both = Mesh::blocks(&[-15.0, 5.0], &[-9.0, 9.0], &[0.0, 16.0], |_| true);
                let mut ball = Mesh::ball(9.0, 16.0);
                ball.points.iter_mut().for_each(|p| p[0] += 6.0);
                both.append(&ball);
                both
            }
        }
    }
}

fn arch() -> Mesh {
    let xs = [-20.0, -17.0, -12.0, -9.0, -4.0, 4.0, 9.0, 20.0];
    let ys = [-8.0, -5.0, -4.0, 4.0, 5.0, 8.0];
    let zs = [0.0, 16.0, 19.0, 23.0, 30.0];
    Mesh::blocks(&xs, &ys, &zs, |[x, y, z]| {
        let inside_leg = x == 1 && (1..4).contains(&y) && z < 2;
        let hanging = x == 4 && y == 2 && z > 0;
        z == 3 || (x < 3 && !inside_leg) || x == 6 || hanging
    })
}

fn bracket() -> Mesh {
    let xs = [-15.0, -8.0, 15.0];
    let ys = [-11.0, -4.0, 4.0, 11.0];
    let zs = [0.0, 7.0, 14.0, 22.0, 30.0];
    Mesh::blocks(&xs, &ys, &zs, |[x, y, z]| {
        let hole = [y, z] == [1, 2];
        z == 0 || (x == 0 && !hole)
    })
}

fn pot() -> Mesh {
    let profile = [
        [0.0, 0.0],
        [9.0, 0.0],
        [12.5, 19.0],
        [17.0, 19.0],
        [17.0, 28.0],
        [12.0, 28.0],
        [6.5, 4.0],
        [0.0, 4.0],
    ];
    Mesh::revolve(&profile, AROUND)
}

fn pawn() -> Mesh {
    let mut profile = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [8.0, 5.0], [7.0, 5.5]];
    // A curve from the foot up to the collar.
    profile.extend((1..=8).map(|i| {
        let t = f64::from(i) / 8.0;
        [3.2 + 3.8 * (1.0 - t).powi(2), 5.5 + 12.0 * t]
    }));
    profile.extend([[6.2, 18.5], [6.2, 19.5], [3.8, 20.5]]);
    // The head is a ball that starts at the neck.
    let neck = -0.8;
    profile.extend((0..14).map(|i| {
        let angle = neck + (FRAC_PI_2 - neck) * f64::from(i) / 14.0;
        [5.5 * angle.cos(), 24.5 + 5.5 * angle.sin()]
    }));
    profile.push([0.0, 30.0]);
    Mesh::revolve(&profile, AROUND)
}

/// Half a circle from its lowest point to the highest, both on the z axis.
fn half_circle(radius: f64, z: f64) -> Vec<[f64; 2]> {
    let steps = AROUND / 2;
    let mut line: Vec<_> = (0..=steps)
        .map(|i| PI * (i as f64 / steps as f64 - 0.5))
        .map(|angle| [radius * angle.cos(), z + radius * angle.sin()])
        .collect();
    line[0][0] = 0.0;
    line[steps][0] = 0.0;
    line
}

impl Mesh {
    /// A part of blocks. The lists hold where space is divided along x, y and z, and `solid` says
    /// which of the blocks in between are there. Only the sides between a block and air get
    /// triangles, so the surface is closed.
    #[must_use]
    pub fn blocks(xs: &[f64], ys: &[f64], zs: &[f64], solid: impl Fn([usize; 3]) -> bool) -> Self {
        let planes = [xs, ys, zs];
        let size = planes.map(|list| list.len().saturating_sub(1));
        let filled = |cell: [usize; 3]| (0..3).all(|k| cell[k] < size[k]) && solid(cell);
        let mut mesh = Self::default();
        let mut numbers = HashMap::new();
        for cell in cells(size).filter(|&cell| filled(cell)) {
            for (axis, up) in [0, 1, 2].into_iter().flat_map(|k| [(k, false), (k, true)]) {
                let mut neighbor = cell;
                // Below zero, the number wraps around and gets too large, so nothing is there.
                neighbor[axis] = cell[axis].wrapping_add(if up { 1 } else { usize::MAX });
                if filled(neighbor) {
                    continue;
                }
                let corners = side(cell, axis, up).map(|corner| {
                    *numbers.entry(corner).or_insert_with(|| {
                        mesh.points.push([0, 1, 2].map(|k| planes[k][corner[k]]));
                        mesh.points.len() - 1
                    })
                });
                let [a, b, c, d] = corners;
                mesh.triangles.extend([[a, b, c], [a, c, d]]);
            }
        }
        mesh
    }

    /// A round part. `profile` holds distances from the z axis and heights, with the part on the
    /// left of the line. The line runs from the axis to the axis, or it is a closed loop.
    #[must_use]
    pub fn revolve(profile: &[[f64; 2]], around: usize) -> Self {
        let mut mesh = Self::default();
        let mut rings = Vec::with_capacity(profile.len());
        for &[r, z] in profile {
            // A place on the axis needs only one point.
            let count = if r == 0.0 { 1 } else { around };
            let first = mesh.points.len();
            mesh.points.extend((0..count).map(|i| {
                let (sin, cos) = (TAU * i as f64 / around as f64).sin_cos();
                [r * cos, r * sin, z]
            }));
            rings.push(move |i: usize| first + i % count);
        }
        for (k, low) in rings.iter().enumerate() {
            let high = &rings[(k + 1) % rings.len()];
            for i in 0..around {
                let j = i + 1;
                for [a, b, c] in [[low(i), low(j), high(j)], [low(i), high(j), high(i)]] {
                    if a != b && b != c && c != a {
                        mesh.triangles.push([a, b, c]);
                    }
                }
            }
        }
        mesh
    }

    /// A ball around a place on the z axis.
    #[must_use]
    pub fn ball(radius: f64, z: f64) -> Self {
        Self::revolve(&half_circle(radius, z), AROUND)
    }

    /// Adds the triangles of another mesh. Both surfaces stay as they are, even if they overlap.
    pub fn append(&mut self, other: &Self) {
        let first = self.points.len();
        self.points.extend(&other.points);
        let moved = other.triangles.iter().map(|t| t.map(|i| first + i));
        self.triangles.extend(moved);
    }
}

/// The four corners of one side of a block, counterclockwise when you look at it from outside.
fn side(cell: [usize; 3], axis: usize, up: bool) -> [[usize; 3]; 4] {
    let round = if up {
        [[0, 0], [1, 0], [1, 1], [0, 1]]
    } else {
        [[0, 0], [0, 1], [1, 1], [1, 0]]
    };
    round.map(|[i, j]| {
        let mut corner = cell;
        corner[axis] += usize::from(up);
        corner[(axis + 1) % 3] += i;
        corner[(axis + 2) % 3] += j;
        corner
    })
}

/// All combinations of three numbers below `size`.
fn cells([x, y, z]: [usize; 3]) -> impl Iterator<Item = [usize; 3]> {
    (0..x * y * z).map(move |i| [i % x, i / x % y, i / (x * y)])
}
