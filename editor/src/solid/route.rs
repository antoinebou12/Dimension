//! Paths, and what moves along them.

use super::build::{Place, STILL, extent, turned_bounds};
use super::document::{Curve, Document, Follow, Kind, Node};
use super::store::Store;
use crate::viewport::math::{Quat, Vec3, X, Y, about, mul, sub};
use geometry::path::{self, Route};

/// Points that a path may have.
pub const MOST: usize = 200;

/// The curve of a path, in the world.
pub fn of(node: &Node) -> Option<Route> {
    let Kind::Path {
        points,
        curve,
        closed,
    } = &node.kind
    else {
        return None;
    };
    Some(route(&in_world(node, points), *curve, *closed))
}

pub fn route(points: &[Vec3], curve: Curve, closed: bool) -> Route {
    let curve = match curve {
        Curve::Straight => path::Curve::Straight,
        Curve::Smooth => path::Curve::Smooth,
        Curve::Loose => path::Curve::Loose,
    };
    Route::new(points, curve, closed)
}

/// A place on the path whose z axis goes along it, without a roll.
pub fn place(route: &Route, way: f32) -> Place {
    let [x, y, z] = route.direction(way);
    let level = x.hypot(z);
    let yaw = if level > 1e-4 { x.atan2(z) } else { 0.0 };
    Place {
        at: route.at(way),
        q: mul(about(Y, yaw), about(X, -y.atan2(level))),
    }
}

/// Points of a path in the world.
pub fn in_world(node: &Node, points: &[Vec3]) -> Vec<Vec3> {
    let place = Place::of(&node.transform);
    let size = node.transform.scale;
    let world = |p: &Vec3| place.apply([0, 1, 2].map(|k| p[k] * size[k]));
    points.iter().map(world).collect()
}

/// Something that moves along a path, with everything below it in the tree.
#[derive(Clone, Debug)]
pub struct Rider {
    pub id: u32,
    /// The rigid objects that move with it.
    pub bodies: Vec<u32>,
    follow: Follow,
    route: Route,
    home: Place,
    /// From the path up to the origin of the object, so that it stands on the path.
    lift: f32,
}

impl Rider {
    pub fn find_all(doc: &Document, store: &mut Store) -> Vec<Self> {
        let mut riders = Vec::new();
        for node in &doc.nodes {
            let path = node.follow.path.and_then(|path| doc.node(path));
            let Some(route) = path.and_then(|p| of(p)) else {
                continue;
            };
            if route.length() < 1e-4 {
                continue;
            }
            let family = doc.family(node.id);
            let own = |id: &u32| leader(doc, *id) == Some(node.id);
            let members = family.iter().filter(|id| own(id));
            let bodies: Vec<&Node> = members
                .filter_map(|id| doc.node(*id).map(|n| &**n))
                .filter(|n| n.kind.is_body() && !n.is_soft())
                .collect();
            let low = bodies
                .iter()
                .filter_map(|n| {
                    let bounds = extent(n, store)?;
                    Some(turned_bounds(&Place::of(&n.transform), bounds)[0][1])
                })
                .reduce(f32::min);
            let home = Place::of(&node.transform);
            riders.push(Self {
                id: node.id,
                bodies: bodies.iter().map(|n| n.id).collect(),
                follow: node.follow.clone(),
                route,
                home,
                lift: node.follow.height + low.map_or(0.0, |low| home.at[1] - low),
            });
        }
        riders
    }

    fn way(&self, time: f32) -> f32 {
        let all = self.route.length();
        let way = self.follow.start * all + self.follow.speed * time;
        if self.route.is_closed() {
            way.rem_euclid(all)
        } else if self.follow.back {
            let way = way.rem_euclid(2.0 * all);
            way.min(2.0 * all - way)
        } else {
            way.clamp(0.0, all)
        }
    }

    fn on_path(&self, time: f32) -> Place {
        let place = place(&self.route, self.way(time));
        let q = if self.follow.turn { place.q } else { STILL };
        Place { q, ..place }
    }

    pub fn heading(&self, time: f32) -> Quat {
        self.on_path(time).q
    }

    pub fn place(&self, time: f32) -> Place {
        let on_path = self.on_path(time);
        Place {
            at: on_path.apply([0.0, self.lift, 0.0]),
            q: mul(on_path.q, self.home.q),
        }
    }

    /// From where the document has it to where it is.
    pub fn shift(&self, time: f32) -> Place {
        self.place(time).after(&self.home.back())
    }

    /// Where on the path it has to start, so that it is as near as possible to `wish` now.
    pub fn start_near(&self, wish: Vec3, time: f32) -> f32 {
        let all = self.route.length();
        let way = self.route.nearest(sub(wish, [0.0, self.lift, 0.0]));
        let start = way - self.follow.speed * time;
        if self.route.is_closed() {
            start.rem_euclid(all) / all
        } else {
            (start / all).clamp(0.0, 1.0)
        }
    }
}

/// The object that follows a path and takes this one along: itself or one above it.
pub fn leader(doc: &Document, id: u32) -> Option<u32> {
    let mut next = Some(id);
    for _ in 0..70 {
        let node = doc.node(next?)?;
        if node.follow.path.is_some() {
            return Some(node.id);
        }
        next = node.parent;
    }
    None
}
