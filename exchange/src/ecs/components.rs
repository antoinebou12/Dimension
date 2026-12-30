//! The components of a scene.

use super::Entity;
use super::table::{Cell, ComponentType, Field, Kind};

/// A component with a Rust type.
pub trait Component: Sized {
    const NAME: &'static str;

    fn describe() -> ComponentType;
    fn into_cells(self) -> Vec<Cell>;
    fn from_cells(cells: Vec<Cell>) -> Option<Self>;
}

trait FieldValue: Sized {
    const KIND: Kind;

    fn into_cell(self) -> Cell;
    fn from_cell(cell: Cell) -> Option<Self>;
}

macro_rules! field_value {
    ($($type:ty => $kind:ident),*) => {$(
        impl FieldValue for $type {
            const KIND: Kind = Kind::$kind;

            fn into_cell(self) -> Cell {
                Cell::$kind(self)
            }

            fn from_cell(cell: Cell) -> Option<Self> {
                match cell {
                    Cell::$kind(value) => Some(value),
                    _ => None,
                }
            }
        }
    )*};
}

field_value!(
    f32 => F32, [f32; 2] => F32x2, [f32; 3] => F32x3, [f32; 4] => F32x4, u32 => U32,
    bool => Bool, String => Text, Vec<String> => TextList, Entity => Entity
);

macro_rules! component {
    ($(#[$doc:meta])* $name:ident { $($(#[$note:meta])* $field:ident: $type:ty),* }) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name {
            $($(#[$note])* pub $field: $type),*
        }

        impl Component for $name {
            const NAME: &'static str = stringify!($name);

            fn describe() -> ComponentType {
                let fields = [$((stringify!($field), <$type>::KIND)),*];
                let fields: Vec<(&str, Kind)> = fields.into();
                let field = |(name, kind): (&str, Kind)| Field { name: name.into(), kind };
                ComponentType {
                    name: Self::NAME.into(),
                    fields: fields.into_iter().map(field).collect(),
                }
            }

            fn into_cells(self) -> Vec<Cell> {
                vec![$(self.$field.into_cell()),*]
            }

            fn from_cells(cells: Vec<Cell>) -> Option<Self> {
                let mut cells = cells.into_iter();
                let value = Self { $($field: <$type>::from_cell(cells.next()?)?),* };
                cells.next().is_none().then_some(value)
            }
        }
    };
}

component!(
    /// What people call the entity.
    Name { value: String }
);
component!(
    /// The entity that this one moves along with.
    Parent { entity: Entity }
);
component!(
    /// Place in the parent, or in the world without one. The rotation is `[x, y, z, w]`.
    Transform {
        translation: [f32; 3],
        rotation: [f32; 4],
        scale: [f32; 3]
    }
);
component!(
    /// Number of a mesh in the resource `meshes`.
    Mesh { index: u32 }
);
component!(
    /// Number of a material in the resource `materials`.
    Material { index: u32 }
);
component!(
    /// `sun`, `point` or `spot`. It shines along -Z.
    Light {
        kind: String,
        color: [f32; 3],
        intensity: f32,
        range: f32,
        /// Inner and outer half angle of a spot in radians.
        cone: [f32; 2]
    }
);
component!(
    /// A body of the physics. It moves if it is dynamic.
    RigidBody {
        dynamic: bool,
        mass: f32
    }
);
component!(
    /// The shape for contacts.
    Collider {
        /// `plane`, `box`, `sphere`, `capsule`, `hull`, `soft` or `fluid`.
        shape: String,
        /// Half the edges of a box. For a ball the radius, for a capsule radius and half height.
        size: [f32; 3],
        friction: f32,
        restitution: f32
    }
);
component!(
    /// Meters per second.
    Velocity { linear: [f32; 3] }
);
component!(
    /// A mark without data: the entity is drawn.
    Visible {}
);
component!(
    /// Words to find the entity again.
    Tags { values: Vec<String> }
);

/// All components of a scene, in the order of the file.
pub(super) fn all() -> [ComponentType; 11] {
    [
        Name::describe(),
        Parent::describe(),
        Transform::describe(),
        Mesh::describe(),
        Material::describe(),
        Light::describe(),
        RigidBody::describe(),
        Collider::describe(),
        Velocity::describe(),
        Visible::describe(),
        Tags::describe(),
    ]
}
