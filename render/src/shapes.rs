//! Meshes with smooth normals for the shapes of a [`crate::World`].

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};

use crate::backend::{primitive_mesh, Vertex};
use crate::scene::Primitive;
use crate::studio::math::{add, cross, dot, frame, length, scale, sub, unit_or, Vec3};
use crate::studio::{MeshData, MeshVertex};

/// Faces that meet at a smaller angle than this look like one round surface.
const SMOOTH_COSINE: f32 = 0.766;
/// Radius of the tube that shows a curve.
const TUBE_RADIUS: f32 = 0.012;

/// The mesh of a shape. Curves become thin tubes.
#[must_use]
pub fn shape_mesh(shape: &Primitive) -> MeshData {
    let (vertices, indices) = primitive_mesh(shape);
    if shape.is_line_list() {
        let points: Vec<Vec3> = vertices.iter().map(|v| v.position).collect();
        tube(&points, TUBE_RADIUS)
    } else {
        smooth(&vertices, &indices)
    }
}

/// The floor: a round plate with its top at the height 0. One repeat of the textures is one unit.
#[must_use]
pub fn plate_mesh(radius: f32) -> MeshData {
    const SIDES: u32 = 128;
    let depth = 0.04 * radius;
    let mut mesh = MeshData::default();
    let mut corner = |position: Vec3, normal: Vec3, uv: [f32; 2]| {
        mesh.vertices.push(MeshVertex {
            position,
            normal,
            uv,
            color: [1.0; 4],
            ..MeshVertex::default()
        });
    };
    corner([0.0; 3], [0.0, 1.0, 0.0], [0.0; 2]);
    for i in 0..=SIDES {
        let angle = TAU * i as f32 / SIDES as f32;
        let (s, c) = angle.sin_cos();
        let [x, z] = [radius * c, radius * s];
        corner([x, 0.0, z], [0.0, 1.0, 0.0], [x, z]);
        corner([x, 0.0, z], [c, 0.0, s], [angle * radius, 0.0]);
        corner([x, -depth, z], [c, 0.0, s], [angle * radius, depth]);
    }
    for i in 0..SIDES {
        let a = 1 + 3 * i;
        let b = a + 3;
        mesh.indices.extend([0, b, a]);
        mesh.indices
            .extend([a + 1, b + 1, a + 2, b + 1, b + 2, a + 2]);
    }
    mesh
}

/// Triangles without normals become a mesh with normals. They point outward, even if the triangles
/// of a closed shape face inward.
fn smooth(vertices: &[Vertex], indices: &[u16]) -> MeshData {
    struct Face {
        corners: [u16; 3],
        normal: Vec3,
    }
    let at = |i: u16| vertices[i as usize].position;
    let volume: f32 = indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| dot(at(t[0]), cross(at(t[1]), at(t[2]))))
        .sum();
    let faces: Vec<Face> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|t| {
            let corners = if volume < 0.0 {
                [t[0], t[2], t[1]]
            } else {
                [t[0], t[1], t[2]]
            };
            let [a, b, c] = corners.map(at);
            let normal = cross(sub(b, a), sub(c, a));
            (length(normal) > 1e-9).then(|| Face {
                corners,
                normal: unit_or(normal, [0.0, 0.0, 1.0]),
            })
        })
        .collect();

    // Corners at the same place count as one, also at the seams of the textures.
    let place = |i: u16| at(i).map(|v| (v * 1e4).round() as i32);
    let mut around: HashMap<[i32; 3], Vec<(Vec3, f32)>> = HashMap::new();
    for face in &faces {
        for k in 0..3 {
            let [here, next, last] = [k, k + 1, k + 2].map(|j| at(face.corners[j % 3]));
            let along = |to: Vec3| unit_or(sub(to, here), [1.0, 0.0, 0.0]);
            let angle = dot(along(next), along(last)).clamp(-1.0, 1.0).acos();
            let entry = around.entry(place(face.corners[k])).or_default();
            entry.push((face.normal, angle));
        }
    }

    let mut mesh = MeshData::default();
    let mut known: HashMap<(u16, [i32; 3]), u32> = HashMap::new();
    for face in &faces {
        for index in face.corners {
            let sum = around[&place(index)]
                .iter()
                .filter(|(normal, _)| dot(*normal, face.normal) > SMOOTH_COSINE)
                .fold([0.0; 3], |sum, (normal, angle)| {
                    add(sum, scale(*normal, *angle))
                });
            let normal = unit_or(sum, face.normal);
            let key = (index, normal.map(|v| (v * 1e3).round() as i32));
            let number = *known.entry(key).or_insert_with(|| {
                let vertex = &vertices[index as usize];
                mesh.vertices.push(MeshVertex {
                    position: vertex.position,
                    normal,
                    tangent: [0.0; 4],
                    uv: vertex.uv,
                    color: vertex.color,
                });
                mesh.vertices.len() as u32 - 1
            });
            mesh.indices.push(number);
        }
    }
    mesh
}

/// A round tube along the points, with half a ball at each end.
fn tube(points: &[Vec3], radius: f32) -> MeshData {
    const SIDES: u32 = 12;
    const CAP: u32 = 4;
    struct Ring {
        middle: Vec3,
        along: Vec3,
        /// Angle between the way back and the normals: 90° on the side of the tube.
        tilt: f32,
    }
    let last = points.len() - 1;
    let along = |i: usize| {
        let way = sub(points[(i + 1).min(last)], points[i.saturating_sub(1)]);
        unit_or(way, [1.0, 0.0, 0.0])
    };
    let cap = |i: usize, tilt: f32| {
        let along = along(i);
        Ring {
            middle: sub(points[i], scale(along, radius * tilt.cos())),
            along,
            tilt,
        }
    };
    let step = |k: u32| FRAC_PI_2 * k as f32 / CAP as f32;
    let mut rings: Vec<Ring> = (0..CAP).map(|k| cap(0, step(k))).collect();
    rings.extend((0..=last).map(|i| cap(i, FRAC_PI_2)));
    rings.extend((1..=CAP).map(|k| cap(last, FRAC_PI_2 + step(k))));

    let mut mesh = MeshData::default();
    let mut up = frame(rings[0].along, [0.0, 1.0, 0.0]).1;
    for (row, ring) in rings.iter().enumerate() {
        // The frame turns as little as possible from ring to ring.
        let flat = sub(up, scale(ring.along, dot(up, ring.along)));
        up = unit_or(flat, frame(ring.along, [0.0, 1.0, 0.0]).1);
        let side = cross(ring.along, up);
        for i in 0..=SIDES {
            let share = i as f32 / SIDES as f32;
            let (s, c) = (TAU * share).sin_cos();
            let out = add(scale(up, c), scale(side, s));
            let (sine, cosine) = ring.tilt.sin_cos();
            mesh.vertices.push(MeshVertex {
                position: add(ring.middle, scale(out, radius * sine)),
                normal: sub(scale(out, sine), scale(ring.along, cosine)),
                tangent: [0.0; 4],
                uv: [row as f32 / (rings.len() - 1) as f32, share],
                color: [1.0; 4],
            });
        }
    }
    for row in 0..rings.len() as u32 - 1 {
        for i in 0..SIDES {
            let a = row * (SIDES + 1) + i;
            let b = a + SIDES + 1;
            mesh.indices.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{CurvePoint, Primitive3D};

    #[test]
    fn balls_are_round_and_cubes_have_edges() {
        let ball = shape_mesh(&Primitive::ThreeD(Primitive3D::Sphere));
        for v in &ball.vertices {
            let exact = unit_or(v.position, [0.0; 3]);
            assert!(dot(v.normal, exact) > 0.999, "{:?}", v.position);
        }
        let cube = shape_mesh(&Primitive::ThreeD(Primitive3D::Cube));
        assert_eq!(cube.vertices.len(), 24);
        for v in &cube.vertices {
            assert!(dot(v.normal, v.position) > 0.49, "{:?}", v.normal);
            assert!(v.normal.iter().any(|x| x.abs() > 0.999), "{:?}", v.normal);
        }
    }

    #[test]
    fn a_tube_stays_at_its_curve() {
        let point = |x, y| CurvePoint([x, y, 0.0]);
        let control_points = [
            point(0.0, 0.0),
            point(0.0, 1.0),
            point(1.0, 1.0),
            point(1.0, 0.0),
        ];
        let curve = Primitive::ThreeD(Primitive3D::Bezier { control_points });
        let (line, _) = primitive_mesh(&curve);
        let mesh = shape_mesh(&curve);
        for v in &mesh.vertices {
            let distance = |p: &Vertex| length(sub(p.position, v.position));
            let nearest = line.iter().map(distance).fold(f32::MAX, f32::min);
            assert!(
                (nearest - TUBE_RADIUS).abs() < 1e-4,
                "{nearest} at {:?}",
                v.position
            );
            assert!((length(v.normal) - 1.0).abs() < 1e-4);
        }
        // All triangles face outward, like their normals.
        for t in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize]);
            let face = cross(sub(b.position, a.position), sub(c.position, a.position));
            assert!(dot(face, add(add(a.normal, b.normal), c.normal)) > -1e-9);
        }
    }
}
