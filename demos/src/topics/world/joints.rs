//! Joints with motors, gears, racks, ropes over wheels, and rails.

use super::{V3, WorldLab, finite};
use physics::{Drive, Joint, Path, Spring};
use wasm_bindgen::prelude::*;

impl WorldLab {
    fn check(&self, bodies: [usize; 2]) -> Result<[usize; 2], String> {
        let count = self.world.state.rigid_bodies.len();
        if bodies.iter().all(|b| *b < count) && bodies[0] != bodies[1] {
            Ok(bodies)
        } else {
            Err(format!("a joint needs two bodies, not {bodies:?}"))
        }
    }

    fn joint(&self, joint: usize) -> Result<&Joint, String> {
        let joints = self.world.joints();
        joints.get(joint).ok_or_else(|| format!("no joint {joint}"))
    }
}

fn pair(what: &str, v: &[f32]) -> Result<[V3; 2], String> {
    let v = finite::<6>(what, v)?;
    Ok([[v[0], v[1], v[2]], [v[3], v[4], v[5]]])
}

fn curve(points: &[f32], closed: bool) -> Result<Path, String> {
    let path = Path::new(points.as_chunks::<3>().0, closed);
    path.ok_or_else(|| "a rail needs more points".to_owned())
}

#[wasm_bindgen]
impl WorldLab {
    /// Holds body `a` on body `b`. `kind` is `fixed`, `hinge`, `slider` or `ball`, and `limits` are
    /// two angles or ways, or empty. Returns the number of the joint.
    pub fn connect(
        &mut self,
        a: usize,
        b: usize,
        kind: &str,
        place: &[f32],
        axis: &[f32],
        limits: &[f32],
    ) -> Result<usize, String> {
        let [a, b] = self.check([a, b])?;
        let (place, axis) = (finite("a place", place)?, finite("an axis", axis)?);
        let joint = self.world.joint(a, b, place, axis);
        let joint = match kind {
            "fixed" => joint,
            "hinge" => joint.hinge(),
            "slider" => joint.slider(),
            "ball" => joint.ball(),
            _ => return Err(format!("unknown joint {kind}")),
        };
        let joint = match *limits {
            [low, high] if low <= high => joint.with_limits(low, high),
            [] => joint,
            _ => return Err(format!("not a pair of limits: {limits:?}")),
        };
        Ok(self.world.add_joint(joint))
    }

    /// What moves a joint: `off`, `friction`, `speed` with a wanted speed, or `servo` with a wanted
    /// place and a spring that swings `hertz` times in a second and is damped by `ratio`. No drive
    /// is stronger than `max`, in N or N·m.
    #[wasm_bindgen(js_name = setDrive)]
    pub fn set_drive(
        &mut self,
        joint: usize,
        kind: &str,
        target: f32,
        hertz: f32,
        ratio: f32,
        max: f32,
    ) -> Result<(), String> {
        let body = self.joint(joint)?.body_a;
        let max = max.max(0.0);
        let drive = match kind {
            "off" => Drive::Off,
            "friction" => Drive::Friction { max },
            "speed" => Drive::Speed { target, max },
            "servo" => Drive::Position {
                target,
                spring: Spring::Tuned { hertz, ratio },
                max,
            },
            _ => return Err(format!("unknown drive {kind}")),
        };
        self.world.joint_mut(joint).drive(drive);
        self.body(body)?.wake();
        Ok(())
    }

    /// Lets the wheels `a` and `b` turn together, in opposite directions about the given axes. `ratio`
    /// is the number of teeth of `a` over that of `b`.
    #[wasm_bindgen(js_name = addGear)]
    pub fn add_gear(
        &mut self,
        a: usize,
        b: usize,
        axes: &[f32],
        ratio: f32,
    ) -> Result<usize, String> {
        let bodies = self.check([a, b])?;
        Ok(self.world.add_gear(bodies, pair("the axes", axes)?, ratio))
    }

    /// Lets the turns of a wheel move a rack.
    #[wasm_bindgen(js_name = addRack)]
    pub fn add_rack(
        &mut self,
        wheel: usize,
        rack: usize,
        axis: &[f32],
        way: &[f32],
        radius: f32,
    ) -> Result<usize, String> {
        let bodies = self.check([wheel, rack])?;
        let (axis, way) = (finite("an axis", axis)?, finite("a way", way)?);
        Ok(self.world.add_rack(bodies, axis, way, radius))
    }

    /// Hangs two bodies on one rope that runs over two places. The side of `b` counts `ratio` times.
    #[wasm_bindgen(js_name = addPulley)]
    pub fn add_pulley(
        &mut self,
        a: usize,
        b: usize,
        on: &[f32],
        over: &[f32],
        ratio: f32,
    ) -> Result<usize, String> {
        let bodies = self.check([a, b])?;
        let (on, over) = (pair("the ends", on)?, pair("the wheels", over)?);
        Ok(self.world.add_pulley(bodies, on, over, ratio))
    }

    /// Lets body `a` follow a smooth curve through points on body `b`. It turns with the curve.
    #[wasm_bindgen(js_name = addRail)]
    pub fn add_rail(
        &mut self,
        a: usize,
        b: usize,
        points: &[f32],
        closed: bool,
    ) -> Result<usize, String> {
        let [a, b] = self.check([a, b])?;
        let path = curve(points, closed)?;
        let middle = self.body(a)?.x;
        let joint = self.world.joint(a, b, middle, [1.0, 0.0, 0.0]);
        let joint = joint.slider().along(path, &self.world.state.rigid_bodies);
        Ok(self.world.add_joint(joint))
    }

    /// 13 numbers: the way along x, y and z, the twist, both swings, the speed of the main axis, and
    /// the force and the torque on body `a`.
    #[wasm_bindgen(js_name = jointState)]
    pub fn joint_state(&self, joint: usize) -> Result<Vec<f32>, String> {
        let (joint, bodies) = (self.joint(joint)?, &self.world.state.rigid_bodies);
        let mut out = joint.position(bodies).to_vec();
        out.push(joint.speed(bodies));
        out.extend(joint.force());
        out.extend(joint.torque());
        Ok(out)
    }
}

/// Places on the smooth curve of [`WorldLab::add_rail`], for the picture: seven numbers each, the
/// point and the turn there.
#[wasm_bindgen(js_name = railPlaces)]
pub fn rail_places(points: &[f32], closed: bool, count: usize) -> Result<Vec<f32>, String> {
    let path = curve(points, closed)?;
    let count = count.clamp(2, 10_000);
    let at = |i: usize| {
        let frame = path.frame(path.length() * i as f32 / (count - 1) as f32);
        let ([x, y, z], [w, i, j, k]) = (frame.at, frame.q);
        [x, y, z, w, i, j, k]
    };
    Ok((0..count).flat_map(at).collect())
}
