//! The format `dimension.ecs/v1`: the tables of a world as JSON.

use super::table::{Column, ComponentType, Field, Kind, Table};
use super::world::{Entity, Slot, World};
use crate::ExchangeError;
use crate::error::file;
use crate::gltf::{number, numbers};
use parse::json::{Map, Value, json};
use std::fmt::Write;

pub const FORMAT: &str = "dimension.ecs/v1";
/// Entities of a file have numbers below this one, so that a short file cannot ask for a lot of
/// memory.
pub const MOST_ENTITIES: u32 = 1 << 20;

impl World {
    /// Writes components, tables and resources. Empty tables and generations stay out, because
    /// nobody outside of the file can know an entity in it.
    pub fn to_json(&self) -> String {
        let components = self.components.iter().map(|component| {
            let fields = component.fields.iter();
            let field = |f: &Field| json!({ "name": f.name, "type": f.kind.name() });
            json!({ "name": component.name, "fields": fields.map(field).collect::<Vec<_>>() })
        });
        let tables = self
            .tables
            .iter()
            .filter(|table| !table.entities.is_empty());
        let mut file = Map::new();
        file.insert("format".into(), FORMAT.into());
        file.insert("components".into(), components.collect());
        file.insert("archetypes".into(), tables.map(write_table).collect());
        file.insert("resources".into(), self.resources.clone().into());
        // The map sorts its names, and the file should start with its format.
        let mut out = String::from("{");
        for (i, name) in ["format", "components", "archetypes", "resources"]
            .iter()
            .enumerate()
        {
            let _ = write!(out, "{}\n  \"{name}\": ", if i == 0 { "" } else { "," });
            show(&file[*name], 1, &mut out);
        }
        out.push_str("\n}\n");
        out
    }

    /// Reads what [`World::to_json`] wrote. Unknown components are fine if the file describes them.
    pub fn from_json(text: &str) -> Result<Self, ExchangeError> {
        let json: Value =
            parse::json::from_str(text).map_err(|e| ExchangeError::File(e.to_string()))?;
        match json["format"].as_str() {
            Some(FORMAT) => {}
            Some(other) => return file(format!("the format is “{other}” and not “{FORMAT}”")),
            None => return file(format!("the format “{FORMAT}” is missing")),
        }
        let mut world = Self::new();
        for component in list(&json, "components")? {
            world.register(read_component(component)?)?;
        }
        for table in list(&json, "archetypes")? {
            world.read_table(table)?;
        }
        let known = |entity: &Entity| world.at(entity.index).is_some();
        for table in &world.tables {
            for (_, column) in table.parts.iter().flat_map(|part| &part.fields) {
                let Column::Entities(entities) = column else {
                    continue;
                };
                if let Some(lost) = entities.iter().find(|entity| !known(entity)) {
                    return file(format!("entity {} is needed but missing", lost.index));
                }
            }
        }
        for (index, slot) in world.slots.iter().enumerate().rev() {
            if slot.place.is_none() {
                world.free.push(index as u32);
            }
        }
        match &json["resources"] {
            Value::Null => {}
            Value::Object(resources) => world.resources = resources.clone(),
            _ => return file("the resources are not an object"),
        }
        Ok(world)
    }

    fn read_table(&mut self, json: &Value) -> Result<(), ExchangeError> {
        let mut names = Vec::new();
        for name in list(json, "components")? {
            match name.as_str() {
                Some(name) if self.component(name).is_none() => {
                    return file(format!("an archetype has the unknown component “{name}”"));
                }
                Some(name) if !names.contains(&name) => names.push(name),
                _ => return file("the components of an archetype are not a list of names"),
            }
        }
        let order = |name: &&str| self.components.iter().position(|c| c.name == *name);
        names.sort_by_key(order);
        let entities: Vec<Entity> = list(json, "entities")?
            .iter()
            .map(|id| read_entity(id).ok_or("an entity is not a number below 1048576"))
            .collect::<Result<_, _>>()
            .or_else(file)?;

        let at = self.table(&names);
        let columns = &json["columns"];
        if let Some(extra) = columns
            .as_object()
            .into_iter()
            .flat_map(Map::keys)
            .find(|name| !names.contains(&name.as_str()))
        {
            return file(format!(
                "the archetype has columns of “{extra}”, but not the component"
            ));
        }
        for (part, name) in names.iter().enumerate() {
            let fields = self.component(name).map_or(&[][..], |c| &c.fields).to_vec();
            for (i, field) in fields.iter().enumerate() {
                let values = &columns[*name][field.name.as_str()];
                let column = read_column(field.kind, values, entities.len()).map_err(|why| {
                    ExchangeError::File(format!("the column “{name}.{}” {why}", field.name))
                })?;
                self.tables[at].parts[part].fields[i].1.append(column);
            }
        }
        for entity in entities {
            let index = entity.index as usize;
            if index >= self.slots.len() {
                let empty = Slot {
                    generation: 0,
                    place: None,
                };
                self.slots.resize(index + 1, empty);
            }
            let table = &mut self.tables[at].entities;
            if self.slots[index].place.replace((at, table.len())).is_some() {
                return file(format!("entity {index} appears twice"));
            }
            table.push(entity);
        }
        Ok(())
    }
}

/// A list inside of an object.
pub(super) fn list<'a>(json: &'a Value, name: &str) -> Result<&'a [Value], ExchangeError> {
    match json[name].as_array() {
        Some(list) => Ok(list),
        None => file(format!("the list “{name}” is missing")),
    }
}

fn read_component(json: &Value) -> Result<ComponentType, ExchangeError> {
    let Some(name) = json["name"].as_str() else {
        return file("a component has no name");
    };
    let mut fields = Vec::new();
    for field in list(json, "fields")? {
        let kind = field["type"].as_str().and_then(Kind::from_name);
        let Some((field, kind)) = field["name"].as_str().zip(kind) else {
            return file(format!(
                "a field of “{name}” has no name or an unknown type"
            ));
        };
        fields.push(Field {
            name: field.into(),
            kind,
        });
    }
    Ok(ComponentType {
        name: name.into(),
        fields,
    })
}

fn read_entity(json: &Value) -> Option<Entity> {
    let index = u32::try_from(json.as_u64()?).ok()?;
    (index < MOST_ENTITIES).then_some(Entity {
        index,
        generation: 0,
    })
}

pub(super) fn read_number(json: &Value) -> Option<f32> {
    let number = json.as_f64()? as f32;
    number.is_finite().then_some(number)
}

fn read_column(kind: Kind, json: &Value, rows: usize) -> Result<Column, String> {
    let Some(values) = json.as_array() else {
        return Err("is missing".into());
    };
    let expected = rows * kind.width();
    if values.len() != expected {
        return Err(format!("has {} values instead of {expected}", values.len()));
    }
    let text = |json: &Value| json.as_str().map(str::to_owned);
    let texts = |json: &Value| json.as_array()?.iter().map(text).collect();
    let column = match kind {
        Kind::F32 | Kind::F32x2 | Kind::F32x3 | Kind::F32x4 => {
            let data: Option<_> = values.iter().map(read_number).collect();
            let width = kind.width();
            data.map(|data| Column::Floats { width, data })
        }
        Kind::U32 => {
            let number = |json: &Value| u32::try_from(json.as_u64()?).ok();
            values
                .iter()
                .map(number)
                .collect::<Option<_>>()
                .map(Column::Numbers)
        }
        Kind::Bool => values
            .iter()
            .map(Value::as_bool)
            .collect::<Option<_>>()
            .map(Column::Flags),
        Kind::Text => values
            .iter()
            .map(text)
            .collect::<Option<_>>()
            .map(Column::Texts),
        Kind::TextList => values
            .iter()
            .map(texts)
            .collect::<Option<_>>()
            .map(Column::Lists),
        Kind::Entity => values
            .iter()
            .map(read_entity)
            .collect::<Option<_>>()
            .map(Column::Entities),
    };
    column.ok_or_else(|| format!("has a value that is not a {}", kind.name()))
}

fn write_table(table: &Table) -> Value {
    let mut columns = Map::new();
    for part in table.parts() {
        let mut fields = Map::new();
        for (name, column) in &part.fields {
            let values = match column {
                Column::Floats { data, .. } => numbers(data),
                Column::Numbers(data) => json!(data),
                Column::Flags(data) => json!(data),
                Column::Texts(data) => json!(data),
                Column::Lists(data) => json!(data),
                Column::Entities(data) => data.iter().map(|entity| entity.index).collect(),
            };
            fields.insert(name.clone(), values);
        }
        if !fields.is_empty() {
            columns.insert(part.component.clone(), fields.into());
        }
    }
    let names: Vec<&str> = table
        .parts()
        .iter()
        .map(|part| part.component.as_str())
        .collect();
    let entities: Vec<u32> = table.entities().iter().map(|entity| entity.index).collect();
    json!({ "components": names, "entities": entities, "columns": columns })
}

/// Writes JSON for people: one line for each short part and for each list of numbers or texts.
fn show(value: &Value, depth: usize, out: &mut String) {
    const LINE: usize = 90;
    let plain = |value: &Value| match value {
        Value::Array(list) => list.iter().all(|x| !x.is_object() && !x.is_array()),
        Value::Object(map) => map.is_empty(),
        _ => true,
    };
    // Only what may be short is worth writing twice.
    let short = |value: &Value| match value {
        Value::Array(list) => list.len() < 8,
        Value::Object(map) => map.len() < 8 && map.values().all(plain),
        _ => true,
    };
    if plain(value) || short(value) {
        let mut line = String::new();
        one_line(value, &mut line);
        if plain(value) || line.len() + 2 * depth <= LINE {
            out.push_str(&line);
            return;
        }
    }
    let (open, close, count) = match value {
        Value::Array(list) => ('[', ']', list.len()),
        Value::Object(map) => ('{', '}', map.len()),
        _ => return,
    };
    out.push(open);
    for i in 0..count {
        let _ = write!(
            out,
            "{}\n{:2$}",
            if i == 0 { "" } else { "," },
            "",
            2 * depth + 2
        );
        match value {
            Value::Array(list) => show(&list[i], depth + 1, out),
            Value::Object(map) => {
                if let Some((name, value)) = map.iter().nth(i) {
                    let _ = write!(out, "{}: ", Value::from(name.as_str()));
                    show(value, depth + 1, out);
                }
            }
            _ => {}
        }
    }
    let _ = write!(out, "\n{:1$}{close}", "", 2 * depth);
}

fn one_line(value: &Value, out: &mut String) {
    let comma = |i: usize| if i == 0 { "" } else { ", " };
    match value {
        Value::Array(list) => {
            out.push('[');
            for (i, value) in list.iter().enumerate() {
                out.push_str(comma(i));
                one_line(value, out);
            }
            out.push(']');
        }
        Value::Object(map) if map.is_empty() => out.push_str("{}"),
        Value::Object(map) => {
            out.push_str("{ ");
            for (i, (name, value)) in map.iter().enumerate() {
                let _ = write!(out, "{}{}: ", comma(i), Value::from(name.as_str()));
                one_line(value, out);
            }
            out.push_str(" }");
        }
        value => _ = write!(out, "{value}"),
    }
}

/// Fields of an object as numbers.
pub(super) fn vector<const N: usize>(json: &Value) -> Option<[f32; N]> {
    let list = json.as_array().filter(|list| list.len() == N)?;
    let mut out = [0.0; N];
    for (x, json) in out.iter_mut().zip(list) {
        *x = read_number(json)?;
    }
    Some(out)
}

pub(super) fn float(x: f32) -> Value {
    number(x)
}
