//! A garment that is sewn from flat pieces of woven cloth.
//!
//! Each triangle of the cloth knows its flat shape in the pattern, and how the threads run through
//! it. It resists when the threads get longer, with one stiffness along the warp and one along the
//! weft, and much less when the angle between them changes. Seams are threads that get shorter until
//! two edges lie on each other.
//!
//! A step of implicit Euler looks for the places where all these forces and the inertia are in
//! balance. This is a system of equations that is not linear. Projective dynamics replaces the
//! resistance of each spring by its largest one, which does not depend on the places. So the matrix
//! never changes, and only the right side does. A few rounds of conjugate gradients solve each
//! system about well enough, because the next round corrects the rest. The cost is O(n) for each
//! round and n particles.
//!
//! Sources:
//! - D. Baraff and A. Witkin, "Large steps in cloth simulation", 1998, for the threads in a triangle,
//!   the implicit step and the conjugate gradients.
//! - T. Liu, A. Bargteil, J. O'Brien and L. Kavan, "Fast simulation of mass-spring systems", 2013,
//!   and S. Bouaziz and others, "Projective dynamics", 2014, for the constant matrix.
//! - M. Bergou and others, "A quadratic bending model for inextensible surfaces", 2006.
//!
//! The cloth does not feel itself here, so two folds can pass through each other. The page about
//! cloth shows how to prevent that.

pub mod form;
pub mod pattern;

use form::Form;
use pattern::{Pattern, Thread};

type Vec3 = [f32; 3];

/// Length of a step in seconds. The matrix contains it, so it is a constant too.
pub const STEP: f32 = 1.0 / 60.0;
const GRAVITY: f32 = 9.81;
/// Distance that the cloth keeps from the skin, in meters.
const THICKNESS: f32 = 0.004;
/// Stiffness of the skin in newtons per meter. It is about as stiff as the cloth, or the solver
/// would spend its time on the contacts.
const SKIN: f32 = 3000.0;
/// Stiffness of a seam and of a tape for each particle, in newtons per meter.
const THREAD: f32 = 1500.0;
/// A seam gets shorter by this much in a second, in meters.
const SEWING_SPEED: f32 = 0.35;
/// Below this sliding distance in a step, friction acts like a spring. This makes it smooth.
const STICKS: f32 = 2e-4;

/// What the cloth is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fabric {
    /// Force along the warp for each meter of width, if the threads get twice as long.
    pub warp: f32,
    /// The same along the weft.
    pub weft: f32,
    /// Resistance against a change of the angle between the threads, in newtons per meter.
    pub shear: f32,
    /// Resistance against bending in newton meters.
    pub bend: f32,
    /// Mass of a square meter in kilograms.
    pub mass: f32,
}

impl Fabric {
    /// About like cotton for a summer skirt.
    pub const COTTON: Self = Self {
        warp: 1000.0,
        weft: 600.0,
        shear: 15.0,
        bend: 5e-6,
        mass: 0.15,
    };

    /// Stiffness of a strip that is cut at an angle to the warp. Between the directions of the
    /// threads, the soft shear lets the strip get longer.
    #[must_use]
    pub fn stiffness_at(&self, angle: f32) -> f32 {
        let (s, c) = (angle.sin().powi(2), angle.cos().powi(2));
        1.0 / (c * c / self.warp + s * s / self.weft + s * c / self.shear)
    }
}

/// A triangle of cloth: how to get the direction and length of its threads from its corners.
#[derive(Debug, Clone, Copy)]
struct Weave {
    corners: [u32; 3],
    /// Factors of the three corners. Their sum gives the thread along the warp, which is a vector of
    /// length 1 if the cloth is not stretched.
    warp: [f32; 3],
    weft: [f32; 3],
    area: f32,
}

/// Four particles around an edge, and the factors that measure how much it is bent.
#[derive(Debug, Clone, Copy)]
struct Fold {
    corners: [u32; 4],
    factors: [f32; 4],
    stiffness: f32,
}

/// How to solve the system of linear equations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Solver {
    /// Goes to one particle after the other and puts it where its own equations are right.
    OneByOne,
    /// Conjugate gradients.
    Plain,
    /// Conjugate gradients, where each particle first divides by its own block of the matrix.
    Blocks,
}

/// A garment, or any other cloth, that may hang on a dress form.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::garment::{Fabric, Garment, form::Form, pattern::Pattern};
///
/// let pattern = Pattern::skirt(0.76, 0.4, 0.3, 300);
/// let mut skirt = Garment::new(&pattern, Fabric::COTTON, 0.0);
/// skirt.form = Some(Form::default());
/// skirt.sew();
/// for _ in 0..180 {
///     skirt.step();
/// }
/// assert!(skirt.is_sewn());
/// // It hangs on the hips.
/// let highest = skirt.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
/// assert!(highest > 0.9 && highest < 1.2);
/// ```
#[derive(Debug, Clone)]
pub struct Garment {
    /// Where the particles are.
    pub positions: Vec<Vec3>,
    /// How fast they move.
    pub velocities: Vec<Vec3>,
    /// Particles that do not move by themselves.
    pub pinned: Vec<bool>,
    /// What the garment hangs on.
    pub form: Option<Form>,
    /// Friction between the cloth and the form.
    pub friction: f32,
    /// How often a step corrects the places.
    pub rounds: usize,
    /// How many rounds of conjugate gradients each correction gets.
    pub inner_rounds: usize,
    /// How it solves the linear systems.
    pub solver: Solver,
    /// Whether everything has a weight.
    pub gravity: bool,
    /// Particle and target of a hand that pulls.
    pub hand: Option<(usize, Vec3)>,
    sewing: bool,
    masses: Vec<f32>,
    fabric: Fabric,
    weaves: Vec<Weave>,
    folds: Vec<Fold>,
    threads: Vec<Thread>,
    matrix: Sparse,
    // Places of the last step, and where everything would go without forces.
    before: Vec<Vec3>,
    free: Vec<Vec3>,
    work: Work,
}

/// Memory for the solver, one entry for each particle.
#[derive(Debug, Clone, Default)]
struct Work {
    /// What the contacts add to the matrix: a symmetric block of 3 × 3 numbers for each particle.
    blocks: Vec<[f32; 6]>,
    /// The inverse of each block on the diagonal.
    inverse: Vec<[f32; 6]>,
    residual: Vec<Vec3>,
    change: Vec<Vec3>,
    direction: Vec<Vec3>,
    product: Vec<Vec3>,
    scaled: Vec<Vec3>,
}

impl Garment {
    /// Lays out the pieces of a pattern. `grain` is the angle in radians between the warp and the
    /// long direction of the pieces.
    #[must_use]
    pub fn new(pattern: &Pattern, fabric: Fabric, grain: f32) -> Self {
        let count = pattern.flat.len();
        let along = [-grain.sin(), grain.cos()];
        let across = [grain.cos(), grain.sin()];
        let mut masses = vec![0.0; count];
        let weaves: Vec<Weave> = pattern
            .triangles
            .iter()
            .map(|&corners| {
                let [a, b, c] = corners.map(|i| pattern.flat[i as usize]);
                let twice = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                // How fast the share of each corner grows along a direction.
                let slope = |p: [f32; 2], q: [f32; 2], d: [f32; 2]| {
                    ((p[1] - q[1]) * d[0] + (q[0] - p[0]) * d[1]) / twice
                };
                let slopes = |d| [slope(b, c, d), slope(c, a, d), slope(a, b, d)];
                let area = 0.5 * twice.abs();
                for i in corners {
                    masses[i as usize] += fabric.mass * area / 3.0;
                }
                Weave {
                    corners,
                    warp: slopes(along),
                    weft: slopes(across),
                    area,
                }
            })
            .collect();
        let folds = folds(pattern, fabric.bend);
        let matrix = constant_matrix(&masses, &weaves, &folds, &pattern.threads, &fabric);
        Self {
            positions: pattern.start.clone(),
            velocities: vec![[0.0; 3]; count],
            pinned: vec![false; count],
            form: None,
            friction: 0.4,
            rounds: 4,
            inner_rounds: 20,
            solver: Solver::Blocks,
            gravity: true,
            hand: None,
            sewing: false,
            masses,
            fabric,
            weaves,
            folds,
            threads: pattern.threads.clone(),
            matrix,
            before: pattern.start.clone(),
            free: pattern.start.clone(),
            work: Work::new(count),
        }
    }

    /// Starts to pull the threads of the seams.
    pub fn sew(&mut self) {
        self.sewing = true;
    }

    /// Whether all seams are closed.
    #[must_use]
    pub fn is_sewn(&self) -> bool {
        self.threads.iter().all(|t| !t.is_seam || t.length == 0.0)
    }

    /// The longest thread that still waits for the needle, in meters.
    #[must_use]
    pub fn open_seam(&self) -> f32 {
        let seams = self.threads.iter().filter(|t| t.is_seam);
        seams.map(|t| t.length).fold(0.0, f32::max)
    }

    /// Moves everything by one [`STEP`].
    pub fn step(&mut self) {
        self.begin();
        for _ in 0..self.rounds {
            self.round();
        }
        self.finish();
    }

    /// Starts a step: where would everything go without forces of the cloth?
    pub fn begin(&mut self) {
        let is_sewn = self.is_sewn();
        if self.sewing {
            for thread in self.threads.iter_mut().filter(|t| t.is_seam) {
                thread.length = (thread.length - SEWING_SPEED * STEP).max(0.0);
            }
        }
        // Somebody holds the pieces until the last seam is closed.
        let fall = if self.gravity && is_sewn {
            GRAVITY
        } else {
            0.0
        };
        self.before.clone_from(&self.positions);
        for i in 0..self.positions.len() {
            if !self.pinned[i] {
                self.velocities[i][1] -= STEP * fall;
                self.free[i] = add(self.positions[i], self.velocities[i], STEP);
            } else {
                self.free[i] = self.positions[i];
            }
        }
        // The free places are a good first guess.
        self.positions.clone_from(&self.free);
    }

    /// One correction of all places: finds the forces that are not in balance, and moves the
    /// particles until the constant matrix says that they are.
    ///
    /// The energy with the constant matrix is never below the real one, and both touch at the
    /// current places. So a step that goes down on the first one also goes down on the real one,
    /// even if conjugate gradients stop early.
    pub fn round(&mut self) {
        self.find_residual();
        self.solve(self.solver, self.inner_rounds, |_| {});
        for (position, change) in self.positions.iter_mut().zip(&self.work.change) {
            *position = add(*position, *change, 1.0);
        }
    }

    /// Ends a step: the way that each particle went gives its speed.
    pub fn finish(&mut self) {
        // The air slows the cloth down, and much more so the hands that sew it.
        let keep = if self.is_sewn() { 0.995 } else { 0.9 };
        for i in 0..self.positions.len() {
            let way = sub(self.positions[i], self.before[i]);
            self.velocities[i] = way.map(|w| keep * w / STEP);
        }
        if let Some(form) = &mut self.form {
            form.settle();
        }
    }

    /// The forces that are not in balance, and what the contacts add to the matrix.
    fn find_residual(&mut self) {
        let Self {
            positions,
            work: Work {
                residual, blocks, ..
            },
            ..
        } = self;
        let per_step = 1.0 / (STEP * STEP);
        for i in 0..positions.len() {
            let inertia = per_step * self.masses[i];
            residual[i] = sub(self.free[i], positions[i]).map(|d| inertia * d);
        }
        for weave in &self.weaves {
            let [warp, weft] = threads_of(weave, positions);
            let [f, g] = pull(warp, weft, &self.fabric);
            for k in 0..3 {
                let to = &mut residual[weave.corners[k] as usize];
                *to = add(*to, f, -weave.area * weave.warp[k]);
                *to = add(*to, g, -weave.area * weave.weft[k]);
            }
        }
        for fold in &self.folds {
            let bent = bent(fold, positions);
            for k in 0..4 {
                let to = &mut residual[fold.corners[k] as usize];
                *to = add(*to, bent, -fold.stiffness * fold.factors[k]);
            }
        }
        for thread in &self.threads {
            let [a, b] = thread.ends.map(|e| e as usize);
            let force = thread_force(thread, sub(positions[b], positions[a]));
            residual[a] = add(residual[a], force, 1.0);
            residual[b] = add(residual[b], force, -1.0);
        }
        blocks.fill([0.0; 6]);
        if let Some(form) = &self.form {
            for i in 0..positions.len() {
                let Some((depth, normal)) = form.depth(positions[i], THICKNESS) else {
                    continue;
                };
                let press = SKIN * depth;
                residual[i] = add(residual[i], normal, press);
                add_outer(&mut blocks[i], normal, SKIN);
                // Friction holds back the sliding along the skin, which may move itself.
                let way = sub(sub(positions[i], self.before[i]), form.motion(positions[i]));
                let slide = add(way, normal, -dot(way, normal));
                let grip = self.friction * press / length(slide).max(STICKS);
                residual[i] = add(residual[i], slide, -grip);
                add_all(&mut blocks[i], grip);
                add_outer(&mut blocks[i], normal, -grip);
            }
        }
        if let Some((i, target)) = self.hand {
            const HAND: f32 = 60.0;
            residual[i] = add(residual[i], sub(target, positions[i]), HAND);
            add_all(&mut blocks[i], HAND);
        }
    }

    /// Solves the linear system for the change of all places. Calls `watch` with the change after
    /// each round.
    fn solve(&mut self, solver: Solver, rounds: usize, mut watch: impl FnMut(&[Vec3])) {
        let Self {
            matrix,
            pinned,
            work:
                Work {
                    blocks,
                    inverse,
                    residual,
                    change,
                    direction,
                    product,
                    scaled,
                },
            ..
        } = self;
        let count = residual.len();
        change.fill([0.0; 3]);
        for i in 0..count {
            let mut own = blocks[i];
            add_all(&mut own, matrix.diagonal[i]);
            // Pinned particles do not move, whatever the forces are.
            inverse[i] = match solver {
                _ if pinned[i] => [0.0; 6],
                Solver::Plain => [1.0, 1.0, 1.0, 0.0, 0.0, 0.0],
                _ => invert(own),
            };
        }
        if solver == Solver::OneByOne {
            for _ in 0..rounds {
                for i in 0..count {
                    // What is left of its equations if it stood still and the others are right.
                    let left = add(residual[i], matrix.others(i, change), -1.0);
                    change[i] = times(&inverse[i], left);
                }
                watch(change);
            }
            return;
        }
        let mut size = 0.0;
        for i in 0..count {
            direction[i] = times(&inverse[i], residual[i]);
            size += dot(residual[i], direction[i]);
        }
        for _ in 0..rounds {
            matrix.multiply(direction, product);
            let mut curve = 0.0;
            for i in 0..count {
                product[i] = add(product[i], times(&blocks[i], direction[i]), 1.0);
                curve += dot(direction[i], product[i]);
            }
            if curve <= 0.0 {
                break; // nothing left to do
            }
            // Go to the lowest point along this direction.
            let far = size / curve;
            let mut next = 0.0;
            for i in 0..count {
                change[i] = add(change[i], direction[i], far);
                residual[i] = add(residual[i], product[i], -far);
                scaled[i] = times(&inverse[i], residual[i]);
                next += dot(residual[i], scaled[i]);
            }
            watch(change);
            // The next direction does not undo what the earlier ones have reached.
            let keep = next / size;
            for i in 0..count {
                direction[i] = add(scaled[i], direction[i], keep);
            }
            size = next;
        }
    }

    /// Solves the first system of the next step, without moving anything. Returns how far each
    /// particle is from its right place after each round, in meters, for each of the solvers.
    #[must_use]
    pub fn compare(&self, solvers: &[Solver], rounds: usize) -> Vec<Vec<Vec<f32>>> {
        let mut copy = self.clone();
        copy.begin();
        copy.find_residual();
        let start = copy.work.residual.clone();
        copy.solve(Solver::Blocks, 3000, |_| {});
        let right = copy.work.change.clone();
        let far = |change: &[Vec3]| -> Vec<f32> {
            let pairs = change.iter().zip(&right);
            pairs.map(|(a, b)| length(sub(*a, *b))).collect()
        };
        let mut all = Vec::new();
        for &solver in solvers {
            copy.work.residual.clone_from(&start);
            let mut history = vec![right.iter().map(|r| length(*r)).collect()];
            copy.solve(solver, rounds, |change| history.push(far(change)));
            all.push(history);
        }
        all
    }

    /// What a step makes as small as possible: the energy of the cloth and the seams, and the
    /// distance to the free places. Without contacts, each round makes it smaller.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let x = &self.positions;
        let square = |v: Vec3| f64::from(dot(v, v));
        let mut sum = 0.0;
        for i in 0..x.len() {
            let inertia = 0.5 * f64::from(self.masses[i] / (STEP * STEP));
            sum += inertia * square(sub(x[i], self.free[i]));
        }
        let fabric = &self.fabric;
        for weave in &self.weaves {
            let [warp, weft] = threads_of(weave, x);
            let longer = |v, k: f32| f64::from(k) * (square(v).sqrt() - 1.0).powi(2);
            let [p, q] = right_angle(warp, weft);
            let shear = square(sub(warp, p)) + square(sub(weft, q));
            let all = longer(warp, fabric.warp)
                + longer(weft, fabric.weft)
                + 2.0 * f64::from(fabric.shear) * shear;
            sum += 0.5 * f64::from(weave.area) * all;
        }
        for fold in &self.folds {
            sum += 0.5 * f64::from(fold.stiffness) * square(bent(fold, x));
        }
        for thread in &self.threads {
            let [a, b] = thread.ends.map(|e| x[e as usize]);
            sum += 0.5 * square(thread_force(thread, sub(b, a))) / f64::from(THREAD);
        }
        sum
    }

    /// Force that the cloth puts on a pinned particle.
    #[must_use]
    pub fn force_on(&mut self, particles: &[usize]) -> Vec3 {
        self.free.clone_from(&self.positions);
        self.find_residual();
        let forces = particles.iter().map(|&i| self.work.residual[i]);
        forces.fold([0.0; 3], |sum, f| add(sum, f, 1.0))
    }

    /// How much longer the threads are on average, along the warp and along the weft, and the
    /// average change of the angle between them in radians.
    #[must_use]
    pub fn strain(&self) -> [f32; 3] {
        let mut sum = [0.0; 3];
        let mut area = 0.0;
        for weave in &self.weaves {
            let [warp, weft] = threads_of(weave, &self.positions);
            let [l, m] = [length(warp), length(weft)];
            let sine = dot(warp, weft) / (l * m).max(1e-9);
            for (s, v) in sum.iter_mut().zip([l - 1.0, m - 1.0, sine.asin().abs()]) {
                *s += weave.area * v;
            }
            area += weave.area;
        }
        sum.map(|s| s / area)
    }

    /// Number of entries in the matrix that are not zero.
    #[must_use]
    pub fn entries(&self) -> usize {
        self.matrix.values.len() + self.matrix.diagonal.len()
    }

    /// The columns of the entries beside the diagonal, for each row.
    pub fn neighbors(&self, row: usize) -> &[u32] {
        let (from, to) = (self.matrix.starts[row], self.matrix.starts[row + 1]);
        &self.matrix.columns[from as usize..to as usize]
    }

    /// Makes the matrix again, only to see how long this takes.
    pub fn rebuild_matrix(&mut self) {
        self.matrix = constant_matrix(
            &self.masses,
            &self.weaves,
            &self.folds,
            &self.threads,
            &self.fabric,
        );
    }
}

/// Both threads of a triangle: how the cloth takes one meter along the warp and along the weft.
fn threads_of(weave: &Weave, x: &[Vec3]) -> [Vec3; 2] {
    let [a, b, c] = weave.corners.map(|i| x[i as usize]);
    [&weave.warp, &weave.weft].map(|k| [0, 1, 2].map(|d| k[0] * a[d] + k[1] * b[d] + k[2] * c[d]))
}

/// The nearest two vectors that are at a right angle to each other.
fn right_angle(a: Vec3, b: Vec3) -> [Vec3; 2] {
    // Each vector gives up the same part of the other one. This part solves a quadratic equation.
    let (both, sum) = (2.0 * dot(a, b), dot(a, a) + dot(b, b));
    let part = both / (sum + (sum * sum - both * both).max(0.0).sqrt()).max(1e-12);
    // If the triangle has no area left, no direction is better than another one.
    let scale = 1.0 / (1.0 - part * part).max(0.05);
    [add(a, b, -part), add(b, a, -part)].map(|v| v.map(|c| scale * c))
}

/// Force on both threads for each square meter.
fn pull(warp: Vec3, weft: Vec3, fabric: &Fabric) -> [Vec3; 2] {
    let stretch = |v: Vec3, stiffness: f32| {
        let part = stiffness * (1.0 - 1.0 / length(v).max(1e-6));
        v.map(|c| part * c)
    };
    let [p, q] = right_angle(warp, weft);
    // Twice the shear stiffness, because each thread does half of the turning.
    let shear = 2.0 * fabric.shear;
    [
        add(stretch(warp, fabric.warp), sub(warp, p), shear),
        add(stretch(weft, fabric.weft), sub(weft, q), shear),
    ]
}

/// Pull of a thread from its first end to the second one.
fn thread_force(thread: &Thread, way: Vec3) -> Vec3 {
    let long = length(way);
    let mut more = long - thread.length;
    if thread.is_seam {
        more = more.max(0.0); // it can hang loose
    }
    let part = THREAD * more / long.max(1e-9);
    way.map(|w| part * w)
}

fn bent(fold: &Fold, x: &[Vec3]) -> Vec3 {
    let mut sum = [0.0; 3];
    for (corner, factor) in fold.corners.iter().zip(fold.factors) {
        sum = add(sum, x[*corner as usize], factor);
    }
    sum
}

/// Finds all edges with two triangles. For cloth that is flat in the pattern and does not stretch
/// much, the bending of an edge is one vector that depends on the places in a linear way.
fn folds(pattern: &Pattern, stiffness: f32) -> Vec<Fold> {
    // Both ends in order, and then the corner on the other side of each triangle.
    let mut edges: Vec<[u32; 3]> = Vec::with_capacity(3 * pattern.triangles.len());
    for &[a, b, c] in &pattern.triangles {
        for [i, j, k] in [[a, b, c], [b, c, a], [c, a, b]] {
            edges.push([i.min(j), i.max(j), k]);
        }
    }
    edges.sort_unstable();
    let at = |i: u32| pattern.flat[i as usize];
    // Cotangent of the angle at a corner, and twice the area.
    let angle = |corner: u32, p: u32, q: u32| {
        let ([o, p], q) = ([at(corner), at(p)], at(q));
        let (u, v) = ([p[0] - o[0], p[1] - o[1]], [q[0] - o[0], q[1] - o[1]]);
        let twice = (u[0] * v[1] - u[1] * v[0]).abs();
        ((u[0] * v[0] + u[1] * v[1]) / twice, twice)
    };
    let pairs = edges.windows(2).filter(|w| w[0][..2] == w[1][..2]);
    pairs
        .map(|w| {
            let ([i, j, k], l) = (w[0], w[1][2]);
            let (ik, area) = angle(i, j, k);
            let (il, more) = angle(i, j, l);
            let (jk, jl) = (angle(j, i, k).0, angle(j, i, l).0);
            Fold {
                corners: [i, j, k, l],
                factors: [jk + jl, ik + il, -ik - jk, -il - jl],
                stiffness: 6.0 * stiffness / (area + more),
            }
        })
        .collect()
}

/// The matrix of projective dynamics. Each force adds its largest stiffness.
fn constant_matrix(
    masses: &[f32],
    weaves: &[Weave],
    folds: &[Fold],
    threads: &[Thread],
    fabric: &Fabric,
) -> Sparse {
    let mut entries = Vec::with_capacity(9 * weaves.len() + 16 * folds.len());
    for (i, mass) in masses.iter().enumerate() {
        entries.push((i as u32, i as u32, mass / (STEP * STEP)));
    }
    let shear = 2.0 * fabric.shear;
    for w in weaves {
        for i in 0..3 {
            for j in 0..3 {
                let warp = (fabric.warp + shear) * w.warp[i] * w.warp[j];
                let weft = (fabric.weft + shear) * w.weft[i] * w.weft[j];
                entries.push((w.corners[i], w.corners[j], w.area * (warp + weft)));
            }
        }
    }
    for f in folds {
        for i in 0..4 {
            for j in 0..4 {
                let value = f.stiffness * f.factors[i] * f.factors[j];
                entries.push((f.corners[i], f.corners[j], value));
            }
        }
    }
    for t in threads {
        let [a, b] = t.ends;
        entries.extend([
            (a, a, THREAD),
            (b, b, THREAD),
            (a, b, -THREAD),
            (b, a, -THREAD),
        ]);
    }
    Sparse::new(masses.len(), entries)
}

/// A symmetric matrix with few entries in each row. One number stands for x, y and z.
#[derive(Debug, Clone, Default)]
struct Sparse {
    diagonal: Vec<f32>,
    /// Row i has the entries from `starts[i]` to `starts[i + 1]`.
    starts: Vec<u32>,
    columns: Vec<u32>,
    values: Vec<f32>,
}

impl Sparse {
    /// Adds up entries that are given as row, column and value.
    fn new(rows: usize, mut entries: Vec<(u32, u32, f32)>) -> Self {
        entries.sort_unstable_by_key(|e| (e.0, e.1));
        let mut matrix = Self {
            diagonal: vec![0.0; rows],
            starts: vec![0; rows + 1],
            ..Self::default()
        };
        let mut last = None;
        for (row, column, value) in entries {
            if row == column {
                matrix.diagonal[row as usize] += value;
            } else if last == Some((row, column)) {
                *matrix.values.last_mut().expect("there is a last entry") += value;
            } else {
                last = Some((row, column));
                matrix.columns.push(column);
                matrix.values.push(value);
                matrix.starts[row as usize + 1] = matrix.values.len() as u32;
            }
        }
        for i in 0..rows {
            matrix.starts[i + 1] = matrix.starts[i + 1].max(matrix.starts[i]);
        }
        matrix
    }

    /// The row times x, without the diagonal.
    #[inline]
    fn others(&self, row: usize, x: &[Vec3]) -> Vec3 {
        let range = self.starts[row] as usize..self.starts[row + 1] as usize;
        let mut sum = [0.0; 3];
        for (column, value) in self.columns[range.clone()].iter().zip(&self.values[range]) {
            sum = add(sum, x[*column as usize], *value);
        }
        sum
    }

    fn multiply(&self, x: &[Vec3], out: &mut [Vec3]) {
        for (i, out) in out.iter_mut().enumerate() {
            *out = add(self.others(i, x), x[i], self.diagonal[i]);
        }
    }
}

impl Work {
    fn new(count: usize) -> Self {
        let zero = vec![[0.0; 3]; count];
        Self {
            blocks: vec![[0.0; 6]; count],
            inverse: vec![[0.0; 6]; count],
            residual: zero.clone(),
            change: zero.clone(),
            direction: zero.clone(),
            product: zero.clone(),
            scaled: zero,
        }
    }
}

// Blocks are symmetric, so six numbers are enough: xx, yy, zz, xy, xz and yz.

/// Adds a number that is the same in all directions.
fn add_all(block: &mut [f32; 6], value: f32) {
    block[..3].iter_mut().for_each(|b| *b += value);
}

/// Adds `scale` times the square of a direction.
fn add_outer(block: &mut [f32; 6], [x, y, z]: Vec3, scale: f32) {
    let outer = [x * x, y * y, z * z, x * y, x * z, y * z];
    for (b, o) in block.iter_mut().zip(outer) {
        *b += scale * o;
    }
}

#[inline]
fn times([a, b, c, d, e, f]: &[f32; 6], [x, y, z]: Vec3) -> Vec3 {
    [
        a * x + d * y + e * z,
        d * x + b * y + f * z,
        e * x + f * y + c * z,
    ]
}

fn invert([a, b, c, d, e, f]: [f32; 6]) -> [f32; 6] {
    let (x, y, z) = (b * c - f * f, e * f - d * c, d * f - e * b);
    let one = 1.0 / (a * x + d * y + e * z);
    let rest = [a * c - e * e, a * b - d * d, d * e - a * f];
    [x, rest[0], rest[1], y, z, rest[2]].map(|v| one * v)
}

#[inline]
fn add(a: Vec3, b: Vec3, scale: f32) -> Vec3 {
    [
        a[0] + scale * b[0],
        a[1] + scale * b[1],
        a[2] + scale * b[2],
    ]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    add(a, b, -1.0)
}

#[inline]
fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: Vec3) -> f32 {
    dot(a, a).sqrt()
}
