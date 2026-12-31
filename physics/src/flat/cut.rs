//! Cuts along a line, all the way or only a part of it.
//!
//! The blade is a thin slab. What it covers is taken out of the outline, and then the loose parts
//! are counted: one part is a body with a slit, more parts are more bodies. So two slits that
//! meet separate a body too.

use super::FlatError;
use super::body::{Body, Geometry};
use super::manifold::gap;
use super::math::{Bounds, Place, Vec2, turning};
use super::polygon::{Rings, chords, outline, segments_cross, subtract};
use super::region::shape_of;
use super::shape::Shape;
use super::soft;
use super::world::World;
use mathlib::DisjointSet;
use std::sync::Arc;

/// Narrowest cut through a body of 1 m, in meters.
const THIN: f32 = 1e-4;
/// Narrowest slit in a body of 1 m that stays in one piece.
const SLIT: f32 = 0.01;

/// A straight cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blade {
    /// Where the blade starts. It goes into a body from this side.
    pub from: Vec2,
    /// Where it ends. A body that it reaches is cut as deep as `depth` says.
    pub to: Vec2,
    /// Share of the way through the body, from 0 to 1. 1 is a complete cut.
    pub depth: f32,
    /// Width of what the blade takes away, in meters. 0 for as little as possible.
    pub kerf: f32,
}

impl Blade {
    /// A complete cut without a gap.
    pub fn through(from: Vec2, to: Vec2) -> Self {
        Self {
            from,
            to,
            depth: 1.0,
            kerf: 0.0,
        }
    }
}

/// What a blade may touch. Everything else stays whole.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Targets {
    /// Numbers of bodies.
    pub bodies: Vec<usize>,
    /// Numbers of joints.
    pub joints: Vec<usize>,
    /// Numbers of soft bodies.
    pub softs: Vec<usize>,
}

/// A body that was cut.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyCut {
    /// Its number.
    pub body: usize,
    /// Numbers of its pieces. The first one is `body` itself. With one piece, the body has a slit.
    pub pieces: Vec<usize>,
}

/// A soft body that was cut.
#[derive(Clone, Debug, PartialEq)]
pub struct SoftCut {
    /// Its number.
    pub soft: usize,
    /// Numbers of its pieces. The first one is `soft` itself.
    pub pieces: Vec<usize>,
}

/// What a cut did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cut {
    /// Bodies.
    pub bodies: Vec<BodyCut>,
    /// Soft bodies.
    pub softs: Vec<SoftCut>,
    /// Springs, ropes and rods that snapped.
    pub joints: Vec<usize>,
}

impl Cut {
    /// Whether the blade touched nothing.
    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty() && self.softs.is_empty() && self.joints.is_empty()
    }
}

/// The part of a line that the blade goes through, from all lengths at which the line is inside of
/// a body. `length` is the length of the blade. Returns the start and the end of the slab.
fn slab(chords: &[[f32; 2]], length: f32, depth: f32) -> Option<[f32; 2]> {
    let first = chords.iter().position(|c| c[1] > 0.0 && c[0] < length)?;
    let last = chords.iter().rposition(|c| c[1] > 0.0 && c[0] < length)?;
    let [enter, leave] = [chords[first][0], chords[last][1]];
    let size = leave - enter;
    // Starts and ends in the air, but not in a neighbor of the same body.
    let before = first
        .checked_sub(1)
        .map_or(size, |i| 0.5 * (enter - chords[i][1]));
    let after = chords.get(last + 1).map_or(size, |c| 0.5 * (c[0] - leave));
    let end = if depth >= 1.0 {
        leave + after.min(size)
    } else {
        enter + depth * size
    };
    Some([enter - before.min(size), end])
}

/// Outlines of the pieces of a shape, or `None` if the blade misses it.
fn cut_shapes(
    shapes: &[Shape],
    from: Vec2,
    to: Vec2,
    depth: f32,
    kerf: f32,
) -> Result<Option<Vec<Vec<Shape>>>, FlatError> {
    let along = (to - from).unit();
    let length = (to - from).length();
    let outlines: Vec<Rings> = shapes.iter().map(Shape::rings).collect();
    let ways = || outlines.iter().flat_map(|r| &r[0]).map(|&p| along.dot(p));
    let size = ways().fold(f32::NEG_INFINITY, f32::max) - ways().fold(f32::INFINITY, f32::min);
    let through = depth >= 1.0;
    let half = 0.5 * kerf.max(if through { THIN } else { SLIT } * size);
    // Three lines side by side also find the body around an older slit on the same line.
    let mut all: Vec<[f32; 2]> = [-1.5, 0.0, 1.5]
        .into_iter()
        .map(|side| from + along.left() * (side * half))
        .flat_map(|from| outlines.iter().map(move |rings| (rings, from)))
        .flat_map(|(rings, from)| chords(rings, from, along))
        .collect();
    all.sort_by(|a, b| a[0].total_cmp(&b[0]));
    // Joins what overlaps, because shapes of one body often do.
    let mut inside: Vec<[f32; 2]> = Vec::new();
    for chord in all {
        match inside.last_mut() {
            Some(last) if chord[0] <= last[1] => last[1] = last[1].max(chord[1]),
            _ => inside.push(chord),
        }
    }
    let Some([start, end]) = slab(&inside, length, depth) else {
        return Ok(None);
    };
    // The end of a slit is a tip.
    let tip = if through { half } else { half * 3.0 };
    let blade = |k: u32| {
        let grow = 1.0 + 0.02 * f64::from(k);
        let [fx, fy, ax, ay] = [from.x, from.y, along.x, along.y].map(f64::from);
        let at = |t: f64, side: f64| {
            let side = side * f64::from(half) * grow;
            [fx + ax * t - ay * side, fy + ay * t + ax * side]
        };
        let nudge = 1e-3 * f64::from(k) * f64::from(half);
        let (start, end) = (f64::from(start) - nudge, f64::from(end) + nudge);
        let shoulder = (end - f64::from(tip)).max(start + 0.5 * (end - start));
        vec![
            at(start, -1.0),
            at(shoulder, -1.0),
            at(end, 0.0),
            at(shoulder, 1.0),
            at(start, 1.0),
        ]
    };

    // Each piece remembers from which shape it came.
    let mut pieces: Vec<(usize, Shape)> = Vec::new();
    let mut touched = false;
    for (i, (shape, rings)) in shapes.iter().zip(&outlines).enumerate() {
        let parts = subtract(rings, blade)?;
        if parts.len() == 1 && parts[0] == *rings {
            // Untouched shapes stay round.
            pieces.push((i, shape.clone()));
        } else {
            touched = true;
            pieces.extend(parts.into_iter().map(|rings| (i, shape_of(rings))));
        }
    }
    if !touched || pieces.is_empty() {
        return Ok(None);
    }
    Ok(Some(in_groups(pieces, size)))
}

/// Shapes that belong to one body: parts of different shapes of the old one that still touch.
fn in_groups(pieces: Vec<(usize, Shape)>, size: f32) -> Vec<Vec<Shape>> {
    let parts: Vec<_> = pieces.iter().map(|(_, s)| s.parts(Vec2::ZERO)).collect();
    let mut sets = DisjointSet::new(pieces.len());
    for i in 0..pieces.len() {
        for j in 0..i {
            let near = pieces[i].0 != pieces[j].0
                && parts[i].iter().any(|p| {
                    let gaps = parts[j].iter().map(|q| gap(p, q, Place::default()));
                    gaps.fold(f32::INFINITY, f32::min) < 0.5 * THIN * size
                });
            if near {
                sets.union(i, j);
            }
        }
    }
    let mut roots: Vec<usize> = Vec::new();
    let mut groups: Vec<Vec<Shape>> = Vec::new();
    for (i, (_, shape)) in pieces.into_iter().enumerate() {
        let root = sets.find(i);
        match roots.iter().position(|&r| r == root) {
            Some(k) => groups[k].push(shape),
            None => {
                roots.push(root);
                groups.push(vec![shape]);
            }
        }
    }
    groups
}

impl World {
    /// Cuts everything on a line, or only some targets. Pieces go on with the speed that their
    /// material had. A joint stays with the piece at its anchor, and springs, ropes and rods that
    /// cross the line snap.
    pub fn cut(&mut self, blade: &Blade, only: Option<&Targets>) -> Result<Cut, FlatError> {
        let line = blade.to - blade.from;
        let numbers = blade.from.is_finite() && blade.to.is_finite() && blade.kerf.is_finite();
        if !numbers || line.length() < 1e-6 || !(blade.depth > 0.0 && blade.depth <= 1.0) {
            return Err(FlatError::BadBlade);
        }
        let mut done = Cut::default();
        for i in 0..self.joints.len() {
            let hit = only.is_none_or(|t| t.joints.contains(&i));
            if hit && self.joints[i].is_line() && !self.joints[i].broken {
                let [a, b] = self.anchors(i);
                if segments_cross(blade.from, blade.to, a, b) {
                    self.joints[i].broken = true;
                    let joint = &self.joints[i];
                    for body in joint.a.into_iter().chain([joint.b]) {
                        self.bodies[body].wake();
                    }
                    done.joints.push(i);
                }
            }
        }
        for i in 0..self.bodies.len() {
            if !self.bodies[i].present || only.is_some_and(|t| !t.bodies.contains(&i)) {
                continue;
            }
            let frame = self.bodies[i].frame();
            let (from, to) = (frame.undo(blade.from), frame.undo(blade.to));
            let shapes = &self.bodies[i].geometry.shapes;
            let Some(groups) = cut_shapes(shapes, from, to, blade.depth, blade.kerf)? else {
                continue;
            };
            let geometries = groups
                .into_iter()
                .map(|shapes| Geometry::from_checked(shapes).map(Arc::new))
                .collect::<Result<Vec<_>, _>>()?;
            done.bodies.push(self.replace(i, geometries));
        }
        self.cut_softs(blade, only, &mut done);
        Ok(done)
    }

    /// Takes everything inside of an outline out of bodies, like a cookie cutter. A body that would
    /// be gone stays as it is.
    pub fn cut_out(&mut self, border: &[Vec2], only: &[usize]) -> Result<Cut, FlatError> {
        let around = Bounds::of(outline(border)?);
        let mut done = Cut::default();
        for &i in only {
            let body = self.bodies.get(i).filter(|b| b.present);
            let body = body.ok_or(FlatError::NoBody(i))?;
            if !body.bounds().touches(around) {
                continue;
            }
            let frame = body.frame();
            let border: Vec<Vec2> = border.iter().map(|&p| frame.undo(p)).collect();
            let shapes = &body.geometry.shapes;
            let mut pieces: Vec<(usize, Shape)> = Vec::new();
            for (k, shape) in shapes.iter().enumerate() {
                pieces.extend(shape.without(&border)?.into_iter().map(|s| (k, s)));
            }
            let same = pieces.iter().map(|(_, s)| s).eq(shapes);
            if !same && !pieces.is_empty() {
                let groups = in_groups(pieces, body.geometry.reach);
                done.bodies.push(self.split(i, groups)?);
            }
        }
        Ok(done)
    }

    /// Puts bodies made of these shapes, which are given in the frame of the body, in its place.
    pub fn split(&mut self, body: usize, pieces: Vec<Vec<Shape>>) -> Result<BodyCut, FlatError> {
        if !self.bodies.get(body).is_some_and(|b| b.present) {
            return Err(FlatError::NoBody(body));
        }
        let geometries = pieces
            .into_iter()
            .map(|shapes| Geometry::new(shapes).map(Arc::new))
            .collect::<Result<Vec<_>, _>>()?;
        if geometries.is_empty() {
            return Err(FlatError::Empty);
        }
        Ok(self.replace(body, geometries))
    }

    /// Puts pieces in the place of a body.
    fn replace(&mut self, body: usize, geometries: Vec<Arc<Geometry>>) -> BodyCut {
        self.wake_neighbors(body);
        self.contacts.retain(|c| c.a != body && c.b != body);
        let old = self.bodies[body].clone();
        let frame = old.frame();
        let mut pieces = Vec::with_capacity(geometries.len());
        for geometry in geometries {
            let position = frame.apply(geometry.center);
            let piece = Body {
                position,
                velocity: old.velocity + turning(old.spin, position - old.position),
                awake: true,
                still: 0.0,
                geometry,
                ..old.clone()
            };
            if pieces.is_empty() {
                self.bodies[body] = piece;
                pieces.push(body);
            } else {
                self.bodies.push(piece);
                pieces.push(self.bodies.len() - 1);
            }
        }
        for joint in self.joints.iter_mut().filter(|j| !j.broken) {
            for first in [true, false] {
                let (owner, anchor) = if first {
                    (joint.a, joint.local_a)
                } else {
                    (Some(joint.b), joint.local_b)
                };
                if owner != Some(body) {
                    continue;
                }
                let at = anchor + old.geometry.center;
                let distance = |i: usize| {
                    let shapes = &self.bodies[i].geometry.shapes;
                    let all = shapes.iter().map(|s| s.distance(at));
                    all.fold(f32::INFINITY, f32::min)
                };
                let nearest = pieces
                    .iter()
                    .copied()
                    .min_by(|&i, &j| distance(i).total_cmp(&distance(j)))
                    .unwrap_or(body);
                let local = at - self.bodies[nearest].geometry.center;
                if first {
                    (joint.a, joint.local_a) = (Some(nearest), local);
                } else {
                    (joint.b, joint.local_b) = (nearest, local);
                }
            }
        }
        BodyCut { body, pieces }
    }

    fn cut_softs(&mut self, blade: &Blade, only: Option<&Targets>, done: &mut Cut) {
        let along = (blade.to - blade.from).unit();
        let length = (blade.to - blade.from).length();
        for i in 0..self.grains.softs.len() {
            if only.is_some_and(|t| !t.softs.contains(&i)) {
                continue;
            }
            let grains = &self.grains;
            let Some(chord) = grains.softs[i].reach(&grains.position, blade.from, along) else {
                continue;
            };
            let Some(range) = slab(&[chord], length, blade.depth) else {
                continue;
            };
            let cut = soft::cut(
                &grains.softs[i],
                &grains.position,
                blade.from,
                along,
                range,
                grains.len(),
            );
            if let Some((nodes, pieces)) = cut {
                let pieces = self.grains.replace(i, &nodes, pieces);
                done.softs.push(SoftCut { soft: i, pieces });
            }
        }
    }
}
