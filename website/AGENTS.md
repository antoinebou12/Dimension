# website

The start page: `index.html` has one box per demo and one group per topic. All other pages come from the folders of their crates. How they fit together: [docs/website.md](../docs/website.md).

- A box needs a picture, `pictures/<page>.webp`. Add the page to `e2e/pictures.mjs`, then run `just website-pictures`.
- `nav.js` in `mathlib/demo/wasm-demo/` builds the menu and the search of every page from the boxes here.
- `mathlib/`, `physics/`, `geometry/`, `kinematics/` and `render/` in here are build output of `just website-build`. Edit the sources instead.

```bash
just website-dev         # straight from the sources: edit, then reload
cargo test -p demos --test architecture
```
