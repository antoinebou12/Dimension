---
name: dimension-repo
description: >
  How to work in the Dimension repository: where code belongs, how to add an algorithm with its page,
  how to change Dimension Studio, and how to build physics scenes through its MCP server
  (dimension-studio). Use it for any change in this repository, and when someone wants a scene with
  rigid bodies, liquids such as water, honey or lava, terrain, joints or cuts.
---

# Dimension

The map of the repository is [AGENTS.md](../../AGENTS.md). Every folder has a guide with the same name. This skill has what does not fit on a map: the order of steps.

## Before any change

1. Read [AGENTS.md](../../AGENTS.md), then the one of the folder.
2. Look for what is there. `git grep -m1 '^//! ' <crate>/src` prints one line per file.
3. Find a neighbor that does something similar, and follow its form.

## Add an algorithm

1. Write it in `algorithms/src/<topic>/`, or in the engine that needs it. No dependency.
2. Test it against a value from theory.
3. Bind it in `demos/src/`, write the page in `demos/wasm-demo/<name>/`, one module per picture.
4. Add the box to `website/index.html` and the picture to `e2e/pictures.mjs`.
5. `cargo test -p demos --test architecture` names what is still missing.

## Change the Studio

1. Decide whether it is a property (`props.rs`), a command (`command.rs`) or only looks (the page).
2. Write the test in `editor/tests/` through `Studio::run`, as the page would do it.
3. Build the page and look at it, with WebGPU and with WebGL2 (the switch in the top bar).
4. Bring `docs/studio.md` up to date.

## Build a scene through the MCP server

Read [studio-scenes.md](studio-scenes.md). It has the order of calls, sizes that work, and what to check.

## Before a pull request

```bash
cargo test -p <each crate you changed> && cargo test -p demos
cargo clippy -p <crate> --all-targets --no-deps -- -D warnings
cargo fmt --all -- --check
```

Say what you measured, and what you did not try.
