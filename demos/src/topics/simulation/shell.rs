//! Thin sheets: a dome that jumps, a strip that hangs down, and a tube that is crushed.

use super::check;
use algorithms::simulation::shell::{Bar, Material, Press, Shell};
use wasm_bindgen::prelude::*;

/// Reads Young's modulus, Poisson's ratio, the density, the thickness, the yield stress and the
/// hardening.
pub(super) fn material(numbers: &[f64]) -> Result<Material, String> {
    let &[young, poisson, density, thickness, yield_stress, hardening] = numbers else {
        return Err("a material has six numbers".into());
    };
    Ok(Material {
        young: check("the stiffness", young, 1e3..=1e12)?,
        poisson: check("Poisson's ratio", poisson, 0.0..=0.49)?,
        density: check("the density", density, 1.0..=1e5)?,
        thickness: check("the thickness", thickness, 1e-6..=1.0)?,
        yield_stress: check("the yield stress", yield_stress, 1.0..=f64::INFINITY)?,
        hardening: check("the hardening", hardening, 0.0..=1e12)?,
    })
}

/// A sheet out of triangles. See `algorithms::simulation::shell`.
#[wasm_bindgen]
pub struct ShellLab {
    shell: Shell,
    stiffness: f64,
}

#[wasm_bindgen]
impl ShellLab {
    fn new(shell: Shell, material: &Material) -> Self {
        Self {
            shell,
            stiffness: material.bending_stiffness(),
        }
    }

    /// A tube that stands on the ground.
    pub fn tube(
        radius: f64,
        height: f64,
        around: usize,
        rows: usize,
        numbers: &[f64],
    ) -> Result<ShellLab, String> {
        check("the points around the tube", around as f64, 5.0..=80.0)?;
        check("the number of rows", rows as f64, 2.0..=80.0)?;
        check("the radius", radius, 1e-3..=10.0)?;
        check("the height", height, 1e-3..=10.0)?;
        let material = material(numbers)?;
        let shell = Shell::tube(radius, height, [around, rows], material);
        Ok(Self::new(shell, &material))
    }

    /// A round dome, or a flat sheet if it does not rise.
    pub fn dome(radius: f64, rise: f64, rings: usize, numbers: &[f64]) -> Result<ShellLab, String> {
        check("the number of rings", rings as f64, 2.0..=30.0)?;
        check("the radius", radius, 1e-3..=10.0)?;
        check("the height", rise, 0.0..=radius)?;
        let material = material(numbers)?;
        let shell = Shell::dome(radius, rise, rings, material);
        Ok(Self::new(shell, &material))
    }

    /// A strip along the x axis. With a fold it is at rest as a roof: this much higher in its middle
    /// line than at both sides.
    pub fn strip(
        long: f64,
        wide: f64,
        fold: f64,
        columns: usize,
        rows: usize,
        numbers: &[f64],
    ) -> Result<ShellLab, String> {
        check("the number of columns", columns as f64, 2.0..=80.0)?;
        check("the number of rows", rows as f64, 1.0..=40.0)?;
        check("the length", long, 1e-3..=10.0)?;
        check("the width", wide, 1e-3..=10.0)?;
        let material = material(numbers)?;
        check("the fold", fold, 0.0..=wide)?;
        let mut shell = Shell::strip([long, wide], [columns, rows], material);
        if fold > 0.0 {
            let roof = |[x, _, z]: &[f64; 3]| [*x, fold * (0.5 - (2.0 * z / wide).abs()), *z];
            let points = shell.points.iter().map(roof).collect();
            shell = Shell::new(points, shell.triangles, material);
        }
        Ok(Self::new(shell, &material))
    }

    /// Acceleration downwards, the part of the speed that is lost in a second, and the height of the
    /// floor. Without a number there is no floor.
    #[wasm_bindgen(js_name = setWorld)]
    pub fn set_world(&mut self, gravity: f64, drag: f64, floor: Option<f64>) {
        self.shell.gravity = [0.0, -gravity, 0.0];
        self.shell.drag = drag.max(0.0);
        self.shell.floor = floor;
    }

    /// A press that starts at a height and goes down with a speed. Without a height, there is none.
    #[wasm_bindgen(js_name = setPress)]
    pub fn set_press(&mut self, height: Option<f64>, speed: f64) {
        self.shell.press = height.map(|height| Press {
            height,
            speed,
            force: 0.0,
        });
    }

    /// The height of the press, and the force on it. It is empty without a press.
    pub fn press(&self) -> Vec<f64> {
        let press = self.shell.press.iter();
        press.flat_map(|p| [p.height, p.force]).collect()
    }

    /// Holds all points with a smaller x than this.
    #[wasm_bindgen(js_name = holdLeft)]
    pub fn hold_left(&mut self, x: f64) {
        for (held, point) in self.shell.held.iter_mut().zip(&self.shell.points) {
            *held = (point[0] < x).then_some([0.0; 3]);
        }
    }

    /// Turns the sheet inside out, and puts its lowest point at a height.
    #[wasm_bindgen(js_name = turnInsideOut)]
    pub fn turn_inside_out(&mut self, height: f64) {
        for point in &mut self.shell.points {
            point[1] = -point[1];
        }
        let lowest = self.shell.points.iter().map(|p| p[1]);
        let lowest = lowest.fold(f64::INFINITY, f64::min);
        for point in &mut self.shell.points {
            point[1] += height - lowest;
        }
        self.shell.velocities.fill([0.0; 3]);
    }

    /// Moves everything. A picture has at most a tenth of a second.
    pub fn step(&mut self, time: f64) {
        self.shell.step(time.clamp(0.0, 0.1));
    }

    /// Three numbers for each point.
    pub fn positions(&self) -> Vec<f32> {
        let all = self.shell.points.iter().flatten();
        all.map(|x| *x as f32).collect()
    }

    /// Three numbers of points for each triangle.
    pub fn triangles(&self) -> Vec<u32> {
        let all = self.shell.triangles.iter().flatten();
        all.map(|i| *i as u32).collect()
    }

    /// For each point, how much the material around it has flowed.
    pub fn flowed(&self) -> Vec<f64> {
        self.shell.flowed()
    }

    /// The energy of all moving points.
    pub fn motion(&self) -> f64 {
        self.shell.motion()
    }

    /// The longest small step that is stable.
    #[wasm_bindgen(js_name = longestStep)]
    pub fn longest_step(&self) -> f64 {
        self.shell.longest_step()
    }

    /// How strongly the sheet resists bending.
    #[wasm_bindgen(js_name = bendingStiffness)]
    pub fn bending_stiffness(&self) -> f64 {
        self.stiffness
    }
}

/// A bar that is pulled and pushed.
#[wasm_bindgen]
pub struct BarLab {
    bar: Bar,
}

#[wasm_bindgen]
impl BarLab {
    /// A bar out of a material with six numbers, as for `ShellLab`.
    #[wasm_bindgen(constructor)]
    pub fn new(numbers: &[f64]) -> Result<BarLab, String> {
        let bar = Bar::new(material(numbers)?);
        Ok(Self { bar })
    }

    /// Brings it to a strain, and returns the stress.
    pub fn pull(&mut self, strain: f64) -> f64 {
        self.bar.pull(strain)
    }

    /// The strain at which it is at rest.
    #[wasm_bindgen(getter)]
    pub fn rest(&self) -> f64 {
        self.bar.rest
    }

    /// The stress at which it starts to flow.
    #[wasm_bindgen(getter)]
    pub fn limit(&self) -> f64 {
        self.bar.limit()
    }
}
