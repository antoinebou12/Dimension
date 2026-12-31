//! Small discs that make up water and soft bodies. They push the rigid bodies and get pushed back.
//!
//! They live in the substeps of the rigid solver: a grain that touches a body is moved out of it,
//! and the body gets the opposite impulse at once.

use super::body::Body;
use super::fluid::{Kernel, Water};
use super::math::{Bounds, Place, Rot, Vec2, turning, vec2};
use super::soft::{NewNode, SoftBody, SoftDef, solve_soft};
use super::solver::State;

/// Pairs are searched a bit farther than needed, because grains move during a step.
const SKIN: f32 = 0.25;

/// A grain near a part of a body.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Near {
    grain: u32,
    body: u32,
    part: u32,
    active: bool,
    normal: Vec2,
    /// Nearest point of the surface, from the center of mass.
    arm: Vec2,
    /// Distance to the surface without the parts that change during a substep.
    base: f32,
}

impl Near {
    /// Distance at the end of the substep, for the present speed of the body.
    #[inline]
    fn distance(&self, p: Vec2, state: &State, h: f32) -> f32 {
        let surface = state.velocity + turning(state.spin, self.arm);
        self.base + self.normal.dot(p - surface * h)
    }

    /// How easily a push along `d` moves the body.
    #[inline]
    fn mobility(&self, state: &State, d: Vec2) -> f32 {
        let along = self.arm.cross(d);
        state.inv_mass + state.inv_inertia * along * along
    }
}

/// Pulls some grains, for example to the mouse.
#[derive(Clone, Debug, Default, PartialEq)]
struct Pull {
    grains: Vec<(usize, Vec2)>,
    target: Vec2,
}

/// All grains of a world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grains {
    /// Centers.
    pub position: Vec<Vec2>,
    /// Speeds.
    pub velocity: Vec<Vec2>,
    /// Radii in meters.
    pub radius: Vec<f32>,
    /// 0 for water, or the number of the soft body plus 1.
    pub group: Vec<u32>,
    /// Density of the water at each grain, 1 at rest.
    pub density: Vec<f32>,
    /// Soft bodies.
    pub softs: Vec<SoftBody>,
    /// One over the mass, 0 for a grain that never moves.
    pub(super) inv_mass: Vec<f32>,
    before: Vec<Vec2>,
    push: Vec<Vec2>,
    pressure: Vec<f32>,
    kernel: Option<(Water, Kernel)>,
    pairs: Vec<[u32; 2]>,
    slopes: Vec<Vec2>,
    cells: Vec<(u64, u32)>,
    near: Vec<Near>,
    /// How many grains touch each body.
    crowd: Vec<u32>,
    pull: Option<Pull>,
}

impl Grains {
    /// Number of grains.
    pub fn len(&self) -> usize {
        self.position.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.position.is_empty()
    }

    fn add(&mut self, position: Vec2, velocity: Vec2, radius: f32, group: u32, inv_mass: f32) {
        self.position.push(position);
        self.before.push(position);
        self.velocity.push(velocity);
        self.radius.push(radius);
        self.group.push(group);
        self.inv_mass.push(inv_mass);
        self.density.push(0.0);
        self.push.push(Vec2::ZERO);
    }

    /// Mass of a grain, or `None` if it never moves.
    pub fn mass(&self, grain: usize) -> Option<f32> {
        (self.inv_mass[grain] > 0.0).then(|| 1.0 / self.inv_mass[grain])
    }

    pub(super) fn add_water(&mut self, area: Bounds, velocity: Vec2, water: &Water) -> usize {
        // Rows of a triangular grid with one grain per `spacing²`.
        let side = water.spacing * (2.0 / 3.0_f32.sqrt()).sqrt();
        let row = side * 0.75_f32.sqrt();
        let half = vec2(0.5 * side, 0.5 * row);
        let size = area.max - area.min;
        let (columns, rows) = ((size.x / side) as usize, (size.y / row) as usize);
        let mass = water.density * water.spacing * water.spacing;
        let before = self.len();
        for y in 0..rows {
            for x in 0..columns {
                let shift = if y % 2 == 0 { -0.25 } else { 0.25 } * side;
                let at = vec2(x as f32 * side + shift, y as f32 * row) + half;
                let slack = (size.x - columns as f32 * side) * 0.5;
                let place = area.min + at + vec2(slack, 0.0);
                self.add(place, velocity, 0.5 * water.spacing, 0, 1.0 / mass);
            }
        }
        self.len() - before
    }

    pub(super) fn add_soft(&mut self, def: &SoftDef, velocity: Vec2) -> usize {
        let body = SoftBody::new(def, self.len());
        let shares = body.shares();
        let all: f32 = shares.iter().sum();
        self.softs.push(body);
        let group = self.softs.len() as u32;
        for (&p, share) in def.points.iter().zip(shares) {
            self.add(
                p,
                velocity,
                def.radius,
                group,
                all / (def.mass * share).max(1e-9),
            );
        }
        for &i in &def.pinned {
            let grain = self.softs[group as usize - 1].nodes[i];
            self.inv_mass[grain] = 0.0;
        }
        group as usize - 1
    }

    /// Takes the grains of a soft body near a point, or the nearest one. `None` lets go.
    pub fn take(&mut self, near: Option<(usize, Vec2, f32)>) {
        self.pull = near.and_then(|(soft, at, radius)| {
            let nodes = &self.softs.get(soft)?.nodes;
            let far = |g: usize| (self.position[g] - at).length();
            let nearest = *nodes.iter().min_by(|&&i, &&j| far(i).total_cmp(&far(j)))?;
            let grains = nodes
                .iter()
                .copied()
                .filter(|&g| g == nearest || far(g) < radius)
                .map(|g| (g, self.position[g] - at))
                .collect();
            Some(Pull { grains, target: at })
        });
    }

    /// Moves what [`Grains::take`] holds.
    pub fn pull_to(&mut self, target: Vec2) {
        if let Some(pull) = &mut self.pull {
            pull.target = target;
        }
    }

    /// Puts the pieces of a cut soft body in its place. `new` are the nodes on the cut.
    pub(super) fn replace(
        &mut self,
        soft: usize,
        new: &[NewNode],
        pieces: Vec<SoftBody>,
    ) -> Vec<usize> {
        let old = self.softs[soft].nodes.clone();
        let mass: f32 = old.iter().filter_map(|&g| self.mass(g)).sum();
        for node in new {
            let [a, b] = node.ends.map(|i| old[i]);
            let position = self.position[a].lerp(self.position[b], node.share);
            let velocity = self.velocity[a].lerp(self.velocity[b], node.share);
            self.add(position, velocity, self.radius[a], 0, 1.0);
        }
        let shares: Vec<Vec<f32>> = pieces.iter().map(SoftBody::shares).collect();
        let free = pieces.iter().zip(&shares).flat_map(|(piece, shares)| {
            let moving = |&(&g, _): &(&usize, &f32)| self.inv_mass[g] > 0.0;
            piece
                .nodes
                .iter()
                .zip(shares)
                .filter(moving)
                .map(|(_, s)| *s)
        });
        let all: f32 = free.sum();
        let mut numbers = Vec::with_capacity(pieces.len());
        for (piece, shares) in pieces.into_iter().zip(shares) {
            let number = if numbers.is_empty() {
                soft
            } else {
                self.softs.len()
            };
            for (&g, share) in piece.nodes.iter().zip(shares) {
                self.group[g] = number as u32 + 1;
                if self.inv_mass[g] > 0.0 {
                    self.inv_mass[g] = all / (mass * share).max(1e-9);
                }
            }
            if number == soft {
                self.softs[soft] = piece;
            } else {
                self.softs.push(piece);
            }
            numbers.push(number);
        }
        self.pull = None;
        numbers
    }

    /// Lets neighbors in the water take over a part of each other's speed.
    pub(super) fn calm(&mut self, viscosity: f32) {
        let Some((_, kernel)) = &self.kernel else {
            return;
        };
        self.push.fill(Vec2::ZERO);
        for &[a, b] in &self.pairs {
            let (a, b) = (a as usize, b as usize);
            if self.group[a] == 0 && self.group[b] == 0 {
                let r = (self.position[b] - self.position[a]).length();
                let way = (self.velocity[b] - self.velocity[a]) * (kernel.at(r).0 * viscosity);
                self.push[a] += way;
                self.push[b] -= way;
            }
        }
        for (velocity, push) in self.velocity.iter_mut().zip(&self.push) {
            *velocity += *push;
        }
    }

    fn cell(size: f32, p: Vec2) -> (i64, i64) {
        let at = |v: f32| ((v / size).floor() as i64).clamp(-(1 << 30), 1 << 30);
        (at(p.x), at(p.y))
    }

    fn key((x, y): (i64, i64)) -> u64 {
        const HALF: i64 = 1 << 31;
        (((y + HALF) as u64) << 32) | (x + HALF) as u64
    }

    /// Finds pairs of grains, and grains near bodies, for the next step.
    pub(super) fn find(&mut self, bodies: &[Body], water: &Water, dt: f32) {
        if self
            .kernel
            .as_ref()
            .is_none_or(|(w, _)| w.spacing != water.spacing)
        {
            self.kernel = Some((*water, Kernel::new(water.spacing)));
        }
        let reach = self.kernel.as_ref().map_or(0.0, |(_, k)| k.reach);
        let has_water = self.group.contains(&0);
        let widest = self.radius.iter().copied().fold(0.0, f32::max);
        let far = if has_water {
            reach.max(2.0 * widest)
        } else {
            2.0 * widest
        };
        let skin = SKIN * far;
        let size = far + skin;

        self.cells.clear();
        self.cells.extend(
            self.position
                .iter()
                .enumerate()
                .map(|(i, &p)| (Self::key(Self::cell(size, p)), i as u32)),
        );
        self.cells.sort_unstable();

        self.pairs.clear();
        let cells = &self.cells;
        let (mut start, mut below) = (0, 0);
        while start < cells.len() {
            let key = cells[start].0;
            let end = start + cells[start..].iter().take_while(|c| c.0 == key).count();
            let right = end + cells[end..].iter().take_while(|c| c.0 == key + 1).count();
            let next_row = key + (1 << 32);
            while below < cells.len() && cells[below].0 < next_row - 1 {
                below += 1;
            }
            let last = below
                + cells[below..]
                    .iter()
                    .take_while(|c| c.0 <= next_row + 1)
                    .count();
            for i in start..end {
                let a = cells[i].1;
                let (pa, ga) = (self.position[a as usize], self.group[a as usize]);
                for &(_, b) in cells[i + 1..right].iter().chain(&cells[below..last]) {
                    let gb = self.group[b as usize];
                    let wanted = if ga == 0 && gb == 0 {
                        reach + skin
                    } else if ga == gb {
                        continue;
                    } else {
                        self.radius[a as usize] + self.radius[b as usize] + skin
                    };
                    let d = self.position[b as usize] - pa;
                    if d.dot(d) < wanted * wanted {
                        self.pairs.push([a, b]);
                    }
                }
            }
            start = end;
        }

        self.near.clear();
        self.crowd.clear();
        self.crowd.resize(bodies.len(), 0);
        let solid = |b: &&Body| b.present && b.collides;
        for (b, body) in bodies.iter().enumerate().filter(|(_, b)| solid(b)) {
            let place = body.center();
            let fast = (body.velocity.length() + body.spin.abs() * body.geometry.reach) * dt;
            let around = far.max(reach) + skin + fast;
            for (k, part) in body.geometry.parts.iter().enumerate() {
                let bounds = part.bounds(place).grow(around);
                let (low, high) = (Self::cell(size, bounds.min), Self::cell(size, bounds.max));
                // Skips rows without grains, so that a long wall costs nothing.
                let mut at = self.cells.partition_point(|c| c.0 < Self::key(low));
                while let Some(&(key, grain)) = self.cells.get(at) {
                    let row = (key >> 32) as i64 - (1 << 31);
                    let column = (key & 0xffff_ffff) as i64 - (1 << 31);
                    if row > high.1 {
                        break;
                    }
                    if column < low.0 || column > high.0 {
                        let next = if column < low.0 { row } else { row + 1 };
                        let key = Self::key((low.0, next));
                        at += self.cells[at..].partition_point(|c| c.0 < key);
                        continue;
                    }
                    at += 1;
                    let p = self.position[grain as usize];
                    if bounds.touches(Bounds { min: p, max: p }) {
                        self.near.push(Near {
                            grain,
                            body: b as u32,
                            part: k as u32,
                            active: false,
                            normal: Vec2::ZERO,
                            arm: Vec2::ZERO,
                            base: 0.0,
                        });
                        let touching = self.touch_distance(grain, reach);
                        if part
                            .nearest(place.undo(p))
                            .is_some_and(|(_, d)| d < touching)
                        {
                            self.crowd[b] += 1;
                        }
                    }
                }
            }
        }
    }

    fn touch_distance(&self, grain: u32, reach: f32) -> f32 {
        if self.group[grain as usize] == 0 {
            0.5 * reach
        } else {
            1.2 * self.radius[grain as usize]
        }
    }

    /// Whether grains lean on a body.
    pub(super) fn touches(&self, body: usize) -> bool {
        self.crowd.get(body).is_some_and(|&n| n > 0)
    }

    /// Moves everything by one substep. The bodies already have their speeds for it, but not yet
    /// their places.
    pub(super) fn substep(
        &mut self,
        bodies: &[Body],
        states: &mut [State],
        water: &Water,
        gravity: Vec2,
        h: f32,
    ) {
        let Some((_, kernel)) = self.kernel.take() else {
            return;
        };
        let fastest = 0.5 * water.spacing.max(0.02) / h;
        for i in 0..self.position.len() {
            self.before[i] = self.position[i];
            if self.inv_mass[i] > 0.0 {
                self.velocity[i] += gravity * h;
                self.position[i] += self.velocity[i] * h;
            } else {
                self.velocity[i] = Vec2::ZERO;
            }
        }
        if let Some(pull) = &self.pull {
            for &(g, offset) in &pull.grains {
                if self.inv_mass[g] > 0.0 {
                    let way = pull.target + offset - self.position[g];
                    self.position[g] += way * 0.08;
                }
            }
        }
        for soft in &self.softs {
            solve_soft(soft, &mut self.position, &self.before, &self.inv_mass, h);
        }

        self.look_at_bodies(bodies, states, h);
        for _ in 0..water.iterations.max(1) {
            self.solve_water(states, water, &kernel, h);
        }
        self.solve_pairs();
        self.solve_contacts(states, water, h);

        for i in 0..self.position.len() {
            let v = (self.position[i] - self.before[i]) * (1.0 / h);
            let speed = v.length();
            if speed > fastest {
                self.velocity[i] = v * (fastest / speed);
                self.position[i] = self.before[i] + self.velocity[i] * h;
            } else {
                self.velocity[i] = v;
            }
        }
        self.kernel = Some((*water, kernel));
    }

    /// Distances to the bodies where these will be at the end of the substep.
    fn look_at_bodies(&mut self, bodies: &[Body], states: &[State], h: f32) {
        let mut last = u32::MAX;
        let mut place = Place::default();
        for near in &mut self.near {
            if near.body != last {
                last = near.body;
                let (body, state) = (&bodies[last as usize], &states[last as usize]);
                place = Place {
                    position: state.start + state.moved + state.velocity * h,
                    rotation: Rot::new(body.angle + state.turn + state.spin * h),
                };
            }
            let part = &bodies[near.body as usize].geometry.parts[near.part as usize];
            let p = self.position[near.grain as usize];
            let found = part.nearest(place.undo(p));
            near.active = found.is_some();
            if let Some((normal, distance)) = found {
                near.normal = place.rotation.apply(normal);
                near.arm = p - near.normal * distance - place.position;
                near.base = 0.0;
                near.base = distance - near.distance(p, &states[near.body as usize], h);
            }
        }
    }

    fn solve_water(&mut self, states: &mut [State], water: &Water, kernel: &Kernel, h: f32) {
        self.push.fill(Vec2::ZERO);
        self.density.fill(0.0);
        let mut squares = std::mem::take(&mut self.pressure);
        squares.clear();
        squares.resize(self.position.len(), 0.0);
        // `push` first collects the slope of the density, then the way.
        self.slopes.clear();
        for &[a, b] in &self.pairs {
            let (a, b) = (a as usize, b as usize);
            if self.group[a] != 0 || self.group[b] != 0 {
                self.slopes.push(Vec2::ZERO);
                continue;
            }
            let d = self.position[a] - self.position[b];
            let r = d.length();
            let (value, slope) = kernel.at(r);
            let direction = if r > 1e-6 {
                d * (1.0 / r)
            } else {
                vec2(0.0, 1.0)
            };
            let slope = direction * slope;
            self.slopes.push(slope);
            self.density[a] += value;
            self.density[b] += value;
            self.push[a] += slope;
            self.push[b] -= slope;
            let square = slope.dot(slope);
            squares[a] += square;
            squares[b] += square;
        }
        for near in self.near.iter().filter(|n| n.active) {
            let g = near.grain as usize;
            if self.group[g] != 0 {
                continue;
            }
            let state = &states[near.body as usize];
            let (value, slope) = kernel.wall(near.distance(self.position[g], state, h));
            self.density[g] += value;
            self.push[g] += near.normal * slope;
            let crowd = self.crowd[near.body as usize].max(1) as f32;
            let mobility = crowd * near.mobility(state, near.normal) / self.inv_mass[g];
            squares[g] += slope * slope * mobility;
        }
        // Now `density` stays, and `squares` turns into the pressure.
        for i in 0..squares.len() {
            let error = self.density[i] - 1.0;
            let error = if error < 0.0 {
                0.1 * water.cohesion * error
            } else {
                error
            };
            let slope = self.push[i];
            squares[i] = -error / (squares[i] + slope.dot(slope) + kernel.softening);
            self.push[i] = Vec2::ZERO;
        }
        for (&[a, b], &slope) in self.pairs.iter().zip(&self.slopes) {
            let (a, b) = (a as usize, b as usize);
            let way = slope * (squares[a] + squares[b]);
            self.push[a] += way;
            self.push[b] -= way;
        }
        for near in self.near.iter().filter(|n| n.active) {
            let g = near.grain as usize;
            if self.group[g] != 0 {
                continue;
            }
            let state = &mut states[near.body as usize];
            let (_, slope) = kernel.wall(near.distance(self.position[g], state, h));
            let way = near.normal * (slope * squares[g]);
            self.push[g] += way;
            state.push(way * (-1.0 / (self.inv_mass[g] * h)), near.arm);
        }
        for i in 0..self.position.len() {
            if self.group[i] == 0 {
                self.position[i] += self.push[i];
            }
        }
        self.pressure = squares;
    }

    /// Keeps grains of different kinds apart.
    fn solve_pairs(&mut self) {
        for &[a, b] in &self.pairs {
            let (a, b) = (a as usize, b as usize);
            if self.group[a] == 0 && self.group[b] == 0 {
                continue;
            }
            let d = self.position[b] - self.position[a];
            let (r, wanted) = (d.length(), self.radius[a] + self.radius[b]);
            let (wa, wb) = (self.inv_mass[a], self.inv_mass[b]);
            if r >= wanted || r < 1e-9 || wa + wb == 0.0 {
                continue;
            }
            let way = d * ((wanted - r) / (r * (wa + wb)));
            self.position[a] -= way * wa;
            self.position[b] += way * wb;
        }
    }

    fn solve_contacts(&mut self, states: &mut [State], water: &Water, h: f32) {
        for near in self.near.iter().filter(|n| n.active) {
            let g = near.grain as usize;
            let w = self.inv_mass[g];
            let (radius, friction) = match self.group[g] {
                0 => (0.5 * self.radius[g], water.friction),
                soft => (self.radius[g], self.softs[soft as usize - 1].friction),
            };
            if w == 0.0 {
                continue;
            }
            let state = &mut states[near.body as usize];
            let p = self.position[g];
            let gap = near.distance(p, state, h) - radius;
            if gap >= 0.0 {
                continue;
            }
            let (n, t) = (near.normal, near.normal.right());
            let push = -gap / (w + near.mobility(state, n));
            let slip = p - self.before[g] - (state.velocity + turning(state.spin, near.arm)) * h;
            let most = friction * push;
            let hold = (-slip.dot(t) / (w + near.mobility(state, t))).clamp(-most, most);
            let impulse = n * push + t * hold;
            self.position[g] = p + impulse * w;
            state.push(impulse * (-1.0 / h), near.arm);
        }
    }
}
