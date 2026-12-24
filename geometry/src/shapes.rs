//! Closed meshes of simple shapes around the origin, with faces that point outward.

use crate::vec3::{lerp, normalize, scale};
use crate::TriMesh;
use std::collections::HashMap;
use std::f32::consts::TAU;

impl TriMesh {
    /// Box with the given half sizes: 8 vertices and 12 triangles.
    #[must_use]
    pub fn cuboid(half: [f32; 3]) -> Self {
        let positions = (0..8)
            .map(|i| [0, 1, 2].map(|k| if i >> k & 1 == 1 { half[k] } else { -half[k] }))
            .collect();
        let indices = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ]
        .into_iter()
        .flat_map(|[a, b, c, d]| [[a, b, c], [a, c, d]])
        .collect();
        Self {
            positions,
            indices,
            normals: None,
        }
    }

    /// Ball made of an icosahedron whose triangles are split into four, `subdivisions` times.
    #[must_use]
    pub fn icosphere(radius: f32, subdivisions: u32) -> Self {
        let g = 0.5 * (1.0 + 5.0_f32.sqrt());
        let mut points: Vec<[f32; 3]> = Vec::new();
        for [i, j, k] in [[0, 1, 2], [1, 2, 0], [2, 0, 1]] {
            for (s, t) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let mut p = [0.0; 3];
                (p[i], p[j], p[k]) = (0.0, s, t * g);
                points.push(normalize(p));
            }
        }
        // The faces are the triples of vertices that are all one edge apart.
        let near = |a: usize, b: usize| crate::vec3::dot(points[a], points[b]) > 0.4;
        let mut indices = Vec::new();
        for a in 0..12 {
            for b in a + 1..12 {
                for c in b + 1..12 {
                    if near(a, b) && near(b, c) && near(a, c) {
                        let out = crate::vec3::area_normal([points[a], points[b], points[c]]);
                        let [a32, b32, c32] = [a, b, c].map(|i| i as u32);
                        indices.push(if crate::vec3::dot(out, points[a]) > 0.0 {
                            [a32, b32, c32]
                        } else {
                            [a32, c32, b32]
                        });
                    }
                }
            }
        }
        for _ in 0..subdivisions {
            let mut middle: HashMap<(u32, u32), u32> = HashMap::new();
            let mut half = |a: u32, b: u32, points: &mut Vec<[f32; 3]>| {
                *middle.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    points.push(normalize(lerp(points[a as usize], points[b as usize], 0.5)));
                    points.len() as u32 - 1
                })
            };
            indices = indices
                .iter()
                .flat_map(|&[a, b, c]| {
                    let [ab, bc, ca] =
                        [(a, b), (b, c), (c, a)].map(|(p, q)| half(p, q, &mut points));
                    [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
                })
                .collect();
        }
        Self {
            positions: points.into_iter().map(|p| scale(p, radius)).collect(),
            indices,
            normals: None,
        }
    }

    /// Ring around the Y axis: `major` is the distance from the axis to the middle of the tube and
    /// `minor` the radius of the tube.
    #[must_use]
    pub fn torus(major: f32, minor: f32, around: u32, tube: u32) -> Self {
        let (around, tube) = (around.max(3), tube.max(3));
        let mut positions = Vec::with_capacity((around * tube) as usize);
        let mut indices = Vec::with_capacity(2 * (around * tube) as usize);
        for i in 0..around {
            let (sin_u, cos_u) = (TAU * i as f32 / around as f32).sin_cos();
            for j in 0..tube {
                let (sin_v, cos_v) = (TAU * j as f32 / tube as f32).sin_cos();
                let r = major + minor * cos_v;
                positions.push([r * cos_u, minor * sin_v, r * sin_u]);
                let at = |i: u32, j: u32| (i % around) * tube + j % tube;
                let [a, b, c, d] = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
                indices.extend([[a, b, c], [a, c, d]]);
            }
        }
        Self {
            positions,
            indices,
            normals: None,
        }
    }

    /// Upright cylinder with flat ends and `sides` corners around.
    #[must_use]
    pub fn cylinder(radius: f32, half_height: f32, sides: u32) -> Self {
        let sides = sides.max(3);
        let mut positions = vec![[0.0, -half_height, 0.0], [0.0, half_height, 0.0]];
        let mut indices = Vec::with_capacity(4 * sides as usize);
        for i in 0..sides {
            let (sin, cos) = (TAU * i as f32 / sides as f32).sin_cos();
            positions.push([radius * cos, -half_height, radius * sin]);
            positions.push([radius * cos, half_height, radius * sin]);
            let [low, high] = [2 + 2 * i, 3 + 2 * i];
            let [next_low, next_high] = [2 + 2 * ((i + 1) % sides), 3 + 2 * ((i + 1) % sides)];
            indices.extend([
                [0, low, next_low],
                [1, next_high, high],
                [low, high, next_high],
                [low, next_high, next_low],
            ]);
        }
        Self {
            positions,
            indices,
            normals: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn shapes_are_closed_and_have_the_right_volume() {
        let cases = [
            ("box", TriMesh::cuboid([0.5, 1.0, 1.5]), 6.0, 1e-5),
            ("ball", TriMesh::icosphere(1.0, 4), 4.0 / 3.0 * PI, 5e-3),
            (
                "ring",
                TriMesh::torus(1.0, 0.25, 96, 48),
                2.0 * PI * PI * 0.0625,
                5e-3,
            ),
            ("cylinder", TriMesh::cylinder(0.5, 1.0, 128), 0.5 * PI, 1e-3),
        ];
        for (name, mesh, volume, tolerance) in cases {
            assert_eq!(mesh.open_edges(), 0, "{name}");
            let error = (mesh.volume() - volume).abs() / volume;
            assert!(error < tolerance, "{name}: {} vs {volume}", mesh.volume());
        }
        assert_eq!(TriMesh::icosphere(1.0, 0).num_triangles(), 20);
        assert_eq!(TriMesh::icosphere(1.0, 2).num_vertices(), 162);
    }
}
