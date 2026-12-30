//! 3D transform gizmo: translate, rotate, scale handles drawn as an overlay.

mod pick;

pub use pick::{pick_gizmo_handle, GizmoAxis};

use crate::backend::Vertex;

/// Gizmo interaction mode: which handles are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GizmoMode {
    /// Translate: three axis arrows (X red, Y green, Z blue).
    #[default]
    Translate,
    /// Rotate: three axis arcs (same colors).
    Rotate,
    /// Scale: three axis lines with box handles (same colors).
    Scale,
}

/// Triangles of the handles.
#[derive(Clone, Debug)]
pub struct GizmoMesh {
    /// Corners in the space of the entity.
    pub vertices: Vec<Vertex>,
    /// Three indices per triangle.
    pub indices: Vec<u16>,
}

/// Axis colors (X, Y, Z) for gizmo handles — bright red, green, blue so the gizmo is clearly visible.
pub const GIZMO_X_COLOR: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
pub const GIZMO_Y_COLOR: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
pub const GIZMO_Z_COLOR: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// Default gizmo size (length of each axis).
pub const GIZMO_DEFAULT_SIZE: f32 = 0.9;

fn vertex(x: f32, y: f32, z: f32, color: [f32; 4]) -> Vertex {
    Vertex {
        position: [x, y, z],
        uv: [0.0, 0.0],
        color,
        rect_min: [0.0, 0.0],
        rect_max: [0.0, 0.0],
        corner_radius: 0.0,
    }
}

/// Build the handles for the given mode.
#[must_use]
pub fn gizmo_mesh(mode: GizmoMode, size: f32) -> GizmoMesh {
    let (vertices, indices) = match mode {
        GizmoMode::Rotate => gizmo_mesh_rotate(size),
        // Scale has the same handles as translate for now.
        GizmoMode::Translate | GizmoMode::Scale => gizmo_mesh_translate(size),
    };
    GizmoMesh { vertices, indices }
}

/// Push a box (8 vertices, 12 indices) with CCW winding.
fn push_axis_box(
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u16>,
    base: u16,
    corners: [[f32; 3]; 8],
    color: [f32; 4],
) {
    for p in &corners {
        vertices.push(vertex(p[0], p[1], p[2], color));
    }
    let mut quad = |a: u16, b: u16, c: u16, d: u16| {
        indices.push(base + a);
        indices.push(base + b);
        indices.push(base + c);
        indices.push(base + c);
        indices.push(base + d);
        indices.push(base + a);
    };
    quad(0, 1, 2, 3);
    quad(5, 4, 7, 6);
    quad(4, 0, 3, 7);
    quad(1, 5, 6, 2);
    quad(3, 2, 6, 7);
    quad(4, 5, 1, 0);
}

/// Translate: three thin boxes (shafts) along X, Y, Z.
fn gizmo_mesh_translate(size: f32) -> (Vec<Vertex>, Vec<u16>) {
    let t = 0.015_f32;
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);

    push_axis_box(
        &mut vertices,
        &mut indices,
        0,
        [
            [0.0, -t, -t],
            [size, -t, -t],
            [size, t, -t],
            [0.0, t, -t],
            [0.0, -t, t],
            [size, -t, t],
            [size, t, t],
            [0.0, t, t],
        ],
        GIZMO_X_COLOR,
    );
    push_axis_box(
        &mut vertices,
        &mut indices,
        8,
        [
            [-t, 0.0, -t],
            [t, 0.0, -t],
            [t, size, -t],
            [-t, size, -t],
            [-t, 0.0, t],
            [t, 0.0, t],
            [t, size, t],
            [-t, size, t],
        ],
        GIZMO_Y_COLOR,
    );
    push_axis_box(
        &mut vertices,
        &mut indices,
        16,
        [
            [-t, -t, 0.0],
            [t, -t, 0.0],
            [t, -t, size],
            [-t, -t, size],
            [-t, t, 0.0],
            [t, t, 0.0],
            [t, t, size],
            [-t, t, size],
        ],
        GIZMO_Z_COLOR,
    );

    (vertices, indices)
}

/// Tube radius for rotation rings (relative to size).
const RING_TUBE_RATIO: f32 = 0.02;

/// Rotate: three rings, one around each axis.
fn gizmo_mesh_rotate(size: f32) -> (Vec<Vertex>, Vec<u16>) {
    const AROUND: u16 = 64;
    const TUBE: u16 = 8;
    let radius = size * RING_TUBE_RATIO;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for (axis, color) in [GIZMO_X_COLOR, GIZMO_Y_COLOR, GIZMO_Z_COLOR]
        .into_iter()
        .enumerate()
    {
        let base = vertices.len() as u16;
        for i in 0..=AROUND {
            let (s, c) = (std::f32::consts::TAU * f32::from(i) / f32::from(AROUND)).sin_cos();
            for j in 0..=TUBE {
                let (ts, tc) = (std::f32::consts::TAU * f32::from(j) / f32::from(TUBE)).sin_cos();
                let reach = size + radius * tc;
                let mut place = [0.0; 3];
                place[axis] = radius * ts;
                place[(axis + 1) % 3] = reach * c;
                place[(axis + 2) % 3] = reach * s;
                vertices.push(vertex(place[0], place[1], place[2], color));
            }
        }
        for i in 0..AROUND {
            for j in 0..TUBE {
                let a = base + i * (TUBE + 1) + j;
                let b = a + TUBE + 1;
                indices.extend([a, a + 1, b + 1, b + 1, b, a]);
            }
        }
    }
    (vertices, indices)
}
