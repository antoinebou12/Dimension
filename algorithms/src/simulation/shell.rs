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
use super::joints::{add, cross, dot, length, scale, sub};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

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
    /// What presses from above.
    pub press: Option<Press>,
    /// Points of different folds keep this distance. With 0, folds go through each other.
    pub gap: f64,
    material: Material,
    masses: Vec<f64>,
    faces: Vec<Face>,
    hinges: Vec<Hinge>,
    forces: Vec<[f64; 3]>,
    longest_step: f64,
    start: Vec<[f64; 3]>,
    grid: HashGrid,
    pairs: Vec<[usize; 2]>,
    until_search: usize,
}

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
        let mut masses = vec![0.0; points.len()];
        let mut shortest = f64::INFINITY;
        let mut sides: HashMap<[usize; 2], [usize; 2]> = HashMap::new();
        let mut hinges = Vec::new();
        let mut faces = Vec::new();
        for &corners in &triangles {
            let [a, b, c] = corners.map(|i| points[i]);
            let (u, v) = (sub(b, a), sub(c, a));
            let twice = length(cross(u, v));
            assert!(twice > 0.0, "a triangle needs an area");
            // The edges in a flat system with its x axis along the first edge.
            let (wide, along) = (length(u), dot(u, v) / length(u));
            let high = twice / wide;
            let volume = 0.5 * twice * material.thickness;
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
                if let Some([first, other]) = sides.insert(side, [from, opposite]) {
                    let to = side[0] + side[1] - first;
                    hinges.push([first, to, other, opposite]);
                }
            }
        }
        let hinges = hinges.into_iter().map(|corners| {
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
            press: None,
            gap: 0.0,
            longest_step: 0.4 * shortest / material.sound(),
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
            self.forces.fill([0.0; 3]);
            self.stretch();
            self.bend();
            self.advance(step);
            if self.gap > 0.0 {
                self.keep_folds_apart(step);
            }
            self.touch_plates(step);
        }
        if let Some(press) = &mut self.press {
            press.force /= count;
        }
    }

    /// The largest small step that is still stable.
    #[must_use]
    pub fn longest_step(&self) -> f64 {
        self.longest_step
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
            let limit = material.yield_stress + material.hardening * face.flowed;
            if size > limit {
                // The metal flows until the stress is back at the limit. It gets shorter in one
                // direction for what it gets longer in the others.
                let [p, q] = stress;
                let flow = [(p - 0.5 * q) / size, (q - 0.5 * p) / size];
                let answer = material.stress(flow);
                let give = flow[0] * answer[0] + flow[1] * answer[1] + material.hardening;
                let amount = (size - limit) / give;
                face.flowed += amount;
                stress = [0, 1].map(|k| stress[k] - amount * answer[k]);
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

            // From the two directions back to the axes, and from there to the corners.
            let [xx, xy, yy] = matrix([stress[0] / squares[0], stress[1] / squares[1]]);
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
            for (i, way) in hinge.corners.into_iter().zip(ways) {
                self.forces[i] = sub(self.forces[i], scale(way, hinge.stiffness * elastic));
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
                    *v = [0.0; 3];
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
            let strain = 0.5 * self.material.thickness * hinge.flowed / edge;
            for i in [a, b] {
                flowed[i] += strain / 6.0;
            }
        }
        flowed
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

/// The stress in a bar that is as far from yielding as these two stresses in a sheet.
fn von_mises([a, b]: [f64; 2]) -> f64 {
    (a * a - a * b + b * b).sqrt()
}

/// The angle between two triangles that share an edge, 0 if they are flat, and how it changes with
/// each corner.
fn angle([a, b, c, d]: [[f64; 3]; 4]) -> (f64, [[f64; 3]; 4]) {
    let edge = sub(b, a);
    let long = length(edge);
    let first = cross(edge, sub(c, a));
    let second = cross(sub(d, a), edge);
    let turned = dot(cross(first, second), edge) / long;
    let now = turned.atan2(dot(first, second));
    let on_c = scale(first, -long / dot(first, first));
    let on_d = scale(second, -long / dot(second, second));
    // The two ends of the edge share what is left, so that nothing moves or turns by itself.
    let [s, t] = [c, d].map(|p| dot(sub(p, a), edge) / (long * long));
    let on_a = add(scale(on_c, s - 1.0), scale(on_d, t - 1.0));
    let on_b = add(scale(on_c, -s), scale(on_d, -t));
    (now, [on_a, on_b, on_c, on_d])
}
