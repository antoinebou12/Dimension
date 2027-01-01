//! Exchange live poses with the WebGPU rigid solver.

use super::Solid;
use crate::space::Space;
use physics::CollisionShape;
use physics::gpu::{GpuRigid, GpuRules};

impl Solid {
    pub(crate) fn gpu_stamp(&self) -> (u64, u64) {
        (self.build, self.steps)
    }

    pub(crate) fn gpu_world(&self) -> Result<GpuRigid, String> {
        let state = &self.world.state;
        let links = &self.world.integrator;
        if self.shown.is_some()
            || !state.particles.is_empty()
            || self.world.water.is_some()
            || !links.joints.is_empty()
            || !links.positional_constraints.is_empty()
            || !links.revolute_constraints.is_empty()
            || !links.rigid_springs.is_empty()
            || !links.rigid_motors.is_empty()
            || !self.cast.robots.is_empty()
            || !self.cast.riders.is_empty()
            || !self.cast.magnets.is_empty()
            || !state.rigid_bodies.iter().any(|b| b.inv_mass > 0.0)
        {
            return Err("GPU playback needs free balls or boxes. Try GPU rain.".into());
        }
        let mut bodies = state.rigid_bodies.clone();
        let mut big = 0;
        for (index, body) in bodies.iter_mut().enumerate() {
            if matches!(body.shape, CollisionShape::HalfSpace) {
                if index != 0 || body.q != super::build::STILL {
                    return Err("GPU playback needs a horizontal floor as the first body".into());
                }
                // The top of the fixed slab coincides with Studio's ground plane.
                body.shape = CollisionShape::Box {
                    half_extents: [512.0, 1.0, 512.0],
                };
                body.x[1] -= 1.0;
                big = 1;
            }
        }
        let rules = GpuRules {
            gravity: state.config.gravity,
            step: self.dt(),
            friction: state.config.contact_friction,
            ..GpuRules::default()
        };
        GpuRigid::new(&bodies, big, rules)
            .ok_or_else(|| "GPU playback supports only balls, boxes and a floor".into())
    }

    pub(crate) fn check_gpu(&self, stamp: (u64, u64), data: &[f32]) -> Result<(), String> {
        if self.gpu_stamp() != stamp || self.shown.is_some() || self.held.is_some() {
            return Err("Scene changed during GPU playback".into());
        }
        if data.len() != self.world.state.rigid_bodies.len() * 16
            || !data.iter().all(|v| v.is_finite())
            || data
                .as_chunks::<16>()
                .0
                .iter()
                .any(|b| !(0.99..=1.01).contains(&b[4..8].iter().map(|x| x * x).sum::<f32>()))
        {
            return Err("Invalid GPU rigid body buffer".into());
        }
        Ok(())
    }

    pub(crate) fn apply_gpu(&mut self, data: &[f32]) {
        for (body, b) in self
            .world
            .state
            .rigid_bodies
            .iter_mut()
            .zip(data.as_chunks::<16>().0.iter())
        {
            if body.inv_mass == 0.0 {
                continue;
            }
            body.x.copy_from_slice(&b[..3]);
            body.q = [b[7], b[4], b[5], b[6]];
            body.v.copy_from_slice(&b[8..11]);
            body.omega.copy_from_slice(&b[12..15]);
            body.sleeping = false;
            body.rest_time = 0.0;
        }
        self.steps += 1;
        self.clock += self.dt();
        // A CPU replay of the intervening steps would give different contacts.
        self.pulls.clear();
        *self.key.get_mut() = None;
    }
}

#[test]
fn gpu_rigid_rain_round_trip() {
    let mut solid = Solid::new();
    let stack = crate::scenarios::find("gpu-box-stack", Some("3d")).unwrap();
    solid.load_json(&stack.scene().unwrap()).unwrap();
    let stack = solid.gpu_world().unwrap();
    assert_eq!(stack.plan().buffers[stack.results()[0]].words, 8 * 16);
    solid.open_scene("gpu-rain").unwrap();
    let mut gpu = solid.gpu_world().unwrap();
    let mut data: Vec<_> = gpu.plan().buffers[gpu.results()[0]]
        .content
        .iter()
        .copied()
        .map(f32::from_bits)
        .collect();
    assert_eq!(data.len(), 513 * 16);
    assert!(!gpu.step().is_empty());
    let stamp = solid.gpu_stamp();
    let floor = solid.world.state.rigid_bodies[0].x;
    data[17] -= 0.01;
    data[20..24].copy_from_slice(&[0., 0., 1., 0.]);
    data[25] = -1.0;
    solid.check_gpu(stamp, &data).unwrap();
    solid.apply_gpu(&data);
    let bodies = &solid.world.state.rigid_bodies;
    assert_eq!(bodies[0].x, floor);
    assert_eq!(bodies[1].x[1], data[17]);
    assert_eq!(bodies[1].q, [0., 0., 0., 1.]);
    assert_eq!(bodies[1].v[1], -1.0);
    assert!(solid.check_gpu(stamp, &data).is_err());
    solid.reset();
    assert!(solid.check_gpu(stamp, &data).is_err());
}
