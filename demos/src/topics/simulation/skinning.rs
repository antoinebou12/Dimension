//! An arm with two bones: skin from a formula, and flesh with mass.

use super::check;
use algorithms::simulation::flesh::Flesh;
use algorithms::simulation::skinning::{Movement, dual_quaternion, linear};
use wasm_bindgen::prelude::*;

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

/// The movement of a forearm: first it twists around itself, then the elbow bends.
pub(super) fn forearm(elbow: f64, twist: f64) -> Movement {
    let twisted = Movement::around([0.0; 3], X, twist);
    twisted.then(Movement::around([0.0; 3], Z, elbow))
}

/// Where a point goes that listens to the forearm with a share, and to the upper arm with the rest.
///
/// Returns four places: where the upper arm sends it, where the forearm sends it, and the answers of
/// linear blending and of dual quaternions.
#[wasm_bindgen(js_name = blendPoint)]
pub fn blend_point(point: &[f64], elbow: f64, twist: f64, share: f64) -> Result<Vec<f64>, String> {
    let point: [f64; 3] = point.try_into().map_err(|_| "a point has three numbers")?;
    let share = check("the share", share, 0.0..=1.0)?;
    let bones = [Movement::NONE, forearm(elbow, twist)];
    let shares = [1.0 - share, share];
    Ok([
        point,
        bones[1].apply(point),
        linear(point, &bones, &shares),
        dual_quaternion(point, &bones, &shares),
    ]
    .concat())
}

/// An arm. See `algorithms::simulation::skinning` and `algorithms::simulation::flesh`.
#[wasm_bindgen]
pub struct ArmLab {
    flesh: Flesh,
    bones: [Movement; 2],
    volume: f64,
}

#[wasm_bindgen]
impl ArmLab {
    /// A straight arm with a length, a radius and the radius of its bones, and the stiffness of the
    /// flesh.
    #[wasm_bindgen(constructor)]
    pub fn new(
        long: f64,
        radius: f64,
        bone: f64,
        along: usize,
        around: usize,
        layers: usize,
        stiffness: f64,
    ) -> Result<ArmLab, String> {
        check("the pieces along the arm", along as f64, 4.0..=60.0)?;
        check("the points around it", around as f64, 5.0..=40.0)?;
        check("the number of layers", layers as f64, 1.0..=6.0)?;
        check("the stiffness", stiffness, 1.0..=1e9)?;
        check("the length", long, 1e-3..=10.0)?;
        check("the radius of the bone", bone, 1e-4..=0.9 * radius)?;
        let flesh = Flesh::arm([long, radius, bone], [along, around, layers], stiffness);
        Ok(Self {
            volume: flesh.volume(),
            bones: [Movement::NONE; 2],
            flesh,
        })
    }

    /// Bends the elbow, twists the forearm, and lifts the whole arm.
    #[wasm_bindgen(js_name = setPose)]
    pub fn set_pose(&mut self, elbow: f64, twist: f64, lift: f64) {
        let shift = Movement {
            shift: [0.0, lift, 0.0],
            ..Movement::NONE
        };
        self.bones = [shift, forearm(elbow, twist).then(shift)];
    }

    /// Acceleration downwards, small steps in one step, and whether the skin feels itself.
    #[wasm_bindgen(js_name = setWorld)]
    pub fn set_world(&mut self, gravity: f64, substeps: usize, gap: f64) {
        self.flesh.gravity = [0.0, -gravity, 0.0];
        self.flesh.substeps = substeps.clamp(1, 200);
        self.flesh.gap = gap.max(0.0);
    }

    /// The distance that the parts of the skin keep at first.
    #[wasm_bindgen(getter)]
    pub fn gap(&self) -> f64 {
        self.flesh.gap
    }

    /// Lets the flesh follow the bones.
    pub fn step(&mut self, time: f64) {
        self.flesh.step(time.clamp(1e-6, 0.1), self.bones);
    }

    /// The triangles of the skin.
    pub fn skin(&self) -> Vec<u32> {
        let all = self.flesh.skin.iter().flatten();
        all.map(|i| *i as u32).collect()
    }

    /// The share of the forearm for each point.
    pub fn shares(&self) -> Vec<f64> {
        self.flesh.shares.iter().map(|each| each[1]).collect()
    }

    fn skinned(&self, way: &str) -> Result<Vec<[f64; 3]>, String> {
        let each = self.flesh.start.iter().zip(&self.flesh.shares);
        Ok(match way {
            "flesh" => self.flesh.points.clone(),
            "linear" => each.map(|(p, s)| linear(*p, &self.bones, s)).collect(),
            "dual" => each
                .map(|(p, s)| dual_quaternion(*p, &self.bones, s))
                .collect(),
            _ => return Err(format!("there is no skin called {way}")),
        })
    }

    /// All points, three numbers for each: with "linear", "dual" or "flesh".
    pub fn positions(&self, way: &str) -> Result<Vec<f32>, String> {
        let points = self.skinned(way)?;
        Ok(points.iter().flatten().map(|x| *x as f32).collect())
    }

    /// The volume, as a part of the one of the straight arm.
    pub fn volume(&self, way: &str) -> Result<f64, String> {
        Ok(self.flesh.volume_at(&self.skinned(way)?) / self.volume)
    }
}
