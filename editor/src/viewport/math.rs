//! Vectors and turns as plain arrays. Quaternions are `[w, x, y, z]`, angles are XYZ in degrees.

pub type Vec3 = [f32; 3];
pub type Quat = [f32; 4];

pub const X: Vec3 = [1.0, 0.0, 0.0];
pub const Y: Vec3 = [0.0, 1.0, 0.0];
pub const Z: Vec3 = [0.0, 0.0, 1.0];

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}

pub fn scale(a: Vec3, s: f32) -> Vec3 {
    a.map(|v| v * s)
}

pub fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn length(a: Vec3) -> f32 {
    dot(a, a).sqrt()
}

pub fn unit(a: Vec3) -> Option<Vec3> {
    let size = length(a);
    (size > 1e-9 && size.is_finite()).then(|| scale(a, 1.0 / size))
}

/// Two unit vectors that stand on `n` and on each other.
pub fn beside(n: Vec3) -> (Vec3, Vec3) {
    let other = if n[1].abs() < 0.9 { Y } else { X };
    let u = unit(cross(other, n)).unwrap_or(X);
    (u, cross(n, u))
}

pub fn mul(a: Quat, b: Quat) -> Quat {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

pub fn inverse(q: Quat) -> Quat {
    [q[0], -q[1], -q[2], -q[3]]
}

pub fn turn(q: Quat, v: Vec3) -> Vec3 {
    let axis = [q[1], q[2], q[3]];
    let t = scale(cross(axis, v), 2.0);
    add(add(v, scale(t, q[0])), cross(axis, t))
}

pub fn about(axis: Vec3, angle: f32) -> Quat {
    let (sin, cos) = (0.5 * angle).sin_cos();
    [cos, axis[0] * sin, axis[1] * sin, axis[2] * sin]
}

/// The shortest turn that brings +Y to the unit vector `n`.
pub fn up_to(n: Vec3) -> Quat {
    if n[1] < -0.9999 {
        return [0.0, 1.0, 0.0, 0.0];
    }
    let q = [1.0 + n[1], n[2], 0.0, -n[0]];
    let size = (q[0] * q[0] + q[1] * q[1] + q[3] * q[3]).sqrt();
    q.map(|v| v / size)
}

pub fn angles([w, x, y, z]: Quat) -> Vec3 {
    let about_y = (2.0 * (w * y - z * x)).clamp(-1.0, 1.0).asin();
    let about_x = (2.0 * (w * x + y * z)).atan2(1.0 - 2.0 * (x * x + y * y));
    let about_z = (2.0 * (w * z + x * y)).atan2(1.0 - 2.0 * (y * y + z * z));
    [about_x, about_y, about_z].map(f32::to_degrees)
}

/// Where a ray meets the plane through `point`.
pub fn meet(ray: (Vec3, Vec3), point: Vec3, normal: Vec3) -> Option<Vec3> {
    let slope = dot(ray.1, normal);
    let distance = dot(sub(point, ray.0), normal) / slope;
    (slope.abs() > 1e-5 && distance > 0.0 && distance.is_finite())
        .then(|| add(ray.0, scale(ray.1, distance)))
}

/// Distance in pixels from `p` to the line from `a` to `b`.
pub fn line_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let path = [b[0] - a[0], b[1] - a[1]];
    let from = [p[0] - a[0], p[1] - a[1]];
    let square = path[0] * path[0] + path[1] * path[1];
    let t = ((from[0] * path[0] + from[1] * path[1]) / square.max(1e-9)).clamp(0.0, 1.0);
    (from[0] - path[0] * t).hypot(from[1] - path[1] * t)
}

/// Round to a multiple of `step`, if there is one.
pub fn snap(value: f32, step: f32) -> f32 {
    if step > 0.0 {
        (value / step).round() * step
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_agree_with_their_angles() {
        let q = mul(about(Z, 0.7), mul(about(Y, -0.4), about(X, 1.1)));
        let [x, y, z] = angles(q).map(f32::to_radians);
        let again = mul(about(Z, z), mul(about(Y, y), about(X, x)));
        let v = [0.3, -1.2, 0.5];
        assert!(length(sub(turn(q, v), turn(again, v))) < 1e-5);
        for n in [[0.6, 0.0, 0.8], [0.0, -1.0, 0.0], [0.48, 0.6, -0.64]] {
            assert!(length(sub(turn(up_to(n), Y), n)) < 1e-5);
        }
    }
}
