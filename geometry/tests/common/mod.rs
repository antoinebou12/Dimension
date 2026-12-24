//! Shared by the tests.
#![allow(dead_code)]

use geometry::TriMesh;

/// Unevenness that is the same on every run, from -1 to 1.
pub fn noise(i: usize) -> f32 {
    let x = (i as u32).wrapping_mul(2_654_435_761) ^ 0x9e37_79b9;
    let x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    ((x ^ (x >> 13)) % 20_001) as f32 / 10_000.0 - 1.0
}

/// A ball whose surface goes in and out by up to `amount`.
pub fn rough_ball(subdivisions: u32, amount: f32) -> TriMesh {
    let mut i = 0;
    TriMesh::icosphere(1.0, subdivisions).map_positions(|p| {
        i += 1;
        p.map(|v| v * (1.0 + amount * noise(i)))
    })
}

/// Standard deviation of the distance to the origin, divided by its mean.
pub fn roughness(mesh: &TriMesh) -> f32 {
    let r: Vec<f32> = mesh
        .positions
        .iter()
        .map(|p| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt())
        .collect();
    let mean = r.iter().sum::<f32>() / r.len() as f32;
    let spread = r.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / r.len() as f32;
    spread.sqrt() / mean
}

pub fn moved(mesh: &TriMesh, by: [f32; 3]) -> TriMesh {
    mesh.map_positions(|p| [p[0] + by[0], p[1] + by[1], p[2] + by[2]])
}

pub fn assert_near(what: &str, value: f32, want: f32, tolerance: f32) {
    assert!(
        (value - want).abs() <= tolerance,
        "{what}: {value} is not {want} ± {tolerance}"
    );
}

/// Smallest angle of each triangle, in degrees.
pub fn smallest_angles(mesh: &TriMesh) -> Vec<f32> {
    (0..mesh.num_triangles())
        .map(|i| {
            let t = mesh.triangle(i);
            (0..3)
                .map(|k| {
                    let [a, b, c] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
                    let u: Vec<f32> = (0..3).map(|j| b[j] - a[j]).collect();
                    let v: Vec<f32> = (0..3).map(|j| c[j] - a[j]).collect();
                    let dot =
                        |p: &[f32], q: &[f32]| p.iter().zip(q).map(|(x, y)| x * y).sum::<f32>();
                    (dot(&u, &v) / (dot(&u, &u) * dot(&v, &v)).sqrt())
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees()
                })
                .fold(180.0, f32::min)
        })
        .collect()
}

pub fn edge_lengths(mesh: &TriMesh) -> Vec<f32> {
    (0..mesh.num_triangles())
        .flat_map(|i| {
            let t = mesh.triangle(i);
            [(0, 1), (1, 2), (2, 0)].map(|(a, b): (usize, usize)| {
                (0..3)
                    .map(|k| (t[a][k] - t[b][k]).powi(2))
                    .sum::<f32>()
                    .sqrt()
            })
        })
        .collect()
}
