# The ECS format

`dimension.ecs/v1` is a scene as entities and components, written as JSON. Dimension Studio exports it as `.ecs.json`. The crate `exchange` reads and writes it with `exchange::ecs::World`, and the page [demos/ecs](../demos/wasm-demo/ecs/index.html) shows how it works.

## The idea

- An **entity** is a number. It has no data of its own.
- A **component** is a small set of data, such as a place or a velocity.
- All entities with the same set of components are in one table, their **archetype**. Each field of each component is a column, and each entity is a row.
- A **system** is a loop over some columns. To move everything, it needs `Velocity.linear` and `Transform.translation`. It skips the tables without them, and it never loads names or colors.

If an entity gets or loses a component, its row moves to another table.

## A complete file

A floor, and two bodies that fall. The ball is hidden, so it has no `Visible` and gets a table of its own.

```json
{
  "format": "dimension.ecs/v1",
  "components": [
    { "name": "Name", "fields": [{ "name": "value", "type": "str" }] },
    {
      "name": "Transform",
      "fields": [
        { "name": "translation", "type": "f32x3" },
        { "name": "rotation", "type": "f32x4" },
        { "name": "scale", "type": "f32x3" }
      ]
    },
    { "name": "RigidBody", "fields": [{ "name": "dynamic", "type": "bool" }, { "name": "mass", "type": "f32" }] },
    {
      "name": "Collider",
      "fields": [
        { "name": "shape", "type": "str" },
        { "name": "size", "type": "f32x3" },
        { "name": "friction", "type": "f32" },
        { "name": "restitution", "type": "f32" }
      ]
    },
    { "name": "Velocity", "fields": [{ "name": "linear", "type": "f32x3" }] },
    { "name": "Visible", "fields": [] }
  ],
  "archetypes": [
    {
      "components": ["Name", "Transform", "Collider", "Visible"],
      "entities": [0],
      "columns": {
        "Name": { "value": ["Floor"] },
        "Transform": {
          "translation": [0, 0, 0],
          "rotation": [0, 0, 0, 1],
          "scale": [1, 1, 1]
        },
        "Collider": { "shape": ["plane"], "size": [0, 0, 0], "friction": [0.6], "restitution": [0.1] }
      }
    },
    {
      "components": ["Name", "Transform", "RigidBody", "Collider", "Velocity", "Visible"],
      "entities": [1, 3],
      "columns": {
        "Name": { "value": ["Box", "Barrel"] },
        "Transform": {
          "translation": [0, 2, 0, 1.5, 3, 0],
          "rotation": [0, 0, 0, 1, 0, 0, 0, 1],
          "scale": [1, 1, 1, 1, 1, 1]
        },
        "RigidBody": { "dynamic": [true, true], "mass": [1, 12.5] },
        "Collider": {
          "shape": ["box", "capsule"],
          "size": [0.5, 0.5, 0.5, 0.3, 0.45, 0],
          "friction": [0.5, 0.5],
          "restitution": [0.2, 0]
        },
        "Velocity": { "linear": [0, -1, 0, 0, 0, 0.5] }
      }
    },
    {
      "components": ["Name", "Transform", "RigidBody", "Collider", "Velocity"],
      "entities": [2],
      "columns": {
        "Name": { "value": ["Ball"] },
        "Transform": {
          "translation": [-1, 4, 0],
          "rotation": [0, 0, 0, 1],
          "scale": [1, 1, 1]
        },
        "RigidBody": { "dynamic": [true], "mass": [0.4] },
        "Collider": { "shape": ["sphere"], "size": [0.25, 0, 0], "friction": [0.3], "restitution": [0.8] },
        "Velocity": { "linear": [0, 0, 0] }
      }
    }
  ],
  "resources": { "name": "Falling", "gravity": [0, -9.81, 0] }
}
```

## The parts

| Part | Contents |
|---|---|
| `format` | Always `dimension.ecs/v1`. |
| `components` | Name and fields of each component. The file describes them itself, so you can add your own. |
| `archetypes` | One table for each set of components: `components`, `entities` and `columns`. |
| `columns` | For each component its fields, and for each field the values of all rows. |
| `resources` | What exists once: gravity, meshes, materials. Optional. |

The rules:

- The numbers in `entities` are unique in the file and below 1,048,576. They are the ids that fields of the type `entity` use. Such a field may only name an entity of the file.
- Row `i` of every column belongs to `entities[i]`.
- Vectors are flat. A column with the type `f32x3` has three numbers for each row: `x0, y0, z0, x1, y1, z1`.
- A component without fields is a mark. It is in the list of `components`, but it has no columns.
- Numbers are finite. Length is in meters, mass in kilograms, time in seconds, and angles are in radians. The world is right-handed with +Y up.

| Type | One row |
|---|---|
| `f32`, `f32x2`, `f32x3`, `f32x4` | 1 to 4 numbers |
| `u32` | A whole number from 0 |
| `bool` | `true` or `false` |
| `str` | A text |
| `str[]` | A list of texts |
| `entity` | The number of an entity |

## Components of a scene

| Component | Fields | Meaning |
|---|---|---|
| `Name` | `value: str` | |
| `Parent` | `entity: entity` | The `Transform` is relative to this entity. |
| `Transform` | `translation: f32x3`, `rotation: f32x4`, `scale: f32x3` | The rotation is a quaternion `x, y, z, w`. |
| `Mesh` | `index: u32` | Number in the resource `meshes`. |
| `Material` | `index: u32` | Number in the resource `materials`. |
| `Light` | `kind: str`, `color: f32x3`, `intensity: f32`, `range: f32`, `cone: f32x2` | `sun`, `point` or `spot`. It shines along −Z. `cone` has the inner and the outer half angle. |
| `RigidBody` | `dynamic: bool`, `mass: f32` | A `Collider` without it stands still. |
| `Collider` | `shape: str`, `size: f32x3`, `friction: f32`, `restitution: f32` | `plane`, `box` (half edges), `sphere` (radius), `capsule` (radius, half height), `hull`, `soft` or `fluid`. |
| `Velocity` | `linear: f32x3` | |
| `Visible` | | A mark: the entity is drawn. |
| `Tags` | `values: str[]` | |

The Studio also writes these resources: `name`, `gravity`, `camera`, `sky`, `meshes` with flat lists, `materials`, `textures` as PNG in Base64, and `recording` with the motion of the timeline.

## In Rust

```rust
use exchange::ecs::{Column, Transform, Velocity, World};

fn fall(text: &str) -> Result<(), exchange::ExchangeError> {
    let mut world = World::from_json(text)?;

    // A system: gravity changes all velocities.
    for table in world.query_mut(&["RigidBody", "Velocity"]) {
        // Two columns of numbers: one to read, one to change.
        if let Some((_mass, velocity)) = table.read_write(("RigidBody", "mass"), ("Velocity", "linear")) {
            for v in velocity.chunks_exact_mut(3) {
                v[1] -= 9.81 / 60.0;
            }
        }
    }
    world.advance(1.0 / 60.0);

    // One entity. Without a velocity, its row moves to another table.
    let ball = world.at(2).expect("the ball");
    let place: Option<Transform> = world.get(ball);
    world.remove(ball, "Velocity");
    world.insert(ball, Velocity { linear: [0.0, 5.0, 0.0] })?;

    println!("{place:?}\n{}", world.to_json());
    Ok(())
}
```
