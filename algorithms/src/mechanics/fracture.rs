//! How things break: pieces that are glued together, and bonds that snap.
//!
//! A body is [cut into pieces](pieces) before anything happens. Each side between two pieces is a bond:
//! a very short beam with the stiffness of the material, which can be pulled, sheared, bent and twisted
//! (Potyondy and Cundall, *A bonded-particle model for rock*, 2004). A crack needs energy for its new
//! surface, G for each square meter (Griffith, *The Phenomena of Rupture and Flow in Solids*, 1921). So a
//! bond breaks as soon as it holds more energy than its side costs. A metal bond flows before that, and
//! uses up much more. Steps are shorter than sound needs from piece to piece: a tenth of a microsecond.
//!
//! Simplified: cracks only run between the pieces, so with larger pieces a body is weaker, as if it had
//! a scratch with a sixth of their size. Air, and heat at the tip of the crack, are missing.

pub mod crash;
pub mod modes;
pub mod patterns;
pub mod pieces;
pub mod testing;

use super::rigid_body::{RigidBody, length, sub};
use crate::robots::pose::{Matrix, add, cross, dot, scaled};
use pieces::Piece;

/// Principal stresses for tension and shear at the same time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractureCriterion {
    /// Largest stress in any direction.
    pub sigma_1: f64,
    /// Smallest stress in any direction.
    pub sigma_2: f64,
    /// The stress of a pulled bar that is as near to yielding.
    pub von_mises: f64,
    /// Radius of Mohr's circle.
    pub mohr_radius: f64,
    /// Direction of the crack in degrees, at a right angle to `sigma_1`.
    pub crack_angle_deg: f64,
    /// Whether `von_mises` is above the limit.
    pub will_fracture: bool,
}

/// Mohr's circle for a pull `sigma` and a shear `tau`, with a `limit` for the stress of von Mises.
#[must_use]
pub fn fracture_criterion(sigma: f64, tau: f64, limit: f64) -> FractureCriterion {
    let middle = 0.5 * sigma;
    let radius = middle.hypot(tau);
    let direction = (0.5 * (2.0 * tau).atan2(sigma)).to_degrees();
    let von_mises = (sigma * sigma + 3.0 * tau * tau).sqrt();
    FractureCriterion {
        sigma_1: middle + radius,
        sigma_2: middle - radius,
        von_mises,
        mohr_radius: radius,
        crack_angle_deg: direction - 90.0_f64.copysign(direction),
        will_fracture: von_mises >= limit.max(1e-6),
    }
}

/// What a body is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stuff {
    /// Young's modulus in pascals.
    pub young: f64,
    /// Poisson's ratio.
    pub poisson: f64,
    /// In kg/m³.
    pub density: f64,
    /// G: the energy that one square meter of crack needs, in joules.
    pub toughness: f64,
    /// Above this stress the material flows, in pascals. Infinite for brittle ones.
    pub yield_stress: f64,
    /// How much longer a pulled bar gets by flowing before it breaks, as a share.
    pub elongation: f64,
}

impl Stuff {
    /// Window glass, with K = 0.75 MPa √m.
    #[must_use]
    pub fn glass() -> Self {
        Self {
            young: 70e9,
            poisson: 0.22,
            density: 2500.0,
            toughness: 8.0,
            yield_stress: f64::INFINITY,
            elongation: 0.0,
        }
    }

    /// Alumina, a hard ceramic, with K = 4 MPa √m.
    #[must_use]
    pub fn ceramic() -> Self {
        Self {
            young: 370e9,
            poisson: 0.22,
            density: 3900.0,
            toughness: 43.0,
            yield_stress: f64::INFINITY,
            elongation: 0.0,
        }
    }

    /// Aluminium 6061-T6, with K = 29 MPa √m.
    #[must_use]
    pub fn metal() -> Self {
        Self {
            young: 69e9,
            poisson: 0.33,
            density: 2700.0,
            toughness: 12_000.0,
            yield_stress: 276e6,
            elongation: 0.12,
        }
    }

    /// The energy in J/m² that breaks a bond of this length: that of the crack, and that of the metal which
    /// flows before.
    #[must_use]
    pub fn cost(&self, length: f64) -> f64 {
        let flows = self.elongation > 0.0;
        let flow = if flows {
            self.yield_stress * self.elongation * length
        } else {
            0.0
        };
        self.toughness + flow
    }

    /// The pull at which a bond of this length breaks if it does not flow before: √(2 E G / length).
    #[must_use]
    pub fn strength(&self, length: f64) -> f64 {
        (2.0 * self.young * self.toughness / length).sqrt()
    }
}

/// The side between two pieces. All its directions are seen from the first piece.
#[derive(Debug, Clone, PartialEq)]
pub struct Bond {
    /// The two pieces.
    pub ends: [usize; 2],
    /// Size of the side in square meters.
    pub area: f64,
    /// Whether it is broken.
    pub broken: bool,
    /// The energy in it, as a share of what breaks it.
    pub load: f64,
    arms: [[f64; 3]; 2],
    normal: [f64; 3],
    /// Against pull and against shear, in N/m.
    stiffness: [f64; 2],
    /// Against bend and twist, in N·m.
    bend: Matrix,
    /// How far it has flowed, as a way and as a turn.
    flowed: [[f64; 3]; 2],
    /// The work of flowing.
    worked: f64,
    /// The energy that breaks it.
    cost: f64,
    /// The two sides are too far apart to touch each other again.
    apart: bool,
}

fn times(m: &Matrix, v: [f64; 3]) -> [f64; 3] {
    m.map(|row| dot(row, v))
}

/// The rotation from one body to another one as axis times angle, seen from the first one.
fn turned(a: &RigidBody, b: &RigidBody) -> [f64; 3] {
    let ([w, x, y, z], [q, i, j, k]) = (a.orientation(), b.orientation());
    let sign = 2.0_f64.copysign(w * q + x * i + y * j + z * k);
    [
        sign * (w * i - x * q - y * k + z * j),
        sign * (w * j - y * q - z * i + x * k),
        sign * (w * k - z * q - x * j + y * i),
    ]
}

impl Bond {
    fn new(ends: [usize; 2], outline: &[[f64; 3]], bodies: &[RigidBody], stuff: &Stuff) -> Self {
        let first = outline[0];
        let triangles = || (1..outline.len() - 1).map(|i| [first, outline[i], outline[i + 1]]);
        let wide = triangles().fold([0.0; 3], |sum, [a, b, c]| {
            add(sum, scaled(cross(sub(b, a), sub(c, a)), 0.5))
        });
        let area = length(wide);
        let normal = scaled(wide, 1.0 / area);
        let part = |[a, b, c]: [[f64; 3]; 3]| 0.5 * dot(cross(sub(b, a), sub(c, a)), normal);
        let middle = triangles().fold([0.0; 3], |sum, t| {
            let third = scaled(add(add(t[0], t[1]), t[2]), part(t) / (3.0 * area));
            add(sum, third)
        });
        let ways = ends.map(|i| sub(middle, bodies[i].position));
        let long = dot(sub(ways[0], ways[1]), normal).abs();
        // The integral of (r × n) (r × n)ᵀ for bending, and that of r² for twisting.
        let mut bend = [[0.0; 3]; 3];
        let mut twist = 0.0;
        for t in triangles() {
            let [a, b, c] = t.map(|p| sub(p, middle));
            for r in [a, b, c, add(add(a, b), c)] {
                let lever = cross(r, normal);
                let share = part(t) / 12.0;
                twist += share * dot(lever, lever);
                for (row, x) in bend.iter_mut().zip(lever) {
                    *row = add(*row, scaled(lever, share * x));
                }
            }
        }
        let shear = 0.5 * stuff.young / (1.0 + stuff.poisson);
        for (row, x) in bend.iter_mut().zip(normal) {
            *row = scaled(*row, stuff.young / long);
            *row = add(*row, scaled(normal, shear / long * twist * x));
        }
        Self {
            ends,
            area,
            broken: false,
            load: 0.0,
            arms: ways,
            normal,
            stiffness: [stuff.young, shear].map(|e| e * area / long),
            bend,
            flowed: [[0.0; 3]; 2],
            worked: 0.0,
            cost: area * stuff.cost(long),
            apart: false,
        }
    }

    /// Pulls both pieces together for one step. Returns the energy of new surface if it breaks.
    fn act(&mut self, a: &mut RigidBody, b: &mut RigidBody, stuff: &Stuff, step: f64) -> f64 {
        let places = [a.to_world(self.arms[0]), b.to_world(self.arms[1])];
        let way = sub(a.back(sub(places[1], places[0])), self.flowed[0]);
        // The way is seen from the first piece, so the force acts at the point of the second one. Any
        // other place would add energy.
        let place = places[1];
        let open = dot(way, self.normal);
        let mut slide = sub(way, scaled(self.normal, open));
        let mut pull = self.stiffness[0] * open;
        let mut moment = [0.0; 3];
        let mut spent = 0.0;
        if self.broken {
            // The two sides still can not go through each other.
            self.apart = dot(slide, slide) > 0.25 * self.area || open * open > self.area;
            if open > 0.0 || self.apart {
                return 0.0;
            }
            slide = [0.0; 3];
        } else {
            let mut turn = sub(turned(a, b), self.flowed[1]);
            moment = times(&self.bend, turn);
            if stuff.yield_stress.is_finite() {
                pull = self.flow(open, &mut slide, &mut turn, stuff.yield_stress);
                moment = times(&self.bend, turn);
            }
            let stretch = pull.max(0.0).powi(2) / self.stiffness[0];
            let shear = self.stiffness[1] * dot(slide, slide);
            let held = 0.5 * (stretch + shear + dot(turn, moment)) + self.worked;
            self.load = held / self.cost;
            if self.load >= 1.0 {
                (self.broken, self.load) = (true, 0.0);
                return self.cost;
            }
            spent = 0.15;
        }
        let force = add(scaled(self.normal, pull), scaled(slide, self.stiffness[1]));
        // A little friction inside, which mostly stops the fastest vibrations.
        let speed = sub(b.velocity_at(place), a.velocity_at(place));
        let rub = scaled(speed, spent * step * self.stiffness[0]);
        let impulse = scaled(add(a.direction(force), rub), step);
        a.push(place, impulse);
        b.push(place, scaled(impulse, -1.0));
        let twist = scaled(a.direction(moment), step);
        a.twist(twist);
        b.twist(scaled(twist, -1.0));
        0.0
    }

    /// Lets the metal flow until the stress is at the limit, and returns the pull that is left.
    fn flow(&mut self, open: f64, slide: &mut [f64; 3], turn: &mut [f64; 3], limit: f64) -> f64 {
        let [hard, soft] = self.stiffness;
        let mut pull = hard * open;
        let size = (pull * pull + 3.0 * soft * soft * dot(*slide, *slide)).sqrt();
        if size > limit * self.area {
            let keep = limit * self.area / size;
            let stored = 0.5 * (pull * open + soft * dot(*slide, *slide));
            self.worked += (1.0 - keep * keep) * stored;
            let whole = add(scaled(self.normal, open), *slide);
            self.flowed[0] = add(self.flowed[0], scaled(whole, 1.0 - keep));
            pull *= keep;
            *slide = scaled(*slide, keep);
        }
        let moment = times(&self.bend, *turn);
        let (angle, size) = (length(*turn), length(moment));
        if angle > 0.0 {
            // For a bend, the stiffness is E I / length, and the height of the side is √(12 I / area).
            let height = (12.0 * size / angle / (hard / self.area) / self.area).sqrt();
            let most = 0.25 * limit * self.area * height;
            if size > most {
                let keep = most / size;
                self.worked += 0.5 * (1.0 - keep * keep) * dot(*turn, moment);
                self.flowed[1] = add(self.flowed[1], scaled(*turn, 1.0 - keep));
                *turn = scaled(*turn, keep);
            }
        }
        pull
    }

    fn energy(&self, bodies: &[RigidBody]) -> f64 {
        if self.broken {
            return 0.0;
        }
        let [a, b] = self.ends.map(|i| &bodies[i]);
        let way = sub(b.to_world(self.arms[1]), a.to_world(self.arms[0]));
        let way = sub(a.back(way), self.flowed[0]);
        let open = dot(way, self.normal);
        let turn = sub(turned(a, b), self.flowed[1]);
        let [hard, soft] = self.stiffness;
        0.5 * (hard * open * open
            + soft * (dot(way, way) - open * open)
            + dot(turn, times(&self.bend, turn)))
    }
}

/// How a piece is held from outside: a speed for each direction, or `None` where it is free.
pub type Grip = [Option<f64>; 3];

/// A body out of pieces.
#[derive(Debug, Clone)]
pub struct Solid {
    /// The shapes of the pieces. Their points are seen from the center of the piece.
    pub shapes: Vec<Piece>,
    /// Where the pieces are, and how they move.
    pub bodies: Vec<RigidBody>,
    /// What joins them.
    pub bonds: Vec<Bond>,
    /// What all of it is made of.
    pub stuff: Stuff,
    /// Pieces that are held.
    pub grips: Vec<Option<Grip>>,
    /// The force that each grip needs, in newtons.
    pub reactions: Vec<[f64; 3]>,
    /// The pieces and the bonds that take part in a step.
    awake: [Vec<usize>; 2],
    longest_step: f64,
    cracks: f64,
}

impl Solid {
    /// Glues pieces together at all sides that they share.
    #[must_use]
    pub fn new(mut shapes: Vec<Piece>, stuff: Stuff) -> Self {
        let bodies: Vec<_> = shapes.iter().map(|s| s.body(stuff.density)).collect();
        let mut bonds = Vec::new();
        for (i, shape) in shapes.iter().enumerate() {
            for side in &shape.sides {
                if let Some(other) = side.behind.filter(|&other| other > i) {
                    let outline = shape.outline(side);
                    bonds.push(Bond::new([i, other], &outline, &bodies, &stuff));
                }
            }
        }
        for (shape, body) in shapes.iter_mut().zip(&bodies) {
            for p in &mut shape.points {
                *p = body.to_local(*p);
            }
        }
        let mut stiffness = vec![0.0; bodies.len()];
        for bond in &bonds {
            for i in bond.ends {
                stiffness[i] += bond.stiffness[0] / bodies[i].mass();
            }
        }
        let fastest = stiffness.iter().fold(1.0, |a: f64, &b| a.max(b)).sqrt();
        Self {
            grips: vec![None; bodies.len()],
            reactions: vec![[0.0; 3]; bodies.len()],
            awake: [(0..bodies.len()).collect(), (0..bonds.len()).collect()],
            shapes,
            bodies,
            bonds,
            stuff,
            longest_step: 0.35 / fastest,
            cracks: 0.0,
        }
    }

    /// The longest step in seconds that is stable.
    #[must_use]
    pub fn longest_step(&self) -> f64 {
        self.longest_step
    }

    /// From now on, only these pieces move in a [`small_step`](Self::small_step).
    pub fn wake(&mut self, pieces: Vec<usize>) {
        let mut awake = vec![false; self.bodies.len()];
        for &i in &pieces {
            awake[i] = true;
        }
        let near = |b: &Bond| !b.apart && b.ends.iter().all(|&i| awake[i]);
        let bonds = (0..self.bonds.len()).filter(|&k| near(&self.bonds[k]));
        self.awake = [Vec::new(), bonds.collect()];
        self.awake[0] = pieces;
    }

    /// One step. `load` may push the bodies from outside before they move.
    pub fn small_step(&mut self, step: f64, load: impl FnOnce(&[Piece], &mut [RigidBody])) {
        for &k in &self.awake[1] {
            let bond = &mut self.bonds[k];
            if bond.apart {
                continue;
            }
            let [i, j] = bond.ends;
            let (low, high) = self.bodies.split_at_mut(j);
            self.cracks += bond.act(&mut low[i], &mut high[0], &self.stuff, step);
        }
        load(&self.shapes, &mut self.bodies);
        for &i in &self.awake[0] {
            let body = &mut self.bodies[i];
            if let Some(grip) = &self.grips[i] {
                let before = body.velocity;
                for (v, held) in body.velocity.iter_mut().zip(grip) {
                    *v = held.unwrap_or(*v);
                }
                self.reactions[i] = scaled(sub(body.velocity, before), body.mass() / step);
                if grip.iter().all(Option::is_some) {
                    body.spin = [0.0; 3];
                }
            }
            body.advance(step);
        }
    }

    /// The number of broken bonds.
    #[must_use]
    pub fn broken(&self) -> usize {
        self.bonds.iter().filter(|b| b.broken).count()
    }

    /// The energy that went into new surfaces and into metal that has flowed, in joules.
    #[must_use]
    pub fn crack_energy(&self) -> f64 {
        let flowing = self.bonds.iter().filter(|b| !b.broken).map(|b| b.worked);
        self.cracks + flowing.sum::<f64>()
    }

    /// The energy that waits in the bonds, in joules.
    #[must_use]
    pub fn elastic_energy(&self) -> f64 {
        self.bonds.iter().map(|b| b.energy(&self.bodies)).sum()
    }

    /// The energy of the motion of all pieces that nobody holds, in joules.
    #[must_use]
    pub fn motion(&self) -> f64 {
        let free = self.bodies.iter().zip(&self.grips);
        free.filter(|(_, grip)| grip.is_none())
            .map(|(b, _)| b.energy())
            .sum()
    }

    /// For each piece, the number of the part that it belongs to: pieces with a way over bonds that hold.
    #[must_use]
    pub fn parts(&self) -> Vec<usize> {
        let mut part: Vec<usize> = (0..self.bodies.len()).collect();
        fn root(part: &mut [usize], mut i: usize) -> usize {
            while part[i] != i {
                part[i] = part[part[i]];
                i = part[i];
            }
            i
        }
        for bond in self.bonds.iter().filter(|b| !b.broken) {
            let [a, b] = bond.ends.map(|i| root(&mut part, i));
            part[a.max(b)] = a.min(b);
        }
        let mut names = vec![usize::MAX; part.len()];
        let mut count = 0;
        (0..part.len())
            .map(|i| {
                let i = root(&mut part, i);
                if names[i] == usize::MAX {
                    names[i] = count;
                    count += 1;
                }
                names[i]
            })
            .collect()
    }
}
