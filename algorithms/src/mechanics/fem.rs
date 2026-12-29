//! Finite elements: a flat rubber shape made of triangles that bends, stretches and swings.
//!
//! Nobody can write down how a whole shape deforms, but inside of a small triangle the
//! deformation is almost the same everywhere. So each triangle gets one matrix F, the deformation
//! gradient, and from it one strain, one stress and three forces on its corners. Triangles share
//! their corners, and the solver moves these until all forces on each of them add up to zero. That
//! is one system of equations for the whole shape, solved with Newton's method.
//!
//! The formulas for F and for the forces come from Sifakis and Barbič, *FEM Simulation of 3D
//! Deformable Solids*, 2012, chapters 3 and 4, written here for triangles in plane stress. If the
//! points are numbered along a slender shape, a step costs O(n·w²) for n points and w of them
//! across.

use std::fmt;

/// What a shape is made of, in kilograms, meters and seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    /// Young's modulus in pascals: stress divided by strain for a small pull.
    pub young: f64,
    /// Poisson's ratio: how much a pulled strip gets narrower, from 0 (cork) to 0.5 (rubber).
    pub poisson: f64,
    /// Mass per volume.
    pub density: f64,
    /// Thickness of the flat shape.
    pub thickness: f64,
}

/// Why a shape cannot be built or solved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FemError {
    /// A number of the material or of the shape is not possible.
    Impossible(&'static str),
    /// A triangle uses a point that does not exist.
    NoSuchPoint(usize),
    /// The corners of this triangle lie on a line, or in clockwise order.
    FlatTriangle(usize),
    /// No position was found where all forces are in balance.
    NotSolved,
}

impl fmt::Display for FemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Impossible(what) => write!(f, "{what} is not possible"),
            Self::NoSuchPoint(point) => write!(f, "point {point} does not exist"),
            Self::FlatTriangle(triangle) => write!(f, "triangle {triangle} has no area"),
            Self::NotSolved => write!(f, "the forces do not get into balance"),
        }
    }
}

impl std::error::Error for FemError {}

/// How one triangle is deformed, and what it feels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriangleState {
    /// Deformation gradient F, row by row. It turns a small arrow of the shape at rest into the
    /// arrow of the deformed shape.
    pub gradient: [[f64; 2]; 2],
    /// Green strain E = ½ (FᵀF − I) as xx, yy and xy, in the directions of the shape at rest.
    pub strain: [f64; 3],
    /// Stress in pascals as xx, yy and xy, for the same directions (second Piola-Kirchhoff).
    pub stress: [f64; 3],
}

impl TriangleState {
    /// One number for how strongly the triangle is loaded, after von Mises.
    #[must_use]
    pub fn von_mises(&self) -> f64 {
        let [x, y, xy] = self.stress;
        (x * x - x * y + y * y + 3.0 * xy * xy).sqrt()
    }

    /// Area divided by the area at rest. A triangle that is inside out has a negative one.
    #[must_use]
    pub fn area_ratio(&self) -> f64 {
        let [[a, b], [c, d]] = self.gradient;
        a * d - b * c
    }

    /// The largest and the smallest stretch, 1 at rest, with their directions in the shape at rest.
    #[must_use]
    pub fn stretches(&self) -> [(f64, [f64; 2]); 2] {
        principal(self.strain).map(|(e, way)| ((1.0 + 2.0 * e).max(0.0).sqrt(), way))
    }
}

/// A triangle that remembers its shape at rest.
#[derive(Debug, Clone, Copy)]
struct Triangle {
    corners: [usize; 3],
    /// How the weight of each corner grows along x and y. The weight is 1 at its own corner and 0
    /// at the other two. These are the rows of Dm⁻¹ of the source, and minus their sum.
    slopes: [[f64; 2]; 3],
    /// Area times thickness, at rest.
    volume: f64,
}

/// How a hand holds something: like a spring that pulls with a limited force.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grip {
    /// Newtons for each meter between the hand and what it holds.
    pub stiffness: f64,
    /// The hand never pulls with more than this, in newtons.
    pub strongest: f64,
}

/// A hand at a place, and the points that it holds.
#[derive(Debug, Clone)]
struct Hand {
    grip: Grip,
    place: [f64; 2],
    /// Each point with its part of the force. The parts add up to one.
    points: Vec<(usize, f64)>,
}

impl Hand {
    /// The arrow from the middle of the points to the hand, and its length.
    fn way(&self, places: &[[f64; 2]]) -> ([f64; 2], f64) {
        let [x, y] = middle(&self.points, places);
        let way = [self.place[0] - x, self.place[1] - y];
        (way, way[0].hypot(way[1]))
    }

    fn force(&self, places: &[[f64; 2]]) -> [f64; 2] {
        let (way, length) = self.way(places);
        let Grip {
            stiffness,
            strongest,
        } = self.grip;
        way.map(|w| w * stiffness.min(strongest / length))
    }

    /// The energy of a spring, which grows with the square of the way. From the largest force on,
    /// it only grows evenly.
    fn energy(&self, places: &[[f64; 2]]) -> f64 {
        let Grip {
            stiffness,
            strongest,
        } = self.grip;
        let (_, length) = self.way(places);
        let reach = strongest / stiffness;
        if length < reach {
            0.5 * stiffness * length * length
        } else {
            strongest * (length - 0.5 * reach)
        }
    }

    /// How much the force drops when the points move towards the hand (xx, yy and xy). From the
    /// largest force on, the force only turns.
    fn drop(&self, places: &[[f64; 2]]) -> [f64; 3] {
        let Grip {
            stiffness,
            strongest,
        } = self.grip;
        let (way, length) = self.way(places);
        if length * stiffness < strongest {
            [stiffness, stiffness, 0.0]
        } else {
            let [x, y] = way.map(|w| w / length);
            [y * y, x * x, -x * y].map(|part| part * strongest / length)
        }
    }
}

/// The middle of some points, with the weight of each one.
fn middle(points: &[(usize, f64)], places: &[[f64; 2]]) -> [f64; 2] {
    points.iter().fold([0.0; 2], |[x, y], &(point, share)| {
        [x + share * places[point][0], y + share * places[point][1]]
    })
}

/// A flat elastic shape of triangles.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::fem::{Material, Solid};
///
/// // A square of rubber out of two triangles, held on its left side and pulled to the right.
/// let rubber = Material { young: 1e6, poisson: 0.0, density: 1100.0, thickness: 0.01 };
/// let corners = [[0.0, 0.0], [0.1, 0.0], [0.1, 0.1], [0.0, 0.1]];
/// let mut square = Solid::new(&corners, &[[0, 1, 2], [0, 2, 3]], rubber)?;
/// square.hold(0);
/// square.hold(3);
/// square.loads[1] = [5.0, 0.0];
/// square.loads[2] = [5.0, 0.0];
/// square.settle()?;
/// // 10 N on 10 cm² are 10 kPa. That is 1% of 1 MPa, so the square gets about 1% longer.
/// assert!((square.places()[1][0] - 0.101).abs() < 2e-5);
/// # Ok::<(), algorithms::mechanics::fem::FemError>(())
/// ```
#[derive(Debug, Clone)]
pub struct Solid {
    /// Force from outside on each point, in newtons.
    pub loads: Vec<[f64; 2]>,
    material: Material,
    triangles: Vec<Triangle>,
    /// A third of the mass of each triangle goes to each of its corners.
    masses: Vec<f64>,
    held: Vec<bool>,
    hand: Option<Hand>,
    places: Vec<[f64; 2]>,
    speeds: Vec<[f64; 2]>,
    /// Longest side of the box around the shape at rest.
    size: f64,
    /// How far apart two unknowns of one triangle can be. All other pairs have a zero in the matrix.
    width: usize,
    // Memory that every round uses again.
    matrix: Vec<f64>,
    moves: Vec<f64>,
    goals: Vec<[f64; 2]>,
    trial: Vec<[f64; 2]>,
}

/// Newton's method needs 2 to 15 rounds here. More means that it does not get anywhere.
const ROUNDS: usize = 100;

impl Solid {
    /// Builds a shape at rest from points and triangles, with the corners counterclockwise.
    ///
    /// Number the points so that neighbors have close numbers, because that makes the solver fast.
    ///
    /// # Errors
    ///
    /// [`FemError`] if a triangle has no area or a wrong corner, or the material is not possible.
    pub fn new(
        points: &[[f64; 2]],
        triangles: &[[usize; 3]],
        material: Material,
    ) -> Result<Self, FemError> {
        let positive = |x: f64| x.is_finite() && x > 0.0;
        check(material.young, material.poisson)?;
        if !(positive(material.density) && positive(material.thickness)) {
            return Err(FemError::Impossible("this density or thickness"));
        }
        let mut masses = vec![0.0; points.len()];
        let mut shapes = Vec::with_capacity(triangles.len());
        let mut width = 1;
        for (index, &corners) in triangles.iter().enumerate() {
            if let Some(&wrong) = corners.iter().find(|c| **c >= points.len()) {
                return Err(FemError::NoSuchPoint(wrong));
            }
            let [a, b, c] = corners.map(|i| points[i]);
            let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
            let doubled = u[0] * v[1] - u[1] * v[0];
            if !positive(doubled) {
                return Err(FemError::FlatTriangle(index));
            }
            let second = [v[1] / doubled, -v[0] / doubled];
            let third = [-u[1] / doubled, u[0] / doubled];
            let first = [-second[0] - third[0], -second[1] - third[1]];
            let volume = 0.5 * doubled * material.thickness;
            for corner in corners {
                masses[corner] += volume * material.density / 3.0;
            }
            for (i, j) in [(0, 1), (0, 2), (1, 2)] {
                width = width.max(2 * corners[i].abs_diff(corners[j]) + 1);
            }
            shapes.push(Triangle {
                corners,
                slopes: [first, second, third],
                volume,
            });
        }
        if masses.contains(&0.0) {
            return Err(FemError::Impossible("a point without a triangle"));
        }
        let side = |axis: usize| {
            let along = points.iter().map(|p| p[axis]);
            along.clone().fold(f64::MIN, f64::max) - along.fold(f64::MAX, f64::min)
        };
        let still = vec![[0.0; 2]; points.len()];
        Ok(Self {
            loads: still.clone(),
            material,
            triangles: shapes,
            masses,
            held: vec![false; points.len()],
            hand: None,
            places: points.to_vec(),
            speeds: still,
            size: side(0).max(side(1)),
            width,
            matrix: vec![0.0; 2 * points.len() * (width + 1)],
            moves: vec![0.0; 2 * points.len()],
            goals: points.to_vec(),
            trial: points.to_vec(),
        })
    }

    /// Glues a point to the place where it is now.
    pub fn hold(&mut self, point: usize) {
        self.held[point] = true;
        self.speeds[point] = [0.0; 2];
    }

    /// Puts all points somewhere else, at rest, for example to look at a deformation.
    ///
    /// # Panics
    ///
    /// If there is not one place for each point.
    pub fn put(&mut self, places: &[[f64; 2]]) {
        self.places.copy_from_slice(places);
        self.speeds.fill([0.0; 2]);
    }

    /// Place of each point.
    #[must_use]
    pub fn places(&self) -> &[[f64; 2]] {
        &self.places
    }

    /// Changes how stiff the material is. The shape keeps its place and its speed.
    ///
    /// # Errors
    ///
    /// [`FemError::Impossible`] if one of the numbers is out of range.
    pub fn set_stiffness(&mut self, young: f64, poisson: f64) -> Result<(), FemError> {
        check(young, poisson)?;
        (self.material.young, self.material.poisson) = (young, poisson);
        Ok(())
    }

    /// Moves the shape by `time` seconds with implicit Euler: the forces are in balance at the end
    /// of the step. So no step is too long, but long steps take energy away and calm the swinging.
    ///
    /// Returns the number of rounds that Newton's method needed.
    ///
    /// # Errors
    ///
    /// [`FemError::NotSolved`] if the loads are so large that they crush triangles. The shape then
    /// stays at the last place that was found.
    pub fn step(&mut self, time: f64) -> Result<usize, FemError> {
        // Without forces, each point would go here.
        for ((goal, x), v) in self.goals.iter_mut().zip(&self.places).zip(&self.speeds) {
            *goal = [x[0] + time * v[0], x[1] + time * v[1]];
        }
        self.speeds.copy_from_slice(&self.places);
        let rounds = self.balance(1.0 / (time * time));
        for (v, x) in self.speeds.iter_mut().zip(&self.places) {
            *v = [(x[0] - v[0]) / time, (x[1] - v[1]) / time];
        }
        rounds
    }

    /// Goes straight to the place where the shape comes to rest under its loads.
    ///
    /// # Errors
    ///
    /// [`FemError::NotSolved`] as for [`step`](Self::step), or if no points hold the shape.
    pub fn settle(&mut self) -> Result<usize, FemError> {
        self.speeds.fill([0.0; 2]);
        self.balance(0.0)
    }

    /// The deformation of one triangle.
    #[must_use]
    pub fn state(&self, triangle: usize) -> TriangleState {
        self.state_at(&self.triangles[triangle], &self.places)
    }

    /// The three corners of each triangle.
    pub fn triangles(&self) -> impl ExactSizeIterator<Item = [usize; 3]> {
        self.triangles.iter().map(|t| t.corners)
    }

    /// The forces with which one triangle pushes or pulls its three corners, in newtons.
    #[must_use]
    pub fn corner_forces(&self, triangle: usize) -> [[f64; 2]; 3] {
        let shape = &self.triangles[triangle];
        let state = self.state(triangle);
        let force = |corner| {
            let [x, y] = strain_changes(&state.gradient, shape.slopes[corner]);
            [x, y].map(|change| -shape.volume * dot(change, state.stress))
        };
        [0, 1, 2].map(force)
    }

    fn state_at(&self, triangle: &Triangle, places: &[[f64; 2]]) -> TriangleState {
        // Each corner adds its place times the slope of its weight. The source writes this sum as
        // F = Ds · Dm⁻¹.
        let mut gradient = [[0.0; 2]; 2];
        for (&corner, slope) in triangle.corners.iter().zip(&triangle.slopes) {
            for (row, x) in gradient.iter_mut().zip(places[corner]) {
                row[0] += x * slope[0];
                row[1] += x * slope[1];
            }
        }
        let [[a, b], [c, d]] = gradient;
        // A rotation has FᵀF = I, so it gives no strain at all.
        let strain = [
            0.5 * (a * a + c * c - 1.0),
            0.5 * (b * b + d * d - 1.0),
            0.5 * (a * b + c * d),
        ];
        let stress = self.stress([strain[0], strain[1], 2.0 * strain[2]]);
        TriangleState {
            gradient,
            strain,
            stress,
        }
    }

    /// Hooke's law for a thin sheet (plane stress), for the strains xx, yy and twice xy.
    fn stress(&self, [x, y, shear]: [f64; 3]) -> [f64; 3] {
        let nu = self.material.poisson;
        let stiffness = self.material.young / (1.0 - nu * nu);
        [
            stiffness * (x + nu * y),
            stiffness * (y + nu * x),
            stiffness * 0.5 * (1.0 - nu) * shear,
        ]
    }

    /// Newton's method. It looks for the places with the lowest energy, because there all forces
    /// are in balance. `inertia` is 1 / time² for a step, and 0 for a shape at rest.
    fn balance(&mut self, inertia: f64) -> Result<usize, FemError> {
        let start = self.energy_at(&self.places, inertia);
        let mut energy = start.ok_or(FemError::NotSolved)?;
        for round in 1..=ROUNDS {
            // The exact matrix gives the fastest way. Where pushed triangles want to buckle, it
            // can point uphill, and then the matrix without the pushed parts is safe.
            self.assemble(inertia, false);
            if !split(&mut self.matrix, self.width) {
                self.assemble(inertia, true);
                if !split(&mut self.matrix, self.width) {
                    return Err(FemError::NotSolved);
                }
            }
            let gain = solve_split(&self.matrix, self.width, &mut self.moves);
            let longest = self.moves.iter().fold(0.0_f64, |m, d| m.max(d.abs()));

            // Take the whole way, or only a part of it if the energy would not go down.
            let last = longest < 1e-7 * self.size;
            let mut part = 1.0;
            loop {
                let ways = self.moves.as_chunks::<2>().0;
                for ((new, x), way) in self.trial.iter_mut().zip(&self.places).zip(ways) {
                    *new = [x[0] + part * way[0], x[1] + part * way[1]];
                }
                let found = self.energy_at(&self.trial, inertia);
                let limit = energy - 1e-4 * part * gain + 1e-12 * energy.abs();
                if let Some(new) = found.filter(|new| last || *new <= limit) {
                    energy = new;
                    break;
                }
                part *= 0.5;
                if part < 1e-9 {
                    return Err(FemError::NotSolved);
                }
            }
            std::mem::swap(&mut self.places, &mut self.trial);
            if last {
                return Ok(round);
            }
        }
        Err(FemError::NotSolved)
    }

    /// Energy of the triangles and the loads, and what it costs to leave the straight way. `None`
    /// if a triangle would turn inside out, which a real one cannot do.
    fn energy_at(&self, places: &[[f64; 2]], inertia: f64) -> Option<f64> {
        let mut energy = 0.0;
        for triangle in &self.triangles {
            let state = self.state_at(triangle, places);
            if state.area_ratio() <= 0.0 {
                return None;
            }
            let [x, y, xy] = state.strain;
            energy += 0.5 * triangle.volume * dot(state.stress, [x, y, 2.0 * xy]);
        }
        for (i, x) in places.iter().enumerate() {
            let (goal, load) = (self.goals[i], self.loads[i]);
            let away = (x[0] - goal[0]).powi(2) + (x[1] - goal[1]).powi(2);
            energy += 0.5 * inertia * self.masses[i] * away - load[0] * x[0] - load[1] * x[1];
        }
        energy += self.hand.as_ref().map_or(0.0, |hand| hand.energy(places));
        energy.is_finite().then_some(energy)
    }

    /// Fills `moves` with the force that is left over on each point, and `matrix` with how these
    /// forces change when the points move (the stiffness matrix).
    fn assemble(&mut self, inertia: f64, without_pushed: bool) {
        self.matrix.fill(0.0);
        let row = self.width + 1;
        for i in 0..self.places.len() {
            for axis in 0..2 {
                let unknown = 2 * i + axis;
                let weight = inertia * self.masses[i];
                let away = self.goals[i][axis] - self.places[i][axis];
                let (diagonal, force) = if self.held[i] {
                    (1.0, 0.0)
                } else {
                    (weight, weight * away + self.loads[i][axis])
                };
                self.matrix[unknown * row + self.width] = diagonal;
                self.moves[unknown] = force;
            }
        }
        if let Some(hand) = &self.hand {
            let (force, [xx, yy, xy]) = (hand.force(&self.places), hand.drop(&self.places));
            let drop = [[xx, xy], [xy, yy]];
            for &(i, share) in &hand.points {
                for p in 0..2 {
                    let r = 2 * i + p;
                    self.moves[r] += share * force[p];
                    // The points pull on each other through the hand.
                    for &(j, other) in &hand.points {
                        for (q, value) in drop[p].iter().enumerate() {
                            let c = 2 * j + q;
                            if c <= r {
                                self.matrix[r * row + self.width + c - r] += share * other * value;
                            }
                        }
                    }
                }
            }
        }
        for triangle in &self.triangles {
            let state = self.state_at(triangle, &self.places);
            let mut stress = state.stress;
            if without_pushed {
                let pulled = principal(stress).map(|(s, way)| (s.max(0.0), way));
                let sum = |f: fn([f64; 2]) -> f64| pulled.iter().map(|(s, w)| s * f(*w)).sum();
                stress = [
                    sum(|w| w[0] * w[0]),
                    sum(|w| w[1] * w[1]),
                    sum(|w| w[0] * w[1]),
                ];
            }
            let changes = triangle.slopes.map(|s| strain_changes(&state.gradient, s));
            for (a, &i) in triangle.corners.iter().enumerate() {
                if self.held[i] {
                    continue;
                }
                for (axis, change) in changes[a].iter().enumerate() {
                    self.moves[2 * i + axis] -= triangle.volume * dot(*change, state.stress);
                }
                for (b, &j) in triangle.corners.iter().enumerate() {
                    if self.held[j] || j > i {
                        continue; // the matrix is symmetric, so one half is enough
                    }
                    let [s, t] = [triangle.slopes[a], triangle.slopes[b]];
                    let turn = s[0] * (stress[0] * t[0] + stress[2] * t[1])
                        + s[1] * (stress[2] * t[0] + stress[1] * t[1]);
                    for p in 0..2 {
                        for q in 0..2 {
                            let (r, c) = (2 * i + p, 2 * j + q);
                            if c <= r {
                                let mut k = dot(changes[a][p], self.stress(changes[b][q]));
                                if p == q {
                                    k += turn;
                                }
                                self.matrix[r * row + self.width + c - r] += triangle.volume * k;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn check(young: f64, poisson: f64) -> Result<(), FemError> {
    if young.is_finite() && young > 0.0 && (0.0..=0.5).contains(&poisson) {
        Ok(())
    } else {
        Err(FemError::Impossible("this stiffness or Poisson's ratio"))
    }
}

/// How the strain (xx, yy and twice xy) changes when a corner moves along x, and along y.
fn strain_changes(gradient: &[[f64; 2]; 2], slope: [f64; 2]) -> [[f64; 3]; 2] {
    gradient.map(|[x, y]| {
        let shear = x * slope[1] + y * slope[0];
        [x * slope[0], y * slope[1], shear]
    })
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The largest and the smallest value of a symmetric matrix (xx, yy, xy) over all directions.
fn principal([x, y, xy]: [f64; 3]) -> [(f64, [f64; 2]); 2] {
    let (middle, half) = (0.5 * (x + y), 0.5 * (x - y));
    let radius = half.hypot(xy);
    let (sin, cos) = (0.5 * xy.atan2(half)).sin_cos();
    [
        (middle + radius, [cos, sin]),
        (middle - radius, [-sin, cos]),
    ]
}

/// Cholesky: writes a symmetric matrix A as L·Lᵀ, in place. Each row has `width` numbers before
/// the diagonal and then the diagonal. Returns `false` if A is not positive definite.
fn split(a: &mut [f64], width: usize) -> bool {
    let row = width + 1;
    for i in 0..a.len() / row {
        let (above, line) = a.split_at_mut(i * row);
        let first = i.saturating_sub(width);
        for j in first..i {
            // Column k of row i is at `width + k - i`, because the diagonal is at `width`.
            let other = &above[j * row..][..row];
            let mine = &line[width + first - i..width + j - i];
            let theirs = &other[width + first - j..width];
            let known: f64 = mine.iter().zip(theirs).map(|(x, y)| x * y).sum();
            line[width + j - i] = (line[width + j - i] - known) / other[width];
        }
        let known: f64 = line[..width].iter().map(|x| x * x).sum();
        let rest = line[width] - known;
        if rest.is_nan() || rest <= 1e-12 * line[width].abs() {
            return false;
        }
        line[width] = rest.sqrt();
    }
    true
}

/// Solves L·Lᵀ·x = b with the result of [`split`]. The answer replaces `b`. Returns b·x.
fn solve_split(l: &[f64], width: usize, b: &mut [f64]) -> f64 {
    let row = width + 1;
    for i in 0..b.len() {
        let line = &l[i * row..][..row];
        let first = i.saturating_sub(width);
        let before = line[width + first - i..width].iter().zip(&b[first..i]);
        let known: f64 = before.map(|(x, y)| x * y).sum();
        b[i] = (b[i] - known) / line[width];
    }
    let product = b.iter().map(|x| x * x).sum();
    for i in (0..b.len()).rev() {
        let line = &l[i * row..][..row];
        let first = i.saturating_sub(width);
        b[i] /= line[width];
        let value = b[i];
        for (x, y) in b[first..i].iter_mut().zip(&line[width + first - i..width]) {
            *x -= value * y;
        }
    }
    product
}

/// A straight bar that is held at its left end. The force acts on its right end.
#[derive(Debug, Clone)]
pub struct Bar {
    /// The bar as triangles. Its axis lies on y = 0 and starts at x = 0.
    pub solid: Solid,
    /// Length and height at rest.
    pub size: [f64; 2],
    /// The points of the right end, and the part of the force that each one gets.
    end: Vec<(usize, f64)>,
    force: [f64; 2],
}

/// A hand needs a moment to pull harder. It changes its force by this many newtons per second.
const HAND: f64 = 10.0;
/// A hand that holds the bar moves by this many meters per second. Without a limit, it could shake
/// the bar until that crushes itself.
const SPEED: f64 = 0.6;
/// How fast the material changes: its stiffness by this many factors of e per second, and its
/// Poisson's ratio by this much per second.
const CHANGE: f64 = 2.0;

impl Bar {
    /// Cuts a bar into squares, `rows` of them on top of each other, and each square into two
    /// triangles.
    ///
    /// # Errors
    ///
    /// [`FemError::Impossible`] for a size that is not possible, or more than 64 rows.
    pub fn new(size: [f64; 2], rows: usize, material: Material) -> Result<Self, FemError> {
        let [length, height] = size;
        let squares = length / height * rows as f64;
        if !(1..=64).contains(&rows) || !(1.0..=10_000.0).contains(&squares) || height <= 0.0 {
            return Err(FemError::Impossible("this size of a bar"));
        }
        let columns = squares.round() as usize;
        let mut points = Vec::with_capacity((columns + 1) * (rows + 1));
        for i in 0..=columns {
            let x = length * i as f64 / columns as f64;
            points.extend((0..=rows).map(|j| [x, height * (j as f64 / rows as f64 - 0.5)]));
        }
        let mut triangles = Vec::with_capacity(2 * columns * rows);
        for i in 0..columns {
            for j in 0..rows {
                let a = i * (rows + 1) + j;
                let [b, c, d] = [a + rows + 1, a + rows + 2, a + 1];
                // Neighboring squares have different diagonals, so that no direction is special.
                triangles.extend(if (i + j) % 2 == 0 {
                    [[a, b, c], [a, c, d]]
                } else {
                    [[a, b, d], [b, c, d]]
                });
            }
        }
        let mut solid = Solid::new(&points, &triangles, material)?;
        (0..=rows).for_each(|j| solid.hold(j));
        let share = |j: usize| if j == 0 || j == rows { 0.5 } else { 1.0 } / rows as f64;
        let end = (0..=rows).map(|j| (columns * (rows + 1) + j, share(j)));
        Ok(Self {
            solid,
            size,
            end: end.collect(),
            force: [0.0; 2],
        })
    }

    /// The force on the right end now.
    #[must_use]
    pub fn force(&self) -> [f64; 2] {
        let hand = self.solid.hand.as_ref();
        hand.map_or(self.force, |hand| hand.force(&self.solid.places))
    }

    /// Lets a hand pull with a new force, which it reaches bit by bit during the next steps. A
    /// force that jumps back and forth would make the bar swing until it crushes itself.
    pub fn pull_towards(&mut self, force: [f64; 2], time: f64) {
        self.pull(towards(self.force(), force, HAND * time));
    }

    /// Lets a hand hold the right end and move to a place during the next steps. Any `pull` ends
    /// this.
    ///
    /// The solver knows the spring of the hand, so that its force changes together with the bar.
    /// [`pull_towards`](Self::pull_towards) with a force that depends on the last place of the bar
    /// is not the same: it always comes too late, and the bar never stops swinging.
    ///
    /// # Errors
    ///
    /// [`FemError::Impossible`] if the hand has no stiffness or no force.
    pub fn hold_towards(&mut self, place: [f64; 2], grip: Grip, time: f64) -> Result<(), FemError> {
        let positive = |x: f64| x.is_finite() && x > 0.0;
        if !(positive(grip.stiffness) && positive(grip.strongest)) {
            return Err(FemError::Impossible("this hand"));
        }
        let now = self.solid.hand.as_ref().map(|hand| hand.place);
        // At first, the hand is where it pulls with the same force as before.
        let now = now.unwrap_or_else(|| {
            let ([x, y], [along, up]) = (self.tip(), self.force);
            [x + along / grip.stiffness, y + up / grip.stiffness]
        });
        self.pull([0.0; 2]);
        self.solid.hand = Some(Hand {
            grip,
            place: towards(now, place, SPEED * time),
            points: self.end.clone(),
        });
        Ok(())
    }

    /// Changes the material bit by bit during the next steps, as if the bar gets warmer or colder. If
    /// a loaded bar got soft at once, that would hit it like a new force.
    ///
    /// # Errors
    ///
    /// [`FemError::Impossible`] if one of the numbers is out of range.
    pub fn stiffen_towards(&mut self, young: f64, poisson: f64, time: f64) -> Result<(), FemError> {
        check(young, poisson)?;
        let (now, most) = (self.solid.material, CHANGE * time);
        let factor = (young / now.young).ln().clamp(-most, most).exp();
        let more = (poisson - now.poisson).clamp(-most, most);
        (self.solid).set_stiffness(now.young * factor, now.poisson + more)
    }

    /// Spreads a force evenly over the right end, at once.
    pub fn pull(&mut self, force: [f64; 2]) {
        self.solid.hand = None;
        self.force = force;
        for &(point, share) in &self.end {
            self.solid.loads[point] = [share * force[0], share * force[1]];
        }
    }

    /// Middle of the right end.
    #[must_use]
    pub fn tip(&self) -> [f64; 2] {
        middle(&self.end, &self.solid.places)
    }

    /// How far a force across the bar moves the axis at the distance `x` from the wall, after the
    /// beam theory of Timoshenko. For the tip, that is P·L³ / (3·E·I) for the bending, plus
    /// P·L / (⅚·G·A) for the shear. The theory only holds for small loads and slender bars.
    #[must_use]
    pub fn theory(&self, force: f64, x: f64) -> f64 {
        let Material {
            young,
            poisson,
            thickness,
            ..
        } = self.solid.material;
        let [length, height] = self.size;
        let area = thickness * height;
        let inertia = area * height * height / 12.0;
        let shear = young / (2.0 * (1.0 + poisson));
        let bending = x * x * (3.0 * length - x) / (6.0 * young * inertia);
        force * (bending + x / (5.0 / 6.0 * shear * area))
    }
}

/// Goes from one place to another, but not farther than `most`.
fn towards(from: [f64; 2], to: [f64; 2], most: f64) -> [f64; 2] {
    let way = [to[0] - from[0], to[1] - from[1]];
    let part = (most / way[0].hypot(way[1]).max(1e-9)).min(1.0);
    [from[0] + part * way[0], from[1] + part * way[1]]
}
