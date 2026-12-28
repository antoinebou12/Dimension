//! The same soft beam and the same two blocks, moved by four methods.

use super::{check, check_index};
use algorithms::simulation::methods::constraints::Constraints;
use algorithms::simulation::methods::energy::{Ball, Energy};
use algorithms::simulation::methods::hybrid::Hybrid;
use algorithms::simulation::methods::points::Points;
use algorithms::simulation::methods::{Material, Method, Scene};
use wasm_bindgen::prelude::*;

/// No point of the scenes gets this far, in meters.
const FAR: f64 = 5.0;

enum Kind {
    Points(Points),
    Hybrid(Hybrid),
    Energy(Energy),
    Constraints(Constraints),
}

impl Kind {
    fn method(&self) -> &dyn Method {
        match self {
            Self::Points(method) => method,
            Self::Hybrid(method) => method,
            Self::Energy(method) => method,
            Self::Constraints(method) => method,
        }
    }

    fn method_mut(&mut self) -> &mut dyn Method {
        match self {
            Self::Points(method) => method,
            Self::Hybrid(method) => method,
            Self::Energy(method) => method,
            Self::Constraints(method) => method,
        }
    }
}

/// One method and its scene. See `algorithms::simulation::methods`.
#[wasm_bindgen]
pub struct MethodLab {
    scene: Scene,
    kind: Kind,
}

#[wasm_bindgen]
impl MethodLab {
    fn new(name: &str, scene: Scene) -> Result<Self, String> {
        let kind = match name {
            "points" => Kind::Points(Points::new(&scene)),
            "hybrid" => Kind::Hybrid(Hybrid::new(&scene)),
            "energy" => Kind::Energy(Energy::new(&scene)),
            "constraints" => Kind::Constraints(Constraints::new(&scene)),
            _ => return Err(format!("there is no method called {name}")),
        };
        Ok(Self { scene, kind })
    }

    fn material(young: f64) -> Result<Material, String> {
        Ok(Material {
            young: check("the stiffness", young, 1e3..=1e9)?,
            poisson: 0.3,
            density: 1000.0,
        })
    }

    /// A beam of one meter that sticks out of a wall.
    pub fn beam(name: &str, high: f64, rows: usize, young: f64) -> Result<MethodLab, String> {
        check("the number of rows", rows as f64, 2.0..=20.0)?;
        check("the height", high, 0.05..=0.5)?;
        let scene = Scene::beam([1.0, high], rows, Self::material(young)?);
        Self::new(name, scene)
    }

    /// Two blocks that fly towards each other.
    pub fn blocks(name: &str, rows: usize, speed: f64, young: f64) -> Result<MethodLab, String> {
        check("the number of rows", rows as f64, 2.0..=20.0)?;
        check("the speed", speed, 0.0..=10.0)?;
        let scene = Scene::two_blocks(0.3, rows, speed, Self::material(young)?);
        Self::new(name, scene)
    }

    /// How many small steps this method needs for a time, so that it does not explode.
    pub fn needed(&self, time: f64) -> usize {
        let longest = self.kind.method().longest_step();
        longest.map_or(1, |longest| (time / longest).ceil().max(1.0) as usize)
    }

    /// Goes ahead with a number of small steps. It stops and returns false when a point is far away
    /// from where it started, because then the steps are too long, and the method has exploded.
    pub fn step(&mut self, time: f64, small: usize) -> bool {
        let small = small.clamp(1, 1000);
        for _ in 0..small {
            if !self.is_whole() {
                return false;
            }
            self.kind.method_mut().step(time / small as f64);
        }
        self.is_whole()
    }

    fn is_whole(&self) -> bool {
        let points = self.kind.method().points().iter();
        // Written so that a place that is not a number counts as far away, too.
        points
            .zip(&self.scene.points)
            .all(|(p, start)| (0..2).all(|k| (p[k] - start[k]).abs() < FAR))
    }

    /// Two numbers for each point.
    pub fn points(&self) -> Vec<f64> {
        self.kind.method().points().concat()
    }

    /// The mean speed of the first half of the points to the right.
    pub fn speed(&self) -> f64 {
        let half = self.scene.points.len() / 2;
        let first = &self.kind.method().velocities()[..half];
        first.iter().map(|v| v[0]).sum::<f64>() / half as f64
    }

    /// Three numbers of points for each triangle.
    pub fn triangles(&self) -> Vec<u32> {
        let all = self.scene.triangles.iter().flatten();
        all.map(|i| *i as u32).collect()
    }

    /// The nodes of the grid with some mass: two numbers for the place, and the mass. It is empty for
    /// methods without a grid.
    pub fn grid(&self) -> Vec<f64> {
        let Kind::Hybrid(hybrid) = &self.kind else {
            return Vec::new();
        };
        let each = hybrid.grid().into_iter();
        each.flat_map(|([x, y], node)| [x, y, node.mass]).collect()
    }

    /// The neighbors of a point. It is empty for methods that do not ask for them.
    pub fn neighbors(&self, point: usize) -> Result<Vec<u32>, String> {
        let point = check_index("point", point, self.scene.points.len())?;
        let Kind::Points(points) = &self.kind else {
            return Ok(Vec::new());
        };
        let near = points.neighbors(point);
        Ok(near.into_iter().map(|i| i as u32).collect())
    }

    /// How many bowls Newton's method needed for the last step, or 0 for the other methods.
    pub fn rounds(&self) -> usize {
        match &self.kind {
            Kind::Energy(energy) => energy.rounds,
            _ => 0,
        }
    }
}

/// A ball on a spring that looks for the lowest energy.
#[wasm_bindgen]
pub struct BallLab {
    ball: Ball,
}

#[wasm_bindgen]
impl BallLab {
    /// A ball at a height, with a velocity, a mass and the stiffness of its spring.
    #[wasm_bindgen(constructor)]
    pub fn new(height: f64, velocity: f64, mass: f64, stiffness: f64) -> Result<BallLab, String> {
        Ok(Self {
            ball: Ball {
                height,
                velocity,
                mass: check("the mass", mass, 1e-6..=1e6)?,
                stiffness: check("the stiffness", stiffness, 0.0..=1e9)?,
            },
        })
    }

    /// What it costs to be at a height after a step: for the motion, and for the spring.
    pub fn cost(&self, height: f64, time: f64) -> Vec<f64> {
        self.ball.cost(height, time).to_vec()
    }

    /// Goes to the height with the lowest cost.
    pub fn step(&mut self, time: f64) {
        self.ball.step(time);
    }

    /// Where it is.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> f64 {
        self.ball.height
    }

    /// How fast it goes up.
    #[wasm_bindgen(getter)]
    pub fn velocity(&self) -> f64 {
        self.ball.velocity
    }
}
