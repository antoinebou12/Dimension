//! Smooth curves that a body can ride along, with a direction that does not twist.

use crate::joint::{Frame, axes_to_quat};
use crate::math_util::{
    Quat, V3, any_perpendicular, conjugate, cross, dot, len, len_sq, mul_add, normalize_or, rotate,
    rotation_vector, scale, sub,
};
use mathlib::math3d::{quat_mul, quat_normalize};

/// Samples between two given points.
const STEPS: usize = 16;

/// A curve through given points (Catmull–Rom), measured by its length.
///
/// The frame at each place has its x axis along the curve. The other two axes turn as little as
/// they can on the way, so a cart on a loop stays upright on the rail.
///
/// # Examples
///
/// ```
/// use physics::Path;
/// let ring: Vec<[f32; 3]> = (0..16)
///     .map(|i| (i as f32 / 16.0 * std::f32::consts::TAU).sin_cos())
///     .map(|(s, c)| [c, 0.0, s])
///     .collect();
/// let path = Path::new(&ring, true).unwrap();
/// assert!((path.length() - std::f32::consts::TAU).abs() < 0.01);
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Path {
    frames: Vec<Frame>,
    spacing: f32,
    closed: bool,
}

impl Path {
    /// Draws a smooth curve through `points`. A closed one goes back to the first point.
    ///
    /// Returns `None` for fewer than two points (three if closed) or a curve without length.
    #[must_use]
    pub fn new(points: &[[f32; 3]], closed: bool) -> Option<Self> {
        let n = points.len();
        if n < 2 + usize::from(closed) {
            return None;
        }
        let at = |i: isize| {
            if closed {
                points[i.rem_euclid(n as isize) as usize]
            } else if i < 0 {
                // Go on straight beyond both ends.
                mul_add(scale(points[0], 2.0), points[1], -1.0)
            } else if i as usize >= n {
                mul_add(scale(points[n - 1], 2.0), points[n - 2], -1.0)
            } else {
                points[i as usize]
            }
        };
        let parts = if closed { n } else { n - 1 };
        let mut line = Vec::with_capacity(parts * STEPS + 1);
        for i in 0..parts as isize {
            let [p0, p1, p2, p3] = [-1, 0, 1, 2].map(|k| at(i + k));
            for s in 0..STEPS {
                let t = s as f32 / STEPS as f32;
                line.push([0, 1, 2].map(|k| {
                    let (a, b) = (0.5 * (p2[k] - p0[k]), 0.5 * (p3[k] - p1[k]));
                    let d = p2[k] - p1[k];
                    p1[k] + t * (a + t * (3.0 * d - 2.0 * a - b + t * (a + b - 2.0 * d)))
                }));
            }
        }
        line.push(at(parts as isize));
        Self::of_line(&line, closed)
    }

    /// Walks along a dense line and puts frames at equal distances.
    fn of_line(line: &[V3], closed: bool) -> Option<Self> {
        let length: f32 = line.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
        if !(length > 0.0 && length.is_finite()) {
            return None;
        }
        let count = line.len().max(3);
        let spacing = length / (count - 1) as f32;
        let mut spots = vec![line[0]];
        let (mut walked, mut k) = (0.0, 0);
        for i in 1..count - 1 {
            let goal = i as f32 * spacing;
            while k + 2 < line.len() && walked + len(sub(line[k + 1], line[k])) < goal {
                walked += len(sub(line[k + 1], line[k]));
                k += 1;
            }
            let d = sub(line[k + 1], line[k]);
            let t = (goal - walked) / len(d).max(f32::MIN_POSITIVE);
            spots.push(mul_add(line[k], d, t.clamp(0.0, 1.0)));
        }
        spots.push(line[line.len() - 1]);

        let last = count - 1;
        let tangent = |i: usize| {
            let (before, after) = match i {
                0 if closed => (last - 1, 1),
                i if i == last && closed => (last - 1, 1),
                0 => (0, 1),
                i if i == last => (last - 1, last),
                i => (i - 1, i + 1),
            };
            normalize_or(sub(spots[after], spots[before]), [1.0, 0.0, 0.0])
        };
        // Carry the up direction along, each time with the smallest turn.
        let first = tangent(0);
        let level = sub([0.0, 1.0, 0.0], scale(first, first[1]));
        let mut up = if len(level) > 1e-3 {
            normalize_or(level, [0.0, 1.0, 0.0])
        } else {
            any_perpendicular(first)
        };
        let mut before = first;
        let mut axes: Vec<[V3; 2]> = Vec::with_capacity(count);
        for i in 0..count {
            let x = tangent(i);
            // Two reflections turn the old tangent into the new one (Wang et al., 2008).
            let half = normalize_or(mul_add(before, x, 1.0), x);
            up = mul_add(up, half, -2.0 * dot(up, half));
            up = mul_add(up, x, -2.0 * dot(up, x));
            up = normalize_or(mul_add(up, x, -dot(up, x)), any_perpendicular(x));
            axes.push([x, up]);
            before = x;
        }
        if closed {
            // Spread the angle that is missing at the end over the whole way.
            let [x, end] = axes[last];
            let start = axes[0][1];
            let missing = dot(x, cross(end, start)).atan2(dot(end, start));
            for (i, [x, up]) in axes.iter_mut().enumerate() {
                let (sin, cos) = (missing * i as f32 / last as f32).sin_cos();
                *up = mul_add(scale(*up, cos), cross(*x, *up), sin);
            }
        }
        let frames = spots.iter().zip(&axes).map(|(at, [x, up])| Frame {
            at: *at,
            q: axes_to_quat([*x, *up, cross(*x, *up)]),
        });
        Some(Self {
            frames: frames.collect(),
            spacing,
            closed,
        })
    }

    /// Length of the whole curve.
    #[must_use]
    pub fn length(&self) -> f32 {
        self.spacing * (self.frames.len() - 1) as f32
    }

    /// Whether the end is the start.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Place and direction after `s` meters.
    #[must_use]
    pub fn frame(&self, s: f32) -> Frame {
        let last = self.frames.len() - 1;
        let s = if self.closed {
            s.rem_euclid(self.length())
        } else {
            s.clamp(0.0, self.length())
        };
        let i = ((s / self.spacing) as usize).min(last - 1);
        let t = s / self.spacing - i as f32;
        let (p, q) = (&self.frames[i], &self.frames[i + 1]);
        let ahead = |f: &Frame| scale(rotate(&f.q, [1.0, 0.0, 0.0]), self.spacing);
        let (a, b) = (ahead(p), ahead(q));
        let at = [0, 1, 2].map(|k| {
            let d = q.at[k] - p.at[k];
            p.at[k] + t * (a[k] + t * (3.0 * d - 2.0 * a[k] - b[k] + t * (a[k] + b[k] - 2.0 * d)))
        });
        let same: f32 = p.q.iter().zip(&q.q).map(|(x, y)| x * y).sum();
        let sign = if same < 0.0 { -1.0 } else { 1.0 };
        let mix = std::array::from_fn(|k| (1.0 - t) * p.q[k] + t * sign * q.q[k]);
        Frame {
            at,
            q: quat_normalize(&mix),
        }
    }

    /// How the frame turns per meter at `s`, as a rotation vector.
    #[must_use]
    pub fn bend(&self, s: f32) -> [f32; 3] {
        let half = 0.5 * self.spacing;
        let (from, to) = if self.closed {
            (s - half, s + half)
        } else {
            ((s - half).max(0.0), (s + half).min(self.length()))
        };
        let turn = quat_mul(&self.frame(to).q, &conjugate(&self.frame(from).q));
        scale(rotation_vector(&turn), 1.0 / (to - from))
    }

    /// Length of the way to the place that is closest to `p`.
    #[must_use]
    pub fn closest(&self, p: [f32; 3]) -> f32 {
        let near = self.frames.iter().enumerate();
        let near = near.min_by(|a, b| {
            let gap = |f: &Frame| len_sq(sub(f.at, p));
            gap(a.1).total_cmp(&gap(b.1))
        });
        self.follow(p, near.map_or(0.0, |(i, _)| i as f32 * self.spacing))
    }

    /// Like [`closest`](Self::closest), for a point that was near `s` a moment ago.
    #[must_use]
    pub fn follow(&self, p: [f32; 3], mut s: f32) -> f32 {
        for _ in 0..4 {
            let f = self.frame(s);
            s += dot(rotate(&f.q, [1.0, 0.0, 0.0]), sub(p, f.at));
            s = if self.closed {
                s.rem_euclid(self.length())
            } else {
                s.clamp(0.0, self.length())
            };
        }
        s
    }

    pub(crate) fn placed(mut self, place: impl Fn(V3) -> V3, turn: &Quat) -> Self {
        for f in &mut self.frames {
            f.at = place(f.at);
            f.q = quat_normalize(&quat_mul(turn, &f.q));
        }
        self
    }
}
