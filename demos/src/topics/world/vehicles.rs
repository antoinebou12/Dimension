//! Cars, tanks and motorcycles.

use super::{V3, WorldLab, finite};
use physics::{Controls, Vehicle};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl WorldLab {
    /// Adds a `car`, a `tank` or a `motorcycle` that looks along z. Returns the number of its body.
    #[wasm_bindgen(js_name = addVehicle)]
    pub fn add_vehicle(&mut self, kind: &str, place: &[f32]) -> Result<usize, String> {
        let place = finite("a place", place)?;
        let world = &mut self.world;
        let vehicle = match kind {
            "car" => Vehicle::car(world, place),
            "tank" => Vehicle::tank(world, place),
            "motorcycle" => Vehicle::motorcycle(world, place),
            _ => return Err(format!("unknown vehicle {kind}")),
        };
        let body = vehicle.body;
        let grip = vehicle.wheels.iter().map(|w| w.grip).collect();
        self.vehicles.push((vehicle, grip));
        Ok(body)
    }

    /// Changes all wheels: how far the weight presses the springs, how much they are damped, and by
    /// what the grip of a dry road is multiplied.
    #[wasm_bindgen(js_name = tuneVehicle)]
    pub fn tune_vehicle(&mut self, vehicle: usize, sag: f32, damping: f32, grip: f32) {
        let Some((vehicle, dry)) = self.vehicles.get_mut(vehicle) else {
            return;
        };
        for (w, dry) in vehicle.wheels.iter_mut().zip(dry) {
            (w.sag, w.damping) = (sag.clamp(0.05, 0.95), damping.max(0.0));
            w.grip = dry.map(|g| g * grip.max(0.0));
        }
    }

    /// Puts the forces of the next step on a vehicle: gas and steering from −1 to 1, and both brakes
    /// from 0 to 1.
    pub fn drive(&mut self, vehicle: usize, gas: f32, steer: f32, brake: f32, hand: f32, dt: f32) {
        if let Some((vehicle, _)) = self.vehicles.get_mut(vehicle) {
            let controls = Controls {
                throttle: gas,
                steer,
                brake,
                hand_brake: hand,
            };
            vehicle.drive(&mut self.world, controls, dt);
        }
    }

    /// Speed ahead in m/s, the gear, the turns of the engine per minute, and the fastest ones.
    pub fn dashboard(&self, vehicle: usize) -> Vec<f32> {
        self.vehicles.get(vehicle).map_or_else(Vec::new, |(v, _)| {
            let engine = &v.engine;
            let speed = v.speed(&self.world);
            vec![speed, engine.gear as f32, engine.rpm, engine.range[1]]
        })
    }

    /// 22 numbers for each wheel: its middle and its orientation, radius and width, 1 if it stands on
    /// something, where, the force of its spring, the force of the road in the world, ahead and to
    /// the side, the most that it could be ahead and to the side, and the part of it that is used.
    pub fn wheels(&self, vehicle: usize) -> Vec<f32> {
        let mut out = Vec::new();
        let Some((vehicle, _)) = self.vehicles.get(vehicle) else {
            return out;
        };
        let body = &self.world.state.rigid_bodies[vehicle.body];
        for (i, w) in vehicle.wheels.iter().enumerate() {
            let (at, q) = vehicle.wheel_pose(&self.world, i);
            let part = |way: V3| {
                let tip = body.to_world(way);
                (0..3).map(|k| (tip[k] - body.x[k]) * w.traction[k]).sum()
            };
            let (sin, cos) = w.angle.sin_cos();
            let [ahead, side]: [f32; 2] = [part([sin, 0.0, cos]), part([cos, 0.0, -sin])];
            out.extend(at);
            out.extend(q);
            out.extend([w.radius, w.width, f32::from(w.contact.is_some())]);
            out.extend(w.contact.map_or(at, |(_, point, _)| point));
            out.push(w.load);
            out.extend(w.traction);
            out.extend([ahead, side, w.grip[0] * w.load, w.grip[1] * w.load, w.slip]);
        }
        out
    }
}
