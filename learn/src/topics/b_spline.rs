//! Bindings of `algorithms::shapes::b_spline` for the page about B-spline surfaces.

use std::f64::consts::FRAC_1_SQRT_2;

use algorithms::shapes::b_spline::{Basis, Curve, Point, Surface};
use wasm_bindgen::prelude::*;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// `count` places from one end to the other.
fn places([start, end]: [f64; 2], count: usize) -> impl Iterator<Item = f64> + Clone {
    let last = (count.max(2) - 1) as f64;
    (0..count.max(2)).map(move |i| start + (end - start) * i as f64 / last)
}

/// A flat curve with its hat functions.
#[wasm_bindgen]
pub struct SplineLine {
    curve: Curve,
}

#[wasm_bindgen]
impl SplineLine {
    /// `knots` is `ends`, `even` or `corner`. Points come as x and y.
    #[wasm_bindgen(constructor)]
    pub fn new(knots: &str, degree: usize, points: &[f64]) -> Result<Self, String> {
        let points: Vec<Point> = points
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[x, y]| [x, y, 0.0, 1.0])
            .collect();
        let basis = match knots {
            "ends" => Basis::clamped(points.len(), degree),
            "even" => Basis::even(points.len(), degree),
            "corner" => with_corner(points.len(), degree),
            _ => return Err(format!("unknown knots {knots}")),
        };
        let curve = Curve::new(basis.map_err(text)?, points).map_err(text)?;
        Ok(Self { curve })
    }

    /// Adds a knot without a change of the curve.
    pub fn insert(&mut self, t: f64) -> Result<(), String> {
        self.curve.insert(t).map_err(text)
    }

    #[wasm_bindgen(js_name = movePoint)]
    pub fn move_point(&mut self, index: usize, x: f64, y: f64) -> Result<(), String> {
        let mut points = self.curve.points().to_vec();
        let point = points.get_mut(index).ok_or("there is no such point")?;
        [point[0], point[1]] = [x, y];
        self.curve = Curve::new(self.curve.basis().clone(), points).map_err(text)?;
        Ok(())
    }

    /// The control points as x and y.
    pub fn points(&self) -> Vec<f64> {
        let points = self.curve.points().iter();
        points.flat_map(|&[x, y, ..]| [x, y]).collect()
    }

    /// The knots.
    pub fn knots(&self) -> Vec<f64> {
        self.curve.basis().knots().to_vec()
    }

    /// Where the curve starts and ends.
    pub fn domain(&self) -> Vec<f64> {
        self.curve.basis().domain().to_vec()
    }

    /// The part of the curve that a control point can move: from and to.
    pub fn reach(&self, index: usize) -> Result<Vec<f64>, String> {
        if index >= self.curve.points().len() {
            return Err("there is no such point".into());
        }
        Ok(self.curve.basis().reach(index).to_vec())
    }

    /// The place at `t` as x and y.
    pub fn at(&self, t: f64) -> Vec<f64> {
        self.curve.at(t)[..2].to_vec()
    }

    /// `count` places between two knots, as x and y.
    pub fn line(&self, from: f64, to: f64, count: usize) -> Vec<f64> {
        let points = places([from, to], count).map(|t| self.curve.at(t));
        points.flat_map(|[x, y, _]| [x, y]).collect()
    }

    /// How strong each control point pulls at `t`.
    pub fn pulls(&self, t: f64) -> Vec<f64> {
        let (first, values) = self.curve.basis().values(t);
        let mut all = vec![0.0; self.curve.points().len()];
        let used = first..=first + self.curve.basis().degree();
        all[used].iter_mut().zip(values).for_each(|(a, b)| *a = b);
        all
    }
}

/// Knots like those of a curve through both ends, but the middle one counts `degree` times. There
/// the curve goes through a control point and may have a corner.
fn with_corner(
    points: usize,
    degree: usize,
) -> Result<Basis, algorithms::shapes::b_spline::SplineError> {
    let ends = Basis::clamped(points, degree)?;
    let mut knots = ends.knots().to_vec();
    // The control point in the middle has the hat that starts `degree` knots before the corner.
    let first = points / 2 + 1;
    if (degree + 1..points).contains(&first) && first + degree <= points {
        for (i, knot) in knots.iter_mut().enumerate() {
            let place = if i < first {
                i.max(degree) - degree
            } else if i < first + degree {
                first - degree
            } else {
                i.min(points) + 1 - 2 * degree
            };
            *knot = place as f64;
        }
        let end = knots[points];
        knots.iter_mut().for_each(|knot| *knot /= end);
    }
    Basis::new(degree, knots)
}

/// Triangles between a net of `side` × `side` places.
fn triangles(side: usize, flip: bool) -> Vec<u32> {
    let mut all = Vec::with_capacity(6 * (side - 1) * (side - 1));
    for row in 0..side - 1 {
        for column in 0..side - 1 {
            let a = (row * side + column) as u32;
            let (b, c, d) = (a + 1, a + side as u32, a + side as u32 + 1);
            let [b, c] = if flip { [c, b] } else { [b, c] };
            all.extend([a, c, d, a, d, b]);
        }
    }
    all
}

fn spots(surface: &Surface, side: usize) -> impl Iterator<Item = (f64, f64)> {
    let [u, v] = [0, 1].map(|k| surface.basis()[k].domain());
    places(v, side).flat_map(move |v| places(u, side).map(move |u| (u, v)))
}

fn flat(points: &[Point]) -> Vec<f64> {
    points.iter().flatten().copied().collect()
}

/// A sheet over a net of 8 × 8 control points.
#[wasm_bindgen]
pub struct SplineSheet {
    surface: Surface,
    side: usize,
}

/// Points of the net in each direction.
const NET: usize = 8;

#[wasm_bindgen]
impl SplineSheet {
    /// `net` is `hill`, `wave` or `flat`, and the sheet has `side` × `side` corners of triangles.
    #[wasm_bindgen(constructor)]
    pub fn new(net: &str, degree: usize, side: usize) -> Result<Self, String> {
        // The wave is a product of two rows of numbers, the hill a few points of the net.
        const WAVE: [f64; NET] = [0.0, 1.6, 1.6, 0.2, -1.4, -1.4, 0.0, 0.8];
        const FADE: [f64; NET] = [0.3, 0.5, 0.9, 1.2, 1.2, 0.9, 0.5, 0.3];
        let height = |i: usize, j: usize| match (net, i, j) {
            ("hill", 2, 2) => Some(3.0),
            ("hill", 2 | 3, 2 | 3) => Some(1.6),
            ("hill", 6 | 7, 5..) => Some(1.2),
            ("hill" | "flat", ..) => Some(0.0),
            ("wave", ..) => Some(WAVE[i] * FADE[j]),
            _ => None,
        };
        let middle = 0.5 * (NET - 1) as f64;
        let points: Option<Vec<Point>> = (0..NET * NET)
            .map(|k| {
                let (i, j) = (k % NET, k / NET);
                Some([i as f64 - middle, height(i, j)?, j as f64 - middle, 1.0])
            })
            .collect();
        let points = points.ok_or_else(|| format!("unknown net {net}"))?;
        let basis = Basis::clamped(NET, degree).map_err(text)?;
        let surface = Surface::new([basis.clone(), basis], points).map_err(text)?;
        Ok(Self {
            surface,
            side: side.clamp(2, 200),
        })
    }

    /// Control points as x, y, z and weight, row by row.
    pub fn points(&self) -> Vec<f64> {
        flat(self.surface.points())
    }

    /// Moves a control point and changes its weight.
    #[wasm_bindgen(js_name = setPoint)]
    pub fn set_point(
        &mut self,
        index: usize,
        x: f64,
        y: f64,
        z: f64,
        weight: f64,
    ) -> Result<(), String> {
        self.surface
            .set_point(index, [x, y, z, weight])
            .map_err(text)
    }

    #[wasm_bindgen(getter)]
    pub fn positions(&self) -> Vec<f32> {
        spots(&self.surface, self.side)
            .flat_map(|(u, v)| self.surface.at(u, v).map(|x| x as f32))
            .collect()
    }

    #[wasm_bindgen(getter)]
    pub fn indices(&self) -> Vec<u32> {
        triangles(self.side, false)
    }

    /// How strong a control point pulls at each corner of the triangles, from 0 to 1.
    pub fn pulls(&self, index: usize) -> Result<Vec<f32>, String> {
        if index >= NET * NET {
            return Err("there is no such point".into());
        }
        let pull = |(u, v)| self.surface.pull(index, u, v) as f32;
        Ok(spots(&self.surface, self.side).map(pull).collect())
    }

    /// The part of the sheet that a control point can move, from 0 to 1.
    pub fn share(&self, index: usize) -> Result<f64, String> {
        if index >= NET * NET {
            return Err("there is no such point".into());
        }
        let part = |k: usize, point: usize| {
            let [from, to] = self.surface.basis()[k].reach(point);
            to - from
        };
        Ok(part(0, index % NET) * part(1, index / NET))
    }

    /// The lines where two pieces meet. Each has `count` points with x, y and z.
    pub fn seams(&self, count: usize) -> Vec<f64> {
        seams(&self.surface, count)
    }
}

fn seams(surface: &Surface, count: usize) -> Vec<f64> {
    let mut all = Vec::new();
    for across in 0..2 {
        let [along, other] = [0, 1].map(|k| &surface.basis()[(across + k) % 2]);
        let mut knots = other.knots()[other.degree()..=other.count()].to_vec();
        knots.dedup();
        for knot in knots {
            for t in places(along.domain(), count) {
                let (u, v) = if across == 0 { (t, knot) } else { (knot, t) };
                all.extend(surface.at(u, v));
            }
        }
    }
    all
}

/// A shape that a turning curve makes, with a weight that makes it round or not.
#[wasm_bindgen]
pub struct SplineRound {
    surface: Surface,
    profile: Curve,
    shape: Round,
    side: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Round {
    Ball,
    Ring,
    Vase,
}

/// Radius of the ring and of its tube.
const RING: [f64; 2] = [1.0, 0.42];

#[wasm_bindgen]
impl SplineRound {
    /// `shape` is `ball`, `ring` or `vase`. `weight` is the weight of the points at the corners.
    #[wasm_bindgen(constructor)]
    pub fn new(shape: &str, weight: f64, side: usize) -> Result<Self, String> {
        if !(weight > 0.0 && weight.is_finite()) {
            return Err("the weight must be positive".into());
        }
        let circle = Curve::ring(weight);
        let (shape, profile) = match shape {
            // Half a circle from the top down, on the side of +x.
            "ball" => {
                let knots = vec![0.0, 0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0];
                let half = circle.points()[..5]
                    .iter()
                    .map(|&[x, y, z, w]| [y, x, z, w]);
                let basis = Basis::new(2, knots).map_err(text)?;
                (Round::Ball, Curve::new(basis, half.collect()))
            }
            "ring" => {
                let [radius, tube] = RING;
                let moved = circle
                    .points()
                    .iter()
                    .map(|&[x, y, z, w]| [radius + tube * x, -tube * y, z, w]);
                (
                    Round::Ring,
                    Curve::new(circle.basis().clone(), moved.collect()),
                )
            }
            "vase" => {
                let points = [
                    [0.34, 1.15],
                    [0.2, 0.75],
                    [0.25, 0.4],
                    [1.05, 0.15],
                    [0.75, -0.85],
                    [0.42, -1.0],
                ];
                let points = points.map(|[x, y]| [x, y, 0.0, 1.0]).to_vec();
                let basis = Basis::clamped(points.len(), 3).map_err(text)?;
                (Round::Vase, Curve::new(basis, points))
            }
            _ => return Err(format!("unknown shape {shape}")),
        };
        let profile = profile.map_err(text)?;
        Ok(Self {
            surface: Surface::revolve(&profile, weight),
            profile,
            shape,
            side: side.clamp(2, 200),
        })
    }

    /// The weight that makes circles.
    #[wasm_bindgen(js_name = roundWeight)]
    pub fn round_weight() -> f64 {
        FRAC_1_SQRT_2
    }

    /// Control points as x, y, z and weight. `columns` of them are along the turning curve.
    pub fn points(&self) -> Vec<f64> {
        flat(self.surface.points())
    }

    #[wasm_bindgen(getter)]
    pub fn columns(&self) -> usize {
        self.profile.points().len()
    }

    #[wasm_bindgen(getter)]
    pub fn positions(&self) -> Vec<f32> {
        spots(&self.surface, self.side)
            .flat_map(|(u, v)| self.surface.at(u, v).map(|x| x as f32))
            .collect()
    }

    #[wasm_bindgen(getter)]
    pub fn indices(&self) -> Vec<u32> {
        triangles(self.side, true)
    }

    /// The lines where two pieces meet. Each has `count` points with x, y and z.
    pub fn seams(&self, count: usize) -> Vec<f64> {
        seams(&self.surface, count)
    }

    /// The distance from the truly round shape at each corner of the triangles. It is positive
    /// outside of the round shape.
    pub fn errors(&self) -> Vec<f64> {
        let error = |(u, v)| {
            let [x, y, z] = self.surface.at(u, v);
            let radius = x.hypot(z);
            match self.shape {
                Round::Ball => radius.hypot(y) - 1.0,
                Round::Ring => (radius - RING[0]).hypot(y) - RING[1],
                Round::Vase => radius - self.profile.at(u)[0],
            }
        };
        spots(&self.surface, self.side).map(error).collect()
    }
}
