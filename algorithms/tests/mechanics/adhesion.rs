use algorithms::mechanics::adhesion::{
    AdhesionError, BondState, NormalAdhesion, PullMode, StickyStrip, barrier, barrier_derivative,
    barrier_second_derivative, combined_force, equilibrium_gap, friction_f0, friction_f1,
    friction_f2, smooth_mu, smooth_mu_adhesion_f0, smooth_mu_adhesion_f1, smooth_mu_derivative,
    smooth_mu_friction_f0, smooth_mu_friction_f1, tangential_adhesion_f0, tangential_adhesion_f1,
    tangential_adhesion_f2,
};

fn close(a: f64, b: f64, tol: f64, label: &str) {
    assert!(
        (a - b).abs() <= tol,
        "{label}: expected {b}, got {a} (diff {})",
        (a - b).abs()
    );
}

#[test]
fn normal_adhesion_validates_inputs() {
    assert!(matches!(
        NormalAdhesion::new(0.0, 0.2, 10.0, 0.5),
        Err(AdhesionError::InvalidParameter(_))
    ));
    assert!(matches!(
        NormalAdhesion::new(0.2, 0.2, 10.0, 0.5),
        Err(AdhesionError::InvalidParameter(_))
    ));
    assert!(matches!(
        NormalAdhesion::new(0.3, 0.2, 10.0, 0.5),
        Err(AdhesionError::InvalidParameter(_))
    ));
    assert!(matches!(
        NormalAdhesion::new(f64::NAN, 0.2, 10.0, 0.5),
        Err(AdhesionError::NotFinite("d_p"))
    ));
    assert!(matches!(
        NormalAdhesion::new(0.1, 0.2, -1.0, 0.5),
        Err(AdhesionError::InvalidParameter(_))
    ));
    assert!(
        StickyStrip::new(
            1,
            NormalAdhesion::new(0.1, 0.3, 5.0, 0.5).unwrap(),
            PullMode::Peel
        )
        .is_err()
    );
}

#[test]
fn normal_adhesion_matches_derivatives_and_c1_joins() {
    let p = NormalAdhesion::new(0.08, 0.24, 18.0, 0.5).unwrap();
    let h = 1e-6;

    // Peak attractive force equals Y * eps_c at d = d_p and drops to zero at d_a.
    close(
        p.force(p.d_p),
        p.stiffness * p.critical_strain,
        1e-12,
        "peak force",
    );
    close(p.force(0.0), 0.0, 1e-12, "force at 0");
    close(p.force(p.d_a), 0.0, 1e-12, "force at d_a");
    close(p.potential(p.d_a), 0.0, 1e-12, "potential at d_a");
    close(p.potential(p.d_a + 0.1), 0.0, 1e-12, "potential past d_a");
    close(p.force(p.d_a + 0.1), 0.0, 1e-12, "force past d_a");

    // C1 continuity across d_p and d_a.
    close(
        p.potential(p.d_p - h),
        p.potential(p.d_p + h),
        1e-4,
        "a(d) join at d_p",
    );
    close(
        p.force(p.d_p - h),
        p.force(p.d_p + h),
        1e-4,
        "a'(d) join at d_p",
    );
    assert!(p.stiffness_at(0.5 * p.d_p) > 0.0, "stiffening below d_p");
    assert!(
        p.stiffness_at(0.5 * (p.d_p + p.d_a)) < 0.0,
        "softening between d_p and d_a"
    );

    // Finite-difference derivative checks inside both active regions.
    for d in [0.02, 0.06, 0.12, 0.2] {
        let fd1 = (p.potential(d + h) - p.potential(d - h)) / (2.0 * h);
        let fd2 = (p.force(d + h) - p.force(d - h)) / (2.0 * h);
        close(p.force(d), fd1, 1e-5, "a'(d) finite difference");
        close(p.stiffness_at(d), fd2, 1e-4, "a''(d) finite difference");
    }
}

#[test]
fn barrier_and_equilibrium_gap_match_derivatives() {
    let d_hat = 0.06;
    let h = 1e-6;
    for d in [0.008, 0.02, 0.04, 0.055] {
        let fd1 = (barrier(d + h, d_hat) - barrier(d - h, d_hat)) / (2.0 * h);
        let fd2 = (barrier_derivative(d + h, d_hat) - barrier_derivative(d - h, d_hat)) / (2.0 * h);
        close(
            barrier_derivative(d, d_hat),
            fd1,
            1e-5,
            "b'(d) finite difference",
        );
        close(
            barrier_second_derivative(d, d_hat),
            fd2,
            1e-4,
            "b''(d) finite difference",
        );
    }
    assert_eq!(barrier(d_hat, d_hat), 0.0);
    assert_eq!(barrier(d_hat * 2.0, d_hat), 0.0);
    assert!(barrier(0.0, d_hat).is_infinite());

    let adhesion = NormalAdhesion::new(0.08, 0.24, 15.0, 0.5).unwrap();
    let d_eq = equilibrium_gap(d_hat, 12.0, &adhesion).unwrap();
    assert!(d_eq > 0.0 && d_eq < d_hat);
    close(
        combined_force(d_eq, d_hat, 12.0, &adhesion),
        0.0,
        1e-6,
        "equilibrium force",
    );
    assert!(combined_force(0.5 * d_eq, d_hat, 12.0, &adhesion) > 0.0);
    assert!(combined_force(1.2 * d_eq, d_hat, 12.0, &adhesion) < 0.0);
}

#[test]
fn tangential_and_smooth_mu_mollifiers_match_integrals() {
    let eps = 0.1;
    let mu_s = 0.9;
    let mu_k = 0.35;
    let h = 1e-6;

    // Tangential adhesion breaks to zero at 2 * eps, while friction stays at 1.
    close(
        tangential_adhesion_f1(eps, eps),
        1.0,
        1e-12,
        "f1_a peak at eps",
    );
    close(
        tangential_adhesion_f1(2.0 * eps, eps),
        0.0,
        1e-12,
        "f1_a zero at 2*eps",
    );
    close(
        tangential_adhesion_f0(2.0 * eps, eps),
        4.0 * eps / 3.0,
        1e-12,
        "f0_a plateau",
    );
    close(friction_f1(eps, eps), 1.0, 1e-12, "f1 at eps");
    close(friction_f1(2.0 * eps, eps), 1.0, 1e-12, "f1 stays at 1");

    // Check smooth_mu endpoints and C1 continuity at eps / 2 and eps.
    close(smooth_mu(0.0, mu_s, mu_k, eps), mu_s, 1e-12, "smooth_mu(0)");
    close(
        smooth_mu(eps, mu_s, mu_k, eps),
        mu_k,
        1e-12,
        "smooth_mu(eps)",
    );
    close(
        smooth_mu(0.5 * eps - h, mu_s, mu_k, eps),
        smooth_mu(0.5 * eps + h, mu_s, mu_k, eps),
        1e-4,
        "smooth_mu join",
    );
    close(
        smooth_mu_derivative(0.5 * eps - h, mu_s, mu_k, eps),
        smooth_mu_derivative(0.5 * eps + h, mu_s, mu_k, eps),
        1e-3,
        "smooth_mu' join",
    );

    // Finite-difference checks across every piecewise branch.
    for y in [0.015, 0.04, 0.06, 0.09, 0.14, 0.19] {
        let fda1 =
            (tangential_adhesion_f0(y + h, eps) - tangential_adhesion_f0(y - h, eps)) / (2.0 * h);
        let fda2 =
            (tangential_adhesion_f1(y + h, eps) - tangential_adhesion_f1(y - h, eps)) / (2.0 * h);
        close(tangential_adhesion_f1(y, eps), fda1, 1e-5, "f1_a FD");
        close(tangential_adhesion_f2(y, eps), fda2, 1e-4, "f2_a FD");

        let fdf1 = (friction_f0(y + h, eps) - friction_f0(y - h, eps)) / (2.0 * h);
        let fdf2 = (friction_f1(y + h, eps) - friction_f1(y - h, eps)) / (2.0 * h);
        close(friction_f1(y, eps), fdf1, 1e-5, "f1 FD");
        close(friction_f2(y, eps), fdf2, 1e-4, "f2 FD");

        let fdm =
            (smooth_mu(y + h, mu_s, mu_k, eps) - smooth_mu(y - h, mu_s, mu_k, eps)) / (2.0 * h);
        close(
            smooth_mu_derivative(y, mu_s, mu_k, eps),
            fdm,
            1e-4,
            "smooth_mu' FD",
        );

        let fdsa = (smooth_mu_adhesion_f0(y + h, mu_s, mu_k, eps)
            - smooth_mu_adhesion_f0(y - h, mu_s, mu_k, eps))
            / (2.0 * h);
        close(
            smooth_mu_adhesion_f1(y, mu_s, mu_k, eps),
            fdsa,
            1e-5,
            "smooth_mu_a1 FD",
        );

        let fdsf = (smooth_mu_friction_f0(y + h, mu_s, mu_k, eps)
            - smooth_mu_friction_f0(y - h, mu_s, mu_k, eps))
            / (2.0 * h);
        close(
            smooth_mu_friction_f1(y, mu_s, mu_k, eps),
            fdsf,
            1e-5,
            "smooth_mu_f1 FD",
        );
    }

    // Equal static and kinetic coefficients collapse cleanly to constant mu * f0.
    close(
        smooth_mu_adhesion_f0(0.08, 0.5, 0.5, eps),
        0.5 * tangential_adhesion_f0(0.08, eps),
        1e-12,
        "equal mu adhesion",
    );
    close(
        smooth_mu_friction_f0(0.08, 0.5, 0.5, eps),
        0.5 * friction_f0(0.08, eps),
        1e-12,
        "equal mu friction",
    );
}

#[test]
fn peeling_takes_less_peak_force_than_uniform_pull() {
    let adhesion = NormalAdhesion::new(0.10, 0.28, 12.0, 0.5).unwrap();
    let mut peel = StickyStrip::new(14, adhesion, PullMode::Peel).unwrap();
    let mut uniform = StickyStrip::new(14, adhesion, PullMode::Uniform).unwrap();

    for step in 0..320 {
        let height = 0.08 + step as f64 * 0.004;
        peel.set_pull_height(height);
        uniform.set_pull_height(height);
        peel.step(1.0 / 60.0);
        uniform.step(1.0 / 60.0);
    }

    assert!(
        peel.active_bonds() < peel.len(),
        "peeling should break some bonds"
    );
    assert!(
        uniform.peak_force() > 2.0 * peel.peak_force(),
        "uniform pull ({}) should require far more peak force than peeling ({})",
        uniform.peak_force(),
        peel.peak_force()
    );
}

#[test]
fn upside_down_strip_holds_until_gravity_wins_and_extremes_stay_finite() {
    let strong = NormalAdhesion::new(0.12, 0.36, 20.0, 0.5).unwrap();
    let mut strip = StickyStrip::new(10, strong, PullMode::Peel).unwrap();
    strip.set_tilt_radians(std::f64::consts::PI);
    for _ in 0..180 {
        strip.step(1.0 / 60.0);
    }
    assert_eq!(
        strip.active_bonds(),
        strip.len(),
        "strong adhesion holds upside down"
    );
    assert!(strip.bond_states().iter().all(|s| *s != BondState::Broken));

    // Extreme values: maximum stiffness, tilt, pull height, and huge dt for 2000+ steps.
    let extreme = NormalAdhesion::new(0.05, 0.60, 80.0, 1.0).unwrap();
    let mut stress = StickyStrip::new(16, extreme, PullMode::Uniform).unwrap();
    stress.set_tilt_radians(std::f64::consts::PI);
    stress.set_pull_height(2.2);
    for _ in 0..2000 {
        stress.step(0.05);
    }
    for p in stress.positions() {
        assert!(p[0].is_finite() && p[1].is_finite() && p[2].is_finite());
    }
    assert!(stress.handle_force().is_finite());
    assert!(stress.peak_force().is_finite());
}
