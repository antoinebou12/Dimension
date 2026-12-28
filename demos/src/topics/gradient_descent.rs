//! Bindings of `algorithms::optimization::descent` for the page about gradient descent.

use super::newton::landscape;
use algorithms::optimization::descent::{Adam, Momentum, best_momentum, best_rate, descend};
use algorithms::optimization::landscape::Landscape;
use wasm_bindgen::prelude::*;

/// A runner that is farther away than this has flown off and stops.
const AWAY: f64 = 1e6;

/// Positions of plain gradient descent on the parabola `curvature · x² / 2`.
#[wasm_bindgen(js_name = descentOnParabola)]
pub fn parabola(curvature: f64, rate: f64, start: f64, steps: usize) -> Vec<f64> {
    let mut place = [start];
    let mut places = vec![start];
    for _ in 0..steps.min(1000) {
        let slope = [curvature * place[0]];
        descend(&mut place, &slope, rate);
        if place[0].is_nan() || place[0].abs() > AWAY {
            break;
        }
        places.push(place[0]);
    }
    places
}

/// The limit of the rate for a valley, the best rate and its factor per step, and then the best
/// rate with momentum, the part that it keeps, and its factor per step.
#[wasm_bindgen(js_name = descentRates)]
pub fn rates(narrow: f64) -> Vec<f64> {
    let (rate, factor) = best_rate(1.0, narrow);
    let (heavy, keep, with) = best_momentum(1.0, narrow);
    vec![2.0 / narrow, rate, factor, heavy, keep, with]
}

enum Method {
    Plain,
    Momentum(Momentum),
    Adam(Adam),
}

struct Runner {
    method: Method,
    rate: f64,
    place: [f64; 2],
    away: bool,
}

/// Runners with different methods who start at the same place.
#[wasm_bindgen]
pub struct DescentRace {
    landscape: Landscape,
    runners: Vec<Runner>,
    start: [f64; 2],
}

#[wasm_bindgen]
impl DescentRace {
    /// `narrow` only matters for the landscape `valley`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, narrow: f64, x: f64, y: f64) -> Result<Self, String> {
        if !(x.is_finite() && y.is_finite()) {
            return Err("the start must be a number".into());
        }
        Ok(Self {
            landscape: landscape(name, narrow)?,
            runners: Vec::new(),
            start: [x, y],
        })
    }

    /// Adds a runner. `method` is `plain`, `momentum` or `adam`. Only momentum uses `keep`.
    pub fn add(&mut self, method: &str, rate: f64, keep: f64) -> Result<(), String> {
        if !(0.0..=1e3).contains(&rate) || !(0.0..1.0).contains(&keep) {
            return Err("the rate must not be negative, and the kept part must be below 1".into());
        }
        let method = match method {
            "plain" => Method::Plain,
            "momentum" => Method::Momentum(Momentum::new(2, keep)),
            "adam" => Method::Adam(Adam::new(2)),
            _ => return Err(format!("unknown method {method}")),
        };
        self.runners.push(Runner {
            method,
            rate,
            place: self.start,
            away: false,
        });
        Ok(())
    }

    /// Everybody takes one step.
    pub fn step(&mut self) {
        for runner in self.runners.iter_mut().filter(|runner| !runner.away) {
            let slope = self.landscape.at(runner.place).slope;
            let before = runner.place;
            match &mut runner.method {
                Method::Plain => descend(&mut runner.place, &slope, runner.rate),
                Method::Momentum(ball) => ball.step(&mut runner.place, &slope, runner.rate),
                Method::Adam(adam) => adam.step(&mut runner.place, &slope, runner.rate),
            }
            let far = runner.place[0].hypot(runner.place[1]);
            if far.is_nan() || far > AWAY {
                runner.away = true;
                runner.place = before;
            }
        }
    }

    /// For each runner: x, y, height, and 1 if it flew away.
    pub fn runners(&self) -> Vec<f64> {
        let numbers = self.runners.iter().flat_map(|runner| {
            let [x, y] = runner.place;
            let height = self.landscape.at(runner.place).value;
            [x, y, height, f64::from(u8::from(runner.away))]
        });
        numbers.collect()
    }
}

/// A landscape as a surface to look at from the side.
#[wasm_bindgen]
pub struct LandscapeSurface {
    landscape: Landscape,
    /// Half the size in both directions, and the middle.
    half: f64,
    middle: [f64; 2],
    cells: usize,
    lowest: f64,
    highest: f64,
    /// Heights are shown as a logarithm.
    soft: Option<f64>,
}

#[wasm_bindgen]
impl LandscapeSurface {
    /// The surface has `cells` × `cells` squares around the middle (`x`, `y`).
    #[wasm_bindgen(constructor)]
    pub fn new(
        name: &str,
        narrow: f64,
        x: f64,
        y: f64,
        half: f64,
        cells: usize,
    ) -> Result<Self, String> {
        if !(half.is_finite() && half > 0.0) || !(1..=300).contains(&cells) {
            return Err("the surface has no size".into());
        }
        let landscape = landscape(name, narrow)?;
        let mut new = Self {
            landscape,
            half,
            middle: [x, y],
            cells,
            lowest: f64::INFINITY,
            highest: f64::NEG_INFINITY,
            soft: None,
        };
        for i in 0..(cells + 1) * (cells + 1) {
            let height = landscape.at(new.corner(i)).value;
            new.lowest = new.lowest.min(height);
            new.highest = new.highest.max(height);
        }
        if name == "banana" {
            new.soft = Some(1.0);
        }
        Ok(new)
    }

    fn corner(&self, i: usize) -> [f64; 2] {
        let at = |k: usize| self.half * (2.0 * k as f64 / self.cells as f64 - 1.0);
        let side = self.cells + 1;
        [self.middle[0] + at(i % side), self.middle[1] + at(i / side)]
    }

    /// Height in the picture, from 0 to 1 on the surface.
    fn shown(&self, height: f64) -> f64 {
        let up = height - self.lowest;
        let range = self.highest - self.lowest;
        match self.soft {
            Some(soft) => (up / soft).ln_1p() / (range / soft).ln_1p(),
            None => up / range,
        }
    }

    /// Corners as x to the right, height from 0 to 1, and y to the back. The sides go from −1 to 1.
    pub fn positions(&self) -> Vec<f32> {
        let corners = 0..(self.cells + 1) * (self.cells + 1);
        corners
            .flat_map(|i| {
                let [x, y] = self.corner(i);
                self.on(x, y)
            })
            .map(|v| v as f32)
            .collect()
    }

    /// Three corners for each triangle.
    pub fn triangles(&self) -> Vec<u32> {
        let side = self.cells + 1;
        let squares = 0..self.cells * self.cells;
        squares
            .flat_map(|i| {
                let a = i / self.cells * side + i % self.cells;
                let (b, c, d) = (a + 1, a + side, a + side + 1);
                [a, b, d, a, d, c].map(|corner| corner as u32)
            })
            .collect()
    }

    /// The point of the picture above a place, also outside of the surface.
    pub fn on(&self, x: f64, y: f64) -> Vec<f64> {
        let height = self.shown(self.landscape.at([x, y]).value);
        vec![
            (x - self.middle[0]) / self.half,
            height,
            -(y - self.middle[1]) / self.half,
        ]
    }

    /// The place that a ray hits first, or nothing. The ray is in the space of the picture.
    pub fn hit(&self, origin: &[f64], direction: &[f64]) -> Vec<f64> {
        let (&[a, b, c], &[u, v, w]) = (origin, direction) else {
            return Vec::new();
        };
        let length = (u * u + v * v + w * w).sqrt();
        if !(length.is_finite() && length > 0.0) {
            return Vec::new();
        }
        // Small steps along the ray until it is below the ground, then halving.
        let at = |t: f64| [a + t * u / length, b + t * v / length, c + t * w / length];
        let place = |[x, _, z]: [f64; 3]| {
            [
                self.middle[0] + self.half * x,
                self.middle[1] - self.half * z,
            ]
        };
        let above = |t: f64| {
            let point = at(t);
            point[1] - self.shown(self.landscape.at(place(point)).value)
        };
        let step = 0.02;
        let inside = |[x, _, z]: [f64; 3]| x.abs() <= 1.0 && z.abs() <= 1.0;
        for i in 1..2000 {
            let t = f64::from(i) * step;
            if inside(at(t)) && above(t) <= 0.0 {
                let [mut low, mut high] = [t - step, t];
                for _ in 0..30 {
                    let middle = 0.5 * (low + high);
                    if above(middle) > 0.0 {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                return place(at(high)).to_vec();
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_rate_of_the_page_gives_something_else_than_numbers() {
        for name in ["valley", "banana", "hills"] {
            for narrow in [1.0, 100.0] {
                let mut race = DescentRace::new(name, narrow, -2.0, 2.0).unwrap();
                for method in ["plain", "momentum", "adam"] {
                    for rate in [0.0, 1e-3, 0.1, 2.0, 1000.0] {
                        race.add(method, rate, 0.99).unwrap();
                    }
                }
                for _ in 0..3000 {
                    race.step();
                }
                assert!(race.runners().iter().all(|v| v.is_finite()), "{name}");
            }
        }
        for rate in [0.0, 1.0, 2.0, 2.2, 50.0] {
            assert!(parabola(1.0, rate, 3.0, 1000).iter().all(|x| x.is_finite()));
        }
    }

    #[test]
    fn a_ray_hits_the_ground_where_the_surface_is() {
        for name in ["valley", "banana", "hills"] {
            let surface = LandscapeSurface::new(name, 10.0, 0.0, 0.5, 2.0, 40).unwrap();
            assert_eq!(surface.positions().len(), 3 * 41 * 41);
            assert_eq!(surface.triangles().len(), 6 * 1600);
            assert!(surface.positions().iter().all(|v| (-1.0..=1.0).contains(v)));
            let on = surface.on(0.4, 0.9);
            let hit = surface.hit(&[on[0], 5.0, on[2]], &[0.0, -2.0, 0.0]);
            assert!((hit[0] - 0.4).abs() < 1e-9 && (hit[1] - 0.9).abs() < 1e-9);
            assert!(surface.hit(&[0.0, 5.0, 0.0], &[0.0, 1.0, 0.0]).is_empty());
            assert!(surface.hit(&[0.0, 5.0, 0.0], &[0.0, 0.0, 0.0]).is_empty());
        }
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(DescentRace::new("moon", 1.0, 0.0, 0.0).is_err());
        assert!(DescentRace::new("valley", 0.0, 0.0, 0.0).is_err());
        let mut race = DescentRace::new("hills", 1.0, 0.0, 0.0).unwrap();
        assert!(race.add("plain", f64::NAN, 0.0).is_err());
        assert!(race.add("momentum", 0.1, 1.0).is_err() && race.add("jump", 0.1, 0.0).is_err());
        assert!(LandscapeSurface::new("hills", 1.0, 0.0, 0.0, 0.0, 10).is_err());
    }
}
