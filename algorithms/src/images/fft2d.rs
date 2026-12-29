//! Zero-dependency radix-2 Cooley-Tukey 1D & separable 2D FFT / IFFT for image filtering.

use std::f64::consts::PI;

/// Complex sample `(re, im)`.
#[derive(Debug, Clone, Copy, Default)]
pub struct C64 {
    /// Real part.
    pub re: f64,
    /// Imaginary part.
    pub im: f64,
}

impl C64 {
    /// Squared magnitude.
    #[must_use]
    pub fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    /// Magnitude.
    #[must_use]
    pub fn mag(self) -> f64 {
        self.norm_sq().sqrt()
    }
}

/// In-place radix-2 Cooley-Tukey 1D FFT (requires `buf.len().is_power_of_two()`).
pub fn fft1d(buf: &mut [C64], inverse: bool) {
    let n = buf.len();
    assert!(n.is_power_of_two(), "FFT length must be a power of two");

    // Bit-reversal permutation.
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            buf.swap(i, j);
        }
    }

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2usize;
    while len <= n {
        let ang = sign * 2.0 * PI / len as f64;
        let wlen = C64 {
            re: ang.cos(),
            im: ang.sin(),
        };
        let half = len / 2;
        for start in (0..n).step_by(len) {
            let mut w = C64 { re: 1.0, im: 0.0 };
            for k in 0..half {
                let u = buf[start + k];
                let v0 = buf[start + k + half];
                let v = C64 {
                    re: v0.re * w.re - v0.im * w.im,
                    im: v0.re * w.im + v0.im * w.re,
                };
                buf[start + k] = C64 {
                    re: u.re + v.re,
                    im: u.im + v.im,
                };
                buf[start + k + half] = C64 {
                    re: u.re - v.re,
                    im: u.im - v.im,
                };
                w = C64 {
                    re: w.re * wlen.re - w.im * wlen.im,
                    im: w.re * wlen.im + w.im * wlen.re,
                };
            }
        }
        len <<= 1;
    }

    if inverse {
        let inv = 1.0 / n as f64;
        for x in buf {
            x.re *= inv;
            x.im *= inv;
        }
    }
}

/// Separable 2D FFT / IFFT on a row-major `size x size` power-of-two buffer.
pub fn fft2d(data: &mut [C64], size: usize, inverse: bool) {
    assert_eq!(data.len(), size * size);
    // Transform rows.
    for row in data.chunks_exact_mut(size) {
        fft1d(row, inverse);
    }
    // Transform columns.
    let mut col = vec![C64::default(); size];
    for c in 0..size {
        for r in 0..size {
            col[r] = data[r * size + c];
        }
        fft1d(&mut col, inverse);
        for r in 0..size {
            data[r * size + c] = col[r];
        }
    }
}

/// Swaps quadrants to center the DC component at `(size/2, size/2)`.
#[must_use]
pub fn fftshift(data: &[C64], size: usize) -> Vec<C64> {
    let half = size / 2;
    let mut out = vec![C64::default(); size * size];
    for r in 0..size {
        let sr = (r + half) % size;
        for c in 0..size {
            let sc = (c + half) % size;
            out[sr * size + sc] = data[r * size + c];
        }
    }
    out
}

/// Generates one of four deterministic `size x size` grayscale images in `[0, 1]`.
#[must_use]
pub fn demo_image(kind: &str, size: usize) -> Vec<f64> {
    let mut img = vec![0.0; size * size];
    for r in 0..size {
        let y = r as f64 / size as f64;
        for c in 0..size {
            let x = c as f64 / size as f64;
            let v = match kind {
                "checker" => {
                    let a = (r / (size / 8).max(1)) % 2;
                    let b = (c / (size / 8).max(1)) % 2;
                    if a == b { 0.88 } else { 0.12 }
                }
                "rings" => {
                    let d = (x - 0.5).hypot(y - 0.5);
                    0.5 + 0.45 * (d * 44.0).cos()
                }
                "noisy-stripes" => {
                    let base = if (x - 0.5).hypot(y - 0.5) < 0.28 {
                        0.82
                    } else if x > 0.18 && x < 0.82 && y > 0.18 && y < 0.82 {
                        0.42
                    } else {
                        0.12
                    };
                    // Periodic diagonal interference producing crisp twin peaks in 2D FFT.
                    let stripe = 0.22 * (2.0 * PI * (12.0 * x + 8.0 * y)).sin();
                    base + stripe
                }
                _ => {
                    // Simple stylized house silhouette with window & roof.
                    let mut p = 0.12 + 0.25 * (1.0 - y);
                    if y > 0.44 && y < 0.86 && x > 0.24 && x < 0.76 {
                        p = 0.72;
                    }
                    if y > 0.22 && y <= 0.45 && (x - 0.5).abs() < (y - 0.20) * 1.25 {
                        p = 0.30;
                    }
                    if y > 0.55 && y < 0.72 && x > 0.33 && x < 0.46 {
                        p = 0.94;
                    }
                    if y > 0.60 && y < 0.86 && x > 0.54 && x < 0.66 {
                        p = 0.18;
                    }
                    p
                }
            };
            img[r * size + c] = v.clamp(0.0, 1.0);
        }
    }
    img
}

/// Output of applying a 2D frequency filter to an image.
#[derive(Debug, Clone)]
pub struct FftFilterOutput {
    /// Image dimension (`N x N`).
    pub size: usize,
    /// Original spatial pixels `[0, 1]`.
    pub original: Vec<f64>,
    /// Filtered & reconstructed spatial pixels `[0, 1]`.
    pub reconstructed: Vec<f64>,
    /// Centered log-magnitude spectrum normalized to `[0, 1]`.
    pub spectrum: Vec<f64>,
    /// Centered filter mask values `[0, 1]`.
    pub mask: Vec<f64>,
    /// Percentage of spectral energy retained after masking.
    pub energy_pct: f64,
    /// PSNR (dB) between original (or clean reference for noisy-stripes) and reconstructed image.
    pub psnr_db: f64,
}

/// Computes 2D FFT, applies `filter` (`"lowpass"`, `"highpass"`, `"bandpass"`, `"notch"`), and inverts.
#[must_use]
pub fn filter_image_2d(
    kind: &str,
    size: usize,
    filter: &str,
    radius_px: f64,
    bandwidth_px: f64,
) -> FftFilterOutput {
    let n = size.next_power_of_two().clamp(16, 64);
    let original = demo_image(kind, n);
    let mut freq: Vec<C64> = original.iter().map(|&re| C64 { re, im: 0.0 }).collect();
    fft2d(&mut freq, n, false);

    let shifted = fftshift(&freq, n);
    let half = n as f64 * 0.5;
    let rad = radius_px.clamp(1.0, half);
    let bw = bandwidth_px.clamp(1.5, half * 0.6);

    let mut mask = vec![1.0; n * n];
    let mut total_e = 0.0_f64;
    let mut kept_e = 0.0_f64;
    let mut max_log = 1e-9_f64;
    let mut log_mag = vec![0.0; n * n];

    // Notch targets matching periodic stripe frequency (fx = +-12, fy = +-8).
    let notch_centers = [(half + 12.0, half + 8.0), (half - 12.0, half - 8.0)];

    let mut masked_shifted = vec![C64::default(); n * n];
    for r in 0..n {
        for c in 0..n {
            let idx = r * n + c;
            let d = (c as f64 - half).hypot(r as f64 - half);
            let m = match filter {
                "highpass" => {
                    if d >= rad {
                        1.0
                    } else {
                        0.0
                    }
                }
                "bandpass" => {
                    if (d - rad).abs() <= bw {
                        1.0
                    } else {
                        0.0
                    }
                }
                "notch" => {
                    let hit = notch_centers
                        .iter()
                        .any(|&(nc, nr)| (c as f64 - nc).hypot(r as f64 - nr) <= bw.max(2.6));
                    if hit { 0.0 } else { 1.0 }
                }
                _ => {
                    if d <= rad {
                        1.0
                    } else {
                        0.0
                    }
                }
            };
            mask[idx] = m;
            let e = shifted[idx].norm_sq();
            total_e += e;
            kept_e += e * m * m;
            let lg = (1.0 + shifted[idx].mag()).ln();
            log_mag[idx] = lg;
            max_log = max_log.max(lg);
            masked_shifted[idx] = C64 {
                re: shifted[idx].re * m,
                im: shifted[idx].im * m,
            };
        }
    }

    let spectrum: Vec<f64> = log_mag.iter().map(|&v| v / max_log).collect();
    let mut unshifted = fftshift(&masked_shifted, n);
    fft2d(&mut unshifted, n, true);
    let reconstructed: Vec<f64> = unshifted.iter().map(|c| c.re.clamp(0.0, 1.0)).collect();

    // For noisy-stripes, measure PSNR against the clean underlying shapes so notch filtering shows gain!
    let reference: Vec<f64> = if kind == "noisy-stripes" {
        (0..n * n)
            .map(|idx| {
                let x = (idx % n) as f64 / n as f64;
                let y = (idx / n) as f64 / n as f64;
                if (x - 0.5).hypot(y - 0.5) < 0.28 {
                    0.82
                } else if x > 0.18 && x < 0.82 && y > 0.18 && y < 0.82 {
                    0.42
                } else {
                    0.12
                }
            })
            .collect()
    } else {
        original.clone()
    };

    let mse = reference
        .iter()
        .zip(&reconstructed)
        .map(|(a, b)| (a - b) * (a - b))
        .sum::<f64>()
        / (n * n) as f64;
    let psnr_db = if mse < 1e-12 {
        99.9
    } else {
        10.0 * (1.0 / mse).log10()
    };
    let energy_pct = if total_e > 1e-12 {
        kept_e / total_e * 100.0
    } else {
        100.0
    };

    FftFilterOutput {
        size: n,
        original,
        reconstructed,
        spectrum,
        mask,
        energy_pct,
        psnr_db,
    }
}
