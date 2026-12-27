//! Bindings of `algorithms::optimization::newton` for the page about Newton's method.

use algorithms::fields::lines::contour;
use algorithms::optimization::landscape::{Curve, Landscape, Local};
use algorithms::optimization::newton::{
    Visit, bfgs, flat_place, newton, opens_up, safe_newton, steepest,
};
use wasm_bindgen::prelude::*;

/// Runs one of the methods by its name.
fn walk<const N: usize>(
    method: &str,
    function: &impl Fn([f64; N]) -> Local<N>,
    start: [f64; N],
    most: usize,
) -> Result<Vec<Visit<N>>, String> {
    if !start.iter().all(|x| x.is_finite()) {
        return Err("the start must be a number".into());
    }
    Ok(match method {
        "newton" => newton(function, start, most),
        "safe" => safe_newton(function, start, most),
        "bfgs" => bfgs(function, start, most),
        "steepest" => steepest(function, start, most),
        _ => return Err(format!("unknown method {method}")),
    })
}

/// `count` numbers from one end to the other.
fn line(low: f64, high: f64, count: usize) -> impl Iterator<Item = f64> {
    let last = (count.max(2) - 1) as f64;
    (0..count.max(2)).map(move |i| low + (high - low) * i as f64 / last)
}

/// A walk on a curve over one number.
#[wasm_bindgen]
pub struct NewtonCurve {
    curve: Curve,
    visits: Vec<Visit<1>>,
    truth: f64,
}

#[wasm_bindgen]
impl NewtonCurve {
    /// `curve` is `slide`, `funnel` or `valleys`, and `method` is `newton`, `safe` or `bfgs`.
    #[wasm_bindgen(constructor)]
    pub fn new(curve: &str, method: &str, start: f64, most: usize) -> Result<Self, String> {
        let curve = match curve {
            "slide" => Curve::Slide,
            "funnel" => Curve::Funnel,
            "valleys" => Curve::TwoValleys,
            _ => return Err(format!("unknown curve {curve}")),
        };
        let visits = walk(method, &|x| curve.at(x), [start], most)?;
        // The flat place next to the end, as exact as numbers can be.
        let end = visits.last().map_or(start, |visit| visit.place[0]);
        let near = newton(&|x| curve.at(x), [end], 50);
        let truth = near.last().map_or(end, |visit| visit.place[0]);
        Ok(Self {
            curve,
            visits,
            truth,
        })
    }

    /// For each stop: x, height, slope, curvature, curvature of the parabola, jump, and the part
    /// of the jump that was taken.
    pub fn visits(&self) -> Vec<f64> {
        let numbers = self.visits.iter().flat_map(|v| {
            [
                v.place[0],
                v.at.value,
                v.at.slope[0],
                v.at.curvature[0][0],
                v.bowl[0][0],
                v.jump[0],
                v.part,
            ]
        });
        numbers.collect()
    }

    /// The flat place that is next to the last stop.
    #[wasm_bindgen(getter)]
    pub fn truth(&self) -> f64 {
        self.truth
    }

    /// Points of the curve as x and height.
    pub fn line(&self, low: f64, high: f64, count: usize) -> Vec<f64> {
        line(low, high, count)
            .flat_map(|x| [x, self.curve.at([x]).value])
            .collect()
    }

    /// Points of the parabola that the method uses at a stop.
    pub fn parabola(&self, stop: usize, low: f64, high: f64, count: usize) -> Vec<f64> {
        let Some(visit) = self.visits.get(stop) else {
            return Vec::new();
        };
        line(low, high, count)
            .flat_map(|x| [x, bowl(visit, [x])])
            .collect()
    }
}

/// Height of the bowl that a method used at a stop.
fn bowl<const N: usize>(visit: &Visit<N>, place: [f64; N]) -> f64 {
    let away: [f64; N] = std::array::from_fn(|i| place[i] - visit.place[i]);
    let mut height = visit.at.value;
    for i in 0..N {
        height += visit.at.slope[i] * away[i];
        for j in 0..N {
            height += 0.5 * visit.bowl[i][j] * away[i] * away[j];
        }
    }
    height
}

/// Reads the name of a landscape. `narrow` only matters for `valley`.
pub(super) fn landscape(name: &str, narrow: f64) -> Result<Landscape, String> {
    match name {
        "valley" if (1.0..=1e4).contains(&narrow) => Ok(Landscape::Valley { narrow }),
        "banana" => Ok(Landscape::Banana),
        "four" => Ok(Landscape::FourValleys),
        "hills" => Ok(Landscape::Hills),
        _ => Err(format!("unknown landscape {name}")),
    }
}

/// Part of the plane: left, bottom, right and top.
pub(super) fn area(numbers: &[f64]) -> Result<[f64; 4], String> {
    match *numbers {
        [left, bottom, right, top] if left < right && bottom < top => {
            Ok([left, bottom, right, top])
        }
        _ => Err("an area has a left, bottom, right and top end".into()),
    }
}

/// The middle of each cell of a picture, row by row from the top.
pub(super) fn cells(
    [left, bottom, right, top]: [f64; 4],
    columns: usize,
    rows: usize,
) -> Vec<[f64; 2]> {
    let x = |i: usize| left + (right - left) * (i as f64 + 0.5) / columns as f64;
    let y = |j: usize| top - (top - bottom) * (j as f64 + 0.5) / rows as f64;
    let all = 0..columns * rows;
    all.map(|i| [x(i % columns), y(i / columns)]).collect()
}

/// Heights of a landscape as a picture, from 0 for the lowest place to 1 for the highest.
///
/// The scale is a logarithm, so that valleys show details although the sides are very high. The
/// landscape `hills` has no such sides, so its scale is almost even. `narrow` only matters for
/// `valley`.
#[wasm_bindgen(js_name = landscapePicture)]
pub fn picture(
    name: &str,
    narrow: f64,
    area_: &[f64],
    columns: usize,
    rows: usize,
) -> Result<Vec<f32>, String> {
    let landscape = landscape(name, narrow)?;
    let heights: Vec<f64> = cells(area(area_)?, columns.min(1000), rows.min(1000))
        .into_iter()
        .map(|place| landscape.at(place).value)
        .collect();
    let part = if matches!(landscape, Landscape::Hills) {
        0.5
    } else {
        0.01
    };
    Ok(shades(&heights, part))
}

/// Heights as shades from 0 for the lowest to 1 for the highest, on a scale that is a logarithm.
///
/// Heights above this `part` of the range get closer and closer together.
pub(super) fn shades(heights: &[f64], part: f64) -> Vec<f32> {
    let lowest = heights.iter().fold(f64::INFINITY, |m, &v| m.min(v));
    let highest = heights.iter().fold(f64::NEG_INFINITY, |m, &v| m.max(v));
    let soft = part * (highest - lowest).max(1e-9);
    let whole = (1.0 + (highest - lowest) / soft).ln();
    let scaled = |v: &f64| ((1.0 + (v - lowest) / soft).ln() / whole) as f32;
    heights.iter().map(scaled).collect()
}

/// A walk in a landscape over two numbers.
#[wasm_bindgen]
pub struct NewtonWalk {
    visits: Vec<Visit<2>>,
}

#[wasm_bindgen]
impl NewtonWalk {
    /// `method` is `newton`, `safe`, `bfgs` or `steepest`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, method: &str, x: f64, y: f64, most: usize) -> Result<Self, String> {
        let landscape = landscape(name, 1.0)?;
        let visits = walk(method, &|place| landscape.at(place), [x, y], most.min(2000))?;
        Ok(Self { visits })
    }

    /// For each stop: x, y, height, length of the slope, the jump along x and y, the part of it
    /// that was taken, and 1 if the bowl opens to the top.
    pub fn visits(&self) -> Vec<f64> {
        let numbers = self.visits.iter().flat_map(|v| {
            [
                v.place[0],
                v.place[1],
                v.at.value,
                v.at.slope[0].hypot(v.at.slope[1]),
                v.jump[0],
                v.jump[1],
                v.part,
                f64::from(u8::from(opens_up(&v.bowl))),
            ]
        });
        numbers.collect()
    }

    /// Lines of equal height of the bowl at a stop, as pieces with x and y of both ends.
    ///
    /// The lines are at `parts` of the way down from the stop to the flat place of the bowl.
    #[wasm_bindgen(js_name = bowlLines)]
    pub fn bowl_lines(
        &self,
        stop: usize,
        area_: &[f64],
        parts: &[f64],
        columns: usize,
    ) -> Result<Vec<f64>, String> {
        let [left, bottom, right, top] = area(area_)?;
        let columns = columns.clamp(2, 400);
        let Some(visit) = self.visits.get(stop) else {
            return Ok(Vec::new());
        };
        let Some(jump) = flat_place(visit.at.slope, visit.bowl) else {
            return Ok(Vec::new());
        };
        let start = visit.at.value;
        let flat = bowl(visit, [0, 1].map(|i| visit.place[i] + jump[i]));
        // On a saddle, the slope can lead to a place of the same height.
        if (start - flat).abs() < 1e-14 {
            return Ok(Vec::new());
        }
        let grid: Vec<f64> = line(bottom, top, columns)
            .flat_map(|y| line(left, right, columns).map(move |x| [x, y]))
            .map(|place| bowl(visit, place))
            .collect();
        let step = [
            (right - left) / (columns - 1) as f64,
            (top - bottom) / (columns - 1) as f64,
        ];
        let pieces = parts
            .iter()
            .flat_map(|part| contour(&grid, columns, start + part * (flat - start)));
        Ok(pieces
            .flat_map(|[a, b, c, d]| {
                [
                    left + a * step[0],
                    bottom + b * step[1],
                    left + c * step[0],
                    bottom + d * step[1],
                ]
            })
            .collect())
    }
}

/// Jumps before a start counts as lost.
const PATIENCE: usize = 60;

/// Which start leads to which place, one color for each place.
#[wasm_bindgen]
pub struct NewtonMap {
    landscape: Landscape,
    method: String,
    starts: Vec<[f64; 2]>,
    /// Places where walks have ended, and 0 for a peak, 1 for a pass and 2 for a valley.
    ends: Vec<([f64; 2], u8)>,
    /// Number of the place for each start, or 255 if the walk did not end anywhere.
    colors: Vec<u8>,
    jumps: Vec<u8>,
}

#[wasm_bindgen]
impl NewtonMap {
    #[wasm_bindgen(constructor)]
    pub fn new(
        name: &str,
        method: &str,
        area_: &[f64],
        columns: usize,
        rows: usize,
    ) -> Result<Self, String> {
        let landscape = landscape(name, 1.0)?;
        walk(method, &|place| landscape.at(place), [0.0, 0.0], 0)?;
        if columns * rows > 1_000_000 {
            return Err("the picture is too large".into());
        }
        Ok(Self {
            landscape,
            method: method.into(),
            starts: cells(area(area_)?, columns, rows),
            ends: Vec::new(),
            colors: Vec::new(),
            jumps: Vec::new(),
        })
    }

    /// Walks from the next `count` starts. Returns whether the picture is complete.
    pub fn run(&mut self, count: usize) -> bool {
        let first = self.colors.len();
        let last = self.starts.len().min(first + count);
        for i in first..last {
            let function = |place| self.landscape.at(place);
            // The name was checked at the start.
            let visits = walk(&self.method, &function, self.starts[i], PATIENCE);
            let end = visits.ok().and_then(|visits| {
                let last = visits.last().copied()?;
                Some((last, visits.len() - 1))
            });
            let (color, jumps) = end.map_or((255, PATIENCE), |(visit, jumps)| {
                (self.number_of(&visit), jumps)
            });
            self.colors.push(color);
            self.jumps.push(jumps as u8);
        }
        last == self.starts.len()
    }

    fn number_of(&mut self, end: &Visit<2>) -> u8 {
        let [x, y] = end.place;
        let steep = end.at.slope[0].hypot(end.at.slope[1]);
        if steep.is_nan() || steep > 1e-5 {
            return 255;
        }
        let known = self
            .ends
            .iter()
            .position(|([a, b], _)| (a - x).hypot(b - y) < 1e-2);
        if let Some(number) = known {
            return number as u8;
        }
        let [[a, b], [c, d]] = end.at.curvature;
        let kind = if a * d - b * c < 0.0 {
            1
        } else if a > 0.0 {
            2
        } else {
            0
        };
        if self.ends.len() >= 254 {
            return 255;
        }
        self.ends.push((end.place, kind));
        (self.ends.len() - 1) as u8
    }

    /// For each place: x, y, and 0 for a peak, 1 for a pass or 2 for a valley.
    pub fn ends(&self) -> Vec<f64> {
        let numbers = self.ends.iter();
        numbers
            .flat_map(|&([x, y], kind)| [x, y, f64::from(kind)])
            .collect()
    }

    /// Number of the place for each start so far. 255 means that the walk was lost.
    pub fn colors(&self) -> Vec<u8> {
        self.colors.clone()
    }

    /// Jumps from each start so far.
    pub fn jumps(&self) -> Vec<u8> {
        self.jumps.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const METHODS: [&str; 4] = ["newton", "safe", "bfgs", "steepest"];

    #[test]
    fn the_map_finds_all_flat_places() {
        let area = [-5.0, -5.0, 5.0, 5.0];
        let kinds = |method: &str| {
            let mut map = NewtonMap::new("four", method, &area, 60, 60).unwrap();
            while !map.run(700) {}
            assert_eq!(map.colors().len(), 3600);
            let mut kinds: Vec<_> = map
                .ends()
                .as_chunks()
                .0
                .iter()
                .map(|[_, _, kind]| *kind)
                .collect();
            kinds.sort_by(f64::total_cmp);
            kinds
        };
        // One peak, four passes and four valleys.
        assert_eq!(
            kinds("newton"),
            [0.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0]
        );
        assert_eq!(kinds("safe"), [2.0; 4]);
    }

    #[test]
    fn walks_stay_numbers_from_every_start() {
        for name in ["banana", "four", "hills"] {
            for method in METHODS {
                for x in [-6.0, -0.5, 0.0, 6.0] {
                    for y in [-6.0, 0.3, 6.0] {
                        let walk = NewtonWalk::new(name, method, x, y, 60).unwrap();
                        assert!(walk.visits().iter().all(|v| v.is_finite()));
                        let area = [-6.0, -6.0, 6.0, 6.0];
                        let lines = walk.bowl_lines(0, &area, &[0.0, 0.5], 40).unwrap();
                        assert!(lines.iter().all(|v| v.abs() <= 6.0 + 1e-9));
                    }
                }
            }
        }
        for curve in ["slide", "funnel", "valleys"] {
            for method in ["newton", "safe", "bfgs"] {
                for start in [-4.0, -1.0, 0.0, 0.8, 4.0] {
                    let walk = NewtonCurve::new(curve, method, start, 30).unwrap();
                    assert!(walk.visits().iter().all(|v| v.is_finite()));
                }
            }
        }
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(NewtonCurve::new("circle", "newton", 0.0, 5).is_err());
        assert!(NewtonCurve::new("slide", "guess", 0.0, 5).is_err());
        assert!(NewtonCurve::new("slide", "safe", f64::NAN, 5).is_err());
        assert!(NewtonWalk::new("moon", "safe", 0.0, 0.0, 5).is_err());
        assert!(NewtonMap::new("four", "guess", &[0.0, 0.0, 1.0, 1.0], 2, 2).is_err());
        assert!(picture("four", 1.0, &[1.0, 0.0, 0.0, 1.0], 4, 4).is_err());
    }
}
