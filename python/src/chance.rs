use crate::convert::{Numbers, Table, invalid, require};
use algorithms::chance::Pcg32;
use algorithms::chance::distributions;
use algorithms::chance::markov::{MarkovChain, TextModel};
use algorithms::chance::pagerank::Web;
use algorithms::chance::statistics::{self, Summary};
use pyo3::prelude::*;

/// Probability and statistics.
#[pymodule]
pub mod chance {
    use super::*;

    /// The range (low, high) that contains the true mean with this probability (Student's t).
    #[pyfunction]
    #[pyo3(signature = (values, level=0.95))]
    fn mean_interval(values: Numbers, level: f64) -> PyResult<(f64, f64)> {
        Summary::of(&values.0).interval(level).map_err(invalid)
    }

    /// Compares the means of two samples (Welch). Returns t, the degrees of freedom and the p-value.
    #[pyfunction]
    fn t_test(a: Numbers, b: Numbers) -> PyResult<(f64, f64, f64)> {
        let test = statistics::t_test(&Summary::of(&a.0), &Summary::of(&b.0)).map_err(invalid)?;
        Ok((test.t, test.degrees, test.p_value))
    }

    /// The line with the smallest squares of the errors. Returns the slope, the intercept and R².
    #[pyfunction]
    fn fit_line(x: Numbers, y: Numbers) -> PyResult<(f64, f64, f64)> {
        require(x.0.len() == y.0.len(), "x and y must have the same length")?;
        let line = statistics::fit_line(&x.0, &y.0).map_err(invalid)?;
        Ok((line.slope, line.intercept, line.r_squared))
    }

    /// The chance that a standard normal number is at most x.
    #[pyfunction]
    fn normal_cdf(x: f64) -> f64 {
        distributions::normal_cdf(x)
    }

    /// The number that a standard normal number stays below with this chance.
    #[pyfunction]
    fn normal_quantile(chance: f64) -> PyResult<f64> {
        let valid = (0.0..=1.0).contains(&chance);
        require(valid, "chance must be from 0 to 1")?;
        Ok(distributions::normal_quantile(chance))
    }

    /// How often a Markov chain is in each state in the long run. Row i of the table holds the
    /// chances to jump from state i to each state.
    #[pyfunction]
    fn long_run_shares(chances: Table) -> PyResult<Vec<f64>> {
        let states = chances.rows;
        let chain = MarkovChain::new(states, chances.data).map_err(invalid)?;
        let start = vec![1.0 / states as f64; states];
        let settled = chain.settle(&start, 1e-13, 100_000);
        settled
            .map(|(shares, _)| shares)
            .ok_or_else(|| invalid("the shares of this chain do not settle"))
    }

    /// Writes new text with the habits of an old one: each letter depends on the `order` letters
    /// before it.
    #[pyfunction]
    #[pyo3(signature = (text, length, order=4, seed=1))]
    fn imitate_text(text: &str, length: usize, order: usize, seed: u64) -> PyResult<String> {
        let model = TextModel::learn(text, order)
            .ok_or_else(|| invalid("the text must be longer than the order"))?;
        Ok(model.write(length, &mut Pcg32::new(seed)))
    }

    /// The share of visits that each web page gets from people who follow links (PageRank).
    /// `links` holds pairs of page numbers, from and to.
    #[pyfunction]
    #[pyo3(signature = (pages, links, damping=0.85))]
    fn pagerank(pages: u32, links: Vec<(u32, u32)>, damping: f64) -> PyResult<Vec<f64>> {
        let valid = (0.0..1.0).contains(&damping);
        require(valid, "damping must be at least 0 and less than 1")?;
        let web = Web::new(pages, &links).map_err(invalid)?;
        Ok(web.rank(damping, 1e-12, 10_000).0)
    }
}
