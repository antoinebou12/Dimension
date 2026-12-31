//! Simulation: springs, cloth, joints, water and smoke. One file for each page.

mod balloon;
mod burning;
mod cellular;
mod cloth;
mod damping;
mod firm_water;
mod flip;
mod flip3;
mod fluid;
mod height_field;
mod impact;
mod joints;
mod methods;
mod mpm;
mod mpm3;
mod mud;
mod particles;
mod rod;
mod rope;
mod sand_map;
mod shallow_water;
mod shell;
mod skinning;
mod skinning_ways;
mod springs;
mod tearing;
mod trampoline;
mod verlet;
mod viscosity;
mod weather;
mod wet_cloth;
mod wildfire;
mod wind_tunnel;

/// Answers with an error if a number from the page is outside of what the simulation can handle.
fn check(name: &str, value: f64, range: std::ops::RangeInclusive<f64>) -> Result<f64, String> {
    if range.contains(&value) {
        Ok(value)
    } else {
        let (low, high) = range.into_inner();
        Err(format!(
            "{name} must be from {low} to {high}, but it is {value}"
        ))
    }
}

/// Answers with an error if there is no item with this number.
fn check_index(name: &str, index: usize, count: usize) -> Result<usize, String> {
    if index < count {
        Ok(index)
    } else {
        Err(format!("there is no {name} {index}, only {count}"))
    }
}
