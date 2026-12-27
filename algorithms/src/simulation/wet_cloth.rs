//! Water that falls on cloth, runs off, soaks in and drips.
//!
//! The water is a crowd of drops in 3D that keep their density, as in “Position Based Fluids”. The
//! triangles of the [`Cloth`] are solid for them: a drop and a triangle that come too close push each
//! other away, the light one further than the heavy one, so no momentum gets lost. Where there is
//! room, a drop goes into the fabric and makes it heavier. Inside, water flows to drier places and
//! downwards, and where the fabric is too full, a drop comes out below. A step costs a fixed time for
//! each pair of near drops and for each link of the cloth.
//!
//! The sources are Macklin, Müller, "Position based fluids", 2013, for the water; Macklin, Müller,
//! Chentanez, Kim, "Unified particle physics for real-time applications", 2014, for the contact
//! between water and cloth in one solver; and Huber, Pabst, Straßer, "Wet cloth simulation", 2011, and
//! Fei, Batty, Grinspun, Zheng, "A multi-scale model for simulating liquid-fabric interactions",
//! 2018, for the water in the fabric. This version is much simpler than the last two: the fabric has
//! no pores with a pressure and a drag of their own, wet cloth does not stick, and a drop goes in or
//! out as a whole.

use super::cloth::{Cloth, Link, NO_TRIANGLE, add_scaled, cross, dot, sub};
use super::hash_grid::HashGrid;
use super::kernels::{Kernel, Shape};

/// Two drops that are near.
#[derive(Debug, Clone, Copy)]
struct Pair {
    ends: [u32; 2],
    /// How much one adds to the density of the other. The rest density is 1.
    weight: f32,
    /// How this weight changes when the first drop moves.
    gradient: [f32; 3],
}

/// What pulls at the cloth.
#[derive(Debug, Clone, Copy)]
struct Hand {
    index: usize,
    radius: f32,
    place: [f32; 3],
    target: [f32; 3],
}

/// The point of the cloth that is nearest to a drop.
#[derive(Debug, Clone, Copy)]
struct Nearest {
    /// The corners of the triangle.
    corners: [usize; 3],
    /// How much each of them counts. Together they are 1.
    shares: [f32; 3],
    /// The way from the cloth to the drop.
    gap: [f32; 3],
    normal: [f32; 3],
}

/// A drop that touches a triangle of the cloth.
#[derive(Debug, Clone, Copy)]
struct Contact {
    drop: u32,
    corners: [u32; 3],
    shares: [f32; 3],
    /// The direction in which the drop leaves the cloth.
    out: [f32; 3],
    /// The speed of the drop along the cloth.
    along: [f32; 3],
}

/// From how many particles of the cloth one drop may come, and to how many it may go.
const PATCH: usize = 40;

/// Cloth, and drops of water around it.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::cloth::Cloth;
/// use algorithms::simulation::wet_cloth::WetCloth;
///
/// // A towel of 0.3 m × 0.3 m is held at its corners, and a cup of water falls on it.
/// let mut towel = WetCloth::new(Cloth::sheet(21, 21, 0.015, 0.4), 0.015);
/// for corner in [0, 20, 420, 440] {
///     towel.cloth.pin(corner);
/// }
/// towel.pour([0.0, 0.1, 0.0], 0.03, 0.5, 20);
/// let poured = towel.free_water();
/// for _ in 0..60 {
///     towel.step(1.0 / 60.0);
/// }
/// assert!(towel.absorbed_water() > 0.0);
/// let all = towel.free_water() + towel.absorbed_water();
/// assert!((all / poured - 1.0).abs() < 1e-3);
/// ```
#[derive(Debug, Clone)]
pub struct WetCloth {
    /// The cloth. Its particles get heavier when they take in water.
    pub cloth: Cloth,
    /// Where the free drops are.
    pub drops: Vec<[f32; 3]>,
    /// How fast they move.
    pub speeds: Vec<[f32; 3]>,
    /// The water in each particle of the cloth, in kilograms.
    pub water: Vec<f32>,
    /// How much water the fabric can hold, in kilograms for each kilogram of dry fabric. 0 is a
    /// raincoat.
    pub capacity: f32,
    /// How fast water spreads from full to dry places, in square meters per second. A small
    /// step moves only a part of the water, so very large numbers have no more effect.
    pub spreading: f32,
    /// How fast water in the fabric sinks, in meters per second. In calm, hanging cloth, water rises
    /// about as high as `spreading / sinking`.
    pub sinking: f32,
    /// The part of the water on full fabric that goes through it in a second.
    pub seeping: f32,
    /// How fast water that slides along the cloth loses its speed. With 5, it would have 1/e of its
    /// speed left after a fifth of a second.
    pub drag: f32,
    /// How many small steps one step has.
    pub substeps: usize,
    /// Height of the floor for the drops.
    pub floor: f32,
    /// The drops stay between walls at this distance from the middle.
    pub walls: f32,
    /// The distance of the drops in calm water, and the distance that they keep from the cloth.
    spacing: f32,
    drop_mass: f32,
    dry: Vec<f32>,
    // For each particle of the cloth, where its neighbors along the links are in the list.
    first: Vec<u32>,
    neighbors: Vec<u32>,
    /// How well each link of the cloth leads water, in kilograms of dry fabric per square meter.
    wicks: Vec<f32>,
    /// The largest part of its water that a particle gives to one link in a small step.
    part: f32,
    // The water: the kernels in the middle of a drop, divided by the density of calm water, and the
    // sum of the squared gradients there.
    radius: f32,
    peak: f32,
    steepest: f32,
    calm: f32,
    grid: HashGrid,
    pairs: Vec<Pair>,
    contacts: Vec<Contact>,
    sums: Vec<[f32; 5]>,
    pushes: Vec<f32>,
    before: Vec<[f32; 3]>,
    /// The particle of the cloth that each drop touches, or `u32::MAX`.
    touching: Vec<u32>,
    /// On which side of the cloth each drop near it is: 1 is where the normals point, and 0 means
    /// that no cloth is near.
    sides: Vec<i8>,
    /// The particle of the cloth where each drop was at the cloth for the last time.
    last: Vec<u32>,
    /// The triangles around each particle of the cloth, and where they start in the list.
    first_corner: Vec<u32>,
    corners: Vec<u32>,
    border: Vec<bool>,
    patch: Vec<u32>,
    seen: Vec<bool>,
    poured: usize,
    /// The distance around a drop in which a corner of each triangle that it touches must be.
    reach: f32,
    /// How many small steps ago the pairs were found, and for how many drops.
    pairs_age: usize,
    paired: usize,
    hand: Option<Hand>,
    /// How many drops have gone through the fabric, since the last whole one.
    waiting: f32,
}

impl WetCloth {
    /// Dry cloth without any water. `spacing` is the distance between drops in calm water. The cloth
    /// has to be flat or in another shape without stretch.
    #[must_use]
    pub fn new(cloth: Cloth, spacing: f32) -> Self {
        let count = cloth.positions.len();
        let (dry, wicks) = weigh(&cloth);
        let links = cloth.stretch.iter().map(|link| link.ends);
        let (first, neighbors) = lists(count, links.flat_map(|[a, b]| [[a, b], [b, a]]));
        let links_at_most = first.windows(2).map(|w| w[1] - w[0]).max();
        let links_at_most = links_at_most.unwrap_or(0).max(1);
        let corners = (0..).zip(&cloth.triangles);
        let (first_corner, corners) = lists(
            count,
            corners.flat_map(|(t, corners)| corners.map(|i| [i, t])),
        );

        let mut border = vec![false; count];
        for (link, sides) in cloth.stretch.iter().zip(&cloth.stretch_sides) {
            if sides.contains(&NO_TRIANGLE) {
                link.ends.iter().for_each(|i| border[*i as usize] = true);
            }
        }
        let longest = cloth.stretch.iter().fold(0.0, |m: f32, l| m.max(l.rest));
        let radius = 2.2 * spacing;
        let density = Kernel::new(Shape::Poly6, f64::from(radius), 3);
        let push = Kernel::new(Shape::Spiky, f64::from(radius), 3);
        let side = -2..=2;
        let distances: Vec<f64> = side
            .clone()
            .flat_map(|x| side.clone().map(move |y| [x, y]))
            .flat_map(|[x, y]| side.clone().map(move |z: i32| x * x + y * y + z * z))
            .map(|square| f64::from(spacing) * f64::from(square).sqrt())
            .collect();
        let rest: f64 = distances.iter().map(|r| density.weight(*r)).sum();
        let others = distances.iter().filter(|r| **r > 0.0);
        let calm: f64 = others.map(|r| (push.slope(*r) / rest).powi(2)).sum();
        Self {
            drops: Vec::new(),
            speeds: Vec::new(),
            water: vec![0.0; count],
            capacity: 3.0,
            spreading: 5e-4,
            sinking: 5e-3,
            seeping: 0.2,
            drag: 5.0,
            substeps: 6,
            floor: -1.0,
            walls: 10.0,
            spacing,
            drop_mass: 1000.0 * spacing * spacing * spacing,
            wicks,
            part: 1.0 / links_at_most as f32,
            dry,
            first,
            neighbors,
            radius,
            peak: (density.weight(0.0) / rest) as f32,
            steepest: (push.slope(0.0) / rest) as f32,
            calm: calm as f32,
            grid: HashGrid::default(),
            pairs: Vec::new(),
            contacts: Vec::new(),
            sums: Vec::new(),
            pushes: Vec::new(),
            before: Vec::new(),
            touching: Vec::new(),
            sides: Vec::new(),
            last: Vec::new(),
            first_corner,
            corners,
            border,
            patch: Vec::new(),
            seen: vec![false; count],
            poured: 0,
            reach: spacing.hypot(0.7 * longest),
            pairs_age: 0,
            paired: 0,
            hand: None,
            waiting: 0.0,
            cloth,
        }
    }

    /// The mass of one drop in kilograms.
    #[must_use]
    pub fn drop_mass(&self) -> f32 {
        self.drop_mass
    }

    /// Adds drops in a round jet of the given radius that falls with `speed`.
    pub fn pour(&mut self, place: [f32; 3], radius: f32, speed: f32, count: usize) {
        for i in 0..count {
            // Steps of the golden angle fill a circle evenly.
            let number = self.poured as f32;
            let (angle, out) = (
                2.399_963 * number,
                radius * (0.618_034 * number).fract().sqrt(),
            );
            let layer = i as f32 / count as f32 * self.spacing;
            self.drops.push([
                place[0] + out * angle.cos(),
                place[1] - layer,
                place[2] + out * angle.sin(),
            ]);
            self.speeds.push([0.0, -speed, 0.0]);
            self.sides.push(0);
            self.last.push(0);
            self.poured = (self.poured + 1) % 10_000;
        }
    }

    /// Pulls the particles of the cloth that are nearer than `radius` to one of them. The hand goes
    /// to the target only as fast as the drops can follow.
    pub fn grab(&mut self, index: usize, radius: f32, target: [f32; 3]) {
        let same = self.hand.filter(|hand| hand.index == index);
        self.hand = Some(Hand {
            index,
            radius,
            place: same.map_or(self.cloth.positions[index], |hand| hand.place),
            target,
        });
    }

    /// Lets go of the cloth.
    pub fn release(&mut self) {
        self.hand = None;
        self.cloth.release();
    }

    /// Moves cloth and water by one step.
    pub fn step(&mut self, time: f32) {
        let steps = self.substeps.max(1);
        let step = time / steps as f32;
        for i in 0..steps {
            self.limit_speeds(step);
            self.weigh_cloth();
            if let Some(hand) = &mut self.hand {
                let way = sub(hand.target, hand.place);
                let size = dot(way, way).sqrt();
                let part = (0.3 * self.spacing / size).min(1.0 / (steps - i) as f32);
                hand.place = add_scaled(hand.place, way, part.min(1.0));
                self.cloth.grab_patch(hand.index, hand.radius, hand.place);
            }
            self.cloth.substeps = 1;
            self.cloth.step(step);
            self.move_drops(step);
            self.find_pairs();
            self.keep_density();
            self.find_contacts(step);
            self.push_apart(step);
            self.stay_in_room();
            self.update_speeds(step);
            self.soak_up(step);
            self.spread(step);
            self.drip();
        }
    }

    /// A drop that moves by less than two spacings in a small step can not jump through the cloth.
    fn limit_speeds(&mut self, step: f32) {
        let limit = 1.5 * self.spacing / step;
        for v in self.speeds.iter_mut().chain(&mut self.cloth.velocities) {
            let square = dot(*v, *v);
            if square > limit * limit {
                let slower = limit / square.sqrt();
                *v = v.map(|c| c * slower);
            }
        }
    }

    /// The water in the cloth has the same speed as the cloth, so it only adds to the mass.
    fn weigh_cloth(&mut self) {
        let masses = self.dry.iter().zip(&self.water);
        for (w, (dry, water)) in self.cloth.inverse_masses.iter_mut().zip(masses) {
            if *w > 0.0 {
                *w = 1.0 / (dry + water);
            }
        }
    }

    fn move_drops(&mut self, step: f32) {
        self.before.clone_from(&self.drops);
        for (x, v) in self.drops.iter_mut().zip(&mut self.speeds) {
            *v = add_scaled(*v, self.cloth.gravity, step);
            *x = add_scaled(*x, *v, step);
        }
    }

    /// Finds the drops that are near each other, in every third small step. A pair that is missing
    /// in between is so far apart that it hardly counts.
    fn find_pairs(&mut self) {
        self.pairs_age += 1;
        if self.pairs_age < 3 && self.paired == self.drops.len() {
            return;
        }
        (self.pairs_age, self.paired) = (0, self.drops.len());
        let reach = 1.1 * self.radius;
        self.grid.rebuild(&self.drops, reach);
        self.pairs.clear();
        self.grid.visit_pairs(&self.drops, reach, |a, b| {
            self.pairs.push(Pair {
                ends: [a, b],
                weight: 0.0,
                gradient: [0.0; 3],
            });
        });
    }

    /// Moves drops apart where the water is too dense. One round is enough for a small step.
    fn keep_density(&mut self) {
        let count = self.drops.len();
        self.sums.clear();
        self.sums.resize(count, [self.peak, 0.0, 0.0, 0.0, 0.0]);
        let scale = 1.0 / self.radius;
        for pair in &mut self.pairs {
            let [i, j] = pair.ends.map(|i| i as usize);
            let mut d = sub(self.drops[i], self.drops[j]).map(|c| c * scale);
            let mut square = dot(d, d);
            if square < 1e-10 {
                // Two drops at the same place need any direction to move apart.
                (d, square) = ([1e-5, 0.0, 0.0], 1e-10);
            }
            let distance = square.sqrt();
            // Poly6 for the density and spiky for its gradient.
            let inside = (1.0 - square).max(0.0);
            let left = (1.0 - distance).max(0.0);
            let slope = self.steepest * left * left;
            pair.weight = self.peak * inside * inside * inside;
            pair.gradient = d.map(|c| c * slope / distance);
            let [x, y, z] = pair.gradient;
            for (drop, sign) in [(i, 1.0), (j, -1.0)] {
                let sum = &mut self.sums[drop];
                let more = [pair.weight, sign * x, sign * y, sign * z, slope * slope];
                (0..5).for_each(|k| sum[k] += more[k]);
            }
        }
        self.pushes.clear();
        let calm = self.calm;
        self.pushes
            .extend(self.sums.iter().map(|[density, x, y, z, squares]| {
                let error = density - 1.0;
                // Loose water pulls together only a little, or it would form strings.
                let part = if error < 0.0 { 0.06 } else { 1.0 };
                -part * error / (x * x + y * y + z * z + squares + 0.3 * calm)
            }));
        for pair in &self.pairs {
            let [i, j] = pair.ends.map(|i| i as usize);
            let push = self.pushes[i] + self.pushes[j];
            // All drops have the same mass, so equal and opposite ways keep the momentum.
            self.drops[i] = add_scaled(self.drops[i], pair.gradient, push);
            self.drops[j] = add_scaled(self.drops[j], pair.gradient, -push);
        }
    }

    /// Finds for each drop the point of the cloth that it touches, and the way back to its side.
    fn find_contacts(&mut self, step: f32) {
        self.contacts.clear();
        self.touching.clear();
        self.touching.resize(self.drops.len(), u32::MAX);
        let reach = self.reach;
        let Self { cloth, grid, .. } = self;
        grid.rebuild(&cloth.positions, reach);
        let [low, high] = bounds(&cloth.positions);
        for k in 0..self.drops.len() {
            let x = self.drops[k];
            let is_near = (0..3).all(|c| x[c] > low[c] - reach && x[c] < high[c] + reach);
            let particle = is_near.then(|| self.nearest_particle(x, reach)).flatten();
            let mut contact = particle.and_then(|i| self.nearest_point(x, i));
            // Where a hard hit stretches the cloth, the nearest particle can be out of reach, or in
            // another triangle. So a drop that was at the cloth also looks where it was before.
            let is_far = |c: &Nearest| dot(c.gap, c.gap) > self.spacing * self.spacing;
            if self.sides[k] != 0 && contact.as_ref().is_none_or(is_far) {
                let last = self.nearest_point(x, self.last[k] as usize);
                let last = last.filter(|c| dot(c.gap, c.gap) < 4.0 * reach * reach);
                let size = |c: &Option<Nearest>| c.map_or(f32::INFINITY, |c| dot(c.gap, c.gap));
                if size(&last) < size(&contact) {
                    contact = last;
                }
            }
            let Some(Nearest {
                corners,
                shares,
                gap,
                normal,
            }) = contact
            else {
                self.sides[k] = 0;
                continue;
            };
            let height = dot(gap, normal);
            let distance = dot(gap, gap).sqrt();
            // Next to the border of the cloth, a drop may go around it.
            let on_border = (0..3).all(|c| shares[c] == 0.0 || self.border[corners[c]]);
            if on_border && height.abs() < 0.9 * distance {
                self.sides[k] = 0;
                continue;
            }
            let [a, b, c] = corners.map(|i| self.cloth.velocities[i]);
            let cloth_speed = add_scaled(a.map(|v| v * shares[0]), b, shares[1]);
            let cloth_speed = add_scaled(cloth_speed, c, shares[2]);
            let slip = sub(sub(x, self.before[k]).map(|c| c / step), cloth_speed);
            // The drop belongs to the side where it was before this step, and it remembers this side.
            // So it finds the way back even if a hard hit has pressed it through.
            if self.sides[k] == 0 {
                let fall = dot(slip, normal);
                self.sides[k] = if height < step * fall { -1 } else { 1 };
            }
            let strongest = (0..3).max_by(|&i, &j| shares[i].total_cmp(&shares[j]));
            self.last[k] = corners[strongest.unwrap_or(0)] as u32;
            let side = f32::from(self.sides[k]);
            // On its own side, the drop moves straight away from the cloth, also around a fold.
            let is_through = side * height <= 0.0 || distance < 1e-9;
            if !is_through && distance > 1.2 * self.spacing {
                continue;
            }
            if is_through || distance < self.spacing {
                self.touching[k] = self.last[k];
            }
            let out = if is_through {
                normal.map(|c| c * side)
            } else {
                gap.map(|c| c / distance)
            };
            self.contacts.push(Contact {
                drop: k as u32,
                corners: corners.map(|i| i as u32),
                shares,
                out,
                along: add_scaled(slip, out, -dot(slip, out)),
            });
        }
    }

    /// Pushes drops and cloth apart. Each moves by the share of the other one's mass, so the momentum
    /// of both together does not change.
    ///
    /// One drop is heavier than the few particles of the cloth under it, so it takes them along until
    /// the threads around them hold. That is why contacts and threads take turns.
    fn push_apart(&mut self, step: f32) {
        if self.contacts.is_empty() {
            return;
        }
        let light = 1.0 / self.drop_mass;
        let slide = step * (1.0 - (-self.drag * step).exp());
        for round in 0..self.cloth.iterations.max(1) {
            for contact in &self.contacts {
                let corners = contact.corners.map(|i| i as usize);
                let [a, b, c] = contact.shares;
                let x = &mut self.cloth.positions;
                let mut gap = add_scaled(self.drops[contact.drop as usize], x[corners[0]], -a);
                gap = add_scaled(gap, x[corners[1]], -b);
                gap = add_scaled(gap, x[corners[2]], -c);
                let depth = self.spacing - dot(gap, contact.out);
                if depth <= 0.0 {
                    continue;
                }
                let mut way = contact.out.map(|c| c * depth);
                if round == 0 {
                    way = add_scaled(way, contact.along, -slide);
                }
                let weights = corners.map(|i| self.cloth.inverse_masses[i]);
                let heavy = a * a * weights[0] + b * b * weights[1] + c * c * weights[2];
                let drop = &mut self.drops[contact.drop as usize];
                *drop = add_scaled(*drop, way, light / (light + heavy));
                for k in 0..3 {
                    let part = -contact.shares[k] * weights[k] / (light + heavy);
                    x[corners[k]] = add_scaled(x[corners[k]], way, part);
                }
            }
            self.cloth.tighten(step);
        }
        self.cloth.update_velocities(step);
    }

    /// The particle of the cloth that is nearest to a place, if one is in reach.
    fn nearest_particle(&self, place: [f32; 3], reach: f32) -> Option<usize> {
        let mut best = (reach * reach, None);
        self.grid.visit_near(place, |i| {
            let d = sub(self.cloth.positions[i as usize], place);
            let square = dot(d, d);
            if square < best.0 {
                best = (square, Some(i as usize));
            }
        });
        best.1
    }

    /// The nearest point in the triangles around a particle of the cloth.
    fn nearest_point(&self, place: [f32; 3], particle: usize) -> Option<Nearest> {
        let range = self.first_corner[particle] as usize..self.first_corner[particle + 1] as usize;
        let mut nearest = f32::INFINITY;
        let mut best = None;
        for &triangle in &self.corners[range] {
            let corners = self.cloth.triangles[triangle as usize].map(|i| i as usize);
            let [a, b, c] = corners.map(|i| self.cloth.positions[i]);
            let shares = nearest_in_triangle(place, a, b, c);
            let mut gap = sub(place, a).map(|x| x * shares[0]);
            gap = add_scaled(gap, sub(place, b), shares[1]);
            gap = add_scaled(gap, sub(place, c), shares[2]);
            let normal = cross(sub(b, a), sub(c, a));
            let size = dot(normal, normal).sqrt().max(1e-20);
            let normal = normal.map(|x| x / size);
            // At a fold, two triangles have the same nearest point. The one that looks more at the
            // drop knows its side.
            let square = dot(gap, gap) * (1.0 + 1e-3) - 1e-3 * dot(gap, normal).powi(2);
            if square < nearest {
                nearest = square;
                best = Some(Nearest {
                    corners,
                    shares,
                    gap,
                    normal,
                });
            }
        }
        best
    }

    /// Keeps the drops out of the ball, above the floor and between the walls.
    fn stay_in_room(&mut self) {
        let margin = 0.5 * self.spacing;
        for x in &mut self.drops {
            if let Some(ball) = self.cloth.ball {
                let out = sub(*x, ball.center);
                let (square, radius) = (dot(out, out), ball.radius + margin);
                if square < radius * radius && square > 0.0 {
                    *x = add_scaled(ball.center, out, radius / square.sqrt());
                }
            }
            let wall = self.walls - margin;
            x[0] = x[0].clamp(-wall, wall);
            x[1] = x[1].max(self.floor + margin);
            x[2] = x[2].clamp(-wall, wall);
        }
    }

    fn update_speeds(&mut self, step: f32) {
        for (v, (x, old)) in self
            .speeds
            .iter_mut()
            .zip(self.drops.iter().zip(&self.before))
        {
            *v = sub(*x, *old).map(|d| d / step);
        }
        // Neighbors take over a little of each other's speed (XSPH viscosity).
        for pair in &self.pairs {
            let [i, j] = pair.ends.map(|i| i as usize);
            let part = 0.5 * pair.weight.min(1.0) * 0.1;
            let slip = sub(self.speeds[j], self.speeds[i]);
            self.speeds[i] = add_scaled(self.speeds[i], slip, part);
            self.speeds[j] = add_scaled(self.speeds[j], slip, -part);
        }
    }

    /// Walks from one particle of the cloth to its neighbors until `need` is found. `amount` is what
    /// a particle can give. The result is in `patch`.
    fn find_patch(&mut self, start: u32, need: f32, amount: impl Fn(&Self, usize) -> f32) -> f32 {
        self.patch.clear();
        self.patch.push(start);
        self.seen[start as usize] = true;
        let (mut found, mut next) = (0.0, 0);
        while next < self.patch.len() && found < need {
            let i = self.patch[next] as usize;
            next += 1;
            found += amount(self, i);
            for k in self.first[i]..self.first[i + 1] {
                let j = self.neighbors[k as usize];
                if !self.seen[j as usize] && self.patch.len() < PATCH {
                    self.seen[j as usize] = true;
                    self.patch.push(j);
                }
            }
        }
        for &i in &self.patch {
            self.seen[i as usize] = false;
        }
        self.patch.truncate(next);
        found
    }

    /// Takes drops that touch the cloth into the fabric, as long as there is room near them. Where the
    /// fabric is full, some of the drops go through it.
    fn soak_up(&mut self, step: f32) {
        if self.capacity <= 0.0 {
            return;
        }
        let mass = self.drop_mass;
        let room = |s: &Self, i: usize| (s.capacity * s.dry[i] - s.water[i]).max(0.0);
        for k in (0..self.drops.len()).rev() {
            // If all of the patch together has enough room, there is a particle with this much. The
            // drop waits until it touches such a particle, which saves most searches.
            let start = self.touching[k];
            if start == u32::MAX {
                continue;
            }
            let has_room = room(self, start as usize) * (PATCH as f32) >= mass;
            let found = if has_room {
                self.find_patch(start, mass, room)
            } else {
                0.0
            };
            if found < mass {
                self.waiting += self.seeping * step;
                if self.waiting >= 1.0 {
                    self.waiting = 0.0;
                    if let Some(below) = self.place_below(start as usize) {
                        (self.drops[k], self.sides[k]) = (below, 0);
                    }
                }
                continue;
            }
            for p in 0..self.patch.len() {
                let i = self.patch[p] as usize;
                let part = mass * room(self, i) / found;
                // The fabric takes over the momentum of the water.
                if self.cloth.inverse_masses[i] > 0.0 {
                    let all = self.dry[i] + self.water[i] + part;
                    let slip = sub(self.speeds[k], self.cloth.velocities[i]);
                    let velocity = &mut self.cloth.velocities[i];
                    *velocity = add_scaled(*velocity, slip, part / all);
                }
                self.water[i] += part;
            }
            self.drops.swap_remove(k);
            self.speeds.swap_remove(k);
            self.sides.swap_remove(k);
            self.last.swap_remove(k);
        }
    }

    /// The direction of gravity, or zero without gravity.
    fn down(&self) -> [f32; 3] {
        let pull = self.cloth.gravity;
        let size = dot(pull, pull).sqrt();
        pull.map(|c| if size > 0.0 { c / size } else { 0.0 })
    }

    /// Lets water flow through the fabric: from full to empty places, and down.
    ///
    /// The flow over a link is the exact one for a link with two fixed ends (Scharfetter, Gummel,
    /// "Large-signal analysis of a silicon Read diode oscillator", 1969, who did this for electrons).
    /// So the water comes to rest at the right height, also with a few large triangles.
    pub fn spread(&mut self, step: f32) {
        if self.capacity <= 0.0 {
            return;
        }
        let down = self.down();
        let links = self.cloth.stretch.iter().zip(&self.wicks);
        for (link, wick) in links {
            let [i, j] = link.ends.map(|i| i as usize);
            let way = sub(self.cloth.positions[j], self.cloth.positions[i]);
            let drop = dot(way, down).clamp(-link.rest, link.rest);
            let [upper, lower] = if drop > 0.0 { [i, j] } else { [j, i] };
            // How strongly each end pushes water to the other one. The upper end pushes more.
            let pull = self.sinking * drop.abs();
            let [from_upper, from_lower] = if pull <= 1e-3 * self.spreading {
                [self.spreading + 0.5 * pull, self.spreading - 0.5 * pull]
            } else {
                let less = (-pull / self.spreading).exp();
                [pull / (1.0 - less), pull / (1.0 - less) * less]
            };
            // No particle may give more than it has, so there is a limit for each link.
            let room = self.capacity * self.dry[i].min(self.dry[j]);
            let lead = (self.capacity * wick * step).min(room * self.part / from_upper.max(1e-20));
            let filling = [upper, lower].map(|i| self.water[i] / (self.capacity * self.dry[i]));
            let flow = lead * (from_upper * filling[0] - from_lower * filling[1]);
            self.water[upper] -= flow;
            self.water[lower] += flow;
        }
    }

    /// The place under a particle of the cloth where a drop comes out, if no ball or floor is there.
    fn place_below(&self, i: usize) -> Option<[f32; 3]> {
        let below = add_scaled(self.cloth.positions[i], self.down(), 1.1 * self.spacing);
        let margin = 0.5 * self.spacing;
        let is_in_ball = self.cloth.ball.is_some_and(|ball| {
            let (d, reach) = (sub(below, ball.center), ball.radius + margin);
            dot(d, d) < reach * reach
        });
        (!is_in_ball && below[1] > self.floor + margin).then_some(below)
    }

    /// Lets a drop come out below each place that has more water than it can hold.
    fn drip(&mut self) {
        if self.capacity <= 0.0 {
            return;
        }
        let mass = self.drop_mass;
        // Only what the fabric can not hold drips, and it has to be enough for a drop.
        let excess = |s: &Self, i: usize| (s.water[i] - s.capacity * s.dry[i]).max(0.0);
        for i in 0..self.water.len() {
            if excess(self, i) * (PATCH as f32) < mass {
                continue;
            }
            let Some(below) = self.place_below(i) else {
                continue;
            };
            let found = self.find_patch(i as u32, mass, excess);
            if found < mass {
                continue;
            }
            // The drop takes its momentum along, so the speed of the cloth does not change.
            let mut speed = [0.0; 3];
            for p in 0..self.patch.len() {
                let j = self.patch[p] as usize;
                let part = excess(self, j) / found;
                speed = add_scaled(speed, self.cloth.velocities[j], part);
                self.water[j] -= mass * part;
            }
            self.drops.push(below);
            self.speeds.push(speed);
            self.sides.push(0);
            self.last.push(0);
        }
    }

    /// How full a particle of the cloth is. 1 is all that the fabric can hold.
    #[must_use]
    pub fn filling(&self, i: usize) -> f32 {
        if self.capacity > 0.0 {
            self.water[i] / (self.capacity * self.dry[i])
        } else {
            0.0
        }
    }

    /// Fills a particle of the cloth to a part of what it can hold.
    pub fn fill(&mut self, i: usize, filling: f32) {
        self.water[i] = filling.max(0.0) * self.capacity * self.dry[i];
    }

    /// Dries the cloth, and takes away all drops.
    pub fn dry(&mut self) {
        self.water.fill(0.0);
        self.drops.clear();
        self.speeds.clear();
        self.sides.clear();
        self.last.clear();
    }

    /// The mass of all drops in kilograms.
    #[must_use]
    pub fn free_water(&self) -> f32 {
        self.drops.len() as f32 * self.drop_mass
    }

    /// The mass of the water in the fabric in kilograms.
    #[must_use]
    pub fn absorbed_water(&self) -> f32 {
        self.water.iter().sum()
    }

    /// The mass of the dry fabric in kilograms.
    #[must_use]
    pub fn dry_mass(&self) -> f32 {
        self.dry.iter().sum()
    }

    /// How many pairs of near drops the last small step had.
    #[must_use]
    pub fn pair_count(&self) -> usize {
        self.pairs.len()
    }
}

/// The smallest and the largest coordinates.
fn bounds(points: &[[f32; 3]]) -> [[f32; 3]; 2] {
    let start = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
    points.iter().fold(start, |[low, high], x| {
        [
            [0, 1, 2].map(|k| low[k].min(x[k])),
            [0, 1, 2].map(|k| high[k].max(x[k])),
        ]
    })
}

/// Sorts pairs of a list number and a value into lists. Gives the start of each list, and all values
/// one after the other.
fn lists(count: usize, pairs: impl Iterator<Item = [u32; 2]> + Clone) -> (Vec<u32>, Vec<u32>) {
    let mut first = vec![0; count + 1];
    pairs
        .clone()
        .for_each(|[list, _]| first[list as usize + 1] += 1);
    for i in 0..count {
        first[i + 1] += first[i];
    }
    let mut values = vec![0; first[count] as usize];
    let mut next = first.clone();
    for [list, value] in pairs {
        values[next[list as usize] as usize] = value;
        next[list as usize] += 1;
    }
    (first, values)
}

/// The shares of the three corners in the point of a triangle that is nearest to `x`.
///
/// The corners cut the plane into seven regions: the triangle itself, three edges and three corners
/// (Ericson, "Real-time collision detection", 2005, section 5.1.5).
fn nearest_in_triangle(x: [f32; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let (ab, ac) = (sub(b, a), sub(c, a));
    let (ax, bx, cx) = (sub(x, a), sub(x, b), sub(x, c));
    let (d1, d2) = (dot(ab, ax), dot(ac, ax));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let (d3, d4) = (dot(ab, bx), dot(ac, bx));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let (d5, d6) = (dot(ab, cx), dot(ac, cx));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let (va, vb, vc) = (d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2);
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let t = d1 / (d1 - d3);
        return [1.0 - t, t, 0.0];
    }
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let t = d2 / (d2 - d6);
        return [1.0 - t, 0.0, t];
    }
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        let t = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - t, t];
    }
    let all = va + vb + vc;
    [va / all, vb / all, vc / all]
}

/// The mass of the dry fabric at each particle, and the weight of each link for the flow of water.
///
/// The weight is the usual one for a diffusion on triangles: half the sum of the cotangents of the
/// angles that look at the link (Pinkall, Polthier, "Computing discrete minimal surfaces and their
/// conjugates", 1993). With it, water spreads at the same speed in all directions and on every mesh.
fn weigh(cloth: &Cloth) -> (Vec<f32>, Vec<f32>) {
    // Twice the area of a triangle, and the cotangent of the angle at its first corner.
    let measure = |corners: [u32; 3]| {
        let [a, b, c] = corners.map(|i| cloth.positions[i as usize]);
        let (ab, ac) = (sub(b, a), sub(c, a));
        let normal = cross(ab, ac);
        let size = dot(normal, normal).sqrt();
        (size, if size > 0.0 { dot(ab, ac) / size } else { 0.0 })
    };
    let mut areas = vec![0.0; cloth.positions.len()];
    for t in &cloth.triangles {
        t.iter()
            .for_each(|i| areas[*i as usize] += measure(*t).0 / 6.0);
    }
    // A pinned particle does not know its mass, but its area does.
    let mut free = areas.iter().zip(&cloth.inverse_masses);
    let free = free.find(|(area, w)| **area > 0.0 && **w > 0.0);
    let density = free.map_or(1.0, |(area, w)| 1.0 / (w * area));
    let dry = areas.iter().map(|a| (density * a).max(1e-12)).collect();
    let wick = |(link, sides): (&Link, &[u32; 2])| {
        let triangles = sides.iter().filter(|side| **side != NO_TRIANGLE);
        let angles = triangles.map(|&side| {
            let t = cloth.triangles[side as usize];
            let top = t.iter().find(|i| !link.ends.contains(i)).unwrap_or(&t[0]);
            measure([*top, link.ends[0], link.ends[1]]).1
        });
        // A very blunt angle would give a flow in the wrong direction.
        (0.5 * angles.sum::<f32>()).max(0.0) * density
    };
    let links = cloth.stretch.iter().zip(&cloth.stretch_sides);
    (dry, links.map(wick).collect())
}
