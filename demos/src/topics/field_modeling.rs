//! Bindings of `algorithms::shapes::field_modeling` for the page about modeling with distances.

use algorithms::rendering::vector::vec3;
use algorithms::shapes::field_modeling::Node;
use collision::Aabb;
use geometry::isosurface;
use geometry::wasm::WasmTriMesh;
use wasm_bindgen::prelude::*;

/// A tree of shapes and operations.
#[wasm_bindgen]
pub struct FieldModel(Node);

#[wasm_bindgen]
impl FieldModel {
    /// Reads the flat list of `Node::parse`.
    #[wasm_bindgen(constructor)]
    pub fn new(list: &[f64]) -> Result<Self, String> {
        Node::parse(list).map(Self).map_err(|e| e.to_string())
    }

    /// The program for the graphics card, which reads its numbers from an array with the name `n`.
    pub fn glsl(&self) -> String {
        self.0.glsl(|i| format!("n[{i}]"))
    }

    /// What belongs into the array `n`.
    pub fn numbers(&self) -> Vec<f32> {
        self.0.numbers().iter().map(|&v| v as f32).collect()
    }

    /// The distance at one point.
    pub fn distance(&self, x: f64, y: f64, z: f64) -> f64 {
        self.0.sample(vec3(x, y, z)).0
    }

    /// The distances on an upright plane at `z`, row by row from the top. The picture is `2 · half`
    /// wide, and its middle is at `x` and `y`.
    pub fn slice(
        &self,
        x: f64,
        y: f64,
        z: f64,
        half: f64,
        width: usize,
        height: usize,
    ) -> Vec<f32> {
        let step = 2.0 * half / width as f64;
        let place = |i: usize, size: usize| (i as f64 + 0.5 - 0.5 * size as f64) * step;
        let one = |i: usize| {
            let p = vec3(x + place(i % width, width), y - place(i / width, height), z);
            self.0.sample(p).0 as f32
        };
        (0..width * height).map(one).collect()
    }

    /// Triangles from marching cubes, with this many cells along each side of a cube around `y`
    /// with the half size `half`.
    pub fn mesh(&self, cells: usize, y: f32, half: f32) -> WasmTriMesh {
        let room = Aabb::new([-half, y - half, -half], [half, y + half, half]);
        let at = |[x, y, z]: [f32; 3]| self.distance(x.into(), y.into(), z.into()) as f32;
        isosurface(&room, [cells.clamp(2, 128); 3], at).into()
    }
}
