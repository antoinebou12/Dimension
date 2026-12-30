# exchange

Writes scenes and recorded simulations to files that other programs open. It needs no libraries for this: PNG, ZIP, DEFLATE and EXR are here too.

Everything starts from a [`Stage`](src/stage.rs): nodes with meshes, materials, textures, lights, a camera, a sky, bodies, and a clip with the pose of each node at each time.

```rust
use exchange::stage::{Mesh, Node, Stage};

let mesh = Mesh {
    positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
    indices: vec![0, 1, 2],
    ..Mesh::default()
};
let node = Node { name: "Triangle".into(), mesh: Some(0), ..Node::default() };
let stage = Stage { nodes: vec![node], meshes: vec![mesh], ..Stage::default() };
let glb: Vec<u8> = exchange::write_glb(&stage)?;
# Ok::<(), exchange::ExchangeError>(())
```

| Function | File | What it keeps |
| --- | --- | --- |
| `write_glb` | glTF 2.0 | All, with the clip as an animation. Bodies are in `extras`. |
| `write_usda`, `write_usdz` | USD | All, with the clip as time samples, and bodies for UsdPhysics. |
| `write_obj_zip` | OBJ, MTL and PNG in a ZIP | Shapes, materials and textures at rest. |
| `write_stl` | Binary STL | Triangles at rest. |
| `write_csv` | CSV | Place, turn and velocity of all that moves. |
| `ecs::World::to_json` | [`dimension.ecs/v1`](../docs/ecs-format.md) | All, as tables of components. |

## Good to know

- Animations keep only the keys that a straight line between their neighbors misses by more than 0.01 mm or 0.0001 rad.
- glTF stores cloth and soft bodies as at most 60 shapes, spread evenly over the clip. Between them, it is interpolated. USD keeps every step.
- glTF has no light from a sky. Its name, strength and turn are in the `extras` of the scene.
- An `Environment` with an empty `rgb` is a sky whose picture is not in the stage. USD then writes the light alone.
- A plain `.usda` refers to pictures next to it. `usd_pictures` returns them. A `.usdz` has them inside.
- `check` tells what is wrong with a stage. All writers call it first.
