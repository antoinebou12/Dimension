use algorithms::rendering::glow::{glow, planck};

#[test]
fn hotter_bodies_peak_at_shorter_wavelengths() {
    // Wien's displacement constant in meter kelvins.
    for temperature in [1200.0, 3000.0, 5800.0] {
        let peak = 2.897_772e-3 / temperature;
        let maximum = planck(peak, temperature);
        assert!(maximum > planck(peak * 0.99, temperature));
        assert!(maximum > planck(peak * 1.01, temperature));
    }
}

#[test]
fn heating_coals_increases_visible_power_and_the_blue_fraction() {
    let coal = glow(1200.0);
    let flame = glow(2000.0);
    assert!(coal.into_iter().zip(flame).all(|(a, b)| b > a));
    assert!(flame[2] / flame[0] > coal[2] / coal[0]);
}
