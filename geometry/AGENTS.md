# geometry

Meshes: make them, cut them, join them, smooth them. All of it works on `TriMesh`, a list of points and a list of triangles. Guide: [docs/geometry.md](../docs/geometry.md).

| Task | Look in `src/` |
|---|---|
| Simple shapes and sample models | `shapes.rs`, `models.rs` |
| Cut, join, break | `split.rs` (plane), `csg.rs` and `exact.rs` (booleans, fast and without rounding), `shatter.rs` |
| Better triangles | `remesh.rs`, `smooth.rs`, `quality.rs` |
| Convex pieces for collisions | `convex.rs` |
| Volume | `voxel.rs`, `tet.rs`, `inside.rs` |
| Surfaces out of points | `reconstruct.rs` (scans), `liquid.rs` (drops of a liquid) |
| Texture coordinates and decals | `uv.rs`, `decal.rs` |
| Curves and distances on a surface | `path.rs`, `geodesic.rs` |

- Faces are counterclockwise seen from outside.
- Functions check their input and return `GeometryError`. A mesh with holes is an error where a solid is needed.
- `src/wasm.rs` has the bindings. `demos/tests/architecture.rs` checks that a page mentions each of them.

```bash
just test-geometry
just bench-geometry
```
