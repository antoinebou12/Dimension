//! Bindings of `algorithms::shapes::slicing` for the FDM and resin slicer page.

use algorithms::shapes::slicing::{
    Contour, FdmConfig, InfillKind, Mesh, PartKind, ResinConfig, build_part, rotate_and_ground,
    slice_fdm, slice_resin_stack,
};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

fn parse_part(name: &str) -> Result<PartKind, String> {
    match name {
        "arch" => Ok(PartKind::Arch),
        "cup" => Ok(PartKind::Cup),
        "hollow-sphere" | "sphere" => Ok(PartKind::HollowSphere),
        "bracket" => Ok(PartKind::Bracket),
        _ => Err(format!("unknown part: {name}")),
    }
}

fn parse_infill(name: &str) -> Result<InfillKind, String> {
    match name {
        "rectilinear" => Ok(InfillKind::Rectilinear),
        "grid" => Ok(InfillKind::Grid),
        "triangles" => Ok(InfillKind::Triangles),
        "gyroid" => Ok(InfillKind::Gyroid),
        _ => Err(format!("unknown infill: {name}")),
    }
}

fn write_contours(out: &mut String, contours: &[Contour]) {
    out.push('[');
    for (ci, c) in contours.iter().enumerate() {
        if ci > 0 {
            out.push(',');
        }
        let _ = write!(out, "{{\"hole\":{},\"pts\":[", c.is_hole);
        for (pi, p) in c.points.iter().enumerate() {
            if pi > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{:.3},{:.3}]", p[0], p[1]);
        }
        out.push_str("]}");
    }
    out.push(']');
}

fn write_segments(out: &mut String, segs: &[[[f64; 2]; 2]]) {
    out.push('[');
    for (i, s) in segs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "[{:.3},{:.3},{:.3},{:.3}]",
            s[0][0], s[0][1], s[1][0], s[1][1]
        );
    }
    out.push(']');
}

fn write_mesh_triangles(out: &mut String, mesh: &Mesh) {
    out.push('[');
    for (i, &[a, b, c]) in mesh.triangles.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let va = mesh.vertices[a];
        let vb = mesh.vertices[b];
        let vc = mesh.vertices[c];
        let _ = write!(
            out,
            "[{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2}]",
            va[0], va[1], va[2], vb[0], vb[1], vb[2], vc[0], vc[1], vc[2]
        );
    }
    out.push(']');
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

/// Slices a built-in part for FDM printing and returns a JSON payload with 3D mesh, contours,
/// walls, clipped infill, overhang warnings, travel moves, stats, and G-code preview.
///
/// # Errors
///
/// Returns an error if the part or infill pattern name is unknown.
#[wasm_bindgen(js_name = sliceFdmPreview)]
#[allow(clippy::too_many_arguments)]
pub fn slice_fdm_preview(
    part: &str,
    tilt_x_deg: f64,
    tilt_y_deg: f64,
    layer_frac: f64,
    wall_count: u32,
    infill_kind: &str,
    infill_density: f64,
    overhang_deg: f64,
) -> Result<String, String> {
    let mesh = rotate_and_ground(&build_part(parse_part(part)?), tilt_x_deg, tilt_y_deg);
    let (lo, hi) = mesh.bounds();
    let max_z = hi[2].max(1.0);
    let z = (layer_frac.clamp(0.02, 0.98) * max_z).clamp(0.2, max_z - 0.1);
    let cfg = FdmConfig {
        layer_height: 0.4,
        nozzle_width: 0.65,
        wall_count: wall_count.clamp(1, 5) as usize,
        infill_density: infill_density.clamp(0.0, 0.8),
        infill_kind: parse_infill(infill_kind)?,
        overhang_angle_deg: overhang_deg.clamp(15.0, 80.0),
    };
    let layer = slice_fdm(&mesh, z, &cfg);

    let mut out = String::with_capacity(4096);
    let _ = write!(
        out,
        "{{\"z\":{:.3},\"max_z\":{:.3},\"bounds_min\":[{:.2},{:.2},{:.2}],\"bounds_max\":[{:.2},{:.2},{:.2}],",
        layer.z, max_z, lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]
    );
    let _ = write!(
        out,
        "\"area\":{:.2},\"extrusion\":{:.2},\"travel\":{:.2},\"overhang\":{:.2},\"wall_rings\":{},",
        layer.area_mm2,
        layer.extrusion_mm,
        layer.travel_mm,
        layer.overhang_mm,
        layer.walls.len()
    );
    out.push_str("\"outer\":");
    write_contours(&mut out, &layer.outer_contours);
    out.push_str(",\"walls\":[");
    for (wi, ring) in layer.walls.iter().enumerate() {
        if wi > 0 {
            out.push(',');
        }
        write_contours(&mut out, ring);
    }
    out.push_str("],\"infill\":");
    write_segments(&mut out, &layer.infill_segments);
    out.push_str(",\"overhangs\":");
    write_segments(&mut out, &layer.overhang_segments);
    out.push_str(",\"travels\":");
    write_segments(&mut out, &layer.travel_segments);
    out.push_str(",\"gcode\":[");
    for (gi, line) in layer.gcode_preview.iter().enumerate() {
        if gi > 0 {
            out.push(',');
        }
        let _ = write!(out, "\"{}\"", json_escape(line));
    }
    out.push_str("],\"triangles\":");
    write_mesh_triangles(&mut out, &mesh);
    out.push('}');
    Ok(out)
}

/// Result of slicing a part for MSLA/LCD resin printing, with raw pixel masks and JSON stats.
#[wasm_bindgen]
pub struct ResinPreview {
    meta_json: String,
    exposure: Vec<u8>,
    prev_exposure: Vec<u8>,
    island_mask: Vec<u8>,
    suction_mask: Vec<u8>,
}

#[wasm_bindgen]
impl ResinPreview {
    /// JSON metadata containing bounds, stats, support points, and per-layer profile.
    #[wasm_bindgen(getter, js_name = metaJson)]
    #[must_use]
    pub fn meta_json(&self) -> String {
        self.meta_json.clone()
    }

    /// Current layer LCD exposure mask (`grid_size * grid_size` bytes).
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn exposure(&self) -> Vec<u8> {
        self.exposure.clone()
    }

    /// Previous layer LCD exposure mask for overlap visualization.
    #[wasm_bindgen(getter, js_name = prevExposure)]
    #[must_use]
    pub fn prev_exposure(&self) -> Vec<u8> {
        self.prev_exposure.clone()
    }

    /// Non-zero for pixels belonging to floating islands.
    #[wasm_bindgen(getter, js_name = islandMask)]
    #[must_use]
    pub fn island_mask(&self) -> Vec<u8> {
        self.island_mask.clone()
    }

    /// Non-zero for empty pixels forming sealed suction cups.
    #[wasm_bindgen(getter, js_name = suctionMask)]
    #[must_use]
    pub fn suction_mask(&self) -> Vec<u8> {
        self.suction_mask.clone()
    }
}

/// Slices a built-in part across all resin layers and returns the selected layer plus full profile.
///
/// # Errors
///
/// Returns an error if the part name is unknown.
#[wasm_bindgen(js_name = sliceResinPreview)]
pub fn slice_resin_preview(
    part: &str,
    tilt_x_deg: f64,
    tilt_y_deg: f64,
    layer_frac: f64,
    grid_size: u32,
    anti_alias: bool,
) -> Result<ResinPreview, String> {
    let mesh = rotate_and_ground(&build_part(parse_part(part)?), tilt_x_deg, tilt_y_deg);
    let cfg = ResinConfig {
        layer_height: 1.0,
        grid_size: grid_size.clamp(32, 128) as usize,
        anti_alias,
    };
    let stack = slice_resin_stack(&mesh, &cfg);
    let idx = ((layer_frac.clamp(0.0, 1.0) * (stack.len().saturating_sub(1)) as f64).round()
        as usize)
        .min(stack.len().saturating_sub(1));
    let layer = &stack[idx];
    let total_islands: usize = stack.iter().map(|l| l.island_count).sum();
    let total_suction: usize = stack.iter().map(|l| l.suction_cup_count).sum();
    let peak_area = stack
        .iter()
        .map(|l| l.cured_area_mm2)
        .fold(0.0_f64, f64::max);

    let mut meta = String::with_capacity(2048);
    let _ = write!(
        meta,
        "{{\"z\":{:.2},\"layer_index\":{},\"total_layers\":{},\"grid\":{},\"bounds_min\":[{:.2},{:.2}],\"bounds_max\":[{:.2},{:.2}],",
        layer.z,
        layer.layer_index,
        layer.total_layers,
        layer.grid_size,
        layer.bounds_min[0],
        layer.bounds_min[1],
        layer.bounds_max[0],
        layer.bounds_max[1],
    );
    let _ = write!(
        meta,
        "\"area\":{:.1},\"peel\":{:.1},\"peak_area\":{:.1},\"islands\":{},\"suction\":{},\"total_islands\":{},\"total_suction\":{},",
        layer.cured_area_mm2,
        layer.peel_force_proxy,
        peak_area,
        layer.island_count,
        layer.suction_cup_count,
        total_islands,
        total_suction
    );
    meta.push_str("\"supports\":[");
    for (si, sp) in layer.support_points.iter().enumerate() {
        if si > 0 {
            meta.push(',');
        }
        let _ = write!(meta, "[{:.2},{:.2}]", sp[0], sp[1]);
    }
    meta.push_str("],\"profile\":[");
    for (li, l) in stack.iter().enumerate() {
        if li > 0 {
            meta.push(',');
        }
        let _ = write!(
            meta,
            "{{\"z\":{:.1},\"area\":{:.1},\"islands\":{},\"suction\":{}}}",
            l.z, l.cured_area_mm2, l.island_count, l.suction_cup_count
        );
    }
    meta.push_str("]}");

    Ok(ResinPreview {
        meta_json: meta,
        exposure: layer.exposure.clone(),
        prev_exposure: layer.prev_exposure.clone(),
        island_mask: layer.island_mask.clone(),
        suction_mask: layer.suction_mask.clone(),
    })
}
