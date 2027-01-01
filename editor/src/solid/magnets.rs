//! Magnets and iron among the bodies.
//!
//! Each magnetic body is filled with a few grains, and each grain is a dipole. Those of a magnet stay
//! as they are, see [`algorithms::fields::magnets`]. Those of iron follow the magnets around them,
//! see [`algorithms::fields::iron`].

use super::Solid;
use super::build::{Actor, Part, Place};
use super::document::{Document, Magnetic, Node};
use super::lines::{BLUE, Ink, RED};
use crate::viewport::math::{Vec3, about, add, beside, length, mul, scale, sub, turn, unit};
use algorithms::fields::iron::{Grain, magnetize};
use algorithms::fields::lines::trace;
use algorithms::fields::magnetic::PERMEABILITY;
use algorithms::fields::magnets::{dipole_field, dipole_force};
use physics::{PhysicsWorld, RigidBody};

type Wide = [f64; 3];

/// Relative permeability of the iron.
const SOFTNESS: f64 = 200.0;
/// So many grains of iron answer to the magnets, those in the strongest field.
const MOST_IRON: usize = 96;
/// Grains of a body, and of iron that is much larger than the magnets.
const FEW: f32 = 12.0;
const MANY: f32 = 700.0;
/// How far a grain may swing in one step, in radians, before the step is divided.
const SWING: f64 = 0.6;
const MOST_PARTS: u32 = 4;
/// A magnet that moves faster than this wakes others, in m/s.
const MOVES: f32 = 0.05;

/// A body made of a magnet or of iron.
#[derive(Clone, Debug)]
pub struct Bar {
    body: usize,
    /// In the coordinates of the body.
    grains: Vec<Vec3>,
    /// Of one grain, in cubic meters.
    volume: f64,
    /// Of one grain in A·m², in the coordinates of the body. `None` for iron.
    moment: Option<Vec3>,
}

/// A grain as it is now.
#[derive(Clone, Copy, Debug)]
pub struct Dipole {
    bar: usize,
    place: Wide,
    moment: Wide,
    /// Nothing comes closer to it than about this.
    width: f64,
}

fn wide(v: Vec3) -> Wide {
    v.map(f64::from)
}

fn narrow(v: Wide) -> Vec3 {
    v.map(|v| v as f32)
}

fn plus(a: Wide, b: Wide) -> Wide {
    [0, 1, 2].map(|k| a[k] + b[k])
}

fn minus(a: Wide, b: Wide) -> Wide {
    [0, 1, 2].map(|k| a[k] - b[k])
}

fn turned(a: Wide, b: Wide) -> Wide {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(v: Wide) -> f64 {
    v.iter().map(|v| v * v).sum::<f64>().sqrt()
}

/// The magnetic bodies of a scene.
pub fn bars(doc: &Document, actors: &[Actor], world: &PhysicsWorld) -> Vec<Bar> {
    let of = |wish: Magnetic| {
        let fits = move |n: &&Node| n.physics.magnet == wish && n.kind.is_body() && !n.is_soft();
        let node = move |a: &Actor| doc.node(a.id).map(|n| &**n).filter(fits);
        actors.iter().filter_map(move |a| Some((node(a)?, a)))
    };
    let side = |part: &Part| {
        let [low, high] = part.form.bounds;
        [0, 1, 2].map(|k| (high[k] - low[k]) * part.size[k])
    };
    let mut bars = Vec::new();
    let mut largest = 0.0_f32;
    for (node, actor) in of(Magnetic::Magnet) {
        for part in &actor.parts {
            let sides = side(part);
            largest = sides.iter().fold(largest, |a, b| a.max(*b));
            let north = node.physics.north.axis();
            let mut bar = fill(part, world, FEW);
            let volume = bar.volume * bar.grains.len() as f64;
            // The part of its pull that a flat pole feels on iron is B² A / 2 μ₀.
            let thick = (0..3).map(|k| north[k].abs() * sides[k]).sum::<f32>();
            let pole = volume / f64::from(thick.max(1e-4));
            let field = (2.0 * PERMEABILITY * f64::from(node.physics.pull) / pole).sqrt();
            let moment = field / PERMEABILITY * bar.volume;
            bar.moment = Some(scale(turn(part.turn, north), moment as f32));
            bars.push(bar);
        }
    }
    if bars.is_empty() {
        return bars;
    }
    for (_, actor) in of(Magnetic::Iron) {
        for part in &actor.parts {
            let long = side(part).into_iter().fold(0.0, f32::max);
            let count = if long > 4.0 * largest { MANY } else { FEW };
            bars.push(fill(part, world, count));
        }
    }
    bars
}

/// Fills a body with about so many grains.
fn fill(part: &Part, world: &PhysicsWorld, count: f32) -> Bar {
    let body = &world.state.rigid_bodies[part.body];
    let place = part.place(body);
    let shape = body.world_shape();
    let [low, high] = part
        .form
        .bounds
        .map(|p| [0, 1, 2].map(|k| p[k] * part.size[k]));
    let sides = sub(high, low).map(|v| v.max(1e-4));
    let whole: f32 = sides.iter().product();
    let least = sides.iter().fold(f32::MAX, |a, b| a.min(*b));
    let cell = (0.5 * least).max((whole / count).cbrt());
    let counts = sides.map(|v| (v / cell).round().max(1.0) as usize);
    let mut grains = Vec::new();
    for i in 0..counts.iter().product() {
        let at = [
            i % counts[0],
            i / counts[0] % counts[1],
            i / counts[0] / counts[1],
        ];
        let local = [0, 1, 2].map(|k| low[k] + (at[k] as f32 + 0.5) / counts[k] as f32 * sides[k]);
        let point = place.apply(local);
        if shape.closest(point).0 < 0.0 {
            grains.push(body.to_local(point));
        }
    }
    let volume = part.form.surface.volume() * part.size.iter().product::<f32>();
    let volume = if volume > 0.0 { volume } else { whole };
    if grains.is_empty() {
        grains.push([0.0; 3]);
    }
    Bar {
        body: part.body,
        volume: f64::from(volume) / grains.len() as f64,
        grains,
        moment: None,
    }
}

/// Where a body will be so many seconds later.
fn soon(body: &RigidBody, ahead: f32) -> Place {
    let spin = length(body.omega);
    let q = unit(body.omega).map_or(body.q, |axis| mul(about(axis, spin * ahead), body.q));
    let at = add(body.x, scale(body.v, ahead));
    Place { at, q }
}

/// Field of all dipoles except those of one body.
fn field_at(dipoles: &[Dipole], place: Wide, without: usize) -> Wide {
    let others = dipoles.iter().filter(|d| d.bar != without);
    others.fold([0.0; 3], |sum, d| {
        plus(
            sum,
            dipole_field(d.moment, minus(place, d.place), 0.9 * d.width),
        )
    })
}

impl Solid {
    /// All grains with what they are `ahead` seconds from now.
    fn dipoles(&self, ahead: f32) -> Vec<Dipole> {
        let bodies = &self.world.state.rigid_bodies;
        let bars = &self.cast.magnets;
        let mut dipoles = Vec::new();
        let mut iron = Vec::new();
        for (number, bar) in bars.iter().enumerate() {
            let body = soon(&bodies[bar.body], ahead);
            let width = bar.volume.cbrt();
            for grain in &bar.grains {
                let place = wide(body.apply(*grain));
                match bar.moment {
                    Some(moment) => dipoles.push(Dipole {
                        bar: number,
                        place,
                        moment: wide(turn(body.q, moment)),
                        width,
                    }),
                    None => iron.push((number, Grain::new(place, bar.volume))),
                }
            }
        }
        if iron.is_empty() || dipoles.is_empty() {
            return dipoles;
        }
        let mut iron: Vec<(usize, Grain, Wide)> = iron
            .into_iter()
            .map(|(bar, grain)| (bar, grain, field_at(&dipoles, grain.place, usize::MAX)))
            .collect();
        if iron.len() > MOST_IRON {
            iron.sort_by(|a, b| norm(b.2).total_cmp(&norm(a.2)));
            // The last ones fade out, so nothing jumps when others take their place.
            let last = norm(iron[MOST_IRON].2);
            iron.truncate(MOST_IRON);
            for (_, grain, field) in &mut iron {
                grain.volume *= (norm(*field) / last.max(1e-30) - 1.0).clamp(1e-6, 1.0);
            }
        }
        let outside: Vec<Wide> = iron.iter().map(|i| i.2).collect();
        let mut grains: Vec<Grain> = iron.iter().map(|i| i.1).collect();
        magnetize(&mut grains, &outside, SOFTNESS, 12);
        dipoles.extend(iron.iter().zip(grains).map(|((bar, ..), grain)| Dipole {
            bar: *bar,
            place: grain.place,
            moment: grain.moment,
            width: bars[*bar].volume.cbrt(),
        }));
        dipoles
    }

    /// Force and torque on each magnetic body, and how fast the force changes, in N/m.
    ///
    /// They act for a whole step, so those of its middle count. With those of its start, a ring that
    /// floats above another one would swing more and more.
    fn pulls_on_magnets(&self, dt: f32) -> Vec<(Wide, Wide, f64, f64)> {
        let bodies = &self.world.state.rigid_bodies;
        let bars = &self.cast.magnets;
        let dipoles = self.dipoles(0.5 * dt);
        let centers: Vec<Wide> = bars
            .iter()
            .map(|bar| wide(soon(&bodies[bar.body], 0.5 * dt).at))
            .collect();
        let moves = |bar: usize| {
            let body = &bodies[bars[bar].body];
            !body.sleeping && length(body.v) > MOVES
        };
        let mut sums = vec![([0.0; 3], [0.0; 3], 0.0, 0.0); bars.len()];
        // What moving magnets do to a sleeping body.
        let mut calls = vec![[0.0; 3]; bars.len()];
        for (i, a) in dipoles.iter().enumerate() {
            for b in &dipoles[..i] {
                if a.bar == b.bar {
                    continue;
                }
                let offset = minus(a.place, b.place);
                let closest = 0.9 * 0.5 * (a.width + b.width);
                let force = dipole_force(a.moment, b.moment, offset, closest);
                let on_a = dipole_field(b.moment, offset, closest);
                let on_b = dipole_field(a.moment, offset, closest);
                let steep = 4.0 * norm(force) / norm(offset).max(closest);
                for (own, other, force, field) in
                    [(a, b, force, on_a), (b, a, force.map(|v| -v), on_b)]
                {
                    let sum = &mut sums[own.bar];
                    let arm = minus(own.place, centers[own.bar]);
                    sum.0 = plus(sum.0, force);
                    let twist = plus(turned(own.moment, field), turned(arm, force));
                    sum.1 = plus(sum.1, twist);
                    sum.2 += steep;
                    sum.3 += norm(own.moment) * norm(field) + norm(arm).powi(2) * steep;
                    if moves(other.bar) {
                        calls[own.bar] = plus(calls[own.bar], force);
                    }
                }
            }
        }
        for ((bar, sum), call) in bars.iter().zip(&mut sums).zip(calls) {
            let body = &bodies[bar.body];
            let weight = 0.02 * 9.81 / f64::from(body.inv_mass.max(1e-9));
            if body.is_kinematic() || body.sleeping && norm(call) < weight {
                *sum = ([0.0; 3], [0.0; 3], 0.0, 0.0);
            }
        }
        sums
    }

    /// Moves the world by one step. Strong magnets that are close need several smaller ones.
    pub(super) fn step_world(&mut self, dt: f32) {
        if self.cast.magnets.is_empty() {
            return self.world.step(dt);
        }
        let substeps = self.world.state.config.substeps;
        let mut pulls = self.pulls_on_magnets(dt);
        let bodies = &self.world.state.rigid_bodies;
        let swing = |(bar, pull): (&Bar, &(Wide, Wide, f64, f64))| {
            let body = &bodies[bar.body];
            let inertia = body.inv_inertia_world();
            let lightest = [0, 4, 8]
                .map(|k| inertia[k])
                .into_iter()
                .fold(0.0, f32::max);
            let quick = pull.2 * f64::from(body.inv_mass);
            quick.max(pull.3 * f64::from(lightest)).sqrt() * f64::from(dt)
        };
        let most = self.cast.magnets.iter().zip(&pulls).map(swing);
        let most = most.fold(0.0, f64::max);
        let parts = ((most / SWING).ceil() as u32).clamp(1, MOST_PARTS);
        self.world.state.config.substeps = substeps.div_ceil(parts);
        for _ in 0..parts {
            let dt = dt / parts as f32;
            if parts > 1 {
                pulls = self.pulls_on_magnets(dt);
            }
            for (bar, (force, torque, steep, twists)) in self.cast.magnets.iter().zip(&pulls) {
                if norm(*force) + norm(*torque) == 0.0 {
                    continue;
                }
                let body = &mut self.world.state.rigid_bodies[bar.body];
                body.wake();
                let inertia = body.inv_inertia_world();
                let lightest = [0, 4, 8]
                    .map(|k| inertia[k])
                    .into_iter()
                    .fold(0.0, f32::max);
                // Where even the smaller step is too long, this is the push of an implicit one.
                let square = f64::from(dt * dt);
                let slow = |stiffness: f64, light: f32| {
                    let over = stiffness * f64::from(light) * square / (SWING * SWING);
                    1.0 / over.max(1.0)
                };
                let push = force.map(|v| v * slow(*steep, body.inv_mass));
                let twist = torque.map(|v| v * slow(*twists, lightest));
                body.force = add(body.force, narrow(push));
                body.torque = add(body.torque, narrow(twist));
            }
            self.world.step(dt);
        }
        self.world.state.config.substeps = substeps;
    }

    /// Newtons with which all others pull at an object, and the field in its middle in teslas.
    pub(super) fn magnetism(&self, id: u32) -> Option<(f32, f32)> {
        let actor = self.cast.actor(id)?;
        let own = |bar: &&Bar| actor.parts.iter().any(|p| p.body == bar.body);
        let bar = self.cast.magnets.iter().position(|b| own(&b))?;
        let dipoles = self.dipoles(0.0);
        let body = &self.world.state.rigid_bodies[self.cast.magnets[bar].body];
        let mut force = [0.0; 3];
        for a in dipoles.iter().filter(|d| d.bar == bar) {
            for b in dipoles.iter().filter(|d| d.bar != bar) {
                let closest = 0.9 * 0.5 * (a.width + b.width);
                let offset = minus(a.place, b.place);
                force = plus(force, dipole_force(a.moment, b.moment, offset, closest));
            }
        }
        let field = field_at(&dipoles, wide(body.x), bar);
        Some((norm(force) as f32, norm(field) as f32))
    }

    /// Lines of the field, from the north poles in red to the south poles in blue.
    pub(super) fn draw_field(&self, ink: &mut Ink<'_>) {
        const LINES: usize = 72;
        let dipoles = self.dipoles(0.0);
        let magnets = self.cast.magnets.iter().enumerate();
        let magnets: Vec<_> = magnets
            .filter_map(|(i, bar)| Some((i, bar, bar.moment?)))
            .collect();
        if magnets.is_empty() {
            return;
        }
        let each = (LINES / magnets.len()).clamp(4, 24);
        let near = |place: Wide| {
            let gap = |d: &Dipole| norm(minus(place, d.place)) - 0.5 * d.width;
            dipoles.iter().map(gap).fold(f64::MAX, f64::min)
        };
        for (_, bar, moment) in &magnets {
            let body = &self.world.state.rigid_bodies[bar.body];
            let place = Place::of_body(body);
            let Some(north) = unit(*moment) else {
                continue;
            };
            let ahead = bar
                .grains
                .iter()
                .map(|g| crate::viewport::math::dot(*g, north));
            let ahead = ahead.fold(f32::MIN, f32::max);
            let width = bar.volume.cbrt() as f32;
            let (u, v) = beside(north);
            let reach = bar.grains.iter().map(|g| {
                let flat = sub(*g, scale(north, crate::viewport::math::dot(*g, north)));
                length(flat)
            });
            let reach = reach.fold(0.0, f32::max) + 0.4 * width;
            for k in 0..each {
                // The golden angle spreads the starts evenly over the pole.
                let (sin, cos) = (2.399_963 * k as f32).sin_cos();
                let far = reach * ((k as f32 + 0.5) / each as f32).sqrt();
                let side = add(scale(u, far * cos), scale(v, far * sin));
                let start = add(scale(north, ahead + 0.55 * width), side);
                let start = wide(place.apply(start));
                let step = |at: Wide| {
                    let gap = near(at);
                    (gap > 0.02 * f64::from(width)).then(|| (0.3 * gap).max(0.1 * f64::from(width)))
                };
                let field = |at: Wide| field_at(&dipoles, at, usize::MAX);
                let line = trace(field, start, step, 60);
                let last = (line.len().max(2) - 1) as f32;
                for (i, ends) in line.windows(2).enumerate() {
                    let t = i as f32 / last;
                    let color = add(scale(RED, 1.0 - t), scale(BLUE, t));
                    ink.line(narrow(ends[0]), narrow(ends[1]), color, 0.9);
                }
            }
        }
    }
}
