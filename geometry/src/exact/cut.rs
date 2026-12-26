//! Union, intersection and difference of two solids.
//!
//! Each face is divided along the lines where the other solid crosses it, and only there. A part of
//! a face belongs to the result if the result is on one of its sides and not on the other. To find
//! out, a ray leaves the part and counts how often it passes through the other surface. All of that
//! is one question, asked over and over: on which side of a plane is a point?

use super::plane::{cross_wide, turn};
use super::{Corner, ExactSolid, Face, Plane, Point};
use crate::hash::FastMap;
use crate::{CsgOp, GeometryError};
use collision::{Aabb, BvhTree};
use std::ops::Range;

/// The boxes that sort out faces far away use `f32`, which is wrong by some steps of the grid. They
/// are larger by this many steps on each side, a millionth of the grid.
const MARGIN: f32 = 64.0;

impl ExactSolid {
    /// Combines two solids. The result is exact and can be combined again, as often as you like.
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidParameter` if the solids are not on the same grid.
    pub fn combine(&self, other: &Self, op: CsgOp) -> Result<Self, GeometryError> {
        if self.grid != other.grid {
            return Err(GeometryError::InvalidParameter(
                "both solids must be on the same grid".to_string(),
            ));
        }
        let (count_a, count) = (self.faces.len(), self.faces.len() + other.faces.len());
        let mut both = self.clone();
        both.append(other);
        let tree = |range: Range<usize>| {
            let boxes = range.map(|f| (f as u32, both.bounds(both.faces[f])));
            BvhTree::build(&boxes.collect::<Vec<_>>())
        };
        let (tree_a, tree_b) = (tree(0..count_a), tree(count_a..count));
        let mut cutter = Cutter {
            solid: both,
            op,
            contacts: Vec::new(),
            kept: Vec::new(),
        };
        cutter.cut(
            0..count_a,
            &Other {
                tree: tree_b,
                is_b: true,
            },
        );
        cutter.cut(
            count_a..count,
            &Other {
                tree: tree_a,
                is_b: false,
            },
        );
        Ok(cutter.solid.gather(&cutter.kept))
    }

    fn append(&mut self, other: &Self) {
        let [planes, points, corners] =
            [self.planes.len(), self.points.len(), self.corners.len()].map(|n| n as u32);
        self.planes.extend(&other.planes);
        self.points.extend(&other.points);
        self.corners.extend(other.corners.iter().map(|c| Corner {
            point: c.point + points,
            side: c.side + planes,
        }));
        self.faces.extend(other.faces.iter().map(|f| Face {
            plane: f.plane + planes,
            first: f.first + corners,
            count: f.count,
        }));
    }

    fn bounds(&self, face: Face) -> Aabb {
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for corner in self.corners_of(face) {
            let p = self.points[corner.point as usize].near();
            for k in 0..3 {
                low[k] = low[k].min(p[k] as f32 - MARGIN);
                high[k] = high[k].max(p[k] as f32 + MARGIN);
            }
        }
        Aabb::new(low, high)
    }

    /// A new solid from some of the faces, with only the planes and points that they need. Those
    /// with `true` are turned around.
    fn gather(&self, kept: &[(Face, bool)]) -> Self {
        const NEW: u32 = u32::MAX;
        let mut result = Self::empty(self.grid);
        let mut planes = vec![NEW; self.planes.len()];
        let mut points = vec![NEW; self.points.len()];
        for &(face, turned) in kept {
            let first = result.corners.len() as u32;
            let corners = self.corners_of(face);
            let n = corners.len();
            for k in 0..n {
                // The other way round, a side starts at the corner where it ended before.
                let (point, side) = if turned {
                    (corners[n - 1 - k].point, corners[(2 * n - 2 - k) % n].side)
                } else {
                    (corners[k].point, corners[k].side)
                };
                let new_point = &mut points[point as usize];
                if *new_point == NEW {
                    *new_point = result.points.len() as u32;
                    result.points.push(self.points[point as usize]);
                }
                let new_side = &mut planes[side as usize];
                if *new_side == NEW {
                    *new_side = result.planes.len() as u32;
                    result.planes.push(self.planes[side as usize]);
                }
                result.corners.push(Corner {
                    point: *new_point,
                    side: *new_side,
                });
            }
            let plane = self.planes[face.plane as usize];
            result.faces.push(Face {
                plane: result.planes.len() as u32,
                first,
                count: face.count,
            });
            result
                .planes
                .push(if turned { plane.turned() } else { plane });
        }
        result
    }
}

/// The faces of the other solid, for the solid whose faces are divided.
struct Other {
    tree: BvhTree<u32>,
    is_b: bool,
}

/// A place where the other solid crosses the plane of a face: a line from one point to another, and
/// a plane through this line that the face is cut with.
#[derive(Clone, Copy, Debug)]
struct Contact {
    plane: u32,
    ends: [u32; 2],
    /// `true` for a side of a face in the same plane.
    is_flat: bool,
}

/// What becomes of a part of a face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    Out,
    Keep,
    Turn,
}

/// What is left to do for one face.
enum Task {
    /// Cut this part with the contacts from this number on.
    Divide(Face, usize),
    /// Both halves of a part are done.
    Join([Face; 2]),
}

struct Cutter {
    /// The faces of both solids. Cutting adds planes, points and corners.
    solid: ExactSolid,
    op: CsgOp,
    /// Contacts of the face that is being cut.
    contacts: Vec<Contact>,
    kept: Vec<(Face, bool)>,
}

impl Cutter {
    fn cut(&mut self, faces: Range<usize>, other: &Other) {
        // Faces that share a corner and do not touch the other solid are on the same side of it, so
        // one question is enough for all of them.
        let mut groups: Vec<u32> = (0..self.solid.points.len() as u32).collect();
        let mut untouched = Vec::new();
        let mut near = Vec::new();
        for index in faces {
            let face = self.solid.faces[index];
            near.clear();
            let bounds = self.solid.bounds(face);
            other.tree.for_each_overlap(&bounds, |f| near.push(f));
            self.contacts.clear();
            let mut touched = false;
            for &f in &near {
                touched |= self.find_contacts(face, self.solid.faces[f as usize]);
            }
            if touched {
                self.divide(face, other);
            } else {
                untouched.push(face);
                let corners = self.solid.corners_of(face);
                let first = root(&mut groups, corners[0].point);
                for corner in &corners[1..] {
                    let next = root(&mut groups, corner.point);
                    groups[next as usize] = first;
                }
            }
        }
        let mut fates: FastMap<u32, Fate> = FastMap::default();
        for face in untouched {
            let group = root(&mut groups, self.solid.corners_of(face)[0].point);
            let fate = *fates
                .entry(group)
                .or_insert_with(|| fate(&self.solid, face, other, self.op));
            self.keep(face, fate);
        }
    }

    fn keep(&mut self, face: Face, fate: Fate) {
        if fate != Fate::Out {
            self.kept.push((face, fate == Fate::Turn));
        }
    }

    /// Finds the lines where `other` crosses `face`. Returns `false` if they do not even touch.
    fn find_contacts(&mut self, face: Face, other: Face) -> bool {
        let solid = &mut self.solid;
        let plane = solid.planes[face.plane as usize];
        let count = other.count as usize;
        let corner = |solid: &ExactSolid, k: usize| solid.corners_of(other)[k % count];
        let side = |solid: &ExactSolid, k: usize| {
            plane.side(&solid.points[corner(solid, k).point as usize])
        };
        let (mut front, mut on, mut behind) = (0, 0, 0);
        for k in 0..count {
            match side(solid, k) {
                1 => front += 1,
                0 => on += 1,
                _ => behind += 1,
            }
        }
        if front == count || behind == count {
            return false;
        }
        if on == count {
            // Both are in the same plane, so all sides of the other face are lines to cut along.
            let corners = (0..count).map(|k| corner(solid, k).point);
            if solid.is_beside(face, corners) {
                return false;
            }
            for k in 0..count {
                let (Corner { point, side }, next) = (corner(solid, k), corner(solid, k + 1).point);
                // Two faces next to each other cover the line between them from both sides.
                let covered = self
                    .contacts
                    .iter()
                    .position(|c| c.is_flat && c.ends == [next, point]);
                if let Some(covered) = covered {
                    self.contacts.swap_remove(covered);
                } else {
                    self.contacts.push(Contact {
                        plane: side,
                        ends: [point, next],
                        is_flat: true,
                    });
                }
            }
            return true;
        }
        // The other face reaches this plane in a line, or in a single point.
        let points_before = solid.points.len();
        let mut ends = Vec::with_capacity(2);
        for k in 0..count {
            let (here, next) = (side(solid, k), side(solid, k + 1));
            if here == 0 {
                ends.push(corner(solid, k).point);
            } else if here * next < 0 {
                let planes = [other.plane, corner(solid, k).side, face.plane];
                ends.extend(solid.add_crossing(planes));
            }
        }
        if solid.is_beside(face, ends.iter().copied()) {
            solid.points.truncate(points_before);
            return false;
        }
        // A face that only stands on this plane does not cross it. If the surface goes on below,
        // then another face starts at the same line, and that one cuts.
        if let ([p, q], true) = (&ends[..], behind > 0) {
            self.contacts.push(Contact {
                plane: other.plane,
                ends: [*p, *q],
                is_flat: false,
            });
        }
        true
    }

    /// Cuts a face with all its contacts and keeps the parts that belong to the result.
    ///
    /// If both halves of a cut have the same fate, the cut was not needed and the part stays whole.
    /// Otherwise long chains of operations would divide the faces more and more.
    fn divide(&mut self, face: Face, other: &Other) {
        let mut tasks = vec![Task::Divide(face, 0)];
        // One entry for each part that is done, `None` if its halves went different ways.
        let mut done: Vec<Option<Fate>> = Vec::new();
        while let Some(task) = tasks.pop() {
            match task {
                Task::Divide(part, from) => {
                    let next = (from..self.contacts.len())
                        .find(|&c| self.solid.is_crossed(part, self.contacts[c]));
                    if let Some(c) = next {
                        let halves = self.solid.split(part, self.contacts[c].plane);
                        tasks.push(Task::Join(halves));
                        tasks.extend(halves.map(|half| Task::Divide(half, c + 1)));
                    } else {
                        done.push(Some(fate(&self.solid, part, other, self.op)));
                    }
                }
                Task::Join([front, back]) => {
                    // The last task that was added is the first one done.
                    let (of_front, of_back) = (done.pop().flatten(), done.pop().flatten());
                    if of_front.is_some() && of_front == of_back {
                        done.push(of_front);
                    } else {
                        self.keep(front, of_front.unwrap_or(Fate::Out));
                        self.keep(back, of_back.unwrap_or(Fate::Out));
                        done.push(None);
                    }
                }
            }
        }
        if let Some(Some(fate)) = done.pop() {
            self.keep(face, fate);
        }
    }
}

impl ExactSolid {
    fn add_crossing(&mut self, planes: [u32; 3]) -> Option<u32> {
        let point = Point::crossing(planes.map(|p| &self.planes[p as usize]))?;
        self.points.push(point);
        Some(self.points.len() as u32 - 1)
    }

    /// `true` if all points are behind the same side of a face, so that they cannot touch it.
    fn is_beside(&self, face: Face, points: impl Iterator<Item = u32> + Clone) -> bool {
        self.corners_of(face).iter().any(|corner| {
            let side = &self.planes[corner.side as usize];
            points
                .clone()
                .all(|p| side.side(&self.points[p as usize]) < 0)
        })
    }

    /// `true` if a contact goes through the inside of a face that lies in the same plane.
    ///
    /// Otherwise there is a line between them: one of the sides of the face, or the contact itself.
    fn is_crossed(&self, face: Face, contact: Contact) -> bool {
        let point = |p: u32| &self.points[p as usize];
        let corners = self.corners_of(face);
        let is_past = corners.iter().any(|corner| {
            let side = &self.planes[corner.side as usize];
            contact.ends.iter().all(|&p| side.side(point(p)) <= 0)
        });
        let cut = &self.planes[contact.plane as usize];
        let is_on = |part: i32| corners.iter().any(|c| cut.side(point(c.point)) == part);
        !is_past && is_on(1) && is_on(-1)
    }

    /// Cuts a face with a plane that goes through its inside. Returns the parts in front of the
    /// plane and behind it.
    fn split(&mut self, face: Face, cut: u32) -> [Face; 2] {
        let plane = self.planes[cut as usize];
        self.planes.push(plane.turned());
        let turned = self.planes.len() as u32 - 1;
        let old = self.corners_of(face).to_vec();
        let sides: Vec<i32> = old
            .iter()
            .map(|c| plane.side(&self.points[c.point as usize]))
            .collect();
        let (mut front, mut back) = (Vec::new(), Vec::new());
        for (k, &corner) in old.iter().enumerate() {
            let (here, next) = (sides[k], sides[(k + 1) % old.len()]);
            // Where the way around the face leaves a part, it goes on along the cut.
            let along = |part: i32, point: u32| Corner {
                point,
                side: match (next * part > 0, part > 0) {
                    (true, _) => corner.side,
                    (false, true) => cut,
                    (false, false) => turned,
                },
            };
            match here {
                1 => front.push(corner),
                -1 => back.push(corner),
                _ => {
                    front.push(along(1, corner.point));
                    back.push(along(-1, corner.point));
                }
            }
            if here * next < 0 {
                if let Some(point) = self.add_crossing([face.plane, corner.side, cut]) {
                    front.push(along(1, point));
                    back.push(along(-1, point));
                }
            }
        }
        [front, back].map(|corners| {
            let first = self.corners.len() as u32;
            self.corners.extend(&corners);
            Face {
                plane: face.plane,
                first,
                count: corners.len() as u32,
            }
        })
    }

    /// A point inside of a face, as the crossing of its plane with two others.
    ///
    /// Each side of the face has a plane that gives zero on that side and more than zero inside. At
    /// the first corner, two of them are zero. The line on which both stay equal leads from there
    /// through the inside to another side. Somewhere on it, the number of that side, which falls to
    /// zero, is equal to the other two, which grow from zero.
    fn inner_point(&self, face: Face) -> Option<[Plane; 2]> {
        let corners = self.corners_of(face);
        let side = |k: usize| &self.planes[corners[k].side as usize];
        let last = corners.len() - 1;
        let first = side(last).between(side(0));
        (1..last).find_map(|k| {
            let second = side(last).between(side(k));
            let point = Point::crossing([&self.planes[face.plane as usize], &first, &second])?;
            (0..=last)
                .all(|k| side(k).side(&point) > 0)
                .then_some([first, second])
        })
    }
}

fn root(groups: &mut [u32], mut i: u32) -> u32 {
    while groups[i as usize] != i {
        groups[i as usize] = groups[groups[i as usize] as usize];
        i = groups[i as usize];
    }
    i
}

/// Decides if a part of a face belongs to the result, by looking at what is on its two sides.
fn fate(solid: &ExactSolid, part: Face, other: &Other, op: CsgOp) -> Fate {
    let Some(around) = winding(solid, part, &other.tree) else {
        return Fate::Out;
    };
    if around.covered && !other.is_b {
        // Both solids have a face here. The one of A already speaks for both.
        return Fate::Out;
    }
    let is_solid = |own: bool, others: bool| {
        let (a, b) = if other.is_b {
            (own, others)
        } else {
            (others, own)
        };
        match op {
            CsgOp::Union => a || b,
            CsgOp::Intersection => a && b,
            CsgOp::Difference => a && !b,
        }
    };
    // The own solid is behind its face and not in front of it.
    match (
        is_solid(false, around.front != 0),
        is_solid(true, around.back != 0),
    ) {
        (false, true) => Fate::Keep,
        (true, false) => Fate::Turn,
        _ => Fate::Out,
    }
}

/// How often the other surface winds around the space on both sides of a face.
struct Winding {
    front: i32,
    back: i32,
    /// `true` if the other surface has a face at the same place.
    covered: bool,
}

/// Follows a line from a point inside of a face to the front, and counts the faces of the other
/// solid that it leaves through (1) or enters through (-1).
///
/// The line can meet a side or a corner of these faces. Then all of them must agree on where it
/// goes through, and rounding could not guarantee that. Here the line is moved by an amount smaller
/// than any number, once in one direction and by a still smaller amount in another. The signs that
/// decide then come from determinants (Edelsbrunner and Mücke: Simulation of Simplicity, 1990).
fn winding(solid: &ExactSolid, face: Face, tree: &BvhTree<u32>) -> Option<Winding> {
    let [u, v] = solid.inner_point(face)?;
    let own = &solid.planes[face.plane as usize];
    let start = Point::crossing([own, &u, &v])?;
    let ahead = turn([own, &u, &v]);
    let along = cross_wide(u.normal(), v.normal()).map(|x| x as f64 * f64::from(ahead));
    let length = along.iter().map(|x| x * x).sum::<f64>().sqrt();
    let (from, to) = (
        start.near().map(|x| x as f32),
        along.map(|x| (x / length) as f32),
    );

    let mut result = Winding {
        front: 0,
        back: 0,
        covered: false,
    };
    for f in tree.intersect_ray_iter(&from, &to) {
        let hit_face = solid.faces[f as usize];
        let plane = &solid.planes[hit_face.plane as usize];
        let direction = turn([plane, &u, &v]);
        let Some(hit) = Point::crossing([plane, &u, &v]) else {
            continue; // The line runs beside this face and never meets its plane.
        };
        // The side of the hit to another plane, after moving the line a little.
        let side = |of: &Plane| match of.side(&hit) {
            0 => match turn([of, &v, plane]) * direction {
                0 => turn([of, plane, &u]) * direction,
                sign => sign,
            },
            sign => sign,
        };
        let is_through = solid
            .corners_of(hit_face)
            .iter()
            .all(|corner| side(&solid.planes[corner.side as usize]) > 0);
        if !is_through {
            continue;
        }
        let leaves = direction * ahead;
        match side(own) {
            1 => {
                result.front += leaves;
                result.back += leaves;
            }
            0 => {
                result.back += leaves;
                result.covered = true;
            }
            _ => {}
        }
    }
    Some(result)
}
