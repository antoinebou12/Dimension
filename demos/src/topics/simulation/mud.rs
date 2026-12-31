//! Mud in a tilted box, with a ball, a wheel and a boot, and the numbers behind it.

use super::check;
use algorithms::simulation::mud::Mud;
use algorithms::simulation::mud_map::{Boot, MudMap};
use algorithms::simulation::sand_map::{Rake, Roller, Shape, sole};
use wasm_bindgen::prelude::*;

const STEP: f64 = 1.0 / 240.0;
/// The hand that pulls a boot out goes up at most this fast, in meters per second.
const HAND: f64 = 0.35;

/// Density, friction in degrees, cohesion, viscosity and index of soil with a share of water.
#[wasm_bindgen(js_name = mudOfWater)]
pub fn mud_of_water(water: f64) -> Vec<f64> {
    let mud = Mud::with_water(water);
    vec![
        mud.density,
        mud.friction.to_degrees(),
        mud.cohesion,
        mud.viscosity,
        mud.index,
    ]
}

/// Half of the width of a sole, for places from -0.5 at the heel to 0.5 at the toes.
#[wasm_bindgen(js_name = soleWidth)]
pub fn sole_width(along: f64) -> f64 {
    sole(along)
}

/// Reads what `mudOfWater` returns. Its numbers may be changed before.
pub(super) fn mud(numbers: &[f64]) -> Result<Mud, String> {
    let &[density, friction, cohesion, viscosity, index] = numbers else {
        return Err("mud needs 5 numbers".into());
    };
    check("the density", density, 100.0..=5000.0)?;
    check("the friction", friction, 0.0..=60.0)?;
    check("the cohesion", cohesion, 0.0..=1e5)?;
    check("the viscosity", viscosity, 0.0..=1e4)?;
    check("the index", index, 0.2..=2.0)?;
    Ok(Mud {
        density,
        friction: friction.to_radians(),
        cohesion,
        viscosity,
        index,
    })
}

/// The steepest angles in degrees for some thicknesses in meters.
#[wasm_bindgen(js_name = mudSteepest)]
pub fn mud_steepest(numbers: &[f64], thicknesses: &[f64]) -> Result<Vec<f64>, String> {
    let mud = mud(numbers)?;
    let steepest = |&h: &f64| mud.steepest(h).to_degrees();
    Ok(thicknesses.iter().map(steepest).collect())
}

/// A layer on a slope: how much of it moves as one piece, and the speed at `count` heights from the
/// ground to the surface.
#[wasm_bindgen(js_name = mudLayer)]
pub fn mud_layer(
    numbers: &[f64],
    thickness: f64,
    angle: f64,
    count: usize,
) -> Result<Vec<f64>, String> {
    check("the thickness", thickness, 1e-4..=100.0)?;
    check("the angle", angle, 0.0..=89.0)?;
    check("the number of heights", count as f64, 2.0..=1000.0)?;
    let layer = mud(numbers)?.layer(thickness, angle.to_radians());
    let height = |i: usize| thickness * i as f64 / (count - 1) as f64;
    let speeds = (0..count).map(|i| layer.speed_at(height(i)));
    Ok([layer.plug].into_iter().chain(speeds).collect())
}

/// The shear stress for some shear rates below a pressure.
#[wasm_bindgen(js_name = mudStresses)]
pub fn mud_stresses(numbers: &[f64], pressure: f64, rates: &[f64]) -> Result<Vec<f64>, String> {
    let mud = mud(numbers)?;
    let stress = |&rate: &f64| mud.shear_stress(pressure, rate.max(0.0));
    Ok(rates.iter().map(stress).collect())
}

/// The shear rate that a stress causes below a pressure.
#[wasm_bindgen(js_name = mudRate)]
pub fn mud_rate(numbers: &[f64], pressure: f64, stress: f64) -> Result<f64, String> {
    Ok(mud(numbers)?.shear_rate(pressure, stress))
}

/// What is in the mud.
enum Thing {
    Nothing,
    Roller(Roller),
    Boot(Boot),
}

/// A box of mud with at most one ball, wheel or boot.
#[wasm_bindgen]
pub struct MudLab {
    map: MudMap,
    spacing: f64,
    thing: Thing,
    debt: f64,
    flowing: f64,
    slip: f64,
    force: f64,
}

#[wasm_bindgen]
impl MudLab {
    /// Flat mud with walls. All lengths are in meters.
    #[wasm_bindgen(constructor)]
    pub fn new(
        columns: usize,
        rows: usize,
        spacing: f64,
        depth: f64,
        rim: f64,
    ) -> Result<MudLab, String> {
        check("the number of columns", columns as f64, 1.0..=400.0)?;
        check("the number of rows", rows as f64, 1.0..=400.0)?;
        check("the width of a column", spacing, 1e-4..=1.0)?;
        check("the depth", depth, 0.0..=1.0)?;
        let mut map = MudMap::new([columns, rows], spacing, depth, Mud::with_water(0.6));
        map.set_rim(rim.max(depth));
        Ok(Self {
            map,
            spacing,
            thing: Thing::Nothing,
            debt: 0.0,
            flowing: 0.0,
            slip: 0.0,
            force: 0.0,
        })
    }

    /// Changes the mud. Takes what `mudOfWater` returns.
    #[wasm_bindgen(js_name = setMud)]
    pub fn set_mud(&mut self, numbers: &[f64]) -> Result<(), String> {
        self.map.set_mud(mud(numbers)?);
        Ok(())
    }

    /// Tilts the box around the z axis, in degrees.
    #[wasm_bindgen(js_name = setTilt)]
    pub fn set_tilt(&mut self, tilt: f64) -> Result<(), String> {
        check("the tilt", tilt, -60.0..=60.0)?;
        self.map.set_tilt(tilt.to_radians());
        Ok(())
    }

    /// All heights in meters, row by row.
    pub fn heights(&self) -> Vec<f32> {
        self.map.heights().iter().map(|&h| h as f32).collect()
    }

    /// Cubic meters of mud in the box.
    pub fn volume(&self) -> f64 {
        self.map.volume()
    }

    /// Cubic meters that flowed over the rim.
    pub fn spilled(&self) -> f64 {
        self.map.spilled()
    }

    /// Lets a volume of mud fall into a circle.
    pub fn pour(&mut self, x: f64, z: f64, radius: f64, volume: f64) -> Result<(), String> {
        check("the volume", volume, 0.0..=1.0)?;
        self.map.pour([x, z], radius.max(1e-4), volume);
        Ok(())
    }

    /// Makes the mud flat.
    pub fn smooth(&mut self) {
        self.map.smooth();
    }

    /// Draws a line from (x, z) to (x, z) with `count` tips of a radius, `gap` apart, at a height.
    pub fn rake(
        &mut self,
        way: &[f64],
        tip: f64,
        height: f64,
        count: usize,
        gap: f64,
    ) -> Result<(), String> {
        let &[from_x, from_z, to_x, to_z] = way else {
            return Err("a line needs 4 numbers".into());
        };
        let long = (to_x - from_x).hypot(to_z - from_z);
        check("the length of the line", long, 0.0..=10.0)?;
        check("the radius of a tip", tip, 1e-4..=0.1)?;
        check("the number of tips", count as f64, 1.0..=50.0)?;
        let rake = Rake {
            tip,
            height,
            count,
            gap,
        };
        self.map.rake([from_x, from_z], [to_x, to_z], &rake);
        Ok(())
    }

    /// Throws a ball of a density in kg/m³ with a speed along x and z.
    pub fn throw(
        &mut self,
        place: &[f64],
        radius: f64,
        density: f64,
        speed: &[f64],
    ) -> Result<(), String> {
        let (&[x, y, z], &[along_x, along_z]) = (place, speed) else {
            return Err("a throw needs 3 numbers for the place and 2 for the speed".into());
        };
        check("the radius", radius, 0.005..=0.2)?;
        check("the density", density, 50.0..=25_000.0)?;
        check("the speed", along_x.hypot(along_z), 0.0..=10.0)?;
        self.clear();
        let mut ball = Roller::ball([x, y, z], radius, density);
        ball.velocity = [along_x, 0.0, along_z];
        self.thing = Thing::Roller(ball);
        Ok(())
    }

    /// Puts a wheel on the mud.
    #[wasm_bindgen(js_name = putWheel)]
    pub fn put_wheel(
        &mut self,
        place: &[f64],
        radius: f64,
        width: f64,
        mass: f64,
    ) -> Result<(), String> {
        let &[x, y, z] = place else {
            return Err("a place needs 3 numbers".into());
        };
        check("the radius", radius, 0.005..=0.2)?;
        check("the width", width, 0.005..=0.2)?;
        check("the mass", mass, 0.001..=100.0)?;
        self.clear();
        self.thing = Thing::Roller(Roller::wheel([x, y, z], radius, width, mass));
        Ok(())
    }

    /// Puts a boot above the mud, with a heading in radians.
    #[wasm_bindgen(js_name = putBoot)]
    pub fn put_boot(
        &mut self,
        place: &[f64],
        heading: f64,
        length: f64,
        width: f64,
    ) -> Result<(), String> {
        let &[x, y, z] = place else {
            return Err("a place needs 3 numbers".into());
        };
        check("the length", length, 0.02..=1.0)?;
        check("the width", width, 0.01..=1.0)?;
        self.clear();
        self.thing = Thing::Boot(Boot::new([x, y, z], heading, length, width, 1.0));
        Ok(())
    }

    /// Takes the ball, the wheel or the boot away.
    pub fn clear(&mut self) {
        self.thing = Thing::Nothing;
        self.map.release();
        (self.slip, self.force) = (0.0, 0.0);
    }

    /// Moves on for a time in seconds. A wheel drives toward (x, z) with a speed.
    ///
    /// Returns how much mud flows, in cubic meters per second.
    pub fn advance(&mut self, time: f64, x: f64, z: f64, speed: f64) -> f64 {
        self.run(time, |map, thing, step| match thing {
            Thing::Roller(wheel) if matches!(wheel.shape, Shape::Wheel { .. }) => {
                [map.drive(wheel, [x, z], speed.clamp(-2.0, 2.0), step), 0.0]
            }
            Thing::Roller(ball) => {
                map.roll(ball, step);
                [0.0; 2]
            }
            Thing::Boot(_) | Thing::Nothing => [0.0; 2],
        })
    }

    /// Moves on for a time in seconds. A mass in kilograms stands on the boot, and a hand pulls it up
    /// with a force in newtons.
    pub fn tread(&mut self, time: f64, mass: f64, lift: f64) -> Result<f64, String> {
        check("the mass", mass, 0.01..=500.0)?;
        check("the force", lift, 0.0..=1e5)?;
        Ok(self.run(time, |map, thing, step| {
            let Thing::Boot(boot) = thing else {
                return [0.0; 2];
            };
            boot.mass = mass;
            let force = map.tread(boot, lift, step);
            boot.speed = boot.speed.min(HAND);
            [0.0, force]
        }))
    }

    fn run(
        &mut self,
        time: f64,
        mut act: impl FnMut(&mut MudMap, &mut Thing, f64) -> [f64; 2],
    ) -> f64 {
        self.debt = (self.debt + time.clamp(0.0, 0.1)).min(0.05);
        while self.debt > 0.0 {
            let fast = match &self.thing {
                Thing::Roller(r) => r.velocity[0].hypot(r.velocity[2]),
                _ => 0.0,
            };
            let step = STEP.min(0.7 * self.spacing / fast);
            self.debt -= step;
            let [slip, force] = act(&mut self.map, &mut self.thing, step);
            self.slip += 12.0 * step * (slip - self.slip);
            self.force += 30.0 * step * (force - self.force);
            self.flowing += 24.0 * (self.map.flow(step) - self.flowing * step);
        }
        self.flowing
    }

    /// Place, velocity and spin of the ball or the wheel, then its heading and turn. Empty without one.
    pub fn roller(&self) -> Vec<f64> {
        let Thing::Roller(roller) = &self.thing else {
            return Vec::new();
        };
        let angles = match roller.shape {
            Shape::Wheel { heading, turn, .. } => [heading, turn],
            Shape::Ball { .. } | Shape::Sole { .. } => [0.0; 2],
        };
        [
            &roller.place[..],
            &roller.velocity[..],
            &roller.spin[..],
            &angles[..],
        ]
        .concat()
    }

    /// Place and heading of the boot, how deep it is in the mud, and if it touches it. Empty without
    /// one.
    pub fn boot(&self) -> Vec<f64> {
        let Thing::Boot(boot) = &self.thing else {
            return Vec::new();
        };
        let [x, y, z] = boot.place;
        let touches = f64::from(u8::from(boot.touches()));
        vec![x, y, z, boot.heading, boot.depth(), touches]
    }

    /// How much the wheel spins, from 0 to 1.
    #[wasm_bindgen(getter)]
    pub fn slip(&self) -> f64 {
        self.slip
    }

    /// The force of the mud on the boot in newtons. It is negative if the mud holds the boot back.
    #[wasm_bindgen(getter)]
    pub fn force(&self) -> f64 {
        self.force
    }
}
