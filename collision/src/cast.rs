//! Sweep tests: how far a convex shape can move before it hits another one.
//!
//! This is conservative advancement. GJK gives the gap between the shapes and the direction in
//! which they are closest. A plane across that direction separates them, so the shape can at least
//! go on until its fastest point reaches the plane. There, the question is asked again. Every
//! answer is on the safe side, and near the end each step removes most of the gap that is left.
//!
//! A shape that slides moves with one speed. In a shape that also turns, each point has its own
//! one, but none is faster toward the plane than `v·n + |ω × n| r`, where `r` is the distance from
//! the pivot to the farthest point.

use crate::gjk::{convex_contact, gjk_distance};
use crate::vec3::{add, col, cross, dot, len, mul_add, neg, normalize_or, scale, sub, V3};
use crate::{HalfSpace, Support};

/// A shape that turns past another one at a hair's breadth needs many small steps.
const MAX_STEPS: usize = 64;
const MAX_TURNING_STEPS: usize = 1000;

/// First contact of a moving shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CastHit {
    /// Part of the motion that is free, from 0 to 1.
    pub fraction: f32,
    /// Where the shapes touch.
    pub point: [f32; 3],
    /// Unit normal of the shape that was hit, toward the moving one.
    pub normal: [f32; 3],
    /// Overlap at the start, if the shapes already touch before the motion.
    pub depth: f32,
}

/// A steady motion: the shape turns about a point that slides along a line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    /// Way of the pivot.
    pub slide: [f32; 3],
    /// Rotation vector: the axis times the angle in radians.
    pub turn: [f32; 3],
    /// The pivot at the start, usually the center of mass.
    pub center: [f32; 3],
}

impl Motion {
    /// A motion without rotation.
    #[must_use]
    pub const fn slide(by: [f32; 3]) -> Self {
        Self {
            slide: by,
            turn: [0.0; 3],
            center: [0.0; 3],
        }
    }

    /// Where the material point `p` is after a part of the motion.
    #[must_use]
    pub fn place(&self, p: [f32; 3], fraction: f32) -> [f32; 3] {
        let turned = turn_by(&rotation(self.turn, fraction), sub(p, self.center));
        mul_add(add(self.center, turned), self.slide, fraction)
    }
}

/// One step of a sweep, for pictures of the method.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SweepStep {
    /// Part of the motion so far.
    pub fraction: f32,
    /// Distance between the shapes there.
    pub gap: f32,
    /// Closest point of the moving shape.
    pub on_a: [f32; 3],
    /// Closest point of the shape that stands still.
    pub on_b: [f32; 3],
    /// How much of the gap the whole motion could close at most.
    pub speed: f32,
}

/// Rotation matrix, column by column.
fn rotation(turn: V3, fraction: f32) -> [f32; 9] {
    let axis = normalize_or(turn, [0.0; 3]);
    let (sin, cos) = (len(turn) * fraction).sin_cos();
    let mut m = [0.0; 9];
    for i in 0..3 {
        let e = std::array::from_fn(|k| if k == i { 1.0 } else { 0.0 });
        let along = mul_add(scale(e, cos), cross(axis, e), sin);
        let column = mul_add(along, axis, (1.0 - cos) * axis[i]);
        m[3 * i..3 * i + 3].copy_from_slice(&column);
    }
    m
}

fn turn_by(m: &[f32; 9], v: V3) -> V3 {
    let [x, y, z] = [0, 1, 2].map(|i| scale(col(m, i), v[i]));
    add(add(x, y), z)
}

/// A shape after a part of its motion.
struct Moved<'a, S> {
    shape: &'a S,
    turn: Option<[f32; 9]>,
    center: V3,
    by: V3,
}

impl<'a, S: Support> Moved<'a, S> {
    fn new(shape: &'a S, motion: &Motion, fraction: f32) -> Self {
        let turns = motion.turn != [0.0; 3];
        Self {
            shape,
            turn: turns.then(|| rotation(motion.turn, fraction)),
            center: motion.center,
            by: scale(motion.slide, fraction),
        }
    }
}

impl<S: Support> Support for Moved<'_, S> {
    fn support(&self, dir: V3) -> V3 {
        let Some(m) = &self.turn else {
            return add(self.shape.support(dir), self.by);
        };
        let local = std::array::from_fn(|i| dot(col(m, i), dir));
        let p = sub(self.shape.support(local), self.center);
        add(add(self.center, self.by), turn_by(m, p))
    }
    fn margin(&self) -> f32 {
        self.shape.margin()
    }
}

/// Distance from `center` that no point of the shape exceeds.
fn reach(shape: &impl Support, center: V3) -> f32 {
    let far = [0, 1, 2].map(|k| {
        let side = |sign: f32| {
            let mut d = [0.0; 3];
            d[k] = sign;
            (sign * (shape.support(d)[k] - center[k])).max(0.0)
        };
        side(1.0).max(side(-1.0)) + shape.margin()
    });
    len(far)
}

/// Closest points and their distance. The direction leads from A to B.
struct Gap {
    distance: f32,
    on_a: V3,
    on_b: V3,
    toward: V3,
}

fn advance(
    motion: &Motion,
    reach: f32,
    gap: impl Fn(f32) -> Gap,
    observe: &mut dyn FnMut(SweepStep),
) -> Option<CastHit> {
    let way = len(motion.slide) + len(motion.turn) * reach;
    // GJK cannot resolve gaps far below this, and nothing needs it to.
    let close = 1e-4_f32.min(1e-3 * way).max(1e-5);
    let mut fraction = 0.0;
    let mut last = None;
    let steps = if reach > 0.0 {
        MAX_TURNING_STEPS
    } else {
        MAX_STEPS
    };
    for _ in 0..steps {
        let g = gap(fraction);
        let turning = len(cross(motion.turn, g.toward)) * reach;
        let speed = dot(g.toward, motion.slide) + turning;
        observe(SweepStep {
            fraction,
            gap: g.distance,
            on_a: g.on_a,
            on_b: g.on_b,
            speed,
        });
        if g.distance > 0.0 {
            last = Some((g.on_b, g.toward));
            if speed <= 1e-7 * way {
                return None;
            }
            if g.distance > close {
                fraction += (g.distance - 0.5 * close) / speed;
                if fraction > 1.0 {
                    return None;
                }
                continue;
            }
        }
        let (point, toward) = last?;
        // It only slides along the other shape if the points that touch do not approach.
        let arm = sub(point, mul_add(motion.center, motion.slide, fraction));
        let here = add(motion.slide, cross(motion.turn, arm));
        if dot(here, toward) <= 0.0 && turning > 0.0 && fraction < 1.0 {
            fraction += (0.5 * close / speed).max(1e-4);
            continue;
        }
        return Some(CastHit {
            fraction: fraction.min(1.0),
            point,
            normal: scale(toward, -1.0),
            depth: 0.0,
        });
    }
    None
}

/// Moves `shape` through `motion` and returns where it first touches `target`.
///
/// # Examples
///
/// ```
/// use collision::{sweep, Capsule, Motion, Sphere};
/// // A stick that turns a quarter about its end hits a ball that is in its way.
/// let stick = Capsule::new([0.0; 3], [1.0, 0.0, 0.0], 0.05);
/// let ball = Sphere::new([0.0, 0.8, 0.0], 0.1);
/// let quarter = std::f32::consts::FRAC_PI_2;
/// let motion = Motion { turn: [0.0, 0.0, quarter], ..Motion::default() };
/// let hit = sweep(&stick, &motion, &ball).unwrap();
/// let angle = quarter - (0.15_f32 / 0.8).asin();
/// assert!((hit.fraction * quarter - angle).abs() < 1e-3);
/// ```
#[must_use]
pub fn sweep(shape: &impl Support, motion: &Motion, target: &impl Support) -> Option<CastHit> {
    sweep_steps(shape, motion, target, &mut |_| {})
}

/// Like [`sweep`], and shows each step of the method.
pub fn sweep_steps(
    shape: &impl Support,
    motion: &Motion,
    target: &impl Support,
    observe: &mut dyn FnMut(SweepStep),
) -> Option<CastHit> {
    if let Some(m) = convex_contact(shape, target, 0.0) {
        return Some(CastHit {
            fraction: 0.0,
            point: m.points()[0].on_b,
            normal: neg(m.normal),
            depth: m.depth(),
        });
    }
    let turns = motion.turn != [0.0; 3];
    let reach = if turns {
        reach(shape, motion.center)
    } else {
        0.0
    };
    let fallback = normalize_or(motion.slide, [0.0, -1.0, 0.0]);
    let gap = |fraction: f32| {
        let g = gjk_distance(&Moved::new(shape, motion, fraction), target);
        Gap {
            distance: g.distance,
            on_a: g.on_a,
            on_b: g.on_b,
            toward: normalize_or(sub(g.on_b, g.on_a), fallback),
        }
    };
    advance(motion, reach, gap, observe)
}

/// Moves `shape` by `motion` without turning it and returns where it first touches `target`.
///
/// For a ray, use a [`Sphere`](crate::Sphere) with radius 0.
///
/// # Examples
///
/// ```
/// use collision::{shape_cast, Obb, Sphere};
/// let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
/// let wall = Obb::new([5.0, 0.0, 0.0], [1.0; 3], id);
/// let ball = Sphere::new([0.0; 3], 0.5);
/// let hit = shape_cast(&ball, &wall, [10.0, 0.0, 0.0]).unwrap();
/// assert!((hit.fraction - 0.35).abs() < 1e-3);
/// assert!(hit.normal[0] < -0.999);
/// assert!(shape_cast(&ball, &wall, [3.0, 0.0, 0.0]).is_none());
/// ```
#[must_use]
pub fn shape_cast(
    shape: &impl Support,
    target: &impl Support,
    motion: [f32; 3],
) -> Option<CastHit> {
    sweep(shape, &Motion::slide(motion), target)
}

/// Like [`sweep`], against everything behind a plane.
#[must_use]
pub fn sweep_half_space(
    shape: &impl Support,
    motion: &Motion,
    target: &HalfSpace,
) -> Option<CastHit> {
    let down = neg(target.normal);
    let gap = |fraction: f32| {
        let moved = Moved::new(shape, motion, fraction);
        let on_a = mul_add(moved.support(down), down, shape.margin());
        let distance = target.signed_distance(on_a);
        Gap {
            distance: distance.max(0.0),
            on_a,
            on_b: mul_add(on_a, down, distance),
            toward: down,
        }
    };
    let start = gap(0.0);
    let depth = -target.signed_distance(start.on_a);
    if depth >= 0.0 {
        return Some(CastHit {
            fraction: 0.0,
            point: start.on_b,
            normal: target.normal,
            depth,
        });
    }
    let reach = if motion.turn == [0.0; 3] {
        0.0
    } else {
        reach(shape, motion.center)
    };
    advance(motion, reach, gap, &mut |_| {})
}
