//! Zero-dependency audio wavelet analysis: Morlet scalogram and Haar DWT denoising.

use std::f64::consts::{PI, TAU};

/// Generates a deterministic 1D audio signal (`256` samples recommended for fast WASM scalograms).
#[must_use]
pub fn demo_signal(kind: &str, count: usize, noise_level: f64) -> (Vec<f64>, Vec<f64>) {
    let n = count.next_power_of_two().clamp(64, 512);
    let mut clean = vec![0.0; n];
    for (i, sample) in clean.iter_mut().enumerate() {
        let t = i as f64 / n as f64;
        *sample = match kind {
            "chirp" => (TAU * (3.0 * t + 26.0 * t * t)).sin() * 0.85,
            "kick-hat" => {
                // Two low-frequency kick bursts + crisp high-frequency hi-hat ticks.
                let kick1 = if t < 0.25 {
                    (-(t * 18.0)).exp() * (TAU * (12.0 * t - 12.0 * t * t)).sin()
                } else {
                    0.0
                };
                let kick2 = if t > 0.5 && t < 0.78 {
                    let u = t - 0.5;
                    (-(u * 18.0)).exp() * (TAU * (12.0 * u - 12.0 * u * u)).sin()
                } else {
                    0.0
                };
                let hat = if (t - 0.28).abs() < 0.03 || (t - 0.78).abs() < 0.03 {
                    (TAU * 92.0 * t).sin() * 0.65
                } else {
                    0.0
                };
                (kick1 + kick2 + hat).clamp(-1.0, 1.0)
            }
            "chord" => {
                0.45 * (TAU * 9.0 * t).sin()
                    + 0.32 * (TAU * 13.5 * t).sin()
                    + 0.25 * (TAU * 18.0 * t).sin()
            }
            _ => {
                // "rock-riff": crunchy power-chord E5/G5/A5 harmonics + palm-muted pick transients.
                let beat = (t * 4.0).floor();
                let f0 = if beat < 1.0 {
                    10.0
                } else if beat < 2.0 {
                    12.0
                } else if beat < 3.0 {
                    13.5
                } else {
                    10.0
                };
                let raw = 0.55 * (TAU * f0 * t).sin()
                    + 0.42 * (TAU * (f0 * 1.5) * t).sin()
                    + 0.25 * (TAU * (f0 * 2.0) * t).sin();
                // Soft overdrive clipping for rock grit.
                let grit = (raw * 2.3).tanh() * 0.85;
                let local = (t * 8.0).fract();
                let env = (-(local * 3.8)).exp() * 0.65 + 0.35;
                grit * env
            }
        };
    }

    // Deterministic pseudo-random hiss (LCG + cosine) so denoising SNR is reproducible.
    let amp = noise_level.clamp(0.0, 0.5);
    let mut seed = 0x1234_5678_u64;
    let noisy: Vec<f64> = clean
        .iter()
        .map(|&x| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let u = ((seed >> 33) as f64 / (1_u64 << 31) as f64) * 2.0 - 1.0;
            (x + amp * u).clamp(-1.0, 1.0)
        })
        .collect();
    (clean, noisy)
}

/// Forward multi-level normalized Haar Discrete Wavelet Transform (in-place layout).
#[must_use]
pub fn haar_dwt(signal: &[f64], levels: usize) -> Vec<f64> {
    let mut data = signal.to_vec();
    let mut len = data.len();
    let inv_s2 = 1.0 / 2.0_f64.sqrt();
    let mut temp = vec![0.0; len];
    for _ in 0..levels {
        if len < 2 {
            break;
        }
        let half = len / 2;
        for i in 0..half {
            let a = data[2 * i];
            let b = data[2 * i + 1];
            temp[i] = (a + b) * inv_s2;
            temp[half + i] = (a - b) * inv_s2;
        }
        data[..len].copy_from_slice(&temp[..len]);
        len = half;
    }
    data
}

/// Inverse multi-level normalized Haar Discrete Wavelet Transform.
#[must_use]
pub fn haar_idwt(coeffs: &[f64], levels: usize) -> Vec<f64> {
    let mut data = coeffs.to_vec();
    let n = data.len();
    let inv_s2 = 1.0 / 2.0_f64.sqrt();
    let mut starts = Vec::new();
    let mut len = n;
    for _ in 0..levels {
        if len < 2 {
            break;
        }
        starts.push(len);
        len /= 2;
    }
    let mut temp = vec![0.0; n];
    for cur in starts.into_iter().rev() {
        let half = cur / 2;
        for i in 0..half {
            let a = data[i];
            let d = data[half + i];
            temp[2 * i] = (a + d) * inv_s2;
            temp[2 * i + 1] = (a - d) * inv_s2;
        }
        data[..cur].copy_from_slice(&temp[..cur]);
    }
    data
}

/// Soft-threshold Haar wavelet denoising (preserves coarse approximation coefficients).
#[must_use]
pub fn haar_denoise(signal: &[f64], levels: usize, threshold: f64) -> (Vec<f64>, Vec<f64>) {
    let mut coeffs = haar_dwt(signal, levels);
    let mut approx_len = coeffs.len();
    for _ in 0..levels {
        if approx_len < 2 {
            break;
        }
        approx_len /= 2;
    }
    let limit = threshold.max(0.0);
    for c in coeffs.iter_mut().skip(approx_len) {
        let mag = c.abs();
        *c = if mag <= limit {
            0.0
        } else {
            c.signum() * (mag - limit)
        };
    }
    let denoised = haar_idwt(&coeffs, levels);
    (denoised, coeffs)
}

/// Computes Signal-to-Noise Ratio in decibels between `clean` and `test`.
#[must_use]
pub fn snr_db(clean: &[f64], test: &[f64]) -> f64 {
    let sig: f64 = clean.iter().map(|x| x * x).sum();
    let err: f64 = clean.iter().zip(test).map(|(a, b)| (a - b) * (a - b)).sum();
    if err < 1e-12 {
        99.9
    } else {
        10.0 * (sig.max(1e-12) / err).log10()
    }
}

/// Computes a Morlet continuous wavelet time-frequency scalogram (`scales x time_bins`) in `[0, 1]`.
#[must_use]
pub fn morlet_scalogram(signal: &[f64], scales: usize, time_bins: usize) -> Vec<f64> {
    let s_count = scales.clamp(8, 32);
    let t_count = time_bins.clamp(16, 96);
    let n = signal.len();
    let mut grid = vec![0.0; s_count * t_count];
    let mut max_val = 1e-9_f64;
    let w0 = 5.5;

    for si in 0..s_count {
        // Log-spaced scales from fine (high frequency, top row) to coarse (low frequency, bottom row).
        let frac = si as f64 / (s_count - 1).max(1) as f64;
        let scale = 1.6 * (16.0_f64).powf(frac);
        let radius = (scale * 2.8).ceil() as isize;
        let norm = 1.0 / scale.sqrt();

        for ti in 0..t_count {
            let center = (ti as f64 + 0.5) / t_count as f64 * n as f64;
            let ci = center as isize;
            let mut re = 0.0_f64;
            let mut im = 0.0_f64;
            for offset in -radius..=radius {
                let idx = ci + offset;
                if idx < 0 || idx >= n as isize {
                    continue;
                }
                let u = offset as f64 / scale;
                let gauss = (-0.5 * u * u).exp() * PI.powf(-0.25);
                let sample = signal[idx as usize];
                re += sample * gauss * (w0 * u).cos();
                im -= sample * gauss * (w0 * u).sin();
            }
            let mag = (re * re + im * im).sqrt() * norm;
            grid[si * t_count + ti] = mag;
            max_val = max_val.max(mag);
        }
    }
    for v in &mut grid {
        *v /= max_val;
    }
    grid
}
