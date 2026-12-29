use algorithms::sound::wavelet::{
    demo_signal, haar_denoise, haar_dwt, haar_idwt, morlet_scalogram, snr_db,
};

#[test]
fn haar_dwt_round_trip_is_exact() {
    let (clean, _) = demo_signal("rock-riff", 256, 0.0);
    let coeffs = haar_dwt(&clean, 4);
    let rec = haar_idwt(&coeffs, 4);
    for (a, b) in clean.iter().zip(&rec) {
        assert!((a - b).abs() < 1e-10);
    }
}

#[test]
fn wavelet_denoising_improves_snr_and_scalogram_is_normalized() {
    let (clean, noisy) = demo_signal("rock-riff", 256, 0.22);
    let (denoised, _) = haar_denoise(&noisy, 3, 0.16);
    assert!(
        snr_db(&clean, &denoised) > snr_db(&clean, &noisy),
        "denoised SNR should exceed noisy SNR"
    );
    let scalo = morlet_scalogram(&clean, 16, 48);
    assert_eq!(scalo.len(), 16 * 48);
    let max_v = scalo.iter().copied().fold(0.0_f64, f64::max);
    assert!((max_v - 1.0).abs() < 1e-9);
}
