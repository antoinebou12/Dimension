//! Bindings of `algorithms::optimization::trust_region` for the page about trust regions.

use super::newton::{area, cells, disk, landscape};
use algorithms::fields::lines::contour;
use algorithms::optimization::landscape::Landscape;
use algorithms::optimization::newton::newton;
use algorithms::optimization::trust_region::{
    End, Visit, best_step, cauchy, change, dogleg, downhill, trust_region,
};
use wasm_bindgen::prelude::*;

/// Corners of the grid for the lines of equal height, in each direction.
const GRID: usize = 72;

/// Lines of equal height of a bowl in the square around a circle, as pieces with x and y of both
/// ends. `levels` lines are spread evenly between the lowest and the highest place in the circle.
fn lines(
    slope: &[f64; 2],
    bowl: &[[f64; 2]; 2],
    middle: [f64; 2],
    radius: f64,
    levels: usize,
) -> Vec<f64> {
    let cell = 2.0 * radius / (GRID - 1) as f64;
    let away = |i: usize| cell * i as f64 - radius;
    let places = (0..GRID * GRID).map(|i| [away(i % GRID), away(i / GRID)]);
    let heights: Vec<f64> = places.clone().map(|p| change(slope, bowl, &p)).collect();
    let inside = places
        .zip(&heights)
        .filter(|([x, y], _)| x.hypot(*y) <= radius);
    let (low, high) = inside.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), (_, v)| {
        (low.min(*v), high.max(*v))
    });
    if !(high - low).is_finite() || high <= low {
        return Vec::new();
    }
    (1..=levels)
        .flat_map(|i| {
            contour(
                &heights,
                GRID,
                low + (high - low) * (i as f64 - 0.5) / levels as f64,
            )
        })
        .flat_map(|[a, b, c, d]| {
            let at = |v: f64, side: usize| middle[side] + cell * v - radius;
            [at(a, 0), at(b, 1), at(c, 0), at(d, 1)]
        })
        .collect()
}

/// A walk with a circle in a landscape.
#[wasm_bindgen]
pub struct TrustWalk {
    landscape: Landscape,
    visits: Vec<Visit<2>>,
}

#[wasm_bindgen]
impl TrustWalk {
    /// Starts at a place with a circle of this radius.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, x: f64, y: f64, radius: f64, most: usize) -> Result<Self, String> {
        if ![x, y, radius].iter().all(|v| v.is_finite()) || radius <= 0.0 {
            return Err("a start and a radius must be numbers".into());
        }
        let landscape = landscape(name, 1.0)?;
        let ground = |place| landscape.at(place);
        let visits = trust_region(&ground, [x, y], radius, 1e3, most.min(1000));
        Ok(Self { landscape, visits })
    }

    /// For each try: x, y, height, distance to the closest valley, radius, the step along x and y,
    /// why it ends there, the promised gain, the real gain, their ratio, and 1 if it was taken.
    ///
    /// The ends are 0 for the jump of Newton, 1 for the way straight downhill, 2 for the path after
    /// its bend, 3 for a bowl that does not open, and 4 if the walk has arrived.
    pub fn visits(&self) -> Vec<f64> {
        let numbers = self.visits.iter().flat_map(|v| {
            let end = match v.end {
                End::Jump => 0.0,
                End::Slope => 1.0,
                End::Bend => 2.0,
                End::Pass => 3.0,
                End::Arrived => 4.0,
            };
            [
                v.place[0],
                v.place[1],
                v.at.value,
                self.landscape.distance(v.place),
                v.radius,
                v.step[0],
                v.step[1],
                end,
                v.promised,
                v.real,
                v.ratio,
                f64::from(u8::from(v.taken)),
            ]
        });
        numbers.collect()
    }

    /// Lines of equal height of the bowl around a stop, see [`lines`].
    #[wasm_bindgen(js_name = bowlLines)]
    pub fn bowl_lines(&self, stop: usize, levels: usize) -> Vec<f64> {
        self.visits.get(stop).map_or_else(Vec::new, |v| {
            let levels = levels.min(50);
            lines(&v.at.slope, &v.at.curvature, v.place, v.radius, levels)
        })
    }

    /// The bowl at a stop inside of its circle, see [`disk`].
    pub fn sheet(&self, stop: usize, rings: usize, spokes: usize) -> Vec<f64> {
        self.visits.get(stop).map_or_else(Vec::new, |v| {
            let height = |p: &[f64; 2]| {
                let step = [p[0] - v.place[0], p[1] - v.place[1]];
                v.at.value + change(&v.at.slope, &v.at.curvature, &step)
            };
            disk(v.place, v.radius, rings, spokes, height)
        })
    }

    /// The bend of the path at a stop, as a step from there. Empty if the path has none.
    pub fn corner(&self, stop: usize) -> Vec<f64> {
        let visit = self
            .visits
            .get(stop)
            .filter(|v| matches!(v.end, End::Bend | End::Jump));
        let corner = visit.and_then(|v| downhill(&v.at.slope, &v.at.curvature));
        corner.map_or_else(Vec::new, |corner| corner.to_vec())
    }
}

/// A start that does not end in a valley.
const LOST: u8 = 255;

/// For each start in a picture, row by row from the top, the number of the valley where a method
/// ends, or 255 if it ends somewhere else. `method` is `circle` or `newton`.
#[wasm_bindgen(js_name = valleysOfStarts)]
pub fn valleys_of_starts(
    name: &str,
    method: &str,
    area_: &[f64],
    columns: usize,
    rows: usize,
) -> Result<Vec<u8>, String> {
    let landscape = landscape(name, 1.0)?;
    let ground = |place| landscape.at(place);
    let end = |start: [f64; 2]| match method {
        "newton" => newton(&ground, start, 60).last().map(|v| v.place),
        _ => trust_region(&ground, start, 0.5, 1e3, 200)
            .last()
            .map(|v| v.place),
    };
    let number = |[x, y]: [f64; 2]| {
        let near = |[a, b]: &[f64; 2]| (x - a).hypot(y - b) < 1e-4;
        landscape.valleys().iter().position(near)
    };
    let starts = cells(area(area_)?, columns.min(400), rows.min(400));
    let valleys = starts.into_iter().map(|start| end(start).and_then(number));
    Ok(valleys.map(|v| v.map_or(LOST, |v| v as u8)).collect())
}

/// One bowl and a circle around the place where you stand.
#[wasm_bindgen]
pub struct TrustCircle {
    slope: [f64; 2],
    bowl: [[f64; 2]; 2],
    place: [f64; 2],
    radius: f64,
}

#[wasm_bindgen]
impl TrustCircle {
    /// A bowl around (0, 0) with the curvature `first` along an axis that is turned by `turn`, and
    /// `second` across it. You stand at a place with a circle.
    #[wasm_bindgen(constructor)]
    pub fn new(
        first: f64,
        second: f64,
        turn: f64,
        x: f64,
        y: f64,
        radius: f64,
    ) -> Result<Self, String> {
        if ![first, second, turn, x, y, radius]
            .iter()
            .all(|v| v.is_finite())
            || radius <= 0.0
        {
            return Err("a bowl and its circle must be numbers".into());
        }
        let (sin, cos) = turn.sin_cos();
        let mixed = (first - second) * sin * cos;
        let bowl = [
            [first * cos * cos + second * sin * sin, mixed],
            [mixed, first * sin * sin + second * cos * cos],
        ];
        let slope = [0, 1].map(|i| bowl[i][0] * x + bowl[i][1] * y);
        Ok(Self {
            slope,
            bowl,
            place: [x, y],
            radius,
        })
    }

    /// Three steps with x, y and the gain that each promises: straight downhill, along the path with
    /// one bend, and the best one. Then the bend and the end of the path. Numbers that do not exist
    /// are no numbers.
    pub fn steps(&self) -> Vec<f64> {
        let nothing = [f64::NAN; 2];
        let (slope, bowl) = (&self.slope, &self.bowl);
        let path = dogleg(slope, bowl, self.radius);
        let steps = [
            cauchy(slope, bowl, self.radius),
            path.unwrap_or(nothing),
            best_step(slope, bowl, self.radius).0,
        ];
        let corner = path.and_then(|_| downhill(slope, bowl)).unwrap_or(nothing);
        let jump = dogleg(slope, bowl, f64::INFINITY).unwrap_or(nothing);
        let gains = steps
            .iter()
            .flat_map(|s| [s[0], s[1], -change(slope, bowl, s)]);
        gains.chain(corner).chain(jump).collect()
    }

    /// The best steps for `count` circles from tiny to `largest`, each as x and y.
    pub fn curve(&self, largest: f64, count: usize) -> Vec<f64> {
        let radii = (1..=count.min(1000)).map(|i| largest * i as f64 / count as f64);
        radii
            .flat_map(|radius| best_step(&self.slope, &self.bowl, radius).0)
            .collect()
    }

    /// Gains for `count` circles from tiny to `largest`: the radius, straight downhill, along the
    /// path, and the best.
    pub fn gains(&self, largest: f64, count: usize) -> Vec<f64> {
        let (slope, bowl) = (&self.slope, &self.bowl);
        let gain = |step: [f64; 2]| -change(slope, bowl, &step);
        let radii = (1..=count.min(1000)).map(|i| largest * i as f64 / count as f64);
        radii
            .flat_map(|radius| {
                [
                    radius,
                    gain(cauchy(slope, bowl, radius)),
                    dogleg(slope, bowl, radius).map_or(f64::NAN, gain),
                    gain(best_step(slope, bowl, radius).0),
                ]
            })
            .collect()
    }

    /// Lines of equal height of the bowl everywhere in a square around (0, 0).
    #[wasm_bindgen(js_name = bowlLines)]
    pub fn bowl_lines(&self, half: f64, levels: usize) -> Vec<f64> {
        if !half.is_finite() || half <= 0.0 {
            return Vec::new();
        }
        lines(&[0.0; 2], &self.bowl, [0.0; 2], half, levels.min(100))
    }

    /// The place where you stand.
    pub fn place(&self) -> Vec<f64> {
        self.place.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_start_of_the_page_arrives() {
        for name in ["banana", "rosenbrock", "four", "hills", "pass"] {
            for x in [-1.9, -0.4, 0.0, 1.3] {
                for y in [-0.4, 0.0, 1.1, 2.4] {
                    for radius in [0.05, 1.0, 5.0] {
                        let walk = TrustWalk::new(name, x, y, radius, 300).unwrap();
                        let visits = walk.visits();
                        assert!(visits.iter().all(|v| v.is_finite()), "{name} {x} {y}");
                        let last = &visits[visits.len() - 12..];
                        assert!(last[7] == 4.0 && last[3] < 1e-6, "{name} {x} {y}");
                        let lines = walk.bowl_lines(0, 8);
                        assert!(!lines.is_empty() && lines.iter().all(|v| v.is_finite()));
                    }
                }
            }
        }
    }

    #[test]
    fn with_a_circle_each_start_ends_in_a_valley() {
        for name in ["pass", "hills", "four"] {
            let area = [-2.0, -1.5, 2.0, 1.5];
            let lost = |method| {
                let ends = valleys_of_starts(name, method, &area, 40, 30).unwrap();
                ends.iter().filter(|v| **v == LOST).count()
            };
            assert_eq!(lost("circle"), 0, "{name}");
            assert!(lost("newton") > 200, "{name}: {}", lost("newton"));
        }
    }

    #[test]
    fn a_pass_has_no_path_but_a_best_step() {
        let circle = TrustCircle::new(1.0, -0.6, 0.5, 0.4, 0.1, 1.0).unwrap();
        let steps = circle.steps();
        assert!(steps[3].is_nan() && steps[6].hypot(steps[7]) > 0.999);
        assert!(steps[8] >= steps[2]);
        let bowl = TrustCircle::new(1.0, 6.0, 0.5, -2.0, 1.0, 1.0).unwrap();
        assert!(bowl.steps().iter().all(|v| v.is_finite()));
        assert_eq!(bowl.curve(3.0, 40).len(), 80);
        assert_eq!(bowl.gains(3.0, 40).len(), 160);
        assert!(!bowl.bowl_lines(4.0, 12).is_empty());
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(TrustWalk::new("moon", 0.0, 0.0, 1.0, 10).is_err());
        assert!(TrustWalk::new("hills", f64::NAN, 0.0, 1.0, 10).is_err());
        assert!(TrustWalk::new("hills", 0.0, 0.0, 0.0, 10).is_err());
        assert!(TrustCircle::new(1.0, 1.0, 0.0, 0.0, 0.0, -1.0).is_err());
        let walk = TrustWalk::new("hills", 0.0, 0.0, 1.0, 10).unwrap();
        assert!(walk.bowl_lines(999, 8).is_empty() && walk.corner(999).is_empty());
    }
}
