//! One soft material, moved in four ways.
//!
//! All four agree on the material: it wants to go back to its shape at rest, and to its area. They
//! differ in where they compute it, and in how they find the next moment.
//!
//! - [`points`]: points that only know their neighbors. No net has to be made.
//! - [`hybrid`]: points carry the material, and a grid moves them.
//! - [`energy`]: the next moment is the lowest point of an energy, on a net of triangles.
//! - [`constraints`]: rules for the same triangles, repaired one after the other.
//!
//! Everything is flat, in two dimensions, so that the four files stay short.
//!
//! The overview follows Holz, Jeske, Löschner, Bender, Yang, Andrews, *Multiphysics Simulation
//! Methods in Computer Graphics*, 2025.

pub mod constraints;
pub mod energy;
pub mod hybrid;
pub mod points;

/// Two rows of two numbers.
type Matrix = [[f64; 2]; 2];

/// What the soft thing is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    /// Young's modulus: the stress that would make a bar twice as long, in pascals.
    pub young: f64,
    /// How much a bar gets thinner when you stretch it, from 0 to below 0.5.
    pub poisson: f64,
    /// Kilograms in a square meter of a sheet that is one meter deep.
    pub density: f64,
}

impl Material {
    /// The resistance against a change of shape, and the one against a change of area.
    fn parts(&self) -> [f64; 2] {
        let shape = self.young / (2.0 * (1.0 + self.poisson));
        let area = 2.0 * shape * self.poisson / (1.0 - 2.0 * self.poisson);
        [shape, area]
    }

    /// The energy in a square meter that is deformed by `f`.
    #[must_use]
    pub fn energy(&self, f: Matrix) -> f64 {
        let [shape, area] = self.parts();
        let turn = turn_in(f);
        let mut away = 0.0;
        for r in 0..2 {
            for c in 0..2 {
                away += (f[r][c] - turn[r][c]).powi(2);
            }
        }
        shape * away + 0.5 * area * (area_of(f) - 1.0).powi(2)
    }

    /// How the energy changes with each number in `f`. That is the stress.
    #[must_use]
    pub fn stress(&self, f: Matrix) -> Matrix {
        let [shape, area] = self.parts();
        let (turn, grow) = (turn_in(f), growth(f));
        let push = area * (area_of(f) - 1.0);
        [0, 1].map(|r| [0, 1].map(|c| 2.0 * shape * (f[r][c] - turn[r][c]) + push * grow[r][c]))
    }

    /// The speed of sound.
    #[must_use]
    pub fn sound(&self) -> f64 {
        let [shape, area] = self.parts();
        ((2.0 * shape + area) / self.density).sqrt()
    }
}

/// How many times larger the area is.
fn area_of([[a, b], [c, d]]: Matrix) -> f64 {
    a * d - b * c
}

/// How the area grows with each number.
fn growth([[a, b], [c, d]]: Matrix) -> Matrix {
    [[d, -c], [-b, a]]
}

/// The turn that is nearest to a deformation.
fn turn_in([[a, b], [c, d]]: Matrix) -> Matrix {
    let (x, y) = (a + d, c - b);
    let long = x.hypot(y).max(1e-12);
    [[x / long, -y / long], [y / long, x / long]]
}

fn inverse(m: Matrix) -> Matrix {
    let [[a, b], [c, d]] = m;
    let area = area_of(m);
    [[d / area, -b / area], [-c / area, a / area]]
}

fn times(m: Matrix, v: [f64; 2]) -> [f64; 2] {
    [0, 1].map(|r| m[r][0] * v[0] + m[r][1] * v[1])
}

/// What all methods start from: points in rows and columns, and the triangles between them.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// Where the points are at rest, which is also where they start.
    pub points: Vec<[f64; 2]>,
    /// How fast they start.
    pub velocities: Vec<[f64; 2]>,
    /// Only the two methods with a net look at these.
    pub triangles: Vec<[usize; 3]>,
    /// The area that belongs to each point.
    pub areas: Vec<f64>,
    /// Distance between two points.
    pub spacing: f64,
    /// What it is made of.
    pub material: Material,
    /// Acceleration downward.
    pub gravity: f64,
    /// The part of the speed that is lost in a second.
    pub drag: f64,
    /// Everything on the left of this place is inside of a wall, and does not move.
    pub wall: Option<f64>,
}

impl Scene {
    fn empty(spacing: f64, material: Material) -> Self {
        Self {
            points: Vec::new(),
            velocities: Vec::new(),
            triangles: Vec::new(),
            areas: Vec::new(),
            spacing,
            material,
            gravity: 0.0,
            drag: 0.0,
            wall: None,
        }
    }

    fn add_block(&mut self, corner: [f64; 2], [columns, rows]: [usize; 2], velocity: [f64; 2]) {
        let first = self.points.len();
        for i in 0..=columns {
            for j in 0..=rows {
                let way = [i, j].map(|k| k as f64 * self.spacing);
                self.points.push([corner[0] + way[0], corner[1] + way[1]]);
                self.velocities.push(velocity);
                self.areas.push(0.0);
            }
        }
        for i in 0..columns {
            for j in 0..rows {
                let a = first + i * (rows + 1) + j;
                let [b, c, d] = [a + rows + 1, a + rows + 2, a + 1];
                // Every second square is cut along the other diagonal, so that no side is stiffer.
                let pair = if (i + j) % 2 == 0 {
                    [[a, b, c], [a, c, d]]
                } else {
                    [[a, b, d], [b, c, d]]
                };
                for corners in pair {
                    for corner in corners {
                        self.areas[corner] += self.spacing * self.spacing / 6.0;
                    }
                    self.triangles.push(corners);
                }
            }
        }
    }

    /// A beam that sticks out of a wall at 0, with its middle line at height 0.
    ///
    /// Its height has a number of `rows`, and four more columns are inside of the wall.
    #[must_use]
    pub fn beam([long, high]: [f64; 2], rows: usize, material: Material) -> Self {
        let mut scene = Self::empty(high / rows as f64, material);
        let columns = (long / scene.spacing).round() as usize + 4;
        let corner = [-4.0 * scene.spacing, -0.5 * high];
        scene.add_block(corner, [columns, rows], [0.0; 2]);
        scene.gravity = 9.81;
        scene.wall = Some(0.5 * scene.spacing);
        scene
    }

    /// Two square blocks that fly towards each other, without gravity.
    #[must_use]
    pub fn two_blocks(side: f64, rows: usize, speed: f64, material: Material) -> Self {
        let mut scene = Self::empty(side / rows as f64, material);
        scene.add_block([-1.5 * side, -0.4 * side], [rows, rows], [speed, 0.0]);
        scene.add_block([0.5 * side, -0.6 * side], [rows, rows], [-speed, 0.0]);
        scene
    }

    /// The mass of each point.
    #[must_use]
    pub fn masses(&self) -> Vec<f64> {
        let each = self.areas.iter();
        each.map(|area| area * self.material.density).collect()
    }

    /// The points inside of the wall.
    #[must_use]
    pub fn held(&self) -> Vec<bool> {
        let wall = self.wall.unwrap_or(f64::NEG_INFINITY);
        self.points.iter().map(|p| p[0] < wall).collect()
    }
}

/// A way to move the material.
pub trait Method {
    /// Goes one step of time ahead.
    fn step(&mut self, time: f64);

    /// Where the points are.
    fn points(&self) -> &[[f64; 2]];

    /// How fast they move.
    fn velocities(&self) -> &[[f64; 2]];

    /// The longest step that does not explode, if there is one.
    fn longest_step(&self) -> Option<f64>;
}

/// A triangle of a scene, prepared for the two methods that use a net.
#[derive(Debug, Clone, Copy)]
struct Triangle {
    corners: [usize; 3],
    area: f64,
    /// How the deformation grows with each corner.
    ways: [[f64; 2]; 3],
}

impl Triangle {
    fn all(scene: &Scene) -> Vec<Self> {
        let each = scene.triangles.iter().map(|&corners| {
            let [a, b, c] = corners.map(|i| scene.points[i]);
            let edges = [[b[0] - a[0], c[0] - a[0]], [b[1] - a[1], c[1] - a[1]]];
            let [u, v] = inverse(edges);
            Self {
                corners,
                area: 0.5 * area_of(edges),
                ways: [[-u[0] - v[0], -u[1] - v[1]], u, v],
            }
        });
        each.collect()
    }

    /// The matrix that turns the triangle at rest into the one of now.
    fn deformation(&self, points: &[[f64; 2]]) -> Matrix {
        let mut f = [[0.0; 2]; 2];
        for (corner, way) in self.corners.into_iter().zip(self.ways) {
            for r in 0..2 {
                for c in 0..2 {
                    f[r][c] += points[corner][r] * way[c];
                }
            }
        }
        f
    }
}
