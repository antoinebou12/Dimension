//! Binary STL: the triangles of all visible meshes as they are now, in the world and in meters.

use crate::ExchangeError;
use crate::check::check;
use crate::pose::{Motion, direction, triangle_normal, wide};
use crate::stage::Stage;

/// Writes a scene as one binary STL. The format has no colors, names or units.
pub fn write_stl(stage: &Stage) -> Result<Vec<u8>, ExchangeError> {
    check(stage)?;
    let world = Motion::new(stage).world(None);
    let mut out = [0; 84].to_vec();
    out[..20].copy_from_slice(b"Written by Dimension");
    let mut count = 0_u32;
    for (node, place) in stage.nodes.iter().zip(&world) {
        let Some(mesh) = node.mesh.filter(|_| node.visible) else {
            continue;
        };
        let mesh = &stage.meshes[mesh];
        for triangle in &mesh.triangles {
            let mut corners = triangle.map(|i| place.point(wide(mesh.positions[i as usize])));
            if place.mirrors() {
                corners.swap(1, 2);
            }
            let normal = direction(triangle_normal(corners), [0.0; 3]);
            for number in [normal].iter().chain(&corners).flatten() {
                out.extend((*number as f32).to_le_bytes());
            }
            out.extend([0, 0]);
            count = count.checked_add(1).ok_or(ExchangeError::TooLarge("STL"))?;
        }
    }
    out[80..84].copy_from_slice(&count.to_le_bytes());
    Ok(out)
}
