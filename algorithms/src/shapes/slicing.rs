//! 3D printing slicer for FDM toolpaths and resin SLA/MSLA exposure masks.
//!
//! Intersects watertight triangle meshes with horizontal planes at height `z`, stitches directed
//! segments into outer shells and inner holes, offsets walls inward, clips infill strictly inside
//! the innermost wall, flags FDM overhangs, and detects floating islands and sealed suction cups
//! across consecutive resin exposure layers.
//!
//! No external dependencies. Every measurement is in millimeters (mm).

use std::collections::{HashMap, VecDeque};
use std::f64::consts::{PI, TAU};

/// Built-in watertight sample parts demonstrating distinct slicing challenges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    /// Two pillars joined by a flat bridge: shows FDM overhangs and resin floating islands.
    Arch,
    /// Inverted hollow cup seated rim-down: forms a sealed resin suction cup when upright.
    Cup,
    /// Hollow sphere shell: sealed internal cavity and curved low-angle overhangs.
    HollowSphere,
    /// L-bracket with a stepped side boss: isolated island and steep overhang.
    Bracket,
}

/// A triangle mesh with vertices in millimeters and outward-oriented triangles.
#[derive(Debug, Clone)]
pub struct Mesh {
    /// Vertex positions `[x, y, z]` in millimeters.
    pub vertices: Vec<[f64; 3]>,
    /// Triangle indices referencing `vertices`, wound counter-clockwise from outside.
    pub triangles: Vec<[usize; 3]>,
}

/// A closed 2D cross-section loop extracted at a slice height.
#[derive(Debug, Clone)]
pub struct Contour {
    /// Ordered vertices `[x, y]` forming a closed loop (last connects to first).
    pub points: Vec<[f64; 2]>,
    /// Signed polygon area in mm^2 (positive for outer shell, negative for hole).
    pub area: f64,
    /// True when this loop encloses an empty cavity inside an outer shell.
    pub is_hole: bool,
}

/// Internal fill pattern used between FDM perimeter walls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfillKind {
    /// Alternating parallel lines rotated by 90 degrees per layer.
    Rectilinear,
    /// Orthogonal cross-hatch grid inside every layer.
    Grid,
    /// Three-direction equilateral triangle lattice.
    Triangles,
    /// Smooth 3D minimal surface cross-section: `sin(x)cos(y)+sin(y)cos(z)+sin(z)cos(x)=0`.
    Gyroid,
}

/// Parameters controlling FDM slicing for a single horizontal layer.
#[derive(Debug, Clone, Copy)]
pub struct FdmConfig {
    /// Thickness of one printed layer in mm.
    pub layer_height: f64,
    /// Extrusion line width in mm.
    pub nozzle_width: f64,
    /// Number of concentric perimeter walls (including outer shell).
    pub wall_count: usize,
    /// Target infill fraction from `0.0` to `0.8`.
    pub infill_density: f64,
    /// Pattern used to fill interior regions.
    pub infill_kind: InfillKind,
    /// Maximum overhang angle from vertical (degrees) before warning.
    pub overhang_angle_deg: f64,
}

impl Default for FdmConfig {
    fn default() -> Self {
        Self {
            layer_height: 0.4,
            nozzle_width: 0.6,
            wall_count: 2,
            infill_density: 0.25,
            infill_kind: InfillKind::Gyroid,
            overhang_angle_deg: 45.0,
        }
    }
}

/// Toolpaths, diagnostics, and G-code snippet for one FDM slice layer.
#[derive(Debug, Clone)]
pub struct FdmLayer {
    /// Slice height `z` in mm.
    pub z: f64,
    /// Original mesh cross-section contours (outer CCW, holes CW).
    pub outer_contours: Vec<Contour>,
    /// Concentric wall loops, ordered from outermost to innermost.
    pub walls: Vec<Vec<Contour>>,
    /// Infill extrusion segments clipped strictly inside the innermost wall.
    pub infill_segments: Vec<[[f64; 2]; 2]>,
    /// Segments along downward-facing overhangs steeper than `overhang_angle_deg`.
    pub overhang_segments: Vec<[[f64; 2]; 2]>,
    /// Non-extruding rapid travel moves connecting islands and infill lines.
    pub travel_segments: Vec<[[f64; 2]; 2]>,
    /// Total solid cross-section area in mm^2.
    pub area_mm2: f64,
    /// Total extruded toolpath length in mm.
    pub extrusion_mm: f64,
    /// Total non-extruding travel length in mm.
    pub travel_mm: f64,
    /// Total length of flagged overhang perimeter in mm.
    pub overhang_mm: f64,
    /// First lines of representative G-code for this layer.
    pub gcode_preview: Vec<String>,
}

/// Parameters controlling MSLA/LCD resin slicing.
#[derive(Debug, Clone, Copy)]
pub struct ResinConfig {
    /// Layer height in mm.
    pub layer_height: f64,
    /// Square LCD exposure mask resolution in pixels per side.
    pub grid_size: usize,
    /// Enables 2x2 sub-pixel anti-aliasing on contour boundaries.
    pub anti_alias: bool,
}

impl Default for ResinConfig {
    fn default() -> Self {
        Self {
            layer_height: 0.8,
            grid_size: 96,
            anti_alias: true,
        }
    }
}

/// One MSLA/LCD resin layer with exposure, floating islands, and suction cups.
#[derive(Debug, Clone)]
pub struct ResinLayer {
    /// Slice height `z` in mm.
    pub z: f64,
    /// Zero-based layer index.
    pub layer_index: usize,
    /// Total number of layers for the oriented mesh.
    pub total_layers: usize,
    /// Exposure image width and height in pixels.
    pub grid_size: usize,
    /// Minimum XY corner of the world-space exposure window (mm).
    pub bounds_min: [f64; 2],
    /// Maximum XY corner of the world-space exposure window (mm).
    pub bounds_max: [f64; 2],
    /// Grayscale LCD exposure mask (`0` = dark, `255` = full UV cure).
    pub exposure: Vec<u8>,
    /// Previous layer exposure mask for overlap ghost rendering.
    pub prev_exposure: Vec<u8>,
    /// Non-zero for pixels belonging to an unsupported floating island.
    pub island_mask: Vec<u8>,
    /// Non-zero for empty pixels forming a sealed vacuum suction cup.
    pub suction_mask: Vec<u8>,
    /// Number of distinct floating islands detected on this layer.
    pub island_count: usize,
    /// Number of distinct sealed suction cups detected on this layer.
    pub suction_cup_count: usize,
    /// Recommended XY support touch-points at island centroids (mm).
    pub support_points: Vec<[f64; 2]>,
    /// Cured resin cross-section area in mm^2.
    pub cured_area_mm2: f64,
    /// Relative peel-force proxy proportional to cured area and perimeter ratio.
    pub peel_force_proxy: f64,
}

/// Per-layer summary used to graph peel force, islands, and suction cups over height.
#[derive(Debug, Clone, Copy)]
pub struct LayerSummary {
    /// Slice height `z` in mm.
    pub z: f64,
    /// Cured cross-section area in mm^2.
    pub cured_area_mm2: f64,
    /// Floating island count on this layer.
    pub island_count: usize,
    /// Sealed suction-cup count on this layer.
    pub suction_cup_count: usize,
}

impl Mesh {
    /// Axis-aligned bounding box `(min, max)` of the mesh in mm.
    #[must_use]
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for v in &self.vertices {
            for k in 0..3 {
                lo[k] = lo[k].min(v[k]);
                hi[k] = hi[k].max(v[k]);
            }
        }
        (lo, hi)
    }

    fn push_box(&mut self, lo: [f64; 3], hi: [f64; 3]) {
        let base = self.vertices.len();
        let [x0, y0, z0] = lo;
        let [x1, y1, z1] = hi;
        self.vertices.extend_from_slice(&[
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
        ]);
        let faces = [
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        for f in faces {
            self.triangles.push([base + f[0], base + f[1], base + f[2]]);
        }
    }
}

/// Builds a built-in watertight test part in millimeters, resting on `z = 0`.
#[must_use]
pub fn build_part(kind: PartKind) -> Mesh {
    match kind {
        PartKind::Arch => build_arch(),
        PartKind::Cup => build_cup(),
        PartKind::HollowSphere => build_hollow_sphere(),
        PartKind::Bracket => build_bracket(),
    }
}

fn build_arch() -> Mesh {
    let mut m = Mesh {
        vertices: Vec::new(),
        triangles: Vec::new(),
    };
    // Two pillars + wide bridge bar + a suspended central keystone drop below the arch.
    m.push_box([-18.0, -7.0, 0.0], [-10.0, 7.0, 24.0]);
    m.push_box([10.0, -7.0, 0.0], [18.0, 7.0, 24.0]);
    m.push_box([-18.0, -7.0, 24.0], [18.0, 7.0, 30.0]);
    // Hanging tab inside the arch creates a clear floating island at z = 19..24 mm.
    m.push_box([-4.0, -4.0, 19.0], [4.0, 4.0, 24.0]);
    m
}

fn build_bracket() -> Mesh {
    let mut m = Mesh {
        vertices: Vec::new(),
        triangles: Vec::new(),
    };
    // Base foot, vertical spine, cantilevered upper arm, and downward-facing peg (island).
    m.push_box([-16.0, -8.0, 0.0], [-2.0, 8.0, 5.0]);
    m.push_box([-16.0, -8.0, 5.0], [-9.0, 8.0, 30.0]);
    m.push_box([-9.0, -8.0, 23.0], [16.0, 8.0, 30.0]);
    m.push_box([7.0, -4.5, 16.5], [14.0, 4.5, 23.0]);
    m
}

fn build_cup() -> Mesh {
    // Inverted hollow cup: open rim sits flat on z = 0, closed roof at z = 28 mm.
    let segs = 40usize;
    let r_out = 16.0;
    let r_in = 12.2;
    let h_tot = 28.0;
    let h_roof = 23.5;

    let mut m = Mesh {
        vertices: Vec::new(),
        triangles: Vec::new(),
    };
    let rings = [(r_in, 0.0), (r_out, 0.0), (r_out, h_tot), (r_in, h_roof)];
    let base_out_bot = 0usize;
    let base_out_top = segs;
    let base_in_top = 2 * segs;
    let base_in_bot = 3 * segs;
    for &(r, z) in &[rings[1], rings[2], rings[3], rings[0]] {
        for i in 0..segs {
            let a = TAU * i as f64 / segs as f64;
            m.vertices.push([r * a.cos(), r * a.sin(), z]);
        }
    }
    let center_top = m.vertices.len();
    m.vertices.push([0.0, 0.0, h_tot]);
    let center_in = m.vertices.len();
    m.vertices.push([0.0, 0.0, h_roof]);

    for i in 0..segs {
        let j = (i + 1) % segs;
        // Outer wall (outward normal).
        let a = base_out_bot + i;
        let b = base_out_bot + j;
        let c = base_out_top + j;
        let d = base_out_top + i;
        m.triangles.push([a, b, c]);
        m.triangles.push([a, c, d]);

        // Top outer cap (+Z).
        m.triangles
            .push([base_out_top + i, base_out_top + j, center_top]);

        // Inner ceiling cap (-Z).
        m.triangles
            .push([base_in_top + j, base_in_top + i, center_in]);

        // Inner cavity wall (normal points inward toward axis).
        let ia = base_in_bot + i;
        let ib = base_in_bot + j;
        let ic = base_in_top + j;
        let id = base_in_top + i;
        m.triangles.push([ia, ic, ib]);
        m.triangles.push([ia, id, ic]);

        // Bottom rim annulus (-Z).
        let ra = base_out_bot + i;
        let rb = base_out_bot + j;
        let rc = base_in_bot + j;
        let rd = base_in_bot + i;
        m.triangles.push([ra, rc, rb]);
        m.triangles.push([ra, rd, rc]);
    }
    m
}

fn build_hollow_sphere() -> Mesh {
    let mut m = Mesh {
        vertices: Vec::new(),
        triangles: Vec::new(),
    };
    let r_out = 16.0;
    let r_in = 10.5;
    let z_center = r_out;
    push_uv_sphere(&mut m, r_out, z_center, 28, 16, false);
    push_uv_sphere(&mut m, r_in, z_center, 24, 14, true);
    m
}

fn push_uv_sphere(
    m: &mut Mesh,
    radius: f64,
    z_center: f64,
    lon_segs: usize,
    lat_segs: usize,
    flip: bool,
) {
    let base = m.vertices.len();
    for ilat in 0..=lat_segs {
        let theta = PI * ilat as f64 / lat_segs as f64;
        let sin_t = theta.sin();
        let cos_t = theta.cos();
        for ilon in 0..lon_segs {
            let phi = TAU * ilon as f64 / lon_segs as f64;
            m.vertices.push([
                radius * sin_t * phi.cos(),
                radius * sin_t * phi.sin(),
                z_center + radius * cos_t,
            ]);
        }
    }
    for ilat in 0..lat_segs {
        for ilon in 0..lon_segs {
            let next_lon = (ilon + 1) % lon_segs;
            let a = base + ilat * lon_segs + ilon;
            let b = base + ilat * lon_segs + next_lon;
            let c = base + (ilat + 1) * lon_segs + next_lon;
            let d = base + (ilat + 1) * lon_segs + ilon;
            if flip {
                if ilat > 0 {
                    m.triangles.push([a, b, c]);
                }
                if ilat + 1 < lat_segs {
                    m.triangles.push([a, c, d]);
                }
            } else {
                if ilat > 0 {
                    m.triangles.push([a, c, b]);
                }
                if ilat + 1 < lat_segs {
                    m.triangles.push([a, d, c]);
                }
            }
        }
    }
}

/// Rotates a mesh around X then Y (degrees) and shifts it vertically so `min_z == 0`.
#[must_use]
pub fn rotate_and_ground(mesh: &Mesh, tilt_x_deg: f64, tilt_y_deg: f64) -> Mesh {
    let (sx, cx) = tilt_x_deg.to_radians().sin_cos();
    let (sy, cy) = tilt_y_deg.to_radians().sin_cos();
    let mut vertices = Vec::with_capacity(mesh.vertices.len());
    let mut min_z = f64::INFINITY;
    for &[x, y, z] in &mesh.vertices {
        // Rotate around X.
        let y1 = y * cx - z * sx;
        let z1 = y * sx + z * cx;
        // Rotate around Y.
        let x2 = x * cy + z1 * sy;
        let z2 = -x * sy + z1 * cy;
        min_z = min_z.min(z2);
        vertices.push([x2, y1, z2]);
    }
    if min_z.is_finite() {
        for v in &mut vertices {
            v[2] -= min_z;
        }
    }
    Mesh {
        vertices,
        triangles: mesh.triangles.clone(),
    }
}

fn tri_normal(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 1e-12 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0, 0.0, 0.0]
    }
}

fn intersect_plane(mesh: &Mesh, z_plane: f64) -> Vec<([[f64; 2]; 2], [f64; 3])> {
    let mut segs = Vec::new();
    for &[i0, i1, i2] in &mesh.triangles {
        let p = [mesh.vertices[i0], mesh.vertices[i1], mesh.vertices[i2]];
        let n = tri_normal(p[0], p[1], p[2]);
        if n[0] == 0.0 && n[1] == 0.0 && n[2] == 0.0 {
            continue;
        }
        let d = [p[0][2] - z_plane, p[1][2] - z_plane, p[2][2] - z_plane];
        let mut hits = Vec::with_capacity(2);
        for &(a, b) in &[(0usize, 1usize), (1, 2), (2, 0)] {
            if (d[a] < 0.0 && d[b] >= 0.0) || (d[b] < 0.0 && d[a] >= 0.0) {
                let t = d[a] / (d[a] - d[b]);
                hits.push([
                    p[a][0] + t * (p[b][0] - p[a][0]),
                    p[a][1] + t * (p[b][1] - p[a][1]),
                ]);
            }
        }
        if hits.len() == 2 {
            let (mut s0, mut s1) = (hits[0], hits[1]);
            if dist2(s0, s1) < 1e-10 {
                continue;
            }
            // Orient segment so solid interior is on the left (outer CCW, holes CW).
            let dx = s1[0] - s0[0];
            let dy = s1[1] - s0[1];
            let right_x = dy;
            let right_y = -dx;
            if right_x * n[0] + right_y * n[1] < 0.0 {
                std::mem::swap(&mut s0, &mut s1);
            }
            segs.push(([s0, s1], n));
        }
    }
    segs
}

/// Computes signed area of a closed 2D polygon (`> 0` CCW outer shell, `< 0` CW hole).
#[must_use]
pub fn signed_area(pts: &[[f64; 2]]) -> f64 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut s = 0.0;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        s += a[0] * b[1] - b[0] * a[1];
    }
    0.5 * s
}

/// Extracts closed cross-section contours at height `z` in millimeters.
#[must_use]
pub fn slice_contours(mesh: &Mesh, z: f64) -> Vec<Contour> {
    let z_eps = z + 1.37e-5;
    let raw = intersect_plane(mesh, z_eps);
    let segs: Vec<[[f64; 2]; 2]> = raw.into_iter().map(|(s, _)| s).collect();
    stitch_loops(&segs)
}

fn key_of(p: [f64; 2]) -> (i64, i64) {
    (
        (p[0] * 1000.0).round() as i64,
        (p[1] * 1000.0).round() as i64,
    )
}

fn stitch_loops(segs: &[[[f64; 2]; 2]]) -> Vec<Contour> {
    if segs.is_empty() {
        return Vec::new();
    }
    let mut used = vec![false; segs.len()];
    let mut starts: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (idx, seg) in segs.iter().enumerate() {
        starts.entry(key_of(seg[0])).or_default().push(idx);
    }

    let mut contours = Vec::new();
    for start_idx in 0..segs.len() {
        if used[start_idx] {
            continue;
        }
        used[start_idx] = true;
        let mut pts = vec![segs[start_idx][0], segs[start_idx][1]];
        loop {
            let tail = *pts.last().unwrap();
            if pts.len() >= 3 && dist2(tail, pts[0]) < 1e-4 {
                pts.pop();
                break;
            }
            let mut next = None;
            let mut best_d = 0.05 * 0.05;
            let tk = key_of(tail);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if let Some(bucket) = starts.get(&(tk.0 + dx, tk.1 + dy)) {
                        for &cand in bucket {
                            if used[cand] {
                                continue;
                            }
                            let d = dist2(tail, segs[cand][0]);
                            if d < best_d {
                                best_d = d;
                                next = Some(cand);
                            }
                        }
                    }
                }
            }
            if next.is_none() {
                for (cand, seg) in segs.iter().enumerate() {
                    if used[cand] {
                        continue;
                    }
                    let d = dist2(tail, seg[0]);
                    if d < best_d {
                        best_d = d;
                        next = Some(cand);
                    }
                }
            }
            let Some(chosen) = next else {
                break;
            };
            used[chosen] = true;
            pts.push(segs[chosen][1]);
            if pts.len() >= 3 && dist2(*pts.last().unwrap(), pts[0]) < 1e-4 {
                pts.pop();
                break;
            }
        }
        let cleaned = simplify_collinear(&pts);
        if cleaned.len() >= 3 {
            let area = signed_area(&cleaned);
            if area.abs() > 0.05 {
                contours.push(Contour {
                    points: cleaned,
                    area,
                    is_hole: area < 0.0,
                });
            }
        }
    }
    contours
}

fn simplify_collinear(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out = Vec::with_capacity(pts.len());
    for &p in pts {
        if out.last().is_none_or(|&prev| dist2(prev, p) > 1e-6) {
            out.push(p);
        }
    }
    if out.len() >= 2 && dist2(out[0], *out.last().unwrap()) < 1e-6 {
        out.pop();
    }
    out
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    dist2(a, b).sqrt()
}

fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    dx * dx + dy * dy
}

fn offset_contour(contour: &Contour, inward: f64) -> Option<Contour> {
    let pts = &contour.points;
    let n = pts.len();
    if n < 3 {
        return None;
    }
    // CCW outer shell has inward normal (-dy, dx)/len. CW hole also has solid on its left, so
    // (-dy, dx)/len shifts the hole boundary outward into the solid.
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len = dx.hypot(dy);
        if len < 1e-8 {
            return None;
        }
        normals.push([-dy / len, dx / len]);
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = (i + n - 1) % n;
        let n0 = normals[prev];
        let n1 = normals[i];
        let mut bx = n0[0] + n1[0];
        let mut by = n0[1] + n1[1];
        let blen = bx.hypot(by);
        if blen < 1e-6 {
            out.push([pts[i][0] + n1[0] * inward, pts[i][1] + n1[1] * inward]);
        } else {
            bx /= blen;
            by /= blen;
            let cos_half = (bx * n1[0] + by * n1[1]).max(0.45);
            let scale = (inward / cos_half).min(inward * 2.2);
            out.push([pts[i][0] + bx * scale, pts[i][1] + by * scale]);
        }
    }
    let area = signed_area(&out);
    if (contour.is_hole && area >= -0.05) || (!contour.is_hole && area <= 0.15) {
        return None;
    }
    // Reject inverted/shrunk polygons whose sign flipped or jumped excessively.
    if !contour.is_hole && area > contour.area * 1.05 {
        return None;
    }
    if contour.is_hole && area < contour.area * 1.6 - 0.5 && area.abs() > contour.area.abs() * 2.5 {
        return None;
    }
    Some(Contour {
        points: out,
        area,
        is_hole: contour.is_hole,
    })
}

/// Returns true if `(x, y)` lies inside the solid region defined by `contours` (even-odd rule).
#[must_use]
pub fn point_in_contours(p: [f64; 2], contours: &[Contour]) -> bool {
    let mut inside = false;
    let [px, py] = p;
    for c in contours {
        let pts = &c.points;
        let n = pts.len();
        let mut j = n - 1;
        for i in 0..n {
            let yi = pts[i][1];
            let yj = pts[j][1];
            if ((yi > py) != (yj > py))
                && (px < (pts[j][0] - pts[i][0]) * (py - yi) / (yj - yi) + pts[i][0])
            {
                inside = !inside;
            }
            j = i;
        }
    }
    inside
}

fn clip_line_to_contours(
    origin: [f64; 2],
    dir: [f64; 2],
    contours: &[Contour],
) -> Vec<[[f64; 2]; 2]> {
    let mut ts = Vec::new();
    for c in contours {
        let pts = &c.points;
        let n = pts.len();
        for i in 0..n {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            let ex = b[0] - a[0];
            let ey = b[1] - a[1];
            let denom = dir[0] * ey - dir[1] * ex;
            if denom.abs() < 1e-10 {
                continue;
            }
            let wx = a[0] - origin[0];
            let wy = a[1] - origin[1];
            let t = (wx * ey - wy * ex) / denom;
            let u = (wx * dir[1] - wy * dir[0]) / denom;
            if (0.0..1.0).contains(&u) {
                ts.push(t);
            }
        }
    }
    ts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = Vec::new();
    for &pair in ts.as_chunks::<2>().0 {
        let t0 = pair[0];
        let t1 = pair[1];
        if t1 - t0 < 0.25 {
            continue;
        }
        let a = [origin[0] + dir[0] * t0, origin[1] + dir[1] * t0];
        let b = [origin[0] + dir[0] * t1, origin[1] + dir[1] * t1];
        let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
        if point_in_contours(mid, contours) {
            out.push([a, b]);
        }
    }
    out
}

fn contour_bounds(contours: &[Contour]) -> ([f64; 2], [f64; 2]) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for c in contours {
        for p in &c.points {
            lo[0] = lo[0].min(p[0]);
            lo[1] = lo[1].min(p[1]);
            hi[0] = hi[0].max(p[0]);
            hi[1] = hi[1].max(p[1]);
        }
    }
    if !lo[0].is_finite() {
        return ([-20.0, -20.0], [20.0, 20.0]);
    }
    (lo, hi)
}

fn generate_hatch(contours: &[Contour], spacing: f64, angle_deg: f64) -> Vec<[[f64; 2]; 2]> {
    let (lo, hi) = contour_bounds(contours);
    let cx = 0.5 * (lo[0] + hi[0]);
    let cy = 0.5 * (lo[1] + hi[1]);
    let radius = 0.5 * (hi[0] - lo[0]).hypot(hi[1] - lo[1]) + spacing;
    let (sa, ca) = angle_deg.to_radians().sin_cos();
    let dir = [ca, sa];
    let perp = [-sa, ca];
    let mut segs = Vec::new();
    let steps = (2.0 * radius / spacing).ceil() as i32;
    for i in -steps..=steps {
        let d = i as f64 * spacing;
        let origin = [cx + perp[0] * d, cy + perp[1] * d];
        segs.extend(clip_line_to_contours(origin, dir, contours));
    }
    segs
}

fn generate_gyroid(contours: &[Contour], z: f64, spacing: f64) -> Vec<[[f64; 2]; 2]> {
    let (lo, hi) = contour_bounds(contours);
    let pad = 0.5;
    let x0 = lo[0] - pad;
    let y0 = lo[1] - pad;
    let w = (hi[0] + pad) - x0;
    let h = (hi[1] + pad) - y0;
    let cell = (spacing * 0.22).clamp(0.45, 1.3);
    let nx = ((w / cell).ceil() as usize).clamp(8, 84);
    let ny = ((h / cell).ceil() as usize).clamp(8, 84);
    let k = TAU / (spacing * 2.2).max(3.5);
    let cz = (z * k).cos();
    let sz = (z * k).sin();

    let field = |ix: usize, iy: usize| -> f64 {
        let x = (x0 + w * ix as f64 / nx as f64) * k;
        let y = (y0 + h * iy as f64 / ny as f64) * k;
        x.sin() * y.cos() + y.sin() * cz + sz * x.cos()
    };

    let mut segs = Vec::new();
    for iy in 0..ny {
        let py0 = y0 + h * iy as f64 / ny as f64;
        let py1 = y0 + h * (iy + 1) as f64 / ny as f64;
        for ix in 0..nx {
            let px0 = x0 + w * ix as f64 / nx as f64;
            let px1 = x0 + w * (ix + 1) as f64 / nx as f64;
            let v0 = field(ix, iy);
            let v1 = field(ix + 1, iy);
            let v2 = field(ix + 1, iy + 1);
            let v3 = field(ix, iy + 1);
            let mut pts = Vec::with_capacity(4);
            let edges = [
                (v0, v1, [px0, py0], [px1, py0]),
                (v1, v2, [px1, py0], [px1, py1]),
                (v2, v3, [px1, py1], [px0, py1]),
                (v3, v0, [px0, py1], [px0, py0]),
            ];
            for (va, vb, pa, pb) in edges {
                if (va < 0.0 && vb >= 0.0) || (vb < 0.0 && va >= 0.0) {
                    let t = va / (va - vb);
                    pts.push([pa[0] + t * (pb[0] - pa[0]), pa[1] + t * (pb[1] - pa[1])]);
                }
            }
            if pts.len() >= 2 {
                let mid = [0.5 * (pts[0][0] + pts[1][0]), 0.5 * (pts[0][1] + pts[1][1])];
                if point_in_contours(mid, contours) {
                    segs.push([pts[0], pts[1]]);
                }
            }
            if pts.len() == 4 {
                let mid = [0.5 * (pts[2][0] + pts[3][0]), 0.5 * (pts[2][1] + pts[3][1])];
                if point_in_contours(mid, contours) {
                    segs.push([pts[2], pts[3]]);
                }
            }
        }
    }
    segs
}

/// Slices a grounded mesh into one FDM layer toolpath at height `z` (mm).
#[must_use]
pub fn slice_fdm(mesh: &Mesh, z: f64, cfg: &FdmConfig) -> FdmLayer {
    let z_eps = z + 1.37e-5;
    let raw = intersect_plane(mesh, z_eps);
    let all_segs: Vec<[[f64; 2]; 2]> = raw.iter().map(|&(s, _)| s).collect();
    let outer_contours = stitch_loops(&all_segs);

    // Overhang warning segments (skip bottom bed-contact layer).
    let overhang_limit = -cfg.overhang_angle_deg.to_radians().cos();
    let overhang_segments: Vec<[[f64; 2]; 2]> = if z > cfg.layer_height * 1.25 {
        raw.iter()
            .filter(|(_, n)| n[2] < overhang_limit)
            .map(|&(s, _)| s)
            .collect()
    } else {
        Vec::new()
    };

    // Build concentric inward perimeter walls.
    let mut walls: Vec<Vec<Contour>> = Vec::new();
    let count = cfg.wall_count.max(1);
    let mut current = outer_contours.clone();
    for wi in 0..count {
        let inset = if wi == 0 {
            cfg.nozzle_width * 0.5
        } else {
            cfg.nozzle_width
        };
        let next: Vec<Contour> = current
            .iter()
            .filter_map(|c| offset_contour(c, inset))
            .collect();
        if next.is_empty() {
            break;
        }
        walls.push(next.clone());
        current = next;
    }

    // Infill is clipped strictly inside the innermost wall loop.
    let infill_bounds = if let Some(inner) = walls.last() {
        inner
    } else {
        &outer_contours
    };
    let density = cfg.infill_density.clamp(0.0, 0.8);
    let layer_idx = (z / cfg.layer_height.max(0.05)).round() as i32;
    let infill_segments = if density > 0.01 && !infill_bounds.is_empty() {
        let spacing = (cfg.nozzle_width / density).clamp(1.6, 18.0);
        match cfg.infill_kind {
            InfillKind::Rectilinear => {
                let angle = if layer_idx % 2 == 0 { 45.0 } else { -45.0 };
                generate_hatch(infill_bounds, spacing, angle)
            }
            InfillKind::Grid => {
                let mut s = generate_hatch(infill_bounds, spacing * 1.35, 45.0);
                s.extend(generate_hatch(infill_bounds, spacing * 1.35, -45.0));
                s
            }
            InfillKind::Triangles => {
                let sp = spacing * 1.65;
                let mut s = generate_hatch(infill_bounds, sp, 0.0);
                s.extend(generate_hatch(infill_bounds, sp, 60.0));
                s.extend(generate_hatch(infill_bounds, sp, 120.0));
                s
            }
            InfillKind::Gyroid => generate_gyroid(infill_bounds, z, spacing),
        }
    } else {
        Vec::new()
    };

    // Travel moves and extrusion statistics.
    let mut extrusion_mm = 0.0;
    let mut travel_segments = Vec::new();
    let mut travel_mm = 0.0;
    let mut pen = [0.0, 0.0];
    let mut gcode_preview = vec![
        format!(
            "; Layer Z={z:.2}mm walls={count} infill={:.0}%",
            density * 100.0
        ),
        format!("G0 Z{z:.2} F600"),
    ];
    let mut e_acc = 0.0;
    let e_per_mm = (cfg.nozzle_width * cfg.layer_height) / (PI * 0.875 * 0.875);

    for ring in &walls {
        for c in ring {
            if let Some(&first) = c.points.first() {
                let tlen = dist(pen, first);
                if tlen > 0.5 {
                    travel_segments.push([pen, first]);
                    travel_mm += tlen;
                    if gcode_preview.len() < 12 {
                        gcode_preview.push(format!("G0 X{:.2} Y{:.2} F6000", first[0], first[1]));
                    }
                }
                for i in 0..c.points.len() {
                    let a = c.points[i];
                    let b = c.points[(i + 1) % c.points.len()];
                    let d = dist(a, b);
                    extrusion_mm += d;
                    e_acc += d * e_per_mm;
                    if gcode_preview.len() < 12 {
                        gcode_preview
                            .push(format!("G1 X{:.2} Y{:.2} E{:.4} F1800", b[0], b[1], e_acc));
                    }
                }
                pen = first;
            }
        }
    }
    for &[a, b] in &infill_segments {
        let tlen = dist(pen, a);
        if tlen > 0.8 {
            travel_segments.push([pen, a]);
            travel_mm += tlen;
        }
        let d = dist(a, b);
        extrusion_mm += d;
        e_acc += d * e_per_mm;
        if gcode_preview.len() < 12 {
            gcode_preview.push(format!("G1 X{:.2} Y{:.2} E{:.4} F2400", b[0], b[1], e_acc));
        }
        pen = b;
    }

    let area_mm2: f64 = outer_contours.iter().map(|c| c.area).sum::<f64>().max(0.0);
    let overhang_mm: f64 = overhang_segments.iter().map(|s| dist(s[0], s[1])).sum();

    FdmLayer {
        z,
        outer_contours,
        walls,
        infill_segments,
        overhang_segments,
        travel_segments,
        area_mm2,
        extrusion_mm,
        travel_mm,
        overhang_mm,
        gcode_preview,
    }
}

fn resin_window(mesh: &Mesh) -> ([f64; 2], [f64; 2]) {
    let (lo, hi) = mesh.bounds();
    let cx = 0.5 * (lo[0] + hi[0]);
    let cy = 0.5 * (lo[1] + hi[1]);
    let half = 0.5 * (hi[0] - lo[0]).max(hi[1] - lo[1]).max(10.0) + 3.0;
    ([cx - half, cy - half], [cx + half, cy + half])
}

fn rasterize_contours(
    contours: &[Contour],
    lo: [f64; 2],
    hi: [f64; 2],
    grid: usize,
    anti_alias: bool,
) -> Vec<u8> {
    let mut img = vec![0u8; grid * grid];
    if contours.is_empty() {
        return img;
    }
    let w = hi[0] - lo[0];
    let h = hi[1] - lo[1];
    let subs: &[(f64, f64)] = if anti_alias {
        &[(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
    } else {
        &[(0.5, 0.5)]
    };
    let sub_weight = 255.0 / subs.len() as f64;
    for iy in 0..grid {
        for ix in 0..grid {
            let mut hits = 0.0;
            for &(ox, oy) in subs {
                let x = lo[0] + (ix as f64 + ox) * w / grid as f64;
                let y = lo[1] + (iy as f64 + oy) * h / grid as f64;
                if point_in_contours([x, y], contours) {
                    hits += 1.0;
                }
            }
            img[iy * grid + ix] = (hits * sub_weight).round().min(255.0) as u8;
        }
    }
    img
}

/// Computes the complete resin MSLA layer stack, including floating islands and sealed suction cups.
#[must_use]
pub fn slice_resin_stack(mesh: &Mesh, cfg: &ResinConfig) -> Vec<ResinLayer> {
    let (_, hi3) = mesh.bounds();
    let max_z = hi3[2].max(cfg.layer_height);
    let step = cfg.layer_height.max(0.25);
    let total_layers = ((max_z / step).floor() as usize).max(1);
    let grid = cfg.grid_size.clamp(24, 160);
    let (lo, hi) = resin_window(mesh);
    let cell_w = (hi[0] - lo[0]) / grid as f64;
    let cell_h = (hi[1] - lo[1]) / grid as f64;
    let cell_area = cell_w * cell_h;

    let mut out = Vec::with_capacity(total_layers);
    let mut prev_exposure = vec![0u8; grid * grid];
    // Pixels connected to the outside resin vat on the previous layer (open air / resin flow).
    let mut prev_vented = vec![true; grid * grid];

    for li in 0..total_layers {
        let z = (li as f64 + 0.5) * step;
        let contours = slice_contours(mesh, z);
        let exposure = rasterize_contours(&contours, lo, hi, grid, cfg.anti_alias);

        // 1. Floating island detection: lit 4-connected components with no support overlap below.
        let mut island_mask = vec![0u8; grid * grid];
        let mut island_count = 0usize;
        let mut support_points = Vec::new();
        if li > 0 {
            let mut visited = vec![false; grid * grid];
            let mut queue = VecDeque::new();
            for start in 0..(grid * grid) {
                if exposure[start] < 64 || visited[start] {
                    continue;
                }
                visited[start] = true;
                queue.push_back(start);
                let mut comp = Vec::new();
                let mut supported = false;
                while let Some(idx) = queue.pop_front() {
                    comp.push(idx);
                    let x = idx % grid;
                    let y = idx / grid;
                    // Check 3x3 neighborhood on previous layer to tolerate steep angled layers.
                    let x0 = x.saturating_sub(1);
                    let y0 = y.saturating_sub(1);
                    let x1 = (x + 1).min(grid - 1);
                    let y1 = (y + 1).min(grid - 1);
                    if !supported {
                        'chk: for ny in y0..=y1 {
                            for nx in x0..=x1 {
                                if prev_exposure[ny * grid + nx] >= 64 {
                                    supported = true;
                                    break 'chk;
                                }
                            }
                        }
                    }
                    for (nx, ny) in [
                        (x.wrapping_sub(1), y),
                        (x + 1, y),
                        (x, y.wrapping_sub(1)),
                        (x, y + 1),
                    ] {
                        if nx < grid && ny < grid {
                            let ni = ny * grid + nx;
                            if !visited[ni] && exposure[ni] >= 64 {
                                visited[ni] = true;
                                queue.push_back(ni);
                            }
                        }
                    }
                }
                if !supported && comp.len() >= 2 {
                    island_count += 1;
                    let mut sx = 0.0;
                    let mut sy = 0.0;
                    for &idx in &comp {
                        island_mask[idx] = 255;
                        sx += (idx % grid) as f64 + 0.5;
                        sy += (idx / grid) as f64 + 0.5;
                    }
                    let inv = 1.0 / comp.len() as f64;
                    support_points.push([lo[0] + sx * inv * cell_w, lo[1] + sy * inv * cell_h]);
                }
            }
        }

        // 2. Suction-cup detection: empty pixels sealed from outside air and from vented lower layers.
        let mut vented = vec![false; grid * grid];
        let mut vq = VecDeque::new();
        for idx in 0..(grid * grid) {
            if exposure[idx] >= 128 {
                continue;
            }
            let x = idx % grid;
            let y = idx / grid;
            let on_border = x == 0 || y == 0 || x + 1 == grid || y + 1 == grid;
            if on_border || (li > 0 && prev_vented[idx]) {
                vented[idx] = true;
                vq.push_back(idx);
            }
        }
        while let Some(idx) = vq.pop_front() {
            let x = idx % grid;
            let y = idx / grid;
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx < grid && ny < grid {
                    let ni = ny * grid + nx;
                    if !vented[ni] && exposure[ni] < 128 {
                        vented[ni] = true;
                        vq.push_back(ni);
                    }
                }
            }
        }

        // On layer 0, any enclosed pocket is sealed against the build plate, so mark it unvented
        // for the next layer (li > 0 actually pulls suction off the FEP film).
        let mut suction_mask = vec![0u8; grid * grid];
        let mut suction_cup_count = 0usize;
        if li > 0 {
            let mut seen = vec![false; grid * grid];
            let mut sq = VecDeque::new();
            for start in 0..(grid * grid) {
                if exposure[start] >= 128 || vented[start] || seen[start] {
                    continue;
                }
                seen[start] = true;
                sq.push_back(start);
                let mut comp = Vec::new();
                while let Some(idx) = sq.pop_front() {
                    comp.push(idx);
                    let x = idx % grid;
                    let y = idx / grid;
                    for (nx, ny) in [
                        (x.wrapping_sub(1), y),
                        (x + 1, y),
                        (x, y.wrapping_sub(1)),
                        (x, y + 1),
                    ] {
                        if nx < grid && ny < grid {
                            let ni = ny * grid + nx;
                            if !seen[ni] && exposure[ni] < 128 && !vented[ni] {
                                seen[ni] = true;
                                sq.push_back(ni);
                            }
                        }
                    }
                }
                if comp.len() >= 6 {
                    suction_cup_count += 1;
                    for &idx in &comp {
                        suction_mask[idx] = 255;
                    }
                }
            }
        }

        let lit_sum: f64 = exposure.iter().map(|&v| f64::from(v) / 255.0).sum();
        let cured_area_mm2 = lit_sum * cell_area;
        let suction_area = suction_mask.iter().filter(|&&v| v > 0).count() as f64 * cell_area;
        let peel_force_proxy = cured_area_mm2 + suction_area * 1.4;

        out.push(ResinLayer {
            z,
            layer_index: li,
            total_layers,
            grid_size: grid,
            bounds_min: lo,
            bounds_max: hi,
            prev_exposure,
            island_mask,
            suction_mask,
            island_count,
            suction_cup_count,
            support_points,
            cured_area_mm2,
            peel_force_proxy,
            exposure: exposure.clone(),
        });

        prev_exposure = exposure;
        prev_vented = vented;
    }
    out
}

/// Returns per-layer cured area, island count, and suction-cup count for orientation analysis.
#[must_use]
pub fn resin_profile(mesh: &Mesh, cfg: &ResinConfig) -> Vec<LayerSummary> {
    slice_resin_stack(mesh, cfg)
        .into_iter()
        .map(|l| LayerSummary {
            z: l.z,
            cured_area_mm2: l.cured_area_mm2,
            island_count: l.island_count,
            suction_cup_count: l.suction_cup_count,
        })
        .collect()
}
