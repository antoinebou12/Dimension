//! Robots: how to describe them, how they move, how to simulate them, and how they find a way.

pub mod chain;
pub mod dynamics;
pub mod manipulability;
pub mod parallel;
pub mod planning;
pub mod pose;
pub mod redundancy;
pub mod sim_to_real;
pub mod simulator;
pub mod slam;
pub mod urdf;
pub mod workspace;
pub mod xml;

/// Robots to start with, as URDF files.
pub mod models {
    /// An arm with a waist, a shoulder and an elbow. It reaches 0.7 m from its shoulder.
    pub const ARM: &str = include_str!("models/arm.urdf");
    /// A hand with two fingers that slide apart.
    pub const GRIPPER: &str = include_str!("models/gripper.urdf");
    /// Four wheels, and a camera on a mast.
    pub const ROVER: &str = include_str!("models/rover.urdf");
}
