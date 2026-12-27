//! Bindings of `algorithms::optimization::proximal` for the page about proximal gradient.

use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::normal;
use algorithms::optimization::proximal::{Fit, ProximalGradient, into_ball, shrink};
use wasm_bindgen::prelude::*;

/// Walks through the bowl `½ x · A x − b · x` together with a second function: `"size"` is
/// `amount · (|x| + |y|)`, `"box"` are walls at ± `amount`, and `"ball"` is a round wall.
///
/// Returns x and y of the start, and then of both halves of each step: after the slope, and after
/// the second function.
#[wasm_bindgen(js_name = proximalWalk)]
pub fn proximal_walk(
    table: &[f64],
    goal: &[f64],
    start: &[f64],
    other: &str,
    amount: f64,
    length: f64,
    steps: u32,
) -> Result<Vec<f64>, String> {
    let (&[a, b, c, d], &[e, f], &[x, y]) = (table, goal, start) else {
        return Err("a bowl with two unknowns is needed".into());
    };
    let nearby = move |x: &mut [f64], length: f64| match other {
        "size" => x.iter_mut().for_each(|x| *x = shrink(*x, length * amount)),
        "box" => x
            .iter_mut()
            .for_each(|x| *x = x.clamp(-amount.abs(), amount.abs())),
        "ball" => into_ball(x, amount.abs()),
        _ => {}
    };
    let mut search = ProximalGradient::new(vec![x, y], false);
    let mut places = vec![x, y];
    for _ in 0..steps.min(10_000) {
        let mut middle = [0.0; 2];
        search.step(
            length,
            |x, slope| {
                slope[0] = a * x[0] + b * x[1] - e;
                slope[1] = c * x[0] + d * x[1] - f;
            },
            |x, length| {
                middle.copy_from_slice(x);
                nearby(x, length);
            },
        );
        places.extend(middle);
        places.extend(search.place());
    }
    Ok(places)
}

/// A few spikes that a camera blurred, with noise, and three ways to find them again.
#[wasm_bindgen]
pub struct SpikeLab {
    truth: Vec<f64>,
    blurred: Vec<f64>,
    fit: Fit,
    length: f64,
    highest: f64,
    plain: ProximalGradient,
    fast: ProximalGradient,
    walk: Vec<f64>,
    steps: u32,
}

#[wasm_bindgen]
impl SpikeLab {
    /// `blur` is the width of the blur in places, and `noise` the size of the noise.
    #[wasm_bindgen(constructor)]
    pub fn new(places: usize, spikes: usize, blur: f64, noise: f64, seed: u32) -> Self {
        let n = places.clamp(8, 400);
        let mut random = Pcg32::new(seed.into());
        let mut truth = vec![0.0; n];
        // One spike in each part of the line, so that they do not all sit together.
        let parts = spikes.clamp(1, n / 4);
        for part in 0..parts {
            let place = (part as f64 + 0.15 + 0.7 * random.unit()) * n as f64 / parts as f64;
            let sign = if random.unit() < 0.3 { -1.0 } else { 1.0 };
            truth[place as usize] = sign * (0.4 + 0.6 * random.unit());
        }
        let width = blur.max(0.1);
        let sum: f64 = (-40..=40)
            .map(|d| (-0.5 * (f64::from(d) / width).powi(2)).exp())
            .sum();
        let table: Vec<f64> = (0..n * n)
            .map(|i| (i / n) as f64 - (i % n) as f64)
            .map(|away| (-0.5 * (away / width).powi(2)).exp() / sum)
            .collect();
        let blurred: Vec<f64> = table
            .chunks_exact(n)
            .map(|row| {
                let exact: f64 = row.iter().zip(&truth).map(|(a, b)| a * b).sum();
                exact + normal(&mut random, 0.0, noise.max(0.0))
            })
            .collect();
        let fit = Fit::new(table, n, blurred.clone(), 0.0);
        let mut lab = Self {
            truth,
            blurred,
            length: 1.0 / fit.curvature(),
            highest: fit.highest_price(),
            fit,
            plain: ProximalGradient::new(vec![0.0; n], false),
            fast: ProximalGradient::new(vec![0.0; n], true),
            walk: vec![0.0; n],
            steps: 0,
        };
        lab.restart(0.05);
        lab
    }

    /// Starts again with a price, as a share of the one that leaves everything out.
    pub fn restart(&mut self, price: f64) {
        let n = self.truth.len();
        self.fit.price = price.max(0.0) * self.highest;
        self.plain = ProximalGradient::new(vec![0.0; n], false);
        self.fast = ProximalGradient::new(vec![0.0; n], true);
        self.walk = vec![0.0; n];
        self.steps = 0;
    }

    /// Some steps of all three ways.
    pub fn step(&mut self, times: u32) {
        for _ in 0..times {
            self.steps += 1;
            self.fit.improve(&mut self.plain, self.length);
            self.fit.improve(&mut self.fast, self.length);
            let shorter = self.length / f64::from(self.steps).sqrt();
            self.fit.walk(&mut self.walk, shorter);
        }
    }

    /// Where the spikes are.
    pub fn truth(&self) -> Vec<f64> {
        self.truth.clone()
    }

    /// What the camera saw.
    pub fn blurred(&self) -> Vec<f64> {
        self.blurred.clone()
    }

    /// The answer of one way: `"plain"`, `"fast"` or `"walk"`.
    pub fn answer(&self, way: &str) -> Vec<f64> {
        match way {
            "plain" => self.plain.place().to_vec(),
            "fast" => self.fast.place().to_vec(),
            _ => self.walk.clone(),
        }
    }

    /// The value that should be small, for the plain, the fast and the walking way.
    pub fn values(&self) -> Vec<f64> {
        let ways = [self.plain.place(), self.fast.place(), &self.walk];
        ways.iter().map(|x| self.fit.value(x)).collect()
    }

    /// The lowest value there is, from many steps of the fast way.
    pub fn lowest(&self) -> f64 {
        let mut search = ProximalGradient::new(vec![0.0; self.truth.len()], true);
        for _ in 0..5000 {
            if self.fit.improve(&mut search, self.length) < 1e-14 {
                break;
            }
        }
        self.fit.value(search.place())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_ends_at_a_kink_or_a_wall() {
        // A round bowl around (2, 0.3).
        let walk = |other, amount| {
            let (table, goal) = ([1.0, 0.0, 0.0, 1.0], [2.0, 0.3]);
            let all = proximal_walk(&table, &goal, &[-1.0, 1.0], other, amount, 0.5, 60).unwrap();
            assert_eq!(all.len(), 2 + 4 * 60);
            [all[240], all[241]]
        };
        assert!((walk("size", 0.5)[0] - 1.5).abs() < 1e-9);
        assert_eq!(walk("size", 0.5)[1], 0.0);
        assert_eq!(walk("box", 1.0)[0], 1.0);
        let [x, y] = walk("ball", 1.0);
        assert!((x.hypot(y) - 1.0).abs() < 1e-9 && (y / x - 0.15).abs() < 1e-9);
        assert!(proximal_walk(&[1.0], &[], &[], "size", 1.0, 1.0, 1).is_err());
    }

    #[test]
    fn spikes_come_back() {
        let mut lab = SpikeLab::new(120, 6, 2.5, 0.003, 5);
        lab.restart(0.03);
        lab.step(3000);
        let [plain, fast, walk] = lab.values()[..] else {
            panic!("three ways")
        };
        let lowest = lab.lowest();
        assert!(fast - lowest < 1e-9 && plain >= fast - 1e-12 && walk > plain);
        let answer = lab.answer("fast");
        let used = answer.iter().filter(|x| **x != 0.0).count();
        assert!((6..30).contains(&used), "{used} places are used");
        assert!(lab.answer("walk").iter().all(|x| *x != 0.0));
        // Next to each real spike there is one in the answer, and hardly anything elsewhere.
        for (i, truth) in lab.truth().iter().enumerate() {
            let low = i.saturating_sub(3);
            let near: f64 = answer[low..(i + 4).min(120)].iter().sum();
            if *truth != 0.0 {
                assert!((near - truth).abs() < 0.35, "{near} at {i}, not {truth}");
            }
        }
        assert_eq!(lab.blurred().len(), 120);
    }
}
