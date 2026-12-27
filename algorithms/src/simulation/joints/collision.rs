//! The bodies of a machine feel each other and the floor.
//!
//! There are few bodies, so each step looks at all pairs. The ball around a body sorts out most of
//! them. A crowd needs a tree of boxes or a grid instead.

use super::{Machine, add, dot, length, scale, sub};
use crate::simulation::capsules::{Capsule, closest};

/// How fast bodies that overlap from the start are moved apart, in meters per second. Faster, and
/// they would shoot away from each other.
const CALM: f64 = 0.5;

impl Machine {
    /// Ignores all pairs of bodies that overlap now.
    ///
    /// Shapes are simpler than what they stand for. So parts that lie close to each other often
    /// overlap from the start, and would push all the time.
    pub fn ignore_overlaps(&mut self) {
        let mut found = self.pairs_with_shapes();
        found.retain(|pair| self.overlap(*pair) > 0.0);
        self.ignored.extend(found);
    }

    /// The pairs of bodies that push each other apart when they touch.
    #[must_use]
    pub fn pairs(&self) -> Vec<[usize; 2]> {
        if self.self_collision {
            self.pairs_with_shapes()
        } else {
            Vec::new()
        }
    }

    /// The deepest overlap of two bodies in meters, whether they feel each other or not. Bodies that
    /// share a joint and ignored pairs do not count.
    #[must_use]
    pub fn deepest_overlap(&self) -> f64 {
        let pairs = self.pairs_with_shapes().into_iter();
        pairs.map(|pair| self.overlap(pair)).fold(0.0, f64::max)
    }

    /// All pairs that could touch: both have a shape, one can move, and nothing connects them.
    fn pairs_with_shapes(&self) -> Vec<[usize; 2]> {
        let joined = self.joints.iter().map(|joint| joint.bodies);
        let mut skipped: Vec<_> = joined
            .chain(self.ignored.iter().copied())
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        skipped.sort_unstable();
        let mut pairs = Vec::new();
        for b in 1..self.bodies.len() {
            for a in 0..b {
                let two = [&self.bodies[a], &self.bodies[b]];
                if two.iter().all(|body| body.shape.is_some())
                    && two.iter().any(|body| body.inverse_mass > 0.0)
                    && skipped.binary_search(&[a, b]).is_err()
                {
                    pairs.push([a, b]);
                }
            }
        }
        pairs
    }

    /// The shape of a body in the world, now or at the start of the small step.
    fn shape(&self, body: usize, old: bool) -> Option<Capsule> {
        let mut body = self.bodies[body];
        if old {
            (body.position, body.orientation) = (body.old_position, body.old_orientation);
        }
        body.shape.map(|shape| Capsule {
            ends: shape.ends.map(|end| body.to_world(end)),
            radius: shape.radius,
        })
    }

    fn overlap(&self, pair: [usize; 2]) -> f64 {
        match pair.map(|i| self.shape(i, false)) {
            [Some(a), Some(b)] => a.radius + b.radius - closest(a.ends, b.ends).distance,
            _ => 0.0,
        }
    }

    /// Pushes two bodies apart if they overlap, and slows down how they rub along each other.
    pub(super) fn push_apart(&mut self, pair: [usize; 2], step: f64) {
        let [Some(a), Some(b)] = pair.map(|i| self.shape(i, false)) else {
            return;
        };
        let reach = a.radius + b.radius;
        // The balls around both bodies, which are far apart for most pairs.
        let middle = |c: &Capsule| scale(add(c.ends[0], c.ends[1]), 0.5);
        let half = |c: &Capsule| 0.5 * length(sub(c.ends[1], c.ends[0]));
        if length(sub(middle(&b), middle(&a))) > reach + half(&a) + half(&b) {
            return;
        }
        let near = closest(a.ends, b.ends);
        let depth = reach - near.distance;
        if depth <= 0.0 || near.distance == 0.0 {
            return;
        }
        // What overlapped before this small step goes away slowly. The free motion counts, too.
        // Otherwise each small step would make the bodies faster.
        let before = match pair.map(|i| self.shape(i, true)) {
            [Some(a), Some(b)] => reach - closest(a.ends, b.ends).distance,
            _ => 0.0,
        };
        let depth = depth - (before - CALM * step).max(0.0);
        if depth <= 0.0 {
            return;
        }

        let [p, q] = near.places;
        let normal = scale(sub(q, p), 1.0 / near.distance);
        let places = [
            add(p, scale(normal, a.radius)),
            sub(q, scale(normal, b.radius)),
        ];
        // An overlap is a gap in the other direction, so the push of a joint closes it.
        let gap = scale(normal, -depth);
        let push = self.pull_along(pair, places, gap, 0.0, f64::INFINITY);

        let moved = [0, 1].map(|k| self.moved(pair[k], places[k]));
        let slip = sub(moved[1], moved[0]);
        let slip = sub(slip, scale(normal, dot(slip, normal)));
        self.pull_along(pair, places, slip, 0.0, self.friction * push);
    }

    /// How far a place on a body has moved in this small step.
    fn moved(&self, body: usize, place: [f64; 3]) -> [f64; 3] {
        let mut old = self.bodies[body];
        let point = old.to_local(place);
        (old.position, old.orientation) = (old.old_position, old.old_orientation);
        sub(place, old.to_world(point))
    }

    /// Pushes both ends of all bodies up to the floor, with friction.
    pub(super) fn push_out_of_floor(&mut self) {
        let Some(floor) = self.floor else {
            return;
        };
        let up = [0.0, 1.0, 0.0];
        for i in 0..self.bodies.len() {
            if self.bodies[i].inverse_mass == 0.0 {
                continue;
            }
            for k in 0..2 {
                let Some(shape) = self.shape(i, false) else {
                    break;
                };
                let place = sub(shape.ends[k], scale(up, shape.radius));
                let depth = floor - place[1];
                if depth <= 0.0 {
                    continue;
                }
                let push = depth / self.bodies[i].give(place, up);
                self.bodies[i].push(place, scale(up, push));
                let [x, _, z] = self.moved(i, place);
                let slip = length([x, 0.0, z]);
                if slip > 0.0 {
                    let against = [-x / slip, 0.0, -z / slip];
                    let stop = slip / self.bodies[i].give(place, against);
                    let stop = stop.min(self.friction * push);
                    self.bodies[i].push(place, scale(against, stop));
                }
            }
        }
    }
}
