//! Hair: thousands of thin strands that grow on a body.
//!
//! Each strand is a chain of points that resists when it is bent. Four tricks make it fast enough for
//! a whole head:
//!
//! - All hairs have the same length and stiffness, so they share one matrix for the bending. It has
//!   five diagonals, and is split into two triangles only once.
//! - The tip is free, so a hair can not store any twist. Points are enough, without orientations.
//! - Hairs do not search for each other. They leave their speed in a grid, and take a bit of the
//!   average there with them.
//! - Only some hairs are simulated. The others are drawn between them, with curls around their way.
//!
//! Bergou et al., *Discrete Elastic Rods*, 2008. Kim, Chentanez, Müller, *Long Range Attachments*,
//! 2012. Petrovic, Henne, Anderson, *Volumetric Methods for Simulation and Rendering of Hair*, 2005.

use crate::body::{RigidBody, WorldShape};
use crate::math_util::{
    V3, add, any_perpendicular, cross, dot, len, mul_add, normalize_or, rotate, scale, sub,
};
use crate::pipeline::collide;
use collision::{Aabb, Sphere};
use std::f32::consts::{PI, TAU};

/// What kind of hair it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HairStyle {
    /// Length of a hair in m.
    pub length: f32,
    /// How far a hair stands out before its weight bends it down, in m. About 0.05 for human hair.
    pub reach: f32,
    /// Radius of its curls in m, and 0 for straight hair.
    pub curl: f32,
    /// How far a curl gets along the hair in one turn, in m.
    pub pitch: f32,
    /// How much drawn hairs gather around a simulated one toward their tip, from 0 to 1.
    pub lock: f32,
}

impl Default for HairStyle {
    fn default() -> Self {
        Self {
            length: 0.25,
            reach: 0.05,
            curl: 0.0,
            pitch: 0.05,
            lock: 0.0,
        }
    }
}

/// How the hairs keep their length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Corrects one piece after the other, so many times. Long hairs stretch like rubber.
    Rounds(u32),
    /// The same, and then a *tether* from the root: no point gets farther away than the hair is long.
    Tethered(u32),
    /// Solves all pieces of a hair at once.
    Exact,
}

/// How the hair moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HairConfig {
    /// Gravity in m/s².
    pub gravity: [f32; 3],
    /// Speed of the air in m/s.
    pub wind: [f32; 3],
    /// How fast the air slows a hair down, in 1/s.
    pub drag: f32,
    /// Small steps in each step.
    pub substeps: u32,
    /// How the hairs keep their length.
    pub hold: Hold,
    /// How much of the average speed around it a hair takes over in a step, from 0 to 1.
    pub grid_friction: f32,
    /// How strongly crowded hairs push each other away, in m/s.
    pub grid_push: f32,
    /// Size of a cell of the grid in m.
    pub cell: f32,
    /// Friction where a hair lies on a body.
    pub friction: f32,
}

impl Default for HairConfig {
    fn default() -> Self {
        Self {
            gravity: [0.0, -9.81, 0.0],
            wind: [0.0; 3],
            drag: 1.5,
            substeps: 8,
            hold: Hold::Exact,
            grid_friction: 0.1,
            grid_push: 0.0,
            cell: 0.02,
            friction: 0.4,
        }
    }
}

/// Surface near a point, which the point must not cross.
#[derive(Clone, Copy, Debug)]
struct Wall {
    at: V3,
    normal: V3,
    speed: V3,
}

/// Hair on one body.
///
/// # Examples
///
/// ```
/// use physics::{CollisionShape, Hair, HairStyle, RigidBody};
/// let mut head = RigidBody::kinematic([0.0, 1.5, 0.0], CollisionShape::Sphere { radius: 0.1 });
/// let roots = [[0.1, 0.0, 0.0], [0.0, 0.1, 0.0]];
/// let mut hair = Hair::new(&roots, &roots, 12, HairStyle::default(), &head);
/// for _ in 0..60 {
///     head.x[0] += 0.001;
///     hair.step(1.0 / 60.0, &head, &[&head]);
/// }
/// assert!(hair.longest_stretch() < 1.02);
/// ```
#[derive(Clone, Debug)]
pub struct Hair {
    /// How it moves.
    pub config: HairConfig,
    style: HairStyle,
    pieces: usize,
    /// Place of each root and direction in which it grows, relative to the body.
    roots: Vec<[V3; 2]>,
    /// Points of all strands, one after the other.
    x: Vec<V3>,
    v: Vec<V3>,
    old: Vec<V3>,
    walls: Vec<Option<Wall>>,
    grid: Grid,
}

impl Hair {
    /// Lets hair grow on `body`. The roots and the directions in which they grow are relative to it.
    ///
    /// # Panics
    ///
    /// If there are fewer than two pieces, or not one direction for each root.
    #[must_use]
    pub fn new(
        roots: &[[f32; 3]],
        directions: &[[f32; 3]],
        pieces: usize,
        style: HairStyle,
        body: &RigidBody,
    ) -> Self {
        assert!(pieces >= 2, "a hair needs two pieces");
        assert_eq!(roots.len(), directions.len());
        let rooted = |(&at, &way): (&V3, &V3)| [at, normalize_or(way, [0.0, 1.0, 0.0])];
        let count = roots.len() * (pieces + 1);
        let mut hair = Self {
            config: HairConfig::default(),
            style,
            pieces,
            roots: roots.iter().zip(directions).map(rooted).collect(),
            x: vec![[0.0; 3]; count],
            v: vec![[0.0; 3]; count],
            old: vec![[0.0; 3]; count],
            walls: vec![None; count],
            grid: Grid::default(),
        };
        hair.comb(body);
        hair
    }

    /// Changes the kind of hair. It pulls itself into the new shape.
    pub fn set_style(&mut self, style: HairStyle) {
        self.style = style;
    }

    /// Lets all hairs stand straight out from the body.
    pub fn comb(&mut self, body: &RigidBody) {
        let l = self.piece();
        for (root, [at, way]) in self.roots.iter().enumerate() {
            for k in 0..=self.pieces {
                let there = mul_add(*at, *way, k as f32 * l);
                self.x[root * (self.pieces + 1) + k] = add(body.x, rotate(&body.q, there));
            }
        }
        self.v.fill([0.0; 3]);
    }

    /// Number of simulated hairs.
    #[must_use]
    pub fn strands(&self) -> usize {
        self.roots.len()
    }

    /// Points of all simulated hairs, each from its root to its tip.
    #[must_use]
    pub fn points(&self) -> &[[f32; 3]] {
        &self.x
    }

    /// Points of each hair.
    #[must_use]
    pub fn points_per_strand(&self) -> usize {
        self.pieces + 1
    }

    fn piece(&self) -> f32 {
        self.style.length / self.pieces as f32
    }

    /// How far a point gets from its root, compared with the length of the hair between them.
    #[must_use]
    pub fn longest_stretch(&self) -> f32 {
        let l = self.piece();
        let hairs = self.x.chunks(self.pieces + 1);
        let far = |hair: &[V3]| {
            let points = hair.iter().enumerate().skip(1);
            points
                .map(|(i, p)| len(sub(*p, hair[0])) / (i as f32 * l))
                .fold(0.0, f32::max)
        };
        hairs.map(far).fold(0.0, f32::max)
    }

    /// Moves the hair on by `dt`. It grows on `body` and slides over the bodies `others`.
    ///
    /// Move the bodies first.
    pub fn step(&mut self, dt: f32, body: &RigidBody, others: &[&RigidBody]) {
        if dt <= 0.0 || self.roots.is_empty() {
            return;
        }
        self.find_walls(others, dt);
        let steps = self.config.substeps.max(1);
        let h = dt / steps as f32;
        let per = self.pieces + 1;
        let from: Vec<[V3; 2]> = self.x.chunks(per).map(|hair| [hair[0], hair[1]]).collect();
        let push = self.stiffness() * h * h;
        let springs = Band::new(self.pieces - 1, push);
        for k in 1..=steps {
            self.substep(h, k as f32 / steps as f32, &from, body, &springs, push);
        }
        self.share_speed();
    }

    /// Stiffness of the bending compared with the mass of a point, in 1/s².
    fn stiffness(&self) -> f32 {
        // From the length at which a hair bends under its own weight.
        9.81 * self.style.reach.powi(3) / self.piece().powi(4)
    }

    /// Finds the surface next to each point once, because it hardly changes within a step.
    fn find_walls(&mut self, others: &[&RigidBody], dt: f32) {
        let margin = 2.0 * self.piece();
        let near = others.iter().map(|b| {
            let shape = b.world_shape();
            let bounds = shape.aabb().map(|b| b.expand(margin));
            (shape, bounds, b)
        });
        let near: Vec<_> = near.collect();
        let per = self.pieces + 1;
        for (i, wall) in self.walls.iter_mut().enumerate() {
            *wall = None;
            // The first piece grows out of the skin.
            if i % per < 2 {
                continue;
            }
            let mut closest = f32::NEG_INFINITY;
            for (shape, bounds, body) in &near {
                // The body has moved already. Hair that lies on it comes along.
                let arm = mul_add(sub(self.x[i], body.x), body.v, dt);
                let speed = add(body.v, cross(body.omega, arm));
                let p = mul_add(self.x[i], speed, dt);
                if bounds.as_ref().is_some_and(|b| !holds(b, p)) {
                    continue;
                }
                let point = WorldShape::Sphere(Sphere::new(p, 0.0));
                let Some(hit) = collide(shape, &point, margin) else {
                    continue;
                };
                if hit.depth() > closest {
                    closest = hit.depth();
                    *wall = Some(Wall {
                        at: mul_add(p, hit.normal, closest),
                        normal: hit.normal,
                        speed,
                    });
                }
            }
        }
    }

    fn substep(
        &mut self,
        h: f32,
        part: f32,
        from: &[[V3; 2]],
        body: &RigidBody,
        springs: &Band,
        push: f32,
    ) {
        let c = self.config;
        let (per, l) = (self.pieces + 1, self.piece());
        let keep = (-c.drag * h).exp();
        // The bodies are already at the end of the step, so their walls still have this way to go.
        let left = h * c.substeps.max(1) as f32 * (part - 1.0);
        let mut goal = vec![[0.0; 3]; self.pieces - 1];
        let mut chain = vec![Link::default(); self.pieces];
        for (root, [at, way]) in self.roots.iter().enumerate() {
            let hair = root * per..(root + 1) * per;
            let x = &mut self.x[hair.clone()];
            let v = &mut self.v[hair.clone()];
            let old = &mut self.old[hair.clone()];
            let walls = &self.walls[hair];
            old.copy_from_slice(x);

            // The root and the first piece move with the body, evenly through the step.
            let end = add(body.x, rotate(&body.q, *at));
            let held = [end, mul_add(end, rotate(&body.q, *way), l)];
            for i in 0..2 {
                x[i] = mul_add(from[root][i], sub(held[i], from[root][i]), part);
            }
            for i in 2..per {
                let blown = mul_add(c.wind, sub(v[i], c.wind), keep);
                x[i] = mul_add(x[i], mul_add(blown, c.gravity, h), h);
            }

            // Bending: |p₀ − 2p₁ + p₂|² for each three points in a row, solved for all at once.
            goal.copy_from_slice(&x[2..]);
            let tip = goal.len() - 1;
            goal[tip] = scale(goal[tip], 0.5);
            // The two held points are known, so they go to the right side.
            goal[0] = mul_add(goal[0], sub(scale(x[1], 4.0), x[0]), push);
            if tip > 0 {
                goal[1] = mul_add(goal[1], x[1], -push);
            } else {
                goal[0] = mul_add(goal[0], x[1], -2.0 * push);
            }
            springs.solve(&mut goal);
            x[2..].copy_from_slice(&goal);

            match c.hold {
                Hold::Exact => (0..2).for_each(|_| keep_length(x, l, &mut chain)),
                Hold::Rounds(n) | Hold::Tethered(n) => {
                    (0..n).for_each(|_| correct_lengths(x, l));
                }
            }
            if matches!(c.hold, Hold::Tethered(_)) {
                for i in 2..per {
                    let way = sub(x[i], x[1]);
                    let (long, most) = (len(way), l * (i - 1) as f32);
                    if long > most {
                        x[i] = mul_add(x[1], way, most / long);
                    }
                }
            }
            for i in 2..per {
                let Some(wall) = walls[i] else { continue };
                let at = mul_add(wall.at, wall.speed, left);
                let deep = dot(sub(at, x[i]), wall.normal);
                if deep <= 0.0 {
                    continue;
                }
                x[i] = mul_add(x[i], wall.normal, deep);
                let slip = sub(sub(x[i], old[i]), scale(wall.speed, h));
                let slip = mul_add(slip, wall.normal, -dot(slip, wall.normal));
                let way = len(slip);
                if way > 1e-9 {
                    x[i] = mul_add(x[i], slip, -(c.friction * deep / way).min(1.0));
                }
            }
            for i in 0..per {
                v[i] = scale(sub(x[i], old[i]), 1.0 / h);
            }
        }
    }

    /// Hairs that are close to each other move alike, and crowded ones spread.
    fn share_speed(&mut self) {
        let c = self.config;
        if c.grid_friction <= 0.0 && c.grid_push <= 0.0 {
            return;
        }
        self.grid.fill(&self.x, &self.v, c.cell);
        let per = self.pieces + 1;
        let share = c.grid_friction.clamp(0.0, 1.0);
        for i in (0..self.x.len()).filter(|i| i % per > 1) {
            let (speed, crowd) = self.grid.at(self.x[i]);
            let v = add(self.v[i], scale(sub(speed, self.v[i]), share));
            self.v[i] = mul_add(v, crowd, -c.grid_push);
        }
    }

    /// Lines of the hairs that are drawn, all points of one after those of the other.
    ///
    /// Each hair follows the simulated ones around it, on a smooth curve with `finer` points for each
    /// piece, and is up to an eighth shorter than they are. Curls wind around this curve, so they have
    /// no weight and no springs of their own.
    #[must_use]
    pub fn follow(&self, followers: &Followers, body: &RigidBody, finer: usize) -> Vec<[f32; 3]> {
        let (per, finer) = (self.pieces + 1, finer.max(1));
        let HairStyle {
            curl, pitch, lock, ..
        } = self.style;
        let mut out = Vec::with_capacity(followers.0.len() * (self.pieces * finer + 1));
        let mut line = vec![[0.0; 3]; per];
        for (hair, (at, guides)) in followers.0.iter().enumerate() {
            let root = add(body.x, rotate(&body.q, *at));
            let leader = guides[0].0 as usize * per;
            for (k, p) in line.iter_mut().enumerate() {
                let own = guides.iter().fold(root, |sum, &(guide, weight)| {
                    let first = guide as usize * per;
                    mul_add(sum, sub(self.x[first + k], self.x[first]), weight)
                });
                let near = lock * k as f32 / self.pieces as f32;
                *p = mul_add(own, sub(self.x[leader + k], own), near);
            }
            let long = 1.0 - 0.125 * mix(hair as u32);
            let stride = long / finer as f32;
            // Hairs with the same leader curl together, else no curl could be seen.
            let start = TAU * (mix(guides[0].0) + 0.12 * mix(!(hair as u32)));
            let (mut sin, mut cos) = start.sin_cos();
            let (turn_sin, turn_cos) = (TAU * stride * self.piece() / pitch).sin_cos();
            // A direction across the hair, which slides along it without twisting.
            let mut side = rotate(&body.q, any_perpendicular(*at));
            for step in 0..=self.pieces * finer {
                let far = step as f32 * stride;
                let k = (far as usize).min(self.pieces - 1);
                let t = far - k as f32;
                let [a, d] = [k.saturating_sub(1), (k + 2).min(self.pieces)];
                let (p, way) = smooth([line[a], line[k], line[k + 1], line[d]], t);
                if curl <= 0.0 {
                    out.push(p);
                    continue;
                }
                side = normalize_or(mul_add(side, way, -dot(side, way)), side);
                let gone = far * self.piece();
                // Near the skin, the hair is still straight.
                let wide = curl * (gone / (2.0 * curl + 0.01)).min(1.0);
                let across = add(scale(side, cos), scale(cross(way, side), sin));
                out.push(mul_add(p, across, wide));
                (sin, cos) = (
                    sin * turn_cos + cos * turn_sin,
                    cos * turn_cos - sin * turn_sin,
                );
            }
        }
        out
    }
}

/// Hairs that are only drawn: where they grow, and which simulated ones they follow how much.
#[derive(Clone, Debug, PartialEq)]
pub struct Followers(Vec<(V3, [(u32, f32); 3])>);

impl Followers {
    /// Finds the three simulated hairs next to each root. The roots are relative to the body.
    #[must_use]
    pub fn new(hair: &Hair, roots: &[[f32; 3]]) -> Self {
        let find = |&root: &V3| {
            let mut best = [(0_u32, f32::INFINITY); 3];
            for (i, [at, _]) in hair.roots.iter().enumerate() {
                let d = len(sub(*at, root));
                if d < best[2].1 {
                    best[2] = (i as u32, d);
                    best.sort_by(|a, b| a.1.total_cmp(&b.1));
                }
            }
            let near = best.map(|(i, d)| (i, 1.0 / (d + 1e-4)));
            let sum: f32 = near.iter().map(|n| n.1).sum();
            (root, near.map(|(i, w)| (i, w / sum)))
        };
        Self(roots.iter().map(find).collect())
    }
}

/// A number from 0 to 1 that looks random.
fn mix(n: u32) -> f32 {
    let n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    let n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}

fn holds(b: &Aabb, p: V3) -> bool {
    (0..3).all(|k| b.min[k] <= p[k] && p[k] <= b.max[k])
}

/// Point and direction on a smooth curve from the second point to the third one.
fn smooth(p: [V3; 4], t: f32) -> (V3, V3) {
    let (t2, t3) = (t * t, t * t * t);
    let at = [
        0.5 * (2.0 * t2 - t - t3),
        0.5 * (3.0 * t3 - 5.0 * t2) + 1.0,
        0.5 * (4.0 * t2 + t - 3.0 * t3),
        0.5 * (t3 - t2),
    ];
    let along = [
        0.5 * (4.0 * t - 1.0 - 3.0 * t2),
        0.5 * (9.0 * t2 - 10.0 * t),
        0.5 * (8.0 * t + 1.0 - 9.0 * t2),
        0.5 * (3.0 * t2 - 2.0 * t),
    ];
    let sum = |w: [f32; 4]| {
        p.iter()
            .zip(w)
            .fold([0.0; 3], |s, (p, w)| mul_add(s, *p, w))
    };
    (sum(at), normalize_or(sum(along), [0.0, 1.0, 0.0]))
}

/// Corrects the length of one piece after the other. The first two points are held.
fn correct_lengths(x: &mut [V3], l: f32) {
    for i in 1..x.len() - 1 {
        let way = sub(x[i + 1], x[i]);
        let long = len(way).max(1e-9);
        let near = if i == 1 { 0.0 } else { 1.0 };
        let far = if i + 2 == x.len() { 2.0 } else { 1.0 };
        let off = (long - l) / long / (near + far);
        x[i] = mul_add(x[i], way, near * off);
        x[i + 1] = mul_add(x[i + 1], way, -far * off);
    }
}

/// One equation of [`keep_length`], after the sweep to the tip.
#[derive(Clone, Copy, Default)]
struct Link {
    way: V3,
    /// How much the next pull adds to this one.
    next: f32,
    pull: f32,
}

/// Gives all pieces the length `l` at once. The first two points are held.
///
/// Each pull also moves the two pieces next to it. That makes a chain of equations, which one sweep
/// to the tip and one back solve.
fn keep_length(x: &mut [V3], l: f32, chain: &mut [Link]) {
    let pieces = x.len() - 1;
    for i in 1..pieces {
        let way = sub(x[i + 1], x[i]);
        let long = len(way).max(1e-9);
        let way = scale(way, 1.0 / long);
        // Points are equally heavy, except for the tip, which has only half a piece.
        let near = if i == 1 { 0.0 } else { 1.0 };
        let far = if i + 1 == pieces { 2.0 } else { 1.0 };
        let last = if i == 1 {
            Link::default()
        } else {
            chain[i - 1]
        };
        let tie = -dot(last.way, way);
        let own = 1.0 / (near + far - tie * last.next);
        let ahead = if i + 1 < pieces {
            dot(way, normalize_or(sub(x[i + 2], x[i + 1]), way))
        } else {
            0.0
        };
        chain[i] = Link {
            way,
            next: -ahead * own,
            pull: (long - l - tie * last.pull) * own,
        };
    }
    let mut after = 0.0;
    for i in (1..pieces).rev() {
        let Link { way, next, pull } = chain[i];
        after = pull - next * after;
        let far = if i + 1 == pieces { 2.0 } else { 1.0 };
        x[i + 1] = mul_add(x[i + 1], way, -far * after);
        if i > 1 {
            x[i] = mul_add(x[i], way, after);
        }
    }
}

/// The matrix of the masses plus the bending of a hair, split into two triangles.
struct Band(Vec<[f32; 3]>);

impl Band {
    /// For `n` free points and the stiffness `s` of p₀ − 2p₁ + p₂.
    fn new(n: usize, s: f32) -> Self {
        let s = f64::from(s);
        let mut rows: Vec<[f64; 3]> = Vec::with_capacity(n);
        for i in 0..n {
            // Each point is the end of one bend, the middle of the next, and the start of a third.
            let [middle, start] = [i + 1 < n, i + 2 < n].map(|is| f64::from(u8::from(is)));
            let mass = 0.5 + 0.5 * middle;
            let mut own = mass + s * (1.0 + 4.0 * middle + start);
            let mut near = -2.0 * s * (middle + start);
            // Take off what the two rows before have explained already.
            if i >= 1 {
                let [d, a, b] = rows[i - 1];
                own -= d * a * a;
                near -= d * a * b;
            }
            if i >= 2 {
                let [d, _, b] = rows[i - 2];
                own -= d * b * b;
            }
            rows.push([own, near / own, s * start / own]);
        }
        Self(rows.iter().map(|r| r.map(|v| v as f32)).collect())
    }

    fn solve(&self, x: &mut [V3]) {
        let n = x.len();
        for i in 1..n {
            x[i] = mul_add(x[i], x[i - 1], -self.0[i - 1][1]);
            if i >= 2 {
                x[i] = mul_add(x[i], x[i - 2], -self.0[i - 2][2]);
            }
        }
        for i in (0..n).rev() {
            x[i] = scale(x[i], 1.0 / self.0[i][0]);
            if i + 1 < n {
                x[i] = mul_add(x[i], x[i + 1], -self.0[i][1]);
            }
            if i + 2 < n {
                x[i] = mul_add(x[i], x[i + 2], -self.0[i][2]);
            }
        }
    }
}

/// Average speed and crowding of the hair in a box of cells.
#[derive(Clone, Debug, Default)]
struct Grid {
    low: V3,
    cell: f32,
    size: [usize; 3],
    /// Speed times mass, and mass.
    nodes: Vec<[f32; 4]>,
}

impl Grid {
    /// Never more nodes than this, even if a hair flies away.
    const MOST: usize = 1 << 20;

    fn fill(&mut self, x: &[V3], v: &[V3], cell: f32) {
        let bound = |f: fn(f32, f32) -> f32, start: f32| {
            x.iter()
                .fold([start; 3], |b, p| std::array::from_fn(|k| f(b[k], p[k])))
        };
        let (low, high) = (
            bound(f32::min, f32::INFINITY),
            bound(f32::max, f32::NEG_INFINITY),
        );
        self.low = low;
        self.cell = cell.max(1e-4);
        loop {
            self.size = std::array::from_fn(|k| ((high[k] - low[k]) / self.cell) as usize + 2);
            if self.size.iter().product::<usize>() <= Self::MOST {
                break;
            }
            self.cell *= 2.0;
        }
        self.nodes.clear();
        self.nodes.resize(self.size.iter().product(), [0.0; 4]);
        for (x, v) in x.iter().zip(v) {
            let (first, part) = self.locate(*x);
            for (node, weight, _) in corners(first, part, self.size) {
                for (sum, value) in self.nodes[node].iter_mut().zip([v[0], v[1], v[2], 1.0]) {
                    *sum += weight * value;
                }
            }
        }
    }

    fn locate(&self, x: V3) -> ([usize; 3], V3) {
        let at: V3 = std::array::from_fn(|k| (x[k] - self.low[k]) / self.cell);
        let first: [usize; 3] = std::array::from_fn(|k| (at[k] as usize).min(self.size[k] - 2));
        (first, std::array::from_fn(|k| at[k] - first[k] as f32))
    }

    /// Average speed, and the direction in which it gets more crowded, from 0 to about 1.
    fn at(&self, x: V3) -> (V3, V3) {
        let (first, part) = self.locate(x);
        let (mut sum, mut slope) = ([0.0_f32; 4], [0.0_f32; 3]);
        for (node, weight, steep) in corners(first, part, self.size) {
            let n = self.nodes[node];
            for k in 0..4 {
                sum[k] += weight * n[k];
            }
            slope = mul_add(slope, steep, n[3]);
        }
        let mass = sum[3].max(1e-9);
        let speed = [sum[0], sum[1], sum[2]].map(|s| s / mass);
        (speed, scale(slope, 1.0 / mass))
    }
}

/// The eight nodes around a place: number, weight, and slope of the weight per cell.
fn corners(
    first: [usize; 3],
    part: V3,
    size: [usize; 3],
) -> impl Iterator<Item = (usize, f32, V3)> {
    (0..8).map(move |c| {
        let up = [c & 1, c >> 1 & 1, c >> 2];
        let w: V3 = std::array::from_fn(|k| if up[k] == 1 { part[k] } else { 1.0 - part[k] });
        let s: V3 = std::array::from_fn(|k| if up[k] == 1 { 1.0 } else { -1.0 });
        let node = first[0] + up[0] + size[0] * (first[1] + up[1] + size[1] * (first[2] + up[2]));
        let slope = [s[0] * w[1] * w[2], w[0] * s[1] * w[2], w[0] * w[1] * s[2]];
        (node, w[0] * w[1] * w[2], slope)
    })
}

/// Roots spread evenly over the part of a ball above `lowest`, from -1 (all) to 1 (only the top).
///
/// They lie on a spiral, so any number of them is spread well.
#[must_use]
pub fn scalp(count: usize, lowest: f32) -> Vec<[f32; 3]> {
    let golden = PI * (3.0 - 5.0_f32.sqrt());
    let place = |i: usize| {
        let y = 1.0 - (1.0 - lowest) * (i as f32 + 0.5) / count as f32;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let (sin, cos) = (golden * i as f32).sin_cos();
        [r * cos, y, r * sin]
    };
    (0..count).map(place).collect()
}
