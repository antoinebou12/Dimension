//! Bindings of `algorithms::more_statistic::kalman` for its page.

use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::normal;
use algorithms::more_statistic::gaussian::{Ellipse, Gaussian};
use algorithms::more_statistic::kalman::{
    self, Estimate, Motion, MovingAverage, Sensor, place_sensor, straight_on,
};
use std::collections::VecDeque;
use wasm_bindgen::prelude::*;

/// Time between two measurements in the plane, in seconds.
const TICK: f64 = 0.1;

/// Checks that numbers from the page are finite and in a range that makes sense for a width.
fn widths(numbers: &[f64]) -> Result<(), String> {
    match numbers.iter().find(|v| !(1e-4..=1e4).contains(*v)) {
        Some(wrong) => Err(format!("{wrong} is not a useful width")),
        None => Ok(()),
    }
}

/// A cart on a straight track, in meters.
///
/// The first guess is that it stands at 1, give or take `first`. Between two measurements it rolls
/// `speed` further, give or take `drift`, and each measurement is off by `error`. All three are
/// standard deviations. There is one round for each entry of `measured`, and an entry that is a
/// number takes the place of the random measurement.
///
/// For each round: the true place, mean and width of the guess, the measurement, the gain, and
/// mean and width of the new guess.
#[wasm_bindgen(js_name = kalmanCart)]
pub fn cart(
    first: f64,
    error: f64,
    drift: f64,
    speed: f64,
    measured: &[f64],
) -> Result<Vec<f64>, String> {
    widths(&[first, error, drift])?;
    let motion = Motion {
        step: [[1.0]],
        push: [speed],
        noise: [[drift * drift]],
    };
    let sensor = Sensor {
        view: [[1.0]],
        noise: [[error * error]],
    };
    let mut random = Pcg32::new(12);
    let mut guess = Estimate {
        mean: [1.0],
        covariance: [[first * first]],
    };
    let mut truth = normal(&mut random, 1.0, first);
    let mut rows = Vec::with_capacity(7 * measured.len());
    for given in measured {
        // The random numbers come in the same order for every setting, so a slider only stretches
        // the errors and does not deal new ones.
        let chance = normal(&mut random, truth, error);
        let place = if given.is_finite() { *given } else { chance };
        rows.extend([truth, guess.mean[0], guess.covariance[0][0].sqrt(), place]);
        let correction = guess
            .correct(&sensor, [place])
            .map_err(|error| error.to_string())?;
        rows.push(correction.gain[0][0]);
        rows.extend([guess.mean[0], guess.covariance[0][0].sqrt()]);
        guess.predict(&motion);
        truth = normal(&mut random, truth + speed, drift);
    }
    Ok(rows)
}

/// The gain that the cart settles to, and the widths of the guess before and after a measurement.
#[wasm_bindgen(js_name = kalmanSteady)]
pub fn steady(drift: f64, error: f64) -> Vec<f64> {
    let gain = kalman::steady_gain(drift, error);
    let after = gain.sqrt() * error;
    vec![gain, after.hypot(drift), after]
}

/// Place on the path of the demo after some seconds: a figure of eight, in meters.
#[wasm_bindgen(js_name = kalmanPath)]
pub fn path(seconds: f64) -> Vec<f64> {
    let t = 0.5 * seconds;
    vec![4.0 * t.sin(), 1.9 * (2.0 * t + 0.4).sin()]
}

/// Errors of one tick: of the measurement if there was one, of the mean and of the filter. Then
/// whether the truth is inside of the ellipse.
type Errors = (Option<f64>, f64, f64, bool);

/// A thing in the plane that a sensor sees ten times per second, and three ways to guess its place.
#[wasm_bindgen]
pub struct KalmanTrack {
    motion: Motion<4>,
    sensor: Sensor<2, 4>,
    estimate: Estimate<4>,
    average: MovingAverage<2>,
    mean: [f64; 2],
    errors: [f64; 2],
    missing: f64,
    random: Pcg32,
    /// The last ticks, 20 seconds at most.
    recent: VecDeque<Errors>,
}

/// Ticks that count for the errors.
const RECENT: usize = 200;

#[wasm_bindgen]
impl KalmanTrack {
    /// Starts at a place. The filter knows nothing about the speed yet.
    #[wasm_bindgen(constructor)]
    pub fn new(x: f64, y: f64) -> Self {
        let variances = [1.0, 1.0, 25.0, 25.0];
        Self {
            motion: straight_on(TICK, 1.0),
            sensor: place_sensor([1.0, 1.0]),
            estimate: Estimate {
                mean: [x, y, 0.0, 0.0],
                covariance: std::array::from_fn(|i| {
                    std::array::from_fn(|j| if i == j { variances[i] } else { 0.0 })
                }),
            },
            average: MovingAverage::new(5),
            mean: [x, y],
            errors: [1.0, 1.0],
            missing: 0.0,
            random: Pcg32::new(3),
            recent: VecDeque::with_capacity(RECENT),
        }
    }

    /// `error_x` and `error_y` are the standard deviations of a measurement in meters, `unrest` that
    /// of the pushes that the filter expects, in m/s², and `missing` the chance that a measurement
    /// fails.
    pub fn set(
        &mut self,
        error_x: f64,
        error_y: f64,
        unrest: f64,
        missing: f64,
    ) -> Result<(), String> {
        widths(&[error_x, error_y, unrest])?;
        (self.errors, self.missing) = ([error_x, error_y], missing.clamp(0.0, 1.0));
        self.motion = straight_on(TICK, unrest);
        self.sensor = place_sensor(self.errors);
        self.recent.clear();
        Ok(())
    }

    /// Averages this many measurements in the simple mean.
    #[wasm_bindgen(js_name = setAverage)]
    pub fn set_average(&mut self, count: usize) {
        self.average = MovingAverage::new(count.clamp(1, 100));
        self.recent.clear();
    }

    /// Goes on by a tenth of a second. `x` and `y` are the true place, which only the sensor sees.
    ///
    /// The result is: whether there was a measurement and where, the simple mean, the guess before
    /// the measurement, the guess after it, its speed, the two radii of the ellipse for one
    /// standard deviation, and the direction of the longer one.
    pub fn tick(&mut self, x: f64, y: f64, covered: bool) -> Result<Vec<f64>, String> {
        let truth = [x, y];
        self.estimate.predict(&self.motion);
        let before = self.estimate.mean;
        // The same random numbers are drawn in any case, so covering the sensor changes no others.
        let measured = [0, 1].map(|i| normal(&mut self.random, truth[i], self.errors[i]));
        let seen = self.random.unit() >= self.missing && !covered;
        if seen {
            self.estimate
                .correct(&self.sensor, measured)
                .map_err(|error| error.to_string())?;
            self.mean = self.average.add(measured);
        }
        let [gx, gy, vx, vy] = self.estimate.mean;
        let p = &self.estimate.covariance;
        let place = [[p[0][0], p[0][1]], [p[1][0], p[1][1]]];
        let off = |at: [f64; 2]| (at[0] - x).hypot(at[1] - y);
        let inside = Gaussian::new([gx, gy], place)
            .is_ok_and(|ellipse| ellipse.squared_distance(truth) <= 4.0);
        if self.recent.len() == RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back((
            seen.then(|| off(measured)),
            off(self.mean),
            off([gx, gy]),
            inside,
        ));
        let Ellipse { radii, direction } = Ellipse::of(place);
        let mut out = vec![f64::from(u8::from(seen))];
        for pair in [
            measured,
            self.mean,
            [before[0], before[1]],
            [gx, gy],
            [vx, vy],
            radii,
            direction,
        ] {
            out.extend(pair);
        }
        Ok(out)
    }

    /// Mean distance from the truth over the last 20 seconds: of the measurements, of the simple
    /// mean and of the filter. Then the share of ticks with the truth inside of the ellipse for
    /// two standard deviations, and the number of ticks.
    pub fn errors(&self) -> Vec<f64> {
        let mean = |values: Vec<f64>| values.iter().sum::<f64>() / values.len() as f64;
        let all = || self.recent.iter();
        vec![
            mean(all().filter_map(|e| e.0).collect()),
            mean(all().map(|e| e.1).collect()),
            mean(all().map(|e| e.2).collect()),
            mean(all().map(|e| f64::from(u8::from(e.3))).collect()),
            self.recent.len() as f64,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Errors on the path of the demo: the mean of 15 times 20 seconds.
    fn follow(errors: [f64; 2], unrest: f64, missing: f64, average: usize) -> Vec<f64> {
        let start = path(0.0);
        let mut track = KalmanTrack::new(start[0], start[1]);
        track.set(errors[0], errors[1], unrest, missing).unwrap();
        track.set_average(average);
        let mut sums = vec![0.0; 4];
        for tick in 1..=3000 {
            let at = path(TICK * f64::from(tick));
            let out = track.tick(at[0], at[1], false).unwrap();
            assert!(out.iter().all(|v| v.is_finite()));
            if tick % 200 == 0 {
                let errors = track.errors();
                (0..4).for_each(|i| sums[i] += errors[i] / 15.0);
            }
        }
        sums
    }

    #[test]
    fn on_the_path_of_the_demo_the_filter_wins() {
        // The settings that the page starts with.
        let errors = [0.3, 0.7];
        let start = follow(errors, 4.0, 0.1, 5);
        assert!(start[2] < 0.65 * start[0], "{start:?}");
        assert!((0.83..0.93).contains(&start[3]), "{start:?}");
        // No length of the simple mean is better.
        for average in 1..=20 {
            let mean = follow(errors, 4.0, 0.1, average)[1];
            assert!(mean > 1.1 * start[2], "{average}: {mean}");
        }
        // Too much trust in the model: the filter is late, and its ellipse is wrong.
        let stubborn = follow(errors, 0.3, 0.1, 5);
        assert!(stubborn[2] > 1.8 * stubborn[0] && stubborn[3] < 0.1);
        // Too little trust: it follows each measurement.
        let nervous = follow(errors, 100.0, 0.1, 5);
        assert!(nervous[2] > 0.9 * nervous[0]);
    }

    #[test]
    fn the_measurements_are_off_as_the_slider_says() {
        // The mean distance of a round Gaussian in two dimensions is √(π/2) times its width.
        let raw = follow([0.5, 0.5], 4.0, 0.0, 5)[0];
        assert!((raw - 0.5 * (std::f64::consts::PI / 2.0).sqrt()).abs() < 0.03);
    }

    #[test]
    fn no_slider_breaks_the_filter() {
        for errors in [[0.1, 0.1], [0.1, 1.5], [1.5, 1.5]] {
            for unrest in [0.1, 100.0] {
                for missing in [0.0, 0.9, 1.0] {
                    let errors = follow(errors, unrest, missing, 1);
                    assert!(errors[1..].iter().all(|v| v.is_finite()), "{errors:?}");
                }
            }
        }
        let mut track = KalmanTrack::new(0.0, 0.0);
        assert!(track.set(f64::NAN, 1.0, 1.0, 0.0).is_err());
        assert!(track.set(1.0, 0.0, 1.0, 0.0).is_err());
    }

    #[test]
    fn the_cart_settles() {
        let rows = cart(2.0, 0.8, 0.4, 1.0, &[f64::NAN; 30]).unwrap();
        assert_eq!(rows.len(), 7 * 30);
        let last = &rows[7 * 29..];
        let steady = steady(0.4, 0.8);
        assert!((last[4] - steady[0]).abs() < 1e-9);
        assert!((last[2] - steady[1]).abs() < 1e-9);
        assert!((last[6] - steady[2]).abs() < 1e-9);
        // A measurement of the reader takes the place of the first one.
        let moved = cart(2.0, 0.8, 0.4, 1.0, &[5.0, f64::NAN]).unwrap();
        assert_eq!(moved[3], 5.0);
        assert_eq!(moved[7 + 3], rows[7 + 3]);
        assert!(cart(0.0, 0.8, 0.4, 1.0, &[]).is_err());
    }
}
