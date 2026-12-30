//! Sequential minimal optimization (Platt, 1998), the solver behind both SVMs.
//!
//! It finds the `α` with the smallest `½ Σᵢⱼ αᵢ αⱼ yᵢ yⱼ Kᵢⱼ − Σᵢ αᵢ`, where all `αᵢ` are between 0 and
//! C, and `Σᵢ αᵢ yᵢ = 0`. No `α` can change alone because of the last condition, so each step changes
//! two of them.

use super::SvmOptions;

/// Weight of each sample, and the bias.
pub(super) struct Solution {
    pub alpha: Vec<f64>,
    pub bias: f64,
}

/// Solves the problem for the matrix `kernel`, stored row by row, and labels that are 1 or −1. Both
/// must occur. Before each step, `visit` gets the weights, the bias, how much two samples disagree about
/// the bias, and the two samples that change next. The last time, there is no such pair.
pub(super) fn solve(
    kernel: &[f64],
    y: &[f64],
    options: &SvmOptions,
    mut visit: impl FnMut(&[f64], f64, f64, Option<[usize; 2]>),
) -> Solution {
    let (n, c) = (y.len(), options.c);
    let mut alpha = vec![0.0; n];
    // yᵢ − Σⱼ αⱼ yⱼ Kᵢⱼ. This is the bias with which sample i lies exactly on the margin.
    let mut wanted = y.to_vec();
    // How far αᵢ yᵢ can still grow, or shrink.
    let up = |alpha: &[f64], i: usize| if y[i] > 0.0 { c - alpha[i] } else { alpha[i] };
    let down = |alpha: &[f64], i: usize| if y[i] > 0.0 { alpha[i] } else { c - alpha[i] };

    let steps = n.saturating_mul(options.max_iters as usize);
    let mut bias = 0.0;
    for left in (0..=steps).rev() {
        // Samples that can grow want a bias of at least `low`, and samples that can shrink want one
        // of at most `high`. As soon as these fit together, the solution is found.
        let (mut low, mut high, mut i) = (f64::NEG_INFINITY, f64::INFINITY, 0);
        for (s, &bias) in wanted.iter().enumerate() {
            if bias > low && up(&alpha, s) > 0.0 {
                (low, i) = (bias, s);
            }
            if bias < high && down(&alpha, s) > 0.0 {
                high = bias;
            }
        }
        bias = f64::midpoint(low, high);
        if low - high <= options.tol || left == 0 {
            visit(&alpha, bias, low - high, None);
            break;
        }

        // The partner with which the sum falls most (Fan, Chen and Lin, 2005).
        let row = &kernel[i * n..][..n];
        let bend = |j: usize| (row[i] + kernel[j * n + j] - 2.0 * row[j]).max(1e-12);
        let (mut best, mut j) = (0.0, i);
        for (s, &bias) in wanted.iter().enumerate() {
            let gap = low - bias;
            if gap > 0.0 && down(&alpha, s) > 0.0 && gap * gap / bend(s) > best {
                (best, j) = (gap * gap / bend(s), s);
            }
        }
        visit(&alpha, bias, low - high, Some([i, j]));

        let (most_i, most_j) = (up(&alpha, i), down(&alpha, j));
        let step = ((low - wanted[j]) / bend(j)).min(most_i).min(most_j);
        // At a limit, rounding must not leave a tiny rest.
        let limit = |s: usize, grows: bool| if grows == (y[s] > 0.0) { c } else { 0.0 };
        alpha[i] = if step < most_i {
            alpha[i] + y[i] * step
        } else {
            limit(i, true)
        };
        alpha[j] = if step < most_j {
            alpha[j] - y[j] * step
        } else {
            limit(j, false)
        };
        let other = &kernel[j * n..][..n];
        for ((wanted, a), b) in wanted.iter_mut().zip(row).zip(other) {
            *wanted -= step * (a - b);
        }
    }
    Solution { alpha, bias }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cost of the split itself is never below minus the sum that [`solve`] makes small, and
    /// both are equal only for the best split. So a small gap proves the solution.
    #[test]
    fn the_solution_is_proven_by_its_gap() {
        let mut seed = 1_u64;
        let mut random = || {
            seed = seed * 16_807 % 2_147_483_647;
            seed as f64 / 2_147_483_647.0
        };
        for round in 0..60 {
            let n = 10 + round;
            let y: Vec<_> = (0..n)
                .map(|i| if i % 3 == 0 { 1.0 } else { -1.0 })
                .collect();
            // The groups overlap more or less.
            let apart = 0.05 * round as f64;
            let points: Vec<_> = y
                .iter()
                .map(|y| [y * apart + 3.0 * random(), 3.0 * random()])
                .collect();
            let mut kernel = Vec::new();
            for a in &points {
                for b in &points {
                    let (dot, dx, dy) = (a[0] * b[0] + a[1] * b[1], a[0] - b[0], a[1] - b[1]);
                    kernel.push(if round % 2 == 0 {
                        dot
                    } else {
                        (-dx * dx - dy * dy).exp()
                    });
                }
            }
            let options = SvmOptions {
                c: [0.1, 1.0, 20.0][round % 3],
                tol: 1e-6,
                ..Default::default()
            };
            let Solution { alpha, bias } = solve(&kernel, &y, &options, |_, _, _, _| {});

            assert!(alpha.iter().all(|a| (0.0..=options.c).contains(a)));
            let balance: f64 = alpha.iter().zip(&y).map(|(a, y)| a * y).sum();
            assert!(balance.abs() < 1e-9 * options.c * n as f64, "round {round}");
            let score = |i: usize| {
                (0..n)
                    .map(|j| alpha[j] * y[j] * kernel[i * n + j])
                    .sum::<f64>()
            };
            let size: f64 = (0..n).map(|i| alpha[i] * y[i] * score(i)).sum();
            let late = |i: usize| (1.0 - y[i] * (score(i) + bias)).max(0.0);
            let cost = 0.5 * size + options.c * (0..n).map(late).sum::<f64>();
            let bound = alpha.iter().sum::<f64>() - 0.5 * size;
            assert!(
                (cost - bound).abs() < 1e-4 * (1.0 + cost),
                "round {round}: {cost} and {bound}"
            );
        }
    }
}
