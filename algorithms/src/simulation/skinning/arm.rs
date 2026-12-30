//! One arm with two bones, whose skin can be moved in eight ways.
//!
//! All ways get the same skin, the same shares and the same movements. So what is different in the
//! end comes from the method alone. [`Arm::local`] tells for each point how much of the volume below
//! it is still there.

use super::mush::{DirectMush, Mush};
use super::twist::twist_and_bend;
use super::{Movement, bulge_free_dqs, centers, dual_quaternion, linear, shares, spherical_blend};
use crate::simulation::joints::{add, cross, dot, scale, sub};
use std::f64::consts::TAU;

/// How strongly the nearest bone wins, see [`shares`].
const SHARPNESS: f64 = 4.0;
/// How alike shares have to be for a common center, as in the paper.
const WIDTH: f64 = 0.1;
/// How strong a round of smoothing is.
const STRENGTH: f64 = 0.8;
/// Rounds of smoothing.
const ROUNDS: usize = 60;
const X: [f64; 3] = [1.0, 0.0, 0.0];
/// Both bones meet at the origin.
const JOINT: [f64; 3] = [0.0; 3];

/// A method that moves the skin after the bones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// The mean of the places. See [`linear`].
    Linear,
    /// The mean of the movements. See [`dual_quaternion`].
    DualQuaternion,
    /// The mean of the turns, around the joint. See [`spherical_blend`].
    SphericalBlend,
    /// Dual quaternions that are not allowed to get thicker. See [`bulge_free_dqs`].
    BulgeFree,
    /// The twist like quaternions, the bend like a linear mix. See [`twist_and_bend`].
    TwistAndBend,
    /// The mean of the turns, around the best center for each point. See [`centers`].
    Centers,
    /// Linear blending, made smooth, with the details put back. See [`Mush`].
    DeltaMush,
    /// The same without smoothing in each picture. See [`DirectMush`].
    DirectMush,
}

impl Way {
    /// All ways, from the oldest to the newest.
    pub const ALL: [Self; 8] = [
        Self::Linear,
        Self::SphericalBlend,
        Self::DualQuaternion,
        Self::TwistAndBend,
        Self::BulgeFree,
        Self::DeltaMush,
        Self::Centers,
        Self::DirectMush,
    ];
}

/// The skin of an arm along the x axis. The first bone ends at the origin, and the second one starts
/// there.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::skinning::Movement;
/// use algorithms::simulation::skinning::arm::{Arm, Way};
///
/// let arm = Arm::new(|_, _| 0.05, 0.3, 48, 20);
/// // Twist the forearm by half a turn.
/// let twist = Movement::around([0.0; 3], [1.0, 0.0, 0.0], std::f64::consts::PI);
/// let bones = [Movement::NONE, twist];
/// let left = |way| arm.volume(&arm.posed(way, bones), 0.05);
/// // Linear blending looks like a candy paper, and quaternions keep the arm round.
/// assert!(left(Way::Linear) < 0.6);
/// assert!(left(Way::DualQuaternion) > 0.95);
/// ```
#[derive(Debug, Clone)]
pub struct Arm {
    /// All points at rest: ring after ring, and then the tips of both ends.
    pub points: Vec<[f64; 3]>,
    /// The surface, with corners that are counterclockwise seen from outside.
    pub triangles: Vec<[usize; 3]>,
    /// For each point, the share of each bone.
    pub shares: Vec<Vec<f64>>,
    rings: usize,
    around: usize,
    bones: [[[f64; 3]; 2]; 2],
    /// The center of rotation for each point, see [`centers`].
    pub centers: Vec<[f64; 3]>,
    mush: Mush,
    direct: DirectMush,
    /// Volume below each side of a ring at rest, see `cells`.
    cells: Vec<f64>,
}

impl Arm {
    /// An arm that reaches from `-half` to `half`, in meters. `radius` gets the place along the arm
    /// and the angle around it in radians.
    ///
    /// # Panics
    ///
    /// If there are fewer than 4 rings or fewer than 3 points around, or if `half` is not positive.
    #[must_use]
    pub fn new(radius: impl Fn(f64, f64) -> f64, half: f64, rings: usize, around: usize) -> Self {
        assert!(
            half > 0.0 && rings >= 4 && around >= 3,
            "an arm needs a length, at least 4 rings and at least 3 points in each of them"
        );
        let mut points = Vec::with_capacity(rings * around + 2);
        for ring in 0..rings {
            let x = half * (2.0 * ring as f64 / (rings - 1) as f64 - 1.0);
            for k in 0..around {
                let angle = TAU * k as f64 / around as f64;
                let far = radius(x, angle);
                points.push([x, far * angle.cos(), far * angle.sin()]);
            }
        }
        points.extend([[-half, 0.0, 0.0], [half, 0.0, 0.0]]);
        let triangles = tube(rings, around);
        let bones = [[[-half, 0.0, 0.0], JOINT], [JOINT, [half, 0.0, 0.0]]];
        let own: Vec<_> = points
            .iter()
            .map(|p| shares(*p, &bones, SHARPNESS))
            .collect();
        let mut arm = Self {
            centers: centers::centers(&points, &triangles, &own, WIDTH),
            mush: Mush::new(&points, &triangles, ROUNDS, STRENGTH),
            direct: DirectMush::new(&points, &triangles, &own, ROUNDS, STRENGTH),
            cells: Vec::new(),
            points,
            triangles,
            shares: own,
            rings,
            around,
            bones,
        };
        arm.cells = arm.cells(&arm.points);
        arm
    }

    /// Where all points of the skin go.
    #[must_use]
    pub fn posed(&self, way: Way, bones: [Movement; 2]) -> Vec<[f64; 3]> {
        if way == Way::DirectMush {
            return self.direct.posed(&bones);
        }
        let place = |(i, point): (usize, &[f64; 3])| {
            let (p, shares) = (*point, self.shares[i].as_slice());
            match way {
                Way::DualQuaternion => dual_quaternion(p, &bones, shares),
                Way::SphericalBlend => spherical_blend(p, &bones, shares, JOINT),
                Way::BulgeFree => bulge_free_dqs(p, &bones, shares, &self.bones),
                Way::TwistAndBend => twist_and_bend(p, bones, shares[1], JOINT, X),
                Way::Centers => spherical_blend(p, &bones, shares, self.centers[i]),
                Way::Linear | Way::DeltaMush | Way::DirectMush => linear(p, &bones, shares),
            }
        };
        let points: Vec<_> = self.points.iter().enumerate().map(place).collect();
        if way == Way::DeltaMush {
            self.mush.repair(&points)
        } else {
            points
        }
    }

    /// The volume of the part around the joint, up to `reach` meters to both sides at rest, compared
    /// to rest.
    ///
    /// # Panics
    ///
    /// If these are not the points of this arm.
    #[must_use]
    pub fn volume(&self, points: &[[f64; 3]], reach: f64) -> f64 {
        let near = |ring: usize| {
            let [from, to] = [ring, ring + 1].map(|r| self.points[r * self.around][0].abs());
            from.max(to) <= reach + 1e-9
        };
        let sum = |cells: &[f64]| -> f64 {
            let rings = cells.chunks_exact(self.around).enumerate();
            let near = rings.filter(|(ring, _)| near(*ring));
            near.map(|(_, cells)| cells.iter().sum::<f64>()).sum()
        };
        sum(&self.cells(points)) / sum(&self.cells)
    }

    /// For each point, the volume between the skin around it and the middle of the arm, compared to
    /// rest. It is 1 where nothing changed, and negative where the skin is inside out.
    ///
    /// # Panics
    ///
    /// If these are not the points of this arm.
    #[must_use]
    pub fn local(&self, points: &[[f64; 3]]) -> Vec<f64> {
        let now = self.cells(points);
        let (last, around) = (self.rings - 1, self.around);
        let part = |i: usize| {
            let (ring, k) = (i / around, i % around);
            let beside = [k, (k + around - 1) % around];
            // The cells of the slices on both sides of this ring.
            let slices = [ring.checked_sub(1), Some(ring).filter(|r| *r < last)];
            let cells = slices.into_iter().flatten();
            let all = cells.flat_map(|slice| beside.map(|k| slice * around + k));
            let [new, old] = all.fold([0.0; 2], |sum, cell| {
                [sum[0] + now[cell], sum[1] + self.cells[cell]]
            });
            new / old
        };
        let ends = [0, last * around].map(part);
        (0..self.rings * around).map(part).chain(ends).collect()
    }

    /// The middle of each ring.
    ///
    /// # Panics
    ///
    /// If these are not the points of this arm.
    #[must_use]
    pub fn middles(&self, points: &[[f64; 3]]) -> Vec<[f64; 3]> {
        let rings = points[..self.rings * self.around].chunks_exact(self.around);
        let part = 1.0 / self.around as f64;
        rings
            .map(|ring| scale(ring.iter().fold([0.0; 3], |sum, p| add(sum, *p)), part))
            .collect()
    }

    /// The volume between each piece of the skin and the line through the middles of the rings.
    fn cells(&self, points: &[[f64; 3]]) -> Vec<f64> {
        let middles = self.middles(points);
        let around = self.around;
        let mut out = Vec::with_capacity((self.rings - 1) * around);
        for ring in 0..self.rings - 1 {
            let [m, n] = [middles[ring], middles[ring + 1]];
            for k in 0..around {
                let next = (k + 1) % around;
                let [a, b] = [k, next].map(|k| points[ring * around + k]);
                let [c, d] = [k, next].map(|k| points[(ring + 1) * around + k]);
                // Three tetrahedra, which use the same triangles as the skin.
                let volume = |p, q, r| dot(sub(p, m), cross(sub(q, m), sub(r, m))) / 6.0;
                out.push(volume(a, b, c) + volume(b, d, c) + volume(c, d, n));
            }
        }
        out
    }
}

/// The triangles of a closed tube along the x axis, with a tip at each end.
pub(super) fn tube(rings: usize, around: usize) -> Vec<[usize; 3]> {
    let mut out = Vec::with_capacity(2 * rings * around);
    let tips = [rings * around, rings * around + 1];
    for k in 0..around {
        let next = (k + 1) % around;
        for ring in 0..rings - 1 {
            let [a, b] = [ring * around + k, ring * around + next];
            let [c, d] = [a + around, b + around];
            out.extend([[a, b, c], [b, d, c]]);
        }
        let last = (rings - 1) * around;
        out.push([tips[0], next, k]);
        out.push([tips[1], last + k, last + next]);
    }
    out
}
