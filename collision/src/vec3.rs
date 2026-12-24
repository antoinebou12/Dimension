//! Small by-value `[f32; 3]` helpers shared by the narrow phase and the physics solvers.

/// A 3D vector.
pub type V3 = [f32; 3];

#[inline]
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// `a + b * s`.
#[inline]
pub fn mul_add(a: V3, b: V3, s: f32) -> V3 {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}

#[inline]
pub fn neg(a: V3) -> V3 {
    [-a[0], -a[1], -a[2]]
}

#[inline]
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
pub fn len_sq(a: V3) -> f32 {
    dot(a, a)
}

#[inline]
pub fn len(a: V3) -> f32 {
    len_sq(a).sqrt()
}

/// Unit vector along `a`, or `fallback` when `a` is too short to have a direction.
#[inline]
pub fn normalize_or(a: V3, fallback: V3) -> V3 {
    let l = len(a);
    if l > 1e-12 {
        scale(a, 1.0 / l)
    } else {
        fallback
    }
}

/// Some unit vector perpendicular to the unit vector `n`.
#[inline]
pub fn any_perpendicular(n: V3) -> V3 {
    let helper = if n[0].abs() < 0.57 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    normalize_or(cross(n, helper), [0.0, 0.0, 1.0])
}

/// Column `i` of a column-major 3×3 matrix.
#[inline]
pub fn col(m: &[f32; 9], i: usize) -> V3 {
    [m[3 * i], m[3 * i + 1], m[3 * i + 2]]
}

/// Closest point to `p` on segment `a`–`b`, with its parameter in `[0, 1]`.
#[inline]
pub fn closest_on_segment(p: V3, a: V3, b: V3) -> (V3, f32) {
    let ab = sub(b, a);
    let denom = len_sq(ab);
    if denom <= 1e-12 {
        return (a, 0.0);
    }
    let t = (dot(sub(p, a), ab) / denom).clamp(0.0, 1.0);
    (mul_add(a, ab, t), t)
}

/// Closest points between segments `p1`–`q1` and `p2`–`q2`, as parameters `(s, t)`.
pub fn closest_segment_segment(p1: V3, q1: V3, p2: V3, q2: V3) -> (f32, f32) {
    const EPS: f32 = 1e-12;
    let d1 = sub(q1, p1);
    let d2 = sub(q2, p2);
    let r = sub(p1, p2);
    let a = len_sq(d1);
    let e = len_sq(d2);
    let f = dot(d2, r);
    if a <= EPS && e <= EPS {
        return (0.0, 0.0);
    }
    if a <= EPS {
        return (0.0, (f / e).clamp(0.0, 1.0));
    }
    let c = dot(d1, r);
    if e <= EPS {
        return ((-c / a).clamp(0.0, 1.0), 0.0);
    }
    let b = dot(d1, d2);
    let denom = a * e - b * b;
    let mut s = if denom > EPS * a * e {
        ((b * f - c * e) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut t = (b * s + f) / e;
    if t < 0.0 {
        t = 0.0;
        s = (-c / a).clamp(0.0, 1.0);
    } else if t > 1.0 {
        t = 1.0;
        s = ((b - c) / a).clamp(0.0, 1.0);
    }
    (s, t)
}
