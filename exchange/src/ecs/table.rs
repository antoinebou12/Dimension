//! Columns of values with one type, and the tables that they form.

use super::Entity;

/// The type of a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    F32,
    F32x2,
    F32x3,
    F32x4,
    U32,
    Bool,
    Text,
    TextList,
    Entity,
}

impl Kind {
    pub const ALL: [Self; 9] = [
        Self::F32,
        Self::F32x2,
        Self::F32x3,
        Self::F32x4,
        Self::U32,
        Self::Bool,
        Self::Text,
        Self::TextList,
        Self::Entity,
    ];

    /// The name in the file.
    pub fn name(self) -> &'static str {
        match self {
            Self::F32 => "f32",
            Self::F32x2 => "f32x2",
            Self::F32x3 => "f32x3",
            Self::F32x4 => "f32x4",
            Self::U32 => "u32",
            Self::Bool => "bool",
            Self::Text => "str",
            Self::TextList => "str[]",
            Self::Entity => "entity",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// How many entries of a column belong to one row.
    pub fn width(self) -> usize {
        match self {
            Self::F32x2 => 2,
            Self::F32x3 => 3,
            Self::F32x4 => 4,
            _ => 1,
        }
    }

    /// A value to start with: zero, nothing, or no text. There is no such entity.
    pub fn zero(self) -> Option<Cell> {
        Some(match self {
            Self::F32 => Cell::F32(0.0),
            Self::F32x2 => Cell::F32x2([0.0; 2]),
            Self::F32x3 => Cell::F32x3([0.0; 3]),
            Self::F32x4 => Cell::F32x4([0.0; 4]),
            Self::U32 => Cell::U32(0),
            Self::Bool => Cell::Bool(false),
            Self::Text => Cell::Text(String::new()),
            Self::TextList => Cell::TextList(Vec::new()),
            Self::Entity => return None,
        })
    }
}

/// One value of one entity.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    F32(f32),
    F32x2([f32; 2]),
    F32x3([f32; 3]),
    F32x4([f32; 4]),
    U32(u32),
    Bool(bool),
    Text(String),
    TextList(Vec<String>),
    Entity(Entity),
}

impl Cell {
    pub fn kind(&self) -> Kind {
        match self {
            Self::F32(_) => Kind::F32,
            Self::F32x2(_) => Kind::F32x2,
            Self::F32x3(_) => Kind::F32x3,
            Self::F32x4(_) => Kind::F32x4,
            Self::U32(_) => Kind::U32,
            Self::Bool(_) => Kind::Bool,
            Self::Text(_) => Kind::Text,
            Self::TextList(_) => Kind::TextList,
            Self::Entity(_) => Kind::Entity,
        }
    }
}

/// A field of a component.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub kind: Kind,
}

/// Name and fields of a component. Without fields, it is a mark that an entity has or has not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentType {
    pub name: String,
    pub fields: Vec<Field>,
}

/// All values of one field in one table. Vectors are flat: `x0, y0, z0, x1, y1, z1, …`
#[derive(Clone, Debug, PartialEq)]
pub enum Column {
    Floats { width: usize, data: Vec<f32> },
    Numbers(Vec<u32>),
    Flags(Vec<bool>),
    Texts(Vec<String>),
    Lists(Vec<Vec<String>>),
    Entities(Vec<Entity>),
}

impl Column {
    pub(super) fn new(kind: Kind) -> Self {
        match kind {
            Kind::F32 | Kind::F32x2 | Kind::F32x3 | Kind::F32x4 => Self::Floats {
                width: kind.width(),
                data: Vec::new(),
            },
            Kind::U32 => Self::Numbers(Vec::new()),
            Kind::Bool => Self::Flags(Vec::new()),
            Kind::Text => Self::Texts(Vec::new()),
            Kind::TextList => Self::Lists(Vec::new()),
            Kind::Entity => Self::Entities(Vec::new()),
        }
    }

    pub(super) fn append(&mut self, other: Self) {
        match (self, other) {
            (Self::Floats { data, .. }, Self::Floats { data: more, .. }) => data.extend(more),
            (Self::Numbers(data), Self::Numbers(more)) => data.extend(more),
            (Self::Flags(data), Self::Flags(more)) => data.extend(more),
            (Self::Texts(data), Self::Texts(more)) => data.extend(more),
            (Self::Lists(data), Self::Lists(more)) => data.extend(more),
            (Self::Entities(data), Self::Entities(more)) => data.extend(more),
            _ => unreachable!("the world checks the kind of every value"),
        }
    }

    pub(super) fn push(&mut self, cell: Cell) {
        match (self, cell) {
            (Self::Floats { data, .. }, Cell::F32(x)) => data.push(x),
            (Self::Floats { data, .. }, Cell::F32x2(x)) => data.extend(x),
            (Self::Floats { data, .. }, Cell::F32x3(x)) => data.extend(x),
            (Self::Floats { data, .. }, Cell::F32x4(x)) => data.extend(x),
            (Self::Numbers(data), Cell::U32(x)) => data.push(x),
            (Self::Flags(data), Cell::Bool(x)) => data.push(x),
            (Self::Texts(data), Cell::Text(x)) => data.push(x),
            (Self::Lists(data), Cell::TextList(x)) => data.push(x),
            (Self::Entities(data), Cell::Entity(x)) => data.push(x),
            _ => unreachable!("the world checks the kind of every value"),
        }
    }

    /// The value in a row. The row has to exist.
    pub fn cell(&self, row: usize) -> Cell {
        match self {
            Self::Floats { width, data } => match data[row * width..(row + 1) * width] {
                [x] => Cell::F32(x),
                [x, y] => Cell::F32x2([x, y]),
                [x, y, z] => Cell::F32x3([x, y, z]),
                [x, y, z, w] => Cell::F32x4([x, y, z, w]),
                _ => unreachable!("vectors have 4 numbers at most"),
            },
            Self::Numbers(data) => Cell::U32(data[row]),
            Self::Flags(data) => Cell::Bool(data[row]),
            Self::Texts(data) => Cell::Text(data[row].clone()),
            Self::Lists(data) => Cell::TextList(data[row].clone()),
            Self::Entities(data) => Cell::Entity(data[row]),
        }
    }

    /// Takes a row out and puts the last row into the gap.
    pub(super) fn swap_remove(&mut self, row: usize) -> Cell {
        match self {
            Self::Floats { width, data } => {
                let width = *width;
                let last = data.len() - width;
                for k in 0..width {
                    data.swap(row * width + k, last + k);
                }
                let cell = Self::Floats {
                    width,
                    data: data.split_off(last),
                };
                cell.cell(0)
            }
            Self::Numbers(data) => Cell::U32(data.swap_remove(row)),
            Self::Flags(data) => Cell::Bool(data.swap_remove(row)),
            Self::Texts(data) => Cell::Text(data.swap_remove(row)),
            Self::Lists(data) => Cell::TextList(data.swap_remove(row)),
            Self::Entities(data) => Cell::Entity(data.swap_remove(row)),
        }
    }
}

/// The columns of one component in a table.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub component: String,
    /// Names and values of the fields.
    pub fields: Vec<(String, Column)>,
}

impl Part {
    pub(super) fn new(component: &ComponentType) -> Self {
        let fields = component.fields.iter();
        Self {
            component: component.name.clone(),
            fields: fields
                .map(|f| (f.name.clone(), Column::new(f.kind)))
                .collect(),
        }
    }

    pub(super) fn cells(&self, row: usize) -> Vec<Cell> {
        self.fields
            .iter()
            .map(|(_, column)| column.cell(row))
            .collect()
    }
}

/// An archetype: all entities with the same components, one in each row.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub(super) entities: Vec<Entity>,
    pub(super) parts: Vec<Part>,
}

impl Table {
    pub fn entities(&self) -> &[Entity] {
        &self.entities
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub fn has(&self, component: &str) -> bool {
        self.parts.iter().any(|part| part.component == component)
    }

    /// The values of one field for all rows.
    pub fn column(&self, component: &str, field: &str) -> Option<&Column> {
        let part = self.parts.iter().find(|part| part.component == component)?;
        let (_, column) = part.fields.iter().find(|(name, _)| name == field)?;
        Some(column)
    }

    /// Two columns of numbers from different components: the first one to read, the second one to
    /// change. Most systems need just that.
    pub fn read_write(
        &mut self,
        read: (&str, &str),
        write: (&str, &str),
    ) -> Option<(&[f32], &mut [f32])> {
        let place = |name| self.parts.iter().position(|part| part.component == name);
        let places = [place(read.0)?, place(write.0)?];
        let [from, to] = self.parts.get_disjoint_mut(places).ok()?;
        let from = from.fields.iter().find(|(name, _)| name == read.1)?;
        let to = to.fields.iter_mut().find(|(name, _)| name == write.1)?;
        match (&from.1, &mut to.1) {
            (Column::Floats { data: from, .. }, Column::Floats { data: to, .. }) => {
                Some((from, to))
            }
            _ => None,
        }
    }
}
