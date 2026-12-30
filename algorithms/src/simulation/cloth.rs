//! Cloth that hangs, folds and lies on itself, with extended position based dynamics (XPBD).
//!
//! Cloth is a net of particles. A link along each edge of its triangles keeps the length, and a link
//! across each pair of triangles resists bending. A step moves all particles freely and then
//! corrects one link after the other. Many small steps with one correction give stiffer cloth than
//! one large step with many corrections, for the same work. Particles of the cloth that come too
//! close push each other apart, and a hash grid finds them. The cost of a step grows with the number
//! of particles only.

use super::hash_grid::HashGrid;

/// Keeps two particles at a distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    /// The numbers of the two particles.
    pub ends: [u32; 2],
    /// The distance that the link wants.
    pub rest: f32,
}

/// A ball that the cloth can not enter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ball {
    /// Where the middle is.
    pub center: [f32; 3],
    /// Distance from the middle to the surface.
    pub radius: f32,
}

/// Two particles that may touch soon.
#[derive(Debug, Clone, Copy)]
struct Pair {
    ends: [u32; 2],
    /// The smallest distance that is allowed.
    gap: f32,
}

/// A particle in the hand of the user.
#[derive(Debug, Clone, Copy)]
struct Held {
    index: usize,
    /// Where it is, seen from the first particle in the hand.
    offset: [f32; 3],
    inverse_mass: f32,
}

/// The triangles on both sides of an edge. A border has [`NO_TRIANGLE`] on one side.
pub(super) type Sides = [u32; 2];
pub(super) const NO_TRIANGLE: u32 = u32::MAX;

/// A piece of cloth. Lengths are in meters, and the time is in seconds.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::cloth::{Ball, Cloth};
///
/// // A cloth of 1 m × 1 m falls on a ball and hangs over it.
/// let mut cloth = Cloth::sheet(21, 21, 0.05, 0.2);
/// cloth.ball = Some(Ball { center: [0.0, -0.5, 0.0], radius: 0.3 });
/// for _ in 0..120 {
///     cloth.step(1.0 / 60.0);
/// }
/// let middle = cloth.positions[10 * 21 + 10];
/// assert!(middle[1] > -0.25 && cloth.positions[0][1] < -0.4);
/// ```
#[derive(Debug, Clone)]
pub struct Cloth {
    /// Where the particles are.
    pub positions: Vec<[f32; 3]>,
    /// How fast they move.
    pub velocities: Vec<[f32; 3]>,
    /// One divided by the mass, and 0 for a particle that is held in place.
    pub inverse_masses: Vec<f32>,
    /// Three particles for each triangle.
    pub triangles: Vec<[u32; 3]>,
    /// How many small steps one step has. More steps make the cloth stiffer.
    pub substeps: usize,
    /// How often each small step corrects all links. One is best, see the text at the top.
    pub iterations: usize,
    /// How much the edges give way, in meters per newton. 0 is as stiff as possible.
    pub stretch_compliance: f32,
    /// How much the folds give way. A larger number makes the cloth softer.
    pub bend_compliance: f32,
    /// Acceleration of all particles.
    pub gravity: [f32; 3],
    /// Velocity of the air.
    pub wind: [f32; 3],
    /// Force of the air on one square meter for each meter per second. 0 is a vacuum.
    pub air: f32,
    /// How well surfaces grip each other: 0 is ice, and 1 is rough.
    pub friction: f32,
    /// The distance that two layers of cloth keep.
    pub thickness: f32,
    /// Whether the cloth feels itself.
    pub self_collision: bool,
    /// A ball in the way.
    pub ball: Option<Ball>,
    /// Height of the floor.
    pub floor: Option<f32>,
    // The file `tearing.rs` changes the lists down to `listed_at` when the cloth tears.
    pub(super) stretch: Vec<Link>,
    pub(super) stretch_sides: Vec<Sides>,
    pub(super) bend: Vec<Link>,
    pub(super) bend_sides: Vec<Sides>,
    pub(super) rest: Vec<[f32; 3]>,
    pub(super) before: Vec<[f32; 3]>,
    held: Vec<Held>,
    hand: [f32; 3],
    // The list of pairs, and where the particles were when it was made.
    grid: HashGrid,
    pairs: Vec<Pair>,
    pub(super) listed_at: Vec<[f32; 3]>,
    tested: usize,
}

#[inline]
pub(super) fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(super) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `a` + `scale` × `b`.
#[inline]
pub(super) fn add_scaled(a: [f32; 3], b: [f32; 3], scale: f32) -> [f32; 3] {
    [
        a[0] + scale * b[0],
        a[1] + scale * b[1],
        a[2] + scale * b[2],
    ]
}

pub(super) fn distance(x: &[[f32; 3]], [a, b]: [u32; 2]) -> f32 {
    let d = sub(x[b as usize], x[a as usize]);
    dot(d, d).sqrt()
}

/// Sorts the links by color, so that two links of the same color never share a particle.
///
/// A processor starts several corrections at the same time, as long as none of them waits for the
/// result of the one before. So the order alone makes the loop faster. On many threads or on a
/// graphics card, all links of a color can run at once.
fn sort_by_color(links: Vec<(Link, Sides)>, particles: usize) -> (Vec<Link>, Vec<Sides>) {
    let mut used = vec![0_u64; particles];
    let mut colored: Vec<(u32, (Link, Sides))> = links
        .into_iter()
        .map(|(link, sides)| {
            let [a, b] = link.ends.map(|i| i as usize);
            // The first color that neither end has. A particle with 64 links shares the last one.
            let color = (used[a] | used[b]).trailing_ones().min(63);
            used[a] |= 1 << color;
            used[b] |= 1 << color;
            (color, (link, sides))
        })
        .collect();
    colored.sort_by_key(|(color, _)| *color);
    colored.into_iter().map(|(_, link)| link).unzip()
}

impl Cloth {
    /// Makes cloth from any mesh of triangles that is at rest in its current shape. `density` is
    /// the mass of one square meter in kilograms.
    #[must_use]
    pub fn from_mesh(positions: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>, density: f32) -> Self {
        let count = positions.len();
        let mut masses = vec![0.0; count];
        // Each edge of a triangle, with the triangle and its corner on the other side.
        let mut edges = Vec::with_capacity(3 * triangles.len());
        for (number, t) in (0..).zip(&triangles) {
            let [a, b, c] = t.map(|i| positions[i as usize]);
            let normal = cross(sub(b, a), sub(c, a));
            let area = 0.5 * dot(normal, normal).sqrt();
            for k in 0..3 {
                masses[t[k] as usize] += density * area / 3.0;
                let (from, to) = (t[k], t[(k + 1) % 3]);
                edges.push(([from.min(to), from.max(to)], number, t[(k + 2) % 3]));
            }
        }
        // After sorting, the triangles on both sides of an edge are next to each other.
        edges.sort_unstable();
        let link = |ends| Link {
            ends,
            rest: distance(&positions, ends),
        };
        let mut stretch = Vec::new();
        let mut bend = Vec::new();
        for same in edges.chunk_by(|a, b| a.0 == b.0) {
            let other = same.get(1).map_or(NO_TRIANGLE, |edge| edge.1);
            stretch.push((link(same[0].0), [same[0].1, other]));
            let folds = same.windows(2);
            bend.extend(folds.map(|two| (link([two[0].2, two[1].2]), [two[0].1, two[1].1])));
        }
        let weight = |m: f32| if m > 0.0 { 1.0 / m } else { 0.0 };
        let (stretch, stretch_sides) = sort_by_color(stretch, count);
        let (bend, bend_sides) = sort_by_color(bend, count);
        Self {
            velocities: vec![[0.0; 3]; count],
            inverse_masses: masses.into_iter().map(weight).collect(),
            triangles,
            substeps: 10,
            iterations: 1,
            stretch_compliance: 0.0,
            bend_compliance: 0.1,
            gravity: [0.0, -9.81, 0.0],
            wind: [0.0; 3],
            air: 0.2,
            friction: 0.4,
            thickness: 0.01,
            self_collision: false,
            ball: None,
            floor: None,
            stretch,
            stretch_sides,
            bend,
            bend_sides,
            before: positions.clone(),
            rest: positions.clone(),
            held: Vec::new(),
            hand: [0.0; 3],
            grid: HashGrid::default(),
            pairs: Vec::new(),
            listed_at: Vec::new(),
            tested: 0,
            positions,
        }
    }

    /// A flat rectangle in the XZ plane with its middle at the origin.
    ///
    /// Particle number `row * columns + column` belongs to a row along X. The thickness is a little
    /// less than `spacing`, so no particle fits through the gap between four others.
    #[must_use]
    pub fn sheet(columns: usize, rows: usize, spacing: f32, density: f32) -> Self {
        let middle = |count: usize| 0.5 * spacing * (count as f32 - 1.0);
        let place = |i: usize| {
            let (row, column) = (i / columns, i % columns);
            let x = spacing * column as f32 - middle(columns);
            [x, 0.0, spacing * row as f32 - middle(rows)]
        };
        let mut triangles = Vec::new();
        for row in 1..rows {
            for column in 1..columns {
                let d = (row * columns + column) as u32;
                let (a, b, c) = (d - columns as u32 - 1, d - columns as u32, d - 1);
                // The diagonals change sides, so that the cloth has no preferred direction.
                if (row + column) % 2 == 0 {
                    triangles.extend([[a, c, b], [b, c, d]]);
                } else {
                    triangles.extend([[a, c, d], [a, d, b]]);
                }
            }
        }
        let positions = (0..rows * columns).map(place).collect();
        let mut cloth = Self::from_mesh(positions, triangles, density);
        cloth.thickness = 0.8 * spacing;
        cloth
    }

    /// Holds a particle in place.
    pub fn pin(&mut self, index: usize) {
        self.inverse_masses[index] = 0.0;
        self.velocities[index] = [0.0; 3];
    }

    /// Takes a particle in the hand. It moves to `target` during the next step.
    pub fn grab(&mut self, index: usize, target: [f32; 3]) {
        self.grab_patch(index, 0.0, target);
    }

    /// Takes a particle in the hand together with all others that are nearer than `radius` now. They
    /// keep their places in the hand until [`Cloth::release`].
    pub fn grab_patch(&mut self, index: usize, radius: f32, target: [f32; 3]) {
        self.hand = target;
        if self.held.first().is_some_and(|held| held.index == index) {
            return;
        }
        self.release();
        let middle = self.positions[index];
        let near = |&i: &usize| {
            let offset = sub(self.positions[i], middle);
            i != index && dot(offset, offset) < radius * radius && self.inverse_masses[i] > 0.0
        };
        let others = (0..self.positions.len()).filter(near);
        self.held = std::iter::once(index)
            .chain(others)
            .map(|index| Held {
                index,
                offset: sub(self.positions[index], middle),
                inverse_mass: self.inverse_masses[index],
            })
            .collect();
        for held in &self.held {
            self.inverse_masses[held.index] = 0.0;
        }
    }

    /// Lets go of everything in the hand.
    pub fn release(&mut self) {
        for held in self.held.drain(..) {
            self.inverse_masses[held.index] = held.inverse_mass;
        }
    }

    /// The place in `held` of a particle that is in the hand and was not pinned before.
    pub(super) fn held_slot(&self, index: usize) -> Option<usize> {
        self.held
            .iter()
            .position(|held| held.index == index && held.inverse_mass > 0.0)
    }

    /// Changes the inverse mass that a particle in the hand gets back when the hand lets go.
    pub(super) fn set_held_inverse_mass(&mut self, slot: usize, inverse_mass: f32) {
        self.held[slot].inverse_mass = inverse_mass;
    }

    /// Moves the cloth by one step, which has many small steps inside.
    pub fn step(&mut self, time: f32) {
        self.step_with(time, |_, _| {});
    }

    /// The same step, with something else that touches the cloth once in each small step. It may move
    /// the particles, and gets the length of the small step.
    pub(super) fn step_with(&mut self, time: f32, mut touch: impl FnMut(&mut Self, f32)) {
        self.tested = 0;
        self.blow(time);
        for held in &self.held {
            let target = add_scaled(self.hand, held.offset, 1.0);
            let way = sub(target, self.positions[held.index]);
            self.velocities[held.index] = way.map(|d| d / time);
        }
        let step = time / self.substeps.max(1) as f32;
        for _ in 0..self.substeps.max(1) {
            self.move_freely(step);
            for _ in 0..self.iterations {
                let softness = |compliance| compliance / (step * step);
                let (x, w) = (&mut self.positions, &self.inverse_masses);
                correct_links(&self.stretch, x, w, softness(self.stretch_compliance));
                correct_links(&self.bend, x, w, softness(self.bend_compliance));
            }
            if self.self_collision {
                self.push_layers_apart();
            }
            self.push_out_of_obstacles();
            touch(self, step);
            self.update_velocities(step);
        }
        for held in &self.held {
            self.velocities[held.index] = [0.0; 3];
        }
    }

    /// Takes the velocities from the way since the start of the last small step.
    pub(super) fn update_velocities(&mut self, step: f32) {
        let moved = self.positions.iter().zip(&self.before);
        for (v, (x, old)) in self.velocities.iter_mut().zip(moved) {
            *v = sub(*x, *old).map(|d| d * (1.0 / step));
        }
    }

    /// Corrects the lengths of the threads once more, after something has moved the particles.
    pub(super) fn tighten(&mut self, step: f32) {
        let softness = self.stretch_compliance / (step * step);
        let (x, w) = (&mut self.positions, &self.inverse_masses);
        correct_links(&self.stretch, x, w, softness);
    }

    /// The push of the air on each triangle, which only acts straight on its surface.
    ///
    /// It changes slowly, so once per step is enough.
    fn blow(&mut self, time: f32) {
        if self.air == 0.0 {
            return;
        }
        for t in &self.triangles {
            let corners = t.map(|i| i as usize);
            let [a, b, c] = corners.map(|i| self.positions[i]);
            let normal = cross(sub(b, a), sub(c, a)); // twice as long as the area
            let size = dot(normal, normal).sqrt();
            if size == 0.0 {
                continue;
            }
            let motion = |k: usize| corners.iter().map(|&i| self.velocities[i][k]).sum::<f32>();
            let against = [0, 1, 2].map(|k| self.wind[k] - motion(k) / 3.0);
            let force = 0.5 * self.air * dot(against, normal) / size;
            for i in corners {
                let push = time * force * self.inverse_masses[i] / 3.0;
                self.velocities[i] = add_scaled(self.velocities[i], normal, push);
            }
        }
    }

    fn move_freely(&mut self, step: f32) {
        // Two layers that fly at each other move by at most one thickness in a small step. So they
        // always meet, and never jump through each other.
        let limit = if self.self_collision {
            0.5 * self.thickness / step
        } else {
            f32::INFINITY
        };
        self.before.clone_from(&self.positions);
        let particles = self.positions.iter_mut().zip(&mut self.velocities);
        for ((x, v), w) in particles.zip(&self.inverse_masses) {
            if *w > 0.0 {
                *v = add_scaled(*v, self.gravity, step);
            }
            let square = dot(*v, *v);
            if square > limit * limit {
                let slower = limit / square.sqrt();
                *v = v.map(|c| c * slower);
            }
            *x = add_scaled(*x, *v, step);
        }
    }

    /// Finds the pairs that could touch, and keeps this list for as long as possible.
    ///
    /// The list has all pairs up to twice the thickness. A new pair can only touch after one of its
    /// particles moved by half a thickness. The motion that all particles share does not count.
    fn update_pairs(&mut self) {
        let margin = self.thickness;
        if self.listed_at.len() == self.positions.len() {
            let mut shared = [0.0; 3];
            for (x, old) in self.positions.iter().zip(&self.listed_at) {
                shared = add_scaled(shared, sub(*x, *old), 1.0);
            }
            let shared = shared.map(|s| s / self.positions.len() as f32);
            let limit = 0.25 * margin * margin;
            let still = |(x, old): (&[f32; 3], &[f32; 3])| {
                let d = sub(sub(*x, *old), shared);
                dot(d, d) <= limit
            };
            if self.positions.iter().zip(&self.listed_at).all(still) {
                return;
            }
        }
        let Self {
            positions, rest, ..
        } = self;
        let reach = self.thickness + margin;
        self.listed_at.clone_from(positions);
        self.grid.rebuild(positions, reach);
        self.pairs.clear();
        self.tested += self.grid.visit_pairs(positions, reach, |a, b| {
            // Neighbors in the cloth may be as close as they are in the flat sheet. If they had to
            // keep a larger distance than their link allows, the cloth would shake.
            let gap = self.thickness.min(distance(rest, [a, b]));
            // Copies of one particle at a tear may even be at the same place.
            if gap > 0.0 {
                self.pairs.push(Pair { ends: [a, b], gap });
            }
        });
    }

    fn push_layers_apart(&mut self) {
        self.update_pairs();
        let (x, before) = (&mut self.positions, &self.before);
        for pair in &self.pairs {
            let [a, b] = pair.ends.map(|i| i as usize);
            let d = sub(x[b], x[a]);
            let square = dot(d, d);
            let weight = self.inverse_masses[a] + self.inverse_masses[b];
            if square >= pair.gap * pair.gap || square == 0.0 || weight == 0.0 {
                continue;
            }
            let (wa, wb) = (
                self.inverse_masses[a] / weight,
                self.inverse_masses[b] / weight,
            );
            let push = pair.gap / square.sqrt() - 1.0;
            x[a] = add_scaled(x[a], d, -wa * push);
            x[b] = add_scaled(x[b], d, wb * push);
            // Friction: both take over a part of the motion that they have in common.
            let slip = sub(sub(x[b], before[b]), sub(x[a], before[a]));
            x[a] = add_scaled(x[a], slip, self.friction * wa);
            x[b] = add_scaled(x[b], slip, -self.friction * wb);
        }
    }

    fn push_out_of_obstacles(&mut self) {
        let margin = 0.5 * self.thickness;
        let particles = self.positions.iter_mut().zip(&self.before);
        for ((x, before), w) in particles.zip(&self.inverse_masses) {
            if *w == 0.0 {
                continue;
            }
            if let Some(ball) = self.ball {
                let out = sub(*x, ball.center);
                let square = dot(out, out);
                let radius = ball.radius + margin;
                if square < radius * radius && square > 0.0 {
                    let distance = square.sqrt();
                    let normal = out.map(|c| c / distance);
                    *x = push_out(*x, *before, normal, radius - distance, self.friction);
                }
            }
            if let Some(floor) = self.floor {
                let depth = floor + margin - x[1];
                if depth > 0.0 {
                    *x = push_out(*x, *before, [0.0, 1.0, 0.0], depth, self.friction);
                }
            }
        }
    }

    /// The links along the edges, sorted by color.
    #[must_use]
    pub fn stretch_links(&self) -> &[Link] {
        &self.stretch
    }

    /// The links across the folds, sorted by color.
    #[must_use]
    pub fn bend_links(&self) -> &[Link] {
        &self.bend
    }

    /// How much longer the edges are than they should be on average, as a part of their length.
    #[must_use]
    pub fn average_stretch(&self) -> f32 {
        let longer = |l: &Link| (distance(&self.positions, l.ends) / l.rest - 1.0).max(0.0);
        self.stretch.iter().map(longer).sum::<f32>() / self.stretch.len().max(1) as f32
    }

    /// Length of the edge that is stretched the most, as a part of its length at rest.
    #[must_use]
    pub fn longest_stretch(&self) -> f32 {
        let part = |l: &Link| distance(&self.positions, l.ends) / l.rest;
        self.stretch.iter().map(part).fold(0.0, f32::max)
    }

    /// The mass of all particles that are not pinned, also of those in the hand.
    #[must_use]
    pub fn mass(&self) -> f32 {
        let held = self.held.iter().map(|held| held.inverse_mass);
        let all = self.inverse_masses.iter().copied().chain(held);
        all.filter(|w| *w > 0.0).map(|w| 1.0 / w).sum()
    }

    /// How many distances the last step measured to find the pairs of particles that may touch.
    #[must_use]
    pub fn tested_pairs(&self) -> usize {
        self.tested
    }

    /// How many pairs are on the list now.
    #[must_use]
    pub fn listed_pairs(&self) -> usize {
        self.pairs.len()
    }

    /// Counts the pairs that are nearer than half the thickness, which means that layers cut
    /// through each other. Neighbors in the flat sheet do not count.
    #[must_use]
    pub fn crossed_pairs(&self) -> usize {
        let reach = 0.5 * self.thickness;
        let mut grid = HashGrid::default();
        grid.rebuild(&self.positions, reach);
        let mut count = 0;
        grid.visit_pairs(&self.positions, reach, |a, b| {
            count += usize::from(distance(&self.rest, [a, b]) > self.thickness);
        });
        count
    }
}

/// Moves the ends of each link until it has its length, light particles more than heavy ones.
///
/// `softness` is the compliance divided by the square of the time step. Without it, the stiffness
/// would depend on the number of steps (Macklin, Müller, Chentanez, 2016).
fn correct_links(links: &[Link], x: &mut [[f32; 3]], inverse_masses: &[f32], softness: f32) {
    for link in links {
        let [a, b] = link.ends.map(|i| i as usize);
        let (wa, wb) = (inverse_masses[a], inverse_masses[b]);
        let d = sub(x[b], x[a]);
        let length = dot(d, d).sqrt();
        let weight = (wa + wb + softness) * length;
        if weight > 0.0 {
            let pull = (length - link.rest) / weight;
            x[a] = add_scaled(x[a], d, wa * pull);
            x[b] = add_scaled(x[b], d, -wb * pull);
        }
    }
}

/// Moves a point out of an obstacle by `depth`, and takes away its motion along the surface, but not
/// more than the pressure allows (Coulomb's law of friction).
fn push_out(x: [f32; 3], before: [f32; 3], normal: [f32; 3], depth: f32, grip: f32) -> [f32; 3] {
    let x = add_scaled(x, normal, depth);
    let moved = sub(x, before);
    let slide = add_scaled(moved, normal, -dot(moved, normal));
    let size = dot(slide, slide).sqrt();
    let stop = if size > grip * depth {
        grip * depth / size
    } else {
        1.0
    };
    add_scaled(x, slide, -stop)
}
