//! Questions about a world: rays, sweeps, overlaps and boxes.

use crate::body::{CollisionShape, RigidBody, WorldShape};
use crate::math_util::{V3, add, cross, dot, len, mul_add, neg, normalize_or, sub};
use crate::pipeline::{collide_parts, overlaps};
use crate::world::PhysicsWorld;
use collision::{Aabb, ConvexHull, Manifold, Motion, ray_triangle, sweep};

/// Which bodies a query looks at. The default is every body that is not a sensor.
#[derive(Clone, Copy, Debug)]
pub struct Filter<'a> {
    /// Groups that the query looks for, see [`RigidBody::groups`].
    pub groups: u32,
    /// Bodies that it looks through, usually the one that asks.
    pub skip: &'a [usize],
    /// Whether it also finds sensors.
    pub sensors: bool,
}

impl Default for Filter<'_> {
    fn default() -> Self {
        Self {
            groups: u32::MAX,
            skip: &[],
            sensors: false,
        }
    }
}

impl<'a> Filter<'a> {
    /// Every solid body except these.
    #[must_use]
    pub fn without(skip: &'a [usize]) -> Self {
        Self {
            skip,
            ..Self::default()
        }
    }

    fn lets(&self, index: usize, body: &RigidBody) -> bool {
        body.groups & self.groups != 0
            && (self.sensors || !body.sensor)
            && !self.skip.contains(&index)
    }
}

/// What a ray or a moving shape meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QueryHit {
    /// Index of the body.
    pub body: usize,
    /// Part of the way, from 0 to 1.
    pub fraction: f32,
    /// World-space point of the contact.
    pub point: [f32; 3],
    /// Unit normal of the surface that was hit.
    pub normal: [f32; 3],
    /// Overlap at the start of the way.
    pub depth: f32,
}

/// Where a ray or a moving shape meets the surface of a soft body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftHit {
    /// Index of the soft body.
    pub body: usize,
    /// Numbers of the three particles around the point.
    pub particles: [usize; 3],
    /// Part of the way, from 0 to 1.
    pub fraction: f32,
    /// World-space point of the contact.
    pub point: [f32; 3],
    /// Unit normal of the surface.
    pub normal: [f32; 3],
}

/// Whether a segment touches a box, allowing for a box that moves along it.
fn meets(bounds: &Aabb, from: V3, way: V3) -> bool {
    let (mut enter, mut leave) = (0.0_f32, 1.0_f32);
    for k in 0..3 {
        if way[k] == 0.0 {
            if from[k] < bounds.min[k] || from[k] > bounds.max[k] {
                return false;
            }
        } else {
            let (a, b) = (
                (bounds.min[k] - from[k]) / way[k],
                (bounds.max[k] - from[k]) / way[k],
            );
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
        }
    }
    enter <= leave
}

fn earlier(a: &QueryHit, b: &QueryHit) -> std::cmp::Ordering {
    let order = a.fraction.total_cmp(&b.fraction);
    order.then(b.depth.total_cmp(&a.depth))
}

/// The box around everything that a shape touches on its way.
fn way_box(bounds: Aabb, motion: &Motion) -> Aabb {
    let start = if motion.turn == [0.0; 3] {
        bounds
    } else {
        let far = [bounds.min, bounds.max].map(|p| sub(p, motion.center).map(f32::abs));
        let r = len([0, 1, 2].map(|k| far[0][k].max(far[1][k])));
        Aabb::new(motion.center.map(|c| c - r), motion.center.map(|c| c + r))
    };
    let slide = motion.slide;
    Aabb::new(
        [0, 1, 2].map(|k| start.min[k] + slide[k].min(0.0)),
        [0, 1, 2].map(|k| start.max[k] + slide[k].max(0.0)),
    )
}

impl PhysicsWorld {
    fn shapes(&self, filter: Filter<'_>) -> impl Iterator<Item = (usize, WorldShape)> {
        let bodies = self.state.rigid_bodies.iter().enumerate();
        bodies
            .filter(move |(i, b)| filter.lets(*i, b))
            .map(|(i, b)| (i, b.world_shape()))
    }

    /// Everything that the segment from `origin` to `origin + way` passes, the closest first.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics::{Filter, PhysicsWorld};
    /// let mut world = PhysicsWorld::new();
    /// for x in [2.0, 5.0] {
    ///     world.add_box([x, 0.0, 0.0], [0.5; 3], 1.0);
    /// }
    /// let hits = world.ray_cast_all([0.0; 3], [10.0, 0.0, 0.0], Filter::default());
    /// assert_eq!(hits.len(), 2);
    /// assert!((hits[0].fraction - 0.15).abs() < 1e-6 && hits[0].normal == [-1.0, 0.0, 0.0]);
    /// ```
    #[must_use]
    pub fn ray_cast_all(
        &self,
        origin: [f32; 3],
        way: [f32; 3],
        filter: Filter<'_>,
    ) -> Vec<QueryHit> {
        let hit = |(body, shape): (usize, WorldShape)| {
            if shape.aabb().is_some_and(|b| !meets(&b, origin, way)) {
                return None;
            }
            let fraction = shape.ray_intersect(origin, way).filter(|t| *t <= 1.0)?;
            let point = mul_add(origin, way, fraction);
            let normal = match &shape {
                WorldShape::Mesh(mesh) => mesh.ray_intersect(&origin, &way)?.1,
                _ => shape.closest(point).1,
            };
            Some(QueryHit {
                body,
                fraction,
                point,
                normal,
                depth: 0.0,
            })
        };
        let mut hits: Vec<QueryHit> = self.shapes(filter).filter_map(hit).collect();
        hits.sort_by(earlier);
        hits
    }

    /// The first thing that the segment from `origin` to `origin + way` meets.
    #[must_use]
    pub fn ray_cast(
        &self,
        origin: [f32; 3],
        way: [f32; 3],
        filter: Filter<'_>,
    ) -> Option<QueryHit> {
        self.ray_cast_all(origin, way, filter).into_iter().next()
    }

    /// Moves a shape along `way` without turning it, and returns the first thing it meets.
    ///
    /// # Examples
    ///
    /// ```
    /// use physics::{CollisionShape, Filter, PhysicsWorld};
    /// let mut world = PhysicsWorld::new();
    /// world.add_ground(0.0);
    /// let ball = CollisionShape::Sphere { radius: 0.5 };
    /// let place = ([0.0, 3.0, 0.0], [1.0, 0.0, 0.0, 0.0]);
    /// let hit = world.shape_cast(&ball, place, [0.0, -5.0, 0.0], Filter::default());
    /// assert!((hit.unwrap().fraction - 0.5).abs() < 1e-3);
    /// ```
    #[must_use]
    pub fn shape_cast(
        &self,
        shape: &CollisionShape,
        (x, q): ([f32; 3], [f32; 4]),
        way: [f32; 3],
        filter: Filter<'_>,
    ) -> Option<QueryHit> {
        self.sweep(&WorldShape::new(shape, x, &q), &Motion::slide(way), filter)
    }

    /// Moves a shape that may also turn, and returns the first thing it meets.
    #[must_use]
    pub fn sweep(
        &self,
        shape: &WorldShape,
        motion: &Motion,
        filter: Filter<'_>,
    ) -> Option<QueryHit> {
        let way = way_box(shape.aabb()?, motion);
        let hit = |(body, target): (usize, WorldShape)| {
            if target.aabb().is_some_and(|b| !b.intersects(&way)) {
                return None;
            }
            let hit = shape.sweep(motion, &target)?;
            Some(QueryHit {
                body,
                fraction: hit.fraction,
                point: hit.point,
                normal: hit.normal,
                depth: hit.depth,
            })
        };
        self.shapes(filter).filter_map(hit).min_by(earlier)
    }

    /// Bodies that overlap a shape.
    #[must_use]
    pub fn overlap(&self, shape: &WorldShape, filter: Filter<'_>) -> Vec<usize> {
        let near = shape.aabb();
        self.shapes(filter)
            .filter(|(_, other)| match (&near, other.aabb()) {
                (Some(a), Some(b)) => a.intersects(&b),
                _ => true,
            })
            .filter(|(_, other)| overlaps(shape, other))
            .map(|(i, _)| i)
            .collect()
    }

    /// Bodies whose bounding box overlaps `bounds`. This is only the rough first test, so it is
    /// fast and may name bodies that do not touch the box.
    #[must_use]
    pub fn overlap_box(&self, bounds: &Aabb, filter: Filter<'_>) -> Vec<usize> {
        self.shapes(filter)
            .filter(|(_, s)| s.aabb().is_none_or(|b| b.intersects(bounds)))
            .map(|(i, _)| i)
            .collect()
    }

    /// Calls `found` with each contact of a shape that is at most `margin` away from a body. The
    /// normals point out of the shape.
    pub fn contacts_of(
        &self,
        shape: &WorldShape,
        margin: f32,
        filter: Filter<'_>,
        found: &mut dyn FnMut(usize, &Manifold),
    ) {
        for (i, other) in self.shapes(filter) {
            collide_parts(shape, &other, margin, &mut |m| found(i, m));
        }
    }

    /// The first point where the segment from `origin` to `origin + way` enters a soft body.
    #[must_use]
    pub fn ray_cast_soft(&self, origin: [f32; 3], way: [f32; 3]) -> Option<SoftHit> {
        self.soft_hits(|corners, normal| {
            if dot(normal, way) >= 0.0 {
                return None;
            }
            let [a, b, c] = corners;
            let t = ray_triangle(&origin, &way, &a, &b, &c).filter(|t| *t <= 1.0)?;
            Some((t, mul_add(origin, way, t), normal))
        })
    }

    /// The first point where a convex shape meets the surface of a soft body.
    ///
    /// Returns `None` also for a shape that is not [`convex`](WorldShape::convex).
    #[must_use]
    pub fn sweep_soft(&self, shape: &WorldShape, motion: &Motion) -> Option<SoftHit> {
        let (solid, way) = (shape.convex()?, way_box(shape.aabb()?, motion));
        self.soft_hits(|corners, _| {
            let low = [0, 1, 2].map(|k| corners.iter().map(|p| p[k]).fold(f32::INFINITY, f32::min));
            let high = [0, 1, 2].map(|k| {
                corners
                    .iter()
                    .map(|p| p[k])
                    .fold(f32::NEG_INFINITY, f32::max)
            });
            if !Aabb::new(low, high).intersects(&way) {
                return None;
            }
            let hit = sweep(&solid, motion, &ConvexHull::new(&corners))?;
            Some((hit.fraction, hit.point, hit.normal))
        })
    }

    fn soft_hits(&self, test: impl Fn([V3; 3], V3) -> Option<(f32, V3, V3)>) -> Option<SoftHit> {
        let mut best: Option<SoftHit> = None;
        for (body, soft) in self.state.soft_bodies.iter().enumerate() {
            for t in soft.mesh.surface() {
                let particles = t.map(|v| soft.particle_offset + v);
                let corners = particles.map(|i| self.state.particles[i].x);
                let [a, b, c] = corners;
                let normal = normalize_or(cross(sub(b, a), sub(c, a)), [0.0; 3]);
                if let Some((fraction, point, normal)) = test(corners, normal)
                    && best.is_none_or(|b| fraction < b.fraction)
                {
                    best = Some(SoftHit {
                        body,
                        particles,
                        fraction,
                        point,
                        normal,
                    });
                }
            }
        }
        best
    }

    /// How a body moves in the next `dt` seconds if nothing stops it.
    #[must_use]
    pub fn free_motion(&self, body: usize, dt: f32) -> Motion {
        let b = &self.state.rigid_bodies[body];
        Motion {
            slide: b.v.map(|c| c * dt),
            turn: b.omega.map(|c| c * dt),
            center: b.x,
        }
    }

    /// Pushes everything away from `center`, with an impulse that fades to zero at `radius`.
    ///
    /// Returns how many bodies it reached.
    pub fn explode(&mut self, center: [f32; 3], radius: f32, impulse: f32) -> usize {
        let ball = WorldShape::Sphere(collision::Sphere::new(center, radius));
        let near = self.overlap(&ball, Filter::default());
        let mut reached = 0;
        for i in near {
            let b = &mut self.state.rigid_bodies[i];
            if b.is_kinematic() {
                continue;
            }
            let (distance, normal) = b.world_shape().closest(center);
            let point = mul_add(center, normal, -distance);
            let away = normalize_or(sub(b.x, center), neg(normal));
            let share = (1.0 - distance.max(0.0) / radius).clamp(0.0, 1.0);
            b.apply_impulse(away.map(|c| c * impulse * share), add(point, [0.0; 3]));
            reached += 1;
        }
        reached
    }
}
