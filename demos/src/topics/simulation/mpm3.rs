//! 3D materials made of particles and a grid (MLS-MPM).

use super::{check, check_index};
use algorithms::simulation::mpm::{Law, Material};
use algorithms::simulation::mpm3::{Mpm3, Particle3, Sphere};
use wasm_bindgen::prelude::*;

const MOST: usize = 20_000;

fn material3(name: &str, stiffness: f32, limit: f32, viscosity: f32) -> Result<Material, String> {
    check("the stiffness", f64::from(stiffness), 0.05..=10.0)?;
    check("the viscosity", f64::from(viscosity), 0.0..=200.0)?;
    let mut mat = match name {
        "jelly" => Material::jelly(),
        "snow" => Material::snow(),
        "sand" => Material::sand(),
        "paste" => Material::paste(),
        "water" => Material::water(),
        _ => return Err(format!("unknown material {name}")),
    };
    mat.shear *= stiffness;
    mat.bulk *= stiffness;
    let limit_to = |most: f64| check("the limit", f64::from(limit), 0.0..=most).map(|x| x as f32);
    mat.law = match mat.law {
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
        mud @ Law::Mud { .. } => mud,
    };
    Ok(mat)
}

/// A 3D box containing MLS-MPM continuum materials.
#[wasm_bindgen]
pub struct Mpm3Lab {
    world: Mpm3,
}

#[wasm_bindgen]
impl Mpm3Lab {
    /// Creates an empty 3D tank.
    #[wasm_bindgen(constructor)]
    pub fn new(nx: usize, ny: usize, nz: usize, cell: f32) -> Result<Mpm3Lab, String> {
        check("nx", nx as f64, 4.0..=64.0)?;
        check("ny", ny as f64, 4.0..=64.0)?;
        check("nz", nz as f64, 4.0..=64.0)?;
        check("cell", f64::from(cell), 1e-3..=10.0)?;
        Ok(Self {
            world: Mpm3::new(nx, ny, nz, cell),
        })
    }

    /// Registers a material and returns its slot index.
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
            .add_material(material3(name, stiffness, limit, viscosity)?))
    }

    /// Updates a material slot in place without clearing particle history.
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
            .set_material(number, material3(name, stiffness, limit, viscosity)?);
        Ok(())
    }

    /// Updates density for a material slot.
    #[wasm_bindgen(js_name = setDensity)]
    pub fn set_density(&mut self, number: usize, density: f32) -> Result<(), String> {
        check_index("material", number, self.world.materials().len())?;
        check("density", f64::from(density), 50.0..=20_000.0)?;
        let mat = Material {
            density,
            ..self.world.materials()[number]
        };
        self.world.set_material(number, mat);
        Ok(())
    }

    fn check_room(&self, material: usize, volume: f32) -> Result<(), String> {
        check_index("material", material, self.world.materials().len())?;
        let add = f64::from(volume / self.world.volume());
        check(
            "particles",
            self.world.particles.len() as f64 + add,
            0.0..=MOST as f64,
        )?;
        Ok(())
    }

    /// Fills an axis-aligned 3D block.
    #[wasm_bindgen(js_name = addBlock)]
    pub fn add_block(&mut self, material: usize, bounds: &[f32]) -> Result<(), String> {
        if bounds.len() != 6 {
            return Err("expected 6 floats [x0, y0, z0, x1, y1, z1]".into());
        }
        let vol = (bounds[3] - bounds[0]).max(0.0)
            * (bounds[4] - bounds[1]).max(0.0)
            * (bounds[5] - bounds[2]).max(0.0);
        self.check_room(material, vol)?;
        self.world.add_block(
            material,
            [bounds[0], bounds[1], bounds[2]],
            [bounds[3], bounds[4], bounds[5]],
        );
        Ok(())
    }

    /// Fills a 3D ball with initial velocity.
    #[wasm_bindgen(js_name = addBall)]
    pub fn add_ball(&mut self, material: usize, spec: &[f32]) -> Result<(), String> {
        if spec.len() != 7 {
            return Err("expected 7 floats [cx, cy, cz, radius, vx, vy, vz]".into());
        }
        let r = spec[3].max(0.0);
        self.check_room(material, 4.2 * r * r * r)?;
        self.world.add_ball(
            material,
            [spec[0], spec[1], spec[2]],
            r,
            [spec[4], spec[5], spec[6]],
        );
        Ok(())
    }

    /// Sets hard balls from chunks of `[cx, cy, cz, radius, vx, vy, vz, mass]`. Balls with the mass 0 stay.
    #[wasm_bindgen(js_name = setSpheres)]
    pub fn set_spheres(&mut self, data: &[f32]) {
        self.world.spheres = data
            .as_chunks::<8>()
            .0
            .iter()
            .map(|s| Sphere {
                center: [s[0], s[1], s[2]],
                radius: s[3].max(0.0),
                speed: [s[4], s[5], s[6]],
                mass: s[7].max(0.0),
            })
            .collect();
    }

    /// All hard balls in the order of `setSpheres`.
    pub fn spheres(&self) -> Vec<f32> {
        let all = self.world.spheres.iter();
        all.flat_map(|s| {
            let ([x, y, z], [vx, vy, vz]) = (s.center, s.speed);
            [x, y, z, s.radius, vx, vy, vz, s.mass]
        })
        .collect()
    }

    /// Configures gravity, wall friction, and sticky wall mode.
    #[wasm_bindgen(js_name = setWorld)]
    pub fn set_world(&mut self, gx: f32, gy: f32, gz: f32, friction: f32, sticky: bool) {
        self.world.gravity = [
            gx.clamp(-100.0, 100.0),
            gy.clamp(-100.0, 100.0),
            gz.clamp(-100.0, 100.0),
        ];
        self.world.friction = friction.max(0.0);
        self.world.sticky = sticky;
    }

    /// Removes all particles while keeping materials.
    pub fn clear(&mut self) {
        self.world.particles.clear();
    }

    /// Advances the simulation and returns the substep count used.
    pub fn advance(&mut self, time: f32) -> usize {
        self.world.advance(time.clamp(1e-6, 0.05))
    }

    /// One step that is as long as the stiffest material allows, but not above `most` seconds.
    pub fn step(&mut self, most: f32) -> f32 {
        let step = self.world.longest_step().min(most.max(1e-6));
        self.world.step(step);
        step
    }

    /// Flat `[x, y, z, ...]` particle positions.
    pub fn places(&self) -> Vec<f32> {
        self.world.particles.iter().flat_map(|p| p.place).collect()
    }

    /// Speed of each particle in meters per second.
    pub fn speeds(&self) -> Vec<f32> {
        let length = |[x, y, z]: [f32; 3]| (x * x + y * y + z * z).sqrt();
        self.world
            .particles
            .iter()
            .map(|p| length(p.speed))
            .collect()
    }

    /// Pressure in each particle in pascals.
    pub fn pressures(&self) -> Vec<f32> {
        let mean = |s: [f32; 6]| -(s[0] + s[1] + s[2]) / 3.0;
        self.world
            .particles
            .iter()
            .map(|p| mean(p.stress))
            .collect()
    }

    /// Material index of each particle.
    pub fn kinds(&self) -> Vec<u8> {
        self.world
            .particles
            .iter()
            .map(|p| p.material as u8)
            .collect()
    }

    /// Momentum of everything along x, y and z in kilogram meters per second.
    pub fn momentum(&self) -> Vec<f64> {
        self.world.momentum().to_vec()
    }

    /// Mass of all particles in kilograms.
    pub fn mass(&self) -> f64 {
        let density = |p: &Particle3| f64::from(self.world.materials()[p.material].density);
        f64::from(self.world.volume()) * self.world.particles.iter().map(density).sum::<f64>()
    }

    /// Volume of a material compared to the one at rest.
    #[wasm_bindgen(js_name = volumeShare)]
    pub fn volume_share(&self, material: usize) -> Result<f64, String> {
        check_index("material", material, self.world.materials().len())?;
        Ok(self.world.volume_share(material))
    }

    /// Total particle count.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.world.particles.len()
    }
}
