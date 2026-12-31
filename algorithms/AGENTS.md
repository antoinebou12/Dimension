# algorithms

Classic algorithms of engineering, written from scratch and without any dependency. [README.md](README.md#what-is-inside) lists all of them by topic.

- One algorithm is one file: `src/<topic>/<algorithm>.rs`. It starts with what it does, how, and the source (book or paper).
- Functions take flat slices and small structs, so that a page can call them without conversions.
- `statistic::Pcg32` is the only random number generator. The same seed gives the same result.
- Large ones are folders, such as `rendering/mesh_tracing/`, the path tracer that also draws the pictures of the Studio.

## A new one

1. The file, and its line in the `mod.rs` of the topic.
2. A test in `tests/<topic>/` against a value from theory or a published table.
3. A binding in [`demos/src/topics/<topic>.rs`](../demos/AGENTS.md) and a page.
4. A line in [README.md](README.md).

```bash
just test-algorithms
just bench-algorithms
```
