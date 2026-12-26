use crate::convert::{Numbers, require};
use algorithms::sound::filters::Biquad;
use algorithms::sound::sampling;
use pyo3::prelude::*;

/// Digital sound: lists of samples from -1 to 1. Frequencies and rates are in hertz.
#[pymodule]
pub mod sound {
    use super::*;

    /// A pure tone.
    #[pyfunction]
    #[pyo3(signature = (frequency, count, rate=48000.0))]
    fn sine(frequency: f64, count: usize, rate: f64) -> Vec<f64> {
        sampling::sine(frequency, rate, count)
    }

    /// The frequency that you hear after sampling, which is another one above half of the rate.
    #[pyfunction]
    #[pyo3(signature = (frequency, rate=48000.0))]
    fn alias(frequency: f64, rate: f64) -> f64 {
        sampling::alias(frequency, rate).abs()
    }

    /// Keeps the tones below a frequency. A `q` above 0.7 makes the tones near it louder.
    #[pyfunction]
    #[pyo3(signature = (sound, frequency, rate=48000.0, q=std::f64::consts::FRAC_1_SQRT_2))]
    fn low_pass(sound: Numbers, frequency: f64, rate: f64, q: f64) -> PyResult<Vec<f64>> {
        run(Biquad::low_pass, sound, frequency, rate, q)
    }

    /// Keeps the tones above a frequency.
    #[pyfunction]
    #[pyo3(signature = (sound, frequency, rate=48000.0, q=std::f64::consts::FRAC_1_SQRT_2))]
    fn high_pass(sound: Numbers, frequency: f64, rate: f64, q: f64) -> PyResult<Vec<f64>> {
        run(Biquad::high_pass, sound, frequency, rate, q)
    }

    /// Keeps the tones around a frequency. A larger `q` keeps fewer of them.
    #[pyfunction]
    #[pyo3(signature = (sound, frequency, rate=48000.0, q=1.0))]
    fn band_pass(sound: Numbers, frequency: f64, rate: f64, q: f64) -> PyResult<Vec<f64>> {
        run(Biquad::band_pass, sound, frequency, rate, q)
    }

    fn run(
        design: fn(f64, f64, f64) -> Biquad,
        Numbers(mut sound): Numbers,
        frequency: f64,
        rate: f64,
        q: f64,
    ) -> PyResult<Vec<f64>> {
        let valid = frequency > 0.0 && frequency < 0.5 * rate;
        require(valid, "frequency must be between 0 and half of the rate")?;
        require(q > 0.0, "q must be more than 0")?;
        design(frequency, rate, q).filter(&mut sound, &mut [0.0; 2]);
        Ok(sound)
    }
}
