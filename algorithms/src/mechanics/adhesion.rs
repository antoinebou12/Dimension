//! Smooth contact barrier, normal and tangential adhesion, and static-to-kinetic friction.
//!
//! Incremental Potential Contact (IPC) prevents interpenetration with a logarithmic barrier that
//! turns on below a gap threshold. Fang and Li et al. (2023) add a piecewise quadratic normal
//! adhesion potential that pulls surfaces together across a short range and breaks cleanly to
//! zero at an activation distance. Along the tangent plane, adhesion fades back to zero once the
//! slip passes a threshold, while Coulomb friction stays at its kinetic plateau.
//!
//! All potential and mollifier functions run in O(1) time without heap allocation. The
//! [`StickyStrip`] simulation steps a chain of nodes in 3D with reused buffers so peeling from
//! one end can be compared directly against pulling the whole strip at once.
//!
//! Sources:
//! - Li et al., "Incremental Potential Contact: Intersection- and Inversion-free, Large-Deformation
//!   Dynamics", SIGGRAPH 2020.
//! - Fang, Li, et al., "Augmented Incremental Potential Contact for Sticky Interactions",
//!   SIGGRAPH Asia 2023.
//! - IPC Toolkit, documentation of adhesion and of friction that changes from rest to motion.

use std::error::Error;
use std::fmt;

/// Error returned when an adhesion or mollifier parameter is invalid.
#[derive(Debug, Clone, PartialEq)]
pub enum AdhesionError {
    /// A parameter was NaN or infinite.
    NotFinite(&'static str),
    /// A parameter violated a positivity or ordering requirement.
    InvalidParameter(&'static str),
}

impl fmt::Display for AdhesionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFinite(name) => write!(f, "{name} must be finite"),
            Self::InvalidParameter(msg) => f.write_str(msg),
        }
    }
}

impl Error for AdhesionError {}

fn check_finite(value: f64, name: &'static str) -> Result<f64, AdhesionError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(AdhesionError::NotFinite(name))
    }
}

/// Parameters for the IPC normal adhesion potential of Fang and Li et al. (2023).
///
/// The potential is piecewise quadratic with zero value and zero slope at `d_a`, a peak pulling
/// force equal to `stiffness * critical_strain` at `d_p`, and zero force at `d = 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalAdhesion {
    /// Distance `d_p` where the attractive force peaks (`0 < d_p < d_a`).
    pub d_p: f64,
    /// Activation distance `d_a` beyond which adhesion is exactly zero.
    pub d_a: f64,
    /// Effective adhesion stiffness `Y` (units of stress or force per length).
    pub stiffness: f64,
    /// Critical strain `eps_c` that scales the peak attractive force `Y * eps_c`.
    pub critical_strain: f64,
    /// Quadratic coefficient `a_2 < 0` on `[d_p, d_a)`.
    pub a2: f64,
    /// Quadratic coefficient `a_1 > 0` on `[0, d_p)`.
    pub a1: f64,
    /// Constant shift `c_1` that makes the potential continuous at `d_p`.
    pub c1: f64,
}

impl NormalAdhesion {
    /// Builds validated normal adhesion parameters and precomputes `a_1`, `a_2`, and `c_1`.
    ///
    /// # Errors
    /// Returns [`AdhesionError`] if any value is non-finite, `d_p <= 0`, `d_p >= d_a`,
    /// `stiffness <= 0`, or `critical_strain <= 0`.
    ///
    /// # Examples
    /// ```
    /// use algorithms::mechanics::adhesion::NormalAdhesion;
    ///
    /// let params = NormalAdhesion::new(0.05, 0.15, 20.0, 0.5).unwrap();
    /// assert!((params.force(params.d_p) - params.max_force()).abs() < 1e-12);
    /// assert_eq!(params.force(params.d_a), 0.0);
    /// ```
    pub fn new(
        d_p: f64,
        d_a: f64,
        stiffness: f64,
        critical_strain: f64,
    ) -> Result<Self, AdhesionError> {
        let d_p = check_finite(d_p, "d_p")?;
        let d_a = check_finite(d_a, "d_a")?;
        let stiffness = check_finite(stiffness, "stiffness")?;
        let critical_strain = check_finite(critical_strain, "critical_strain")?;
        if d_p <= 0.0 {
            return Err(AdhesionError::InvalidParameter("d_p must be positive"));
        }
        if d_a <= d_p {
            return Err(AdhesionError::InvalidParameter(
                "d_a must be greater than d_p",
            ));
        }
        if stiffness <= 0.0 {
            return Err(AdhesionError::InvalidParameter(
                "stiffness must be positive",
            ));
        }
        if critical_strain <= 0.0 {
            return Err(AdhesionError::InvalidParameter(
                "critical_strain must be positive",
            ));
        }
        let a2 = stiffness * critical_strain / (2.0 * (d_p - d_a));
        let a1 = a2 * (1.0 - d_a / d_p);
        let gap = d_a - d_p;
        let c1 = a2 * gap * gap - a1 * d_p * d_p;
        Ok(Self {
            d_p,
            d_a,
            stiffness,
            critical_strain,
            a2,
            a1,
            c1,
        })
    }

    /// Maximum attractive force magnitude `Y * eps_c`, reached at `d = d_p`.
    #[must_use]
    pub fn max_force(&self) -> f64 {
        2.0 * self.a2 * (self.d_p - self.d_a)
    }

    /// Normal adhesion potential `a(d)` for gap `d >= 0`.
    ///
    /// Negative values are clamped to `0.0`.
    #[must_use]
    pub fn potential(&self, d: f64) -> f64 {
        let d = d.max(0.0);
        if d < self.d_p {
            self.a1 * d * d + self.c1
        } else if d < self.d_a {
            let rem = d - self.d_a;
            self.a2 * rem * rem
        } else {
            0.0
        }
    }

    /// First derivative `a'(d)` of the normal adhesion potential.
    ///
    /// This value is non-negative: the physical force on the surface along `+d` is `-a'(d)`,
    /// which pulls the surfaces together when `0 < d < d_a`.
    #[must_use]
    pub fn force(&self, d: f64) -> f64 {
        let d = d.max(0.0);
        if d < self.d_p {
            2.0 * self.a1 * d
        } else if d < self.d_a {
            2.0 * self.a2 * (d - self.d_a)
        } else {
            0.0
        }
    }

    /// Second derivative `a''(d)` of the normal adhesion potential.
    ///
    /// Positive on `[0, d_p)` (stiffening pull) and negative on `[d_p, d_a)` (softening pull).
    #[must_use]
    pub fn stiffness_at(&self, d: f64) -> f64 {
        let d = d.max(0.0);
        if d < self.d_p {
            2.0 * self.a1
        } else if d < self.d_a {
            2.0 * self.a2
        } else {
            0.0
        }
    }
}

/// IPC logarithmic contact barrier `b(d) = -(d - d_hat)^2 * ln(d / d_hat)` on `(0, d_hat)`.
///
/// Returns `0.0` for `d >= d_hat` or `d_hat <= 0.0`, and `f64::INFINITY` for `d <= 0.0`.
#[must_use]
pub fn barrier(d: f64, d_hat: f64) -> f64 {
    if d_hat <= 0.0 || d >= d_hat {
        return 0.0;
    }
    if d <= 0.0 {
        return f64::INFINITY;
    }
    let gap = d - d_hat;
    -(gap * gap) * (d / d_hat).ln()
}

/// First derivative `b'(d)` of the IPC contact barrier.
///
/// Negative inside `(0, d_hat)`, so the physical force `-b'(d)` pushes surfaces apart.
#[must_use]
pub fn barrier_derivative(d: f64, d_hat: f64) -> f64 {
    if d_hat <= 0.0 || d >= d_hat {
        return 0.0;
    }
    if d <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let gap = d - d_hat;
    -2.0 * gap * (d / d_hat).ln() - (gap * gap) / d
}

/// Second derivative `b''(d)` of the IPC contact barrier.
#[must_use]
pub fn barrier_second_derivative(d: f64, d_hat: f64) -> f64 {
    if d_hat <= 0.0 || d >= d_hat {
        return 0.0;
    }
    if d <= 0.0 {
        return f64::INFINITY;
    }
    let gap = d - d_hat;
    -2.0 * (d / d_hat).ln() - 4.0 * gap / d + (gap * gap) / (d * d)
}

/// Combined normal potential `kappa * b(d) + a(d)` where `kappa` scales the contact barrier.
#[must_use]
pub fn combined_potential(d: f64, d_hat: f64, kappa: f64, adhesion: &NormalAdhesion) -> f64 {
    kappa * barrier(d, d_hat) + adhesion.potential(d)
}

/// Physical normal force `-U'(d)` along `+d`: positive pushes apart, negative pulls together.
#[must_use]
pub fn combined_force(d: f64, d_hat: f64, kappa: f64, adhesion: &NormalAdhesion) -> f64 {
    -(kappa * barrier_derivative(d, d_hat) + adhesion.force(d))
}

/// Finds the equilibrium gap `d_eq` in `(0, d_hat)` where repulsion balances adhesion.
///
/// Returns `None` if `d_hat <= 0.0` or `kappa <= 0.0`.
#[must_use]
pub fn equilibrium_gap(d_hat: f64, kappa: f64, adhesion: &NormalAdhesion) -> Option<f64> {
    if d_hat <= 0.0 || kappa <= 0.0 {
        return None;
    }
    // At d -> 0+, combined_force -> +inf. At d = d_hat, barrier force is 0 and adhesion pulls (< 0).
    let mut lo = d_hat * 1e-9;
    let mut hi = d_hat;
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if combined_force(mid, d_hat, kappa, adhesion) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(0.5 * (lo + hi))
}

/// IPC tangential adhesion mollifier `f_0^a(y)` for relative displacement magnitude `y`.
///
/// Rises from `0` to `4 * eps_a / 3` over `(0, 2 * eps_a)` and then flattens so the force drops
/// cleanly back to zero once the sticky shear bond breaks.
#[must_use]
pub fn tangential_adhesion_f0(y: f64, eps_a: f64) -> f64 {
    let y = y.abs();
    if eps_a <= 0.0 || y == 0.0 {
        return 0.0;
    }
    if y >= 2.0 * eps_a {
        return 4.0 * eps_a / 3.0;
    }
    (y * y / eps_a) * (1.0 - y / (3.0 * eps_a))
}

/// First derivative `f_1^a(y)` of the tangential adhesion mollifier.
///
/// Peaks at `1.0` when `y = eps_a` and returns to `0.0` when `y >= 2 * eps_a`.
#[must_use]
pub fn tangential_adhesion_f1(y: f64, eps_a: f64) -> f64 {
    let y = y.abs();
    if eps_a <= 0.0 || y == 0.0 || y >= 2.0 * eps_a {
        return 0.0;
    }
    let z = y / eps_a;
    z * (2.0 - z)
}

/// Second derivative `f_2^a(y)` of the tangential adhesion mollifier.
#[must_use]
pub fn tangential_adhesion_f2(y: f64, eps_a: f64) -> f64 {
    let y = y.abs();
    if eps_a <= 0.0 || y == 0.0 || y >= 2.0 * eps_a {
        return 0.0;
    }
    (2.0 - 2.0 * y / eps_a) / eps_a
}

/// IPC smooth Coulomb friction mollifier `f_0(y)` for relative slip speed `y`.
#[must_use]
pub fn friction_f0(y: f64, eps_v: f64) -> f64 {
    let y = y.abs();
    if eps_v <= 0.0 {
        return y;
    }
    if y >= eps_v {
        y
    } else {
        let z = y / eps_v;
        eps_v / 3.0 + y * z * (1.0 - z / 3.0)
    }
}

/// First derivative `f_1(y)` of the IPC smooth Coulomb friction mollifier.
///
/// Rises smoothly from `0` to `1` over `[0, eps_v]` and stays at `1` for larger slip speeds.
#[must_use]
pub fn friction_f1(y: f64, eps_v: f64) -> f64 {
    let y = y.abs();
    if eps_v <= 0.0 || y >= eps_v {
        return 1.0;
    }
    let z = y / eps_v;
    z * (2.0 - z)
}

/// Second derivative `f_2(y)` of the IPC smooth Coulomb friction mollifier.
#[must_use]
pub fn friction_f2(y: f64, eps_v: f64) -> f64 {
    let y = y.abs();
    if eps_v <= 0.0 || y >= eps_v {
        return 0.0;
    }
    (2.0 - 2.0 * y / eps_v) / eps_v
}

/// C1 quadratic spline that transitions from static `mu_s` to kinetic `mu_k` over `[0, eps]`.
///
/// Matches `ipc::smooth_mu` in the IPC Toolkit.
#[must_use]
pub fn smooth_mu(y: f64, mu_s: f64, mu_k: f64, eps: f64) -> f64 {
    let y = y.abs();
    if eps <= 0.0 || mu_s == mu_k || y >= eps {
        return mu_k;
    }
    let z = y / eps;
    if y < 0.5 * eps {
        2.0 * (mu_k - mu_s) * z * z + mu_s
    } else {
        let rem = z - 1.0;
        -2.0 * (mu_k - mu_s) * rem * rem + mu_k
    }
}

/// Derivative `d mu / d y` of [`smooth_mu`] for `y >= 0`.
#[must_use]
pub fn smooth_mu_derivative(y: f64, mu_s: f64, mu_k: f64, eps: f64) -> f64 {
    let y = y.abs();
    if eps <= 0.0 || mu_s == mu_k || y >= eps {
        return 0.0;
    }
    let z = y / eps;
    if y < 0.5 * eps {
        4.0 * (mu_k - mu_s) * z / eps
    } else {
        -4.0 * (mu_k - mu_s) * (z - 1.0) / eps
    }
}

/// Analytical integral `int mu(y) f_1^a(y) dy` for tangential adhesion with smooth `mu`.
///
/// Matches `ipc::smooth_mu_a0` in the IPC Toolkit and equals `0.0` at `y = 0`.
#[must_use]
pub fn smooth_mu_adhesion_f0(y: f64, mu_s: f64, mu_k: f64, eps_a: f64) -> f64 {
    let y = y.abs();
    if eps_a <= 0.0 || y == 0.0 {
        return 0.0;
    }
    let delta_mu = mu_k - mu_s;
    if mu_s == mu_k || y >= eps_a {
        let shift = (11.0 / 48.0) * eps_a * delta_mu;
        return mu_k * tangential_adhesion_f0(y, eps_a) - shift;
    }
    let z = y / eps_a;
    if y < 0.5 * eps_a {
        y * z * (z * (z * (1.0 - 0.4 * z) * delta_mu - mu_s / 3.0) + mu_s)
    } else {
        y * z
            * (z * (z * (0.4 * z - 2.0) * delta_mu + 3.0 * mu_k - (10.0 / 3.0) * mu_s) - mu_k
                + 2.0 * mu_s)
            + (3.0 / 80.0) * eps_a * delta_mu
    }
}

/// Product `mu(y) * f_1^a(y)` giving the smooth tangential adhesion force factor.
#[must_use]
pub fn smooth_mu_adhesion_f1(y: f64, mu_s: f64, mu_k: f64, eps_a: f64) -> f64 {
    smooth_mu(y, mu_s, mu_k, eps_a) * tangential_adhesion_f1(y, eps_a)
}

/// Analytical integral `int mu(y) f_1(y) dy` for Coulomb friction with smooth `mu`.
///
/// Matches `ipc::smooth_mu_f0` in the IPC Toolkit, shifted so that `smooth_mu_friction_f0(y) =
/// mu_k * y` for `y >= eps_v`.
#[must_use]
pub fn smooth_mu_friction_f0(y: f64, mu_s: f64, mu_k: f64, eps_v: f64) -> f64 {
    let y = y.abs();
    if eps_v <= 0.0 || mu_s == mu_k || y >= eps_v {
        return mu_k * friction_f0(y, eps_v);
    }
    let delta_mu = mu_k - mu_s;
    let z = y / eps_v;
    if y < 0.5 * eps_v {
        y * z * (z * (z * (1.0 - 0.4 * z) * delta_mu - mu_s / 3.0) + mu_s)
            + (9.0 / 16.0) * eps_v * mu_k
            - (11.0 / 48.0) * eps_v * mu_s
    } else {
        y * z
            * (z * (z * (0.4 * z - 2.0) * delta_mu + (3.0 * mu_k - (10.0 / 3.0) * mu_s))
                + (2.0 * mu_s - mu_k))
            + 0.6 * eps_v * mu_k
            - (4.0 / 15.0) * eps_v * mu_s
    }
}

/// Product `mu(y) * f_1(y)` giving the smooth static-to-kinetic friction force factor.
///
/// Note a property documented in the IPC Toolkit: when `mu_k < mu_s`, the peak of `mu(y) * f_1(y)`
/// sits slightly below `mu_s`, so it slightly underestimates static friction inside `[0, eps_v]`.
#[must_use]
pub fn smooth_mu_friction_f1(y: f64, mu_s: f64, mu_k: f64, eps_v: f64) -> f64 {
    smooth_mu(y, mu_s, mu_k, eps_v) * friction_f1(y, eps_v)
}

/// Pull mode for [`StickyStrip`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullMode {
    /// Pull only the left end upward so bonds break one by one like peeling tape.
    Peel,
    /// Pull every node upward together so all bonds reach their peak force at once.
    Uniform,
}

/// Bond state of one node on [`StickyStrip`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BondState {
    /// Inside the stiffening range `0 <= d < d_p` (or resting on the contact barrier).
    Attached,
    /// Inside the softening range `d_p <= d < d_a`, where the bond weakens as it stretches.
    Softening,
    /// Past the activation distance `d >= d_a`, so the adhesion force is zero.
    Broken,
}

/// A 3D flexible sticky strip resting on a flat plate that can be peeled or pulled off.
///
/// Each node sits above the plate at gap `d = y`, feels gravity rotated by `tilt`, the IPC
/// contact barrier, the IPC normal adhesion potential, and stretch/bending springs to neighbors.
/// Buffers are reused between steps so stepping does not allocate.
#[derive(Debug, Clone)]
pub struct StickyStrip {
    positions: Vec<[f64; 3]>,
    velocities: Vec<[f64; 3]>,
    forces: Vec<[f64; 3]>,
    bond_forces: Vec<f64>,
    states: Vec<BondState>,
    rest_length: f64,
    node_mass: f64,
    gravity: f64,
    d_hat: f64,
    barrier_kappa: f64,
    adhesion: NormalAdhesion,
    strip_stiffness: f64,
    bend_stiffness: f64,
    tether_stiffness: f64,
    damping: f64,
    pull_mode: PullMode,
    pull_height: f64,
    tilt_radians: f64,
    handle_force: f64,
    peak_force: f64,
    time: f64,
    eq_gap: f64,
}

impl StickyStrip {
    /// Creates a strip with `nodes` particles lying along the x-axis at equilibrium gap.
    ///
    /// # Errors
    /// Returns [`AdhesionError`] if `nodes < 2` or the adhesion parameters are invalid.
    ///
    /// # Examples
    /// ```
    /// use algorithms::mechanics::adhesion::{NormalAdhesion, PullMode, StickyStrip};
    ///
    /// let adhesion = NormalAdhesion::new(0.12, 0.36, 12.0, 0.5).unwrap();
    /// let mut strip = StickyStrip::new(10, adhesion, PullMode::Peel).unwrap();
    /// strip.set_pull_height(0.5);
    /// for _ in 0..120 {
    ///     strip.step(1.0 / 60.0);
    /// }
    /// assert!(strip.peak_force() > 0.0);
    /// ```
    pub fn new(
        nodes: usize,
        adhesion: NormalAdhesion,
        pull_mode: PullMode,
    ) -> Result<Self, AdhesionError> {
        if nodes < 2 {
            return Err(AdhesionError::InvalidParameter(
                "a sticky strip needs at least 2 nodes",
            ));
        }
        let rest_length = 0.28;
        let d_hat = adhesion.d_p * 0.85;
        let barrier_kappa = 2.0 * adhesion.max_force();
        let eq_gap = equilibrium_gap(d_hat, barrier_kappa, &adhesion).unwrap_or(0.5 * d_hat);
        let half_span = 0.5 * (nodes - 1) as f64 * rest_length;
        let positions: Vec<[f64; 3]> = (0..nodes)
            .map(|i| [i as f64 * rest_length - half_span, eq_gap, 0.0])
            .collect();
        Ok(Self {
            positions,
            velocities: vec![[0.0; 3]; nodes],
            forces: vec![[0.0; 3]; nodes],
            bond_forces: vec![0.0; nodes],
            states: vec![BondState::Attached; nodes],
            rest_length,
            node_mass: 0.12,
            gravity: 9.81,
            d_hat,
            barrier_kappa,
            adhesion,
            strip_stiffness: 180.0,
            bend_stiffness: 18.0,
            tether_stiffness: 90.0,
            damping: 3.6,
            pull_mode,
            pull_height: eq_gap,
            tilt_radians: 0.0,
            handle_force: 0.0,
            peak_force: 0.0,
            time: 0.0,
            eq_gap,
        })
    }

    /// Resets node positions, velocities, peak force, and clock to the resting state.
    pub fn reset(&mut self) {
        let n = self.positions.len();
        let half_span = 0.5 * (n - 1) as f64 * self.rest_length;
        let d_hat = self.adhesion.d_p * 0.85;
        self.d_hat = d_hat;
        self.barrier_kappa = 2.0 * self.adhesion.max_force();
        self.eq_gap =
            equilibrium_gap(self.d_hat, self.barrier_kappa, &self.adhesion).unwrap_or(0.5 * d_hat);
        for i in 0..n {
            self.positions[i] = [i as f64 * self.rest_length - half_span, self.eq_gap, 0.0];
            self.velocities[i] = [0.0; 3];
            self.forces[i] = [0.0; 3];
            self.bond_forces[i] = 0.0;
            self.states[i] = BondState::Attached;
        }
        self.pull_height = self.eq_gap;
        self.handle_force = 0.0;
        self.peak_force = 0.0;
        self.time = 0.0;
    }

    /// Switches between [`PullMode::Peel`] and [`PullMode::Uniform`].
    pub fn set_pull_mode(&mut self, mode: PullMode) {
        self.pull_mode = mode;
    }

    /// Sets the target height of the pulling handle above the plate.
    pub fn set_pull_height(&mut self, height: f64) {
        if height.is_finite() {
            self.pull_height = height.clamp(self.eq_gap * 0.5, 2.2);
        }
    }

    /// Sets the plate tilt angle in radians (`0` is upright floor, `PI` is upside-down ceiling).
    pub fn set_tilt_radians(&mut self, radians: f64) {
        if radians.is_finite() {
            self.tilt_radians = radians.clamp(0.0, std::f64::consts::PI);
        }
    }

    /// Replaces the normal adhesion law and updates the barrier scale to match.
    pub fn set_adhesion(&mut self, adhesion: NormalAdhesion) {
        self.adhesion = adhesion;
        self.d_hat = adhesion.d_p * 0.85;
        self.barrier_kappa = 2.0 * adhesion.max_force();
        self.eq_gap = equilibrium_gap(self.d_hat, self.barrier_kappa, &self.adhesion)
            .unwrap_or(0.5 * self.d_hat);
    }

    /// Advances the strip by `dt` seconds using clamped symplectic substeps.
    pub fn step(&mut self, dt: f64) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.05);
        let substeps = 12;
        let h = dt / substeps as f64;
        for _ in 0..substeps {
            self.substep(h);
        }
        self.time += dt;
    }

    fn substep(&mut self, h: f64) {
        let n = self.positions.len();
        let (sin_t, cos_t) = self.tilt_radians.sin_cos();
        let gx = self.gravity * sin_t;
        let gy = -self.gravity * cos_t;
        let mut pull_total = 0.0;

        self.forces
            .fill([self.node_mass * gx, self.node_mass * gy, 0.0]);

        // Neighbor stretch springs keep the tape length nearly constant.
        for i in 0..(n - 1) {
            let dx = self.positions[i + 1][0] - self.positions[i][0];
            let dy = self.positions[i + 1][1] - self.positions[i][1];
            let len = dx.hypot(dy);
            if len > 1e-9 {
                let stretch = len - self.rest_length;
                let mag = self.strip_stiffness * stretch;
                let fx = mag * (dx / len);
                let fy = mag * (dy / len);
                self.forces[i][0] += fx;
                self.forces[i][1] += fy;
                self.forces[i + 1][0] -= fx;
                self.forces[i + 1][1] -= fy;
            }
        }

        // Gentle bending resistance makes the peeling front curve instead of forming a sharp kink.
        for i in 1..(n - 1) {
            let mid_x = 0.5 * (self.positions[i - 1][0] + self.positions[i + 1][0]);
            let mid_y = 0.5 * (self.positions[i - 1][1] + self.positions[i + 1][1]);
            let fx = self.bend_stiffness * (mid_x - self.positions[i][0]);
            let fy = self.bend_stiffness * (mid_y - self.positions[i][1]);
            self.forces[i][0] += fx;
            self.forces[i][1] += fy;
            self.forces[i - 1][0] -= 0.5 * fx;
            self.forces[i - 1][1] -= 0.5 * fy;
            self.forces[i + 1][0] -= 0.5 * fx;
            self.forces[i + 1][1] -= 0.5 * fy;
        }

        // Normal contact barrier, normal adhesion, tangential grip, and pull tether per node.
        let max_barrier = 80.0 * self.adhesion.max_force().max(1.0);
        for i in 0..n {
            let gap = self.positions[i][1];
            let safe_gap = gap.max(self.d_hat * 0.08);
            let push = (-self.barrier_kappa * barrier_derivative(safe_gap, self.d_hat))
                .clamp(0.0, max_barrier);
            let pull_adh = self.adhesion.force(safe_gap);
            self.forces[i][1] += push - pull_adh;
            self.bond_forces[i] = pull_adh;
            self.states[i] = if gap >= self.adhesion.d_a {
                BondState::Broken
            } else if gap >= self.adhesion.d_p {
                BondState::Softening
            } else {
                BondState::Attached
            };

            // Tangential adhesion damps sideways sliding while a bond is still attached.
            if self.states[i] != BondState::Broken {
                self.forces[i][0] -= 10.0 * self.velocities[i][0];
            }

            // Pull tether connects the handle to node 0 (peel) or to every node (uniform pull).
            let pulled = matches!(self.pull_mode, PullMode::Uniform) || i == 0;
            if pulled {
                let fy = self.tether_stiffness * (self.pull_height - self.positions[i][1]);
                self.forces[i][1] += fy;
                pull_total += fy;
            }

            // Linear viscous damping stabilizes both stiff springs and softening snaps.
            self.forces[i][0] -= self.damping * self.velocities[i][0];
            self.forces[i][1] -= self.damping * self.velocities[i][1];
        }

        // Keep the right end loosely anchored horizontally so the strip stays centered on screen.
        let half_span = 0.5 * (n - 1) as f64 * self.rest_length;
        self.forces[n - 1][0] += 8.0 * (half_span - self.positions[n - 1][0]);

        let inv_mass = 1.0 / self.node_mass;
        let max_speed = 8.0;
        let min_y = self.d_hat * 0.08;
        for i in 0..n {
            let mut vx = self.velocities[i][0] + h * self.forces[i][0] * inv_mass;
            let mut vy = self.velocities[i][1] + h * self.forces[i][1] * inv_mass;
            let speed = vx.hypot(vy);
            if speed > max_speed {
                let scale = max_speed / speed;
                vx *= scale;
                vy *= scale;
            }
            let mut px = self.positions[i][0] + h * vx;
            let mut py = self.positions[i][1] + h * vy;
            if !px.is_finite() || !py.is_finite() {
                px = i as f64 * self.rest_length - half_span;
                py = self.eq_gap;
                vx = 0.0;
                vy = 0.0;
            }
            if py < min_y {
                py = min_y;
                if vy < 0.0 {
                    vy = 0.0;
                }
            }
            if py > 3.5 {
                py = 3.5;
                if vy > 0.0 {
                    vy = 0.0;
                }
            }
            self.velocities[i] = [vx, vy, 0.0];
            self.positions[i] = [px, py, 0.0];
        }

        self.handle_force = pull_total.max(0.0);
        if self.handle_force > self.peak_force {
            self.peak_force = self.handle_force;
        }
    }

    /// Number of nodes along the strip.
    #[must_use]
    pub fn len(&self) -> usize {
        self.positions.len()
    }

    /// Returns `true` if the strip has no nodes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// Current 3D node positions.
    #[must_use]
    pub fn positions(&self) -> &[[f64; 3]] {
        &self.positions
    }

    /// Current normal adhesion force magnitude on each node.
    #[must_use]
    pub fn bond_forces(&self) -> &[f64] {
        &self.bond_forces
    }

    /// Current bond state of each node.
    #[must_use]
    pub fn bond_states(&self) -> &[BondState] {
        &self.states
    }

    /// Count of nodes whose bonds are still attached or softening (`d < d_a`).
    #[must_use]
    pub fn active_bonds(&self) -> usize {
        self.states
            .iter()
            .filter(|s| **s != BondState::Broken)
            .count()
    }

    /// Current upward force applied by the pulling handle.
    #[must_use]
    pub fn handle_force(&self) -> f64 {
        self.handle_force
    }

    /// Peak upward force seen since the last [`reset`](Self::reset).
    #[must_use]
    pub fn peak_force(&self) -> f64 {
        self.peak_force
    }

    /// Active normal adhesion parameters.
    #[must_use]
    pub fn adhesion(&self) -> &NormalAdhesion {
        &self.adhesion
    }

    /// Current equilibrium gap where barrier repulsion cancels adhesion pull.
    #[must_use]
    pub fn equilibrium_gap(&self) -> f64 {
        self.eq_gap
    }

    /// Current target height of the pulling handle.
    #[must_use]
    pub fn pull_height(&self) -> f64 {
        self.pull_height
    }

    /// Current plate tilt angle in radians.
    #[must_use]
    pub fn tilt_radians(&self) -> f64 {
        self.tilt_radians
    }

    /// Current pull mode.
    #[must_use]
    pub fn pull_mode(&self) -> PullMode {
        self.pull_mode
    }

    /// Total simulated time in seconds.
    #[must_use]
    pub fn time(&self) -> f64 {
        self.time
    }

    /// Sum of the maximum possible adhesion force if every node peaks at once (`n * Y * eps_c`).
    #[must_use]
    pub fn max_simultaneous_force(&self) -> f64 {
        self.positions.len() as f64 * self.adhesion.max_force()
    }
}
