use crate::convert::{invalid, require};
use algorithms::circuits::nodal::{Circuit, Kind, Part, Rule, Wave};
use pyo3::prelude::*;

/// Electric circuits.
#[pymodule]
pub mod circuits {
    use super::*;

    /// Runs a circuit and returns the voltages of all nodes after each step.
    ///
    /// Each part is (kind, a, b, value) between the nodes a and b. The kinds are "R" in ohms, "C" in
    /// farads, "L" in henries, "V" for a source in volts, "I" for a source in amperes and "D" for a
    /// diode, whose value does not matter. Node 0 is the ground.
    #[pyfunction]
    fn simulate(
        parts: Vec<(String, usize, usize, f64)>,
        duration: f64,
        steps: usize,
    ) -> PyResult<Vec<Vec<f64>>> {
        require(
            duration > 0.0 && steps > 0,
            "duration and steps must be positive",
        )?;
        let parts: PyResult<_> = parts.iter().map(part).collect();
        let mut circuit = Circuit::new(parts?).map_err(invalid)?;
        let step = |_| {
            circuit.step(duration / steps as f64, Rule::Trapezoidal)?;
            Ok(voltages(&circuit))
        };
        let result: Result<_, algorithms::circuits::nodal::CircuitError> =
            (0..steps).map(step).collect();
        result.map_err(invalid)
    }

    /// The voltages of all nodes when nothing changes any more. The parts are those of `simulate`.
    #[pyfunction]
    fn settle(parts: Vec<(String, usize, usize, f64)>) -> PyResult<Vec<f64>> {
        let parts: PyResult<_> = parts.iter().map(part).collect();
        let mut circuit = Circuit::new(parts?).map_err(invalid)?;
        circuit.settle().map_err(invalid)?;
        Ok(voltages(&circuit))
    }

    /// With the ground, which is always 0.
    fn voltages(circuit: &Circuit) -> Vec<f64> {
        let nodes = 0..=circuit.nodes();
        nodes.map(|node| circuit.voltage(node)).collect()
    }

    fn part((kind, a, b, value): &(String, usize, usize, f64)) -> PyResult<Part> {
        let kind = match kind.as_str() {
            "R" => Kind::Resistor(*value),
            "C" => Kind::Capacitor(*value),
            "L" => Kind::Inductor(*value),
            "V" => Kind::Voltage(Wave::Steady(*value)),
            "I" => Kind::Current(*value),
            "D" => Kind::Diode,
            _ => return Err(invalid(format!("unknown kind of part: {kind}"))),
        };
        Ok(Part::new(kind, *a, *b))
    }
}
