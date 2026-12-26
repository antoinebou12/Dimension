//! Technical drawings: from a solid with flat faces to its standard views.
//!
//! Only sharp edges and outlines become lines. Each of them is compared with every face that looks
//! at the viewer. The part of the edge where a face lies in front of it is hidden, and the ends of
//! this part have an exact formula (after Roberts, *Machine Perception of Three-Dimensional
//! Solids*, 1963). Visible parts are solid lines and hidden parts are dashed. The work is the
//! number of edges times the number of corners.

use std::collections::HashMap;
use std::fmt;

/// A place or a direction in 3D: x to the right, y up, and z to the viewer of the front view.
pub type Point = [f64; 3];

/// Why a list of faces is not a solid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolidError {
    /// Each edge must belong to exactly two faces, which run along it in opposite directions.
    Open {
        /// A face with an edge that does not fit.
        face: usize,
    },
    /// The corners of this face do not lie in one plane, or all of them lie on one line.
    NotFlat {
        /// The index of the face.
        face: usize,
    },
}

impl fmt::Display for SolidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open { face } => write!(f, "an edge of face {face} does not fit to a neighbor"),
            Self::NotFlat { face } => write!(f, "face {face} is not flat"),
        }
    }
}

impl std::error::Error for SolidError {}

/// A line where two faces meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    /// The two points at its ends.
    pub ends: [u32; 2],
    /// The two faces that meet here.
    pub faces: [u32; 2],
    /// Whether the faces meet at more than 30°. Smooth edges come from round holes, for example,
    /// which are made of many narrow faces.
    pub sharp: bool,
}

/// A solid with flat faces. A face may have holes.
///
/// # Examples
///
/// ```
/// use algorithms::circuits::drawing::{Solid, View};
///
/// // An L-shaped profile, 30 deep. From above, the step is one more line.
/// let profile = [[0., 0.], [40., 0.], [40., 10.], [15., 10.], [15., 25.], [0., 25.]];
/// let solid = Solid::extrude(&profile, &[], 30.0)?;
/// let lines = solid.look(View::TOP).lines();
/// assert_eq!(lines.len(), 5);
/// assert!(lines.iter().all(|line| !line.hidden));
/// # Ok::<(), algorithms::circuits::drawing::SolidError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    points: Vec<Point>,
    /// The borders of all faces, as steps from point to point. The steps of face `f` are
    /// `steps[starts[f]..starts[f + 1]]`.
    steps: Vec<[u32; 2]>,
    starts: Vec<usize>,
    /// The direction in which each face looks, with the length 1.
    normals: Vec<Point>,
    edges: Vec<Edge>,
    /// The largest coordinate, which sets the scale for rounding errors.
    size: f64,
}

impl Solid {
    /// Builds a solid from its faces.
    ///
    /// Each face is a list of loops. Seen from outside, the first loop runs counterclockwise
    /// around the face, and the others run clockwise around its holes. Points with the same
    /// coordinates become one point.
    ///
    /// # Errors
    ///
    /// If a face is not flat, or if the faces leave a gap.
    pub fn new(faces: &[Vec<Vec<Point>>]) -> Result<Self, SolidError> {
        let mut points = Vec::new();
        let mut known = HashMap::new();
        let mut number_of = |point: Point| {
            // Adding 0 turns −0 into 0, which has other bits.
            *known
                .entry(point.map(|x| (x + 0.0).to_bits()))
                .or_insert_with(|| {
                    points.push(point);
                    points.len() as u32 - 1
                })
        };
        let mut steps = Vec::new();
        let mut starts = vec![0];
        for face in faces {
            for corners in face {
                let ids: Vec<u32> = corners.iter().map(|&p| number_of(p)).collect();
                steps.extend((0..ids.len()).map(|i| [ids[i], ids[(i + 1) % ids.len()]]));
            }
            starts.push(steps.len());
        }
        let size = points.iter().flatten().fold(0.0_f64, |m, x| m.max(x.abs()));
        let mut normals = Vec::with_capacity(faces.len());
        for (face, range) in starts.windows(2).enumerate() {
            let border = &steps[range[0]..range[1]];
            let normal = normal_of(border, &points).ok_or(SolidError::NotFlat { face })?;
            let height = |step: &[u32; 2]| dot(normal, points[step[0] as usize]);
            let flat = |step: &[u32; 2]| (height(step) - height(&border[0])).abs() < 1e-9 * size;
            if !border.iter().all(flat) {
                return Err(SolidError::NotFlat { face });
            }
            normals.push(normal);
        }
        let mut solid = Self {
            points,
            steps,
            starts,
            normals,
            edges: Vec::new(),
            size,
        };
        solid.edges = solid.find_edges()?;
        Ok(solid)
    }

    /// Moves an outline in the plane of x and y along z, from 0 to `depth`. The outline and its
    /// holes may run in any direction.
    ///
    /// # Errors
    ///
    /// If the outline has no area, or if `depth` is not above 0.
    pub fn extrude(
        outline: &[[f64; 2]],
        holes: &[&[[f64; 2]]],
        depth: f64,
    ) -> Result<Self, SolidError> {
        let turned = |corners: &[[f64; 2]], positive: bool| {
            let mut corners = corners.to_vec();
            if (area(&corners) > 0.0) != positive {
                corners.reverse();
            }
            corners
        };
        let mut loops = vec![turned(outline, true)];
        loops.extend(holes.iter().map(|hole| turned(hole, false)));
        let lift = |z: f64| move |&[x, y]: &[f64; 2]| [x, y, z];
        let front = loops.iter().map(|l| l.iter().map(lift(depth)).collect());
        let back = loops
            .iter()
            .map(|l| l.iter().rev().map(lift(0.0)).collect());
        let mut faces = vec![front.collect(), back.collect()];
        for corners in &loops {
            for (i, &[x0, y0]) in corners.iter().enumerate() {
                let [x1, y1] = corners[(i + 1) % corners.len()];
                let side = [
                    [x0, y0, 0.0],
                    [x1, y1, 0.0],
                    [x1, y1, depth],
                    [x0, y0, depth],
                ];
                faces.push(vec![side.to_vec()]);
            }
        }
        Self::new(&faces)
    }

    /// Finds the two faces of each edge.
    fn find_edges(&self) -> Result<Vec<Edge>, SolidError> {
        let mut face_of = HashMap::new();
        for face in 0..self.faces() {
            for &step in self.border(face) {
                if step[0] == step[1] || face_of.insert(step, face).is_some() {
                    return Err(SolidError::Open { face });
                }
            }
        }
        let mut edges = Vec::with_capacity(self.steps.len() / 2);
        for face in 0..self.faces() {
            for &[a, b] in self.border(face) {
                let &other = face_of.get(&[b, a]).ok_or(SolidError::Open { face })?;
                if a < b {
                    let angle = dot(self.normals[face], self.normals[other]);
                    edges.push(Edge {
                        ends: [a, b],
                        faces: [face as u32, other as u32],
                        sharp: angle < 30_f64.to_radians().cos(),
                    });
                }
            }
        }
        Ok(edges)
    }

    /// The corners of all faces, each of them once.
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// The lines between the faces.
    #[must_use]
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// The number of faces.
    #[must_use]
    pub fn faces(&self) -> usize {
        self.starts.len() - 1
    }

    /// The border of a face, as steps from point to point. A new loop starts where a step does not
    /// go on from the one before.
    #[must_use]
    pub fn border(&self, face: usize) -> &[[u32; 2]] {
        &self.steps[self.starts[face]..self.starts[face + 1]]
    }

    /// The direction in which a face looks, with the length 1.
    #[must_use]
    pub fn normal(&self, face: usize) -> Point {
        self.normals[face]
    }

    /// Prepares a picture of the solid.
    #[must_use]
    pub fn look(&self, view: View) -> Picture<'_> {
        let toward = view.toward();
        Picture {
            solid: self,
            seen: self.points.iter().map(|&p| view.project(p)).collect(),
            front: self
                .normals
                .iter()
                .map(|&n| dot(n, toward) > 1e-9)
                .collect(),
            normals: self.normals.iter().map(|&n| view.project(n)).collect(),
        }
    }

    /// Draws the front view, the top view and a side view at their usual places.
    ///
    /// The lower left corner of the front view is at (0, 0), and `gap` is the space between the
    /// views. The top view shares its x with the front view, and the side view its y.
    #[must_use]
    pub fn sheet(&self, projection: Projection, gap: f64) -> Sheet {
        let [mut low, mut high] = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for point in &self.points {
            for k in 0..3 {
                low[k] = low[k].min(point[k]);
                high[k] = high[k].max(point[k]);
            }
        }
        let [width, height, depth] = [0, 1, 2].map(|k| high[k] - low[k]);
        let (side, top) = match projection {
            Projection::ThirdAngle => (View::RIGHT, height + gap),
            Projection::FirstAngle => (View::LEFT, -gap - depth),
        };
        let place = |view: View, corner: [f64; 2]| {
            let [a, b] = [low, high].map(|p| view.project(p));
            let shift = [0, 1].map(|k| corner[k] - a[k].min(b[k]));
            let mut lines = self.look(view).lines();
            for end in lines.iter_mut().flat_map(|l| [&mut l.from, &mut l.to]) {
                *end = [end[0] + shift[0], end[1] + shift[1]];
            }
            Placed {
                view,
                corner,
                size: [0, 1].map(|k| (b[k] - a[k]).abs()),
                lines,
            }
        };
        Sheet {
            front: place(View::FRONT, [0.0, 0.0]),
            top: place(View::TOP, [0.0, top]),
            side: place(side, [width + gap, 0.0]),
            extent: [width, height, depth],
        }
    }
}

/// The direction from which somebody looks at a solid, without perspective.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The direction in space that points right in the picture. It has the length 1.
    pub right: Point,
    /// The direction in space that points up in the picture. It has the length 1.
    pub up: Point,
}

impl View {
    /// From the front.
    pub const FRONT: Self = Self::new([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    /// From above, with the front at the bottom of the picture.
    pub const TOP: Self = Self::new([1.0, 0.0, 0.0], [0.0, 0.0, -1.0]);
    /// From the right side.
    pub const RIGHT: Self = Self::new([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
    /// From the left side.
    pub const LEFT: Self = Self::new([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);

    const fn new(right: Point, up: Point) -> Self {
        Self { right, up }
    }

    /// Starts in front, goes around the solid to the right by `yaw`, and then up by `pitch`, in
    /// radians.
    #[must_use]
    pub fn around(yaw: f64, pitch: f64) -> Self {
        let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
        Self::new([cy, 0.0, -sy], [-sp * sy, cp, -sp * cy])
    }

    /// The direction from the solid to the viewer.
    #[must_use]
    pub fn toward(&self) -> Point {
        cross(self.right, self.up)
    }

    /// Position in the picture, and then how close it is to the viewer.
    #[must_use]
    pub fn project(&self, p: Point) -> Point {
        [dot(p, self.right), dot(p, self.up), dot(p, self.toward())]
    }
}

/// Where the views go on the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Projection {
    /// Usual in North America. The view from above is above, and the view from the right is on
    /// the right.
    ThirdAngle,
    /// Usual in Europe and Asia. The view from above is below, and the view from the left is on
    /// the right, as if the solid rolled over the sheet.
    FirstAngle,
}

/// Three views that share their coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// The view from the front.
    pub front: Placed,
    /// The view from above.
    pub top: Placed,
    /// The view from the right or, in first-angle projection, from the left.
    pub side: Placed,
    /// The overall dimensions: width, height and depth.
    pub extent: Point,
}

/// A view at its place on the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// From where it was drawn.
    pub view: View,
    /// Its lower left corner.
    pub corner: [f64; 2],
    /// Its width and height.
    pub size: [f64; 2],
    /// Its lines, in the coordinates of the sheet.
    pub lines: Vec<Line>,
}

/// A line of a drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// Its start.
    pub from: [f64; 2],
    /// Its end.
    pub to: [f64; 2],
    /// Whether something lies in front of it.
    pub hidden: bool,
}

/// A stretch of a line, where 0 is its start and 1 its end.
pub type Stretch = [f64; 2];

/// A solid as seen from one side.
#[derive(Debug, Clone)]
pub struct Picture<'a> {
    solid: &'a Solid,
    /// The points: right, up, and toward the viewer.
    seen: Vec<Point>,
    /// Whether each face looks at the viewer. Only these can hide something.
    front: Vec<bool>,
    normals: Vec<Point>,
}

impl Picture<'_> {
    /// Whether a face looks at the viewer.
    #[must_use]
    pub fn faces_viewer(&self, face: usize) -> bool {
        self.front[face]
    }

    /// Whether an edge belongs into the drawing: it is sharp, or the surface turns away there.
    #[must_use]
    pub fn draws(&self, edge: &Edge) -> bool {
        edge.sharp || self.front[edge.faces[0] as usize] != self.front[edge.faces[1] as usize]
    }

    /// The stretches of an edge that lie behind one face.
    #[must_use]
    pub fn hidden_by(&self, edge: &Edge, face: usize) -> Vec<Stretch> {
        let mut found = Vec::new();
        if !self.front[face] || edge.faces.contains(&(face as u32)) {
            return found;
        }
        let [a, b] = edge.ends.map(|end| self.seen[end as usize]);
        let along = [b[0] - a[0], b[1] - a[1]];
        let border = self.solid.border(face);
        let corner = |id: u32| self.seen[id as usize];

        // How far the edge is behind the plane of the face, at its start and at its end.
        let normal = self.normals[face];
        let plane = dot(normal, corner(border[0][0]));
        let [start, end] = [a, b].map(|p| (plane - dot(normal, p)) / normal[2]);
        let near = 1e-9 * self.solid.size;
        if start.max(end) <= near {
            return found;
        }
        let through = (near - start) / (end - start);
        let first = if start > near { 0.0 } else { through };
        let last = if end > near { 1.0 } else { through };

        // The edge can only appear or disappear where it crosses the border of the face.
        let mut cuts = vec![first, last];
        for step in border {
            let [p, q] = step.map(corner);
            let side = [q[0] - p[0], q[1] - p[1]];
            let away = [p[0] - a[0], p[1] - a[1]];
            let area = cross_2d(along, side);
            let at = cross_2d(away, side) / area;
            let on_side = cross_2d(away, along) / area;
            // Parallel lines have the area 0, which gives infinity or NaN here.
            if at > first && at < last && (-1e-9..=1.0 + 1e-9).contains(&on_side) {
                cuts.push(at);
            }
        }
        cuts.sort_unstable_by(f64::total_cmp);
        for pair in cuts.windows(2) {
            let middle = 0.5 * (pair[0] + pair[1]);
            let point = [a[0] + middle * along[0], a[1] + middle * along[1]];
            if pair[1] > pair[0] && self.covers(border, point) {
                found.push([pair[0], pair[1]]);
            }
        }
        unite(&mut found, 1e-9);
        found
    }

    /// Whether a point of the picture lies inside of a face or on its border.
    fn covers(&self, border: &[[u32; 2]], [x, y]: [f64; 2]) -> bool {
        let near = 1e-9 * self.solid.size;
        let mut inside = false;
        for step in border {
            let [p, q] = step.map(|id| self.seen[id as usize]);
            let side = [q[0] - p[0], q[1] - p[1]];
            let away = [x - p[0], y - p[1]];
            let length = side[0].hypot(side[1]);
            let share = (side[0] * away[0] + side[1] * away[1]) / (length * length);
            if (0.0..=1.0).contains(&share) && cross_2d(side, away).abs() <= near * length {
                return true;
            }
            // A ray to the right crosses the border an odd number of times.
            if (p[1] > y) != (q[1] > y) && x < p[0] + side[0] * (y - p[1]) / side[1] {
                inside = !inside;
            }
        }
        inside
    }

    /// All hidden stretches of an edge, sorted and without overlaps.
    #[must_use]
    pub fn hidden(&self, edge: &Edge) -> Vec<Stretch> {
        let faces = 0..self.solid.faces();
        let mut all: Vec<_> = faces.flat_map(|f| self.hidden_by(edge, f)).collect();
        unite(&mut all, 1e-7);
        all
    }

    /// The faces that look at the viewer, from back to front. Painted in this order, each face
    /// covers what is behind it.
    ///
    /// If some faces cover each other in a circle, which convex parts never do, one of them comes
    /// too early.
    #[must_use]
    pub fn painting_order(&self) -> Vec<usize> {
        let mut left: Vec<_> = (0..self.solid.faces()).filter(|&f| self.front[f]).collect();
        let mut order = Vec::with_capacity(left.len());
        while !left.is_empty() {
            let free = |&f: &usize| !left.iter().any(|&g| f != g && self.is_in_front(f, g));
            let next = left.iter().position(free).unwrap_or(0);
            order.push(left.swap_remove(next));
        }
        order
    }

    /// Whether a face covers a part of another one. Then it hides a piece of the other border, or
    /// it lies in front of the middle, and all its corners do.
    fn is_in_front(&self, face: usize, other: usize) -> bool {
        let border = self.solid.border(other);
        let normal = self.normals[other];
        let height = |id: u32| dot(normal, self.seen[id as usize]);
        let near = 1e-9 * self.solid.size;
        let corner_in_front = self.solid.border(face).iter().any(|&[id, _]| {
            let [x, y, _] = self.seen[id as usize];
            height(id) > height(border[0][0]) + near && self.covers(border, [x, y])
        });
        corner_in_front
            || self.solid.edges.iter().any(|edge| {
                edge.faces.contains(&(other as u32)) && !self.hidden_by(edge, face).is_empty()
            })
    }

    /// The lines of the drawing.
    ///
    /// Lines on top of each other become one. If one of them is visible, the result is visible.
    #[must_use]
    pub fn lines(&self) -> Vec<Line> {
        let short = 1e-6 * self.solid.size;
        let mut tracks: Vec<Track> = Vec::new();
        for edge in self.solid.edges.iter().filter(|edge| self.draws(edge)) {
            let [a, b] = edge.ends.map(|end| self.seen[end as usize]);
            let length = (b[0] - a[0]).hypot(b[1] - a[1]);
            if length < short {
                continue; // The edge points at the viewer.
            }
            let known = tracks.iter().position(|track| {
                let off = |p: Point| track.locate([p[0], p[1]])[1].abs();
                off(a) < short && off(b) < short
            });
            let track = known.unwrap_or_else(|| {
                tracks.push(Track {
                    start: [a[0], a[1]],
                    direction: [(b[0] - a[0]) / length, (b[1] - a[1]) / length],
                    visible: Vec::new(),
                    hidden: Vec::new(),
                });
                tracks.len() - 1
            });
            let track = &mut tracks[track];
            let [from, to] = [a, b].map(|p| track.locate([p[0], p[1]])[0]);
            let on_track = |stretch: Stretch| {
                let [s, t] = stretch.map(|x| from + x * (to - from));
                [s.min(t), s.max(t)]
            };
            let hidden = self.hidden(edge);
            let visible = without(&[[0.0, 1.0]], &hidden);
            track.visible.extend(visible.into_iter().map(on_track));
            track.hidden.extend(hidden.into_iter().map(on_track));
        }
        let mut lines = Vec::new();
        for mut track in tracks {
            unite(&mut track.visible, short);
            unite(&mut track.hidden, short);
            let hidden = without(&track.hidden, &track.visible);
            for (stretches, hidden) in [(track.visible, false), (hidden, true)] {
                for [s, t] in stretches.into_iter().filter(|[s, t]| t - s > short) {
                    let [from, to] =
                        [s, t].map(|at| [0, 1].map(|k| track.start[k] + at * track.direction[k]));
                    lines.push(Line { from, to, hidden });
                }
            }
        }
        lines
    }
}

/// A straight line without ends, with everything that was drawn on it.
struct Track {
    start: [f64; 2],
    direction: [f64; 2],
    visible: Vec<Stretch>,
    hidden: Vec<Stretch>,
}

impl Track {
    /// How far a point is along the track, and how far beside it.
    fn locate(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let away = [x - self.start[0], y - self.start[1]];
        let along = away[0] * self.direction[0] + away[1] * self.direction[1];
        [along, cross_2d(self.direction, away)]
    }
}

/// Sorts stretches, and joins those that overlap or have a gap of at most `gap`.
fn unite(stretches: &mut Vec<Stretch>, gap: f64) {
    stretches.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
    stretches.dedup_by(|next, last| {
        let joined = next[0] <= last[1] + gap;
        if joined {
            last[1] = last[1].max(next[1]);
        }
        joined
    });
}

/// What is left of `stretches` after cutting out `holes`. Both are sorted and without overlaps.
fn without(stretches: &[Stretch], holes: &[Stretch]) -> Vec<Stretch> {
    let mut left = Vec::new();
    for &[mut start, end] in stretches {
        for &[from, to] in holes {
            if to > start && from < end {
                if from > start {
                    left.push([start, from]);
                }
                start = to;
            }
        }
        if start < end {
            left.push([start, end]);
        }
    }
    left
}

/// The direction of a face from its border, after Newell. `None` if it has no area.
fn normal_of(border: &[[u32; 2]], points: &[Point]) -> Option<Point> {
    let origin = points[border.first()?[0] as usize];
    let mut sum = [0.0; 3];
    for step in border {
        let [p, q] = step.map(|id| {
            let point = points[id as usize];
            [0, 1, 2].map(|k| point[k] - origin[k])
        });
        let part = cross(p, q);
        for k in 0..3 {
            sum[k] += part[k];
        }
    }
    let length = dot(sum, sum).sqrt();
    (length > 0.0).then(|| sum.map(|x| x / length))
}

/// Twice the area of a loop, positive if it runs counterclockwise.
fn area(corners: &[[f64; 2]]) -> f64 {
    let next = corners.iter().cycle().skip(1);
    corners
        .iter()
        .zip(next)
        .map(|(&p, &q)| cross_2d(p, q))
        .sum()
}

fn cross_2d(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

const fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
