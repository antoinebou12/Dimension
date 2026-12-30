//! One arm whose skin moves in eight ways, and a longer arm with five bones.

use super::check;
use super::check_index;
use super::skinning::forearm;
use algorithms::simulation::skinning::arm::{Arm, Way};
use algorithms::simulation::skinning::centers::similarity;
use algorithms::simulation::skinning::mush::{DirectMush, Mush};
use algorithms::simulation::skinning::rig::{Rig, RigWay};
use algorithms::simulation::skinning::twist::take_apart;
use algorithms::simulation::skinning::{DualQuaternion, Movement, linear};
use wasm_bindgen::prelude::*;

/// Half of the length of an arm in meters.
const HALF: f64 = 0.28;

fn flat(points: &[[f64; 3]]) -> Vec<f32> {
    points.iter().flatten().map(|x| *x as f32).collect()
}

fn corners(triangles: &[[usize; 3]]) -> Vec<u32> {
    triangles.iter().flatten().map(|i| *i as u32).collect()
}

fn pose(elbow: f64, twist: f64) -> Result<[Movement; 2], String> {
    let elbow = check("the angle of the elbow", elbow, -3.2..=3.2)?;
    let twist = check("the twist", twist, -3.2..=3.2)?;
    Ok([Movement::NONE, forearm(elbow, twist)])
}

/// Radius of an arm at a place along it, both in meters. The elbow is at 0.
fn outline(x: f64) -> f64 {
    let bump = |middle: f64, wide: f64| (-((x - middle) / wide).powi(2)).exp();
    let arm = 0.040 + 0.010 * bump(-0.13, 0.08) + 0.007 * bump(0.07, 0.05);
    // The wrist is thinner, and both ends are round.
    let wrist = 0.0065 * (1.0 + (30.0 * (x - 0.17)).tanh());
    let end = (1.0 - ((x.abs() - 0.255) / 0.025).clamp(0.0, 1.0).powi(2)).sqrt();
    (arm - wrist) * end.max(0.1)
}

/// The same arm with ribs that go around it like a screw.
fn ribbed(x: f64, angle: f64) -> f64 {
    let rib = (0.5 + 0.5 * (110.0 * x + angle).cos()).powi(3);
    outline(x) * (1.0 + 0.16 * rib)
}

/// The mean of the movements of the upper arm and the forearm as a dual quaternion, before it is
/// divided by its length: eight numbers, its length, and the angle in radians by which it turns.
#[wasm_bindgen(js_name = dualMean)]
pub fn dual_mean(elbow: f64, twist: f64, share: f64) -> Result<Vec<f64>, String> {
    let share = check("the share", share, 0.0..=1.0)?;
    let mean = DualQuaternion::mean(&pose(elbow, twist)?, &[1.0 - share, share]);
    let angle = 2.0 * mean.movement().turn[0].clamp(-1.0, 1.0).acos();
    let mut out = [mean.turn, mean.dual].concat();
    out.extend([mean.length(), angle]);
    Ok(out)
}

/// The turn of the forearm as a quaternion, and its two parts: the angle of the twist and the angle
/// of the bend, in radians.
#[wasm_bindgen(js_name = turnParts)]
pub fn turn_parts(elbow: f64, twist: f64) -> Result<Vec<f64>, String> {
    let turn = pose(elbow, twist)?[1].turn;
    let (angle, bend) = take_apart(turn, [1.0, 0.0, 0.0]);
    let bend = 2.0 * bend[0].clamp(-1.0, 1.0).acos();
    Ok([turn.as_slice(), &[angle, bend]].concat())
}

/// See `algorithms::simulation::skinning::arm`. A way is its place in `Way::ALL`.
#[wasm_bindgen]
pub struct SkinLab {
    arm: Arm,
    bones: [Movement; 2],
    points: Vec<[f64; 3]>,
}

#[wasm_bindgen]
impl SkinLab {
    /// An arm with a wrist, or a plain round one with a radius in meters.
    #[wasm_bindgen(constructor)]
    pub fn new(radius: Option<f64>) -> Result<SkinLab, String> {
        let arm = match radius {
            Some(radius) => {
                let radius = check("the radius", radius, 1e-3..=0.2)?;
                Arm::new(|_, _| radius, HALF, 49, 24)
            }
            None => Arm::new(|x, _| outline(x), HALF, 49, 20),
        };
        Ok(Self {
            points: arm.points.clone(),
            bones: [Movement::NONE; 2],
            arm,
        })
    }

    /// Twists the forearm and bends the elbow, both in radians.
    #[wasm_bindgen(js_name = setPose)]
    pub fn set_pose(&mut self, elbow: f64, twist: f64) -> Result<(), String> {
        self.bones = pose(elbow, twist)?;
        Ok(())
    }

    /// Moves the skin in one of the ways, and answers with its points, three numbers each. `local`
    /// and `volume` talk about this skin.
    pub fn show(&mut self, way: usize) -> Result<Vec<f32>, String> {
        let way = Way::ALL[check_index("way", way, Way::ALL.len())?];
        self.points = self.arm.posed(way, self.bones);
        Ok(flat(&self.points))
    }

    /// All points as a single bone sends them: 0 is the upper arm, and 1 the forearm.
    pub fn sent(&self, bone: usize) -> Result<Vec<f32>, String> {
        let bone = self.bones[check_index("bone", bone, 2)?];
        let points: Vec<_> = self.arm.points.iter().map(|p| bone.apply(*p)).collect();
        Ok(flat(&points))
    }

    /// The triangles of the skin.
    pub fn triangles(&self) -> Vec<u32> {
        corners(&self.arm.triangles)
    }

    /// The share of the forearm for each point.
    pub fn shares(&self) -> Vec<f32> {
        self.arm.shares.iter().map(|own| own[1] as f32).collect()
    }

    /// How much of the volume below each point is left.
    pub fn local(&self) -> Vec<f32> {
        let all = self.arm.local(&self.points).into_iter();
        all.map(|x| x as f32).collect()
    }

    /// How much of the volume around the elbow is left, up to `reach` meters to both sides.
    pub fn volume(&self, reach: f64) -> Result<f64, String> {
        let reach = check("the reach", reach, 0.02..=HALF)?;
        Ok(self.arm.volume(&self.points, reach))
    }

    /// Where the center of rotation of each point is now, three numbers each.
    pub fn centers(&self) -> Vec<f32> {
        let all = self.arm.centers.iter().zip(&self.arm.shares);
        let now: Vec<_> = all.map(|(c, own)| linear(*c, &self.bones, own)).collect();
        flat(&now)
    }

    /// How much each point counts for the center of one of them, from 0 to 1.
    pub fn similar(&self, point: usize) -> Result<Vec<f32>, String> {
        let all = &self.arm.shares;
        let own = &all[check_index("point", point, all.len())?];
        let most = similarity(own, own, 0.1).max(1e-12);
        let part = |other: &Vec<f64>| (similarity(own, other, 0.1) / most).min(1.0) as f32;
        Ok(all.iter().map(part).collect())
    }
}

/// Delta mush on an arm with ribs, step by step.
#[wasm_bindgen]
pub struct MushLab {
    arm: Arm,
    shares: Vec<Vec<f64>>,
    mush: Mush,
    direct: DirectMush,
    bones: [Movement; 2],
}

#[wasm_bindgen]
impl MushLab {
    /// An arm whose skin is smoothed in this many rounds. With `rough` shares, each point listens to
    /// one bone only.
    #[wasm_bindgen(constructor)]
    pub fn new(rounds: usize, rough: bool) -> Result<MushLab, String> {
        check("the number of rounds", rounds as f64, 0.0..=200.0)?;
        let arm = Arm::new(ribbed, HALF, 97, 28);
        let one = |point: &[f64; 3]| {
            if point[0] < 0.0 {
                vec![1.0, 0.0]
            } else {
                vec![0.0, 1.0]
            }
        };
        let shares = if rough {
            arm.points.iter().map(one).collect()
        } else {
            arm.shares.clone()
        };
        Ok(Self {
            mush: Mush::new(&arm.points, &arm.triangles, rounds, 0.8),
            direct: DirectMush::new(&arm.points, &arm.triangles, &shares, rounds, 0.8),
            bones: [Movement::NONE; 2],
            shares,
            arm,
        })
    }

    /// Twists the forearm and bends the elbow, both in radians.
    #[wasm_bindgen(js_name = setPose)]
    pub fn set_pose(&mut self, elbow: f64, twist: f64) -> Result<(), String> {
        self.bones = pose(elbow, twist)?;
        Ok(())
    }

    fn blended(&self) -> Vec<[f64; 3]> {
        let each = self.arm.points.iter().zip(&self.shares);
        each.map(|(p, own)| linear(*p, &self.bones, own)).collect()
    }

    /// The points after a step, three numbers each: 0 is the skin at rest, 1 after linear blending,
    /// 2 after smoothing, 3 with the details put back, and 4 is direct delta mush.
    pub fn stage(&self, step: usize) -> Result<Vec<f32>, String> {
        Ok(flat(&match check_index("step", step, 5)? {
            0 => self.arm.points.clone(),
            1 => self.blended(),
            2 => self.mush.smoothed(&self.blended()),
            3 => self.mush.repair(&self.blended()),
            _ => self.direct.posed(&self.bones),
        }))
    }

    /// The triangles of the skin.
    pub fn triangles(&self) -> Vec<u32> {
        corners(&self.arm.triangles)
    }
}

/// See `algorithms::simulation::skinning::rig`.
#[wasm_bindgen]
pub struct RigLab {
    rig: Rig,
}

#[wasm_bindgen]
impl RigLab {
    /// An arm with a shoulder, an upper arm, a helper bone for the twist, a forearm and a hand.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> RigLab {
        Self { rig: Rig::new() }
    }

    /// Angles of the shoulder and the elbow, the twist of the hand, all in radians, and the part of
    /// the twist that the helper bone takes.
    #[wasm_bindgen(js_name = setPose)]
    pub fn set_pose(
        &mut self,
        shoulder: f64,
        elbow: f64,
        twist: f64,
        share: f64,
    ) -> Result<(), String> {
        let shoulder = check("the angle of the shoulder", shoulder, -3.2..=3.2)?;
        let elbow = check("the angle of the elbow", elbow, -3.2..=3.2)?;
        let twist = check("the twist", twist, -3.2..=3.2)?;
        let share = check("the share of the helper", share, 0.0..=1.0)?;
        self.rig.pose(shoulder, elbow, twist, share);
        Ok(())
    }

    /// The names of the bones, with a comma between them.
    pub fn names(&self) -> String {
        let names = self.rig.skeleton.bones.iter().map(|bone| bone.name);
        names.collect::<Vec<_>>().join(",")
    }

    /// Where each bone starts and where the last one ends, three numbers each.
    pub fn joints(&self) -> Vec<f64> {
        self.rig.joints().as_flattened().to_vec()
    }

    /// The points of the skin: 0 is linear blending, 1 are dual quaternions, and 2 is the version
    /// without a bulge.
    pub fn skin(&self, way: usize) -> Result<Vec<f32>, String> {
        let way = RigWay::ALL[check_index("way", way, RigWay::ALL.len())?];
        Ok(flat(&self.rig.skin(way)))
    }

    /// The triangles of the skin.
    pub fn triangles(&self) -> Vec<u32> {
        corners(&self.rig.triangles)
    }

    /// The thinnest place of the skin, compared to rest.
    pub fn thinnest(&self, way: usize) -> Result<f64, String> {
        let way = RigWay::ALL[check_index("way", way, RigWay::ALL.len())?];
        Ok(self.rig.thinnest(&self.rig.skin(way)))
    }

    /// The part of the twist in radians that is left for the elbow.
    #[wasm_bindgen(js_name = twistStep)]
    pub fn twist_step(&self) -> f64 {
        self.rig.step
    }
}
