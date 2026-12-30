//! Error types for the render crate.

use std::fmt;

/// Errors that can occur during rendering or engine setup.
#[derive(Debug)]
pub enum RenderError {
    /// wgpu initialization failed.
    WgpuInit(String),
    /// Surface was lost or outdated (e.g. resize).
    SurfaceLost,
    /// The graphics device is gone, for example after a crash of its driver.
    DeviceLost(String),
    /// Pixels could not be read back.
    Readback(String),
    /// The bytes of a saved world are damaged.
    WorldLoad(String),
    /// A picture of the sky is damaged.
    Sky(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WgpuInit(msg) => write!(f, "wgpu init failed: {msg}"),
            Self::SurfaceLost => write!(f, "surface lost or outdated"),
            Self::DeviceLost(msg) => write!(f, "the graphics device was lost: {msg}"),
            Self::Readback(msg) => write!(f, "cannot read the picture: {msg}"),
            Self::WorldLoad(msg) => write!(f, "world load failed: {msg}"),
            Self::Sky(msg) => write!(f, "cannot read the sky: {msg}"),
        }
    }
}

impl std::error::Error for RenderError {}
