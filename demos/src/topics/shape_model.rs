//! Bindings of `algorithms::learning::shape_model` for the page about models that make shapes.

use algorithms::learning::shape_model::{FLOW_STEPS, SHAPE_STEPS, ShapeModel, WORDS};
use algorithms::rendering::vector::vec3;
use collision::Aabb;
use geometry::isosurface;
use geometry::wasm::WasmTriMesh;
use wasm_bindgen::prelude::*;

/// The model with its last grid of distances.
#[wasm_bindgen]
pub struct ShapeMaker {
    model: ShapeModel,
    cells: usize,
    grid: Vec<f32>,
    asked: usize,
}

#[wasm_bindgen]
impl ShapeMaker {
    /// Reads the weights from a file. An empty file gives a model that knows nothing.
    #[wasm_bindgen(constructor)]
    pub fn new(weights: &[u8]) -> Result<Self, String> {
        let model = if weights.is_empty() {
            ShapeModel::new(1)
        } else {
            ShapeModel::load(weights).ok_or("the file with the weights has the wrong size")?
        };
        Ok(Self {
            model,
            cells: 0,
            grid: Vec::new(),
            asked: 0,
        })
    }

    /// One lesson for the shapes, and the average error of the distance.
    #[wasm_bindgen(js_name = studyShapes)]
    pub fn study_shapes(&mut self) -> f32 {
        self.model.study_shapes()
    }

    /// One lesson for the flow, and its error.
    #[wasm_bindgen(js_name = studyFlow)]
    pub fn study_flow(&mut self) -> f32 {
        self.model.study_flow()
    }

    /// Lessons so far and lessons in total, first for the shapes and then for the flow.
    pub fn progress(&self) -> Vec<u32> {
        let [shapes, flow] = self.model.steps();
        vec![shapes, SHAPE_STEPS, flow, FLOW_STEPS]
    }

    /// The number of weights of the two networks.
    pub fn weights(&self) -> Vec<usize> {
        self.model.weights().to_vec()
    }

    /// The codes of all examples, two numbers each, the same number of them for each word.
    pub fn codes(&self) -> Vec<f32> {
        self.model.codes().iter().flatten().copied().collect()
    }

    /// Follows the flow for a word. Returns two numbers for each place on the way.
    pub fn generate(&self, word: usize, x: f32, y: f32, steps: u32) -> Result<Vec<f32>, String> {
        if word >= WORDS.len() {
            return Err(format!("there is no word {word}"));
        }
        let way = self.model.generate(word, [x, y], steps.min(1000));
        Ok(way.into_iter().flatten().collect())
    }

    /// Asks for the distances of the shape with this code, on a grid with `cells` cells along each
    /// side. Returns how often the network was asked.
    pub fn decode(&mut self, x: f32, y: f32, cells: usize) -> usize {
        self.cells = cells.clamp(4, 64) / 4 * 4;
        (self.grid, self.asked) = self.model.grid([x, y], self.cells);
        self.asked
    }

    /// The upright plane with this number of the last grid, row by row from the top.
    pub fn slice(&self, z: usize) -> Vec<f32> {
        let side = self.cells + 1;
        let start = z.min(self.cells) * side * side;
        let plane = self.grid.get(start..start + side * side);
        let rows = plane.into_iter().flat_map(|plane| plane.chunks(side).rev());
        rows.flatten().copied().collect()
    }

    /// Triangles for the last grid.
    pub fn mesh(&self) -> WasmTriMesh {
        let side = self.cells + 1;
        let index = |v: f32| ((v + 1.0) * 0.5 * self.cells as f32).round() as usize;
        let at = |p: [f32; 3]| {
            let [x, y, z] = p.map(index);
            self.grid.get(x + side * (y + side * z)).copied()
        };
        let room = Aabb::new([-1.0; 3], [1.0; 3]);
        isosurface(&room, [self.cells; 3], |p| at(p).unwrap_or(1.0)).into()
    }

    /// Triangles of the exact shape of an example, to compare.
    pub fn example(&self, index: usize, cells: usize) -> Result<WasmTriMesh, String> {
        if index >= self.model.codes().len() {
            return Err(format!("there is no example {index}"));
        }
        let shape = self.model.example(index);
        let at = |[x, y, z]: [f32; 3]| shape.sample(vec3(x.into(), y.into(), z.into())).0 as f32;
        let room = Aabb::new([-1.0; 3], [1.0; 3]);
        Ok(isosurface(&room, [cells.clamp(4, 64); 3], at).into())
    }
}
