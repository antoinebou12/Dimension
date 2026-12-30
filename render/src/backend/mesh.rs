//! Triangles and lines of the shapes, without normals. Picking uses them as they are.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::vertex::Vertex;
use crate::scene::{Primitive, Primitive2D, Primitive3D};
use mathlib::math::curve::{bezier_curve, bspline_curve, hermite_curve, linear_curve};

/// Corners around everything that is round.
const AROUND: u16 = 96;
/// Default number of segments for curve primitives (line/Bezier/Hermite/B-spline).
const DEFAULT_CURVE_SEGMENTS: u32 = 32;

/// Default ellipse radii (rx, ry) when building ellipse mesh.
const DEFAULT_ELLIPSE_RX: f32 = 0.5;
const DEFAULT_ELLIPSE_RY: f32 = 0.25;

/// Radius of balls, cylinders, cones and capsules.
const RADIUS: f32 = 0.5;
/// Half the height of cylinders and cones.
const HALF_HEIGHT: f32 = 0.5;
/// Half the height of the straight part of a capsule.
const CAPSULE_HALF_HEIGHT: f32 = 0.4;

/// Build vertices and indices for a primitive.
///
/// Dispatches to 2D or 3D mesh generation. All 2D shapes use z = 0.
///
/// # Panics
/// Panics if the primitive is unknown (exhaustive match makes this unreachable).
#[must_use]
pub fn primitive_mesh(primitive: &Primitive) -> (Vec<Vertex>, Vec<u16>) {
    match primitive {
        Primitive::TwoD(d) => mesh_2d(d),
        Primitive::ThreeD(d) => mesh_3d(d),
    }
}

fn mesh_2d(p: &Primitive2D) -> (Vec<Vertex>, Vec<u16>) {
    match p {
        Primitive2D::Quad => fullscreen_quad(),
        Primitive2D::Square => square_2d(),
        Primitive2D::Circle => circle_2d(),
        Primitive2D::Ellipse => ellipse_2d(),
        Primitive2D::Triangle => triangle_2d(),
    }
}

fn mesh_3d(p: &Primitive3D) -> (Vec<Vertex>, Vec<u16>) {
    match p {
        Primitive3D::Quad => quad_3d(),
        Primitive3D::Triangle => triangle_3d(),
        Primitive3D::Cube => cube_3d(),
        Primitive3D::Tetrahedron => tetrahedron_3d(),
        Primitive3D::Cylinder => cylinder_3d(),
        Primitive3D::Sphere => sphere_3d(),
        Primitive3D::Cone => cone_3d(),
        Primitive3D::Capsule => capsule_3d(),
        Primitive3D::Torus => torus(),
        Primitive3D::RoundedCube => rounded_cube(),
        Primitive3D::Vase => lathe(&rounded(&VASE), Axis::Y),
        Primitive3D::Pawn => lathe(&rounded(&PAWN), Axis::Y),
        Primitive3D::LineSegment { start, end } => {
            curve_line_list(1, |t| linear_curve(start.0, end.0, t))
        }
        Primitive3D::Bezier { control_points } => {
            let p0 = control_points[0].0;
            let p1 = control_points[1].0;
            let p2 = control_points[2].0;
            let p3 = control_points[3].0;
            curve_line_list(DEFAULT_CURVE_SEGMENTS, |t| bezier_curve(p0, p1, p2, p3, t))
        }
        Primitive3D::Hermite { p0, p1, m0, m1 } => curve_line_list(DEFAULT_CURVE_SEGMENTS, |t| {
            hermite_curve(p0.0, p1.0, m0.0, m1.0, t)
        }),
        Primitive3D::BSpline { control_points } => {
            let p0 = control_points[0].0;
            let p1 = control_points[1].0;
            let p2 = control_points[2].0;
            let p3 = control_points[3].0;
            curve_line_list(DEFAULT_CURVE_SEGMENTS, |t| bspline_curve(p0, p1, p2, p3, t))
        }
    }
}

/// Build line-list mesh from a curve: sample at (segments+1) points, output segments as line pairs.
fn curve_line_list<F>(segments: u32, sample: F) -> (Vec<Vertex>, Vec<u16>)
where
    F: Fn(f32) -> [f32; 3],
{
    let n = segments.max(1);
    let num_verts = (n + 1) as usize;
    let mut vertices = Vec::with_capacity(num_verts);
    for i in 0..=n {
        let t = (i as f32) / (n as f32);
        let pos = sample(t);
        vertices.push(vertex(pos[0], pos[1], pos[2], 0.0, 0.0, WHITE));
    }
    let mut indices = Vec::with_capacity(2 * (n as usize));
    for i in 0..n {
        indices.push(i as u16);
        indices.push(i as u16 + 1);
    }
    (vertices, indices)
}

#[inline]
fn vertex(x: f32, y: f32, z: f32, u: f32, v: f32, color: [f32; 4]) -> Vertex {
    Vertex {
        position: [x, y, z],
        uv: [u, v],
        color,
        rect_min: [0.0, 0.0],
        rect_max: [0.0, 0.0],
        corner_radius: 0.0,
    }
}

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

// ---------- 2D meshes (z = 0) ----------

/// Fullscreen quad: (-1,-1) to (1,1), white.
#[must_use]
pub fn fullscreen_quad() -> (Vec<Vertex>, Vec<u16>) {
    let vertices = vec![
        vertex(-1.0, -1.0, 0.0, 0.0, 0.0, WHITE),
        vertex(1.0, -1.0, 0.0, 1.0, 0.0, WHITE),
        vertex(1.0, 1.0, 0.0, 1.0, 1.0, WHITE),
        vertex(-1.0, 1.0, 0.0, 0.0, 1.0, WHITE),
    ];
    let indices = vec![0, 1, 2, 0, 2, 3];
    (vertices, indices)
}

fn square_2d() -> (Vec<Vertex>, Vec<u16>) {
    let h = 0.5;
    let vertices = vec![
        vertex(-h, -h, 0.0, 0.0, 0.0, WHITE),
        vertex(h, -h, 0.0, 1.0, 0.0, WHITE),
        vertex(h, h, 0.0, 1.0, 1.0, WHITE),
        vertex(-h, h, 0.0, 0.0, 1.0, WHITE),
    ];
    let indices = vec![0, 1, 2, 0, 2, 3];
    (vertices, indices)
}

fn circle_2d() -> (Vec<Vertex>, Vec<u16>) {
    circle_ellipse_2d(1.0, 1.0)
}

fn ellipse_2d() -> (Vec<Vertex>, Vec<u16>) {
    circle_ellipse_2d(DEFAULT_ELLIPSE_RX, DEFAULT_ELLIPSE_RY)
}

fn circle_ellipse_2d(rx: f32, ry: f32) -> (Vec<Vertex>, Vec<u16>) {
    let mut vertices = vec![vertex(0.0, 0.0, 0.0, 0.5, 0.5, WHITE)];
    let mut indices = Vec::new();
    for i in 0..=AROUND {
        let (s, c) = (TAU * f32::from(i) / f32::from(AROUND)).sin_cos();
        vertices.push(vertex(
            rx * c,
            ry * s,
            0.0,
            0.5 + 0.5 * c,
            0.5 - 0.5 * s,
            WHITE,
        ));
        if i > 0 {
            indices.extend([0, i, i + 1]);
        }
    }
    (vertices, indices)
}

fn triangle_2d() -> (Vec<Vertex>, Vec<u16>) {
    let vertices = vec![
        vertex(0.0, 0.5, 0.0, 0.5, 1.0, [1.0, 0.0, 0.0, 1.0]),
        vertex(-0.5, -0.5, 0.0, 0.0, 0.0, [0.0, 1.0, 0.0, 1.0]),
        vertex(0.5, -0.5, 0.0, 1.0, 0.0, [0.0, 0.0, 1.0, 1.0]),
    ];
    let indices = vec![0, 1, 2];
    (vertices, indices)
}

// ---------- 3D meshes ----------

fn quad_3d() -> (Vec<Vertex>, Vec<u16>) {
    let vertices = vec![
        vertex(-0.5, -0.5, 0.0, 0.0, 0.0, WHITE),
        vertex(0.5, -0.5, 0.0, 1.0, 0.0, WHITE),
        vertex(0.5, 0.5, 0.0, 1.0, 1.0, WHITE),
        vertex(-0.5, 0.5, 0.0, 0.0, 1.0, WHITE),
    ];
    let indices = vec![0, 1, 2, 0, 2, 3];
    (vertices, indices)
}

fn triangle_3d() -> (Vec<Vertex>, Vec<u16>) {
    let vertices = vec![
        vertex(0.0, 0.5, 0.0, 0.5, 1.0, WHITE),
        vertex(-0.5, -0.5, 0.0, 0.0, 0.0, WHITE),
        vertex(0.5, -0.5, 0.0, 1.0, 0.0, WHITE),
    ];
    let indices = vec![0, 1, 2];
    (vertices, indices)
}

fn cube_3d() -> (Vec<Vertex>, Vec<u16>) {
    let h = 0.5;
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);

    let positions: [[f32; 3]; 8] = [
        [-h, -h, -h],
        [h, -h, -h],
        [h, h, -h],
        [-h, h, -h],
        [-h, -h, h],
        [h, -h, h],
        [h, h, h],
        [-h, h, h],
    ];
    let faces: [(u16, u16, u16, u16); 6] = [
        (0, 1, 2, 3), // -z: x,y
        (5, 4, 7, 6), // +z: -x,y
        (4, 0, 3, 7), // -x: z,y
        (1, 5, 6, 2), // +x: z,y
        (3, 2, 6, 7), // +y: x,z
        (4, 5, 1, 0), // -y: x,-z
    ];
    // Per-face UV from position: map the two varying axes to [0,1]. Normal is the constant axis.
    let to_uv = |face_ix: usize, p: [f32; 3]| -> [f32; 2] {
        let u = (p[0] + h) / (2.0 * h);
        let v = (p[1] + h) / (2.0 * h);
        let w = (p[2] + h) / (2.0 * h);
        match face_ix {
            0 => [u, v],       // -z: u=x, v=y
            1 => [1.0 - u, v], // +z: u=-x, v=y
            2 => [w, v],       // -x: u=z, v=y
            3 => [w, v],       // +x: u=z, v=y
            4 => [u, w],       // +y: u=x, v=z
            5 => [u, 1.0 - w], // -y: u=x, v=-z
            _ => [u, v],
        }
    };
    for (face_ix, &(a, b, c, d)) in faces.iter().enumerate() {
        let base = vertices.len() as u16;
        for &vi in &[a, b, c, d] {
            let p = positions[vi as usize];
            let [u, v] = to_uv(face_ix, p);
            vertices.push(vertex(p[0], p[1], p[2], u, v, WHITE));
        }
        indices.push(base);
        indices.push(base + 1);
        indices.push(base + 2);
        indices.push(base);
        indices.push(base + 2);
        indices.push(base + 3);
    }
    (vertices, indices)
}

/// All edges have the length 1, and the middle is at the origin.
fn tetrahedron_3d() -> (Vec<Vertex>, Vec<u16>) {
    let radius = 1.0 / 3.0_f32.sqrt();
    let height = (2.0_f32 / 3.0).sqrt();
    let base = |i: f32| {
        let (s, c) = (TAU * i / 3.0).sin_cos();
        [radius * s, -0.25 * height, radius * c]
    };
    let corners = [[0.0, 0.75 * height, 0.0], base(0.0), base(1.0), base(2.0)];
    let mut vertices = Vec::with_capacity(12);
    for face in [[0, 1, 2], [0, 2, 3], [0, 3, 1], [1, 3, 2]] {
        for (corner, [u, v]) in face.into_iter().zip([[0.5, 0.0], [0.0, 0.87], [1.0, 0.87]]) {
            let [x, y, z] = corners[corner];
            vertices.push(vertex(x, y, z, u, v, WHITE));
        }
    }
    (vertices, (0..12).collect())
}

/// What a lathe turns around.
#[derive(Clone, Copy)]
enum Axis {
    Y,
    Z,
}

/// Turns an outline around an axis. The outline is a list of `[radius, height]` that goes up on the
/// outside. One repeat of the textures is about one unit.
fn lathe(outline: &[[f32; 2]], axis: Axis) -> (Vec<Vertex>, Vec<u16>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut way = 0.0;
    for ends in outline.windows(2) {
        let [[r0, h0], [r1, h1]] = [ends[0], ends[1]];
        let step = (r1 - r0).hypot(h1 - h0);
        if step < 1e-6 {
            continue;
        }
        let flat = (h1 - h0).abs() < 1e-6;
        let base = vertices.len() as u16;
        for [radius, height, along] in [[r0, h0, way], [r1, h1, way + step]] {
            for i in 0..=AROUND {
                let share = f32::from(i) / f32::from(AROUND);
                let (s, c) = (TAU * share).sin_cos();
                let [x, y] = [radius * c, radius * s];
                let [u, v] = if flat { [x, y] } else { [3.0 * share, along] };
                vertices.push(match axis {
                    Axis::Y => vertex(x, height, -y, u, v, WHITE),
                    Axis::Z => vertex(x, y, height, u, v, WHITE),
                });
            }
        }
        way += step;
        for i in 0..AROUND {
            let a = base + i;
            let (b, c, d) = (a + 1, a + AROUND + 1, a + AROUND + 2);
            indices.extend([a, b, c, b, d, c]);
        }
    }
    (vertices, indices)
}

/// Points on a circle around `[0, height]`, from the angle `from` to `to`. -90° is below.
fn arc(height: f32, from: f32, to: f32, steps: u16) -> impl Iterator<Item = [f32; 2]> {
    (0..=steps).map(move |i| {
        let angle = from + (to - from) * f32::from(i) / f32::from(steps);
        [RADIUS * angle.cos().max(0.0), height + RADIUS * angle.sin()]
    })
}

fn cylinder_3d() -> (Vec<Vertex>, Vec<u16>) {
    let (r, h) = (RADIUS, HALF_HEIGHT);
    lathe(&[[0.0, -h], [r, -h], [r, h], [0.0, h]], Axis::Z)
}

fn sphere_3d() -> (Vec<Vertex>, Vec<u16>) {
    let outline: Vec<_> = arc(0.0, -FRAC_PI_2, FRAC_PI_2, AROUND / 2).collect();
    lathe(&outline, Axis::Y)
}

fn cone_3d() -> (Vec<Vertex>, Vec<u16>) {
    lathe(
        &[
            [0.0, -HALF_HEIGHT],
            [RADIUS, -HALF_HEIGHT],
            [0.0, HALF_HEIGHT],
        ],
        Axis::Z,
    )
}

/// Capsule along z: a cylinder with a half ball on each end.
fn capsule_3d() -> (Vec<Vertex>, Vec<u16>) {
    let lower = arc(-CAPSULE_HALF_HEIGHT, -FRAC_PI_2, 0.0, AROUND / 4);
    let upper = arc(CAPSULE_HALF_HEIGHT, 0.0, FRAC_PI_2, AROUND / 4);
    let outline: Vec<_> = lower.chain(upper).collect();
    lathe(&outline, Axis::Z)
}

/// A ring that lies flat.
fn torus() -> (Vec<Vertex>, Vec<u16>) {
    const TUBE: f32 = 0.15;
    let steps = AROUND / 2;
    let outline: Vec<_> = (0..=steps)
        .map(|i| {
            let (s, c) = (TAU * f32::from(i) / f32::from(steps)).sin_cos();
            [RADIUS - TUBE + TUBE * c, TUBE * s]
        })
        .collect();
    lathe(&outline, Axis::Y)
}

/// A cube whose edges and corners are parts of cylinders and balls.
fn rounded_cube() -> (Vec<Vertex>, Vec<u16>) {
    const ROUND: f32 = 0.12;
    const STEPS: u16 = 8;
    // Corners along one side: a quarter circle, the flat part, and a quarter circle.
    let flat = RADIUS - ROUND;
    let line: Vec<f32> = (0..=2 * STEPS + 1)
        .map(|i| {
            let step = |i: u16| (0.25 * PI * f32::from(i) / f32::from(STEPS)).tan();
            if i <= STEPS {
                -flat - ROUND * step(STEPS - i)
            } else {
                flat + ROUND * step(i - STEPS - 1)
            }
        })
        .collect();
    let count = line.len() as u16;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for side in 0..6 {
        let (axis, sign) = (side / 2, if side % 2 == 0 { 1.0 } else { -1.0 });
        let base = vertices.len() as u16;
        for v in &line {
            for u in &line {
                let mut outer = [0.0; 3];
                outer[axis] = sign * RADIUS;
                outer[(axis + 1) % 3] = sign * u;
                outer[(axis + 2) % 3] = *v;
                let inner = outer.map(|x: f32| x.clamp(-flat, flat));
                let out: [f32; 3] = std::array::from_fn(|k| outer[k] - inner[k]);
                let size = out.iter().map(|x| x * x).sum::<f32>().sqrt();
                let [x, y, z] = std::array::from_fn(|k| inner[k] + ROUND * out[k] / size);
                vertices.push(vertex(x, y, z, 0.5 + u, 0.5 - v, WHITE));
            }
        }
        for row in 0..count - 1 {
            for i in 0..count - 1 {
                let a = base + row * count + i;
                let (b, c, d) = (a + 1, a + count, a + count + 1);
                indices.extend([a, b, d, a, d, c]);
            }
        }
    }
    (vertices, indices)
}

/// Outlines as `[radius, height]`. A point that stands twice is a sharp edge.
const VASE: [[f32; 2]; 19] = [
    [0.0, -0.5],
    [0.17, -0.5],
    [0.17, -0.5],
    [0.19, -0.47],
    [0.29, -0.28],
    [0.33, -0.06],
    [0.27, 0.14],
    [0.15, 0.28],
    [0.13, 0.38],
    [0.2, 0.49],
    [0.195, 0.5],
    [0.18, 0.49],
    [0.11, 0.38],
    [0.13, 0.27],
    [0.25, 0.13],
    [0.3, -0.06],
    [0.26, -0.27],
    [0.15, -0.45],
    [0.0, -0.46],
];
const PAWN: [[f32; 2]; 22] = [
    [0.0, -0.5],
    [0.3, -0.5],
    [0.3, -0.5],
    [0.31, -0.46],
    [0.29, -0.4],
    [0.25, -0.38],
    [0.25, -0.38],
    [0.22, -0.33],
    [0.13, -0.2],
    [0.095, 0.02],
    [0.1, 0.09],
    [0.1, 0.09],
    [0.18, 0.12],
    [0.18, 0.15],
    [0.1, 0.18],
    [0.1, 0.18],
    [0.165, 0.25],
    [0.18, 0.32],
    [0.165, 0.39],
    [0.127, 0.447],
    [0.07, 0.486],
    [0.0, 0.5],
];

/// A smooth line through the points (Catmull-Rom).
fn rounded(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    const STEPS: u16 = 6;
    let last = points.len() - 1;
    let mut line = vec![points[0]];
    for i in 0..last {
        let [b, c] = [points[i], points[i + 1]];
        let sharp = |p: [f32; 2], q: [f32; 2]| p == q;
        // At a sharp edge, the line starts straight.
        let before = points[i.saturating_sub(1)];
        let after = points[(i + 2).min(last)];
        let a = if sharp(before, b) { c } else { before };
        let d = if sharp(after, c) { b } else { after };
        let slope = |from: [f32; 2], to: [f32; 2], k: usize, share: f32| share * (to[k] - from[k]);
        for step in 1..=STEPS {
            let t = f32::from(step) / f32::from(STEPS);
            line.push(std::array::from_fn(|k| {
                let m0 = if a == c {
                    slope(b, c, k, 1.0)
                } else {
                    slope(a, c, k, 0.5)
                };
                let m1 = if d == b {
                    slope(b, c, k, 1.0)
                } else {
                    slope(b, d, k, 0.5)
                };
                let (t2, t3) = (t * t, t * t * t);
                let value = (2.0 * t3 - 3.0 * t2 + 1.0) * b[k]
                    + (t3 - 2.0 * t2 + t) * m0
                    + (3.0 * t2 - 2.0 * t3) * c[k]
                    + (t3 - t2) * m1;
                if k == 0 {
                    value.max(0.0)
                } else {
                    value
                }
            }));
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twice the area that the triangles cover, and the volume that they enclose.
    fn area_and_volume((vertices, indices): &(Vec<Vertex>, Vec<u16>)) -> (f32, f32) {
        let at = |i: u16| vertices[i as usize].position;
        let (mut area, mut volume) = (0.0, 0.0);
        for t in indices.chunks(3) {
            let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
            let u: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
            let v: [f32; 3] = std::array::from_fn(|i| c[i] - a[i]);
            let n: [f32; 3] = std::array::from_fn(|i| {
                u[(i + 1) % 3] * v[(i + 2) % 3] - u[(i + 2) % 3] * v[(i + 1) % 3]
            });
            area += n.iter().map(|x| x * x).sum::<f32>().sqrt() / 2.0;
            volume += (0..3).map(|i| a[i] * n[i]).sum::<f32>() / 6.0;
        }
        (area, volume)
    }

    #[test]
    fn capsule_is_a_cylinder_with_two_half_balls() {
        let mesh = capsule_3d();
        let (r, h) = (RADIUS, CAPSULE_HALF_HEIGHT);
        for v in &mesh.0 {
            // Distance to the segment in the middle of the capsule.
            let [x, y, z] = v.position;
            let distance = x.hypot(y).hypot(z - z.clamp(-h, h));
            assert!((distance - r).abs() < 1e-5, "{:?}", v.position);
        }
        let pi = core::f32::consts::PI;
        let (area, volume) = area_and_volume(&mesh);
        let exact_area = 2.0 * pi * r * (2.0 * h) + 4.0 * pi * r * r;
        let exact_volume = pi * r * r * (2.0 * h) + 4.0 / 3.0 * pi * r.powi(3);
        // Flat triangles stay a little inside. The volume is only right without holes, and only
        // positive if all triangles face outward.
        assert!((0.97..1.0).contains(&(area / exact_area)), "{area}");
        assert!((0.97..1.0).contains(&(volume / exact_volume)), "{volume}");
    }

    #[test]
    fn solids_are_closed_and_fit_into_their_boxes() {
        for shape in [
            Primitive3D::Cylinder,
            Primitive3D::Sphere,
            Primitive3D::Cone,
            Primitive3D::Capsule,
            Primitive3D::Tetrahedron,
            Primitive3D::Torus,
            Primitive3D::RoundedCube,
            Primitive3D::Vase,
            Primitive3D::Pawn,
        ] {
            let shape = Primitive::ThreeD(shape);
            let mesh = primitive_mesh(&shape);
            // The surface of a closed body has no direction in sum.
            let at = |i: u16| mesh.0[i as usize].position;
            let mut sum = [0.0_f32; 3];
            for t in mesh.1.chunks(3) {
                let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
                for (i, sum) in sum.iter_mut().enumerate() {
                    let [j, k] = [(i + 1) % 3, (i + 2) % 3];
                    *sum += (b[j] - a[j]) * (c[k] - a[k]) - (b[k] - a[k]) * (c[j] - a[j]);
                }
            }
            assert!(sum.iter().all(|v| v.abs() < 1e-3), "{shape:?}: {sum:?}");
            assert!(area_and_volume(&mesh).1 > 0.02, "{shape:?}");

            let bounds = crate::cull::primitive_aabb(&shape);
            for k in 0..3 {
                let all = || mesh.0.iter().map(|v| v.position[k]);
                let (low, high) = (all().fold(9.0, f32::min), all().fold(-9.0, f32::max));
                assert!((low - bounds.min[k]).abs() < 0.01, "{shape:?}: {low}");
                assert!((high - bounds.max[k]).abs() < 0.01, "{shape:?}: {high}");
            }
        }
    }

    #[test]
    fn curves_have_no_color_of_their_own() {
        let line = Primitive::ThreeD(Primitive3D::LineSegment {
            start: crate::scene::CurvePoint([0.0; 3]),
            end: crate::scene::CurvePoint([1.0, 0.0, 0.0]),
        });
        let (vertices, _) = primitive_mesh(&line);
        assert!(vertices.iter().all(|v| v.color == WHITE));
    }
}
