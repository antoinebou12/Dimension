//! Tests for multi-level Haar and Daubechies-4 (db4) wavelets.

use mathlib::{
    dwt_db4_forward, dwt_db4_inverse, dwt_haar_multilevel_forward, dwt_haar_multilevel_inverse,
};

#[test]
fn haar_multilevel_round_trip_and_energy() {
    let signal: Vec<f64> = (0..64)
        .map(|i| {
            (i as f64 * 0.25).sin() + 0.4 * (i as f64 * 0.9).cos() + if i > 32 { 1.5 } else { 0.0 }
        })
        .collect();
    let e_in: f64 = signal.iter().map(|v| v * v).sum();
    for levels in 1..=6 {
        let coeffs = dwt_haar_multilevel_forward(&signal, levels);
        let e_out: f64 = coeffs.iter().map(|v| v * v).sum();
        assert!(
            (e_in - e_out).abs() < 1e-10,
            "Haar level {levels} Parseval failed: {e_in} vs {e_out}"
        );
        let rec = dwt_haar_multilevel_inverse(&coeffs, levels);
        for (a, b) in signal.iter().zip(rec.iter()) {
            assert!((a - b).abs() < 1e-11, "Haar level {levels}: {a} vs {b}");
        }
    }
}

#[test]
fn db4_round_trip_and_energy() {
    let signal: Vec<f64> = (0..64)
        .map(|i| (i as f64 * 0.18).sin() * 1.4 - 0.5 * (i as f64 * 0.63).cos())
        .collect();
    let e_in: f64 = signal.iter().map(|v| v * v).sum();
    let coeffs = dwt_db4_forward(&signal);
    let e_out: f64 = coeffs.iter().map(|v| v * v).sum();
    assert!(
        (e_in - e_out).abs() < 1e-10,
        "db4 Parseval failed: {e_in} vs {e_out}"
    );
    let rec = dwt_db4_inverse(&coeffs);
    for (a, b) in signal.iter().zip(rec.iter()) {
        assert!((a - b).abs() < 1e-11, "db4 inverse mismatch: {a} vs {b}");
    }
    // Linear ramp yields near-zero interior detail coefficients (db4 has 2 vanishing moments).
    let ramp: Vec<f64> = (0..32).map(|i| i as f64 * 0.5 + 1.0).collect();
    let rc = dwt_db4_forward(&ramp);
    for &d in &rc[16..30] {
        assert!(
            d.abs() < 1e-11,
            "db4 detail on linear ramp should vanish, got {d}"
        );
    }
}
