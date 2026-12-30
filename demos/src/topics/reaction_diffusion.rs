//! Bindings of `algorithms::fields::reaction_diffusion` for the page about spots and stripes.

use algorithms::fields::reaction_diffusion::{Dish, Settings, even_mixes};
use algorithms::statistic::Pcg32;
use wasm_bindgen::prelude::*;

/// Length of a step. Steps of 1 as in the paper of Pearson are too long where V gets dense.
const STEP: f32 = 0.5;
const SPREAD_U: f32 = 0.21;

fn settings(feed: f32, kill: f32, ratio: f32) -> Result<Settings, String> {
    let part = 0.0..=0.2;
    if !part.contains(&feed) || !part.contains(&kill) || !(1.0..=10.0).contains(&ratio) {
        return Err(format!(
            "no pattern has feed {feed}, kill {kill} and ratio {ratio}"
        ));
    }
    Ok(Settings {
        feed,
        kill,
        spread_u: SPREAD_U,
        spread_v: SPREAD_U / ratio,
    })
}

/// A flat dish with two substances that react.
#[wasm_bindgen]
pub struct PatternDish {
    dish: Dish,
    width: usize,
    height: usize,
}

#[wasm_bindgen]
impl PatternDish {
    #[wasm_bindgen(constructor)]
    pub fn new(width: usize, height: usize) -> Result<Self, String> {
        if width * height == 0 || width * height > 1_000_000 {
            return Err(format!("a dish cannot have {width} × {height} cells"));
        }
        Ok(Self {
            dish: Dish::new(width, height, Settings::new(0.0, 0.0)),
            width,
            height,
        })
    }

    /// Changes feed and kill, and how many times as fast U spreads as V.
    pub fn set(&mut self, feed: f32, kill: f32, ratio: f32) -> Result<(), String> {
        self.dish.set(settings(feed, kill, ratio)?);
        Ok(())
    }

    /// Feed changes from the first to the last row, and kill from the first to the last column.
    #[wasm_bindgen(js_name = setMap)]
    pub fn set_map(&mut self, feed: &[f32], kill: &[f32], ratio: f32) -> Result<(), String> {
        let (&[top, bottom], &[left, right]) = (feed, kill) else {
            return Err("a map needs two numbers for feed and two for kill".into());
        };
        self.dish.set(settings(top, left, ratio)?);
        settings(bottom, right, ratio)?;
        self.dish.set_map([top, bottom], [left, right]);
        Ok(())
    }

    /// Only U, and then this many drops of V at places by chance.
    pub fn drops(&mut self, count: u32, radius: f32, seed: u32) {
        let mut random = Pcg32::new(seed.into());
        self.dish.fill([1.0, 0.0]);
        for _ in 0..count {
            let place = [self.width, self.height].map(|size| random.unit_f32() * size as f32);
            self.dish.drop_v(place[0], place[1], radius);
        }
        self.dish.shake(0.01, &mut random);
    }

    /// The same mix with a lot of V everywhere, with differences of up to 1% by chance.
    ///
    /// Without such a mix for these settings, the dish only has U.
    pub fn even(&mut self, feed: f64, kill: f64, seed: u32) {
        if let Some(mix) = even_mixes(feed, kill).last() {
            self.dish.fill(mix.map(|part| part as f32));
        }
        self.dish.shake(0.01, &mut Pcg32::new(seed.into()));
    }

    /// Puts a round drop of V into the dish, or of U if `clean` is set.
    pub fn paint(&mut self, x: f32, y: f32, radius: f32, clean: bool) {
        if clean {
            self.dish.paint(x, y, radius, [1.0, 0.0]);
        } else {
            self.dish.drop_v(x, y, radius);
        }
    }

    /// Goes on by some units of time.
    pub fn run(&mut self, time: u32) {
        let steps = (time as f32 / STEP) as u32;
        (0..steps).for_each(|_| self.dish.step(STEP));
    }

    /// Red, green, blue and opacity for each cell. The table has 256 colors for V from 0 to 0.45.
    pub fn picture(&self, table: &[u8]) -> Result<Vec<u8>, String> {
        let (colors, _) = table.as_chunks::<3>();
        if colors.len() != 256 {
            return Err(format!("a table has 256 colors, not {}", colors.len()));
        }
        let mut out = vec![255; 4 * self.width * self.height];
        let (pixels, _) = out.as_chunks_mut::<4>();
        self.dish.v().zip(pixels).for_each(|(v, pixel)| {
            pixel[..3].copy_from_slice(&colors[(255.0 / 0.45 * v).clamp(0.0, 255.0) as usize]);
        });
        Ok(out)
    }

    /// V as heights from 0 to 1 at every `every`-th cell, with the same scale as the picture.
    pub fn heights(&self, every: usize) -> Vec<f32> {
        let every = every.max(1);
        let rows = (0..self.height).step_by(every);
        rows.flat_map(|y| {
            (0..self.width)
                .step_by(every)
                .map(move |x| self.dish.at(x, y)[1])
        })
        .map(|v| (v / 0.45).clamp(0.0, 1.0))
        .collect()
    }

    /// U of all cells in a row, and then V.
    pub fn row(&self, y: usize) -> Vec<f32> {
        let y = y.min(self.height - 1);
        let cells = (0..self.width).map(|x| self.dish.at(x, y));
        let (u, v): (Vec<f32>, Vec<f32>) = cells.map(|[u, v]| (u, v)).unzip();
        [u, v].concat()
    }

    /// Why a cell changes, per unit of time: what U gets from its neighbors, what V gets from
    /// them, the reaction, the feed, and what leaves of U and of V.
    pub fn changes(&self, x: usize, y: usize) -> Vec<f32> {
        let at = self
            .dish
            .changes(x.min(self.width - 1), y.min(self.height - 1));
        let [spread_u, spread_v] = at.spread;
        let [gone_u, gone_v] = at.removal;
        vec![spread_u, spread_v, at.reaction, at.feed, gone_u, gone_v]
    }

    /// Mean of V over the whole dish.
    #[wasm_bindgen(js_name = meanV)]
    pub fn mean_v(&self) -> f32 {
        self.dish.v().sum::<f32>() / (self.width * self.height) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The named settings of the page: feed, kill, and the least mean of V after 1500 units.
    const NAMED: [(&str, f32, f32, f32); 6] = [
        ("cells", 0.0367, 0.0649, 0.02),
        ("spots", 0.030, 0.062, 0.05),
        ("stripes", 0.046, 0.063, 0.05),
        ("coral", 0.0545, 0.062, 0.05),
        ("holes", 0.039, 0.058, 0.1),
        ("waves", 0.018, 0.051, 0.03),
    ];

    /// The difference between the most and the least V in the dish.
    fn range(dish: &PatternDish) -> f32 {
        let v: Vec<f32> = dish.dish.v().collect();
        v.iter().fold(0.0_f32, |m, v| m.max(*v)) - v.iter().fold(1.0_f32, |m, v| m.min(*v))
    }

    #[test]
    fn all_named_settings_make_patterns() {
        for (name, feed, kill, least) in NAMED {
            let mut dish = PatternDish::new(64, 48).unwrap();
            dish.set(feed, kill, 2.0).unwrap();
            dish.drops(4, 5.0, 1);
            dish.run(1500);
            assert!(range(&dish) > 0.1, "{name}: {}", range(&dish));
            assert!(dish.mean_v() > least, "{name}: {}", dish.mean_v());
        }
    }

    #[test]
    fn at_equal_speed_they_all_die_out() {
        for (name, feed, kill, _) in NAMED {
            let mut dish = PatternDish::new(64, 48).unwrap();
            dish.set(feed, kill, 1.0).unwrap();
            dish.drops(4, 5.0, 1);
            dish.run(1500);
            assert!(dish.mean_v() < 1e-6, "{name}: {}", dish.mean_v());
        }
    }

    #[test]
    fn a_pattern_grows_from_an_even_mix() {
        let mut dish = PatternDish::new(64, 48).unwrap();
        for (ratio, limits) in [(4.0, 0.35..1.0), (1.0, 0.0..0.001)] {
            dish.set(0.05, 0.0605, ratio).unwrap();
            dish.even(0.05, 0.0605, 1);
            assert!(range(&dish) < 0.01);
            dish.run(1000);
            assert!(limits.contains(&range(&dish)), "{ratio}: {}", range(&dish));
        }
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(PatternDish::new(0, 5).is_err());
        let mut dish = PatternDish::new(4, 4).unwrap();
        assert!(dish.set(f32::NAN, 0.0, 2.0).is_err());
        assert!(dish.set(0.03, 0.06, 0.5).is_err());
        assert!(dish.set_map(&[0.1], &[0.1, 0.2], 2.0).is_err());
        assert!(dish.picture(&[0; 12]).is_err());
        dish.paint(f32::NAN, 1.0, 3.0, false);
        assert!(dish.changes(99, 99).iter().all(|v| v.is_finite()));
        assert_eq!(dish.row(99).len(), 8);
    }
}
