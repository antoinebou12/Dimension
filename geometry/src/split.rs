//! Cuts a solid along a plane, and takes a solid apart into its loose parts.
//!
//! A flat cut is a [`CsgCut`] with a box as the blade. One face of the box lies in the plane, so
//! what is inside of the box is in front of the plane. The cut faces are closed that way, also
//! where they have holes.

use crate::csg::{CsgCut, CsgOp};
use crate::hash::FastMap;
use crate::vec3::{cross, dot, length};
use crate::{GeometryError, InsideTest, TriMesh};

/// Cuts a closed mesh along the plane of all points `p` with `normal · p = offset`.
///
/// Returns what is in front of the plane, on the side of the normal, and what is behind it. Both
/// are closed. If the plane misses the mesh or only touches it, one of them is empty.
///
/// # Errors
/// Returns `GeometryError::InvalidParameter` for a normal without a direction, and the errors of
/// [`CsgCut::new`].
///
/// # Examples
///
/// ```
/// use geometry::{split_by_plane, TriMesh};
/// let cube = TriMesh::cuboid([1.0; 3]);
/// let [front, behind] = split_by_plane(&cube, [0.0, 1.0, 0.0], 0.5).unwrap();
/// assert!((front.volume() - 2.0).abs() < 1e-4);
/// assert!((behind.volume() - 6.0).abs() < 1e-4);
/// assert!(front.is_closed() && behind.is_closed());
/// ```
pub fn split_by_plane(
    mesh: &TriMesh,
    normal: [f32; 3],
    offset: f32,
) -> Result<[TriMesh; 2], GeometryError> {
    let size = length(normal);
    if !(size.is_finite() && size > 0.0 && offset.is_finite()) {
        return Err(GeometryError::InvalidParameter(
            "a plane needs a normal with a direction and a finite offset".to_string(),
        ));
    }
    let (n, offset) = (normal.map(|v| v / size), offset / size);
    let bounds = mesh.bounds().ok_or(GeometryError::EmptyInput)?;
    let middle = [0, 1, 2].map(|k| 0.5 * (bounds.min[k] + bounds.max[k]));
    let reach = length([0, 1, 2].map(|k| 0.5 * (bounds.max[k] - bounds.min[k])));

    // Farthest vertices on both sides. A cut that only scratches the surface is no cut.
    let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
    for p in &mesh.positions {
        let height = dot(n, *p) - offset;
        (low, high) = (low.min(height), high.max(height));
    }
    let scratch = 1e-4 * reach;
    if low >= -scratch {
        return Ok([mesh.clone(), TriMesh::new()]);
    }
    if high <= scratch {
        return Ok([TriMesh::new(), mesh.clone()]);
    }

    let axis = if n[0].abs() < 0.8 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = cross(n, axis);
    let u = u.map(|v| v / length(u));
    let v = cross(n, u);
    // Just large enough to hold everything in front: the middle is at most `reach` away.
    let half = 1.25 * reach;
    let up = half + offset - dot(n, middle);
    let blade = TriMesh::cuboid([half; 3]).map_positions(|[x, y, z]| {
        std::array::from_fn(|k| middle[k] + x * u[k] + y * v[k] + (z + up) * n[k])
    });
    let cut = CsgCut::new(mesh, &blade)?;
    Ok([CsgOp::Intersection, CsgOp::Difference].map(|op| cut.result(op)))
}

/// Takes a closed mesh apart into the solids that do not hang together, largest first.
///
/// A cavity stays with the solid around it. Solids that only touch in a point are separate.
///
/// After many cuts there can be crumbs that are hardly larger than the rounding of the vertices.
/// They are closed as well, but their volume can be zero or slightly below. Leave out what is too
/// small for your purpose, for example less than a millionth of the whole.
///
/// # Examples
///
/// ```
/// use geometry::{loose_parts, split_by_plane, TriMesh};
/// // The upper part of an arch is one piece, and its two feet are two.
/// let ring = TriMesh::torus(1.0, 0.2, 48, 16);
/// let [front, _] = split_by_plane(&ring, [1.0, 0.0, 0.0], 0.0).unwrap();
/// let [end, legs] = split_by_plane(&front, [1.0, 0.0, 0.0], 0.5).unwrap();
/// assert_eq!(loose_parts(&end).len(), 1);
/// assert_eq!(loose_parts(&legs).len(), 2);
/// ```
#[must_use]
pub fn loose_parts(mesh: &TriMesh) -> Vec<TriMesh> {
    let mesh = mesh.welded();
    // Triangles with a common side hang together.
    let mut group: Vec<usize> = (0..mesh.indices.len()).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    let mut first: FastMap<[u32; 2], usize> = FastMap::default();
    for (i, t) in mesh.indices.iter().enumerate() {
        for k in 0..3 {
            let (p, q) = (t[k], t[(k + 1) % 3]);
            let other = *first.entry([p.min(q), p.max(q)]).or_insert(i);
            let (a, b) = (root(&mut group, i), root(&mut group, other));
            group[a.max(b)] = a.min(b);
        }
    }
    let mut shells: Vec<Vec<[u32; 3]>> = Vec::new();
    let mut shell_of: FastMap<usize, usize> = FastMap::default();
    for (i, t) in mesh.indices.iter().enumerate() {
        let shell = *shell_of.entry(root(&mut group, i)).or_insert_with(|| {
            shells.push(Vec::new());
            shells.len() - 1
        });
        shells[shell].push(*t);
    }
    if shells.len() <= 1 {
        return if mesh.indices.is_empty() {
            Vec::new()
        } else {
            vec![mesh]
        };
    }

    let part = |indices: Vec<[u32; 3]>| TriMesh {
        positions: mesh.positions.clone(),
        indices,
        normals: None,
    };
    let mut parts: Vec<TriMesh> = shells.into_iter().map(|s| part(s).welded()).collect();
    parts.sort_by(|a, b| b.volume().total_cmp(&a.volume()));
    // Cavities are inside out, so their volume is negative and they are at the end.
    let solids = parts.iter().filter(|p| p.volume() > 0.0).count();
    if solids == 0 {
        return parts;
    }
    let cavities = parts.split_off(solids);
    let around: Vec<InsideTest> = if cavities.is_empty() {
        Vec::new()
    } else {
        parts.iter().map(InsideTest::new).collect()
    };
    let mut alone = Vec::new();
    for cavity in cavities {
        // From the smallest solid on, because a solid can be inside the cavity of another one.
        let home = (0..solids).rev().find(|&i| {
            parts[i].volume() > -cavity.volume() && around[i].contains(cavity.positions[0])
        });
        let Some(home) = home else {
            alone.push(cavity);
            continue;
        };
        let start = parts[home].positions.len() as u32;
        parts[home].positions.extend(cavity.positions);
        let moved = cavity.indices.iter().map(|t| t.map(|v| v + start));
        parts[home].indices.extend(moved);
    }
    parts.extend(alone);
    parts
}
