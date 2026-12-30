//! Entity identifier.

/// Entity ID (node index in the world tree).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EntityId(pub usize);
