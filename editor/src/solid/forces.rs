//! Local fields sample rigid body centers in world coordinates.
use super::Solid;
use crate::command::ForceField;
use crate::space::Space;
use crate::viewport::math::{Vec3, cross, dot, scale, sub};
use parse::json::{Value, json};

pub(crate) struct Brush {
    point: Vec3,
    kind: ForceField,
    radius: f32,
    strength: f32,
    direction: Option<Vec3>,
    count: usize,
    nearest: Option<(f32, Vec3)>,
}

fn unit(v: Vec3) -> Option<Vec3> {
    let length = dot(v, v).sqrt();
    (length > 0. && length.is_finite()).then(|| v.map(|x| x / length))
}

impl Brush {
    pub(crate) fn new(
        point: Vec3,
        kind: ForceField,
        radius: f32,
        strength: f32,
        direction: Option<Vec3>,
    ) -> Result<Self, String> {
        if !(0.01..=1000.).contains(&radius) {
            return Err(format!("Field radius {radius} must be in 0.01..=1000 m"));
        }
        if !(0.0..=1000.).contains(&strength) {
            return Err(format!("Field strength {strength} must be in 0..=1000"));
        }
        if !point
            .into_iter()
            .chain(direction.into_iter().flatten())
            .all(f32::is_finite)
        {
            return Err("Field point and direction must be finite".into());
        }
        Ok(Self {
            point,
            kind,
            radius,
            strength,
            direction: direction.and_then(unit),
            count: 0,
            nearest: None,
        })
    }

    pub(crate) fn sample(
        &mut self,
        x: Vec3,
        velocity: Vec3,
        mass: f32,
        dt: f32,
        flat: bool,
    ) -> Option<Vec3> {
        let offset = sub(x, self.point);
        let distance = dot(offset, offset).sqrt();
        if !distance.is_finite() || distance >= self.radius {
            return None;
        }
        if self.nearest.is_none_or(|(d, _)| distance < d) {
            self.nearest = Some((distance, velocity));
        }
        let weight = 1. - distance / self.radius;
        use ForceField::*;
        let way = match self.kind {
            Probe => {
                self.count += 1;
                return None;
            }
            Gravity => scale(unit(offset)?, -1.),
            Repel => unit(offset)?,
            Pressure => scale(unit(offset)?, -weight),
            Vortex => cross(
                if flat {
                    [0., 0., 1.]
                } else {
                    self.direction.unwrap_or([0., 1., 0.])
                },
                unit(offset)?,
            ),
            Wind => self.direction.unwrap_or([1., 0., 0.]),
            Impulse => self
                .direction
                .or_else(|| unit(offset))
                .unwrap_or([0., 1., 0.]),
        };
        let magnitude = if self.kind == Impulse {
            self.strength
        } else {
            self.strength * dt * mass
        };
        let impulse = scale(way, magnitude * weight);
        if impulse == [0.; 3] || !(0..3).all(|i| (velocity[i] + impulse[i] / mass).is_finite()) {
            return None;
        }
        self.count += 1;
        Some(impulse)
    }

    pub(crate) fn result(self) -> Value {
        let count = self.count;
        if self.kind == ForceField::Probe {
            if let Some((distance, velocity)) = self.nearest {
                let speed = dot(velocity, velocity).sqrt();
                let message = format!(
                    "Probe found {count} dynamic bodies. Nearest center {distance:.3} m away, speed {speed:.3} m/s"
                );
                return json!({"message":message,"count":count,"velocity":velocity,"speed":speed,"distance":distance});
            }
            return json!({"message":"No dynamic body centers in range","count":0});
        }
        json!({"count":count})
    }
}

impl Solid {
    pub(super) fn field(
        &mut self,
        point: Vec3,
        kind: ForceField,
        radius: f32,
        strength: f32,
        direction: Option<Vec3>,
    ) -> Result<Value, String> {
        let mut brush = Brush::new(point, kind, radius, strength, direction)?;
        if kind != ForceField::Probe {
            self.go_on();
        }
        let dt = self.dt();
        for body in &mut self.world.state.rigid_bodies {
            if body.is_kinematic() {
                continue;
            }
            if let Some(j) = brush.sample(body.x, body.v, body.inv_mass.recip(), dt, false) {
                body.apply_impulse(j, body.x);
            }
        }
        if kind != ForceField::Probe && brush.count > 0 {
            // Replaying drag inputs alone cannot reconstruct this impulse.
            self.pulls.clear();
            *self.key.get_mut() = None;
        }
        Ok(brush.result())
    }
}

#[test]
fn pressure_compresses_for_one_step_and_probe_is_read_only() {
    use crate::command::Command;
    let mut scene = Solid::new();
    scene.add("sphere", Some([1., 2., 0.]), None).unwrap();
    scene.add("sphere", Some([4., 2., 0.]), None).unwrap();
    let command = |field, strength| Command::Field {
        point: [0., 2.5, 0.],
        field,
        radius: 2.,
        strength,
        direction: None,
    };
    assert!(
        scene
            .edit(&command(ForceField::Pressure, 1001.), &[])
            .is_err()
    );
    scene
        .edit(&command(ForceField::Pressure, 20.), &[])
        .unwrap();
    for _ in 0..2 {
        let result = scene.edit(&command(ForceField::Probe, 0.), &[]).unwrap();
        assert_eq!(result["count"].as_f64(), Some(1.));
        let vx = result["velocity"][0].as_f64().unwrap() as f32;
        assert!((vx + 5. * scene.dt()).abs() < 1e-5, "{result:?}");
    }
}
