//! Bindings of `algorithms::shapes::decimation` for the QEM mesh simplification page.

use algorithms::shapes::decimation::{DecimationShape, build_shape, simplify_qem};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

fn parse_shape(name: &str) -> Result<DecimationShape, String> {
    match name {
        "icosphere" => Ok(DecimationShape::Icosphere),
        "torus" => Ok(DecimationShape::Torus),
        "bumpy-sphere" | "bumpy" => Ok(DecimationShape::BumpySphere),
        _ => Err(format!("unknown shape: {name}")),
    }
}

/// Simplifies a built-in watertight mesh to `target_frac` of its original triangles via QEM.
///
/// # Errors
///
/// Returns an error if the shape name is unknown.
#[wasm_bindgen(js_name = decimateMeshJson)]
pub fn decimate_mesh_json(shape: &str, target_frac: f64) -> Result<String, String> {
    let orig = build_shape(parse_shape(shape)?);
    let target =
        ((orig.triangles.len() as f64 * target_frac.clamp(0.08, 1.0)).round() as usize).max(12);
    let res = simplify_qem(&orig, target);

    let mut out = String::with_capacity(8192);
    let _ = write!(
        out,
        "{{\"orig_verts\":{},\"orig_tris\":{},\"verts\":{},\"tris\":{},\"collapses\":{},\"total_err\":{:.6},\"max_err\":{:.6},\"triangles\":[",
        orig.vertices.len(),
        orig.triangles.len(),
        res.mesh.vertices.len(),
        res.mesh.triangles.len(),
        res.collapses,
        res.total_error,
        res.max_error
    );
    for (i, &[a, b, c]) in res.mesh.triangles.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let va = res.mesh.vertices[a];
        let vb = res.mesh.vertices[b];
        let vc = res.mesh.vertices[c];
        let _ = write!(
            out,
            "[{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}]",
            va[0], va[1], va[2], vb[0], vb[1], vb[2], vc[0], vc[1], vc[2]
        );
    }
    out.push_str("]}");
    Ok(out)
}
