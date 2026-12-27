//! Materials made of particles and a grid.

use super::{check, check_index};
use algorithms::simulation::mpm::{Disc, Law, Material, Mpm, Particle, weights};
use wasm_bindgen::prelude::*;

/// Most particles that a page may add.
const MOST: usize = 20_000;

/// A material by its name, with what the sliders change. `stiffness` is compared to the usual one.
/// `limit` is the hardening of snow, the angle of sand in degrees and the yield stress of paste.
fn material(name: &str, stiffness: f32, limit: f32, viscosity: f32) -> Result<Material, String> {
    check("the stiffness", f64::from(stiffness), 0.05..=10.0)?;
    check("the viscosity", f64::from(viscosity), 0.0..=200.0)?;
    let mut material = match name {
        "jelly" => Material::jelly(),
        "snow" => Material::snow(),
        "sand" => Material::sand(),
        "paste" => Material::paste(),
        "water" => Material::water(),
        _ => return Err(format!("unknown material {name}")),
    };
    material.shear *= stiffness;
    material.bulk *= stiffness;
    let limit_to = |most: f64| check("the limit", f64::from(limit), 0.0..=most).map(|x| x as f32);
    material.law = match material.law {
        Law::Jelly => Law::Jelly,
        Law::Snow { .. } => Law::Snow {
            hardening: limit_to(20.0)?,
        },
        Law::Sand { .. } => Law::Sand {
            friction: limit_to(60.0)?.to_radians(),
        },
        Law::Paste { .. } => Law::Paste {
            yield_stress: limit_to(10_000.0)?,
            viscosity,
        },
        Law::Liquid { .. } => Law::Liquid { viscosity },
    };
    Ok(material)
}

/// Shares that three nodes in a row get from a particle that is `at` cells away from the first one.
#[wasm_bindgen(js_name = nodeWeights)]
pub fn node_weights(at: f32) -> Vec<f32> {
    weights(at.clamp(0.5, 1.5)).to_vec()
}

/// A box with materials.
#[wasm_bindgen]
pub struct MpmLab {
    world: Mpm,
}

#[wasm_bindgen]
impl MpmLab {
    /// An empty box.
    #[wasm_bindgen(constructor)]
    pub fn new(columns: usize, rows: usize, cell: f32) -> Result<MpmLab, String> {
        check("the number of columns", columns as f64, 3.0..=500.0)?;
        check("the number of rows", rows as f64, 3.0..=500.0)?;
        check("the size of a cell", f64::from(cell), 1e-4..=100.0)?;
        Ok(Self {
            world: Mpm::new(columns, rows, cell),
        })
    }

    /// Adds a material and returns its number.
    #[wasm_bindgen(js_name = addMaterial)]
    pub fn add_material(
        &mut self,
        name: &str,
        stiffness: f32,
        limit: f32,
        viscosity: f32,
    ) -> Result<usize, String> {
        Ok(self
            .world
            .add_material(material(name, stiffness, limit, viscosity)?))
    }

    /// Changes a material. What the particles remember stays.
    #[wasm_bindgen(js_name = setMaterial)]
    pub fn set_material(
        &mut self,
        number: usize,
        name: &str,
        stiffness: f32,
        limit: f32,
        viscosity: f32,
    ) -> Result<(), String> {
        check_index("material", number, self.world.materials().len())?;
        self.world
            .set_material(number, material(name, stiffness, limit, viscosity)?);
        Ok(())
    }

    /// How heavy a material is, in kilograms per cubic meter.
    #[wasm_bindgen(js_name = setDensity)]
    pub fn set_density(&mut self, number: usize, density: f32) -> Result<(), String> {
        check_index("material", number, self.world.materials().len())?;
        check("the density", f64::from(density), 50.0..=20_000.0)?;
        let material = Material {
            density,
            ..self.world.materials()[number]
        };
        self.world.set_material(number, material);
        Ok(())
    }

    fn room(&self, material: usize, area: f32) -> Result<(), String> {
        check_index("material", material, self.world.materials().len())?;
        let more = f64::from(area / self.world.area());
        check(
            "the number of particles",
            self.world.particles.len() as f64 + more,
            0.0..=MOST as f64,
        )?;
        Ok(())
    }

    /// Fills a rectangle.
    #[wasm_bindgen(js_name = addBlock)]
    pub fn add_block(
        &mut self,
        material: usize,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
    ) -> Result<(), String> {
        self.room(material, (x1 - x0).max(0.0) * (y1 - y0).max(0.0))?;
        self.world.add_block(material, [x0, y0], [x1, y1]);
        Ok(())
    }

    /// Fills a disc with particles that have a speed.
    #[wasm_bindgen(js_name = addBall)]
    pub fn add_ball(
        &mut self,
        material: usize,
        x: f32,
        y: f32,
        radius: f32,
        vx: f32,
        vy: f32,
    ) -> Result<(), String> {
        self.room(material, 4.0 * radius * radius)?;
        self.world.add_ball(material, [x, y], radius, [vx, vy]);
        Ok(())
    }

    /// Forgets all particles, and keeps the materials.
    pub fn clear(&mut self) {
        self.world.particles.clear();
    }

    /// Replaces all hard discs. Five numbers for each: center, radius and speed.
    #[wasm_bindgen(js_name = setDiscs)]
    pub fn set_discs(&mut self, numbers: &[f32]) {
        let discs = numbers.as_chunks::<5>().0.iter();
        self.world.discs = discs
            .map(|d| Disc {
                center: [d[0], d[1]],
                radius: d[2],
                speed: [d[3], d[4]],
            })
            .collect();
    }

    /// Gravity in meters per second squared, the friction of the walls, and if things stick to them.
    #[wasm_bindgen(js_name = setWorld)]
    pub fn set_world(&mut self, gx: f32, gy: f32, friction: f32, sticky: bool) {
        self.world.gravity = [gx.clamp(-100.0, 100.0), gy.clamp(-100.0, 100.0)];
        self.world.friction = friction.max(0.0);
        self.world.sticky = sticky;
    }

    /// Moves everything by some seconds and returns the number of steps that it took.
    pub fn advance(&mut self, time: f32) -> usize {
        self.world.advance(time.clamp(1e-6, 0.1))
    }

    /// The longest safe step in seconds.
    #[wasm_bindgen(js_name = longestStep)]
    pub fn longest_step(&self) -> f32 {
        self.world.longest_step()
    }

    /// The first part of a step: particles write onto the grid.
    #[wasm_bindgen(js_name = writeGrid)]
    pub fn write_grid(&mut self, time: f32) {
        self.world.write_grid(time);
    }

    /// The second part: the grid gets its new speed.
    #[wasm_bindgen(js_name = moveGrid)]
    pub fn move_grid(&mut self, time: f32) {
        self.world.move_grid(time);
    }

    /// The third part: particles read the speed and move.
    #[wasm_bindgen(js_name = readGrid)]
    pub fn read_grid(&mut self, time: f32) {
        self.world.read_grid(time);
    }

    /// Four numbers for each node: speed or momentum, mass, and how full its surroundings are. The
    /// grid begins two cells left of and below the corner of the box.
    pub fn nodes(&self) -> Vec<f32> {
        self.world.nodes.iter().flatten().copied().collect()
    }

    /// Nodes in a row of the grid.
    #[wasm_bindgen(getter)]
    pub fn stride(&self) -> usize {
        self.world.stride()
    }

    /// Two numbers for each particle.
    pub fn places(&self) -> Vec<f32> {
        self.world.particles.iter().flat_map(|p| p.place).collect()
    }

    /// Two numbers for each particle.
    pub fn speeds(&self) -> Vec<f32> {
        self.world.particles.iter().flat_map(|p| p.speed).collect()
    }

    /// Remembered stretch of each particle: xx, xy and yy.
    pub fn shapes(&self) -> Vec<f32> {
        self.world.particles.iter().flat_map(|p| p.shape).collect()
    }

    /// The other number that each particle remembers.
    pub fn memories(&self) -> Vec<f32> {
        self.world.particles.iter().map(|p| p.memory).collect()
    }

    /// The material of each particle.
    pub fn kinds(&self) -> Vec<u8> {
        self.world
            .particles
            .iter()
            .map(|p| p.material as u8)
            .collect()
    }

    /// Mass of all particles in kilograms, for a slice that is one meter thick.
    #[wasm_bindgen(getter)]
    pub fn mass(&self) -> f32 {
        let materials = self.world.materials();
        let density = |p: &Particle| materials[p.material].density;
        self.world.area() * self.world.particles.iter().map(density).sum::<f32>()
    }

    /// Number of particles.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.world.particles.len()
    }
}

/// One piece of a material that gets pulled and pushed by its sides, with nothing around it.
#[wasm_bindgen]
pub struct StretchTest {
    material: Material,
    particle: Particle,
    size: [f32; 2],
}

#[wasm_bindgen]
impl StretchTest {
    /// A square at rest.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Result<StretchTest, String> {
        let limit = match name {
            "snow" => 10.0,
            "sand" => 35.0,
            "paste" => 400.0,
            _ => 0.0,
        };
        let material = material(name, 1.0, limit, if name == "paste" { 20.0 } else { 0.001 })?;
        let particle = Particle::new([0.0; 2], [0.0; 2], 0, material.law);
        Ok(Self {
            material,
            particle,
            size: [1.0; 2],
        })
    }

    /// Pulls or pushes the sides to a new width and height, compared to 1, in small steps. Returns
    /// the stress in x and y in pascals. Negative numbers push outward.
    #[wasm_bindgen(js_name = pullTo)]
    pub fn pull_to(&mut self, width: f32, height: f32) -> Result<Vec<f32>, String> {
        for (name, value) in [("the width", width), ("the height", height)] {
            check(name, f64::from(value), 0.2..=5.0)?;
        }
        let far = (width / self.size[0])
            .ln()
            .abs()
            .max((height / self.size[1]).ln().abs());
        let steps = (far / 5e-4).ceil().max(1.0);
        // One unit of stretch takes one second.
        let time = (far / steps).max(1e-6);
        let factor = [
            (width / self.size[0]).powf(1.0 / steps),
            (height / self.size[1]).powf(1.0 / steps),
        ];
        for _ in 0..steps as usize {
            self.particle.change = [(factor[0] - 1.0) / time, 0.0, 0.0, (factor[1] - 1.0) / time];
            self.material.deform(&mut self.particle, time);
        }
        self.size = [width, height];
        // From the volume at rest to the volume now.
        let volume = width * height;
        let [xx, _, yy] = self.material.stress(&self.particle);
        Ok(vec![xx / volume, yy / volume])
    }

    /// Width and height that the material remembers. At `[1, 1]`, it is content with its size.
    /// A liquid has no such memory.
    pub fn remembered(&self) -> Vec<f32> {
        vec![self.particle.shape[0].sqrt(), self.particle.shape[2].sqrt()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_jelly_goes_back_when_the_sides_do() {
        for (name, back) in [
            ("jelly", true),
            ("snow", false),
            ("sand", false),
            ("paste", false),
        ] {
            let mut test = StretchTest::new(name).unwrap();
            let pushed = test.pull_to(0.9, 1.0).unwrap();
            assert!(pushed[0] < -100.0, "{name} resists: {pushed:?}");
            let after = test.pull_to(1.0, 1.0).unwrap();
            assert_eq!(
                after[0].abs() < 30.0,
                back || name == "sand",
                "{name}: {after:?}"
            );
        }
        // Sand gives up as soon as it is pulled, and water does, too.
        for name in ["sand", "water"] {
            let mut test = StretchTest::new(name).unwrap();
            assert!(test.pull_to(1.2, 1.0).unwrap()[0].abs() < 1.0, "{name}");
        }
    }

    #[test]
    fn the_box_checks_what_the_page_sends() {
        let mut lab = MpmLab::new(20, 10, 0.05).unwrap();
        assert!(lab.add_block(0, 0.0, 0.0, 0.5, 0.2).is_err());
        assert!(lab.add_material("stone", 1.0, 0.0, 0.0).is_err());
        let water = lab.add_material("water", 1.0, 0.0, 0.001).unwrap();
        lab.add_block(water, 0.0, 0.0, 0.5, 0.2).unwrap();
        assert!(lab.add_block(water, 0.0, 0.0, 50.0, 50.0).is_err());
        assert_eq!(
            (lab.count(), lab.places().len(), lab.kinds().len()),
            (160, 320, 160)
        );
        assert!(lab.advance(1.0 / 60.0) >= 1);
    }
}
