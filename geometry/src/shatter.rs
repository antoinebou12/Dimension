//! Breaks a solid into pieces: one piece for each of a few points, with all places that are nearer
//! to it than to the others. These are the cells of a Voronoi diagram, cut out plane by plane.

use crate::hash::FastMap;
use crate::vec3::{add, area_normal, dot, length, lerp, scale, sub};
use crate::{split_by_plane, GeometryError, InsideTest, TriMesh};

/// The part of a solid that belongs to one point.
#[derive(Debug, Clone)]
pub struct Cell {
    /// Its surface. It can have several loose parts if the solid is not convex.
    pub mesh: TriMesh,
    /// Unit normal and offset of the planes around the cell. The cell is behind all of them.
    pub planes: Vec<([f32; 3], f32)>,
}

/// Points inside of a closed mesh, always the same ones for a `seed`.
///
/// They lie closer together around `hit`, so a blow there leaves small pieces near it and large
/// ones farther away. A thin mesh can have fewer points than asked for.
#[must_use]
pub fn break_points(
    mesh: &TriMesh,
    count: usize,
    seed: u32,
    hit: Option<[f32; 3]>,
) -> Vec<[f32; 3]> {
    let Some(bounds) = mesh.bounds() else {
        return Vec::new();
    };
    let mut state = u64::from(seed).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x2545_f491_4f6c_dd1d;
    let mut random = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 40) as f32 / (1_u32 << 24) as f32
    };
    let inside = InsideTest::new(mesh);
    let mut found = Vec::with_capacity(count);
    for _ in 0..200 * count {
        let mut p = [0, 1, 2].map(|k| bounds.min[k] + (bounds.max[k] - bounds.min[k]) * random());
        if let Some(hit) = hit {
            let share = 0.15 + 0.85 * random();
            p = [0, 1, 2].map(|k| hit[k] + share * (p[k] - hit[k]));
        }
        if inside.contains(p) {
            found.push(p);
            if found.len() == count {
                break;
            }
        }
    }
    found
}

/// Cuts a closed mesh into the cells around `points`. Empty cells are left out.
///
/// # Errors
/// Returns the errors of [`split_by_plane`].
///
/// # Examples
///
/// ```
/// use geometry::{break_points, shatter, TriMesh};
/// let cube = TriMesh::cuboid([1.0; 3]);
/// let points = break_points(&cube, 6, 1, Some([0.0, -1.0, 0.0]));
/// let cells = shatter(&cube, &points).unwrap();
/// let volume: f32 = cells.iter().map(|cell| cell.mesh.volume()).sum();
/// assert_eq!(cells.len(), 6);
/// assert!((volume - 8.0).abs() < 1e-3);
/// ```
pub fn shatter(mesh: &TriMesh, points: &[[f32; 3]]) -> Result<Vec<Cell>, GeometryError> {
    let mut cells = Vec::with_capacity(points.len());
    for (i, point) in points.iter().enumerate() {
        let others = points.iter().enumerate().filter(|(k, _)| *k != i);
        let mut others: Vec<_> = others
            .map(|(_, other)| (length(sub(*other, *point)), other))
            .filter(|(far, _)| *far > 0.0)
            .collect();
        // Near points cut away the most, and later cuts are faster on what is left.
        others.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut cell = Cell {
            mesh: mesh.clone(),
            planes: Vec::new(),
        };
        for (far, other) in others {
            // A plane beyond the farthest corner cuts nothing, and neither do all later ones.
            let reach = |p: &[f32; 3]| length(sub(*p, *point));
            if cell.mesh.positions.iter().map(reach).fold(0.0, f32::max) < 0.5 * far {
                break;
            }
            let normal = sub(*other, *point).map(|v| v / far);
            let offset = dot(normal, [0, 1, 2].map(|k| 0.5 * (point[k] + other[k])));
            cell.mesh = match clip(&cell.mesh, normal, offset) {
                Some(behind) => behind,
                None => split_by_plane(&cell.mesh, normal, offset)?[1].clone(),
            };
            cell.planes.push((normal, offset));
            if cell.mesh.indices.is_empty() {
                break;
            }
        }
        if !cell.mesh.indices.is_empty() {
            cells.push(cell);
        }
    }
    Ok(cells)
}

/// What is behind a plane, for a cut face that all its corners can be seen from the middle of. That
/// is so for nearly every cut of a break, and takes a hundredth of the time of an exact one.
fn clip(mesh: &TriMesh, normal: [f32; 3], offset: f32) -> Option<TriMesh> {
    let heights: Vec<f32> = mesh
        .positions
        .iter()
        .map(|p| dot(normal, *p) - offset)
        .collect();
    let reach = heights.iter().fold(0.0_f32, |most, h| most.max(h.abs()));
    let near = 1e-5 * reach;
    let ahead = |i: u32| heights[i as usize] > near;

    let mut positions = mesh.positions.clone();
    let mut indices = Vec::with_capacity(mesh.indices.len());
    let mut crossings: FastMap<(u32, u32), u32> = FastMap::default();
    let mut cross = |a: u32, b: u32| {
        // The corner that stays may lie in the plane. Then it is the crossing itself.
        let stays = if ahead(a) { b } else { a };
        if heights[stays as usize] >= -near {
            return stays;
        }
        let (a, b) = (a.min(b), a.max(b));
        *crossings.entry((a, b)).or_insert_with(|| {
            let [from, to] = [a, b].map(|i| heights[i as usize]);
            let [p, q] = [a, b].map(|i| mesh.positions[i as usize]);
            positions.push(lerp(p, q, from / (from - to)));
            positions.len() as u32 - 1
        })
    };
    // From each corner of the cut face to the next one.
    let mut next: FastMap<u32, u32> = FastMap::default();
    for t in &mesh.indices {
        let count = t.iter().filter(|i| ahead(**i)).count();
        if count == 0 {
            indices.push(*t);
        }
        if count == 0 || count == 3 {
            continue;
        }
        // Turned so that the corner on its own side comes first.
        let lone = (0..3).find(|k| ahead(t[*k]) == (count == 1))?;
        let [a, b, c] = [t[lone], t[(lone + 1) % 3], t[(lone + 2) % 3]];
        let (ab, ca) = (cross(a, b), cross(c, a));
        let mut keep = |t: [u32; 3]| {
            if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                indices.push(t);
            }
        };
        let (from, to) = if count == 1 {
            keep([ab, b, c]);
            keep([ab, c, ca]);
            (ab, ca)
        } else {
            keep([a, ab, ca]);
            (ca, ab)
        };
        if from != to && next.insert(from, to).is_some() {
            return None;
        }
    }

    while let Some(start) = next.keys().min().copied() {
        let mut ring = vec![start];
        let mut at = next.remove(&start)?;
        while at != start {
            ring.push(at);
            at = next.remove(&at)?;
        }
        let point = |i: u32| positions[i as usize];
        let sum = ring.iter().fold([0.0; 3], |s, i| add(s, point(*i)));
        let middle = scale(sum, 1.0 / ring.len() as f32);
        let ends = ring.iter().zip(ring.iter().cycle().skip(1));
        let faces: Vec<[u32; 3]> = ends
            .map(|(a, b)| [*a, *b, positions.len() as u32])
            .collect();
        let sees = |t: &[u32; 3]| {
            let face = area_normal([point(t[0]), point(t[1]), middle]);
            dot(face, normal) > -1e-7 * reach * reach
        };
        if ring.len() < 3 || !faces.iter().all(sees) {
            return None;
        }
        positions.push(middle);
        indices.extend(faces);
    }
    let mut numbers = vec![u32::MAX; positions.len()];
    let mut used = Vec::new();
    for i in indices.iter_mut().flatten() {
        let number = &mut numbers[*i as usize];
        if *number == u32::MAX {
            *number = used.len() as u32;
            used.push(positions[*i as usize]);
        }
        *i = *number;
    }
    Some(TriMesh {
        positions: used,
        indices,
        normals: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_solid_breaks_into_closed_pieces_that_fill_it() {
        for (name, mesh) in [
            ("box", TriMesh::cuboid([1.0, 0.02, 0.8])),
            ("ball", TriMesh::icosphere(0.5, 3)),
            ("ring", TriMesh::torus(0.5, 0.2, 32, 16)),
        ] {
            for seed in 0..6 {
                let hit = mesh.positions[7 * seed as usize % mesh.positions.len()];
                let points = break_points(&mesh, 14, seed, Some(hit));
                let cells = shatter(&mesh, &points).unwrap();
                let volume: f32 = cells.iter().map(|c| c.mesh.volume()).sum();
                assert!(
                    (volume / mesh.volume() - 1.0).abs() < 1e-3,
                    "{name} {seed}: {volume}"
                );
                assert!(cells.iter().all(|c| c.mesh.is_closed()), "{name} {seed}");
            }
        }
    }
}
