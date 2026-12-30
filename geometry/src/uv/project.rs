//! Pictures thrown onto a mesh from a plane, a box, a cylinder or a ball.

use super::charts::joined;
use super::{cross, dot, length, sub, Projection, UvMap, P2, P3};
use crate::hash::FastMap;
use crate::{GeometryError, TriMesh};
use std::f64::consts::{PI, TAU};

/// Right and up as somebody sees them who looks at a surface with this normal.
fn frame(normal: P3) -> [P3; 2] {
    let up = if normal[1].abs() < 0.999 {
        let up = [0, 1, 2].map(|k| f64::from(u8::from(k == 1)) - normal[1] * normal[k]);
        let size = length(up);
        up.map(|v| v / size)
    } else {
        // From above, what is far away is on top of the picture.
        [0.0, 0.0, -normal[1].signum()]
    };
    [cross(up, normal), up]
}

/// Gives each corner a place in a picture. Every part of the surface gets as many pixels as the
/// projection sends there, so triangles that lie along the projection get none.
///
/// With [`Projection::Cylinder`] and [`Projection::Sphere`], u goes past 1 where the picture meets
/// itself, so the texture has to repeat.
///
/// # Errors
/// [`GeometryError`] if the mesh is empty, or if a position or the direction is not usable.
pub fn project(mesh: &TriMesh, projection: Projection) -> Result<UvMap, GeometryError> {
    if mesh.indices.is_empty() {
        return Err(GeometryError::EmptyInput);
    }
    if !mesh.positions.iter().flatten().all(|v| v.is_finite()) {
        return Err(GeometryError::InvalidParameter(
            "a position is not a number".into(),
        ));
    }
    let bounds = mesh.bounds().ok_or(GeometryError::EmptyInput)?;
    let [min, max] = [bounds.min, bounds.max].map(|p| p.map(f64::from));
    let center = [0, 1, 2].map(|k| 0.5 * (min[k] + max[k]));
    let extent = sub(max, min).map(|v| v.max(1e-30));
    let points: Vec<P3> = mesh
        .positions
        .iter()
        .map(|p| sub(p.map(f64::from), center))
        .collect();
    let radius = points
        .iter()
        .map(|p| p[0].hypot(p[2]))
        .fold(1e-30, f64::max);
    let flat = |[right, up]: [P3; 2], size: f64, p: P3| {
        [0.5 + dot(p, right) / size, 0.5 - dot(p, up) / size]
    };

    let planar = if let Projection::Planar(normal) = projection {
        let normal = normal.map(f64::from);
        let size = length(normal);
        if !(size.is_finite() && size > 0.0) {
            return Err(GeometryError::InvalidParameter(
                "the direction of the projection is zero or infinite".into(),
            ));
        }
        let frame = frame(normal.map(|v| v / size));
        let reach = |axis: P3| {
            points
                .iter()
                .map(|p| dot(*p, axis).abs())
                .fold(1e-30, f64::max)
        };
        Some((frame, 2.0 * reach(frame[0]).max(reach(frame[1]))))
    } else {
        None
    };
    let largest = extent.into_iter().fold(0.0, f64::max);

    let corners = |t: &[u32; 3]| -> (u32, [P2; 3]) {
        let p = t.map(|v| points[v as usize]);
        let normal = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        match projection {
            Projection::Planar(_) => {
                let (frame, size) = planar.expect("made above for this projection");
                (0, p.map(|p| flat(frame, size, p)))
            }
            Projection::Box => {
                let k = (0..3).fold(0, |best, k| {
                    // A tie must not depend on rounding.
                    let more = normal[k].abs() > normal[best].abs() * (1.0 + 1e-6);
                    if more {
                        k
                    } else {
                        best
                    }
                });
                let mut side = [0.0; 3];
                side[k] = if normal[k] < 0.0 { -1.0 } else { 1.0 };
                let index = 2 * k as u32 + u32::from(normal[k] < 0.0);
                (index, p.map(|p| flat(frame(side), largest, p)))
            }
            Projection::Cylinder => {
                if normal[1].abs() > 0.5f64.sqrt() * length(normal) * (1.0 + 1e-6) {
                    let end = [0.0, normal[1].signum(), 0.0];
                    let index = 1 + u32::from(normal[1] < 0.0);
                    return (index, p.map(|p| flat(frame(end), 2.0 * radius, p)));
                }
                let u = around(p);
                (0, [0, 1, 2].map(|k| [u[k], 0.5 - p[k][1] / extent[1]]))
            }
            Projection::Sphere => {
                let u = around(p);
                let v = p.map(|p| (p[1] / length(p).max(1e-30)).clamp(-1.0, 1.0).acos() / PI);
                (0, [0, 1, 2].map(|k| [u[k], v[k]]))
            }
        }
    };

    let (place, _) = joined(&mesh.positions);
    let mut known: FastMap<(u32, [u32; 2]), u32> = FastMap::default();
    let mut map = UvMap::default();
    for t in &mesh.indices {
        let (side, uvs) = corners(t);
        map.charts.push(side);
        map.triangles.push([0, 1, 2].map(|k| {
            let uv = uvs[k].map(|v| v as f32);
            let key = (place[t[k] as usize], uv.map(f32::to_bits));
            *known.entry(key).or_insert_with(|| {
                map.uvs.push(uv);
                map.uvs.len() as u32 - 1
            })
        }));
    }
    Ok(map)
}

/// Shares of the way around the Y axis for the corners of a triangle, with +Z in the middle.
///
/// The three stay together: at the end of the picture they go past 1 instead of back to 0. A corner
/// on the axis has no angle of its own and takes the mean of the others.
fn around(p: [P3; 3]) -> [f64; 3] {
    let far = p.map(|p| p[0].hypot(p[2]));
    let least = 1e-6 * far.into_iter().fold(0.0, f64::max);
    let own = [0, 1, 2].map(|k| (far[k] > least).then(|| 0.5 + p[k][0].atan2(p[k][2]) / TAU));
    let Some(first) = own.into_iter().flatten().next() else {
        return [0.5; 3];
    };
    let near = own.map(|u| u.map(|u| u - (u - first).round()));
    let known = near.into_iter().flatten();
    let (sum, count) = known.clone().fold((0.0, 0.0), |(s, n), u| (s + u, n + 1.0));
    // Starts between 0 and 1. A corner on the seam may be a little off by rounding.
    let shift = (known.fold(f64::MAX, f64::min) + 1e-6).floor();
    near.map(|u| (u.unwrap_or(sum / count) - shift).max(0.0))
}
