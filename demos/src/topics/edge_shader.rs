//! Bindings of [`algorithms::rendering::edge_shader`], and the things that its page draws.

use crate::mesh::{duck, duck_distance};
use algorithms::rendering::edge_shader::{Buffers, Filter, Operator};
use geometry::TriMesh;
use wasm_bindgen::prelude::*;

/// The largest number that three bytes can hold.
const THREE_BYTES: f32 = 16_777_215.0;

/// The lines around things, computed without a graphics card.
#[wasm_bindgen]
pub struct EdgeFilter {
    filter: Filter,
}

#[wasm_bindgen]
impl EdgeFilter {
    /// `operator` is `sobel` or `roberts`, `reach` is the way to the compared pixels, and `limits`
    /// are the smallest changes of color, distance and normal that count.
    #[wasm_bindgen(constructor)]
    pub fn new(operator: &str, reach: usize, limits: &[f32], bends: bool) -> Result<Self, String> {
        let operator = match operator {
            "sobel" => Operator::Sobel,
            "roberts" => Operator::Roberts,
            _ => return Err(format!("no operator “{operator}”")),
        };
        let limits: [f32; 3] = limits
            .try_into()
            .map_err(|_| format!("expected 3 limits, got {}", limits.len()))?;
        if !(1..=64).contains(&reach) || !limits.iter().all(|v| v.is_finite() && *v > 0.0) {
            return Err("the reach is from 1 to 64, and the limits are above 0".to_owned());
        }
        let filter = Filter {
            operator,
            reach,
            limits,
            bends,
        };
        Ok(Self { filter })
    }

    /// Takes the buffers of the shader with four bytes per pixel. The last two can be empty.
    ///
    /// Gives how strong the lines from color, distance and normals are, as three bytes per pixel.
    pub fn lines(
        &self,
        width: usize,
        color: &[u8],
        nearness: &[u8],
        normals: &[u8],
    ) -> Result<Vec<u8>, String> {
        let same = |buffer: &[u8]| buffer.is_empty() || buffer.len() == color.len();
        if width == 0
            || color.is_empty()
            || !color.len().is_multiple_of(4 * width)
            || !same(nearness)
            || !same(normals)
        {
            return Err(format!("the buffers do not fit to rows of {width} pixels"));
        }
        let read = |bytes: &[u8], from: f32, unit: f32| -> Vec<[f32; 3]> {
            let (pixels, _) = bytes.as_chunks::<4>();
            let value = |v: u8| (f32::from(v) - from) / unit;
            pixels
                .iter()
                .map(|&[r, g, b, _]| [value(r), value(g), value(b)])
                .collect()
        };
        let (packed, _) = nearness.as_chunks::<4>();
        let unpack =
            |&[r, g, b, _]: &[u8; 4]| f32::from(r) * 65536.0 + f32::from(g) * 256.0 + f32::from(b);
        let lines = self.filter.lines(&Buffers {
            width,
            color: &read(color, 0.0, 255.0),
            nearness: &packed
                .iter()
                .map(|p| unpack(p) / THREE_BYTES)
                .collect::<Vec<_>>(),
            normals: &read(normals, 128.0, 127.0),
        });
        let byte = |v: f32| (255.0 * v).round() as u8;
        Ok(lines.iter().flat_map(|line| line.map(byte)).collect())
    }

    /// One column of pixels in front of an eye that looks at a box on a floor, with a wall behind.
    ///
    /// `eye` is the height of the eye, `box_at` has the front, the back and the height of the box,
    /// and `wall` is the distance of the wall. The pixels go from the slope `up` to `down`.
    ///
    /// Gives six numbers for each of `count` pixels: x and y of the place that it sees, one divided
    /// by the distance, the change, the strength of the line, and the slope of its ray.
    pub fn column(
        &self,
        eye: f32,
        box_at: &[f32],
        wall: f32,
        slopes: &[f32],
        count: usize,
    ) -> Result<Vec<f32>, String> {
        let (&[front, back, height], &[up, down]) = (box_at, slopes) else {
            return Err("a box has 3 numbers, and the slopes are 2".to_owned());
        };
        let count = count.clamp(2, 400);
        let slope = |i: usize| up + (down - up) * (i as f32 + 0.5) / count as f32;
        let place = |slope: f32| {
            let at_front = eye + slope * front;
            let top = (height - eye) / slope;
            let floor = -eye / slope;
            if (0.0..=height).contains(&at_front) {
                front
            } else if slope < 0.0 && (front..=back).contains(&top) {
                top
            } else if slope < 0.0 && floor < wall {
                floor
            } else {
                wall
            }
        };
        let far: Vec<f32> = (0..count).map(|i| place(slope(i))).collect();
        let nearness: Vec<f32> = far.iter().map(|x| 1.0 / x).collect();
        let buffers = Buffers {
            width: 1,
            color: &[],
            nearness: &nearness,
            normals: &[],
        };
        let lines = self.filter.lines(&buffers);
        Ok((0..count)
            .flat_map(|i| {
                let change = self.filter.changes(&buffers, 0, i)[1];
                let (x, slope) = (far[i], slope(i));
                [x, eye + slope * x, nearness[i], change, lines[i][1], slope]
            })
            .collect())
    }
}

/// The corners of all triangles with their own normals, so that the edges of a box stay sharp.
fn sharp(mesh: &TriMesh) -> Vec<([f32; 3], [f32; 3])> {
    let mut out = Vec::with_capacity(3 * mesh.indices.len());
    for triangle in &mesh.indices {
        let mut single = TriMesh {
            positions: triangle.map(|i| mesh.positions[i as usize]).to_vec(),
            indices: vec![[0, 1, 2]],
            normals: None,
        };
        single.compute_normals();
        out.extend(
            single
                .positions
                .into_iter()
                .zip(single.normals.unwrap_or_default()),
        );
    }
    out
}

/// The corners of all triangles with normals that change smoothly.
fn smooth(mut mesh: TriMesh) -> Vec<([f32; 3], [f32; 3])> {
    mesh.compute_normals();
    let normals = mesh.normals.unwrap_or_default();
    let corners = mesh.indices.iter().flatten().map(|i| *i as usize);
    corners.map(|i| (mesh.positions[i], normals[i])).collect()
}

/// A duck, a box and a ring on a round plate, as corners of triangles.
///
/// Seven numbers for each corner: the point, the normal, and what it is: 0 for the plate, 1 for the
/// duck, 2 for the box and 3 for the ring.
#[wasm_bindgen(js_name = edgeScene)]
#[must_use]
pub fn edge_scene(cells: usize) -> Vec<f32> {
    // The direction in which the distance grows is smoother than the normals of the triangles.
    let distance = duck_distance();
    let normal = |p: [f32; 3]| {
        let slope = std::array::from_fn::<f32, 3, _>(|k| {
            let at = |step: f32| {
                distance(std::array::from_fn(|i| {
                    p[i] + if i == k { step } else { 0.0 }
                }))
            };
            at(0.01) - at(-0.01)
        });
        let length = slope.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        slope.map(|v| v / length)
    };
    let mesh = duck(cells);
    let mesh = mesh.mesh();
    let corners = mesh.indices.iter().flatten();
    let corners = corners.map(|i| mesh.positions[*i as usize]);
    let bird = corners.map(|p| (p, normal(p))).collect();
    let things = [
        (
            sharp(&TriMesh::cylinder(1.95, 0.05, 96)),
            [0.0, -0.67, 0.15],
        ),
        (bird, [0.0, 0.0, -0.1]),
        (
            sharp(&TriMesh::cuboid([0.3, 0.3, 0.3])),
            [-1.0, -0.32, 0.98],
        ),
        (
            smooth(TriMesh::torus(0.34, 0.11, 64, 24)),
            [0.75, -0.51, 1.1],
        ),
    ];
    let mut out = Vec::new();
    for (kind, (corners, shift)) in things.into_iter().enumerate() {
        for (point, normal) in corners {
            out.extend(std::array::from_fn::<_, 3, _>(|k| point[k] + shift[k]));
            out.extend(normal);
            out.push(kind as f32);
        }
    }
    out
}
