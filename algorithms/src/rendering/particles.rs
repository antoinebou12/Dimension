//! Particles as in games: many small pictures that together look like fire, smoke, sparks or snow.
//!
//! No particle knows about the others, so each step is one short loop over plain arrays. The pool
//! never grows: when the life of a particle ends, the emitter uses its place for a new one. Swirls
//! come from curl noise, which is computed once for the points of a grid. Reading it is about ten
//! times as fast as computing it, and games do the same with a texture.
//!
//! The pictures are blended, and most kinds of blending need the far ones first. A radix sort does
//! that in a time that only grows with the number of particles, because it never compares two of
//! them.
//!
//! W. T. Reeves, *Particle Systems: A Technique for Modeling a Class of Fuzzy Objects*, 1983.
//! R. Bridson and others, *Curl-Noise for Procedural Fluid Flow*, 2007.

use crate::images::curl_noise::{Flow, PERIOD};
use crate::statistic::Pcg32;

mod atlas;

pub use atlas::{FRAMES, flakes, puffs};

type Vector = [f32; 3];

/// Points of the grid with the swirls in each direction.
const POINTS: usize = 32;
/// Steps longer than this are cut into several ones.
const LONGEST_STEP: f32 = 1.0 / 30.0;

/// Where new particles start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    /// Anywhere on a flat disk with this radius.
    Disk(f32),
    /// Anywhere in a box, given by half of its size.
    Box(Vector),
}

/// What a particle does when it meets the floor or a thing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Landing {
    /// It slides along the surface.
    Slide,
    /// It jumps back with this part of its speed.
    Bounce(f32),
    /// It stays there.
    Stay,
}

/// The rules for one kind of particles. Lengths are in meters and times in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rules {
    /// Where new particles start.
    pub source: Source,
    /// The middle of the source.
    pub place: Vector,
    /// The shortest and the longest life.
    pub life: [f32; 2],
    /// The speed at the start.
    pub speed: Vector,
    /// Up to this much more speed in a random direction.
    pub spread: f32,
    /// The pull, which is up for hot gas.
    pub pull: Vector,
    /// How fast a particle takes on the speed of the air, per second.
    pub drag: f32,
    /// The steady speed of the air.
    pub wind: Vector,
    /// The speed of the swirls.
    pub swirl: f32,
    /// The size of the largest swirls.
    pub swirl_size: f32,
    /// At the floor.
    pub landing: Landing,
}

/// A ball in the way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    /// Its middle.
    pub center: Vector,
    /// Its radius.
    pub radius: f32,
}

/// Curl noise on a grid. It repeats in all directions, so it fills all of space.
#[derive(Debug, Clone)]
struct Swirls(Vec<Vector>);

impl Swirls {
    fn new(seed: u32) -> Self {
        let flow = Flow {
            seed,
            layers: 2,
            gain: 0.7,
        };
        let step = f64::from(PERIOD) / POINTS as f64;
        let at = |i: usize| {
            let place = [i % POINTS, i / POINTS % POINTS, i / (POINTS * POINTS)];
            flow.space(place.map(|v| v as f64 * step), 0.0)
                .map(|v| v as f32)
        };
        Self((0..POINTS.pow(3)).map(at).collect())
    }

    /// Mixes the eight points around a place, which is in units of the grid.
    #[inline]
    fn at(&self, place: Vector) -> Vector {
        let low = place.map(f32::floor);
        let share = [0, 1, 2].map(|k| place[k] - low[k]);
        let first = low.map(|v| (v as i32 as usize) % POINTS);
        let next = first.map(|v| (v + 1) % POINTS);
        let mut sum = [0.0; 3];
        for corner in 0..8 {
            let (mut index, mut weight, mut size) = (0, 1.0, 1);
            for k in 0..3 {
                let upper = corner >> k & 1 == 1;
                index += size * if upper { next[k] } else { first[k] };
                weight *= if upper { share[k] } else { 1.0 - share[k] };
                size *= POINTS;
            }
            let speed = self.0[index];
            for k in 0..3 {
                sum[k] += weight * speed[k];
            }
        }
        sum
    }
}

/// A pool of particles.
///
/// # Examples
///
/// ```
/// use algorithms::rendering::particles::{Landing, Particles, Rules, Source};
///
/// let rules = Rules {
///     source: Source::Disk(0.1),
///     place: [0.0; 3],
///     life: [1.0, 2.0],
///     speed: [0.0, 4.0, 0.0],
///     spread: 1.0,
///     pull: [0.0, -9.8, 0.0],
///     drag: 0.1,
///     wind: [0.0; 3],
///     swirl: 0.0,
///     swirl_size: 1.0,
///     landing: Landing::Bounce(0.5),
/// };
/// let mut sparks = Particles::new(1000, rules, 1);
/// sparks.step(0.02, None);
/// let order = sparks.far_to_near([0.0, 0.0, -1.0]);
/// assert_eq!(order.len(), 1000);
/// ```
#[derive(Debug, Clone)]
pub struct Particles {
    rules: Rules,
    places: Vec<Vector>,
    speeds: Vec<Vector>,
    /// How much of the life is over, from 0 to 1.
    ages: Vec<f32>,
    /// One divided by the length of the life.
    rates: Vec<f32>,
    /// A random number from 0 to 1 that stays the same for the whole life.
    seeds: Vec<f32>,
    swirls: Swirls,
    random: Pcg32,
    time: f32,
}

impl Particles {
    /// The particles have all ages, so new ones start evenly. But they are all at the emitter, see
    /// [`Particles::fly_ahead`].
    #[must_use]
    pub fn new(count: usize, rules: Rules, seed: u64) -> Self {
        let mut new = Self {
            rules,
            places: vec![[0.0; 3]; count],
            speeds: vec![[0.0; 3]; count],
            ages: vec![0.0; count],
            rates: vec![1.0; count],
            seeds: vec![0.0; count],
            swirls: Swirls::new(seed as u32),
            random: Pcg32::new(seed),
            time: 0.0,
        };
        for i in 0..count {
            new.start(i);
            new.ages[i] = new.random.unit() as f32;
        }
        new
    }

    /// Moves each particle from the emitter to where it is at its age, in a few long steps. That
    /// takes much less time than to let a whole life pass.
    pub fn fly_ahead(&mut self, obstacle: Option<Obstacle>) {
        const STEPS: u8 = 12;
        for i in 0..self.places.len() {
            let dt = self.ages[i] / self.rates[i] / f32::from(STEPS);
            let follow = self.follow(dt);
            for _ in 0..STEPS {
                self.fly(i, dt, follow, obstacle);
            }
        }
    }

    /// Changes the rules. Particles that already fly keep their life and their place.
    pub fn set_rules(&mut self, rules: Rules) {
        self.rules = rules;
    }

    /// How many particles there are.
    #[must_use]
    pub fn count(&self) -> usize {
        self.places.len()
    }

    /// The places of all particles.
    #[must_use]
    pub fn places(&self) -> &[Vector] {
        &self.places
    }

    /// The speeds of all particles.
    #[must_use]
    pub fn speeds(&self) -> &[Vector] {
        &self.speeds
    }

    /// How much of its life each particle has behind it, from 0 to 1.
    #[must_use]
    pub fn ages(&self) -> &[f32] {
        &self.ages
    }

    /// A random number for each particle, from 0 to 1, for example for its size.
    #[must_use]
    pub fn seeds(&self) -> &[f32] {
        &self.seeds
    }

    fn unit(&mut self) -> f32 {
        self.random.unit() as f32
    }

    /// The emitter: gives a particle a new life.
    fn start(&mut self, i: usize) {
        let rules = self.rules;
        let away = match rules.source {
            Source::Disk(radius) => {
                // Without the root, too many would start near the middle.
                let far = radius * self.unit().sqrt();
                let (sin, cos) = (std::f32::consts::TAU * self.unit()).sin_cos();
                [far * cos, 0.0, far * sin]
            }
            Source::Box(half) => half.map(|v| v * (2.0 * self.unit() - 1.0)),
        };
        // A random direction, evenly over the sphere.
        let up = 2.0 * self.unit() - 1.0;
        let (sin, cos) = (std::f32::consts::TAU * self.unit()).sin_cos();
        let flat = (1.0 - up * up).sqrt();
        let more = rules.spread * self.unit();
        let direction = [flat * cos, up, flat * sin];
        self.places[i] = add(rules.place, away, 1.0);
        self.speeds[i] = add(rules.speed, direction, more);
        let life = rules.life[0] + (rules.life[1] - rules.life[0]) * self.unit();
        self.rates[i] = 1.0 / life;
        self.seeds[i] = self.unit();
    }

    /// Moves all particles.
    pub fn step(&mut self, dt: f32, obstacle: Option<Obstacle>) {
        let parts = (dt / LONGEST_STEP).ceil().max(1.0);
        for _ in 0..parts as u32 {
            self.short_step(dt / parts, obstacle);
        }
    }

    fn short_step(&mut self, dt: f32, obstacle: Option<Obstacle>) {
        self.time += dt;
        let usual = self.follow(dt);
        for i in 0..self.places.len() {
            let (mut dt, mut follow) = (dt, usual);
            self.ages[i] += dt * self.rates[i];
            if self.ages[i] >= 1.0 {
                // The new particle starts at some time within the step, not all of them at once.
                let late = ((self.ages[i] - 1.0) / self.rates[i]).min(dt);
                self.start(i);
                self.ages[i] = late * self.rates[i];
                (dt, follow) = (late, self.follow(late));
            }
            self.fly(i, dt, follow, obstacle);
        }
    }

    /// The part of the difference to the speed of the air that goes away in a step. This is the
    /// exact answer for drag, which stays stable for any step.
    fn follow(&self, dt: f32) -> f32 {
        1.0 - (-self.rules.drag * dt).exp()
    }

    /// Moves one particle.
    #[inline]
    fn fly(&mut self, i: usize, dt: f32, follow: f32, obstacle: Option<Obstacle>) {
        let rules = &self.rules;
        let (place, mut speed) = (self.places[i], self.speeds[i]);
        let mut air = rules.wind;
        if rules.swirl > 0.0 {
            let scale = POINTS as f32 / (PERIOD as f32 * rules.swirl_size);
            // The swirls rise slowly, so they change at each place.
            let [x, y, z] = [place[0], place[1] - 0.35 * self.time, place[2]];
            let swirl = self.swirls.at([x * scale, y * scale, z * scale]);
            air = add(air, swirl, rules.swirl);
        }
        for k in 0..3 {
            speed[k] += dt * rules.pull[k] + follow * (air[k] - speed[k]);
        }
        let mut place = add(place, speed, dt);
        if place[1] < 0.0 {
            place[1] = 0.0;
            speed = land(speed, [0.0, 1.0, 0.0], rules.landing);
        }
        if let Some(Obstacle { center, radius }) = obstacle {
            let way = add(place, center, -1.0);
            let square = dot(way, way);
            if square < radius * radius && square > 0.0 {
                let normal = way.map(|v| v / square.sqrt());
                place = add(center, normal, radius);
                speed = land(speed, normal, rules.landing);
            }
        }
        self.places[i] = place;
        self.speeds[i] = speed;
    }

    /// The numbers of all particles, the farthest first. `forward` is where the camera looks.
    ///
    /// The distances become whole numbers from 0 to 65535, and those are sorted by their lower
    /// byte and then by their upper byte. Particles with the same number keep their order, so the
    /// second round does not destroy the work of the first one.
    #[must_use]
    pub fn far_to_near(&self, forward: Vector) -> Vec<u32> {
        let depths: Vec<f32> = self.places.iter().map(|&p| dot(p, forward)).collect();
        let far = depths.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let near = depths.iter().copied().fold(f32::INFINITY, f32::min);
        let scale = 65_535.0 / (far - near).max(1e-9);
        let keys: Vec<u16> = depths.iter().map(|d| ((far - d) * scale) as u16).collect();
        let mut order: Vec<u32> = (0..keys.len() as u32).collect();
        let mut sorted = vec![0; keys.len()];
        for shift in [0, 8] {
            let digit = |i: u32| usize::from(keys[i as usize] >> shift & 255);
            let mut starts = [0_u32; 257];
            for &i in &order {
                starts[digit(i) + 1] += 1;
            }
            for k in 0..256 {
                starts[k + 1] += starts[k];
            }
            for &i in &order {
                let place = &mut starts[digit(i)];
                sorted[*place as usize] = i;
                *place += 1;
            }
            std::mem::swap(&mut order, &mut sorted);
        }
        order
    }
}

fn land(speed: Vector, normal: Vector, landing: Landing) -> Vector {
    let into = dot(speed, normal);
    match landing {
        Landing::Stay => [0.0; 3],
        _ if into >= 0.0 => speed,
        Landing::Slide => add(speed, normal, -into),
        Landing::Bounce(part) => add(speed, normal, -(1.0 + part) * into),
    }
}

fn add(a: Vector, b: Vector, times: f32) -> Vector {
    [
        a[0] + times * b[0],
        a[1] + times * b[1],
        a[2] + times * b[2],
    ]
}

fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
