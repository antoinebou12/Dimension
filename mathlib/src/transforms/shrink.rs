//! Keep a few large coefficients and drop the rest: the idea behind compression and denoising.

/// Keeps the `count` coefficients with the largest size and sets all others to zero.
#[must_use]
pub fn keep_largest(coefficients: &[f64], count: usize) -> Vec<f64> {
    let mut order: Vec<usize> = (0..coefficients.len()).collect();
    order.sort_by(|&a, &b| coefficients[b].abs().total_cmp(&coefficients[a].abs()));
    let mut kept = vec![0.0; coefficients.len()];
    for &i in order.iter().take(count) {
        kept[i] = coefficients[i];
    }
    kept
}

/// Drops the details of a wavelet transform whose size is at most `limit` (hard threshold). The
/// first `averages` coefficients are no details and stay as they are.
#[must_use]
pub fn drop_small_details(coefficients: &[f64], averages: usize, limit: f64) -> Vec<f64> {
    let keep = |(i, &c): (usize, &f64)| {
        if i < averages || c.abs() > limit {
            c
        } else {
            0.0
        }
    };
    coefficients.iter().enumerate().map(keep).collect()
}

/// The limit below which noise hides, from the finest details of a wavelet transform.
///
/// The finest details are nearly all noise, so their median size shows how strong the noise is:
/// σ = median / 0.6745 for a bell curve. The largest of n such numbers is rarely above
/// σ √(2 ln n), which is the "universal threshold" of Donoho and Johnstone (1994).
/// `n` is the length of the whole signal.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn noise_limit(finest: &[f64], n: usize) -> f64 {
    if finest.is_empty() || n < 2 {
        return 0.0;
    }
    let mut sizes: Vec<f64> = finest.iter().map(|d| d.abs()).collect();
    sizes.sort_by(f64::total_cmp);
    let middle = sizes.len() / 2;
    let median = if sizes.len().is_multiple_of(2) {
        0.5 * (sizes[middle - 1] + sizes[middle])
    } else {
        sizes[middle]
    };
    median / 0.6745 * (2.0 * (n as f64).ln()).sqrt()
}
