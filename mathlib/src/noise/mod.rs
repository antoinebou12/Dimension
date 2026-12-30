//! Noise functions for heightmaps and procedural generation.
//!
//! - **Sin/wave**: deterministic sinusoidal wave (`wave_2d`, `wave_2d_params`).
//! - **Perlin**: 2D Perlin gradient noise (`perlin_2d`).
//! - **FBM**: fractional Brownian motion over any 2D noise (`fbm_2d`).
//! - **Height map**: a table of heights as triangles, with normals, light and contour lines (`HeightMap`).
//!
//! `perlin_2d_steps` and `fbm_2d_parts` show how a value comes about.

pub mod fbm;
pub mod height_map;
pub mod perlin;
pub mod sin;

pub use fbm::{Octave, fbm_2d, fbm_2d_parts, octaves};
pub use height_map::HeightMap;
pub use perlin::{PerlinSteps, perlin_2d, perlin_2d_steps, perlin_arrow, perlin_fade};
pub use sin::{wave_2d, wave_2d_params};
