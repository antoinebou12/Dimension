//! Chance: averages and intervals of samples, lines through points, Markov chains and PageRank.

use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::{
    exponential, normal, normal_density, normal_quantile, poisson,
};
use algorithms::more_statistic::markov::{MarkovChain, TextModel};
use algorithms::more_statistic::metropolis::metropolis_step;
use algorithms::more_statistic::pagerank::Web;
use algorithms::more_statistic::statistics::{Summary, fit_line};
use wasm_bindgen::prelude::*;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Distributions that do not look like a bell at all.
#[derive(Clone, Copy)]
enum Odd {
    /// A die that shows 1 and 6 most of the time.
    Die,
    /// The time until something happens, 1.5 on average.
    Waiting,
    /// The number of events in a day, 0.8 on average.
    Events,
}

const DIE: [f64; 6] = [0.45, 0.05, 0.05, 0.05, 0.05, 0.35];

impl Odd {
    fn draw(self, random: &mut Pcg32) -> f64 {
        match self {
            Self::Die => {
                let mut at = random.unit();
                let face = DIE.iter().position(|chance| {
                    at -= chance;
                    at < 0.0
                });
                face.unwrap_or(5) as f64 + 1.0
            }
            Self::Waiting => exponential(random, 1.0 / 1.5),
            Self::Events => poisson(random, 0.8).into(),
        }
    }

    /// The true mean and standard deviation.
    fn truth(self) -> (f64, f64) {
        match self {
            Self::Die => {
                let moment = |power| {
                    let faces = DIE.iter().zip(1..);
                    faces.map(|(p, face)| p * f64::from(face).powi(power)).sum()
                };
                let mean: f64 = moment(1);
                (mean, (moment(2) - mean * mean).sqrt())
            }
            Self::Waiting => (1.5, 1.5),
            Self::Events => (0.8, 0.8_f64.sqrt()),
        }
    }
}

/// Throws the same odd dice again and again, and collects the averages.
#[wasm_bindgen(js_name = StatisticsAverages)]
pub struct Averages {
    shape: Odd,
    size: u32,
    random: Pcg32,
    summary: Summary,
    close: u32,
    first: f64,
    width: f64,
    bins: Vec<u32>,
    last: Vec<f64>,
}

#[wasm_bindgen(js_class = StatisticsAverages)]
impl Averages {
    /// `shape` is `die`, `waiting` or `events`, and `size` the number of throws in each average.
    #[wasm_bindgen(constructor)]
    pub fn new(shape: &str, size: u32) -> Result<Self, String> {
        let shape = match shape {
            "die" => Odd::Die,
            "waiting" => Odd::Waiting,
            "events" => Odd::Events,
            _ => return Err(format!("unknown shape {shape}")),
        };
        if !(1..=1000).contains(&size) {
            return Err(format!("the size must be from 1 to 1000, got {size}"));
        }
        // Sums of whole numbers are whole numbers. A bin holds the same number of them everywhere.
        let n = f64::from(size);
        let per_bin = (shape.truth().1 * n.sqrt() / 5.0).round().max(1.0);
        Ok(Self {
            shape,
            size,
            random: Pcg32::new(2),
            summary: Summary::default(),
            close: 0,
            first: if matches!(shape, Odd::Waiting) {
                0.0
            } else {
                -0.5 / n
            },
            width: if matches!(shape, Odd::Waiting) {
                (shape.truth().1 / n.sqrt() / 5.0).min(0.1)
            } else {
                per_bin / n
            },
            bins: Vec::new(),
            last: vec![0.0; size as usize],
        })
    }

    /// Makes this many new averages.
    #[wasm_bindgen(js_name = throwMore)]
    pub fn throw_more(&mut self, averages: u32) {
        let (mean, error) = (self.mean(), self.error());
        for _ in 0..averages {
            for value in &mut self.last {
                *value = self.shape.draw(&mut self.random);
            }
            let average = self.last.iter().sum::<f64>() / f64::from(self.size);
            self.summary.add(average);
            self.close += u32::from((average - mean).abs() <= error);
            let bin = ((average - self.first) / self.width) as usize;
            if bin >= self.bins.len() {
                self.bins.resize(bin + 1, 0);
            }
            self.bins[bin] += 1;
        }
    }

    /// The true mean of a throw.
    #[wasm_bindgen(getter)]
    pub fn mean(&self) -> f64 {
        self.shape.truth().0
    }

    /// The standard deviation of the averages, as the theorem promises it.
    #[wasm_bindgen(getter)]
    pub fn error(&self) -> f64 {
        self.shape.truth().1 / f64::from(self.size).sqrt()
    }

    /// How many averages there are.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> u32 {
        self.summary.count() as u32
    }

    /// The mean of all averages.
    #[wasm_bindgen(getter, js_name = averageMean)]
    pub fn average_mean(&self) -> f64 {
        self.summary.mean()
    }

    /// The standard deviation of all averages.
    #[wasm_bindgen(getter, js_name = averageDeviation)]
    pub fn average_deviation(&self) -> f64 {
        self.summary.deviation()
    }

    /// How many averages are not further from the true mean than [`error`](Self::error).
    #[wasm_bindgen(getter)]
    pub fn close(&self) -> u32 {
        self.close
    }

    /// The left end of the first bin.
    #[wasm_bindgen(getter)]
    pub fn first(&self) -> f64 {
        self.first
    }

    /// The width of a bin.
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> f64 {
        self.width
    }

    /// How many averages are in each bin.
    pub fn bins(&self) -> Vec<u32> {
        self.bins.clone()
    }

    /// The throws behind the last average.
    pub fn last(&self) -> Vec<f64> {
        self.last.clone()
    }
}

/// The bell curve at many places.
#[wasm_bindgen(js_name = statisticsBell)]
pub fn statistics_bell(mean: f64, deviation: f64, places: &[f64]) -> Vec<f64> {
    let height = |x: &f64| normal_density((x - mean) / deviation) / deviation;
    places.iter().map(height).collect()
}

/// Confidence intervals of many samples from the normal distribution with mean 500 and standard
/// deviation 8. Three numbers each: the mean of the sample, and both ends.
///
/// With `naive`, the intervals use the normal distribution instead of that of Student.
#[wasm_bindgen(js_name = statisticsIntervals)]
pub fn statistics_intervals(
    samples: u32,
    size: u32,
    level: f64,
    naive: bool,
    seed: u32,
) -> Result<Vec<f64>, String> {
    let mut random = Pcg32::new(seed.into());
    let mut out = Vec::with_capacity(3 * samples as usize);
    for _ in 0..samples {
        let mut summary = Summary::default();
        for _ in 0..size {
            summary.add(normal(&mut random, 500.0, 8.0));
        }
        let (mut low, mut high) = summary.interval(level).map_err(text)?;
        if naive {
            let reach = normal_quantile(0.5 + 0.5 * level) * summary.standard_error();
            (low, high) = (summary.mean() - reach, summary.mean() + reach);
        }
        out.extend([summary.mean(), low, high]);
    }
    Ok(out)
}

/// The line through points: intercept, slope, r², both ends of the interval for the slope, and its
/// p-value. Then, for each of the `places`, the height of the line and how far the band around it
/// reaches.
#[wasm_bindgen(js_name = statisticsLine)]
pub fn statistics_line(
    x: &[f64],
    y: &[f64],
    level: f64,
    places: &[f64],
) -> Result<Vec<f64>, String> {
    if x.len() != y.len() {
        return Err(format!("{} x do not fit to {} y", x.len(), y.len()));
    }
    let line = fit_line(x, y).map_err(text)?;
    let reach = line.reach(level).map_err(text)?;
    let slope = reach * line.slope_error();
    let mut out = vec![
        line.intercept,
        line.slope,
        line.r_squared,
        line.slope - slope,
        line.slope + slope,
        line.p_value().map_err(text)?,
    ];
    out.extend(
        places
            .iter()
            .flat_map(|&x| [line.at(x), reach * line.error_at(x)]),
    );
    Ok(out)
}

/// A walk through a Markov chain, next to the chances that the theory gives.
#[wasm_bindgen(js_name = MarkovWalk)]
pub struct MarkovWalk {
    chain: MarkovChain,
    random: Pcg32,
    state: usize,
    counts: Vec<u32>,
    shares: Vec<f64>,
}

#[wasm_bindgen(js_class = MarkovWalk)]
impl MarkovWalk {
    /// Takes the table row by row, and the first state.
    #[wasm_bindgen(constructor)]
    pub fn new(states: usize, chances: Vec<f64>, start: usize) -> Result<Self, String> {
        let chain = MarkovChain::new(states, chances).map_err(text)?;
        if start >= states {
            return Err(format!("there is no state {start}"));
        }
        let mut shares = vec![0.0; states];
        shares[start] = 1.0;
        Ok(Self {
            chain,
            random: Pcg32::new(1),
            state: start,
            counts: vec![0; states],
            shares,
        })
    }

    /// Jumps many times, and returns the last state. The chances take the same number of steps.
    pub fn jump(&mut self, times: u32) -> usize {
        let mut after = vec![0.0; self.shares.len()];
        for _ in 0..times {
            self.state = self.chain.jump(self.state, &mut self.random);
            self.counts[self.state] += 1;
            self.chain.step(&self.shares, &mut after);
            std::mem::swap(&mut self.shares, &mut after);
        }
        self.state
    }

    /// How often the walk was in each state.
    pub fn counts(&self) -> Vec<u32> {
        self.counts.clone()
    }

    /// The chance to be in each state now, computed from the start.
    pub fn shares(&self) -> Vec<f64> {
        self.shares.clone()
    }

    /// The chances after many steps, or nothing if they never settle.
    pub fn settled(&self) -> Option<Vec<f64>> {
        let settled = self.chain.settle(&self.shares, 1e-12, 100_000);
        settled.map(|(shares, _)| shares)
    }

    /// Whether every walk ends with the same shares.
    pub fn mixes(&self) -> bool {
        self.chain.mixes()
    }
}

/// A Markov chain over letters that writes a text, one letter at a time.
#[wasm_bindgen(js_name = MarkovWriter)]
pub struct MarkovWriter {
    model: TextModel,
    random: Pcg32,
    state: Vec<char>,
}

#[wasm_bindgen(js_class = MarkovWriter)]
impl MarkovWriter {
    /// Learns from a text. Each state has `order` letters. The text starts with its first state.
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str, order: usize, seed: u32) -> Result<Self, String> {
        let model = TextModel::learn(text, order).ok_or("the text is too short")?;
        Ok(Self {
            model,
            random: Pcg32::new(seed.into()),
            state: text.chars().take(order).collect(),
        })
    }

    /// The last letters, on which the next one depends.
    #[wasm_bindgen(getter)]
    pub fn state(&self) -> String {
        self.state.iter().collect()
    }

    /// How many states the text has.
    #[wasm_bindgen(getter)]
    pub fn states(&self) -> usize {
        self.model.states()
    }

    /// The letters that can come next, as one string.
    pub fn letters(&self) -> String {
        let followers = self.model.followers(&self.state);
        followers.iter().map(|&(letter, _)| letter).collect()
    }

    /// How often each of these letters followed in the text.
    pub fn counts(&self) -> Vec<u32> {
        let followers = self.model.followers(&self.state);
        followers.iter().map(|&(_, count)| count as u32).collect()
    }

    /// Draws the next letter and makes it part of the state.
    pub fn write(&mut self) -> Option<char> {
        let letter = self.model.next(&self.state, &mut self.random)?;
        self.state.push(letter);
        self.state.remove(0);
        Some(letter)
    }
}

/// The shapes for the Metropolis walk, as heights without any scale.
fn landscape(shape: &str) -> Result<fn(&[f64; 2]) -> f64, String> {
    Ok(match shape {
        // A bent valley.
        "banana" => |p| {
            let bend = p[1] - 0.42 * p[0] * p[0] + 1.4;
            (-0.45 * p[0] * p[0] - 3.0 * bend * bend).exp()
        },
        // Two hills, and one of them has twice the volume of the other.
        "hills" => |p| {
            let hill = |x: f64, y: f64| {
                let (dx, dy) = (p[0] - x, p[1] - y);
                (-2.0 * (dx * dx + dy * dy)).exp()
            };
            2.0 * hill(-1.3, -0.5) + hill(1.5, 0.6)
        },
        _ => return Err(format!("unknown shape {shape}")),
    })
}

/// The height of a shape at the middle of each cell of a grid over the square from −3 to 3, row by
/// row from the top.
#[wasm_bindgen(js_name = metropolisLandscape)]
pub fn metropolis_landscape(shape: &str, side: u32) -> Result<Vec<f64>, String> {
    let density = landscape(shape)?;
    let place = |i: u32| 6.0 * (f64::from(i) + 0.5) / f64::from(side) - 3.0;
    let cells = (0..side).flat_map(|row| (0..side).map(move |column| (row, column)));
    Ok(cells
        .map(|(row, column)| density(&[place(column), -place(row)]))
        .collect())
}

/// A Metropolis walk over one of the shapes.
#[wasm_bindgen(js_name = MetropolisWalk)]
pub struct MetropolisWalk {
    density: fn(&[f64; 2]) -> f64,
    at: [f64; 2],
    random: Pcg32,
}

#[wasm_bindgen(js_class = MetropolisWalk)]
impl MetropolisWalk {
    /// Starts far away from the hills, at (2.6, −2.4).
    #[wasm_bindgen(constructor)]
    pub fn new(shape: &str) -> Result<Self, String> {
        Ok(Self {
            density: landscape(shape)?,
            at: [2.6, -2.4],
            random: Pcg32::new(3),
        })
    }

    /// Takes many steps. Seven numbers each: from, to, the ratio of the heights, whether the walk
    /// went there, and the height at the end.
    pub fn walk(&mut self, steps: u32, reach: f64) -> Vec<f64> {
        let mut out = Vec::with_capacity(7 * steps as usize);
        for _ in 0..steps {
            let [x, y] = self.at;
            let step = metropolis_step(self.density, &mut self.at, reach, &mut self.random);
            let accepted = f64::from(u8::from(step.accepted));
            let height = (self.density)(&self.at);
            out.extend([x, y, step.to[0], step.to[1], step.ratio, accepted, height]);
        }
        out
    }
}

/// PageRank, one round at a time, and a random surfer.
#[wasm_bindgen(js_name = PagerankWeb)]
pub struct PagerankWeb {
    web: Web,
    ranks: Vec<f64>,
    after: Vec<f64>,
    random: Pcg32,
}

impl PagerankWeb {
    fn start(web: Web) -> Self {
        let ranks = vec![1.0 / web.pages() as f64; web.pages()];
        Self {
            after: ranks.clone(),
            ranks,
            web,
            random: Pcg32::new(5),
        }
    }
}

#[wasm_bindgen(js_class = PagerankWeb)]
impl PagerankWeb {
    /// Takes the links as pairs of page numbers: from, to, from, to, …
    #[wasm_bindgen(constructor)]
    pub fn new(pages: u32, links: &[u32]) -> Result<Self, String> {
        let (pairs, []) = links.as_chunks::<2>() else {
            return Err("a link needs two pages".to_owned());
        };
        let links: Vec<_> = pairs.iter().map(|&[from, to]| (from, to)).collect();
        Web::new(pages, &links).map(Self::start).map_err(text)
    }

    /// A large random web with some links from each page.
    pub fn random(pages: u32, links: u32, seed: u32) -> Result<Self, String> {
        if u64::from(pages) * u64::from(links) > 50_000_000 {
            return Err("this web is too large".to_owned());
        }
        let mut random = Pcg32::new(seed.into());
        Ok(Self::start(Web::random(pages, links, &mut random)))
    }

    /// The number of links.
    #[wasm_bindgen(getter)]
    pub fn links(&self) -> usize {
        self.web.links()
    }

    /// The number of pages without links.
    #[wasm_bindgen(getter, js_name = deadEnds)]
    pub fn dead_ends(&self) -> usize {
        let pages = 0..self.web.pages();
        pages.filter(|&p| self.web.links_from(p).is_empty()).count()
    }

    /// One round of power iteration. Returns the sum of all changes.
    pub fn round(&mut self, damping: f64) -> f64 {
        let change = self.web.round(damping, &self.ranks, &mut self.after);
        std::mem::swap(&mut self.ranks, &mut self.after);
        change
    }

    /// The ranks after the rounds so far.
    pub fn ranks(&self) -> Vec<f64> {
        self.ranks.clone()
    }

    /// The final ranks.
    pub fn settled(&self, damping: f64) -> Vec<f64> {
        self.web.rank(damping, 1e-12, 10_000).0
    }

    /// The next page of the random surfer.
    pub fn surf(&mut self, page: u32, damping: f64) -> Result<u32, String> {
        if page as usize >= self.web.pages() {
            return Err(format!("there is no page {page}"));
        }
        Ok(self.web.surf(page, damping, &mut self.random))
    }
}
