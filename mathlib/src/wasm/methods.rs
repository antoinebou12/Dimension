//! WASM bindings for the pages about roots, integrals, slopes, differential equations and splines.
//!
//! The functions of the pages are written in Rust ([`crate::models`]) or typed in as a formula
//! ([`crate::formula`]), so that no call goes back to JavaScript.

use std::cell::Cell;

use wasm_bindgen::prelude::*;

use crate::formula::Formula;
use crate::interpolation::{Polynomial, Spline, linear};
use crate::models::{
    Cable, Change, Cooling, Ellipse, Epidemic, HaresAndLynxes, Orbit, Pendulum, Pump, Shot, Sprint,
    errors,
};
use crate::ode::{self, OdeResult};
use crate::rootfinding::{
    RootStep, bisection_steps, brackets, brent, brent_steps, newton_steps, secant_steps,
};
use crate::{differentiation, quadrature};

type Function = Box<dyn Fn(f64) -> f64>;

/// A function to look at: a formula that somebody typed in, or one from a real problem.
#[wasm_bindgen]
pub struct Curve {
    value: Function,
    slope: Option<Function>,
}

fn curve(value: impl Fn(f64) -> f64 + 'static) -> Curve {
    Curve {
        value: Box::new(value),
        slope: None,
    }
}

#[wasm_bindgen]
impl Curve {
    /// A formula in x.
    pub fn formula(text: &str) -> Result<Curve, JsError> {
        let formula = Formula::parse(text)?;
        let copy = formula.clone();
        Ok(Curve {
            value: Box::new(move |x| formula.value(x)),
            slope: Some(Box::new(move |x| copy.slope(x))),
        })
    }

    /// Kepler's equation for a moment `mean` of the orbit, from 0 to 2π. Zero at the angle of the
    /// planet.
    pub fn kepler(eccentricity: f64, mean: f64) -> Curve {
        let orbit = Orbit { eccentricity };
        Curve {
            value: Box::new(move |angle| orbit.miss(mean, angle)),
            slope: Some(Box::new(move |angle| orbit.miss_slope(angle))),
        }
    }

    /// Height above the target at which a ball passes, in m, over the angle in degrees.
    pub fn shot(speed: f64, distance: f64, rise: f64, drag: f64) -> Curve {
        let shot = Shot {
            speed,
            distance,
            rise,
            drag,
        };
        curve(move |degrees: f64| shot.miss(degrees.to_radians()))
    }

    /// Force on the handle of an air pump in N, over the way in m.
    pub fn pump(area: f64, length: f64) -> Curve {
        let pump = Pump { area, length };
        curve(move |x| pump.force(x))
    }

    /// Length of a hanging cable per meter of ground, over the distance from the middle.
    pub fn cable(span: f64, tightness: f64) -> Curve {
        let cable = Cable { span, tightness };
        curve(move |x| cable.stretch(x))
    }

    /// Way on an ellipse per radian.
    pub fn ellipse(a: f64, b: f64) -> Curve {
        let ellipse = Ellipse { a, b };
        curve(move |angle| ellipse.stretch(angle))
    }

    /// Way of a sprinter in m, over the time in s. Its slope is the speed.
    pub fn sprint(top_speed: f64, rise_time: f64) -> Curve {
        let sprint = Sprint {
            top_speed,
            rise_time,
        };
        Curve {
            value: Box::new(move |t| sprint.position(t)),
            slope: Some(Box::new(move |t| sprint.speed(t))),
        }
    }

    pub fn value(&self, x: f64) -> f64 {
        (self.value)(x)
    }

    /// The exact slope, or not a number if there is no formula for it.
    pub fn slope(&self, x: f64) -> f64 {
        self.slope.as_ref().map_or(f64::NAN, |slope| slope(x))
    }

    /// Values at n + 1 places from a to b.
    pub fn samples(&self, a: f64, b: f64, n: usize) -> Vec<f64> {
        (0..=n)
            .map(|i| (self.value)(a + (b - a) * i as f64 / n.max(1) as f64))
            .collect()
    }

    /// Pieces of a to b in which the function changes its sign, two numbers for each.
    pub fn brackets(&self, a: f64, b: f64, n: usize) -> Vec<f64> {
        brackets(&self.value, a, b, n.max(1)).concat()
    }

    /// The root between a and b, as exactly as `f64` allows. Not a number if the function has the
    /// same sign at both ends.
    pub fn root(&self, a: f64, b: f64) -> f64 {
        let found = brent(&self.value, a, b, 0.0, 500);
        if found.converged { found.x } else { f64::NAN }
    }

    /// Steps of a root finder: bisection, secant, newton or brent. Six numbers for each step: the
    /// new place, the value there, the kind of the step (0 middle, 1 secant, 2 tangent, 3 parabola),
    /// the two places that it came from, and how often the function was computed until then.
    ///
    /// Newton's method starts at `guess`. Without a formula for the slope, it takes a central
    /// difference, which costs two more values. Near the root, rounding errors can send Newton's
    /// method and the secant method around in circles; the list ends where that starts.
    #[wasm_bindgen(js_name = rootSteps)]
    pub fn root_steps(
        &self,
        method: &str,
        a: f64,
        b: f64,
        guess: f64,
        max_steps: usize,
    ) -> Result<Vec<f64>, JsError> {
        let calls = Cell::new(0_u32);
        let f = |x: f64| {
            calls.set(calls.get() + 1);
            (self.value)(x)
        };
        let slope = |x: f64| match &self.slope {
            Some(slope) => {
                calls.set(calls.get() + 1);
                slope(x)
            }
            None => differentiation::diff_central(f, x, differentiation::default_step(x)),
        };
        let mut out = Vec::new();
        let rounding = 1e-13 * (self.value)(a).abs().max((self.value)(b).abs());
        let circles = matches!(method, "newton" | "secant");
        let (mut last, mut done) = (f64::INFINITY, false);
        let seen = |step: RootStep| {
            let size = step.fx.abs();
            done = done || (circles && size <= rounding && size >= last);
            last = size;
            if done {
                return;
            }
            let [from, to] = step.from;
            let kind = f64::from(step.kind as u8);
            out.extend([step.x, step.fx, kind, from, to, f64::from(calls.get())]);
        };
        match method {
            "bisection" => bisection_steps(f, a, b, 0.0, max_steps, seen),
            "secant" => secant_steps(f, a, b, 0.0, max_steps, seen),
            "newton" => newton_steps(f, slope, guess, 0.0, max_steps, seen),
            "brent" => brent_steps(f, a, b, 0.0, max_steps, seen),
            _ => {
                return Err(JsError::new(
                    "the method is bisection, secant, newton or brent",
                ));
            }
        };
        Ok(out)
    }

    /// Integral from a to b with n places. The rule is trapezoid, simpson (n is odd) or gauss.
    pub fn integral(&self, rule: &str, a: f64, b: f64, n: usize) -> Result<f64, JsError> {
        match rule {
            "trapezoid" if n >= 2 => Ok(quadrature::trapezoidal(&self.value, a, b, n)),
            "simpson" if n >= 3 && n % 2 == 1 => Ok(quadrature::simpson(&self.value, a, b, n - 1)),
            "gauss" if n >= 1 => Ok(quadrature::gauss_legendre(&self.value, a, b, n)),
            _ => Err(JsError::new("no such rule for this number of places")),
        }
    }

    /// Integral with Simpson's rule on pieces that adapt to the curve: the value, the estimated
    /// error, the number of places, 1 if the tolerance was reached, and then the start and end of
    /// each piece.
    pub fn adaptive(&self, a: f64, b: f64, tol: f64, max_places: usize) -> Vec<f64> {
        let area = quadrature::adaptive_simpson(&self.value, a, b, tol, max_places);
        let reached = f64::from(u8::from(area.converged));
        let mut out = vec![area.value, area.error, area.evaluations as f64, reached];
        out.extend(area.pieces.iter().flatten());
        out
    }

    /// Slope at x from nearby values: forward, central or richardson with the step h.
    pub fn difference(&self, kind: &str, x: f64, h: f64) -> Result<f64, JsError> {
        match kind {
            "forward" => Ok(differentiation::diff_forward(&self.value, x, h)),
            "central" => Ok(differentiation::diff_central(&self.value, x, h)),
            "richardson" => Ok(differentiation::diff_richardson(&self.value, x, h)),
            _ => Err(JsError::new("the kind is forward, central or richardson")),
        }
    }
}

/// Places and weights of the Gauss-Legendre rule on -1 to 1: first all places, then all weights.
#[wasm_bindgen(js_name = gaussRule)]
pub fn gauss_rule(n: usize) -> Vec<f64> {
    let (nodes, weights) = quadrature::gauss_legendre_rule(n.max(1));
    [nodes, weights].concat()
}

/// Angle of a planet for a moment of its orbit, from 0 to 2π, and its place seen from the Sun:
/// `[angle, x, y]`. Lengths are in units of the long half axis.
#[wasm_bindgen(js_name = orbitPlace)]
pub fn orbit_place(eccentricity: f64, mean: f64) -> Vec<f64> {
    let orbit = Orbit { eccentricity };
    let full = std::f64::consts::TAU;
    let angle = brent(|e| orbit.miss(mean, e), -0.1, full + 0.1, 1e-12, 200).x;
    let [x, y] = orbit.position(angle);
    vec![angle, x, y]
}

/// Path of a ball for an angle in degrees, x and height of each point.
#[wasm_bindgen(js_name = shotPath)]
pub fn shot_path(speed: f64, distance: f64, rise: f64, drag: f64, degrees: f64) -> Vec<f64> {
    let shot = Shot {
        speed,
        distance,
        rise,
        drag,
    };
    shot.path(degrees.to_radians(), 100).concat()
}

/// Work on an air pump up to `x`, from the formula, in J.
#[wasm_bindgen(js_name = pumpWork)]
pub fn pump_work(area: f64, length: f64, x: f64) -> f64 {
    Pump { area, length }.work(x)
}

/// Height of a hanging cable above its lowest point.
#[wasm_bindgen(js_name = cableHeight)]
pub fn cable_height(span: f64, tightness: f64, x: f64) -> f64 {
    Cable { span, tightness }.height(x)
}

/// Tightness of a cable whose lowest point is `sag` below the masts.
#[wasm_bindgen(js_name = cableTightness)]
pub fn cable_tightness(span: f64, sag: f64) -> Result<f64, JsError> {
    if span > 0.0 && sag > 0.0 {
        return Ok(Cable::with_sag(span, sag).tightness);
    }
    Err(JsError::new("a cable needs a span and a sag"))
}

/// Length of a hanging cable, from the formula.
#[wasm_bindgen(js_name = cableLength)]
pub fn cable_length(span: f64, tightness: f64) -> f64 {
    Cable { span, tightness }.length()
}

/// Random errors with a normal distribution.
#[wasm_bindgen(js_name = normalErrors)]
pub fn normal_errors(n: usize, spread: f64, seed: u32) -> Vec<f64> {
    errors(n, spread, u64::from(seed))
}

/// Slope at each measured point, from a line through `reach` neighbors on each side.
#[wasm_bindgen(js_name = fittedSlopes)]
pub fn fitted_slopes(t: &[f64], y: &[f64], reach: usize) -> Result<Vec<f64>, JsError> {
    if t.len() != y.len() || reach == 0 {
        return Err(JsError::new(
            "each time needs a value, and a slope needs neighbors",
        ));
    }
    Ok(differentiation::fitted_slopes(t, y, reach))
}

/// Something that changes with time, with all methods to follow it.
#[wasm_bindgen]
pub struct OdeLab {
    problem: Box<dyn Change>,
}

/// y' = f(t, y) from a formula.
struct Typed {
    formula: Formula,
    start: f64,
}

impl Change for Typed {
    fn start(&self) -> Vec<f64> {
        vec![self.start]
    }

    fn rate(&self, t: f64, y: &[f64]) -> Vec<f64> {
        vec![self.formula.value_at(&[t, y[0]])]
    }
}

#[wasm_bindgen]
impl OdeLab {
    /// A cup of coffee and a thermometer in it. Temperatures in °C, time constants in s.
    pub fn coffee(hot: f64, room: f64, cup: f64, thermometer: f64) -> OdeLab {
        OdeLab {
            problem: Box::new(Cooling {
                hot,
                room,
                cup,
                thermometer,
            }),
        }
    }

    /// Hares and lynxes, with the four rates of the Lotka-Volterra model.
    pub fn hares(
        births: f64,
        hunting: f64,
        deaths: f64,
        feeding: f64,
        hares: f64,
        lynxes: f64,
    ) -> OdeLab {
        OdeLab {
            problem: Box::new(HaresAndLynxes {
                births,
                hunting,
                deaths,
                feeding,
                start: [hares, lynxes],
            }),
        }
    }

    /// A pendulum. The length is in m, the angle at the start in degrees.
    pub fn pendulum(length: f64, degrees: f64) -> OdeLab {
        OdeLab {
            problem: Box::new(Pendulum {
                length,
                angle: degrees.to_radians(),
            }),
        }
    }

    /// An illness that makes immune.
    pub fn epidemic(infected_by_one: f64, ill_days: f64, first: f64) -> OdeLab {
        OdeLab {
            problem: Box::new(Epidemic {
                infected_by_one,
                ill_days,
                first,
            }),
        }
    }

    /// y' = f(t, y) from a formula in t and y.
    pub fn formula(text: &str, start: f64) -> Result<OdeLab, JsError> {
        let formula = Formula::parse_with(text, &["t", "y"])?;
        Ok(OdeLab {
            problem: Box::new(Typed { formula, start }),
        })
    }

    /// How fast each number of the state changes at a time.
    pub fn rate(&self, t: f64, y: &[f64]) -> Result<Vec<f64>, JsError> {
        if y.len() != self.problem.start().len() {
            return Err(JsError::new("the state has another number of parts"));
        }
        Ok(self.problem.rate(t, y))
    }

    /// Follows the problem from time 0 with n steps up to `end`. The method is euler, heun, rk4,
    /// adaptive, implicit or bdf2. For adaptive, `tol` replaces the number of steps.
    pub fn run(&self, method: &str, end: f64, n: usize, tol: f64) -> Result<OdePath, JsError> {
        let calls = Cell::new(0);
        let f = |t: f64, y: &[f64]| {
            calls.set(calls.get() + 1);
            self.problem.rate(t, y)
        };
        let start = self.problem.start();
        let step = end / n.max(1) as f64;
        let path = match method {
            "euler" => ode::euler(f, &start, 0.0, step, n),
            "heun" => ode::heun(f, &start, 0.0, step, n),
            "rk4" => ode::rk4(f, &start, 0.0, step, n),
            "implicit" => ode::implicit_euler(f, &start, 0.0, step, n)?,
            "bdf2" => ode::bdf2(f, &start, 0.0, step, n)?,
            "adaptive" => ode::dormand_prince(f, &start, 0.0, end, tol, 100_000)?.path,
            _ => return Err(JsError::new("unknown method")),
        };
        Ok(OdePath {
            path,
            calls: calls.get(),
        })
    }

    /// The path at n + 1 times up to `end`, from the formula if there is one, or else with a tiny
    /// tolerance.
    pub fn truth(&self, end: f64, n: usize) -> Result<OdePath, JsError> {
        let mut path = OdeResult {
            t: vec![0.0],
            y: vec![self.problem.start()],
        };
        for i in 1..=n {
            let (from, to) = (path.t[i - 1], end * i as f64 / n as f64);
            let state = match self.problem.exact(to) {
                Some(state) => state,
                None => {
                    let rate = |t: f64, y: &[f64]| self.problem.rate(t, y);
                    ode::dormand_prince(rate, &path.y[i - 1], from, to, 1e-12, 20_000)?
                        .path
                        .y
                        .pop()
                        .unwrap_or_default()
                }
            };
            path.t.push(to);
            path.y.push(state);
        }
        Ok(OdePath { path, calls: 0 })
    }
}

/// The path of a differential equation.
#[wasm_bindgen]
pub struct OdePath {
    path: OdeResult,
    calls: u32,
}

#[wasm_bindgen]
impl OdePath {
    /// The times.
    #[wasm_bindgen(getter)]
    pub fn t(&self) -> Vec<f64> {
        self.path.t.clone()
    }

    /// One number of the state at all times.
    pub fn y(&self, index: usize) -> Vec<f64> {
        let one = |state: &Vec<f64>| state.get(index).copied().unwrap_or(f64::NAN);
        self.path.y.iter().map(one).collect()
    }

    /// How often f was computed.
    #[wasm_bindgen(getter)]
    pub fn calls(&self) -> u32 {
        self.calls
    }
}

/// Heights of the curve through the points (x, y), at the places `at`. The kind is lines, spline or
/// polynomial.
#[wasm_bindgen(js_name = curveThrough)]
pub fn curve_through(kind: &str, x: &[f64], y: &[f64], at: &[f64]) -> Result<Vec<f64>, JsError> {
    Ok(match kind {
        "lines" => at
            .iter()
            .map(|&at| linear(x, y, at))
            .collect::<Result<_, _>>()?,
        "spline" => {
            let spline = Spline::new(x, y)?;
            at.iter().map(|&at| spline.value(at)).collect()
        }
        "polynomial" => {
            let polynomial = Polynomial::new(x, y)?;
            at.iter().map(|&at| polynomial.value(at)).collect()
        }
        _ => return Err(JsError::new("the kind is lines, spline or polynomial")),
    })
}

/// Area under measured points: with straight lines, and with a spline.
#[wasm_bindgen(js_name = measuredArea)]
pub fn measured_area(x: &[f64], y: &[f64]) -> Result<Vec<f64>, JsError> {
    let spline = Spline::new(x, y)?;
    Ok(vec![
        quadrature::trapezoidal_samples(x, y),
        spline.integral(),
    ])
}
