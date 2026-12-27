//! A dress form: the body without arms and legs that tailors hang clothes on.
//!
//! At each height, its outline is a line from left to right with a round border, like a race track.
//! So the distance to its surface needs only a few numbers for each height.

use super::Vec3;

/// Height, half of the length of the line, and radius of the border, in meters.
const OUTLINE: [[f32; 3]; 9] = [
    [0.78, 0.075, 0.085],
    [0.90, 0.075, 0.110], // hips
    [0.98, 0.066, 0.102],
    [1.08, 0.050, 0.082], // waist
    [1.18, 0.058, 0.092],
    [1.27, 0.072, 0.103], // chest
    [1.37, 0.100, 0.066], // shoulders
    [1.42, 0.050, 0.052],
    [1.50, 0.004, 0.052], // neck
];

/// The dress form, which can turn on its stand.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Form {
    /// How far it has turned, in radians.
    pub angle: f32,
    /// The angle in the last step.
    last: f32,
}

impl Form {
    /// Height of the lower and of the upper end.
    pub const ENDS: [f32; 2] = [OUTLINE[0][0], OUTLINE[OUTLINE.len() - 1][0]];
    /// Height of the waist.
    pub const WAIST: f32 = OUTLINE[3][0];

    /// Half of the length of the line and radius of the border at a height, and how fast both grow
    /// with the height.
    #[must_use]
    pub fn outline(height: f32) -> [[f32; 2]; 2] {
        let height = height.clamp(Self::ENDS[0], Self::ENDS[1]);
        let next = OUTLINE[1..OUTLINE.len() - 1]
            .iter()
            .take_while(|o| o[0] < height);
        let i = next.count();
        let slope = |i: usize, k: usize| {
            let (low, high) = (OUTLINE[i.saturating_sub(1)], OUTLINE[(i + 1).min(8)]);
            (high[k] - low[k]) / (high[0] - low[0])
        };
        // A smooth curve through the numbers: a cubic with the right slope at both ends.
        let (a, b) = (OUTLINE[i], OUTLINE[i + 1]);
        let wide = b[0] - a[0];
        let t = (height - a[0]) / wide;
        let mut out = [[0.0; 2]; 2];
        for k in 1..3 {
            let (m, n) = (wide * slope(i, k), wide * slope(i + 1, k));
            let (c, d) = (
                3.0 * (b[k] - a[k]) - 2.0 * m - n,
                2.0 * (a[k] - b[k]) + m + n,
            );
            out[0][k - 1] = a[k] + t * (m + t * (c + t * d));
            out[1][k - 1] = (m + t * (2.0 * c + 3.0 * t * d)) / wide;
        }
        out
    }

    /// Length around the form at a height.
    #[must_use]
    pub fn girth(height: f32) -> f32 {
        let [[half, radius], _] = Self::outline(height);
        4.0 * half + std::f32::consts::TAU * radius
    }

    /// How deep a place is below a layer around the form or on the floor, and the direction out of
    /// it. `None` if it is outside.
    #[must_use]
    pub fn depth(&self, place: Vec3, layer: f32) -> Option<(f32, Vec3)> {
        let height = place[1];
        if height < layer {
            return Some((layer - height, [0.0, 1.0, 0.0]));
        }
        if height < Self::ENDS[0] || height > Self::ENDS[1] || place[0].hypot(place[2]) > 0.25 {
            return None;
        }
        let [x, z] = turn([place[0], place[2]], -self.angle);
        let [[half, radius], [more_half, more_radius]] = Self::outline(height);
        let beside = (x.abs() - half).max(0.0).copysign(x);
        let far = beside.hypot(z).max(1e-6);
        // Where the form gets wider, its surface leans. Its normal does the same.
        let lean = more_radius + more_half * beside.abs() / far;
        let short = 1.0 / (1.0 + lean * lean).sqrt();
        let depth = layer - (far - radius) * short;
        if depth <= 0.0 {
            return None;
        }
        let [x, z] = turn([beside / far, z / far], self.angle);
        Some((depth, [short * x, -short * lean, short * z]))
    }

    /// How far a point on the form has moved in this step.
    #[must_use]
    pub fn motion(&self, place: Vec3) -> Vec3 {
        if place[1] < Self::ENDS[0] {
            return [0.0; 3]; // the floor
        }
        let [x, z] = turn([place[0], place[2]], self.last - self.angle);
        [place[0] - x, 0.0, place[2] - z]
    }

    /// Ends the step.
    pub(super) fn settle(&mut self) {
        self.last = self.angle;
    }
}

/// Turns x and z around the vertical axis.
fn turn([x, z]: [f32; 2], angle: f32) -> [f32; 2] {
    let (sin, cos) = angle.sin_cos();
    [cos * x + sin * z, cos * z - sin * x]
}
