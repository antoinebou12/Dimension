//! Apply local fields in the simulation plane.
use super::Flat;
use crate::command::ForceField;
use crate::solid::forces::Brush;
use crate::space::Space;
use parse::json::Value;
use physics::flat::{Kind, vec2};

impl Flat {
    pub(super) fn field(
        &mut self,
        mut point: [f32; 3],
        kind: ForceField,
        radius: f32,
        strength: f32,
        direction: Option<[f32; 3]>,
    ) -> Result<Value, String> {
        point[2] = 0.;
        let mut brush = Brush::new(
            point,
            kind,
            radius,
            strength,
            direction.map(|[x, y, _]| [x, y, 0.]),
        )?;
        let dt = self.dt();
        self.with_sim(|sim, _| {
            for body in &mut sim.world.bodies {
                if body.kind != Kind::Dynamic {
                    continue;
                }
                let p = body.position;
                let v = body.velocity;
                if let Some([x, y, _]) =
                    brush.sample([p.x, p.y, 0.], [v.x, v.y, 0.], body.mass(), dt, true)
                {
                    body.push(vec2(x, y), p);
                }
            }
        });
        Ok(brush.result())
    }
}

#[test]
fn pressure_compresses_for_one_step_and_probe_is_read_only() {
    use crate::command::Command;
    let mut scene = Flat::new();
    scene.add("circle", Some([1., 2., 0.]), None).unwrap();
    scene.add("circle", Some([4., 2., 0.]), None).unwrap();
    let command = |field, strength| Command::Field {
        point: [0., 2.4, 0.],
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
