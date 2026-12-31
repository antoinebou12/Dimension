//! Why glass cracks like a star, wood along its grain, and a brick wall in steps.
//!
//! A flat sheet is a net of points with springs between them. For the load at the edge, the program
//! finds the place of all points where the springs are in balance, with conjugate gradients. Then the
//! spring that is closest to its limit breaks, the others take over its force, and so on. The rules are
//! the same for all materials. Only the limits differ: they are the same everywhere in glass, small
//! across the grain of wood, and small in the mortar between bricks.
//!
//! Left out: how fast a crack runs, and the friction between its sides.
//!
//! Source: H. J. Herrmann, A. Hansen and S. Roux, *Fracture of disordered, elastic lattices in two
//! dimensions*, 1989.

use std::f64::consts::PI;

/// A spring between two points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// The two points.
    pub ends: [usize; 2],
    /// Where a crack runs if it breaks: a line between the triangles on both sides.
    pub crack: [[f64; 2]; 2],
    /// Force for each meter by which it gets longer.
    pub stiff: f64,
    /// Force at which it breaks.
    pub strong: f64,
    /// Whether it goes through mortar.
    pub joint: bool,
    /// Whether it broke.
    pub broken: bool,
    way: [f64; 2],
}

/// A sheet of glass, wood or bricks. Its points have a distance of 1.
///
/// ```
/// use algorithms::mechanics::fracture::patterns::Sheet;
///
/// let mut wood = Sheet::wood(24, 18, 0.0, 1);
/// while wood.advance().is_some() {}
/// assert!(wood.springs().iter().any(|spring| spring.broken));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    points: Vec<[f64; 2]>,
    springs: Vec<Spring>,
    /// The shift of the points that the load moves.
    held: Vec<Option<[f64; 2]>>,
    shifts: Vec<[f64; 2]>,
    size: [f64; 2],
    highest: f64,
    cracks: usize,
}

/// A brick in units of the points: its length and height.
pub const BRICK: [f64; 2] = [8.0, 4.0];
const ROW: f64 = 0.866_025_403_784_438_6;

fn random(seed: &mut u64) -> f64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 33) as f64 / (1_u64 << 31) as f64
}

/// The brick at a place. Every second row is shifted by half of a brick.
fn brick([x, y]: [f64; 2]) -> [i64; 2] {
    let row = (y / BRICK[1]).floor();
    let shift = 0.5 * row.rem_euclid(2.0);
    [(x / BRICK[0] + shift).floor() as i64, row as i64]
}

impl Sheet {
    /// A net of triangles. `limits` gives the stiffness, the strength and whether it is a joint for a
    /// spring between two places.
    fn net(
        columns: usize,
        rows: usize,
        seed: u64,
        spread: f64,
        limits: impl Fn([f64; 2], [f64; 2]) -> (f64, f64, bool),
    ) -> Self {
        assert!(columns > 3 && rows > 3, "the sheet is too small");
        let mut seed = seed.wrapping_add(17);
        for _ in 0..4 {
            random(&mut seed);
        }
        let mut points = Vec::with_capacity(columns * rows);
        for j in 0..rows {
            for i in 0..columns {
                let inside = i > 0 && j > 0 && i + 1 < columns && j + 1 < rows;
                let mut near = || {
                    let noise = 0.36 * (random(&mut seed) - 0.5);
                    if inside { noise } else { 0.0 }
                };
                let x = i as f64 + 0.5 * (j % 2) as f64 + near();
                points.push([x, ROW * j as f64 + near()]);
            }
        }
        // The triangles, and for each spring those beside it.
        let at = |i: usize, j: usize| j * columns + i;
        let mut sides: std::collections::BTreeMap<[usize; 2], Vec<[f64; 2]>> = Default::default();
        for j in 0..rows - 1 {
            for i in 0..columns - 1 {
                let (a, b) = (at(i, j), at(i + 1, j));
                let (c, d) = (at(i, j + 1), at(i + 1, j + 1));
                let both = if j % 2 == 0 {
                    [[a, b, c], [b, d, c]]
                } else {
                    [[a, d, c], [a, b, d]]
                };
                for corners in both {
                    let middle =
                        [0, 1].map(|k| corners.iter().map(|&p| points[p][k]).sum::<f64>() / 3.0);
                    for k in 0..3 {
                        let (p, q) = (corners[k], corners[(k + 1) % 3]);
                        sides.entry([p.min(q), p.max(q)]).or_default().push(middle);
                    }
                }
            }
        }
        let springs = sides
            .into_iter()
            .map(|(ends, beside)| {
                let [p, q] = ends.map(|end| points[end]);
                let long = (q[0] - p[0]).hypot(q[1] - p[1]);
                let middle = [0.5 * (p[0] + q[0]), 0.5 * (p[1] + q[1])];
                let (stiff, strong, joint) = limits(p, q);
                Spring {
                    ends,
                    crack: [beside[0], beside.get(1).copied().unwrap_or(middle)],
                    stiff: stiff / long,
                    strong: strong * (1.0 + spread * (random(&mut seed) - 0.5)),
                    joint,
                    broken: false,
                    way: [(q[0] - p[0]) / long, (q[1] - p[1]) / long],
                }
            })
            .collect();
        let count = points.len();
        Self {
            size: [columns as f64 - 0.5, ROW * (rows - 1) as f64],
            points,
            springs,
            held: vec![None; count],
            shifts: vec![[0.0; 2]; count],
            highest: 0.0,
            cracks: 0,
        }
    }

    fn hold(&mut self, shift: impl Fn([f64; 2]) -> Option<[f64; 2]>) {
        for (held, point) in self.held.iter_mut().zip(&self.points) {
            *held = shift(*point);
        }
    }

    /// A pane of glass. Something small was hit into its middle, and pushes the glass away on all sides.
    #[must_use]
    pub fn glass(columns: usize, rows: usize, seed: u64) -> Self {
        let mut sheet = Self::net(columns, rows, seed, 0.25, |_, _| (1.0, 1.0, false));
        let middle = sheet.size.map(|s| 0.5 * s);
        sheet.hold(|[x, y]| {
            let away = [x - middle[0], y - middle[1]];
            let far = away[0].hypot(away[1]);
            (far < 1.6).then(|| away.map(|a| a / far.max(0.5)))
        });
        sheet
    }

    /// A board that is pulled up and down. `grain` is the angle between its fibers and the pull in radians.
    #[must_use]
    pub fn wood(columns: usize, rows: usize, grain: f64, seed: u64) -> Self {
        let fiber = [grain.sin(), grain.cos()];
        let mut sheet = Self::net(columns, rows, seed, 0.5, |p, q| {
            let way = [q[0] - p[0], q[1] - p[1]];
            let along =
                (way[0] * fiber[0] + way[1] * fiber[1]).powi(2) / (way[0].powi(2) + way[1].powi(2));
            // Real wood is 10 to 30 times stronger along its grain than across it.
            let share = along * along;
            (0.12 + 0.88 * share, 0.05 + 0.95 * share, false)
        });
        sheet.pull();
        sheet
    }

    /// A wall of bricks, whose ground sinks on the right side. `mortar` is the strength of the joints,
    /// compared with the bricks.
    #[must_use]
    pub fn bricks(columns: usize, rows: usize, mortar: f64, seed: u64) -> Self {
        let mut sheet = Self::net(columns, rows, seed, 0.3, |p, q| {
            if brick(p) == brick(q) {
                (1.0, 1.0, false)
            } else {
                (0.7, mortar, true)
            }
        });
        let [wide, _] = sheet.size;
        sheet.hold(|[x, y]| {
            // The ground takes whole bricks with it.
            let middle = (brick([x, 0.0])[0] as f64 + 0.5) * BRICK[0];
            (y < 0.1).then_some([0.0, if middle > 0.5 * wide { -1.0 } else { 0.0 }])
        });
        sheet
    }

    fn pull(&mut self) {
        let high = self.size[1];
        self.hold(|[_, y]| match y {
            y if y < 0.1 => Some([0.0, -0.5]),
            y if y > high - 0.1 => Some([0.0, 0.5]),
            _ => None,
        });
    }

    /// The points without a load.
    #[must_use]
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    /// How far each point moves, for a load of 1.
    #[must_use]
    pub fn shifts(&self) -> &[[f64; 2]] {
        &self.shifts
    }

    /// All springs.
    #[must_use]
    pub fn springs(&self) -> &[Spring] {
        &self.springs
    }

    /// Width and height.
    #[must_use]
    pub const fn size(&self) -> [f64; 2] {
        self.size
    }

    fn pull_of(spring: &Spring, shifts: &[[f64; 2]]) -> f64 {
        let [p, q] = spring.ends.map(|end| shifts[end]);
        spring.stiff * ((q[0] - p[0]) * spring.way[0] + (q[1] - p[1]) * spring.way[1])
    }

    /// The force of all springs on each point.
    fn forces(&self, shifts: &[[f64; 2]], out: &mut [[f64; 2]]) {
        out.fill([0.0; 2]);
        for spring in self.springs.iter().filter(|spring| !spring.broken) {
            let pull = Self::pull_of(spring, shifts);
            let [p, q] = spring.ends;
            for k in 0..2 {
                out[p][k] += pull * spring.way[k];
                out[q][k] -= pull * spring.way[k];
            }
        }
    }

    /// Finds the shifts where all springs are in balance, from the last ones.
    fn balance(&mut self) {
        // Pieces that hang loose stay where they are.
        const LOOSE: f64 = 1e-6;
        let count = self.points.len();
        let mut weight = vec![LOOSE; count];
        for spring in self.springs.iter().filter(|spring| !spring.broken) {
            for end in spring.ends {
                weight[end] += spring.stiff;
            }
        }
        for (shift, held) in self.shifts.iter_mut().zip(&self.held) {
            *shift = held.unwrap_or(*shift);
        }
        let mut rest = vec![[0.0; 2]; count];
        self.forces(&self.shifts, &mut rest);
        let mut scale = 0.0;
        for (i, rest) in rest.iter_mut().enumerate() {
            if self.held[i].is_some() {
                scale += rest[0].powi(2) + rest[1].powi(2);
                *rest = [0.0; 2];
            } else {
                *rest = [0, 1].map(|k| rest[k] - LOOSE * self.shifts[i][k]);
            }
        }
        let dot = |a: &[[f64; 2]], b: &[[f64; 2]]| -> f64 {
            a.iter()
                .zip(b)
                .map(|(a, b)| a[0] * b[0] + a[1] * b[1])
                .sum()
        };
        let soften = |rest: &[[f64; 2]]| -> Vec<[f64; 2]> {
            rest.iter()
                .zip(&weight)
                .map(|(r, w)| r.map(|r| r / w))
                .collect()
        };
        let mut way = soften(&rest);
        let mut size = dot(&rest, &way);
        let mut push = vec![[0.0; 2]; count];
        for _ in 0..600 {
            if dot(&rest, &rest) <= 1e-8 * scale {
                break;
            }
            self.forces(&way, &mut push);
            for (i, push) in push.iter_mut().enumerate() {
                *push = match self.held[i] {
                    Some(_) => [0.0; 2],
                    None => [0, 1].map(|k| push[k] - LOOSE * way[i][k]),
                };
            }
            let far = -size / dot(&way, &push);
            for i in 0..count {
                for k in 0..2 {
                    self.shifts[i][k] += far * way[i][k];
                    rest[i][k] += far * push[i][k];
                }
            }
            let next = soften(&rest);
            let now = dot(&rest, &next);
            for (way, next) in way.iter_mut().zip(&next) {
                *way = [0, 1].map(|k| next[k] + now / size * way[k]);
            }
            size = now;
        }
    }

    /// Breaks the spring that is closest to its limit. Returns the force at the edge that this needs, or
    /// `None` if the sheet is in parts and no force goes through it any more.
    pub fn advance(&mut self) -> Option<f64> {
        self.balance();
        let pulls = self
            .springs
            .iter()
            .enumerate()
            .filter(|(_, spring)| !spring.broken);
        let (weakest, share) = pulls
            .map(|(i, spring)| (i, Self::pull_of(spring, &self.shifts) / spring.strong))
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        self.highest = self.highest.max(share);
        // Less than a fiftieth of the force at the start.
        if share < 0.02 * self.highest || self.cracks > self.springs.len() / 4 {
            return None;
        }
        let force = self.force();
        self.springs[weakest].broken = true;
        self.cracks += 1;
        Some(force / share)
    }

    /// The force that moves the edge, for a load of 1.
    fn force(&self) -> f64 {
        let mut pulls = vec![[0.0; 2]; self.points.len()];
        self.forces(&self.shifts, &mut pulls);
        let held = self.held.iter().zip(&pulls);
        held.filter_map(|(held, pull)| held.map(|h| -h[0] * pull[0] - h[1] * pull[1]))
            .sum()
    }

    /// The force of a spring compared with its limit, for a load of 1. A negative number pushes.
    #[must_use]
    pub fn strain(&self, spring: usize) -> f64 {
        let spring = &self.springs[spring];
        if spring.broken {
            0.0
        } else {
            Self::pull_of(spring, &self.shifts) / spring.strong
        }
    }

    /// Angle of each crack to the vertical direction in radians, from 0 to π/2.
    pub fn directions(&self) -> impl Iterator<Item = f64> + '_ {
        let broken = self.springs.iter().filter(|spring| spring.broken);
        broken.map(|spring| {
            let [a, b] = spring.crack;
            let angle = (b[0] - a[0]).atan2(b[1] - a[1]).abs();
            angle.min(PI - angle)
        })
    }
}
