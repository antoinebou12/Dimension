//! A muscle as soft matter, with fibers in it.
//!
//! The muscle consists of points with springs between them. Three rules move them:
//!
//! - Fibers run from one tendon to the other. An active fiber wants to be shorter.
//! - The space between two slices keeps its volume, because a muscle is mostly water.
//! - All other springs hold the flesh together, but they are weak.
//!
//! Nothing tells the muscle to bulge. It has to, because it gets shorter and keeps its volume.
//!
//! It hangs from a bone and holds a weight at its lower end, which can be a hundred times heavier
//! than the muscle. Or both ends are tied to tendons that move them, and the muscle lies on a bone,
//! as in [`super::elbow`]. Each step looks for the speeds that fit to the forces at its end, not at
//! its start. That is one system of linear equations for all points together, and the method of
//! conjugate gradients solves it (D. Baraff and A. Witkin, *Large Steps in Cloth Simulation*, 1998).

/// A place or an arrow in space.
pub type Vec3 = [f64; 3];

/// Points in each of the two rings of a slice.
const AROUND: usize = 8;
/// Points in a slice: the middle and two rings. Also the number of fibers.
const SLICE: usize = 1 + 2 * AROUND;
/// Mass of one cubic meter of muscle.
const DENSITY: f64 = 1060.0;
const GRAVITY: f64 = 9.81;
/// Stiffness of the flesh in pascals.
const FLESH: f64 = 1.5e4;
/// Stiffness against a change of the volume.
const VOLUME: f64 = 2e6;
/// The pull of a fully active muscle at its first length, for each square meter of its thickest
/// slice.
const PULL: f64 = 2.5e5;
/// Fibers stop to pull when they have this part of their first length.
const SHORTEST: f64 = 0.5;
/// Stiffness of fibers that something pulls longer.
const SLACK: f64 = 4e5;
/// How much stiffer the tendons are.
const TENDON: f64 = 12.0;
/// The part of the muscle at each end that is a tendon.
const TENDON_PART: f64 = 0.12;
/// Length of a small step in seconds.
const STEP: f64 = 1.0 / 60.0;
/// How fast a swing dies out, for each second.
const FRICTION: f64 = 5.0;
/// The solver stops when the speeds are right up to about this many meters per second.
const EXACT: f64 = 1e-4;
/// How hard a bone pushes a point of the muscle away, in newtons for each meter.
const PRESS: f64 = 4e3;

/// What a spring does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Holds the flesh together.
    Flesh,
    /// Pulls if the muscle is active, up to `SHORTEST` of its length.
    Fiber,
    /// Only pulls if it gets longer than at rest.
    Slack,
}

#[derive(Debug, Clone)]
struct Spring {
    ends: [usize; 2],
    rest: f64,
    /// Force in newtons for each meter. For a fiber, at full activation.
    hard: f64,
    kind: Kind,
}

/// A straight round bone that the muscle can not go into.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bone {
    /// The middle of both ends.
    pub ends: [Vec3; 2],
    /// Its radius.
    pub radius: f64,
}

/// How the force of a spring changes when its ends move.
struct Change {
    ends: [usize; 2],
    way: Vec3,
    /// If they move along the spring, and if they move sideways.
    hard: [f64; 2],
}

/// A muscle that hangs down and holds a weight.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::muscle::flesh::Flesh;
///
/// let mut muscle = Flesh::new(0.2, 0.025, 12, 5.0);
/// muscle.activation = 0.6;
/// muscle.advance(1.0);
/// // Shorter and thicker, with the same volume.
/// assert!(muscle.length() < 0.9);
/// assert!(muscle.thickness() > 1.05);
/// assert!((muscle.volume() - 1.0).abs() < 0.02);
/// ```
#[derive(Debug, Clone)]
pub struct Flesh {
    /// How active the muscle is, from 0 to 1.
    pub activation: f64,
    /// Whether it keeps its volume. Real muscles do.
    pub keeps_volume: bool,
    /// Mass at the lower end in kilograms. Without a meaning if both ends are tied.
    pub load: f64,
    /// Acceleration of all points.
    pub gravity: Vec3,
    /// Where something holds the middle of the upper and of the lower end. Without it, the upper end
    /// is fixed and the lower one goes up and down with the load.
    pub tied: Option<[Vec3; 2]>,
    /// A bone that the muscle lies on.
    pub bone: Option<Bone>,
    points: Vec<Vec3>,
    speeds: Vec<Vec3>,
    masses: Vec<f64>,
    springs: Vec<Spring>,
    /// Tetrahedra between the first two slices. All other spaces have the same ones.
    pieces: Vec<[usize; 4]>,
    /// Volume between two slices at rest.
    spaces: Vec<f64>,
    start: [f64; 2],
    /// Points of the first and the last slice around their middle, for a muscle that hangs down.
    plates: [[Vec3; SLICE]; 2],
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The same direction with the length 1.
fn unit(a: Vec3) -> Vec3 {
    let part = 1.0 / dot(a, a).sqrt().max(1e-12);
    a.map(|x| part * x)
}

/// Moves a point along a direction.
fn shift(point: &mut Vec3, way: Vec3, far: f64) {
    point[0] += far * way[0];
    point[1] += far * way[1];
    point[2] += far * way[2];
}

/// Turns a way that belongs to a muscle that hangs down, so that it fits to one along `along`.
fn turned(way: Vec3, along: Vec3) -> Vec3 {
    // The shortest turn from straight down.
    let axis = cross([0.0, -1.0, 0.0], along);
    let cosine = -along[1];
    let mut out = cross(axis, way);
    shift(&mut out, way, cosine);
    shift(&mut out, axis, dot(axis, way) / (1.0 + cosine).max(1e-9));
    out
}

/// Whether a slice belongs to one of the two tendons.
fn is_tendon(slice: usize, slices: usize) -> bool {
    let t = (slice as f64 + 0.5) / slices as f64;
    t.min(1.0 - t) < TENDON_PART
}

/// Radius of the muscle at a height from 0 to 1, compared to its thickest place. The ends are
/// tendons.
fn shape(t: f64) -> f64 {
    0.22 + 0.78 * (std::f64::consts::PI * t).sin().max(0.0).powf(1.3)
}

/// The triangles of a slice, with their corners in ascending order.
fn triangles() -> Vec<[usize; 3]> {
    let mut out = Vec::new();
    for k in 0..AROUND {
        let [a, b] = [1 + k, 1 + (k + 1) % AROUND];
        let [c, d] = [a + AROUND, b + AROUND];
        out.extend([[0, a, b], [a, b, c], [b, c, d]]);
    }
    for triangle in &mut out {
        triangle.sort_unstable();
    }
    out
}

impl Flesh {
    /// A muscle with this length and largest radius in meters, cut into slices, with a weight in
    /// kilograms.
    ///
    /// # Panics
    ///
    /// If a size is not positive, or if there are fewer than four slices.
    #[must_use]
    pub fn new(length: f64, radius: f64, slices: usize, load: f64) -> Self {
        assert!(
            length > 0.0 && radius > 0.0 && slices >= 4,
            "a muscle needs a size and at least four slices"
        );
        let mut points = Vec::with_capacity((slices + 1) * SLICE);
        for slice in 0..=slices {
            let t = slice as f64 / slices as f64;
            points.push([0.0, -t * length, 0.0]);
            for ring in [0.55, 1.0] {
                for k in 0..AROUND {
                    let angle = std::f64::consts::TAU * k as f64 / AROUND as f64;
                    let r = radius * shape(t) * ring;
                    points.push([r * angle.cos(), -t * length, r * angle.sin()]);
                }
            }
        }
        let far = |a: usize, b: usize| {
            let way = sub(points[a], points[b]);
            dot(way, way).sqrt()
        };
        let spring = |a: usize, b: usize, hard: f64, kind: Kind| Spring {
            ends: [a, b],
            rest: far(a, b) * if kind == Kind::Fiber { SHORTEST } else { 1.0 },
            hard,
            kind,
        };

        // Three tetrahedra above each triangle. Because the corners are in ascending order, they
        // always fit to those of the neighbors.
        let mut pieces = Vec::new();
        let mut pairs = std::collections::BTreeSet::new();
        for [a, b, c] in triangles() {
            let [d, e, f] = [a, b, c].map(|p| p + SLICE);
            for mut piece in [[a, b, c, f], [a, b, e, f], [a, d, e, f]] {
                for i in 0..4 {
                    for k in i + 1..4 {
                        pairs.insert([piece[i], piece[k]]);
                    }
                }
                let [p, q, r, s] = piece.map(|p| points[p]);
                if dot(sub(q, p), cross(sub(r, p), sub(s, p))) < 0.0 {
                    piece.swap(2, 3);
                }
                pieces.push(piece);
            }
        }
        let area = std::f64::consts::PI * radius * radius / SLICE as f64;
        let mut springs = Vec::new();
        for slice in 0..slices {
            let first = slice * SLICE;
            for [a, b] in &pairs {
                // The springs of the lower slice belong to the next space, except for the last one.
                if *a >= SLICE && slice + 1 < slices {
                    continue;
                }
                let [a, b] = [first + a, first + b];
                springs.push(spring(a, b, FLESH * far(a, b), Kind::Flesh));
            }
            let tendon = is_tendon(slice, slices);
            for fiber in first..first + SLICE {
                let [a, b] = [fiber, fiber + SLICE];
                let slack = SLACK * if tendon { TENDON } else { 1.0 };
                springs.push(spring(a, b, slack * area / far(a, b), Kind::Slack));
                if !tendon {
                    let hard = PULL * area / ((1.0 - SHORTEST) * far(a, b));
                    springs.push(spring(a, b, hard, Kind::Fiber));
                }
            }
        }

        let mut flesh = Self {
            activation: 0.0,
            keeps_volume: true,
            load,
            gravity: [0.0, -GRAVITY, 0.0],
            tied: None,
            bone: None,
            plates: [0, slices * SLICE]
                .map(|first| std::array::from_fn(|k| sub(points[first + k], points[first]))),
            speeds: vec![[0.0; 3]; points.len()],
            masses: vec![0.0; points.len()],
            points,
            springs,
            pieces,
            spaces: vec![1.0; slices],
            start: [1.0; 2],
        };
        let corners = 4 * flesh.pieces.len();
        for slice in 0..slices {
            let volume = flesh.space(slice);
            flesh.spaces[slice] = volume;
            for p in flesh.pieces.iter().flatten() {
                flesh.masses[slice * SLICE + p] += DENSITY * volume / corners as f64;
            }
        }
        flesh.start = [flesh.length(), flesh.thickness()];
        flesh
    }

    fn slices(&self) -> usize {
        self.spaces.len()
    }

    /// The part of the length of a muscle with this many slices that is tendon, at both ends
    /// together.
    #[must_use]
    pub fn tendon_part(slices: usize) -> f64 {
        let count = (0..slices).filter(|s| is_tendon(*s, slices)).count();
        count as f64 / slices.max(1) as f64
    }

    /// Ties both ends to these places and puts the muscle there at once, at rest and straight.
    pub fn place(&mut self, ends: [Vec3; 2]) {
        let slices = self.slices();
        let way = sub(ends[1], ends[0]);
        let along = unit(way);
        for slice in 0..=slices {
            let t = slice as f64 / slices as f64;
            let old = self.points[slice * SLICE];
            let mut middle = ends[0];
            shift(&mut middle, way, t);
            for point in &mut self.points[slice * SLICE..(slice + 1) * SLICE] {
                let out = turned(sub(*point, old), along);
                *point = middle;
                shift(point, out, 1.0);
            }
        }
        self.speeds.fill([0.0; 3]);
        self.tied = Some(ends);
    }

    /// Speeds that bring the first and the last slice to their places within a step.
    fn carry(&mut self, ends: [Vec3; 2], step: f64) {
        let along = unit(sub(ends[1], ends[0]));
        let firsts = [0, self.slices() * SLICE];
        for ((end, first), plate) in ends.into_iter().zip(firsts).zip(self.plates) {
            for (k, out) in plate.into_iter().enumerate() {
                let mut goal = end;
                shift(&mut goal, turned(out, along), 1.0);
                self.speeds[first + k] = sub(goal, self.points[first + k]).map(|x| x / step);
            }
        }
    }

    /// The points of the muscle.
    #[must_use]
    pub fn points(&self) -> &[Vec3] {
        &self.points
    }

    /// The surface as triangles, whose corners are counterclockwise seen from outside.
    #[must_use]
    pub fn surface(&self) -> Vec<[usize; 3]> {
        let mut out = Vec::new();
        let last = self.slices();
        let ring = |slice: usize, k: usize| slice * SLICE + 1 + AROUND + k % AROUND;
        for k in 0..AROUND {
            for slice in 0..last {
                let [a, b] = [ring(slice, k), ring(slice, k + 1)];
                let [c, d] = [ring(slice + 1, k), ring(slice + 1, k + 1)];
                out.extend([[a, b, c], [b, d, c]]);
            }
            out.push([0, ring(0, k + 1), ring(0, k)]);
            out.push([last * SLICE, ring(last, k), ring(last, k + 1)]);
        }
        out
    }

    /// The points of each fiber, from the upper to the lower end.
    #[must_use]
    pub fn fibers(&self) -> Vec<Vec<usize>> {
        let line = |first: usize| (0..=self.slices()).map(|s| s * SLICE + first).collect();
        (0..SLICE).map(line).collect()
    }

    /// The way from the middle of the upper end to the middle of the lower one.
    fn axis(&self) -> Vec3 {
        sub(self.points[self.slices() * SLICE], self.points[0])
    }

    /// Length compared to the start.
    #[must_use]
    pub fn length(&self) -> f64 {
        dot(self.axis(), self.axis()).sqrt() / self.start[0]
    }

    /// The largest radius compared to the start.
    #[must_use]
    pub fn thickness(&self) -> f64 {
        let along = unit(self.axis());
        let mean = |slice: &[Vec3; SLICE]| {
            // The distance from a line through the middle.
            let far = |p: &Vec3| {
                let out = cross(along, sub(*p, slice[0]));
                dot(out, out).sqrt()
            };
            slice[1 + AROUND..].iter().map(far).sum::<f64>() / AROUND as f64
        };
        let slices = self.points.as_chunks::<SLICE>().0.iter().map(mean);
        slices.fold(0.0, f64::max) / self.start[1]
    }

    /// Volume compared to the start.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.cubic_meters() / self.spaces.iter().sum::<f64>()
    }

    /// Volume in cubic meters.
    #[must_use]
    pub fn cubic_meters(&self) -> f64 {
        (0..self.slices()).map(|s| self.space(s)).sum()
    }

    /// Volume between a slice and the next one.
    fn space(&self, slice: usize) -> f64 {
        let volume = |piece: &[usize; 4]| {
            let [a, b, c, d] = piece.map(|p| self.points[slice * SLICE + p]);
            dot(sub(b, a), cross(sub(c, a), sub(d, a))) / 6.0
        };
        self.pieces.iter().map(volume).sum()
    }

    /// Moves the muscle by `time` seconds.
    pub fn advance(&mut self, time: f64) {
        let steps = (time / STEP).round().max(1.0) as usize;
        for _ in 0..steps {
            self.step(time / steps as f64);
        }
    }

    fn step(&mut self, step: f64) {
        let end = self.slices() * SLICE;
        if let Some(ends) = self.tied {
            self.carry(ends, step);
        }
        let mut masses = self.masses.clone();
        for mass in &mut masses[end..] {
            *mass += self.load / SLICE as f64;
        }
        // What the points would do without any change of the forces: mass times speed.
        let mut push: Vec<Vec3> = self.speeds.clone();
        for (push, mass) in push.iter_mut().zip(&masses) {
            shift(push, self.gravity, step);
            *push = push.map(|v| mass * v);
        }
        let mut diagonal: Vec<f64> = masses.iter().map(|m| m * (1.0 + step * FRICTION)).collect();
        let friction = diagonal.clone();

        let mut changes = Vec::with_capacity(self.springs.len());
        for spring in &self.springs {
            let [a, b] = spring.ends;
            let (length, way) = self.between(a, b);
            let longer = length - spring.rest;
            let hard = match spring.kind {
                Kind::Fiber => self.activation * spring.hard,
                Kind::Flesh | Kind::Slack => spring.hard,
            };
            // Fibers can pull, but they can not push.
            if hard <= 0.0 || longer <= 0.0 && spring.kind != Kind::Flesh {
                continue;
            }
            let pull = step * hard * longer;
            shift(&mut push[a], way, pull);
            shift(&mut push[b], way, -pull);
            let hard = [hard, (hard * longer / length).max(0.0)].map(|h| step * step * h);
            for p in [a, b] {
                diagonal[p] += (hard[0] + 2.0 * hard[1]) / 3.0;
            }
            changes.push(Change {
                ends: [a, b],
                way,
                hard,
            });
        }
        let stiff = if self.keeps_volume {
            VOLUME
        } else {
            0.02 * FLESH
        };
        let mut spaces = Vec::with_capacity(self.slices());
        for (slice, rest) in self.spaces.iter().enumerate() {
            let ways = self.outward(slice);
            let hard = stiff / rest;
            let press = step * hard * (rest - self.space(slice));
            let hard = step * step * hard;
            for (p, way) in ways.iter().enumerate() {
                let p = slice * SLICE + p;
                shift(&mut push[p], *way, press);
                diagonal[p] += hard * dot(*way, *way) / 3.0;
            }
            spaces.push((ways, hard));
        }
        // Points that are in the bone. It pushes them straight away from its middle.
        let mut walls = Vec::new();
        for (p, point) in self.points.iter().enumerate() {
            let inside = self.bone.map(|bone| bone.inside(*point));
            if let Some((depth, away)) = inside.filter(|(depth, _)| *depth > 0.0) {
                shift(&mut push[p], away, step * PRESS * depth);
                diagonal[p] += step * step * PRESS / 3.0;
                walls.push((p, away));
            }
        }
        // What the forces do against these speeds, until the end of the step.
        let against = |speeds: &[Vec3], out: &mut [Vec3]| {
            for ((out, speed), mass) in out.iter_mut().zip(speeds).zip(&friction) {
                *out = [mass * speed[0], mass * speed[1], mass * speed[2]];
            }
            for Change {
                ends: [a, b],
                way,
                hard: [along, aside],
            } in &changes
            {
                let faster = sub(speeds[*a], speeds[*b]);
                let part = (along - aside) * dot(faster, *way);
                shift(&mut out[*a], *way, part);
                shift(&mut out[*a], faster, *aside);
                shift(&mut out[*b], *way, -part);
                shift(&mut out[*b], faster, -aside);
            }
            for (slice, (ways, hard)) in spaces.iter().enumerate() {
                let first = slice * SLICE;
                let grows: f64 = ways
                    .iter()
                    .zip(&speeds[first..])
                    .map(|(w, v)| dot(*w, *v))
                    .sum();
                for (out, way) in out[first..].iter_mut().zip(ways) {
                    shift(out, *way, hard * grows);
                }
            }
            for (p, away) in &walls {
                let part = step * step * PRESS * dot(speeds[*p], *away);
                shift(&mut out[*p], *away, part);
            }
        };
        let mean = diagonal[end..].iter().sum::<f64>() / SLICE as f64;
        diagonal[end..].fill(mean);
        let tied = self.tied.is_some();
        solve(&mut self.speeds, &push, &diagonal, tied, against);
        for (point, speed) in self.points.iter_mut().zip(&self.speeds) {
            shift(point, *speed, step);
        }
    }

    /// Distance and direction from one point to another.
    fn between(&self, a: usize, b: usize) -> (f64, Vec3) {
        let way = sub(self.points[b], self.points[a]);
        let length = dot(way, way).sqrt();
        let part = 1.0 / length.max(1e-12);
        (length, [part * way[0], part * way[1], part * way[2]])
    }

    /// Where each point around a space has to go to make it larger, and by how much it does.
    fn outward(&self, slice: usize) -> [Vec3; 2 * SLICE] {
        let mut out = [[0.0; 3]; 2 * SLICE];
        for piece in &self.pieces {
            let [a, b, c, d] = piece.map(|p| self.points[slice * SLICE + p]);
            let [u, v, w] = [sub(b, a), sub(c, a), sub(d, a)];
            let [x, y, z] = [cross(v, w), cross(w, u), cross(u, v)];
            for k in 0..3 {
                out[piece[1]][k] += x[k] / 6.0;
                out[piece[2]][k] += y[k] / 6.0;
                out[piece[3]][k] += z[k] / 6.0;
                out[piece[0]][k] -= (x[k] + y[k] + z[k]) / 6.0;
            }
        }
        out
    }
}

impl Bone {
    /// How deep a point is in the bone, and the direction that leads out of it.
    fn inside(&self, point: Vec3) -> (f64, Vec3) {
        let [from, to] = self.ends;
        let (way, mut out) = (sub(to, from), sub(point, from));
        let along = dot(out, way) / dot(way, way).max(1e-12);
        shift(&mut out, way, -along.clamp(0.0, 1.0));
        (self.radius - dot(out, out).sqrt(), unit(out))
    }
}

/// The upper end is fixed to the bone. The lower end is a plate that only goes up and down. If both
/// ends are tied, no force can change their speeds.
fn hold(speeds: &mut [Vec3], tied: bool) {
    speeds[..SLICE].fill([0.0; 3]);
    let end = speeds.len() - SLICE;
    let lower = &mut speeds[end..];
    if tied {
        lower.fill([0.0; 3]);
        return;
    }
    let mean = lower.iter().map(|v| v[1]).sum::<f64>() / SLICE as f64;
    lower.fill([0.0, mean, 0.0]);
}

/// Finds the speeds for which `against` gives `push`, by the method of conjugate gradients. It
/// starts with the speeds that are there.
fn solve(
    speeds: &mut [Vec3],
    push: &[Vec3],
    diagonal: &[f64],
    tied: bool,
    against: impl Fn(&[Vec3], &mut [Vec3]),
) {
    let sum = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).map(|(a, b)| dot(*a, *b)).sum::<f64>();
    let ease = |rest: &[Vec3], out: &mut [Vec3]| {
        for ((out, rest), d) in out.iter_mut().zip(rest).zip(diagonal) {
            *out = rest.map(|x| x / d);
        }
    };
    let mut eased = push.to_vec();
    ease(push, &mut eased);
    let enough = 1e-6 * sum(push, &eased) + EXACT.powi(2) * diagonal.iter().sum::<f64>();

    let mut out = vec![[0.0; 3]; push.len()];
    against(speeds, &mut out);
    let mut rest: Vec<Vec3> = push.iter().zip(&out).map(|(p, o)| sub(*p, *o)).collect();
    hold(&mut rest, tied);
    ease(&rest, &mut eased);
    let mut way = eased.clone();
    let mut size = sum(&rest, &eased);
    for _ in 0..300 {
        if size <= enough {
            break;
        }
        against(&way, &mut out);
        hold(&mut out, tied);
        let far = size / sum(&way, &out);
        for i in 0..way.len() {
            shift(&mut speeds[i], way[i], far);
            shift(&mut rest[i], out[i], -far);
        }
        ease(&rest, &mut eased);
        let before = size;
        size = sum(&rest, &eased);
        for (way, eased) in way.iter_mut().zip(&eased) {
            let old = *way;
            *way = *eased;
            shift(way, old, size / before);
        }
    }
}
