# collision

Shapes, and the questions that one asks about them: do they touch, where, how deep, what does a ray hit? Guide with all functions: [docs/collision.md](../docs/collision.md).

| To find out | Look in `src/` |
|---|---|
| Which pairs are close at all | `bvh.rs`, `bsp.rs`, `aabb.rs`, `kdop.rs` |
| Where two shapes touch | `contact.rs` (simple shapes), `obb_obb.rs` (boxes), `manifold.rs` (faces of any convex solid), `gjk.rs` (everything convex) |
| How far a shape can move before it hits something | `cast.rs`, and `triangle_mesh.rs` for ground with dents |
| What a ray hits | `ray.rs`, and `ray_…` of each shape |
| How far away a surface is | `sdf.rs` |
| Where a terrain is | `height_field.rs`: bodies test only the cells below them |

- `Obb` keeps its rotation column by column. `physics` keeps matrices row by row.
- A contact normal points from the first shape to the second.
- `tests/regressions.rs` has the cases that once went wrong. Add one when you fix one.

```bash
just test-collision      # and: cargo test -p collision --features simd
just bench-collision
```
