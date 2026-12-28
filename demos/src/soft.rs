//! A soft beam in motion, and one of its implicit steps, one iteration at a time.

use physics::nedo::{Nedo, WIDTH};
use physics::{PhysicsWorld, SoftSolverKind, SoftStep};
use wasm_bindgen::prelude::*;

/// A soft beam that is clamped on one side, bent out of shape, and then solved.
///
/// Every solver starts from the same pose and minimizes the same energy, so their residuals can
/// be compared iteration by iteration.
#[wasm_bindgen]
pub struct SoftLab {
    world: PhysicsWorld,
    step: SoftStep,
    kind: SoftSolverKind,
    h: f32,
    iterations: usize,
    /// Vertex that is held, where to, and its inverse mass.
    held: Option<(usize, [f32; 3], f32)>,
}

/// Farthest that a held vertex moves in one step, in meters. A faster hand would tear the beam.
const REACH: f32 = 0.06;

fn solver(name: &str) -> Result<SoftSolverKind, JsError> {
    SoftSolverKind::from_name(name)
        .ok_or_else(|| JsError::new(&format!("unknown soft solver {name:?}")))
}

#[wasm_bindgen]
impl SoftLab {
    /// Creates the beam. `young` is its stiffness in Pa and `h` the step length in seconds.
    ///
    /// `pose` is `"bend"`, `"twist"`, `"stretch"`, `"squash"` or `"noise"`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, young: f32, h: f32, pose: &str) -> Result<SoftLab, JsError> {
        let kind = solver(name)?;
        if !(young > 0.0 && h > 0.0 && young.is_finite() && h.is_finite()) {
            return Err(JsError::new("young and h must be positive"));
        }
        const SPACING: f32 = 0.2;
        let mut world = PhysicsWorld::new();
        world.add_soft_box([0.0; 3], [6, 2, 2], SPACING, 1000.0, young, 0.35);
        let length = 6.0 * SPACING;
        for (i, p) in world.state.particles.iter_mut().enumerate() {
            let s = (p.x[0] + 0.5 * length) / length;
            if s < 1e-3 {
                p.inv_mass = 0.0;
                continue;
            }
            let [_, y, z] = p.x;
            match pose {
                "bend" => p.x[1] += 0.45 * s * s,
                "twist" => {
                    let (sin, cos) = (1.8 * s).sin_cos();
                    (p.x[1], p.x[2]) = (cos * y - sin * z, sin * y + cos * z);
                }
                "stretch" => p.x[0] += 0.5 * s,
                "squash" => p.x[0] -= 0.45 * s,
                "noise" => {
                    // A fixed pattern without structure, so that runs can be compared.
                    let noise = |k: usize| ((i * 37 + k * 101) as f32 * 0.618_034).fract() - 0.5;
                    p.x = std::array::from_fn(|k| p.x[k] + 0.16 * noise(k));
                }
                other => return Err(JsError::new(&format!("unknown pose {other:?}"))),
            }
        }
        world.state.config.soft_solver = kind;
        let step = SoftStep::new(&world.state, 0, h);
        Ok(Self {
            world,
            step,
            kind,
            h,
            iterations: 0,
            held: None,
        })
    }

    /// Lets time pass: `steps` full steps of the engine, each cut into `substeps` with
    /// `iterations` iterations of the solver. Afterwards the next step waits to be looked at.
    pub fn advance(&mut self, steps: usize, substeps: u32, iterations: u32) {
        let config = &mut self.world.state.config;
        config.soft_solver = self.kind;
        config.substeps = substeps.max(1);
        config.solver_iterations = iterations.max(1);
        for _ in 0..steps {
            if let Some((vertex, target, _)) = self.held {
                let x = &mut self.world.state.particles[vertex].x;
                let way: [f32; 3] = std::array::from_fn(|k| target[k] - x[k]);
                let far = way.iter().map(|c| c * c).sum::<f32>().sqrt();
                let share = REACH / far.max(REACH);
                *x = std::array::from_fn(|k| x[k] + share * way[k]);
            }
            self.world.step(self.h);
        }
        self.step = SoftStep::new(&self.world.state, 0, self.h);
        self.iterations = 0;
    }

    /// Holds a vertex and leads it to `target`. The rest of the beam follows.
    pub fn hold(&mut self, vertex: usize, target: &[f32]) -> Result<(), JsError> {
        let target = crate::vector("target", target)?;
        if let Some((held, goal, _)) = &mut self.held
            && *held == vertex
        {
            *goal = target;
            return Ok(());
        }
        self.release();
        let particle = self.world.state.particles.get_mut(vertex);
        let particle = particle.ok_or_else(|| JsError::new(&format!("no vertex {vertex}")))?;
        if particle.inv_mass > 0.0 {
            self.held = Some((vertex, target, particle.inv_mass));
            particle.inv_mass = 0.0;
            particle.v = [0.0; 3];
        }
        Ok(())
    }

    /// Lets go of the held vertex.
    pub fn release(&mut self) {
        if let Some((vertex, _, inv_mass)) = self.held.take() {
            self.world.state.particles[vertex].inv_mass = inv_mass;
        }
    }

    /// Starts the step again from the deformed pose, with the given solver.
    pub fn reset(&mut self, name: &str) -> Result<(), JsError> {
        self.kind = solver(name)?;
        self.step = SoftStep::new(&self.world.state, 0, self.h);
        self.iterations = 0;
        Ok(())
    }

    /// Runs `count` iterations.
    pub fn iterate(&mut self, count: usize) {
        for _ in 0..count {
            self.step.iterate(self.kind);
        }
        self.iterations += count;
    }

    /// Iterations since the start.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn iterations(&self) -> usize {
        self.iterations
    }

    /// Guesses of the neural optimizer in this step that were thrown away for a VBD pass.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn rejected(&self) -> usize {
        self.step.neural_rejected()
    }

    /// Size of the energy gradient: 0 when the step is solved.
    #[must_use]
    pub fn residual(&mut self) -> f32 {
        self.step.residual()
    }

    /// Energy that the solvers minimize.
    #[must_use]
    pub fn energy(&mut self) -> f32 {
        self.step.energy()
    }

    /// Vertex positions, three numbers each.
    #[must_use]
    pub fn positions(&self) -> Vec<f32> {
        self.step.positions().iter().flatten().copied().collect()
    }

    /// Net force on each vertex: the negative gradient.
    #[must_use]
    pub fn forces(&mut self) -> Vec<f32> {
        let gradient = self.step.gradient();
        gradient.iter().flatten().map(|g| -g).collect()
    }

    /// Triangles of the surface.
    #[must_use]
    pub fn surface(&self) -> Vec<u32> {
        let triangles = self.world.state.soft_bodies[0].mesh.surface();
        triangles.into_iter().flatten().map(|i| i as u32).collect()
    }

    /// Cluster of each vertex in the neural optimizer.
    #[must_use]
    pub fn clusters(&self) -> Vec<u32> {
        let body = &self.world.state.soft_bodies[0];
        let nedo = Nedo::new(body.num_vertices, &body.mesh.tets);
        nedo.clusters().iter().map(|c| *c as u32).collect()
    }

    /// What the network computes for the current positions, without applying it.
    #[must_use]
    pub fn neural(&mut self) -> NeuralView {
        let t = self.step.neural_trace();
        NeuralView {
            inputs: t.inputs.into_iter().flatten().collect(),
            encoded: t.encoded.into_iter().flatten().collect(),
            mixed: t.mixed.into_iter().flatten().collect(),
            direction: t.direction.into_iter().flatten().collect(),
            step_length: t.step_length,
        }
    }
}

/// Values inside the neural optimizer, one row per vertex.
#[wasm_bindgen]
pub struct NeuralView {
    inputs: Vec<f32>,
    encoded: Vec<f32>,
    mixed: Vec<f32>,
    direction: Vec<f32>,
    step_length: [f32; 3],
}

#[wasm_bindgen]
impl NeuralView {
    /// Features per vertex.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn width(&self) -> usize {
        WIDTH
    }

    /// Nine inputs per vertex: gradient, last gradient and last step, all without units.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn inputs(&self) -> Vec<f32> {
        self.inputs.clone()
    }

    /// Features after the encoder.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn encoded(&self) -> Vec<f32> {
        self.encoded.clone()
    }

    /// Features after the exchange with neighbors and clusters.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn mixed(&self) -> Vec<f32> {
        self.mixed.clone()
    }

    /// Proposed direction per vertex, each component from −1 to 1.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn direction(&self) -> Vec<f32> {
        self.direction.clone()
    }

    /// Proposed step length per axis in meters.
    #[wasm_bindgen(getter, js_name = stepLength)]
    #[must_use]
    pub fn step_length(&self) -> Vec<f32> {
        self.step_length.to_vec()
    }
}

/// The vertices of a soft body that are inside of its own tetrahedra, where they do not belong.
///
/// `points` has three numbers for each particle, and `tetrahedra` the four corners of each one.
#[wasm_bindgen(js_name = verticesInside)]
#[must_use]
pub fn vertices_inside(points: &[f32], tetrahedra: &[u32]) -> Vec<u32> {
    let points = points.as_chunks::<3>().0;
    let tets = tetrahedra.as_chunks::<4>().0;
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let volume = |[a, b, c, d]: [[f32; 3]; 4]| {
        let (u, v, w) = (sub(b, a), sub(c, a), sub(d, a));
        u[0] * (v[1] * w[2] - v[2] * w[1])
            + u[1] * (v[2] * w[0] - v[0] * w[2])
            + u[2] * (v[0] * w[1] - v[1] * w[0])
    };
    let corners = |tet: &[u32; 4]| tet.map(|v| points[v as usize]);
    let mut vertices: Vec<u32> = tetrahedra.to_vec();
    vertices.sort_unstable();
    vertices.dedup();
    // The box around each tetrahedron sorts out most of them.
    let solids: Vec<_> = tets
        .iter()
        .map(|tet| {
            let c = corners(tet);
            let edge =
                |k: usize, pick: fn(f32, f32) -> f32| c.map(|p| p[k]).into_iter().reduce(pick);
            let low = [0, 1, 2].map(|k| edge(k, f32::min).unwrap_or(0.0));
            let high = [0, 1, 2].map(|k| edge(k, f32::max).unwrap_or(0.0));
            (tet, c, low, high, volume(c))
        })
        .collect();
    vertices.retain(|v| {
        let p = points[*v as usize];
        solids.iter().any(|(tet, c, low, high, whole)| {
            (0..3).all(|k| (low[k]..high[k]).contains(&p[k]))
                && !tet.contains(v)
                // The four parts that a point cuts a tetrahedron into all have the same sign.
                && (0..4).all(|k| {
                    let mut part = *c;
                    part[k] = p;
                    volume(part) / whole > 0.02
                })
        })
    });
    vertices
}

#[cfg(test)]
mod tests {
    use super::vertices_inside;

    #[test]
    fn only_a_vertex_in_another_tetrahedron_counts() {
        let corners = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let shifted = |by: f32| corners.map(|p| p.map(|c| c + by));
        let tets = [0, 1, 2, 3, 4, 5, 6, 7];
        // The first corner of the second one is in the middle of the first one.
        let points = [corners, shifted(0.2)].concat().concat();
        assert_eq!(vertices_inside(&points, &tets), [4]);
        let points = [corners, shifted(2.0)].concat().concat();
        assert!(vertices_inside(&points, &tets).is_empty());
    }
}
