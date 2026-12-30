//! A scene as entities and components, in tables.
//!
//! An entity is only a number. Its data are components, such as a place or a velocity. All entities
//! with the same set of components share one table, their archetype, with one column for each field.
//! So a loop over places and velocities reads two short lists and nothing else. If an entity gets or
//! loses a component, its row moves to another table.
//!
//! The file format `dimension.ecs/v1` stores the same tables as JSON, see `docs/ecs-format.md`.

mod components;
mod json;
mod resources;
mod scene;
mod table;
mod world;

pub use components::{
    Collider, Component, Light, Material, Mesh, Name, Parent, RigidBody, Tags, Transform, Velocity,
    Visible,
};
pub use json::{FORMAT, MOST_ENTITIES};
pub use table::{Cell, Column, ComponentType, Field, Kind, Part, Table};
pub use world::{Entity, World};
