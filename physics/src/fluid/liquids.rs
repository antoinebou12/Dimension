//! Liquids with their numbers from tables. Real ones differ, honey most of all: warm honey is ten
//! times thinner than cold honey.

use super::{Flow, Fluid, Heat};

/// What a liquid is like.
///
/// # Examples
///
/// ```
/// use physics::{LIQUIDS, PhysicsWorld};
///
/// let honey = LIQUIDS.iter().find(|l| l.name == "honey").unwrap();
/// let mut world = PhysicsWorld::new();
/// world.add_ground(0.0);
/// let fluid = world.add_fluid_box([0.0, 0.05, 0.0], [5, 5, 5], 0.02, honey.density);
/// world.state.fluids[fluid].fill_with(honey);
/// world.step(1.0 / 60.0);
/// assert_eq!(world.state.fluids[fluid].viscosity_of(0), 10.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Liquid {
    /// Name in lower case.
    pub name: &'static str,
    /// Kilograms per cubic meter.
    pub density: f32,
    /// How it resists.
    pub flow: Flow,
    /// Share of the friction of walls and bodies that it feels, see [`Fluid::grip`].
    pub grip: f32,
    /// Temperature at first, and the degrees that make it ten times as thick. Only for liquids that
    /// change while they cool.
    pub hot: Option<[f32; 2]>,
}

const fn liquid(name: &'static str, density: f32, flow: [f32; 3], grip: f32) -> Liquid {
    let [yield_stress, thickness, power] = flow;
    Liquid {
        name,
        density,
        flow: Flow {
            yield_stress,
            thickness,
            power,
        },
        grip,
        hot: None,
    }
}

/// From thin to thick. The three numbers are the yield stress in Pa, the thickness in Pa·s at a
/// shear rate of 1/s, and the power of the rate.
pub const LIQUIDS: [Liquid; 8] = [
    liquid("water", 1000.0, [0.0, 0.001, 1.0], 0.0),
    liquid("oil", 915.0, [0.0, 0.08, 1.0], 0.1),
    liquid("honey", 1420.0, [0.0, 10.0, 1.0], 1.0),
    liquid("ketchup", 1150.0, [20.0, 10.0, 0.35], 1.0),
    liquid("toothpaste", 1300.0, [200.0, 60.0, 0.5], 1.0),
    liquid("starch", 1250.0, [0.0, 10.0, 2.0], 0.6),
    liquid("concrete", 2300.0, [500.0, 40.0, 1.0], 1.0),
    Liquid {
        hot: Some([1200.0, 100.0]),
        ..liquid("lava", 2600.0, [100.0, 100.0, 1.0], 1.0)
    },
];

impl Fluid {
    /// Makes the fluid resist, stick and cool like `liquid`. The mass of the particles stays, so
    /// give the density to [`add_fluid_box`](crate::PhysicsWorld::add_fluid_box).
    pub fn fill_with(&mut self, liquid: &Liquid) {
        self.flow = Some(liquid.flow);
        self.grip = liquid.grip;
        self.forget();
        self.heat = liquid.hot.map(|[start, decade]| Heat {
            temperatures: vec![start; self.num_particles],
            air: 20.0,
            cooling: 0.3,
            conduction: 1e-3,
            reference: start,
            decade,
        });
    }
}
