//! Closed meshes of simple shapes around the origin, with faces that point outward.

use crate::vec3::{cross, distance, dot, lerp, normalize, scale, sub};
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

    /// Box with a grid of `cells` × `cells` squares on each side.
    ///
    /// Every side has its own vertices, so that it can be drawn flat. [`welded`](Self::welded)
    /// joins them to a closed mesh.
    #[must_use]
    pub fn cuboid_grid(half: [f32; 3], cells: u32) -> Self {
        let cells = cells.max(1);
        let mut mesh = Self::new();
        for side in 0..6 {
            let (axis, sign) = (side / 2, if side % 2 == 0 { 1.0 } else { -1.0 });
            let (right, up) = ((axis + 1) % 3, (axis + 2) % 3);
            // The same numbers from both ends, so that the points of two sides meet exactly.
            let along = |k: u32| (2.0 * k as f32 - cells as f32) / cells as f32;
            let first = mesh.positions.len() as u32;
            for i in 0..=cells {
                for j in 0..=cells {
                    let mut p = [0.0; 3];
                    p[axis] = half[axis] * sign;
                    p[right] = sign * (half[right] * along(i));
                    p[up] = half[up] * along(j);
                    mesh.positions.push(p);
                }
            }
            mesh.add_grid(cells, cells, |i, j| first + i * (cells + 1) + j);
        }
        mesh
    }

    /// Band around the Y axis that turns over while it goes around, `half_turns` times by half a
    /// turn. One half turn makes the band of Möbius, which has only one side.
    ///
    /// `radius` is the distance from the axis to the middle of the band, and `half_width` the
    /// distance from there to its border.
    #[must_use]
    pub fn twisted_band(
        radius: f32,
        half_width: f32,
        half_turns: u32,
        along: u32,
        across: u32,
    ) -> Self {
        let (along, across) = (along.max(3), across.max(1));
        let mut mesh = Self::new();
        for i in 0..along {
            let t = TAU * i as f32 / along as f32;
            let (sin, cos) = (0.5 * half_turns as f32 * t).sin_cos();
            for j in 0..=across {
                let s = half_width * (2.0 * j as f32 / across as f32 - 1.0);
                let far = radius + s * sin;
                mesh.positions.push([far * t.cos(), s * cos, far * t.sin()]);
            }
        }
        mesh.add_grid(along, across, |i, j| {
            // After a full round, an odd number of half turns has swapped both borders.
            let swapped = i == along && half_turns % 2 == 1;
            (i % along) * (across + 1) + if swapped { across - j } else { j }
        });
        mesh
    }

    /// Tube along a trefoil, the simplest knot, with triangles whose edges are about `edge` long.
    ///
    /// The knot winds around a ring of the radius 2 · `size` in the plane z = 0, and `radius` is the
    /// radius of the tube. It touches itself if `radius` is more than about 0.8 · `size`.
    #[must_use]
    pub fn trefoil(size: f32, radius: f32, edge: f32) -> Self {
        let line = |t: f32| {
            let far = 2.0 + (3.0 * t).cos();
            let point = [
                far * (2.0 * t).cos(),
                far * (2.0 * t).sin(),
                (3.0 * t).sin(),
            ];
            scale(point, size)
        };
        let around = ((TAU * radius / edge) as u32).max(3);
        let turn = |i: u32, count: u32| TAU * i as f32 / count as f32;
        let length: f32 = (0..600)
            .map(|i| distance(line(turn(i, 600)), line(turn(i + 1, 600))))
            .sum();
        // Rows of even triangles are closer to each other than the points in a row.
        let along = ((length / (0.87 * edge)) as u32).max(8) & !1;
        let mut mesh = Self::new();
        for i in 0..along {
            let t = turn(i, along);
            let (sin, cos) = (2.0 * t).sin_cos();
            let (sin_3, cos_3) = (3.0 * t).sin_cos();
            let far = 2.0 + cos_3;
            let tangent = normalize([
                -3.0 * sin_3 * cos - 2.0 * far * sin,
                -3.0 * sin_3 * sin + 2.0 * far * cos,
                3.0 * cos_3,
            ]);
            // The knot runs around a ring. Away from its middle line is never along the knot.
            let out = [cos_3 * cos, cos_3 * sin, sin_3];
            let out = normalize(sub(out, scale(tangent, dot(out, tangent))));
            let side = cross(tangent, out);
            let middle = line(t);
            for j in 0..around {
                // Every second row is turned by half a step.
                let (sin, cos) =
                    (TAU * (j as f32 + 0.5 * (i % 2) as f32) / around as f32).sin_cos();
                mesh.positions
                    .push([0, 1, 2].map(|k| middle[k] + radius * (cos * out[k] + sin * side[k])));
                let at = |i: u32, j: u32| (i % along) * around + j % around;
                let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1));
                mesh.indices.extend(if i % 2 == 0 {
                    [[a, b, c], [b, d, c]]
                } else {
                    [[a, d, c], [a, b, d]]
                });
            }
        }
        mesh
    }

    /// Two triangles for each square of a grid whose corner in row `i` and column `j` is the vertex
    /// `at(i, j)`.
    fn add_grid(&mut self, rows: u32, columns: u32, at: impl Fn(u32, u32) -> u32) {
        for i in 0..rows {
            for j in 0..columns {
                let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                self.indices.extend([[a, b, c], [a, c, d]]);
            }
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
        let (size, radius) = (0.36_f32, 0.22_f32);
        for edge in [0.3, 0.1, 0.05] {
            let knot = TriMesh::trefoil(size, radius, edge);
            assert_eq!(knot.open_edges(), 0, "{edge}");
            let lengths = knot.edge_lengths();
            let mean = lengths.iter().sum::<f32>() / lengths.len() as f32;
            assert!((0.6..1.4).contains(&(mean / edge)), "{edge}: {mean}");
            // Every vertex is one radius away from the middle line of the tube.
            let line = |i: u32| {
                let t = TAU * i as f32 / 4000.0;
                let far = size * (2.0 + (3.0 * t).cos());
                [
                    far * (2.0 * t).cos(),
                    far * (2.0 * t).sin(),
                    size * (3.0 * t).sin(),
                ]
            };
            for p in knot.positions.iter().step_by(7) {
                let near = (0..4000).map(|i| distance(line(i), *p));
                let near = near.fold(f32::MAX, f32::min);
                assert!((near - radius).abs() < 1e-3, "{edge}: {near}");
            }
        }
        assert_eq!(TriMesh::icosphere(1.0, 0).num_triangles(), 20);
        assert_eq!(TriMesh::icosphere(1.0, 2).num_vertices(), 162);
    }

    #[test]
    fn a_box_with_a_grid_is_a_box() {
        for cells in [1, 3, 7, 10] {
            let mesh = TriMesh::cuboid_grid([0.5, 1.0, 1.5], cells);
            assert_eq!(mesh.num_vertices() as u32, 6 * (cells + 1).pow(2));
            let whole = mesh.welded();
            assert_eq!(whole.open_edges(), 0);
            assert!((whole.volume() - 6.0).abs() < 1e-5, "{}", whole.volume());
        }
    }

    #[test]
    fn an_odd_number_of_half_turns_leaves_one_side_and_one_border() {
        for half_turns in 0..5 {
            let band = TriMesh::twisted_band(1.0, 0.3, half_turns, 40, 2);
            let found = crate::topology::Topology::of(&band).unwrap();
            let even = half_turns % 2 == 0;
            assert_eq!(found.two_sided, even, "{half_turns}");
            assert_eq!(found.borders, if even { 2 } else { 1 }, "{half_turns}");
        }
    }
}
