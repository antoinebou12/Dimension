use algorithms::mechanics::lubrication::{SliderBearing, solve_bearing, stribeck_curve};

#[test]
fn converging_wedge_generates_positive_pressure_and_zero_ends() {
    let bearing = SliderBearing {
        length: 0.08,
        h_inlet: 40e-6,
        h_outlet: 15e-6,
        viscosity: 0.04,
        speed: 2.5,
        roughness: 1.5e-6,
    };
    let sol = solve_bearing(bearing, 60);
    assert_eq!(sol.pressures.len(), 60);
    assert_eq!(sol.pressures[0], 0.0);
    assert_eq!(*sol.pressures.last().unwrap(), 0.0);
    assert!(sol.peak_pressure > 1e4);
    assert!(sol.load_per_width > 1e2);
    assert!(sol.friction_coeff > 0.0 && sol.friction_coeff < 0.05);
    assert_eq!(sol.regime, "Hydrodynamic");

    // Diverging wedge produces cavitation-clamped zero load.
    let diverging = SliderBearing {
        h_inlet: 15e-6,
        h_outlet: 40e-6,
        ..bearing
    };
    let div_sol = solve_bearing(diverging, 40);
    assert!(div_sol.peak_pressure == 0.0);
    assert!(div_sol.load_per_width == 0.0);

    // Higher speed linearly increases hydrodynamic peak pressure.
    let faster = solve_bearing(
        SliderBearing {
            speed: 5.0,
            ..bearing
        },
        60,
    );
    assert!((faster.peak_pressure / sol.peak_pressure - 2.0).abs() < 1e-9);
}

#[test]
fn stribeck_curve_spans_boundary_mixed_and_hydrodynamic() {
    let pts = stribeck_curve(0.05, 5e5, 2e-6, 48);
    assert_eq!(pts.len(), 48);
    assert!(pts.iter().any(|p| p.regime == "Boundary"));
    assert!(pts.iter().any(|p| p.regime == "Mixed"));
    assert!(pts.iter().any(|p| p.regime == "Hydrodynamic"));
    // Minimum friction in mixed/hydrodynamic transition is lower than boundary friction.
    let boundary_mu = pts.first().unwrap().mu;
    let min_mu = pts.iter().map(|p| p.mu).fold(f64::INFINITY, f64::min);
    assert!(min_mu < 0.5 * boundary_mu);
    // All values strictly finite and increasing Hersey numbers.
    for w in pts.windows(2) {
        assert!(w[1].hersey > w[0].hersey);
        assert!(w[0].mu.is_finite());
    }
}
