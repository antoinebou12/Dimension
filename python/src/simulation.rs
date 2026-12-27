use crate::convert::{grid, invalid, require};
use algorithms::simulation::cloth::{Ball, Cloth};
use algorithms::simulation::drops::Drops;
use algorithms::simulation::flip::FlipWater;
use algorithms::simulation::springs::{Method, SpringNet};
use algorithms::simulation::stable_fluids::Fluid;
use algorithms::simulation::wet_cloth::WetCloth;
use pyo3::prelude::*;

/// Springs, cloth, water and smoke. Lengths are in meters, times in seconds and masses in kilograms.
/// `step` moves everything on, for example by 1 / 60.
#[pymodule]
pub mod simulation {
    use super::*;

    /// Masses in 3D that are connected by springs, all with the same mass.
    #[pyclass(name = "Springs")]
    struct PySprings {
        net: SpringNet,
        method: Method,
    }

    #[pymethods]
    impl PySprings {
        /// `method` is "symplectic", which is fast and explodes with large steps, "implicit" or
        /// "xpbd". The last two are always stable.
        #[new]
        #[pyo3(signature = (places, mass, method="implicit", gravity=[0.0, -9.81, 0.0]))]
        fn new(
            places: Vec<[f64; 3]>,
            mass: f64,
            method: &str,
            gravity: [f64; 3],
        ) -> PyResult<Self> {
            require(mass > 0.0, "mass must be more than 0")?;
            let method = match method {
                "symplectic" => Method::SymplecticEuler,
                "implicit" => Method::ImplicitEuler,
                "xpbd" => Method::Xpbd,
                _ => return Err(invalid(format!("there is no method {method}"))),
            };
            let mut net = SpringNet::new(places, mass);
            net.gravity = gravity;
            Ok(Self { net, method })
        }

        /// Adds a spring that is at rest at the current distance of its two masses. `stiffness` is in
        /// newtons per meter, and `damping` in newtons for each meter per second.
        #[pyo3(signature = (first, second, stiffness, damping=0.0))]
        fn connect(
            &mut self,
            first: usize,
            second: usize,
            stiffness: f64,
            damping: f64,
        ) -> PyResult<()> {
            let count = self.net.positions.len();
            let exist = first < count && second < count && first != second;
            require(exist, "a spring needs two masses that exist")?;
            require(
                stiffness >= 0.0 && damping >= 0.0,
                "a spring can not push away",
            )?;
            self.net.connect(first, second, stiffness, damping);
            Ok(())
        }

        /// Holds a mass in place.
        fn pin(&mut self, mass: usize) -> PyResult<()> {
            require(mass < self.net.positions.len(), "there is no such mass")?;
            self.net.pin(mass);
            Ok(())
        }

        fn step(&mut self, time: f64) -> PyResult<()> {
            check_time(time)?;
            self.net.step(self.method, time);
            Ok(())
        }

        fn positions(&self) -> Vec<[f64; 3]> {
            self.net.positions.clone()
        }

        fn velocities(&self) -> Vec<[f64; 3]> {
            self.net.velocities.clone()
        }
    }

    /// A flat sheet of cloth around the point (0, 0, 0), which does not go through itself. The
    /// particle `row * columns + column` is in this row and column.
    #[pyclass(name = "Cloth")]
    struct PyCloth(Cloth);

    #[pymethods]
    impl PyCloth {
        /// `density` is the mass of one square meter. `floor` is the height of a floor, and `ball` is
        /// the middle and the radius of a ball in the way.
        #[new]
        #[pyo3(signature = (columns, rows, spacing, density=0.2, floor=None, ball=None))]
        fn new(
            columns: usize,
            rows: usize,
            spacing: f32,
            density: f32,
            floor: Option<f32>,
            ball: Option<([f32; 3], f32)>,
        ) -> PyResult<Self> {
            let mut cloth = sheet(columns, rows, spacing, density)?;
            cloth.self_collision = true;
            cloth.floor = floor;
            cloth.ball = ball.map(|(center, radius)| Ball { center, radius });
            Ok(Self(cloth))
        }

        /// Holds a particle in place.
        fn pin(&mut self, particle: usize) -> PyResult<()> {
            pin(&mut self.0, particle)
        }

        fn step(&mut self, py: Python<'_>, time: f32) -> PyResult<()> {
            check_time(time.into())?;
            py.detach(|| self.0.step(time));
            Ok(())
        }

        fn positions(&self) -> Vec<[f32; 3]> {
            self.0.positions.clone()
        }

        /// The numbers of three particles for each triangle.
        fn triangles(&self) -> Vec<[u32; 3]> {
            self.0.triangles.clone()
        }
    }

    /// A sheet of cloth and drops of water, which run off, soak in and drip.
    #[pyclass(name = "WetCloth")]
    struct PyWetCloth(WetCloth);

    #[pymethods]
    impl PyWetCloth {
        /// `capacity` is how many kilograms of water one kilogram of the fabric can hold.
        #[new]
        #[pyo3(signature = (columns, rows, spacing, density=0.4, capacity=3.0))]
        fn new(
            columns: usize,
            rows: usize,
            spacing: f32,
            density: f32,
            capacity: f32,
        ) -> PyResult<Self> {
            require(capacity >= 0.0, "capacity must not be negative")?;
            let mut wet = WetCloth::new(sheet(columns, rows, spacing, density)?, spacing);
            wet.capacity = capacity;
            Ok(Self(wet))
        }

        /// Holds a particle in place.
        fn pin(&mut self, particle: usize) -> PyResult<()> {
            pin(&mut self.0.cloth, particle)
        }

        /// Adds drops in a jet that points down, around a place.
        fn pour(&mut self, place: [f32; 3], radius: f32, speed: f32, drops: usize) {
            self.0.pour(place, radius, speed, drops);
        }

        fn step(&mut self, py: Python<'_>, time: f32) -> PyResult<()> {
            check_time(time.into())?;
            py.detach(|| self.0.step(time));
            Ok(())
        }

        /// The water in the fabric, in kilograms.
        fn absorbed(&self) -> f32 {
            self.0.absorbed_water()
        }

        /// The water in the drops, in kilograms.
        fn free(&self) -> f32 {
            self.0.free_water()
        }

        fn drops(&self) -> Vec<[f32; 3]> {
            self.0.drops.clone()
        }

        fn positions(&self) -> Vec<[f32; 3]> {
            self.0.cloth.positions.clone()
        }
    }

    /// Smoke or water in a flat tank full of square cells (Stable Fluids).
    #[pyclass(name = "Smoke")]
    struct PySmoke(Fluid);

    #[pymethods]
    impl PySmoke {
        /// `cell` is the size of a cell. With a `wind`, the fluid flows in at the left with this speed
        /// and leaves at the right.
        #[new]
        #[pyo3(signature = (columns, rows, cell, wind=None))]
        fn new(columns: usize, rows: usize, cell: f32, wind: Option<f32>) -> PyResult<Self> {
            check_cells(columns, rows, cell)?;
            Ok(Self(match wind {
                Some(speed) => Fluid::tunnel(columns, rows, cell, speed),
                None => Fluid::tank(columns, rows, cell),
            }))
        }

        /// Gives the fluid around a place a velocity.
        fn push(&mut self, place: [f32; 2], radius: f32, velocity: [f32; 2]) {
            self.0.push(place, radius, velocity);
        }

        /// Sets the smoke in a cell.
        fn set_smoke(&mut self, column: usize, row: usize, amount: f32) -> PyResult<()> {
            let [columns, rows] = self.0.size();
            require(column < columns && row < rows, "there is no such cell")?;
            self.0.dye[row * columns + column] = amount;
            Ok(())
        }

        /// More `rounds` make the pressure more precise.
        #[pyo3(signature = (time, rounds=40))]
        fn step(&mut self, py: Python<'_>, time: f32, rounds: usize) -> PyResult<()> {
            check_time(time.into())?;
            py.detach(|| self.0.step(time, rounds));
            Ok(())
        }

        /// The smoke in all cells, row by row from the bottom.
        fn smoke(&self) -> Vec<Vec<f32>> {
            grid(&self.0.dye, self.0.size()[0])
        }

        fn velocity(&self, place: [f32; 2]) -> [f32; 2] {
            self.0.velocity(place)
        }
    }

    /// Splashing water in a flat box, made of particles and a grid (FLIP).
    #[pyclass(name = "Water")]
    struct PyWater(FlipWater);

    #[pymethods]
    impl PyWater {
        /// `cell` is the size of a cell. The box has walls of one cell on all sides.
        #[new]
        fn new(columns: usize, rows: usize, cell: f32) -> PyResult<Self> {
            check_cells(columns, rows, cell)?;
            Ok(Self(FlipWater::new(columns, rows, cell)))
        }

        /// Fills a rectangle with water, from its lower left to its upper right corner.
        fn fill(&mut self, low: [f32; 2], high: [f32; 2]) {
            self.0.fill(low, high);
        }

        #[pyo3(signature = (time, rounds=40))]
        fn step(&mut self, py: Python<'_>, time: f32, rounds: usize) -> PyResult<()> {
            check_time(time.into())?;
            py.detach(|| self.0.step(time, rounds));
            Ok(())
        }

        /// The places of the particles. Their order changes.
        fn positions(&self) -> Vec<[f32; 2]> {
            self.0.positions.clone()
        }
    }

    /// A few millimeters of water, with drops that hold together (lattice Boltzmann with the
    /// attraction of Shan and Chen). Lengths are in cells here, and times in steps.
    #[pyclass(name = "Drops")]
    struct PyDrops(Drops);

    #[pymethods]
    impl PyDrops {
        /// Water that leaves on one side comes back on the other one. `gravity` is the speed that
        /// each step adds, such as (0, -0.0001).
        #[new]
        #[pyo3(signature = (columns, rows, gravity=[0.0; 2]))]
        fn new(columns: usize, rows: usize, gravity: [f32; 2]) -> PyResult<Self> {
            require(columns > 0 && rows > 0, "there must be a cell")?;
            let gentle = gravity.iter().all(|speed| speed.abs() <= 0.01);
            require(gentle, "gravity must be between -0.01 and 0.01")?;
            let mut drops = Drops::new(columns, rows);
            drops.gravity = gravity;
            Ok(Self(drops))
        }

        /// Adds a drop. Its speed should stay below 0.1 cells per step.
        #[pyo3(signature = (place, radius, velocity=[0.0; 2]))]
        fn add_drop(&mut self, place: [f32; 2], radius: f32, velocity: [f32; 2]) -> PyResult<()> {
            let slow = velocity.iter().all(|speed| speed.abs() <= 0.2);
            require(slow, "the speed must be between -0.2 and 0.2")?;
            self.0.add_drop(place, radius, velocity);
            Ok(())
        }

        #[pyo3(signature = (steps=1))]
        fn step(&mut self, py: Python<'_>, steps: usize) {
            py.detach(|| (0..steps).for_each(|_| self.0.step()));
        }

        /// The density of all cells, row by row from the bottom. Water has more than 1, and the air
        /// around it less.
        fn density(&self) -> Vec<Vec<f32>> {
            grid(self.0.density(), self.0.columns())
        }
    }

    fn sheet(columns: usize, rows: usize, spacing: f32, density: f32) -> PyResult<Cloth> {
        require(columns > 1 && rows > 1, "cloth needs two rows and columns")?;
        let positive = spacing > 0.0 && density > 0.0;
        require(positive, "spacing and density must be more than 0")?;
        Ok(Cloth::sheet(columns, rows, spacing, density))
    }

    fn pin(cloth: &mut Cloth, particle: usize) -> PyResult<()> {
        let count = cloth.positions.len();
        require(particle < count, "there is no such particle")?;
        cloth.pin(particle);
        Ok(())
    }

    fn check_cells(columns: usize, rows: usize, cell: f32) -> PyResult<()> {
        require(columns > 2 && rows > 2, "the walls need two cells")?;
        require(cell > 0.0, "a cell needs a size")
    }

    fn check_time(time: f64) -> PyResult<()> {
        require(time > 0.0 && time.is_finite(), "time must be more than 0")
    }
}
