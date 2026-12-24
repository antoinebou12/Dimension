//! JavaScript bindings (feature `wasm`).
//!
//! ```js
//! import init, { Shape, Bvh } from "./pkg/collision.js";
//! await init();
//!
//! const crate = Shape.box([0, 0, 0], [1, 1, 1], [1, 0, 0, 0]);
//! const ball = Shape.sphere([1.4, 0, 0], 0.5);
//! const [nx, ny, nz, ...points] = crate.contact(ball, 0);
//!
//! const tree = new Bvh([0, 0, 0, 1, 1, 1,  5, 0, 0, 6, 1, 1], "sah");
//! tree.query([0.5, 0.5, 0.5], [2, 2, 2]); // Uint32Array [0]
//! ```
//!
//! Vectors are arrays of three numbers and quaternions are `[w, x, y, z]`. Invalid input throws
//! an `Error`.

use crate::gjk::{epa_trace, gjk_trace};
use crate::{
    capsule_capsule, capsule_obb, convex_contact, gjk_distance, obb_obb, obb_sat_axes,
    sphere_capsule, sphere_obb, sphere_sphere, Aabb, BvhBuildStrategy, BvhTree, Capsule,
    ConvexHull, KDop, Manifold, Obb, Sdf, Sphere, Support,
};
use wasm_bindgen::prelude::*;

fn vector<const N: usize>(what: &str, v: &[f32]) -> Result<[f32; N], JsError> {
    match <[f32; N]>::try_from(v) {
        Ok(v) if v.iter().all(|c| c.is_finite()) => Ok(v),
        _ => Err(JsError::new(&format!(
            "{what} must be an array of {N} finite numbers, got {v:?}"
        ))),
    }
}

fn points(what: &str, v: &[f32]) -> Result<Vec<[f32; 3]>, JsError> {
    if v.is_empty() || !v.len().is_multiple_of(3) || v.iter().any(|c| !c.is_finite()) {
        return Err(JsError::new(&format!(
            "{what} must hold three finite numbers per point"
        )));
    }
    Ok(v.as_chunks().0.to_vec())
}

#[derive(Clone, Debug)]
enum Kind {
    Ball(Sphere),
    Pill(Capsule),
    Box(Obb),
    Hull(Vec<[f32; 3]>, f32),
}

impl Support for Kind {
    fn support(&self, dir: [f32; 3]) -> [f32; 3] {
        match self {
            Self::Ball(s) => s.support(dir),
            Self::Pill(s) => s.support(dir),
            Self::Box(s) => s.support(dir),
            Self::Hull(points, radius) => ConvexHull {
                points,
                radius: *radius,
            }
            .support(dir),
        }
    }

    fn margin(&self) -> f32 {
        match self {
            Self::Ball(s) => s.margin(),
            Self::Pill(s) => s.margin(),
            Self::Box(s) => s.margin(),
            Self::Hull(_, radius) => *radius,
        }
    }
}

/// A convex shape placed in the world.
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct Shape(Kind);

#[wasm_bindgen]
impl Shape {
    /// A ball.
    pub fn sphere(center: &[f32], radius: f32) -> Result<Shape, JsError> {
        Ok(Self(Kind::Ball(Sphere::new(
            vector("center", center)?,
            radius,
        ))))
    }

    /// A capsule: all points within `radius` of the segment from `a` to `b`.
    pub fn capsule(a: &[f32], b: &[f32], radius: f32) -> Result<Shape, JsError> {
        let (a, b) = (vector("a", a)?, vector("b", b)?);
        Ok(Self(Kind::Pill(Capsule::new(a, b, radius))))
    }

    /// A box turned by the quaternion `[w, x, y, z]`.
    #[wasm_bindgen(js_name = "box")]
    pub fn cuboid(center: &[f32], half_size: &[f32], rotation: &[f32]) -> Result<Shape, JsError> {
        Ok(Self(Kind::Box(Obb::from_quat(
            vector("center", center)?,
            vector("halfSize", half_size)?,
            vector("rotation", rotation)?,
        ))))
    }

    /// The convex hull of points (three numbers each), rounded by `radius`.
    pub fn hull(corners: &[f32], radius: f32) -> Result<Shape, JsError> {
        Ok(Self(Kind::Hull(points("corners", corners)?, radius)))
    }

    /// Farthest point of the shape in a direction, without the rounding radius.
    pub fn support(&self, direction: &[f32]) -> Result<Vec<f32>, JsError> {
        Ok(self.0.support(vector("direction", direction)?).to_vec())
    }

    /// GJK distance to another shape: `[distance, ax, ay, az, bx, by, bz, iterations]`.
    ///
    /// `a` and `b` are the closest points. The distance is 0 when the shapes overlap.
    #[must_use]
    pub fn distance(&self, other: &Shape) -> Vec<f32> {
        let r = gjk_distance(&self.0, &other.0);
        let mut out = vec![r.distance];
        out.extend(r.on_a);
        out.extend(r.on_b);
        out.push(r.iterations as f32);
        out
    }

    /// Contact with another shape: the normal (from this shape to the other), then seven numbers
    /// per point: on this shape, on the other shape, and the gap (negative = overlap).
    ///
    /// Empty if the shapes are more than `margin` apart.
    #[must_use]
    pub fn contact(&self, other: &Shape, margin: f32) -> Vec<f32> {
        let Some(m) = contact(&self.0, &other.0, margin) else {
            return Vec::new();
        };
        let mut out = m.normal.to_vec();
        for p in m.points() {
            out.extend(p.on_a);
            out.extend(p.on_b);
            out.push(p.separation);
        }
        out
    }

    /// The simplex after each GJK iteration: the number of points (1 to 4), then the points of
    /// the difference `this − other`.
    #[wasm_bindgen(js_name = gjkTrace)]
    #[must_use]
    pub fn gjk_trace(&self, other: &Shape) -> Vec<f32> {
        let mut out = Vec::new();
        for simplex in gjk_trace(&self.0, &other.0) {
            out.push(simplex.len() as f32);
            out.extend(simplex.into_iter().flatten());
        }
        out
    }

    /// The polytope at each EPA iteration: the number of triangles, the index of the closest one,
    /// its distance from the origin, then nine numbers per triangle.
    ///
    /// Empty when the shapes do not overlap.
    #[wasm_bindgen(js_name = epaTrace)]
    #[must_use]
    pub fn epa_trace(&self, other: &Shape) -> Vec<f32> {
        let mut out = Vec::new();
        for step in epa_trace(&self.0, &other.0) {
            out.extend([step.faces.len() as f32, step.closest as f32, step.distance]);
            out.extend(step.faces.into_iter().flatten().flatten());
        }
        out
    }

    /// The 15 separating-axis tests of two boxes, four numbers each: axis and gap.
    ///
    /// Tests of parallel edges add nothing; their axis is `[0, 0, 0]`. Empty unless both shapes
    /// are boxes.
    #[wasm_bindgen(js_name = satAxes)]
    #[must_use]
    pub fn sat_axes(&self, other: &Shape) -> Vec<f32> {
        let (Kind::Box(a), Kind::Box(b)) = (&self.0, &other.0) else {
            return Vec::new();
        };
        let tests = obb_sat_axes(a, b).into_iter();
        tests
            .flat_map(|t| {
                t.map_or([0.0; 4], |t| {
                    [t.axis[0], t.axis[1], t.axis[2], t.separation]
                })
            })
            .collect()
    }

    /// Signed distance from a point to the surface, negative inside. Hulls are not supported.
    #[wasm_bindgen(js_name = signedDistance)]
    pub fn signed_distance(&self, point: &[f32]) -> Result<f32, JsError> {
        let p = vector("point", point)?;
        match &self.0 {
            Kind::Ball(s) => Ok(Sdf::distance(s, p)),
            Kind::Pill(s) => Ok(Sdf::distance(s, p)),
            Kind::Box(s) => Ok(Sdf::distance(s, p)),
            Kind::Hull(..) => Err(JsError::new("signedDistance does not support hulls")),
        }
    }
}

fn contact(a: &Kind, b: &Kind, margin: f32) -> Option<Manifold> {
    use Kind::{Ball, Box, Pill};
    match (a, b) {
        (Ball(a), Ball(b)) => sphere_sphere(a, b, margin),
        (Ball(a), Pill(b)) => sphere_capsule(a, b, margin),
        (Ball(a), Box(b)) => sphere_obb(a, b, margin),
        (Pill(a), Pill(b)) => capsule_capsule(a, b, margin),
        (Pill(a), Box(b)) => capsule_obb(a, b, margin),
        (Box(a), Box(b)) => obb_obb(a, b, margin),
        (Pill(_) | Box(_), Ball(_)) | (Box(_), Pill(_)) => {
            contact(b, a, margin).map(Manifold::flipped)
        }
        _ => convex_contact(a, b, margin),
    }
}

/// Bounding volume hierarchy over axis-aligned boxes. Items are numbered in the order given.
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct Bvh {
    tree: BvhTree<u32>,
}

impl Bvh {
    /// The Rust tree behind this object.
    #[must_use]
    pub fn tree(&self) -> &BvhTree<u32> {
        &self.tree
    }
}

fn boxes(v: &[f32]) -> Result<Vec<Aabb>, JsError> {
    if !v.len().is_multiple_of(6) || v.iter().any(|c| !c.is_finite()) {
        return Err(JsError::new(
            "boxes must hold six finite numbers each: minimum and maximum corner",
        ));
    }
    let (boxes, _) = v.as_chunks();
    Ok(boxes
        .iter()
        .map(|&[a, b, c, d, e, f]| Aabb::new([a, b, c], [d, e, f]))
        .collect())
}

#[wasm_bindgen]
impl Bvh {
    /// Builds a tree. `strategy` is `"median"`, `"sah"` or `"morton"`.
    #[wasm_bindgen(constructor)]
    pub fn new(corners: &[f32], strategy: &str) -> Result<Bvh, JsError> {
        let strategy = match strategy {
            "median" => BvhBuildStrategy::Median,
            "sah" => BvhBuildStrategy::Sah,
            "morton" => BvhBuildStrategy::Morton,
            other => return Err(JsError::new(&format!("unknown strategy {other:?}"))),
        };
        let items: Vec<(u32, Aabb)> = (0..).zip(boxes(corners)?).collect();
        Ok(Self {
            tree: BvhTree::build_with_strategy(&items, strategy),
        })
    }

    /// Items whose box overlaps the given box.
    pub fn query(&self, min: &[f32], max: &[f32]) -> Result<Vec<u32>, JsError> {
        let query = Aabb::new(vector("min", min)?, vector("max", max)?);
        Ok(self.tree.intersect_aabb(&query))
    }

    /// All pairs of overlapping items, two numbers per pair.
    #[must_use]
    pub fn pairs(&self) -> Vec<u32> {
        let mut out = Vec::new();
        self.tree.for_each_pair(|a, b| out.extend([a, b]));
        out
    }

    /// First item box on a ray: `[item, distance]`, or empty.
    pub fn raycast(&self, origin: &[f32], direction: &[f32]) -> Result<Vec<f32>, JsError> {
        let (o, d) = (vector("origin", origin)?, vector("direction", direction)?);
        let mut bounds = vec![Aabb::new([0.0; 3], [0.0; 3]); self.tree.items().len()];
        for (id, aabb) in self.tree.items() {
            bounds[*id as usize] = *aabb;
        }
        let hit = self.tree.closest_hit(&o, &d, f32::INFINITY, |id| {
            crate::ray_aabb(&o, &d, &bounds[id as usize])
        });
        Ok(hit.map_or(Vec::new(), |(id, t)| vec![id as f32, t]))
    }

    /// Moves the items to new boxes and updates the tree without rebuilding it.
    pub fn refit(&mut self, corners: &[f32]) -> Result<(), JsError> {
        let boxes = boxes(corners)?;
        if boxes.len() != self.tree.items().len() {
            return Err(JsError::new("refit needs one box per item"));
        }
        self.tree.refit(|id| boxes[*id as usize]);
        Ok(())
    }

    /// Nodes in depth-first order, nine numbers each: minimum corner, maximum corner, the index
    /// of the first node after the subtree, the first item, and the number of items (0 for inner
    /// nodes).
    #[must_use]
    pub fn nodes(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(9 * self.tree.nodes().len());
        for n in self.tree.nodes() {
            out.extend(n.bounds.min);
            out.extend(n.bounds.max);
            out.extend([n.skip as f32, n.first as f32, n.count as f32]);
        }
        out
    }

    /// Item numbers in tree order, as referred to by [`nodes`](Self::nodes).
    #[must_use]
    pub fn items(&self) -> Vec<u32> {
        self.tree.items().iter().map(|(id, _)| *id).collect()
    }

    /// Expected cost of a ray query (surface area heuristic). Lower is better.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn cost(&self) -> f32 {
        self.tree.sah_cost()
    }
}

/// Bounding k-DOP of a point cloud with `k` = 6, 14, 18 or 26 planes.
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct Dop(AnyDop);

#[derive(Clone, Debug)]
enum AnyDop {
    D6(KDop<3>),
    D14(KDop<7>),
    D18(KDop<9>),
    D26(KDop<13>),
}

macro_rules! each {
    ($dop:expr, $d:ident => $body:expr) => {
        match $dop {
            AnyDop::D6($d) => $body,
            AnyDop::D14($d) => $body,
            AnyDop::D18($d) => $body,
            AnyDop::D26($d) => $body,
        }
    };
}

#[wasm_bindgen]
impl Dop {
    /// Fits a k-DOP around points (three numbers each).
    #[wasm_bindgen(constructor)]
    pub fn new(corners: &[f32], k: u32) -> Result<Dop, JsError> {
        let p = points("corners", corners)?;
        Ok(Self(match k {
            6 => AnyDop::D6(KDop::from_points(&p)),
            14 => AnyDop::D14(KDop::from_points(&p)),
            18 => AnyDop::D18(KDop::from_points(&p)),
            26 => AnyDop::D26(KDop::from_points(&p)),
            _ => return Err(JsError::new("k must be 6, 14, 18 or 26")),
        }))
    }

    /// Enclosed volume.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn volume(&self) -> f32 {
        each!(&self.0, d => d.volume())
    }

    /// Whether two k-DOPs with the same `k` overlap.
    pub fn intersects(&self, other: &Dop) -> Result<bool, JsError> {
        match (&self.0, &other.0) {
            (AnyDop::D6(a), AnyDop::D6(b)) => Ok(a.intersects(b)),
            (AnyDop::D14(a), AnyDop::D14(b)) => Ok(a.intersects(b)),
            (AnyDop::D18(a), AnyDop::D18(b)) => Ok(a.intersects(b)),
            (AnyDop::D26(a), AnyDop::D26(b)) => Ok(a.intersects(b)),
            _ => Err(JsError::new("both k-DOPs must have the same k")),
        }
    }

    /// Outline of each face: the number of corners, then the corners.
    #[must_use]
    pub fn faces(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for face in each!(&self.0, d => d.faces()) {
            out.push(face.len() as f32);
            out.extend(face.into_iter().flatten());
        }
        out
    }
}
