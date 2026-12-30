//! The world: which entity is in which row of which table.

use super::components::Component;
use super::table::{Cell, ComponentType, Part, Table};
use crate::ExchangeError;
use crate::error::file;
use serde_json::{Map, Value};

/// A number with a generation. When an entity is gone, a new one may get its number with the next
/// generation, so an old handle never leads to the wrong entity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Entity {
    pub index: u32,
    pub generation: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slot {
    pub generation: u32,
    /// Table and row, if the entity lives.
    pub place: Option<(usize, usize)>,
}

/// All entities, their tables, and data that belong to no entity.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct World {
    pub(super) components: Vec<ComponentType>,
    pub(super) tables: Vec<Table>,
    pub(super) slots: Vec<Slot>,
    pub(super) free: Vec<u32>,
    /// What exists once, such as gravity and the list of meshes.
    pub resources: Map<String, Value>,
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes a component known. The same one again is fine, but not with other fields.
    pub fn register(&mut self, component: ComponentType) -> Result<(), ExchangeError> {
        let name = &component.name;
        if let Some(known) = self.component(name) {
            if *known == component {
                return Ok(());
            }
            return file(format!("the component “{name}” exists with other fields"));
        }
        let unique = |i: usize| {
            let (field, others) = (&component.fields[i].name, &component.fields[..i]);
            !field.is_empty() && others.iter().all(|other| other.name != *field)
        };
        if name.is_empty() || !(0..component.fields.len()).all(unique) {
            return file(format!("the component “{name}” needs names that differ"));
        }
        self.components.push(component);
        Ok(())
    }

    pub fn components(&self) -> &[ComponentType] {
        &self.components
    }

    pub fn component(&self, name: &str) -> Option<&ComponentType> {
        self.components
            .iter()
            .find(|component| component.name == name)
    }

    pub fn tables(&self) -> &[Table] {
        &self.tables
    }

    /// How many entities live.
    pub fn len(&self) -> usize {
        self.tables.iter().map(|table| table.entities.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Table and row of an entity, or nothing if it is gone.
    pub fn place(&self, entity: Entity) -> Option<(usize, usize)> {
        let slot = self.slots.get(entity.index as usize)?;
        slot.place.filter(|_| slot.generation == entity.generation)
    }

    /// The living entity with this number.
    pub fn at(&self, index: u32) -> Option<Entity> {
        let slot = self.slots.get(index as usize)?;
        let generation = slot.generation;
        slot.place.map(|_| Entity { index, generation })
    }

    /// A new entity without components.
    pub fn spawn(&mut self) -> Entity {
        let index = self.free.pop().unwrap_or_else(|| {
            self.slots.push(Slot {
                generation: 0,
                place: None,
            });
            self.slots.len() as u32 - 1
        });
        let generation = self.slots[index as usize].generation;
        let entity = Entity { index, generation };
        self.put(entity, Vec::new());
        entity
    }

    /// Removes an entity with all its components. Returns whether it was there.
    pub fn despawn(&mut self, entity: Entity) -> bool {
        if self.take(entity).is_none() {
            return false;
        }
        let slot = &mut self.slots[entity.index as usize];
        slot.place = None;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(entity.index);
        true
    }

    /// Adds or replaces a component.
    pub fn insert<C: Component>(&mut self, entity: Entity, value: C) -> Result<(), ExchangeError> {
        if self.component(C::NAME).is_none() {
            self.register(C::describe())?;
        }
        self.insert_cells(entity, C::NAME, value.into_cells())
    }

    /// Adds or replaces a component of any type, with one value for each field.
    pub fn insert_cells(
        &mut self,
        entity: Entity,
        name: &str,
        cells: Vec<Cell>,
    ) -> Result<(), ExchangeError> {
        let Some(component) = self.component(name) else {
            return file(format!("there is no component “{name}”"));
        };
        let kinds = component.fields.iter().map(|field| field.kind);
        if !kinds.eq(cells.iter().map(Cell::kind)) {
            return file(format!("these are not the fields of “{name}”"));
        }
        let Some(mut row) = self.take(entity) else {
            return file(format!("entity {} is gone", entity.index));
        };
        match row.iter_mut().find(|(known, _)| known == name) {
            Some((_, old)) => *old = cells,
            None => row.push((name.to_owned(), cells)),
        }
        self.put(entity, row);
        Ok(())
    }

    /// Takes a component away. Returns whether the entity had it.
    pub fn remove(&mut self, entity: Entity, name: &str) -> bool {
        let Some((table, _)) = self.place(entity) else {
            return false;
        };
        if !self.tables[table].has(name) {
            return false;
        }
        if let Some(mut row) = self.take(entity) {
            row.retain(|(known, _)| known != name);
            self.put(entity, row);
        }
        true
    }

    pub fn get<C: Component>(&self, entity: Entity) -> Option<C> {
        C::from_cells(self.cells(entity, C::NAME)?)
    }

    /// The values of a component, in the order of its fields.
    pub fn cells(&self, entity: Entity, name: &str) -> Option<Vec<Cell>> {
        let (table, row) = self.place(entity)?;
        let mut parts = self.tables[table].parts.iter();
        Some(parts.find(|part| part.component == name)?.cells(row))
    }

    /// All tables that have these components, and maybe more.
    pub fn query(&self, names: &[&str]) -> impl Iterator<Item = &Table> {
        let fits = |table: &&Table| names.iter().all(|name| table.has(name));
        self.tables.iter().filter(fits)
    }

    pub fn query_mut(&mut self, names: &[&str]) -> impl Iterator<Item = &mut Table> {
        let fits = |table: &&mut Table| names.iter().all(|name| table.has(name));
        self.tables.iter_mut().filter(fits)
    }

    /// The simplest system of physics: every place moves on with its velocity. Returns how many
    /// entities moved.
    pub fn advance(&mut self, seconds: f32) -> usize {
        let mut count = 0;
        for table in self.query_mut(&["Transform", "Velocity"]) {
            let columns = table.read_write(("Velocity", "linear"), ("Transform", "translation"));
            if let Some((velocities, places)) = columns {
                for (place, velocity) in places.iter_mut().zip(velocities) {
                    *place += velocity * seconds;
                }
                count += table.entities.len();
            }
        }
        count
    }

    /// Takes the row of an entity out of its table. The last row fills the gap.
    fn take(&mut self, entity: Entity) -> Option<Vec<(String, Vec<Cell>)>> {
        let (at, row) = self.place(entity)?;
        let table = &mut self.tables[at];
        let parts = table.parts.iter_mut().map(|part| {
            let columns = part.fields.iter_mut();
            let cells = columns.map(|(_, column)| column.swap_remove(row)).collect();
            (part.component.clone(), cells)
        });
        let cells = parts.collect();
        table.entities.swap_remove(row);
        if let Some(moved) = table.entities.get(row) {
            self.slots[moved.index as usize].place = Some((at, row));
        }
        Some(cells)
    }

    fn put(&mut self, entity: Entity, mut row: Vec<(String, Vec<Cell>)>) {
        let order = |name: &str| self.components.iter().position(|c| c.name == name);
        row.sort_by_key(|(name, _)| order(name));
        let names: Vec<&str> = row.iter().map(|(name, _)| name.as_str()).collect();
        let at = self.table(&names);
        let table = &mut self.tables[at];
        for (part, (_, cells)) in table.parts.iter_mut().zip(row) {
            for ((_, column), cell) in part.fields.iter_mut().zip(cells) {
                column.push(cell);
            }
        }
        table.entities.push(entity);
        let place = Some((at, table.entities.len() - 1));
        self.slots[entity.index as usize].place = place;
    }

    /// The table with exactly these components, which are in the order of `self.components`.
    pub(super) fn table(&mut self, names: &[&str]) -> usize {
        let same = |table: &Table| {
            let parts = table.parts.iter().map(|part| part.component.as_str());
            parts.eq(names.iter().copied())
        };
        if let Some(known) = self.tables.iter().position(same) {
            return known;
        }
        let used = self
            .components
            .iter()
            .filter(|c| names.contains(&c.name.as_str()));
        self.tables.push(Table {
            entities: Vec::new(),
            parts: used.map(Part::new).collect(),
        });
        self.tables.len() - 1
    }
}
