//! Thin shells: sheets that resist bending, and metal that stays bent.
//!
//! The sheet is a net of triangles. Each triangle resists stretching, and each edge between two
//! triangles is a hinge that resists bending. Both know the shape in which they are at rest. In
//! metal, a force above the *yield stress* changes this rest shape: that is all that plastic
//! deformation is.
//!
//! The time steps are so small that sound can not cross a triangle in one of them. Programs for car
//! crashes work in the same way. A step takes a time that grows with the number of triangles.
//!
//! Simplified: a triangle and a hinge yield on their own, and the sheet does not get thinner. Folds
//! that touch keep a distance that depends on the size of the triangles.
//!
//! Grinspun, Hirani, Desbrun, Schröder, *Discrete Shells*, 2003, for the hinges. Simo, Hughes,
//! *Computational Inelasticity*, 1998, for the yielding.

use super::hash_grid::HashGrid;
use super::joints::{add, cross, dot, length, sub};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// s · a. Without `map`, which is not inlined for WebAssembly and takes much longer there.
#[inline]
fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// What a sheet is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    /// Young's modulus: the stress that would make a bar twice as long, in pascals.
    pub young: f64,
    /// How much a bar gets thinner when you stretch it, from 0 to below 0.5.
    pub poisson: f64,
    /// Kilograms in a cubic meter.
    pub density: f64,
    /// In meters.
    pub thickness: f64,
    /// The stress at which it stops to spring back, in pascals. Infinity for rubber.
    pub yield_stress: f64,
    /// How much the yield stress grows for each unit of plastic strain, in pascals.
    pub hardening: f64,
}

impl Material {
    /// A soft aluminium alloy.
    #[must_use]
    pub fn aluminium(thickness: f64) -> Self {
        Self {
            young: 70e9,
            poisson: 0.33,
            density: 2700.0,
            thickness,
            yield_stress: 150e6,
            hardening: 200e6,
        }
    }

    /// Silicone rubber, which always springs back.
    #[must_use]
    pub fn rubber(thickness: f64) -> Self {
        Self {
            young: 2e6,
            poisson: 0.45,
            density: 1100.0,
            thickness,
            yield_stress: f64::INFINITY,
            hardening: 0.0,
        }
    }

    /// How strongly the sheet resists bending. It grows with the third power of the thickness, but
    /// the resistance against stretching only with the first.
    #[must_use]
    pub fn bending_stiffness(&self) -> f64 {
        self.young * self.thickness.powi(3) / (12.0 * (1.0 - self.poisson * self.poisson))
    }

    /// The smallest radius to which a flat sheet can be bent without staying bent. A sheet that is
    /// twice as thin can be bent twice as far.
    #[must_use]
    pub fn tightest_bend(&self) -> f64 {
        self.bending_stiffness() / (0.25 * self.yield_stress * self.thickness.powi(2))
    }

    /// The speed of sound in the sheet.
    #[must_use]
    pub fn sound(&self) -> f64 {
        (self.young / (self.density * (1.0 - self.poisson * self.poisson))).sqrt()
    }

    /// The stresses along two directions at a right angle, for a stretch in both.
    fn stress(&self, [a, b]: [f64; 2]) -> [f64; 2] {
        let plane = self.young / (1.0 - self.poisson * self.poisson);
        [
            plane * (a + self.poisson * b),
            plane * (b + self.poisson * a),
        ]
    }

    /// The forces inside a triangle that is stretched by less than a percent and does not yield, or
    /// `None` for all others. It gets and returns the xx, xy and yy of a symmetric matrix: how the
    /// squares of lengths have changed, and the stress divided by them.
    ///
    /// This gives the same as the general way, but the logarithm is a series, so that nobody needs the
    /// main directions. In a metal sheet, almost all triangles are like this.
    #[inline]
    fn small_stretch(&self, [xx, xy, yy]: [f64; 3], limit: f64) -> Option<[f64; 3]> {
        let (p, q) = (xx - 1.0, yy - 1.0);
        if !(p.abs() < 0.02 && q.abs() < 0.02 && xy.abs() < 0.02) {
            return None;
        }
        // ln(1 + X) = X − X²/2 + X³/3 − X⁴/4, where X² = t·X − d for a matrix with 2 rows.
        let (t, d) = (p + q, p * q - xy * xy);
        let part = 1.0 - t / 2.0 + (t * t - d) / 3.0 - t * (t * t - 2.0 * d) / 4.0;
        let rest = d / 2.0 - t * d / 3.0 + d * (t * t - d) / 4.0;
        let strain = [part * p + rest, part * xy, part * q + rest].map(|x| 0.5 * x);
        let plane = self.young / (1.0 - self.poisson * self.poisson);
        let both = self.poisson * (strain[0] + strain[2]);
        let own = 1.0 - self.poisson;
        let a = plane * (own * strain[0] + both);
        let b = plane * (own * strain[2] + both);
        let c = plane * own * strain[1];
        if a * a + b * b - a * b + 3.0 * c * c > limit * limit {
            return None;
        }
        let size = 1.0 / (xx * yy - xy * xy);
        Some([
            size * (yy * a - xy * c),
            size * (yy * c - xy * b),
            size * (xx * b - xy * c),
        ])
    }
}

#[derive(Debug, Clone)]
struct Face {
    corners: [usize; 3],
    /// Turns the two edges of now into the stretch: the inverse of the edges at rest.
    rest: [[f64; 2]; 2],
    volume: f64,
    /// How much it has flowed so far.
    flowed: f64,
}

#[derive(Debug, Clone)]
struct Hinge {
    /// Both ends of the edge, and the corner on each side.
    corners: [usize; 4],
    rest: f64,
    stiffness: f64,
    /// The angle at which it stops to spring back.
    limit: f64,
    /// How much it has flowed so far, as an angle.
    flowed: f64,
    /// How thick the sheet is here.
    thickness: f64,
}

/// One ring of points around the vertical axis, for [`Shell::lathe`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    /// Distance from the axis. With 0, the ring is a single point that closes the shape.
    pub radius: f64,
    /// Height.
    pub height: f64,
    /// Number of points around the axis, at least 3 unless the radius is 0.
    pub count: usize,
    /// Thickness of the sheet from here to the next ring, in meters.
    pub thickness: f64,
}

impl Ring {
    fn points(&self) -> usize {
        if self.radius > 0.0 { self.count } else { 1 }
    }

    /// Where point `i` is on its way around, from 0 to 1. Every second ring is shifted by half a gap.
    fn turn(&self, number: usize, i: usize) -> f64 {
        (i as f64 + 0.5 * (number % 2) as f64) / self.points() as f64
    }
}

/// A flat press that moves down with a fixed speed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Press {
    /// Where it is.
    pub height: f64,
    /// How fast it goes down.
    pub speed: f64,
    /// The mean force on it during the last step.
    pub force: f64,
}

/// A sheet out of triangles.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::shell::{Material, Press, Shell};
///
/// // Press a tube of aluminium down from 6 cm to 5 cm, and take the press away.
/// let mut tube = Shell::tube(0.02, 0.06, [24, 12], Material::aluminium(0.001));
/// tube.floor = Some(0.0);
/// tube.press = Some(Press { height: 0.06, speed: 20.0, force: 0.0 });
/// tube.step(0.0005);
/// tube.press = None;
/// tube.step(0.0005);
/// // It does not spring back.
/// assert!(tube.top() < 0.053);
/// ```
#[derive(Debug, Clone)]
pub struct Shell {
    /// Where the points are.
    pub points: Vec<[f64; 3]>,
    /// How fast they move.
    pub velocities: Vec<[f64; 3]>,
    /// The corners of all triangles.
    pub triangles: Vec<[usize; 3]>,
    /// Points that are held. They move with a fixed velocity.
    pub held: Vec<Option<[f64; 3]>>,
    /// Acceleration of all points.
    pub gravity: [f64; 3],
    /// The part of the speed that is lost in a second.
    pub drag: f64,
    /// Height of the floor.
    pub floor: Option<f64>,
    /// Friction on the floor. With infinity, points stick to it.
    pub friction: f64,
    /// Pressure of the air outside of a closed shape in pascals, and at first also of the air that is
    /// locked in. It pushes back when the shape gets smaller. With 0, the shape has a hole. Needs
    /// triangles that all face out.
    pub air: f64,
    /// What presses from above.
    pub press: Option<Press>,
    /// Points of different folds keep this distance. With 0, folds go through each other.
    pub gap: f64,
    /// The bend, and the air inside, are only computed in every so many small steps, and then push so
    /// many times harder. In a thin sheet, a bend moves much slower than sound, so this changes almost
    /// nothing, but takes less time.
    pub skip: usize,
    material: Material,
    masses: Vec<f64>,
    faces: Vec<Face>,
    hinges: Vec<Hinge>,
    forces: Vec<[f64; 3]>,
    longest_step: f64,
    /// Small steps so far.
    count: usize,
    plastic_work: f64,
    /// The volume inside at the start.
    room: f64,
    start: Vec<[f64; 3]>,
    grid: HashGrid,
    pairs: Vec<[usize; 2]>,
    until_search: usize,
}

/// The ratio of the two heat capacities of air.
const HEATED: f64 = 1.4;

/// Small steps between two searches for points that are near each other.
const SEARCH: usize = 12;

impl Shell {
    /// A sheet through points, which is at rest in this shape.
    ///
    /// # Panics
    ///
    /// If a triangle has no area.
    #[must_use]
    pub fn new(points: Vec<[f64; 3]>, triangles: Vec<[usize; 3]>, material: Material) -> Self {
        let thickness = vec![material.thickness; triangles.len()];
        Self::with_thickness(points, triangles, &thickness, material)
    }

    /// Like [`Shell::new`], but each triangle has its own thickness instead of that of the material.
    ///
    /// # Panics
    ///
    /// If a triangle has no area, or if there are fewer numbers than triangles.
    #[must_use]
    pub fn with_thickness(
        points: Vec<[f64; 3]>,
        triangles: Vec<[usize; 3]>,
        thickness: &[f64],
        material: Material,
    ) -> Self {
        let mut masses = vec![0.0; points.len()];
        let mut shortest = f64::INFINITY;
        let mut sides: HashMap<[usize; 2], [usize; 3]> = HashMap::new();
        let mut hinges = Vec::new();
        let mut faces = Vec::new();
        for (number, &corners) in triangles.iter().enumerate() {
            let [a, b, c] = corners.map(|i| points[i]);
            let (u, v) = (sub(b, a), sub(c, a));
            let twice = length(cross(u, v));
            assert!(twice > 0.0, "a triangle needs an area");
            // The edges in a flat system with its x axis along the first edge.
            let (wide, along) = (length(u), dot(u, v) / length(u));
            let high = twice / wide;
            let volume = 0.5 * twice * thickness[number];
            faces.push(Face {
                corners,
                rest: [[1.0 / wide, 0.0], [-along / (wide * high), 1.0 / high]],
                volume,
                flowed: 0.0,
            });
            let longest = wide.max(length(v)).max(length(sub(c, b)));
            shortest = shortest.min(twice / longest);
            for k in 0..3 {
                masses[corners[k]] += material.density * volume / 3.0;
                let (from, to) = (corners[k], corners[(k + 1) % 3]);
                let side = [from.min(to), from.max(to)];
                let opposite = corners[(k + 2) % 3];
                if let Some([first, other, before]) = sides.insert(side, [from, opposite, number]) {
                    let to = side[0] + side[1] - first;
                    // Where a thick sheet meets a thin one, the thin one bends.
                    let thin = thickness[before].min(thickness[number]);
                    hinges.push(([first, to, other, opposite], thin));
                }
            }
        }
        let hinges = hinges.into_iter().map(|(corners, thickness)| {
            let material = Material {
                thickness,
                ..material
            };
            let [a, b, c, d] = corners.map(|i| points[i]);
            let edge = sub(b, a);
            let area = 0.5 * (length(cross(edge, sub(c, a))) + length(cross(edge, sub(d, a))));
            let stiffness = material.bending_stiffness() * dot(edge, edge) / area;
            // A sheet that yields through its whole thickness resists with this moment.
            let moment = 0.25 * material.yield_stress * material.thickness.powi(2) * length(edge);
            Hinge {
                corners,
                rest: angle([a, b, c, d]).0,
                stiffness,
                limit: moment / stiffness,
                flowed: 0.0,
                thickness,
            }
        });
        Self {
            velocities: vec![[0.0; 3]; points.len()],
            held: vec![None; points.len()],
            forces: vec![[0.0; 3]; points.len()],
            hinges: hinges.collect(),
            gravity: [0.0; 3],
            drag: 0.0,
            floor: None,
            friction: f64::INFINITY,
            air: 0.0,
            press: None,
            gap: 0.0,
            skip: 1,
            count: 0,
            longest_step: 0.4 * shortest / material.sound(),
            plastic_work: 0.0,
            room: volume(&points, &triangles),
            start: points.clone(),
            grid: HashGrid::default(),
            pairs: Vec::new(),
            until_search: 0,
            material,
            masses,
            faces,
            points,
            triangles,
        }
    }

    /// A tube that stands on the ground, with a number of points around it and of rows. Its folds
    /// feel each other.
    #[must_use]
    pub fn tube(radius: f64, height: f64, [around, rows]: [usize; 2], material: Material) -> Self {
        let mut points = Vec::new();
        for row in 0..=rows {
            for i in 0..around {
                // Every second row is turned by half a triangle, so that all are almost even.
                let turn = (i as f64 + 0.5 * (row % 2) as f64) / around as f64;
                let (sine, cosine) = (turn * TAU).sin_cos();
                let y = height * row as f64 / rows as f64;
                points.push([radius * cosine, y, radius * sine]);
            }
        }
        let mut triangles = Vec::new();
        for row in 0..rows {
            for i in 0..around {
                let next = (i + 1) % around;
                let [a, b] = [i, next].map(|k| row * around + k);
                let [c, d] = [a + around, b + around];
                if row % 2 == 0 {
                    triangles.extend([[a, c, b], [b, c, d]]);
                } else {
                    triangles.extend([[a, d, b], [a, c, d]]);
                }
            }
        }
        let mut shell = Self::new(points, triangles, material);
        shell.gap = 0.6 * height / rows as f64;
        shell
    }

    /// A shape that is round around the vertical axis, such as a can or a bottle: rings of points that
    /// follow each other, joined by triangles. If the rings go up, the outside of the triangles is
    /// away from the axis.
    ///
    /// # Panics
    ///
    /// If a triangle has no area, because two rings are at the same place.
    #[must_use]
    pub fn lathe(rings: &[Ring], material: Material) -> Self {
        let mut points = Vec::new();
        let mut firsts = Vec::new();
        for (number, ring) in rings.iter().enumerate() {
            firsts.push(points.len());
            for i in 0..ring.points() {
                let (sine, cosine) = (ring.turn(number, i) * TAU).sin_cos();
                points.push([ring.radius * cosine, ring.height, ring.radius * sine]);
            }
        }
        let (mut triangles, mut thickness) = (Vec::new(), Vec::new());
        for (number, pair) in rings.windows(2).enumerate() {
            let (low, high) = (pair[0], pair[1]);
            let on_low = |i: usize| firsts[number] + i % low.points();
            let on_high = |j: usize| firsts[number + 1] + j % high.points();
            // Walk around both rings at once, and always take the shorter of the two sides.
            let [most_low, most_high] =
                [low, high].map(|ring| if ring.points() == 1 { 0 } else { ring.points() });
            let [mut i, mut j] = [0, 0];
            while i < most_low || j < most_high {
                let way_low = (low.turn(number, i + 1) - high.turn(number + 1, j)).abs();
                let way_high = (high.turn(number + 1, j + 1) - low.turn(number, i)).abs();
                if j == most_high || (i < most_low && way_low <= way_high) {
                    triangles.push([on_low(i), on_high(j), on_low(i + 1)]);
                    i += 1;
                } else {
                    triangles.push([on_low(i), on_high(j), on_high(j + 1)]);
                    j += 1;
                }
                thickness.push(low.thickness);
            }
        }
        Self::with_thickness(points, triangles, &thickness, material)
    }

    /// A flat round sheet, or a dome if its `rise` in the middle is not 0. Ring `k` has 6 k points.
    #[must_use]
    pub fn dome(radius: f64, rise: f64, rings: usize, material: Material) -> Self {
        let mut points = vec![[0.0, rise, 0.0]];
        for ring in 1..=rings {
            for i in 0..6 * ring {
                let out = ring as f64 / rings as f64;
                let turn = TAU * i as f64 / (6 * ring) as f64;
                // A part of a ball, with an even way along the arc.
                let y = if rise == 0.0 {
                    0.0
                } else {
                    let ball = (radius * radius + rise * rise) / (2.0 * rise);
                    (ball * ball - (radius * out).powi(2)).sqrt() - (ball - rise)
                };
                points.push([radius * out * turn.cos(), y, radius * out * turn.sin()]);
            }
        }
        let first = |ring: usize| {
            if ring == 0 {
                0
            } else {
                1 + 3 * ring * (ring - 1)
            }
        };
        let mut triangles = Vec::new();
        for ring in 1..=rings {
            for i in 0..6 * ring {
                let outer = |k: usize| first(ring) + k % (6 * ring);
                let inner = |k: usize| first(ring - 1) + k % (6 * (ring - 1)).max(1);
                let (part, step) = (i / ring, i % ring);
                let below = part * (ring - 1) + step;
                triangles.push([outer(i), inner(below), outer(i + 1)]);
                if step + 1 < ring {
                    triangles.push([inner(below), inner(below + 1), outer(i + 1)]);
                }
            }
        }
        Self::new(points, triangles, material)
    }

    /// A flat strip from the origin along the x axis, with its width along the z axis.
    #[must_use]
    pub fn strip([long, wide]: [f64; 2], [columns, rows]: [usize; 2], material: Material) -> Self {
        let mut points = Vec::new();
        for i in 0..=columns {
            for j in 0..=rows {
                let x = long * i as f64 / columns as f64;
                points.push([x, 0.0, wide * (j as f64 / rows as f64 - 0.5)]);
            }
        }
        let mut triangles = Vec::new();
        for i in 0..columns {
            for j in 0..rows {
                let [a, b] = [i * (rows + 1) + j, i * (rows + 1) + j + 1];
                let [c, d] = [a + rows + 1, b + rows + 1];
                if (i + j) % 2 == 0 {
                    triangles.extend([[a, b, c], [b, d, c]]);
                } else {
                    triangles.extend([[a, b, d], [a, d, c]]);
                }
            }
        }
        Self::new(points, triangles, material)
    }

    /// Moves everything by one step, which has as many small steps as it needs.
    pub fn step(&mut self, time: f64) {
        let count = (time / self.longest_step).ceil().max(1.0);
        let step = time / count;
        if let Some(press) = &mut self.press {
            press.force = 0.0;
        }
        for _ in 0..count as usize {
            self.small_step(step, |_, _| {});
        }
        if let Some(press) = &mut self.press {
            press.force /= count;
        }
    }

    /// Moves everything by one small step, not longer than [`Shell::longest_step`]. `load` may add
    /// forces from outside: it gets the points and the forces on them.
    pub fn small_step(&mut self, step: f64, load: impl FnOnce(&[[f64; 3]], &mut [[f64; 3]])) {
        self.forces.fill([0.0; 3]);
        self.stretch();
        if self.count.is_multiple_of(self.skip) {
            self.bend();
            if self.air > 0.0 {
                self.blow();
            }
        }
        self.count += 1;
        load(&self.points, &mut self.forces);
        self.advance(step);
        if self.gap > 0.0 {
            self.keep_folds_apart(step);
        }
        self.touch_plates(step);
    }

    /// The largest small step that is still stable.
    #[must_use]
    pub fn longest_step(&self) -> f64 {
        self.longest_step
    }

    /// Makes the small steps longer by a factor. They are chosen with care: a free sheet is still stable
    /// with twice as long ones, but hits are less exact.
    pub fn lengthen_steps(&mut self, factor: f64) {
        self.longest_step *= factor;
    }

    /// Adds the forces of all triangles, and lets those above the yield stress flow.
    fn stretch(&mut self) {
        let material = self.material;
        for face in &mut self.faces {
            let [a, b, c] = face.corners.map(|i| self.points[i]);
            let (u, v) = (sub(b, a), sub(c, a));
            let [[r00, r01], [r10, r11]] = face.rest;
            // What has become of the two axes of the flat system.
            let mut x = add(scale(u, r00), scale(v, r01));
            let mut y = add(scale(u, r10), scale(v, r11));
            // In two directions at a right angle, the triangle is only stretched. `cosine` and `sine`
            // are those of twice the angle between the first direction and the x axis.
            let (xx, xy, yy) = (dot(x, x), dot(x, y), dot(y, y));
            let limit = material.yield_stress + material.hardening * face.flowed;
            let small = material.small_stretch([xx, xy, yy], limit);
            let [xx, xy, yy] = small.unwrap_or_else(|| {
                let middle = 0.5 * (xx + yy);
                let spread = (0.25 * (xx - yy).powi(2) + xy * xy).sqrt();
                let (cosine, sine) = if spread > 0.0 {
                    (0.5 * (xx - yy) / spread, xy / spread)
                } else {
                    (1.0, 0.0)
                };
                // The matrix with these two values along the two directions: its xx, xy and yy.
                let matrix = |[p, q]: [f64; 2]| {
                    let (middle, spread) = (0.5 * (p + q), 0.5 * (p - q));
                    [
                        middle + spread * cosine,
                        spread * sine,
                        middle - spread * cosine,
                    ]
                };
                let mut squares = [middle + spread, (middle - spread).max(1e-12)];
                let strain = squares.map(|square| 0.5 * square.ln());
                let mut stress = material.stress(strain);

                let size = von_mises(stress);
                if size > limit {
                    // The metal flows until the stress is back at the limit. It gets shorter in one
                    // direction for what it gets longer in the others.
                    let [p, q] = stress;
                    let flow = [(p - 0.5 * q) / size, (q - 0.5 * p) / size];
                    let answer = material.stress(flow);
                    let stored = strain[0] * stress[0] + strain[1] * stress[1];
                    let give = flow[0] * answer[0] + flow[1] * answer[1] + material.hardening;
                    let amount = (size - limit) / give;
                    face.flowed += amount;
                    stress = [0, 1].map(|k| stress[k] - amount * answer[k]);
                    // The energy that is no longer stored as stretch is the work of the flow.
                    let kept = (0..2).map(|k| (strain[k] - amount * flow[k]) * stress[k]);
                    self.plastic_work += 0.5 * face.volume * (stored - kept.sum::<f64>());
                    // The new rest shape: the same directions, but stretched by the flow.
                    let back = flow.map(|f| (-amount * f).exp());
                    squares = [0, 1].map(|k| squares[k] * back[k] * back[k]);
                    let [xx, xy, yy] = matrix(back);
                    face.rest = [
                        [r00 * xx + r10 * xy, r01 * xx + r11 * xy],
                        [r00 * xy + r10 * yy, r01 * xy + r11 * yy],
                    ];
                    let [[r00, r01], [r10, r11]] = face.rest;
                    x = add(scale(u, r00), scale(v, r01));
                    y = add(scale(u, r10), scale(v, r11));
                }

                // From the two directions back to the axes.
                matrix([stress[0] / squares[0], stress[1] / squares[1]])
            });
            // And from the axes to the corners.
            let along_x = add(scale(x, xx), scale(y, xy));
            let along_y = add(scale(x, xy), scale(y, yy));
            let [[r00, r01], [r10, r11]] = face.rest;
            let on_b = add(scale(along_x, r00), scale(along_y, r10));
            let on_c = add(scale(along_x, r01), scale(along_y, r11));
            let [a, b, c] = face.corners;
            self.forces[b] = sub(self.forces[b], scale(on_b, face.volume));
            self.forces[c] = sub(self.forces[c], scale(on_c, face.volume));
            self.forces[a] = add(self.forces[a], scale(add(on_b, on_c), face.volume));
        }
    }

    /// Adds the forces of all hinges, and lets those above the yield stress flow.
    fn bend(&mut self) {
        for hinge in &mut self.hinges {
            let (now, ways) = angle(hinge.corners.map(|i| self.points[i]));
            let mut turn = now - hinge.rest;
            // The short way around, for hinges that are folded almost flat.
            if turn.abs() > PI {
                turn -= 2.0 * PI * (turn / (2.0 * PI)).round();
            }
            let elastic = turn.clamp(-hinge.limit, hinge.limit);
            hinge.rest += turn - elastic;
            hinge.flowed += (turn - elastic).abs();
            self.plastic_work += 0.5 * hinge.stiffness * (turn * turn - elastic * elastic);
            let push = self.skip as f64 * hinge.stiffness * elastic;
            for (i, way) in hinge.corners.into_iter().zip(ways) {
                self.forces[i] = sub(self.forces[i], scale(way, push));
            }
        }
    }

    /// Adds the push of the air that is locked in. In such a short time no heat gets out, so the
    /// pressure grows with the power 1.4 of how much smaller the room is.
    fn blow(&mut self) {
        let more = (self.room / self.volume()).powf(HEATED) - 1.0;
        for corners in &self.triangles {
            let [a, b, c] = corners.map(|i| self.points[i]);
            let push = scale(
                cross(sub(b, a), sub(c, a)),
                self.skip as f64 * self.air * more / 6.0,
            );
            for &i in corners {
                self.forces[i] = add(self.forces[i], push);
            }
        }
    }

    fn advance(&mut self, step: f64) {
        let keep = (-self.drag * step).exp();
        for i in 0..self.points.len() {
            self.velocities[i] = if let Some(velocity) = self.held[i] {
                velocity
            } else {
                let faster = add(self.gravity, scale(self.forces[i], 1.0 / self.masses[i]));
                scale(add(self.velocities[i], scale(faster, step)), keep)
            };
            self.points[i] = add(self.points[i], scale(self.velocities[i], step));
        }
    }

    /// Points that were far from each other in the flat sheet keep their distance.
    fn keep_folds_apart(&mut self, step: f64) {
        if self.until_search == 0 {
            self.until_search = SEARCH;
            // Points may come closer until the next search.
            let reach = 1.5 * self.gap;
            let places: Vec<_> = self.points.iter().map(|p| p.map(|c| c as f32)).collect();
            self.grid.rebuild(&places, reach as f32);
            self.pairs.clear();
            let (pairs, start, gap) = (&mut self.pairs, &self.start, self.gap);
            self.grid.visit_pairs(&places, reach as f32, |a, b| {
                let [a, b] = [a as usize, b as usize];
                if length(sub(start[a], start[b])) > 3.0 * gap {
                    pairs.push([a, b]);
                }
            });
        }
        self.until_search -= 1;
        for &[a, b] in &self.pairs {
            let way = sub(self.points[b], self.points[a]);
            let distance = length(way);
            if distance >= self.gap || distance == 0.0 {
                continue;
            }
            // Only a part of the overlap goes away in each small step, or it would be a hit.
            let push = scale(way, 0.1 * (self.gap - distance) / distance);
            let part = self.masses[b] / (self.masses[a] + self.masses[b]);
            for (i, share) in [(a, -part), (b, 1.0 - part)] {
                self.points[i] = add(self.points[i], scale(push, share));
                self.velocities[i] = add(self.velocities[i], scale(push, share / step));
            }
        }
    }

    /// The floor and the press stop all points that reach them, and hold them by friction.
    fn touch_plates(&mut self, step: f64) {
        if let Some(press) = &mut self.press {
            press.height -= press.speed * step;
            for i in 0..self.points.len() {
                if self.points[i][1] > press.height {
                    self.points[i][1] = press.height;
                    let slower = self.velocities[i][1] + press.speed;
                    press.force += self.masses[i] * slower / step;
                    self.velocities[i] = [0.0, -press.speed, 0.0];
                }
            }
        }
        if let Some(floor) = self.floor {
            for (x, v) in self.points.iter_mut().zip(&mut self.velocities) {
                if x[1] < floor {
                    x[1] = floor;
                    let along = v[0].hypot(v[2]).max(1e-12);
                    let keep = (1.0 - self.friction * v[1].abs() / along).max(0.0);
                    *v = [keep * v[0], 0.0, keep * v[2]];
                }
            }
        }
    }

    /// The height of the highest point.
    #[must_use]
    pub fn top(&self) -> f64 {
        self.points
            .iter()
            .fold(f64::NEG_INFINITY, |top, p| top.max(p[1]))
    }

    /// The force that holds a point back, before gravity.
    #[must_use]
    pub fn force(&self, point: usize) -> [f64; 3] {
        self.forces[point]
    }

    /// For each point, how much the metal around it has flowed: the strain in the middle of the
    /// sheet, and what the bending adds at its surface.
    #[must_use]
    pub fn flowed(&self) -> Vec<f64> {
        let mut sums = vec![[0.0; 2]; self.points.len()];
        for face in &self.faces {
            for i in face.corners {
                sums[i][0] += face.flowed;
                sums[i][1] += 1.0;
            }
        }
        let mut flowed: Vec<_> = sums.iter().map(|[sum, n]| sum / n.max(1.0)).collect();
        for hinge in &self.hinges {
            let [a, b, ..] = hinge.corners;
            let edge = length(sub(self.start[b], self.start[a]));
            // An angle spreads over about one edge length.
            let strain = 0.5 * hinge.thickness * hinge.flowed / edge;
            for i in [a, b] {
                flowed[i] += strain / 6.0;
            }
        }
        flowed
    }

    /// The mass of each point.
    #[must_use]
    pub fn masses(&self) -> &[f64] {
        &self.masses
    }

    /// The room inside of a closed shape, in cubic meters.
    #[must_use]
    pub fn volume(&self) -> f64 {
        volume(&self.points, &self.triangles)
    }

    /// The energy that waits in the sheet as stretch and as bend, and in the air that is locked in. It
    /// comes back when the sheet is free.
    #[must_use]
    pub fn elastic_energy(&self) -> f64 {
        let faces = self.faces.iter().map(|face| {
            let [a, b, c] = face.corners.map(|i| self.points[i]);
            let (u, v) = (sub(b, a), sub(c, a));
            let [x, y] = face.rest.map(|[p, q]| add(scale(u, p), scale(v, q)));
            let middle = 0.5 * (dot(x, x) + dot(y, y));
            let spread = (0.25 * (dot(x, x) - dot(y, y)).powi(2) + dot(x, y).powi(2)).sqrt();
            let strain = [middle + spread, (middle - spread).max(1e-12)].map(|s| 0.5 * s.ln());
            let stress = self.material.stress(strain);
            0.5 * face.volume * (strain[0] * stress[0] + strain[1] * stress[1])
        });
        let hinges = self.hinges.iter().map(|hinge| {
            let turn = angle(hinge.corners.map(|i| self.points[i])).0 - hinge.rest;
            let turn = turn - 2.0 * PI * (turn / (2.0 * PI)).round();
            0.5 * hinge.stiffness * turn * turn
        });
        let mut energy = faces.sum::<f64>() + hinges.sum::<f64>();
        if self.air > 0.0 {
            // What the air inside took up, without what the air outside gave.
            let now = self.volume();
            let hotter = (self.room / now).powf(HEATED - 1.0) - 1.0;
            energy += self.air * (self.room * hotter / (HEATED - 1.0) - (self.room - now));
        }
        energy
    }

    /// The work that went into flowing metal so far, in joules. It never comes back: most of it is
    /// heat.
    #[must_use]
    pub fn plastic_work(&self) -> f64 {
        self.plastic_work
    }

    /// The sum of mass times velocity.
    #[must_use]
    pub fn momentum(&self) -> [f64; 3] {
        let each = self.velocities.iter().zip(&self.masses);
        each.map(|(v, m)| scale(*v, *m)).fold([0.0; 3], add)
    }

    /// The energy of all moving points.
    #[must_use]
    pub fn motion(&self) -> f64 {
        let each = self.velocities.iter().zip(&self.masses);
        each.map(|(v, m)| 0.5 * m * dot(*v, *v)).sum()
    }
}

/// A bar that is pulled and pushed along its length: the rule of the metal in a single number.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::shell::{Bar, Material};
///
/// let mut bar = Bar::new(Material::aluminium(0.001));
/// // A small pull goes away without a trace.
/// assert_eq!(bar.pull(0.001), 70e6);
/// assert_eq!(bar.pull(0.0), 0.0);
/// // A large one does not: back at the old length, the bar is pressed.
/// bar.pull(0.02);
/// assert!(bar.pull(0.0) < 0.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    /// What it is made of.
    pub material: Material,
    /// The strain at which it is at rest.
    pub rest: f64,
    /// How much it has flowed so far, in both directions.
    pub flowed: f64,
}

impl Bar {
    /// A bar that has never been pulled.
    #[must_use]
    pub fn new(material: Material) -> Self {
        Self {
            material,
            rest: 0.0,
            flowed: 0.0,
        }
    }

    /// The stress at which it starts to flow now.
    #[must_use]
    pub fn limit(&self) -> f64 {
        self.material.yield_stress + self.material.hardening * self.flowed
    }

    /// Brings the bar to a strain, and returns the stress there.
    pub fn pull(&mut self, strain: f64) -> f64 {
        let Material {
            young, hardening, ..
        } = self.material;
        let stress = young * (strain - self.rest);
        let too_much = stress.abs() - self.limit();
        if too_much > 0.0 {
            // While it flows, the stress falls and the limit rises, until they meet.
            let amount = too_much / (young + hardening);
            self.flowed += amount;
            self.rest += amount * stress.signum();
        }
        young * (strain - self.rest)
    }
}

/// The room inside of a closed net of triangles that face out.
fn volume(points: &[[f64; 3]], triangles: &[[usize; 3]]) -> f64 {
    let each = triangles.iter().map(|corners| {
        let [a, b, c] = corners.map(|i| points[i]);
        dot(a, cross(b, c))
    });
    each.sum::<f64>() / 6.0
}

/// The stress in a bar that is as far from yielding as these two stresses in a sheet.
fn von_mises([a, b]: [f64; 2]) -> f64 {
    (a * a - a * b + b * b).sqrt()
}

/// `f64::atan2`, but faster for the small angles that most hinges have.
#[inline]
fn atan2(sine: f64, cosine: f64) -> f64 {
    if sine.abs() < 0.25 * cosine {
        let r = sine / cosine;
        let q = r * r;
        let series = 1.0 / 7.0 - q * (1.0 / 9.0 - q * (1.0 / 11.0 - q / 13.0));
        r * (1.0 - q * (1.0 / 3.0 - q * (1.0 / 5.0 - q * series)))
    } else {
        sine.atan2(cosine)
    }
}

/// The angle between two triangles that share an edge, 0 if they are flat, and how it changes with
/// each corner.
#[inline]
fn angle([a, b, c, d]: [[f64; 3]; 4]) -> (f64, [[f64; 3]; 4]) {
    let (edge, to_c, to_d) = (sub(b, a), sub(c, a), sub(d, a));
    let first = cross(edge, to_c);
    let second = cross(to_d, edge);
    let (square, one, two) = (dot(edge, edge), dot(first, first), dot(second, second));
    let long = square.sqrt();
    let now = atan2(-long * dot(to_c, second), dot(first, second));
    // A single division for all three.
    let all = 1.0 / (square * one * two);
    let on_c = scale(first, -long * all * square * two);
    let on_d = scale(second, -long * all * square * one);
    // The two ends of the edge share what is left, so that nothing moves or turns by itself.
    let s = dot(to_c, edge) * all * one * two;
    let t = dot(to_d, edge) * all * one * two;
    let on_a = add(scale(on_c, s - 1.0), scale(on_d, t - 1.0));
    let on_b = [0, 1, 2].map(|k| -(on_a[k] + on_c[k] + on_d[k]));
    (now, [on_a, on_b, on_c, on_d])
}
