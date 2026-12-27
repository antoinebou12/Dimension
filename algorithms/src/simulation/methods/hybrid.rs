//! Points carry the material, and a grid moves them.
//!
//! In each step, the points give their mass and their motion to the nodes of a grid. The nodes push
//! each other, and the points read their new velocity from them. Then the grid is forgotten. Points
//! never look for each other: everything that shares a node touches. So two things that meet push
//! each other away without any code for it, but they also touch a little too early.
//!
//! This is the material point method. A step takes a time that grows with the number of points.
//!
//! Sulsky, Chen, Schreyer, *A particle method for history-dependent materials*, 1994. Hu, Fang, Ge,
//! Qu, Zhu, Pradhana, Jiang, *A Moving Least Squares Material Point Method*, 2018, for the short form
//! that is used here.

use super::{Material, Matrix, Method, Scene};

/// A soft body out of points that talk through a grid.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::methods::{Material, Method, Scene, hybrid::Hybrid};
///
/// // Two blocks fly towards each other, and bounce back.
/// let jelly = Material { young: 1e5, poisson: 0.3, density: 1000.0 };
/// let mut blocks = Hybrid::new(&Scene::two_blocks(0.3, 10, 1.0, jelly));
/// assert!(blocks.velocities()[0][0] > 0.0);
/// for _ in 0..800 {
///     blocks.step(5e-4);
/// }
/// assert!(blocks.velocities()[0][0] < 0.0);
/// ```
#[derive(Debug, Clone)]
pub struct Hybrid {
    points: Vec<[f64; 2]>,
    velocities: Vec<[f64; 2]>,
    /// How the velocity changes around each point.
    changes: Vec<Matrix>,
    /// The points have no memory of neighbors, so each one remembers its own deformation.
    deformations: Vec<Matrix>,
    areas: Vec<f64>,
    masses: Vec<f64>,
    material: Material,
    gravity: f64,
    drag: f64,
    wall: f64,
    /// Width of a cell.
    cell: f64,
    nodes: Vec<Node>,
    /// The number of the first node in both directions, and how many nodes there are.
    first: [i64; 2],
    size: [usize; 2],
}

/// The mass at a place of the grid, and its velocity.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Node {
    /// In kilograms.
    pub mass: f64,
    /// In meters per second.
    pub velocity: [f64; 2],
}

impl Hybrid {
    /// Takes the points of a scene, and a grid with about four points in a cell.
    #[must_use]
    pub fn new(scene: &Scene) -> Self {
        Self {
            points: scene.points.clone(),
            velocities: scene.velocities.clone(),
            changes: vec![[[0.0; 2]; 2]; scene.points.len()],
            deformations: vec![[[1.0, 0.0], [0.0, 1.0]]; scene.points.len()],
            areas: scene.areas.clone(),
            masses: scene.masses(),
            material: scene.material,
            gravity: scene.gravity,
            drag: scene.drag,
            wall: scene.wall.unwrap_or(f64::NEG_INFINITY),
            cell: 2.0 * scene.spacing,
            nodes: Vec::new(),
            first: [0; 2],
            size: [0; 2],
        }
    }

    /// Makes an empty grid around all points.
    fn clear_grid(&mut self) {
        for k in 0..2 {
            let each = || self.points.iter().map(|p| p[k] / self.cell);
            let low = each().fold(f64::INFINITY, f64::min).floor() as i64 - 1;
            let high = each().fold(f64::NEG_INFINITY, f64::max).floor() as i64;
            self.first[k] = low;
            self.size[k] = (high - low + 3) as usize;
        }
        self.nodes.clear();
        self.nodes
            .resize(self.size[0] * self.size[1], Node::default());
    }

    /// The nine nodes around a point: the number of each, its share, and the way to it.
    fn around(&self, point: [f64; 2]) -> [(usize, f64, [f64; 2]); 9] {
        let mut start = [0; 2];
        let mut shares = [[0.0; 3]; 2];
        let mut off = [0.0; 2];
        for k in 0..2 {
            let x = point[k] / self.cell;
            let nearest = (x + 0.5).floor();
            start[k] = (nearest as i64 - 1 - self.first[k]) as usize;
            off[k] = x - nearest;
            // A smooth hump with a width of three cells.
            shares[k] = [
                0.5 * (0.5 - off[k]).powi(2),
                0.75 - off[k] * off[k],
                0.5 * (0.5 + off[k]).powi(2),
            ];
        }
        std::array::from_fn(|n| {
            let [i, j] = [n / 3, n % 3];
            let way = [i as f64 - 1.0 - off[0], j as f64 - 1.0 - off[1]];
            let node = (start[0] + i) * self.size[1] + start[1] + j;
            let share = shares[0][i] * shares[1][j];
            (node, share, way.map(|x| x * self.cell))
        })
    }

    /// The places of all nodes that have some mass, and what is there.
    #[must_use]
    pub fn grid(&self) -> Vec<([f64; 2], Node)> {
        let place = |n: usize| {
            let node = [n / self.size[1], n % self.size[1]];
            [0, 1].map(|k| (self.first[k] + node[k] as i64) as f64 * self.cell)
        };
        let each = self.nodes.iter().enumerate();
        each.filter(|(_, node)| node.mass > 0.0)
            .map(|(n, node)| (place(n), *node))
            .collect()
    }

    /// Each point gives its mass, its motion and the push of its stress to the nodes around it.
    fn points_to_grid(&mut self, time: f64) {
        for i in 0..self.points.len() {
            let (mass, f) = (self.masses[i], self.deformations[i]);
            let stress = self.material.stress(f);
            let push = -4.0 * time * self.areas[i] / (self.cell * self.cell);
            let give = [0, 1].map(|r| {
                [0, 1].map(|c| {
                    let own = stress[r][0] * f[c][0] + stress[r][1] * f[c][1];
                    push * own + mass * self.changes[i][r][c]
                })
            });
            for (node, share, way) in self.around(self.points[i]) {
                self.nodes[node].mass += share * mass;
                for r in 0..2 {
                    let motion = give[r][0] * way[0] + give[r][1] * way[1];
                    let motion = mass * self.velocities[i][r] + motion;
                    self.nodes[node].velocity[r] += share * motion;
                }
            }
        }
    }

    /// Gravity and the wall act on the nodes. Before that, their motion is divided by their mass.
    fn move_grid(&mut self, time: f64) {
        let keep = (-self.drag * time).exp();
        for (n, node) in self.nodes.iter_mut().enumerate() {
            if node.mass > 0.0 {
                node.velocity = node.velocity.map(|x| keep * x / node.mass);
                node.velocity[1] -= time * self.gravity;
                let x = (self.first[0] + (n / self.size[1]) as i64) as f64 * self.cell;
                if x < self.wall {
                    node.velocity = [0.0; 2];
                }
            }
        }
    }

    /// Each point reads its velocity from the nodes, and how this changes around it.
    fn grid_to_points(&mut self, time: f64) {
        for i in 0..self.points.len() {
            let (mut velocity, mut change) = ([0.0; 2], [[0.0; 2]; 2]);
            for (node, share, way) in self.around(self.points[i]) {
                for r in 0..2 {
                    let part = share * self.nodes[node].velocity[r];
                    velocity[r] += part;
                    for c in 0..2 {
                        change[r][c] += 4.0 * part * way[c] / (self.cell * self.cell);
                    }
                }
            }
            let f = self.deformations[i];
            for r in 0..2 {
                self.points[i][r] += time * velocity[r];
                for c in 0..2 {
                    let more = change[r][0] * f[0][c] + change[r][1] * f[1][c];
                    self.deformations[i][r][c] = f[r][c] + time * more;
                }
            }
            self.velocities[i] = velocity;
            self.changes[i] = change;
        }
    }
}

impl Method for Hybrid {
    fn step(&mut self, time: f64) {
        self.clear_grid();
        self.points_to_grid(time);
        self.move_grid(time);
        self.grid_to_points(time);
    }

    fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    fn velocities(&self) -> &[[f64; 2]] {
        &self.velocities
    }

    fn longest_step(&self) -> Option<f64> {
        Some(0.3 * self.cell / self.material.sound())
    }
}
