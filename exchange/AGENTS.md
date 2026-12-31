# exchange

Scenes as files. `Stage` in `src/stage.rs` is a scene without an owner: nodes, meshes, materials, lights, and the recorded motion. Every format is written from it.

| Format | Write | Read |
|---|---|---|
| glTF (`.glb`) | `gltf.rs` | `gltf_read.rs` |
| USD (`.usda`, `.usdz`) | `usd.rs` | `usda_read.rs` |
| Tables of entities | `ecs/`, see [docs/ecs-format.md](../docs/ecs-format.md) | `ecs/` |
| OBJ, STL, CSV, PNG, EXR | files of that name | [parse](../parse/AGENTS.md) |

- `check.rs` finds contradictions in a stage before a writer trips over them.
- `deflate.rs` and `zip.rs` are our own compression and archives.
- The tests write a file, read it with a reader of their own, and compare numbers.

```bash
just test-exchange
```
