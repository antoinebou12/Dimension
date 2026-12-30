//! Entities in tables, the file of them, and two ways to put them in memory.

use super::{unknown, within};
use algorithms::structures::cache::Cache;
use exchange::ExchangeError;
use exchange::ecs::{
    Collider, Entity, Light, Name, Parent, RigidBody, Tags, Transform, Velocity, Visible, World,
};
use wasm_bindgen::prelude::*;

/// Bytes of a line, which has 16 numbers.
const LINE: usize = 64;
/// How many numbers of 4 bytes an object has in each field: translation, rotation, scale, velocity,
/// mesh, material and mass.
const FIELDS: [usize; 7] = [3, 4, 3, 3, 1, 1, 1];
const TRANSLATION: usize = 0;
const VELOCITY: usize = 3;

fn text(error: ExchangeError) -> String {
    error.to_string()
}

fn at(translation: [f32; 3]) -> Transform {
    Transform {
        translation,
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
    }
}

/// A small world, or one from a file.
#[wasm_bindgen]
pub struct EntityWorld {
    world: World,
}

#[wasm_bindgen]
impl EntityWorld {
    /// A street with a cart, a ball, a bird and a lamp.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<Self, String> {
        let mut world = World::new();
        Self::fill(&mut world).map_err(text)?;
        Ok(Self { world })
    }

    fn fill(world: &mut World) -> Result<(), ExchangeError> {
        let mut add = |name: &str, place: [f32; 3], velocity: Option<[f32; 3]>| {
            let entity = world.spawn();
            world.insert(entity, Name { value: name.into() })?;
            world.insert(entity, at(place))?;
            if let Some(linear) = velocity {
                world.insert(entity, Velocity { linear })?;
            }
            Ok::<Entity, ExchangeError>(entity)
        };
        let street = add("Street", [0.0, 0.0, 0.0], None)?;
        let cart = add("Cart", [-4.0, 0.5, 0.0], Some([2.0, 0.0, 0.0]))?;
        let front = add("Front wheel", [0.8, -0.3, 0.0], None)?;
        let back = add("Back wheel", [-0.8, -0.3, 0.0], None)?;
        let ball = add("Ball", [1.0, 6.0, 0.0], Some([0.0, -3.0, 0.0]))?;
        let bird = add("Bird", [3.0, 5.0, 1.0], Some([-1.0, 0.5, 0.0]))?;
        let lamp = add("Lamp", [0.0, 4.0, 2.0], None)?;
        for wheel in [front, back] {
            world.insert(wheel, Parent { entity: cart })?;
        }
        for shown in [street, cart, front, back, ball, bird] {
            world.insert(shown, Visible {})?;
        }
        world.insert(lamp, Self::lamp())
    }

    fn lamp() -> Light {
        Light {
            kind: "point".into(),
            color: [1.0, 0.8, 0.5],
            intensity: 40.0,
            range: 20.0,
            cone: [0.0, 0.0],
        }
    }

    /// Reads a file in the format `dimension.ecs/v1`.
    #[wasm_bindgen(js_name = fromJson)]
    pub fn from_json(json: &str) -> Result<Self, String> {
        let world = World::from_json(json).map_err(text)?;
        Ok(Self { world })
    }

    #[wasm_bindgen(js_name = toJson)]
    pub fn to_json(&self) -> String {
        self.world.to_json()
    }

    /// Takes a component away from an entity, or adds it with some values. Returns whether the
    /// entity has it now.
    pub fn toggle(&mut self, entity: u32, component: &str) -> Result<bool, String> {
        let world = &mut self.world;
        let entity = world
            .at(entity)
            .ok_or_else(|| format!("there is no entity {entity}"))?;
        if world.remove(entity, component) {
            return Ok(false);
        }
        let added = match component {
            "Velocity" => world.insert(
                entity,
                Velocity {
                    linear: [0.0, 1.0, 0.0],
                },
            ),
            "Visible" => world.insert(entity, Visible {}),
            "Light" => world.insert(entity, Self::lamp()),
            "RigidBody" => world.insert(
                entity,
                RigidBody {
                    dynamic: true,
                    mass: 1.0,
                },
            ),
            "Collider" => world.insert(
                entity,
                Collider {
                    shape: "box".into(),
                    size: [0.5; 3],
                    friction: 0.5,
                    restitution: 0.1,
                },
            ),
            "Tags" => world.insert(
                entity,
                Tags {
                    values: vec!["toy".into()],
                },
            ),
            _ => return unknown("component", component),
        };
        added.map_err(text)?;
        Ok(true)
    }

    /// Moves every place on with its velocity. Returns how many entities moved.
    pub fn advance(&mut self, seconds: f32) -> usize {
        self.world.advance(seconds)
    }
}

/// Where a number is in memory. `columns` has each field of all entities in one piece, and `objects`
/// has all fields of each entity together.
fn place(columns: bool, entities: usize, entity: usize, field: usize, part: usize) -> usize {
    let before: usize = FIELDS[..field].iter().sum();
    if columns {
        // Each column starts with a new line, as programs usually ask for.
        let lines = |field: usize| (4 * FIELDS[field] * entities).div_ceil(LINE);
        let start: usize = (0..field).map(lines).sum();
        start * LINE / 4 + entity * FIELDS[field] + part
    } else {
        entity * FIELDS.iter().sum::<usize>() + before + part
    }
}

fn is_columns(layout: &str) -> Result<bool, String> {
    match layout {
        "columns" => Ok(true),
        "objects" => Ok(false),
        _ => unknown("layout", layout),
    }
}

/// Place, field and entity of all numbers in memory.
#[wasm_bindgen(js_name = entityMemory)]
pub fn entity_memory(layout: &str, entities: u32) -> Result<Vec<u32>, String> {
    let entities = within("the entities", entities, 1..=64)?;
    let columns = is_columns(layout)?;
    let mut memory = Vec::new();
    for entity in 0..entities {
        for (field, &size) in FIELDS.iter().enumerate() {
            for part in 0..size {
                let place = place(columns, entities, entity, field, part);
                memory.extend([place, field, entity].map(|x| x as u32));
            }
        }
    }
    Ok(memory)
}

/// What the system "move" reads, as three numbers for each read: the place in memory, 1 for a hit in
/// the cache or 0 for a line that has to be loaded, and the entity.
#[wasm_bindgen(js_name = entityReads)]
pub fn entity_reads(layout: &str, entities: u32) -> Result<Vec<u32>, String> {
    let entities = within("the entities", entities, 1..=64)?;
    let columns = is_columns(layout)?;
    let mut cache = Cache::new(64, 8, LINE);
    let mut reads = Vec::new();
    for entity in 0..entities {
        for field in [VELOCITY, TRANSLATION] {
            for part in 0..FIELDS[field] {
                let place = place(columns, entities, entity, field, part);
                let hit = cache.read(4 * place).hit;
                reads.extend([place as u32, u32::from(hit), entity as u32]);
            }
        }
    }
    Ok(reads)
}

/// An entity as one object of 64 bytes.
#[derive(Clone)]
struct Object {
    transform: Transform,
    velocity: [f32; 3],
    #[expect(
        dead_code,
        reason = "it takes room in memory, and the system does not need it"
    )]
    rest: [u32; 3],
}

/// Moves many entities, so that JavaScript can measure the time.
#[wasm_bindgen]
pub struct MoveTimer {
    world: World,
    objects: Vec<Object>,
}

#[wasm_bindgen]
impl MoveTimer {
    #[wasm_bindgen(constructor)]
    pub fn new(layout: &str, entities: u32) -> Result<Self, String> {
        let count = within("the entities", entities, 1..=1 << 18)?;
        let mut world = World::new();
        let mut objects = Vec::new();
        let speed = |i: usize| [0.0, (i % 7) as f32, 1.0];
        if is_columns(layout)? {
            for i in 0..count {
                let entity = world.spawn();
                world
                    .insert(entity, at([i as f32, 0.0, 0.0]))
                    .map_err(text)?;
                let linear = speed(i);
                world.insert(entity, Velocity { linear }).map_err(text)?;
            }
        } else {
            let object = |i: usize| Object {
                transform: at([i as f32, 0.0, 0.0]),
                velocity: speed(i),
                rest: [0; 3],
            };
            objects = (0..count).map(object).collect();
        }
        Ok(Self { world, objects })
    }

    /// Runs the system as often as asked. Returns how many entities moved.
    pub fn run(&mut self, times: u32) -> f64 {
        let seconds = 1e-4;
        let mut moved = 0;
        for _ in 0..times {
            moved += self.world.advance(seconds) + self.objects.len();
            for object in &mut self.objects {
                for (x, v) in object.transform.translation.iter_mut().zip(object.velocity) {
                    *x += seconds * v;
                }
            }
        }
        moved as f64
    }
}
