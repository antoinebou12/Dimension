//! Scenes as files. A [`Stage`] becomes glTF, USD, OBJ, STL or a table of entities, and
//! glTF, USD and the tables become a [`Stage`] again.

#![forbid(unsafe_code)]

pub mod base64;
mod check;
mod csv;
mod deflate;
pub mod ecs;
mod error;
mod exr;
mod gltf;
mod gltf_read;
mod keys;
mod obj;
mod png;
mod pose;
pub mod stage;
mod stl;
mod usd;
mod usda_read;
mod zip;

pub use check::check;
pub use csv::write_csv;
pub use deflate::deflate;
pub use error::ExchangeError;
pub use exr::{Layer, encode_exr, encode_exr_layers};
pub use gltf::{MOST_SHAPES, write_glb};
pub use gltf_read::read_glb;
pub use obj::write_obj_zip;
pub use png::{AnimatedPng, decode_png, encode_png};
pub use stage::Stage;
pub use stl::write_stl;
pub use usd::{usd_pictures, write_usda, write_usdz};
pub use usda_read::read_usda;
pub use zip::{zip, zip_aligned};
