//! Measures that tell how even the triangles of a mesh are, and how smooth its surface is.

use crate::vec3::{area_normal, distance, dot, normalize};
use crate::{HalfEdgeMesh, TriMesh};

impl TriMesh {
    /// Length of each edge between two triangles of a closed mesh.
    ///
    /// An edge on a border only counts if its triangle runs along it from the smaller index to the
    /// larger one.
    #[must_use]
    pub fn edge_lengths(&self) -> Vec<f32> {
        let sides = self.indices.iter();
        let sides = sides.flat_map(|&[a, b, c]| [[a, b], [b, c], [c, a]]);
        // Each edge appears once in each direction.
        sides
            .filter(|[a, b]| a < b)
            .map(|side| side.map(|v| self.positions[v as usize]))
            .map(|[p, q]| distance(p, q))
            .collect()
    }

    /// Smallest angle of each triangle, in radians. A third of π (60°) is the best possible.
    ///
    /// # Examples
    ///
    /// ```
    /// use geometry::TriMesh;
    /// // Half of a square has two angles of 45°.
    /// let angles = TriMesh::cuboid([1.0; 3]).smallest_angles();
    /// assert!(angles.iter().all(|a| (a.to_degrees() - 45.0).abs() < 1e-3));
    /// ```
    #[must_use]
    pub fn smallest_angles(&self) -> Vec<f32> {
        let smallest = |i: usize| {
            let t = self.triangle(i);
            let side = |k: usize| distance(t[(k + 1) % 3], t[(k + 2) % 3]);
            let angle = |k: usize| {
                let (a, b, c) = (side(k), side((k + 1) % 3), side((k + 2) % 3));
                let cos = (b * b + c * c - a * a) / (2.0 * b * c);
                cos.clamp(-1.0, 1.0).acos()
            };
            (0..3).map(angle).fold(std::f32::consts::PI, f32::min)
        };
        (0..self.num_triangles()).map(smallest).collect()
    }

    /// The mesh with every vertex moved by a random amount up to `size` along each axis.
    ///
    /// The same `seed` always gives the same bumps. This is made for tests of
    /// [smoothing](crate::smooth), and not for statistics.
    #[must_use]
    pub fn with_noise(&self, size: f32, seed: u32) -> Self {
        let mut state = seed;
        let mut random = || {
            // A linear congruential generator.
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 23) as f32 - 1.0
        };
        self.map_positions(|p| p.map(|v| v + size * random()))
    }
}

impl HalfEdgeMesh {
    /// Average angle between the faces of two neighbors, in radians. Bumps make it large, and a flat
    /// surface has 0.
    #[must_use]
    pub fn roughness(&self) -> f32 {
        let normal = |face: usize| normalize(area_normal(self.face_positions(face)));
        let (mut sum, mut count) = (0.0, 0);
        for (h, edge) in self.half_edges.iter().enumerate() {
            if let Some(twin) = edge.twin.filter(|twin| h < *twin) {
                // Face f has the half-edges 3f to 3f + 2.
                let cos = dot(normal(h / 3), normal(twin / 3));
                sum += cos.clamp(-1.0, 1.0).acos();
                count += 1;
            }
        }
        sum / count.max(1) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_has_known_edges_angles_and_folds() {
        let cube = TriMesh::cuboid([0.5; 3]);
        let lengths = cube.edge_lengths();
        assert_eq!(lengths.len(), 12 + 6);
        let sum: f32 = lengths.iter().sum();
        assert!((sum - (12.0 + 6.0 * 2.0_f32.sqrt())).abs() < 1e-4, "{sum}");
        // 12 of the 18 edges have a right angle, and the diagonals of the sides are flat.
        let rough = HalfEdgeMesh::from_tri_mesh(&cube).unwrap().roughness();
        assert!((rough.to_degrees() - 60.0).abs() < 1e-2, "{rough}");
    }

    #[test]
    fn noise_is_small_rough_and_always_the_same() {
        let ball = TriMesh::icosphere(1.0, 3);
        let noisy = ball.with_noise(0.02, 1);
        assert_eq!(noisy, ball.with_noise(0.02, 1));
        assert_ne!(noisy, ball.with_noise(0.02, 2));
        let moved = ball.positions.iter().zip(&noisy.positions);
        let moves = moved.flat_map(|(p, q)| [0, 1, 2].map(|k| q[k] - p[k]));
        let (low, high) = moves.fold((0.0_f32, 0.0_f32), |(a, b), v| (a.min(v), b.max(v)));
        assert!((-0.0201..-0.015).contains(&low) && (0.015..0.0201).contains(&high));
        let rough = |mesh| HalfEdgeMesh::from_tri_mesh(mesh).unwrap().roughness();
        assert!(rough(&noisy) > 1.2 * rough(&ball));
    }
}
