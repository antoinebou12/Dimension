//! Cloth that the pointer can pull, and the hash grid that finds near particles.

use super::{check, check_index};
use algorithms::more_statistic::Pcg32;
use algorithms::simulation::cloth::{Ball, Cloth};
use algorithms::simulation::hash_grid::HashGrid;
use wasm_bindgen::prelude::*;

/// A sheet of cloth.
#[wasm_bindgen]
pub struct ClothLab {
    cloth: Cloth,
}

#[wasm_bindgen]
impl ClothLab {
    /// A sheet of `columns` × `rows` particles. It lies flat, or stands upright with a small bend.
    #[wasm_bindgen(constructor)]
    pub fn new(
        columns: usize,
        rows: usize,
        spacing: f32,
        height: f32,
        upright: bool,
    ) -> Result<ClothLab, String> {
        check("the number of columns", columns as f64, 2.0..=300.0)?;
        check("the number of rows", rows as f64, 2.0..=300.0)?;
        check("the spacing", f64::from(spacing), 1e-3..=10.0)?;
        let mut cloth = Cloth::sheet(columns, rows, spacing, 0.2);
        for x in &mut cloth.positions {
            if upright {
                // A perfect plane would stand on its edge. The bend decides where it folds.
                *x = [
                    x[0],
                    height - x[2],
                    0.4 * spacing * (x[2] / spacing * 0.7).sin(),
                ];
            } else {
                x[1] = height;
            }
        }
        Ok(Self { cloth })
    }

    /// Holds a particle where it is.
    pub fn pin(&mut self, index: usize) -> Result<(), String> {
        let count = self.cloth.positions.len();
        self.cloth.pin(check_index("particle", index, count)?);
        Ok(())
    }

    /// Takes a particle in the hand, which goes to a place during the next step.
    pub fn grab(&mut self, index: usize, x: f32, y: f32, z: f32) -> Result<(), String> {
        let count = self.cloth.positions.len();
        self.cloth
            .grab(check_index("particle", index, count)?, [x, y, z]);
        Ok(())
    }

    /// Lets go of the particle in the hand.
    pub fn release(&mut self) {
        self.cloth.release();
    }

    /// Puts a ball in the way. A radius of 0 takes it away.
    #[wasm_bindgen(js_name = setBall)]
    pub fn set_ball(&mut self, x: f32, y: f32, z: f32, radius: f32) {
        let ball = Ball {
            center: [x, y, z],
            radius,
        };
        self.cloth.ball = (radius > 0.0).then_some(ball);
    }

    /// Puts a floor at a height.
    #[wasm_bindgen(js_name = setFloor)]
    pub fn set_floor(&mut self, height: f32) {
        self.cloth.floor = Some(height);
    }

    /// Velocity of the air.
    #[wasm_bindgen(js_name = setWind)]
    pub fn set_wind(&mut self, x: f32, y: f32, z: f32) {
        self.cloth.wind = [x, y, z];
    }

    /// Small steps in one step, and rounds of corrections in one small step.
    #[wasm_bindgen(js_name = setSteps)]
    pub fn set_steps(&mut self, substeps: usize, iterations: usize) {
        self.cloth.substeps = substeps.clamp(1, 1000);
        self.cloth.iterations = iterations.clamp(1, 1000);
    }

    /// How much the folds give way.
    #[wasm_bindgen(js_name = setBending)]
    pub fn set_bending(&mut self, compliance: f32) {
        self.cloth.bend_compliance = compliance.max(0.0);
    }

    /// Whether the cloth feels itself, and how well it grips.
    #[wasm_bindgen(js_name = setSurface)]
    pub fn set_surface(&mut self, self_collision: bool, friction: f32) {
        self.cloth.self_collision = self_collision;
        self.cloth.friction = friction.max(0.0);
    }

    /// Moves the cloth.
    pub fn step(&mut self, time: f32) {
        self.cloth.step(time);
    }

    /// Three numbers for each particle.
    pub fn positions(&self) -> Vec<f32> {
        self.cloth.positions.as_flattened().to_vec()
    }

    /// Three particles for each triangle.
    pub fn triangles(&self) -> Vec<u32> {
        self.cloth.triangles.as_flattened().to_vec()
    }

    /// Number of links along the edges and across the folds.
    pub fn links(&self) -> Vec<usize> {
        vec![
            self.cloth.stretch_links().len(),
            self.cloth.bend_links().len(),
        ]
    }

    /// The distance that two layers keep.
    #[wasm_bindgen(getter)]
    pub fn thickness(&self) -> f32 {
        self.cloth.thickness
    }

    /// How much longer the edges are than at rest on average, as a part of their length.
    #[wasm_bindgen(js_name = averageStretch)]
    pub fn average_stretch(&self) -> f32 {
        self.cloth.average_stretch()
    }

    /// How many distances the last step measured to find near particles.
    #[wasm_bindgen(js_name = testedPairs)]
    pub fn tested_pairs(&self) -> usize {
        self.cloth.tested_pairs()
    }

    /// Pairs of particles from different layers that are nearer than half the thickness.
    #[wasm_bindgen(js_name = crossedPairs)]
    pub fn crossed_pairs(&self) -> usize {
        self.cloth.crossed_pairs()
    }
}

/// Points in the plane and the hash grid behind them.
#[wasm_bindgen]
pub struct HashLab {
    points: Vec<[f32; 3]>,
    grid: HashGrid,
    size: f32,
}

#[wasm_bindgen]
impl HashLab {
    /// Random points in a rectangle, in cells of the given size.
    #[wasm_bindgen(constructor)]
    pub fn new(
        count: usize,
        width: f32,
        height: f32,
        size: f32,
        seed: u32,
    ) -> Result<HashLab, String> {
        check("the number of points", count as f64, 1.0..=1e6)?;
        check("the size of a cell", f64::from(size), 1e-3..=1e3)?;
        let mut random = Pcg32::new(u64::from(seed));
        let place = |_| [width * random.unit_f32(), height * random.unit_f32(), 0.0];
        let mut lab = Self {
            points: (0..count).map(place).collect(),
            grid: HashGrid::default(),
            size,
        };
        lab.grid.rebuild(&lab.points, size);
        Ok(lab)
    }

    /// Moves a point and builds the table again.
    #[wasm_bindgen(js_name = movePoint)]
    pub fn move_point(&mut self, index: usize, x: f32, y: f32) -> Result<(), String> {
        check_index("point", index, self.points.len())?;
        self.points[index] = [x, y, 0.0];
        self.grid.rebuild(&self.points, self.size);
        Ok(())
    }

    /// Two numbers for each point.
    pub fn points(&self) -> Vec<f32> {
        self.points.iter().flat_map(|p| [p[0], p[1]]).collect()
    }

    /// The slot of a cell in the table.
    pub fn slot(&self, column: i32, row: i32) -> usize {
        self.grid.slot([column, row, 0])
    }

    /// Where each slot starts in the sorted list, and the length of the list.
    pub fn starts(&self) -> Vec<u32> {
        self.grid.starts().to_vec()
    }

    /// The numbers of the points, sorted by slot.
    pub fn sorted(&self) -> Vec<u32> {
        self.grid.sorted().collect()
    }

    /// The points in the cells around a point, without itself.
    pub fn near(&self, index: usize) -> Result<Vec<u32>, String> {
        check_index("point", index, self.points.len())?;
        let mut found = Vec::new();
        self.grid.visit_near(self.points[index], |i| {
            if i as usize != index {
                found.push(i);
            }
        });
        Ok(found)
    }

    /// How many distances it takes to find all pairs that are nearer than a cell, and how many
    /// pairs there are.
    pub fn pairs(&self) -> Vec<usize> {
        let mut found = 0;
        let tested = self
            .grid
            .visit_pairs(&self.points, self.size, |_, _| found += 1);
        vec![tested, found]
    }
}
