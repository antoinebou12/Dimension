//! The Python module `dimension`.
//!
//! One file per topic, and no algorithms here: each function checks its input, calls the crate
//! `algorithms`, `mathlib` or `geometry`, and hands the result back as numbers, lists and tuples.

mod circuits;
mod convert;
mod fields;
mod images;
mod language;
mod learning;
mod linear;
mod mechanics;
mod meshes;
mod more_statistic;
mod networks;
mod numerical;
mod rendering;
mod simulation;
mod sound;
mod structures;

use pyo3::prelude::*;

/// Classic engineering algorithms and linear algebra, written in Rust.
///
/// Numbers go in as lists or as arrays of NumPy, and come back as lists and tuples. Wrong input
/// raises a ValueError. Each algorithm has a page with a demo on the website of the project.
#[pymodule]
mod dimension {
    use super::*;

    #[pymodule_export]
    use circuits::circuits;
    #[pymodule_export]
    use fields::fields;
    #[pymodule_export]
    use images::images;
    #[pymodule_export]
    use language::language;
    #[pymodule_export]
    use learning::learning;
    #[pymodule_export]
    use linear::linear;
    #[pymodule_export]
    use mechanics::mechanics;
    #[pymodule_export]
    use meshes::meshes;
    #[pymodule_export]
    use more_statistic::more_statistic;
    #[pymodule_export]
    use networks::networks;
    #[pymodule_export]
    use numerical::numerical;
    #[pymodule_export]
    use rendering::rendering;
    #[pymodule_export]
    use simulation::simulation;
    #[pymodule_export]
    use sound::sound;
    #[pymodule_export]
    use structures::structures;

    /// Makes `from dimension.linear import solve` work. Python looks for a folder with this name
    /// otherwise.
    #[pymodule_init]
    fn init(module: &Bound<'_, PyModule>) -> PyResult<()> {
        let loaded = module.py().import("sys")?.getattr("modules")?;
        for (_, value) in module.dict() {
            if let Ok(topic) = value.cast::<PyModule>() {
                loaded.set_item(format!("dimension.{}", topic.name()?), topic)?;
            }
        }
        Ok(())
    }
}
