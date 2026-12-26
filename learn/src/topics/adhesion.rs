//! Bindings of `algorithms::mechanics::adhesion` for the adhesion page.

use algorithms::mechanics::adhesion::{
    BondState, NormalAdhesion, PullMode, StickyStrip, barrier, barrier_derivative, combined_force,
    combined_potential, equilibrium_gap, friction_f0, friction_f1, smooth_mu,
    smooth_mu_adhesion_f0, smooth_mu_adhesion_f1, smooth_mu_friction_f0, smooth_mu_friction_f1,
    tangential_adhesion_f0, tangential_adhesion_f1,
};
use algorithms::mechanics::sticky_block::{Grip, StickyBlock};
use wasm_bindgen::prelude::*;

fn parse_mode(mode: &str) -> Result<PullMode, String> {
    match mode {
        "peel" => Ok(PullMode::Peel),
        "uniform" => Ok(PullMode::Uniform),
        _ => Err(format!("unknown pull mode {mode}")),
    }
}

/// Interactive 3D sticky strip resting on a tiltable plate.
#[wasm_bindgen]
pub struct AdhesionStrip {
    strip: StickyStrip,
    positions_flat: Vec<f32>,
    bonds_flat: Vec<f32>,
    states_flat: Vec<u8>,
}

#[wasm_bindgen]
impl AdhesionStrip {
    /// Creates a strip of `nodes` particles with IPC normal adhesion parameters.
    #[wasm_bindgen(constructor)]
    pub fn new(
        nodes: usize,
        d_p: f64,
        d_a: f64,
        stiffness: f64,
        critical_strain: f64,
        mode: &str,
    ) -> Result<Self, String> {
        if !(2..=64).contains(&nodes) {
            return Err(format!("nodes must be between 2 and 64, got {nodes}"));
        }
        let adhesion =
            NormalAdhesion::new(d_p, d_a, stiffness, critical_strain).map_err(|e| e.to_string())?;
        let strip =
            StickyStrip::new(nodes, adhesion, parse_mode(mode)?).map_err(|e| e.to_string())?;
        let mut this = Self {
            strip,
            positions_flat: vec![0.0; 3 * nodes],
            bonds_flat: vec![0.0; nodes],
            states_flat: vec![0; nodes],
        };
        this.sync_buffers();
        Ok(this)
    }

    fn sync_buffers(&mut self) {
        for (i, p) in self.strip.positions().iter().enumerate() {
            self.positions_flat[3 * i] = p[0] as f32;
            self.positions_flat[3 * i + 1] = p[1] as f32;
            self.positions_flat[3 * i + 2] = p[2] as f32;
        }
        for (i, f) in self.strip.bond_forces().iter().enumerate() {
            self.bonds_flat[i] = *f as f32;
        }
        for (i, s) in self.strip.bond_states().iter().enumerate() {
            self.states_flat[i] = match s {
                BondState::Attached => 0,
                BondState::Softening => 1,
                BondState::Broken => 2,
            };
        }
    }

    /// Resets the strip back to its resting gap and clears the peak force.
    pub fn reset(&mut self) {
        self.strip.reset();
        self.sync_buffers();
    }

    /// Switches between `"peel"` and `"uniform"`.
    #[wasm_bindgen(js_name = setMode)]
    pub fn set_mode(&mut self, mode: &str) -> Result<(), String> {
        self.strip.set_pull_mode(parse_mode(mode)?);
        Ok(())
    }

    /// Sets the target height of the pull handle above the plate.
    #[wasm_bindgen(js_name = setPullHeight)]
    pub fn set_pull_height(&mut self, height: f64) {
        self.strip.set_pull_height(height);
    }

    /// Sets the plate tilt angle in degrees (0 = floor, 180 = upside-down ceiling).
    #[wasm_bindgen(js_name = setTiltDegrees)]
    pub fn set_tilt_degrees(&mut self, degrees: f64) {
        self.strip.set_tilt_radians(degrees.to_radians());
    }

    /// Updates the normal adhesion parameters without resetting the node positions.
    #[wasm_bindgen(js_name = setAdhesion)]
    pub fn set_adhesion(
        &mut self,
        d_p: f64,
        d_a: f64,
        stiffness: f64,
        critical_strain: f64,
    ) -> Result<(), String> {
        let adhesion =
            NormalAdhesion::new(d_p, d_a, stiffness, critical_strain).map_err(|e| e.to_string())?;
        self.strip.set_adhesion(adhesion);
        Ok(())
    }

    /// Advances the simulation by `dt` seconds and refreshes the flat output buffers.
    pub fn step(&mut self, dt: f64) {
        self.strip.step(dt);
        self.sync_buffers();
    }

    /// Flat `[x, y, z, ...]` node positions in plate coordinates.
    pub fn positions(&self) -> Vec<f32> {
        self.positions_flat.clone()
    }

    /// Normal adhesion force magnitude on each node.
    #[wasm_bindgen(js_name = bondForces)]
    pub fn bond_forces(&self) -> Vec<f32> {
        self.bonds_flat.clone()
    }

    /// Bond state per node: `0` attached, `1` softening, `2` broken.
    #[wasm_bindgen(js_name = bondStates)]
    pub fn bond_states(&self) -> Vec<u8> {
        self.states_flat.clone()
    }

    #[wasm_bindgen(getter, js_name = activeBonds)]
    pub fn active_bonds(&self) -> usize {
        self.strip.active_bonds()
    }

    #[wasm_bindgen(getter, js_name = nodeCount)]
    pub fn node_count(&self) -> usize {
        self.strip.len()
    }

    #[wasm_bindgen(getter, js_name = handleForce)]
    pub fn handle_force(&self) -> f64 {
        self.strip.handle_force()
    }

    #[wasm_bindgen(getter, js_name = peakForce)]
    pub fn peak_force(&self) -> f64 {
        self.strip.peak_force()
    }

    #[wasm_bindgen(getter, js_name = maxSimultaneousForce)]
    pub fn max_simultaneous_force(&self) -> f64 {
        self.strip.max_simultaneous_force()
    }

    #[wasm_bindgen(getter, js_name = maxNodeForce)]
    pub fn max_node_force(&self) -> f64 {
        self.strip.adhesion().max_force()
    }

    #[wasm_bindgen(getter, js_name = equilibriumGap)]
    pub fn equilibrium_gap(&self) -> f64 {
        self.strip.equilibrium_gap()
    }

    #[wasm_bindgen(getter)]
    pub fn d_p(&self) -> f64 {
        self.strip.adhesion().d_p
    }

    #[wasm_bindgen(getter)]
    pub fn d_a(&self) -> f64 {
        self.strip.adhesion().d_a
    }

    #[wasm_bindgen(getter)]
    pub fn time(&self) -> f64 {
        self.strip.time()
    }
}

/// Points of the soft block along x, y and z.
const BLOCK: [usize; 3] = [9, 5, 9];

fn block_glue(strongest: f64) -> Result<NormalAdhesion, String> {
    NormalAdhesion::new(0.001, 0.003, strongest, 1.0).map_err(|e| e.to_string())
}

/// A soft block that sticks to a plate, with a gripper on top.
#[wasm_bindgen]
pub struct SoftBlock {
    block: StickyBlock,
    glue: NormalAdhesion,
}

#[wasm_bindgen]
impl SoftBlock {
    /// The stiffness is that of one spring in N/m, and the glue holds `strongest` newtons per cell.
    #[wasm_bindgen(constructor)]
    pub fn new(stiffness: f64, strongest: f64) -> Result<Self, String> {
        let glue = block_glue(strongest)?;
        let block =
            StickyBlock::new(BLOCK, 0.012, 1000.0, stiffness, glue).map_err(|e| e.to_string())?;
        Ok(Self { block, glue })
    }

    /// Points along x, y and z.
    pub fn counts(&self) -> Vec<usize> {
        self.block.counts().to_vec()
    }

    pub fn reset(&mut self) {
        self.block.reset();
    }

    #[wasm_bindgen(js_name = clearPeak)]
    pub fn clear_peak(&mut self) {
        self.block.clear_peak();
    }

    #[wasm_bindgen(js_name = setStiffness)]
    pub fn set_stiffness(&mut self, stiffness: f64) -> Result<(), String> {
        self.block
            .set_stiffness(stiffness)
            .map_err(|e| e.to_string())
    }

    #[wasm_bindgen(js_name = setGlue)]
    pub fn set_glue(&mut self, strongest: f64) -> Result<(), String> {
        self.glue = block_glue(strongest)?;
        self.block.set_glue(self.glue);
        Ok(())
    }

    /// Sends the gripper to a place. The tilt is in radians.
    #[wasm_bindgen(js_name = setGrip)]
    pub fn set_grip(&mut self, aside: f64, height: f64, tilt: f64) {
        self.block.set_grip(Grip {
            offset: [aside, height, 0.0],
            tilt,
        });
    }

    pub fn step(&mut self, time: f64) {
        self.block.step(time);
    }

    /// Flat `[x, y, z, ...]`, layer by layer from the bottom.
    pub fn points(&self) -> Vec<f32> {
        let points = self.block.points().iter().flatten();
        points.map(|&x| x as f32).collect()
    }

    /// `[x, z, pull, state]` for each point of the underside. The pull is a part of the strongest
    /// one, and the state is 0 while the thread holds, 1 when it gets weaker and 2 if it is broken.
    pub fn bonds(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(4 * self.block.bonds().len());
        for (bond, p) in self.block.bonds().iter().zip(self.block.points()) {
            let pull = bond.pull / (bond.share * self.glue.max_force());
            let (at, state) = match bond.anchor {
                None => ([p[0], p[2]], 2.0),
                Some(at) => {
                    let length = (p[0] - at[0]).hypot(p[1]).hypot(p[2] - at[1]);
                    (at, if length > self.glue.d_p { 1.0 } else { 0.0 })
                }
            };
            out.extend([at[0] as f32, at[1] as f32, pull as f32, state]);
        }
        out
    }

    #[wasm_bindgen(getter)]
    pub fn holding(&self) -> usize {
        self.block.holding()
    }

    #[wasm_bindgen(getter)]
    pub fn force(&self) -> f64 {
        self.block.force()
    }

    #[wasm_bindgen(getter)]
    pub fn peak(&self) -> f64 {
        self.block.peak()
    }

    /// Force if every thread pulled as hard as it can at the same moment.
    #[wasm_bindgen(getter)]
    pub fn strongest(&self) -> f64 {
        self.block.strongest()
    }
}

/// Samples the IPC normal barrier, adhesion potential, and physical force across `(0, d_max]`.
///
/// Returns flat groups of 7 floats per sample:
/// `[d, barrier_u, adhesion_u, total_u, barrier_force, adhesion_force, total_force]`.
#[wasm_bindgen(js_name = adhesionNormalCurve)]
pub fn adhesion_normal_curve(
    d_hat: f64,
    kappa: f64,
    d_p: f64,
    d_a: f64,
    stiffness: f64,
    critical_strain: f64,
    samples: usize,
) -> Result<Vec<f64>, String> {
    if !(8..=512).contains(&samples) {
        return Err(format!("samples must be between 8 and 512, got {samples}"));
    }
    if !d_hat.is_finite() || d_hat <= 0.0 || !kappa.is_finite() || kappa <= 0.0 {
        return Err("d_hat and kappa must be finite and positive".into());
    }
    let adhesion =
        NormalAdhesion::new(d_p, d_a, stiffness, critical_strain).map_err(|e| e.to_string())?;
    let d_max = d_a * 1.15;
    let d_min = d_hat * 0.18;
    let mut out = Vec::with_capacity(samples * 7);
    for i in 0..samples {
        let t = i as f64 / (samples - 1) as f64;
        let d = d_min + t * (d_max - d_min);
        let b_u = kappa * barrier(d, d_hat);
        let a_u = adhesion.potential(d);
        let tot_u = combined_potential(d, d_hat, kappa, &adhesion);
        let b_f = -kappa * barrier_derivative(d, d_hat);
        let a_f = -adhesion.force(d);
        let tot_f = combined_force(d, d_hat, kappa, &adhesion);
        out.extend([d, b_u, a_u, tot_u, b_f, a_f, tot_f]);
    }
    Ok(out)
}

/// Evaluates the normal barrier + adhesion state at one gap `d`:
/// `[d_eq, a1, a2, max_force, barrier_u, adhesion_u, total_u, barrier_force, adhesion_force, total_force, stiffness_at_d]`.
#[wasm_bindgen(js_name = adhesionNormalPoint)]
pub fn adhesion_normal_point(
    d: f64,
    d_hat: f64,
    kappa: f64,
    d_p: f64,
    d_a: f64,
    stiffness: f64,
    critical_strain: f64,
) -> Result<Vec<f64>, String> {
    let adhesion =
        NormalAdhesion::new(d_p, d_a, stiffness, critical_strain).map_err(|e| e.to_string())?;
    let d_eq = equilibrium_gap(d_hat, kappa, &adhesion).unwrap_or(0.5 * d_hat);
    let safe_d = d.max(d_hat * 0.05);
    Ok(vec![
        d_eq,
        adhesion.a1,
        adhesion.a2,
        adhesion.max_force(),
        kappa * barrier(safe_d, d_hat),
        adhesion.potential(safe_d),
        combined_potential(safe_d, d_hat, kappa, &adhesion),
        -kappa * barrier_derivative(safe_d, d_hat),
        -adhesion.force(safe_d),
        combined_force(safe_d, d_hat, kappa, &adhesion),
        adhesion.stiffness_at(safe_d),
    ])
}

/// Samples tangential adhesion and Coulomb friction mollifiers across `[0, y_max]`.
///
/// Returns flat groups of 6 floats per sample:
/// `[y, mu, friction_f1, adhesion_f1, smooth_mu_friction_f1, smooth_mu_adhesion_f1]`.
#[wasm_bindgen(js_name = adhesionTangentialCurve)]
pub fn adhesion_tangential_curve(
    mu_s: f64,
    mu_k: f64,
    eps: f64,
    samples: usize,
) -> Result<Vec<f64>, String> {
    if !(8..=512).contains(&samples) {
        return Err(format!("samples must be between 8 and 512, got {samples}"));
    }
    if !eps.is_finite() || eps <= 0.0 {
        return Err("eps must be finite and positive".into());
    }
    if !mu_s.is_finite() || !mu_k.is_finite() || mu_s < 0.0 || mu_k < 0.0 {
        return Err("friction coefficients must be finite and non-negative".into());
    }
    let y_max = 2.6 * eps;
    let mut out = Vec::with_capacity(samples * 6);
    for i in 0..samples {
        let y = y_max * i as f64 / (samples - 1) as f64;
        out.extend([
            y,
            smooth_mu(y, mu_s, mu_k, eps),
            friction_f1(y, eps),
            tangential_adhesion_f1(y, eps),
            smooth_mu_friction_f1(y, mu_s, mu_k, eps),
            smooth_mu_adhesion_f1(y, mu_s, mu_k, eps),
        ]);
    }
    Ok(out)
}

/// Evaluates tangential adhesion and friction values at one slip `y`:
/// `[mu, f0, f1, f0_a, f1_a, smooth_mu_f0, smooth_mu_f1, smooth_mu_a0, smooth_mu_a1]`.
#[wasm_bindgen(js_name = adhesionTangentialPoint)]
pub fn adhesion_tangential_point(
    y: f64,
    mu_s: f64,
    mu_k: f64,
    eps: f64,
) -> Result<Vec<f64>, String> {
    if !eps.is_finite() || eps <= 0.0 {
        return Err("eps must be finite and positive".into());
    }
    Ok(vec![
        smooth_mu(y, mu_s, mu_k, eps),
        friction_f0(y, eps),
        friction_f1(y, eps),
        tangential_adhesion_f0(y, eps),
        tangential_adhesion_f1(y, eps),
        smooth_mu_friction_f0(y, mu_s, mu_k, eps),
        smooth_mu_friction_f1(y, mu_s, mu_k, eps),
        smooth_mu_adhesion_f0(y, mu_s, mu_k, eps),
        smooth_mu_adhesion_f1(y, mu_s, mu_k, eps),
    ])
}
