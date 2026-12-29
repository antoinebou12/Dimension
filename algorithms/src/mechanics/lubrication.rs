//! 1D Reynolds hydrodynamic slider-bearing lubrication and Stribeck friction curve.
//!
//! Solves `d/dx (h^3 dp/dx) = 6 * eta * U * dh/dx` with zero end pressures using a direct
//! tridiagonal Thomas solver, and evaluates boundary / mixed / hydrodynamic Stribeck regimes.
//!
//! Zero external dependencies.

/// Parameters for a tilted-pad hydrodynamic slider bearing.
#[derive(Debug, Clone, Copy)]
pub struct SliderBearing {
    /// Bearing pad length `L` (meters).
    pub length: f64,
    /// Inlet film thickness `h_inlet` (meters).
    pub h_inlet: f64,
    /// Outlet film thickness `h_outlet` (meters).
    pub h_outlet: f64,
    /// Dynamic viscosity `eta` (Pa * s).
    pub viscosity: f64,
    /// Lower runner sliding speed `U` (m/s).
    pub speed: f64,
    /// Composite RMS surface roughness `sigma` (meters).
    pub roughness: f64,
}

/// Solution of the 1D Reynolds equation across the bearing length.
#[derive(Debug, Clone)]
pub struct BearingSolution {
    /// Normalized grid coordinates `x in [0, L]`.
    pub xs: Vec<f64>,
    /// Film height `h(x)` in meters.
    pub heights: Vec<f64>,
    /// Hydrodynamic gauge pressure `p(x)` in Pascals (clamped `>= 0` for Reynolds cavitation).
    pub pressures: Vec<f64>,
    /// Integrated load capacity per unit width `W = integral p(x) dx` (N/m).
    pub load_per_width: f64,
    /// Peak fluid film pressure (Pa).
    pub peak_pressure: f64,
    /// Integrated viscous shear force per unit width `F_s` (N/m).
    pub shear_force: f64,
    /// Effective friction coefficient `mu = F_s / W` (or boundary estimate if `W == 0`).
    pub friction_coeff: f64,
    /// Film thickness ratio `Lambda = h_min / sigma`.
    pub film_ratio: f64,
    /// Lubrication regime label (`"Boundary"`, `"Mixed"`, or `"Hydrodynamic"`).
    pub regime: &'static str,
}

/// One point on a Stribeck friction curve.
#[derive(Debug, Clone, Copy)]
pub struct StribeckPoint {
    /// Dimensionless Hersey number `eta * U / p_avg`.
    pub hersey: f64,
    /// Film ratio `Lambda = h_min / sigma`.
    pub film_ratio: f64,
    /// Effective friction coefficient `mu`.
    pub mu: f64,
    /// Regime label (`"Boundary"`, `"Mixed"`, or `"Hydrodynamic"`).
    pub regime: &'static str,
}

fn classify_regime(lambda: f64) -> &'static str {
    if lambda < 1.0 {
        "Boundary"
    } else if lambda < 3.0 {
        "Mixed"
    } else {
        "Hydrodynamic"
    }
}

/// Solves the 1D steady incompressible Reynolds equation on `nodes` grid points via Thomas solve.
#[must_use]
pub fn solve_bearing(bearing: SliderBearing, nodes: usize) -> BearingSolution {
    let n = nodes.clamp(12, 200);
    let len = bearing.length.max(1e-4);
    let h_in = bearing.h_inlet.max(1e-7);
    let h_out = bearing.h_outlet.max(1e-7);
    let eta = bearing.viscosity.max(1e-5);
    let speed = bearing.speed.max(0.0);
    let sigma = bearing.roughness.max(1e-8);
    let dx = len / (n - 1) as f64;

    let mut xs = Vec::with_capacity(n);
    let mut heights = Vec::with_capacity(n);
    for i in 0..n {
        let s = i as f64 / (n - 1) as f64;
        xs.push(s * len);
        heights.push(h_in + s * (h_out - h_in));
    }

    // Assemble tridiagonal system for interior nodes 1..n-1 with p[0] = p[n-1] = 0.
    let m = n - 2;
    let mut lower = vec![0.0; m];
    let mut diag = vec![0.0; m];
    let mut upper = vec![0.0; m];
    let mut rhs = vec![0.0; m];

    for k in 0..m {
        let i = k + 1;
        let h_m = 0.5 * (heights[i - 1] + heights[i]);
        let h_p = 0.5 * (heights[i] + heights[i + 1]);
        let c_m = h_m * h_m * h_m;
        let c_p = h_p * h_p * h_p;
        if k > 0 {
            lower[k] = c_m;
        }
        diag[k] = -(c_m + c_p);
        if k + 1 < m {
            upper[k] = c_p;
        }
        rhs[k] = 6.0 * eta * speed * (heights[i + 1] - heights[i - 1]) * 0.5 * dx;
    }

    // Forward elimination (Thomas algorithm).
    for k in 1..m {
        let factor = lower[k] / diag[k - 1];
        diag[k] -= factor * upper[k - 1];
        rhs[k] -= factor * rhs[k - 1];
    }
    let mut interior = vec![0.0; m];
    interior[m - 1] = rhs[m - 1] / diag[m - 1];
    for k in (0..m - 1).rev() {
        interior[k] = (rhs[k] - upper[k] * interior[k + 1]) / diag[k];
    }

    let mut pressures = vec![0.0; n];
    let mut peak_pressure = 0.0_f64;
    for k in 0..m {
        // Half-Sommerfeld cavitation clamp for diverging wedges.
        let p = interior[k].max(0.0);
        pressures[k + 1] = p;
        peak_pressure = peak_pressure.max(p);
    }

    let mut load_per_width = 0.0_f64;
    let mut shear_force = 0.0_f64;
    for i in 0..(n - 1) {
        let h_avg = 0.5 * (heights[i] + heights[i + 1]);
        let p_avg = 0.5 * (pressures[i] + pressures[i + 1]);
        let dpdx = (pressures[i + 1] - pressures[i]) / dx;
        load_per_width += p_avg * dx;
        shear_force += (eta * speed / h_avg + 0.5 * h_avg * dpdx) * dx;
    }

    let h_min = h_in.min(h_out);
    let film_ratio = h_min / sigma;
    let regime = classify_regime(film_ratio);
    let friction_coeff = if load_per_width > 1e-6 {
        (shear_force / load_per_width).clamp(0.0, 0.5)
    } else {
        0.14
    };

    BearingSolution {
        xs,
        heights,
        pressures,
        load_per_width,
        peak_pressure,
        shear_force,
        friction_coeff,
        film_ratio,
        regime,
    }
}

/// Generates a full Stribeck curve spanning boundary, mixed, and hydrodynamic regimes.
#[must_use]
pub fn stribeck_curve(
    viscosity: f64,
    load: f64,
    roughness: f64,
    points: usize,
) -> Vec<StribeckPoint> {
    let count = points.clamp(12, 120);
    let eta = viscosity.max(1e-5);
    let p_avg = load.max(1.0);
    let sigma = roughness.max(1e-8);
    let mu_boundary = 0.14;
    let mut out = Vec::with_capacity(count);

    for i in 0..count {
        let t = i as f64 / (count - 1) as f64;
        // Sweep Hersey number logarithmically from 1e-9 to 1e-4.
        let hersey = 10.0_f64.powf(-9.0 + 5.0 * t);
        let speed = hersey * p_avg / eta;
        // Classic equilibrium film scaling h_min ~ C * sqrt(eta * U / p_avg).
        let h_min = 4.5e-3 * (eta * speed / p_avg).sqrt();
        let lambda = h_min / sigma;
        // Smooth asperity load-sharing transition + viscous Petroff drag rise.
        let solid_share = (-0.85 * lambda * lambda).exp();
        let mu_visc = 1.6e3 * hersey.powf(0.85);
        let mu = (mu_boundary * solid_share + (1.0 - solid_share) * (0.008 + mu_visc)).min(0.22);
        out.push(StribeckPoint {
            hersey,
            film_ratio: lambda,
            mu,
            regime: classify_regime(lambda),
        });
    }
    out
}
