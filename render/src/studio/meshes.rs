//! Uploaded meshes.

use std::collections::{HashMap, HashSet};

use wgpu::BufferUsages;

use super::gpu::{Buffer, Gpu};
use super::math::{length, sub, Bounds};
use super::types::{MeshData, MeshVertex};

pub(super) struct Mesh {
    pub vertices: Buffer,
    pub indices: Buffer,
    pub index_count: u32,
    pub bounds: Bounds,
    /// Usual length of an edge.
    pub edge: f32,
    /// Pairs of indices, one per edge. Made when the wireframe is shown for the first time.
    pub edges: Option<(Buffer, u32)>,
    /// Indices on the card, to see whether an update changes them.
    source: Vec<u32>,
    /// Vertices with the same place count as one, so that no edge is drawn twice.
    twins: Vec<u32>,
}

impl Mesh {
    pub fn new(gpu: &Gpu, mesh: &MeshData) -> Self {
        let source = valid_triangles(mesh);
        Self {
            vertices: filled(gpu, "vertices", BufferUsages::VERTEX, &mesh.vertices),
            indices: filled(gpu, "indices", BufferUsages::INDEX, &source),
            index_count: source.len() as u32,
            bounds: bounds_of(&mesh.vertices),
            edge: usual_edge(&mesh.vertices, &source),
            edges: None,
            twins: twins(mesh),
            source,
        }
    }

    /// Only sends the vertices if the triangles stay the same.
    pub fn update(&mut self, gpu: &Gpu, mesh: &MeshData) {
        if self.source != mesh.indices || self.twins.len() != mesh.vertices.len() {
            *self = Self::new(gpu, mesh);
            return;
        }
        gpu.queue.write_buffer(
            &self.vertices.raw,
            0,
            crate::backend::bytes::cast_slice(&mesh.vertices),
        );
        self.bounds = bounds_of(&mesh.vertices);
    }

    pub fn make_edges(&mut self, gpu: &Gpu) {
        if self.edges.is_some() {
            return;
        }
        let mut seen = HashSet::new();
        let mut pairs = Vec::new();
        for triangle in self.source.as_chunks::<3>().0 {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = (triangle[a], triangle[b]);
                let (p, q) = (self.twins[a as usize], self.twins[b as usize]);
                if seen.insert((p.min(q), p.max(q))) {
                    pairs.extend([a, b]);
                }
            }
        }
        let count = pairs.len() as u32;
        self.edges = Some((filled(gpu, "edges", BufferUsages::INDEX, &pairs), count));
    }
}

fn filled<T: crate::backend::bytes::Pod>(
    gpu: &Gpu,
    label: &str,
    usage: BufferUsages,
    data: &[T],
) -> Buffer {
    let buffer = gpu.buffer(label, usage, size_of_val(data) as u64);
    gpu.queue
        .write_buffer(&buffer.raw, 0, crate::backend::bytes::cast_slice(data));
    buffer
}

fn bounds_of(vertices: &[MeshVertex]) -> Bounds {
    Bounds::of(vertices.iter().map(|v| v.position))
}

/// Mean over some triangles.
fn usual_edge(vertices: &[MeshVertex], indices: &[u32]) -> f32 {
    let step = (indices.len() / 3).div_ceil(64).max(1);
    let (mut sum, mut count) = (0.0, 0.0_f32);
    for triangle in indices.as_chunks::<3>().0.iter().step_by(step) {
        let [a, b] = [0, 1].map(|i| vertices[triangle[i] as usize].position);
        sum += length(sub(a, b));
        count += 1.0;
    }
    sum / count.max(1.0)
}

/// WebGL reads any memory for an index that is too large, so such triangles are left out.
fn valid_triangles(mesh: &MeshData) -> Vec<u32> {
    let count = mesh.vertices.len() as u32;
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|triangle| triangle.iter().all(|&i| i < count))
        .flatten()
        .copied()
        .collect()
}

fn twins(mesh: &MeshData) -> Vec<u32> {
    let mut first = HashMap::new();
    mesh.vertices
        .iter()
        .zip(0..)
        .map(|(v, index)| *first.entry(v.position.map(f32::to_bits)).or_insert(index))
        .collect()
}
