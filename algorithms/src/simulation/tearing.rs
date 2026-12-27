//! Cloth that stretches for good, and tears.
//!
//! After each step of the [`Cloth`], every link compares its length with the length that it had when
//! the cloth was new. Beyond the yield point it takes over a part of the stretch and does not go back
//! (plasticity). Beyond the breaking point one of its two particles becomes two, and the triangles
//! around it are shared out, which opens a tear. The check costs one walk over the links. A split
//! costs one more, so a step in which much tears is slower than a quiet one.
//!
//! The split along a plane is from Müller, Heidelberger, Hennix, Ratcliff, "Position based dynamics",
//! 2006. The idea to store the permanent part of the stretch is from O'Brien, Bargteil, Hodgins,
//! "Graphical modeling and animation of ductile fracture", 2002.

use super::cloth::{Cloth, Link, NO_TRIANGLE, cross, distance, dot, sub};

/// How a thread behaves when it is pulled hard. A stretch of 0.1 means 10 % longer than when it was
/// new.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    /// Up to this stretch the thread goes back to its old length.
    pub yield_stretch: f32,
    /// How much stronger the thread gets while it yields. With 0 the force stays the same from the
    /// yield point on, and a larger number lets it grow.
    pub hardening: f32,
    /// At this stretch the thread breaks.
    pub break_stretch: f32,
    /// Up to this change of a bend link the fold opens again. See [`Material::fold`].
    pub yield_fold: f32,
}

impl Material {
    /// Springs back from everything, and breaks at a stretch of `break_stretch`.
    #[must_use]
    pub fn elastic(break_stretch: f32) -> Self {
        Self {
            yield_stretch: f32::INFINITY,
            hardening: 0.0,
            break_stretch,
            yield_fold: f32::INFINITY,
        }
    }

    /// The change of a bend link in a fold of `angle` in radians: 0 is flat, and π is folded shut.
    #[must_use]
    pub fn fold(angle: f32) -> f32 {
        1.0 - (0.5 * angle).cos()
    }

    /// The new rest length of a thread that is `length` long now. It was `new` long at the start,
    /// and `rest` is its rest length so far.
    ///
    /// The stretch is the sum of an elastic part, which makes the force, and a permanent part. When
    /// the elastic part is larger than the limit, the permanent part takes over what is too much. The
    /// result does not depend on the size of the time step.
    #[must_use]
    pub fn flow(&self, new: f32, rest: f32, length: f32) -> f32 {
        flow(new, rest, length, self.yield_stretch, self.hardening)
    }

    /// Whether a thread breaks that was `new` long at the start and is `length` long now.
    #[must_use]
    pub fn breaks(&self, new: f32, length: f32) -> bool {
        length > new * (1.0 + self.break_stretch)
    }
}

#[inline]
fn flow(new: f32, rest: f32, length: f32, limit: f32, hardening: f32) -> f32 {
    let permanent = rest / new - 1.0;
    let elastic = (length - rest) / new;
    let excess = elastic.abs() - (limit + hardening * permanent.abs());
    if excess <= 0.0 {
        return rest;
    }
    // While the permanent part grows, the limit grows too. This is the place where they meet.
    rest + new * (excess / (1.0 + hardening)).copysign(elastic)
}

/// On which side of a path a point is: positive is left. The second answer is whether the point is
/// beside the path, and not before its start or after its end.
fn beside(path: &[[f32; 2]], x: [f32; 2]) -> Option<(f32, bool)> {
    let mut best: Option<(f32, f32, bool)> = None;
    for (i, ends) in path.windows(2).enumerate() {
        let along = [ends[1][0] - ends[0][0], ends[1][1] - ends[0][1]];
        let d = [x[0] - ends[0][0], x[1] - ends[0][1]];
        let square = along[0] * along[0] + along[1] * along[1];
        if square == 0.0 {
            continue;
        }
        let place = (d[0] * along[0] + d[1] * along[1]) / square;
        let t = place.clamp(0.0, 1.0);
        let gap = [d[0] - t * along[0], d[1] - t * along[1]];
        let distance = (gap[0] * gap[0] + gap[1] * gap[1]).sqrt();
        let side = (along[0] * d[1] - along[1] * d[0]) / square.sqrt();
        let inside = (place >= 0.0 || i > 0) && (place <= 1.0 || i + 2 < path.len());
        // At a corner of the path, two lines are equally near. The one that sees the point from
        // further aside knows the right side.
        let is_better = best.is_none_or(|(least, aside, _)| {
            distance < 0.9999 * least || (distance < 1.0001 * least && side.abs() > aside.abs())
        });
        if is_better {
            best = Some((distance, side, inside));
        }
    }
    best.map(|(_, side, inside)| (side, inside))
}

/// One of the triangles around a particle that splits.
#[derive(Debug, Clone, Copy)]
struct Around {
    triangle: u32,
    /// Triangles of one group stay together.
    group: usize,
    /// On which side of the plane it is.
    above: bool,
    /// The particle that this triangle gets as its corner.
    particle: u32,
}

/// A piece of cloth that can yield and tear.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::cloth::Cloth;
/// use algorithms::simulation::tearing::{Material, TearingCloth};
///
/// // The corner of a sheet is pinned, and somebody pulls at the opposite one.
/// let mut paper = TearingCloth::new(Cloth::sheet(9, 9, 0.05, 0.1), Material::elastic(0.1));
/// paper.cloth.pin(0);
/// let mass = paper.cloth.mass();
/// for i in 0..60 {
///     let d = 0.2 + 0.01 * i as f32;
///     paper.cloth.grab(80, [d, 0.0, d]);
///     paper.step(1.0 / 60.0);
/// }
/// assert!(paper.torn_edges() > 0 && paper.pieces() > 1);
/// // Every new particle takes over a part of the mass.
/// assert!((paper.cloth.mass() - mass).abs() < 1e-6);
/// ```
#[derive(Debug, Clone)]
pub struct TearingCloth {
    /// The cloth. Its triangles and particles change when it tears.
    pub cloth: Cloth,
    /// When it yields and breaks.
    pub material: Material,
    /// The lengths of all links when the cloth was new.
    new_stretch: Vec<f32>,
    new_bend: Vec<f32>,
    /// The lengths of the stretch links after the step before.
    last_stretch: Vec<f32>,
    triangle_masses: Vec<f32>,
    torn: usize,
    // Memory for a split, kept from one step to the next.
    worst: Vec<f32>,
    breaking: Vec<(usize, f32)>,
    marked: Vec<bool>,
    around: Vec<Around>,
}

impl TearingCloth {
    /// Takes over a cloth that is new and flat, before its first step. Each edge may have at most
    /// two triangles.
    #[must_use]
    pub fn new(cloth: Cloth, material: Material) -> Self {
        // All corners of a new cloth have a third of the mass of their triangles.
        let mut areas = vec![0.0; cloth.rest.len()];
        let area = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| cloth.rest[i as usize]);
            let normal = cross(sub(b, a), sub(c, a));
            0.5 * dot(normal, normal).sqrt()
        };
        for t in &cloth.triangles {
            t.iter().for_each(|&i| areas[i as usize] += area(t) / 3.0);
        }
        let known = areas.iter().zip(&cloth.inverse_masses);
        let density = known
            .filter(|(area, w)| **area > 0.0 && **w > 0.0)
            .map(|(area, w)| 1.0 / (w * area))
            .next()
            .unwrap_or(0.0);
        Self {
            material,
            new_stretch: cloth.stretch.iter().map(|l| l.rest).collect(),
            new_bend: cloth.bend.iter().map(|l| l.rest).collect(),
            last_stretch: cloth.stretch.iter().map(|l| l.rest).collect(),
            triangle_masses: cloth.triangles.iter().map(|t| density * area(t)).collect(),
            torn: 0,
            worst: Vec::new(),
            breaking: Vec::new(),
            marked: vec![false; cloth.triangles.len()],
            around: Vec::new(),
            cloth,
        }
    }

    /// Moves the cloth by one step. Then the links yield, and the ones that are too long tear.
    pub fn step(&mut self, time: f32) {
        self.cloth.step(time);
        self.flow();
        self.tear();
    }

    fn flow(&mut self) {
        let Material {
            yield_stretch,
            hardening,
            yield_fold,
            ..
        } = self.material;
        let Cloth {
            positions,
            stretch,
            bend,
            thickness,
            ..
        } = &mut self.cloth;
        if yield_stretch.is_finite() {
            for (link, &new) in stretch.iter_mut().zip(&self.new_stretch) {
                let length = distance(positions, link.ends);
                link.rest = flow(new, link.rest, length, yield_stretch, hardening);
            }
        }
        if yield_stretch.is_infinite() && yield_fold.is_infinite() {
            return;
        }
        for (link, &new) in bend.iter_mut().zip(&self.new_bend) {
            let length = distance(positions, link.ends);
            // A flat piece of cloth can only get longer in its own plane, so there the rule for the
            // threads holds. If a fold could take over a length that does not fit to the threads,
            // both would push against each other forever, and the cloth would jump around.
            let is_fold = length <= new.max(link.rest);
            let limit = if is_fold { yield_fold } else { yield_stretch };
            link.rest = flow(new, link.rest, length, limit, hardening);
            if is_fold {
                // For the same reason, no fold closes further than the distance of two layers.
                link.rest = link.rest.max(new.min(*thickness));
            }
        }
    }

    /// Splits one end of the links that are too long, along a plane across the link.
    ///
    /// Only a link that was already too long after the step before breaks. When paper lands on the
    /// floor, single links are up to 20 % too long after one step and fit again after the next. With
    /// smaller steps this does not happen, so it is an error of the step and no force in the paper.
    fn tear(&mut self) {
        // The largest stretch at each particle, if anything there is too long.
        self.worst.clear();
        self.worst.resize(self.cloth.positions.len(), 0.0);
        self.breaking.clear();
        let links = self.cloth.stretch.iter().zip(&self.new_stretch);
        for (i, ((link, new), last)) in (0..).zip(links.zip(&mut self.last_stretch)) {
            let length = distance(&self.cloth.positions, link.ends);
            let lasting = length.min(std::mem::replace(last, length));
            if self.material.breaks(*new, lasting) {
                let stretch = lasting / new;
                self.breaking.push((i, stretch));
                for end in link.ends {
                    let worst = &mut self.worst[end as usize];
                    *worst = worst.max(stretch);
                }
            }
        }
        // Only the longest link at both of its ends breaks now. After that the cloth has to move
        // before anybody knows which one is next.
        let is_worst = |(i, stretch): &(usize, f32)| {
            let ends = self.cloth.stretch[*i].ends;
            ends.iter().all(|&end| self.worst[end as usize] <= *stretch)
        };
        self.breaking = self.breaking.iter().copied().filter(is_worst).collect();
        for k in 0..self.breaking.len() {
            let ends = self.cloth.stretch[self.breaking[k].0].ends;
            let [a, b] = ends.map(|p| self.cloth.positions[p as usize]);
            for v in ends.map(|p| p as usize) {
                let plane = Some((self.cloth.positions[v], sub(b, a)));
                if self.cloth.inverse_masses[v] > 0.0 && self.split(v, plane) {
                    break;
                }
            }
        }
    }

    /// Cuts the cloth along a path. The blade is long and points along `direction`, so it goes
    /// through all layers. Returns how many particles it has split.
    pub fn cut(&mut self, path: &[[f32; 3]], direction: [f32; 3]) -> usize {
        self.cloth.release();
        // Two axes square to the blade, so that everything is flat from here on.
        let least = (0..3).min_by(|&i, &j| direction[i].abs().total_cmp(&direction[j].abs()));
        let mut axis = [0.0; 3];
        axis[least.unwrap_or(0)] = 1.0;
        let right = cross(direction, axis);
        let up = cross(direction, right);
        let flat = |x: [f32; 3]| [dot(x, right), dot(x, up)];
        let path: Vec<[f32; 2]> = path.iter().map(|x| flat(*x)).collect();

        // Every triangle belongs to the side of the path where its middle is.
        let x = &self.cloth.positions;
        let is_above = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| flat(x[i as usize]));
            let middle = [0, 1].map(|k| (a[k] + b[k] + c[k]) / 3.0);
            beside(&path, middle).is_some_and(|(side, _)| side > 0.0)
        };
        let mut above: Vec<bool> = self.cloth.triangles.iter().map(is_above).collect();
        // A triangle without a neighbor on its side changes the side, or it would fall out as a
        // crumb.
        let mut has_friend = vec![false; above.len()];
        for sides in &self.cloth.stretch_sides {
            let [s, t] = sides.map(|t| t as usize);
            if sides[1] != NO_TRIANGLE && above[s] == above[t] {
                has_friend[s] = true;
                has_friend[t] = true;
            }
        }
        for (above, has_friend) in above.iter_mut().zip(has_friend) {
            *above ^= !has_friend;
        }

        // A particle that has triangles on both sides splits.
        let mut sides = vec![[false; 2]; x.len()];
        for (t, above) in self.cloth.triangles.iter().zip(&above) {
            for i in t.map(|i| i as usize) {
                sides[i][usize::from(*above)] = true;
            }
        }
        let is_hit = |v: &usize| {
            sides[*v] == [true; 2] && beside(&path, flat(x[*v])).is_some_and(|(_, inside)| inside)
        };
        let hits: Vec<usize> = (0..x.len()).filter(is_hit).collect();
        for &v in &hits {
            self.gather_triangles(v);
            for t in &mut self.around {
                t.above = above[t.triangle as usize];
            }
            self.take_apart(v);
        }
        hits.len()
    }

    /// Splits a particle, so that the triangles above and below a plane do not share it anymore.
    /// The plane is a point and a normal. Without one, only triangles that hang together at nothing
    /// but this particle come apart. Returns whether there was anything to split.
    pub fn split(&mut self, v: usize, plane: Option<([f32; 3], [f32; 3])>) -> bool {
        self.gather_triangles(v);
        if let Some((point, normal)) = plane {
            for t in &mut self.around {
                let corners = self.cloth.triangles[t.triangle as usize];
                let height = |i: u32| dot(sub(self.cloth.positions[i as usize], point), normal);
                t.above = corners.map(height).iter().sum::<f32>() > 0.0;
            }
        }
        self.take_apart(v)
    }

    fn gather_triangles(&mut self, v: usize) {
        self.around.clear();
        for (triangle, corners) in (0..).zip(&self.cloth.triangles) {
            if corners.contains(&(v as u32)) {
                self.around.push(Around {
                    triangle,
                    group: self.around.len(),
                    above: false,
                    particle: v as u32,
                });
            }
        }
    }

    /// Gives a particle of its own to each group of triangles around `v`.
    fn take_apart(&mut self, v: usize) -> bool {
        self.group_triangles();
        // The first triangle is always in group 0, which keeps the particle. The others get a new
        // one at the same place.
        if self.around.iter().all(|t| t.group == 0) {
            return false;
        }
        for group in 1..self.around.len() {
            if self.around.iter().any(|t| t.group == group) {
                let new = self.copy_particle(v);
                let same = self.around.iter_mut().filter(|t| t.group == group);
                same.for_each(|t| t.particle = new);
            }
        }
        let held_slot = self.cloth.held_slot(v);
        let is_free = self.cloth.inverse_masses[v] > 0.0 || held_slot.is_some();
        for t in &self.around {
            self.marked[t.triangle as usize] = true;
            let corners = &mut self.cloth.triangles[t.triangle as usize];
            let corner = corners.iter_mut().find(|i| **i as usize == v);
            *corner.expect("the triangle is one of those around v") = t.particle;
            // Every particle gets the mass of its own triangles.
            if is_free {
                let own = self.around.iter().filter(|o| o.particle == t.particle);
                let mass: f32 = own.map(|o| self.triangle_masses[o.triangle as usize]).sum();
                // The hand keeps `v`, and remembers its mass. The other parts are free.
                match held_slot {
                    Some(slot) if t.particle as usize == v => {
                        self.cloth.set_held_inverse_mass(slot, 3.0 / mass);
                    }
                    _ => self.cloth.inverse_masses[t.particle as usize] = 3.0 / mass,
                }
            }
        }

        let opened = self.share_stretch_links(v as u32);
        self.share_bend_links();
        for t in &self.around {
            self.marked[t.triangle as usize] = false;
        }
        // The list of near pairs does not know the new particles.
        self.cloth.listed_at.clear();
        // At the other end of a torn edge, the tear may have reached the border of the cloth. Then
        // two parts would hang together at a single point.
        for u in opened {
            self.split(u as usize, None);
        }
        true
    }

    /// Finds out which triangles stay together: those on the same side that share an edge at the
    /// particle.
    fn group_triangles(&mut self) {
        for i in 1..self.around.len() {
            for j in 0..i {
                let (s, t) = (self.around[i], self.around[j]);
                let [p, q] = [s, t].map(|t| self.cloth.triangles[t.triangle as usize]);
                let shares_edge = p.iter().filter(|corner| q.contains(corner)).count() == 2;
                if s.group != t.group && s.above == t.above && shares_edge {
                    let (old, new) = (s.group.max(t.group), s.group.min(t.group));
                    let same = self.around.iter_mut().filter(|t| t.group == old);
                    same.for_each(|t| t.group = new);
                }
            }
        }
    }

    fn copy_particle(&mut self, v: usize) -> u32 {
        let cloth = &mut self.cloth;
        cloth.positions.push(cloth.positions[v]);
        cloth.velocities.push(cloth.velocities[v]);
        cloth.inverse_masses.push(cloth.inverse_masses[v]);
        cloth.rest.push(cloth.rest[v]);
        cloth.before.push(cloth.before[v]);
        cloth.positions.len() as u32 - 1
    }

    /// Gives the links along the edges of `v` to the right particle. An edge between two groups
    /// becomes two edges. Returns the other ends of these.
    fn share_stretch_links(&mut self, v: u32) -> Vec<u32> {
        let mut opened = Vec::new();
        for i in 0..self.cloth.stretch.len() {
            let Link { ends, rest } = self.cloth.stretch[i];
            if !ends.contains(&v) {
                continue;
            }
            let other = if ends[0] == v { ends[1] } else { ends[0] };
            let sides = self.cloth.stretch_sides[i];
            let owner = |triangle: u32| {
                let found = self.around.iter().find(|t| t.triangle == triangle);
                found.map(|t| t.particle)
            };
            let Some(first) = owner(sides[0]) else {
                continue;
            };
            self.cloth.stretch[i].ends = [first, other];
            if let Some(second) = owner(sides[1]).filter(|p| *p != first) {
                self.cloth.stretch_sides[i] = [sides[0], NO_TRIANGLE];
                self.cloth.stretch.push(Link {
                    ends: [second, other],
                    rest,
                });
                self.cloth.stretch_sides.push([sides[1], NO_TRIANGLE]);
                self.new_stretch.push(self.new_stretch[i]);
                self.last_stretch.push(self.last_stretch[i]);
                self.torn += 1;
                opened.push(other);
            }
        }
        opened
    }

    /// Renews the links across the folds next to the marked triangles. A fold whose triangles came
    /// apart has no link anymore.
    fn share_bend_links(&mut self) {
        let mut i = 0;
        while i < self.cloth.bend.len() {
            let sides = self.cloth.bend_sides[i];
            if sides.iter().any(|&t| self.marked[t as usize]) {
                let [s, t] = sides.map(|t| self.cloth.triangles[t as usize]);
                let mut lonely = [None; 2];
                if s.iter().filter(|corner| t.contains(corner)).count() == 2 {
                    lonely = [(s, t), (t, s)]
                        .map(|(s, t)| s.into_iter().find(|corner| !t.contains(corner)));
                }
                let [Some(p), Some(q)] = lonely else {
                    self.cloth.bend.swap_remove(i);
                    self.cloth.bend_sides.swap_remove(i);
                    self.new_bend.swap_remove(i);
                    continue;
                };
                self.cloth.bend[i].ends = [p, q];
            }
            i += 1;
        }
    }

    /// How many edges came apart since the start.
    #[must_use]
    pub fn torn_edges(&self) -> usize {
        self.torn
    }

    /// Into how many pieces the cloth has come apart.
    #[must_use]
    pub fn pieces(&self) -> usize {
        // Each particle points to another one of its piece, and the last one points to itself.
        fn root(next: &mut [u32], mut i: u32) -> u32 {
            while next[i as usize] != i {
                next[i as usize] = next[next[i as usize] as usize];
                i = next[i as usize];
            }
            i
        }
        let mut next: Vec<u32> = (0..self.cloth.positions.len() as u32).collect();
        let mut count = next.len();
        for link in &self.cloth.stretch {
            let [a, b] = link.ends.map(|i| root(&mut next, i));
            count -= usize::from(a != b);
            next[a as usize] = b;
        }
        count
    }

    /// The permanent stretch around each particle, as the average of its links.
    pub fn permanent_stretch(&self, out: &mut Vec<f32>) {
        let count = self.cloth.positions.len();
        let mut links = vec![0.0_f32; count];
        out.clear();
        out.resize(count, 0.0);
        for (link, new) in self.cloth.stretch.iter().zip(&self.new_stretch) {
            for i in link.ends.map(|i| i as usize) {
                out[i] += (link.rest / new - 1.0).abs();
                links[i] += 1.0;
            }
        }
        out.iter_mut()
            .zip(links)
            .for_each(|(sum, n)| *sum /= n.max(1.0));
    }

    /// The energy of the motion in joules.
    #[must_use]
    pub fn kinetic_energy(&self) -> f32 {
        let particles = self.cloth.velocities.iter().zip(&self.cloth.inverse_masses);
        let moving = particles.filter(|(_, w)| **w > 0.0);
        moving.map(|(v, w)| 0.5 * dot(*v, *v) / w).sum()
    }

    /// Checks that the links belong to the triangles: each edge has one link, no triangles share a
    /// particle without sharing an edge around it, and no link is alone. Only tests need it.
    ///
    /// # Errors
    ///
    /// Says what is wrong.
    pub fn check(&self) -> Result<(), String> {
        let cloth = &self.cloth;
        for (link, sides) in cloth.stretch.iter().zip(&cloth.stretch_sides) {
            for &t in sides.iter().filter(|t| **t != NO_TRIANGLE) {
                let corners = cloth.triangles[t as usize];
                if !link.ends.iter().all(|i| corners.contains(i)) {
                    return Err(format!("the link {:?} left its triangle", link.ends));
                }
            }
        }
        let mut edges: Vec<[u32; 2]> = cloth
            .triangles
            .iter()
            .flat_map(|&[a, b, c]| [[a, b], [b, c], [c, a]])
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        edges.sort_unstable();
        edges.dedup();
        if edges.len() != cloth.stretch.len() {
            return Err(format!(
                "{} edges and {} links",
                edges.len(),
                cloth.stretch.len()
            ));
        }
        let mut copy = self.clone();
        for v in 0..cloth.positions.len() {
            if copy.split(v, None) {
                return Err(format!("two parts hang together at particle {v} only"));
            }
        }
        Ok(())
    }
}
