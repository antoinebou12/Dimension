//! Compact binary format for a [`World`]: the whole tree with the data of each entity.
//!
//! Values stand one after the other, without names. Numbers are little endian. A length and an index
//! take 8 bytes, the kind of an enum 4, and `bool` and `Option` 1. This is the format of bincode 1, so
//! files from older versions still load.

use mathlib::graph::{Node, Tree};
use mathlib::Quat4f;

use crate::error::RenderError;
use crate::scene::{CurvePoint, NodeData, Primitive, Primitive2D, Primitive3D, Transform, World};

/// Saves a world.
///
/// # Examples
///
/// ```
/// use render::{world_from_bytes, world_to_bytes, World};
///
/// let mut world = World::new();
/// let entity = world.spawn(world.root_entity());
/// world.set_color(entity, [1.0, 0.5, 0.0, 1.0]);
///
/// let loaded = world_from_bytes(&world_to_bytes(&world))?;
/// assert_eq!(loaded.get(entity).map(|data| data.color), Some([1.0, 0.5, 0.0, 1.0]));
/// # Ok::<(), render::RenderError>(())
/// ```
#[must_use]
pub fn world_to_bytes(world: &World) -> Vec<u8> {
    let mut out = Vec::new();
    world.tree.nodes.save(&mut out);
    world.tree.root.save(&mut out);
    world.next_id.save(&mut out);
    out
}

/// Loads a world that [`world_to_bytes`] saved.
///
/// # Errors
///
/// If the bytes are damaged, or if the entities do not form a tree.
pub fn world_from_bytes(mut bytes: &[u8]) -> Result<World, RenderError> {
    let nodes: Vec<Node<NodeData>> = Saved::load(&mut bytes)?;
    let root = usize::load(&mut bytes)?;
    let next_id = usize::load(&mut bytes)?;
    if !bytes.is_empty() {
        return Err(damaged("there are bytes after the end"));
    }
    if nodes.get(root).is_none_or(|node| node.parent.is_some()) || next_id != nodes.len() {
        return Err(damaged("the root or the next entity is wrong"));
    }

    // Removed entities have no parent, and may still have children.
    let mut open: Vec<usize> = (0..nodes.len())
        .filter(|&i| nodes[i].parent.is_none())
        .collect();
    let mut seen = vec![false; nodes.len()];
    while let Some(i) = open.pop() {
        let again = std::mem::replace(&mut seen[i], true);
        let fits = |&child: &usize| nodes.get(child).is_some_and(|node| node.parent == Some(i));
        if again || !nodes[i].children.iter().all(fits) {
            return Err(damaged("a child has a different parent"));
        }
        open.extend(&nodes[i].children);
    }
    if seen.contains(&false) {
        return Err(damaged("an entity is not connected to the tree"));
    }
    let tree = Tree { nodes, root };
    Ok(World { tree, next_id })
}

fn damaged(why: &str) -> RenderError {
    RenderError::WorldLoad(why.to_string())
}

trait Saved: Sized {
    fn save(&self, out: &mut Vec<u8>);
    fn load(bytes: &mut &[u8]) -> Result<Self, RenderError>;
}

macro_rules! numbers {
    ($($type:ty),+) => {$(
        impl Saved for $type {
            fn save(&self, out: &mut Vec<u8>) {
                out.extend(self.to_le_bytes());
            }
            fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
                let (first, rest) = bytes.split_first_chunk().ok_or_else(|| damaged("it ends too early"))?;
                *bytes = rest;
                Ok(Self::from_le_bytes(*first))
            }
        }
    )+};
}

macro_rules! structs {
    ($($name:ident { $($field:ident),+ })+) => {$(
        impl Saved for $name {
            fn save(&self, out: &mut Vec<u8>) {
                $(self.$field.save(out);)+
            }
            fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
                Ok(Self { $($field: Saved::load(bytes)?),+ })
            }
        }
    )+};
}

numbers!(u8, u32, u64, f32);
structs! {
    Quat4f { w, x, y, z }
    Transform { position, rotation, rotation_quat, scale }
    NodeData { transform, primitive, color, material, active }
}

impl Saved for usize {
    fn save(&self, out: &mut Vec<u8>) {
        (*self as u64).save(out);
    }
    fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
        Self::try_from(u64::load(bytes)?).map_err(|_| damaged("a number is too large"))
    }
}

impl Saved for bool {
    fn save(&self, out: &mut Vec<u8>) {
        u8::from(*self).save(out);
    }
    fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
        match u8::load(bytes)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(damaged("a yes or no is neither")),
        }
    }
}

impl<T: Saved> Saved for Option<T> {
    fn save(&self, out: &mut Vec<u8>) {
        self.is_some().save(out);
        if let Some(value) = self {
            value.save(out);
        }
    }
    fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
        bool::load(bytes)?.then(|| T::load(bytes)).transpose()
    }
}

impl<T: Saved> Saved for Vec<T> {
    fn save(&self, out: &mut Vec<u8>) {
        self.len().save(out);
        for item in self {
            item.save(out);
        }
    }
    fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
        // Without a reserve: the length can be wrong, but each item needs bytes.
        let mut items = Self::new();
        for _ in 0..usize::load(bytes)? {
            items.push(T::load(bytes)?);
        }
        Ok(items)
    }
}

impl<T: Saved, const N: usize> Saved for [T; N] {
    fn save(&self, out: &mut Vec<u8>) {
        for item in self {
            item.save(out);
        }
    }
    fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
        let items: Result<Vec<T>, _> = (0..N).map(|_| T::load(bytes)).collect();
        items?
            .try_into()
            .map_err(|_| damaged("a list has the wrong length"))
    }
}

impl Saved for String {
    fn save(&self, out: &mut Vec<u8>) {
        self.len().save(out);
        out.extend(self.as_bytes());
    }
    fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
        Self::from_utf8(Vec::load(bytes)?).map_err(|_| damaged("a name is not UTF-8"))
    }
}

impl Saved for Node<NodeData> {
    fn save(&self, out: &mut Vec<u8>) {
        self.parent.save(out);
        self.children.save(out);
        self.data.save(out);
    }
    fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
        Ok(Self {
            parent: Saved::load(bytes)?,
            children: Saved::load(bytes)?,
            data: Saved::load(bytes)?,
        })
    }
}

impl Saved for CurvePoint {
    fn save(&self, out: &mut Vec<u8>) {
        self.0.save(out);
    }
    fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
        Saved::load(bytes).map(Self)
    }
}

impl Saved for Primitive {
    fn save(&self, out: &mut Vec<u8>) {
        match self {
            Self::TwoD(shape) => {
                0_u32.save(out);
                (*shape as u32).save(out);
            }
            Self::ThreeD(shape) => {
                1_u32.save(out);
                shape.save(out);
            }
        }
    }
    fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
        use Primitive2D as Flat;
        const FLAT: [Flat; 5] = [
            Flat::Quad,
            Flat::Square,
            Flat::Circle,
            Flat::Ellipse,
            Flat::Triangle,
        ];
        match u32::load(bytes)? {
            0 => {
                let shape = FLAT.get(u32::load(bytes)? as usize);
                shape.copied().map(Self::TwoD).ok_or_else(unknown_shape)
            }
            1 => Primitive3D::load(bytes).map(Self::ThreeD),
            _ => Err(unknown_shape()),
        }
    }
}

impl Saved for Primitive3D {
    fn save(&self, out: &mut Vec<u8>) {
        let (kind, points): (u32, &[CurvePoint]) = match self {
            Self::Quad => (0, &[]),
            Self::Triangle => (1, &[]),
            Self::Cube => (2, &[]),
            Self::Tetrahedron => (3, &[]),
            Self::Cylinder => (4, &[]),
            Self::Sphere => (5, &[]),
            Self::Cone => (6, &[]),
            Self::Capsule => (7, &[]),
            Self::LineSegment { start, end } => (8, &[*start, *end]),
            Self::Bezier { control_points } => (9, control_points),
            Self::Hermite { p0, p1, m0, m1 } => (10, &[*p0, *p1, *m0, *m1]),
            Self::BSpline { control_points } => (11, control_points),
            Self::Torus => (12, &[]),
            Self::RoundedCube => (13, &[]),
            Self::Vase => (14, &[]),
            Self::Pawn => (15, &[]),
        };
        kind.save(out);
        for point in points {
            point.save(out);
        }
    }
    fn load(bytes: &mut &[u8]) -> Result<Self, RenderError> {
        Ok(match u32::load(bytes)? {
            0 => Self::Quad,
            1 => Self::Triangle,
            2 => Self::Cube,
            3 => Self::Tetrahedron,
            4 => Self::Cylinder,
            5 => Self::Sphere,
            6 => Self::Cone,
            7 => Self::Capsule,
            8 => {
                let [start, end] = Saved::load(bytes)?;
                Self::LineSegment { start, end }
            }
            9 => Self::Bezier {
                control_points: Saved::load(bytes)?,
            },
            10 => {
                let [p0, p1, m0, m1] = Saved::load(bytes)?;
                Self::Hermite { p0, p1, m0, m1 }
            }
            11 => Self::BSpline {
                control_points: Saved::load(bytes)?,
            },
            12 => Self::Torus,
            13 => Self::RoundedCube,
            14 => Self::Vase,
            15 => Self::Pawn,
            _ => return Err(unknown_shape()),
        })
    }
}

fn unknown_shape() -> RenderError {
    damaged("a shape is not known")
}
