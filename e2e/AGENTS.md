# e2e

Playwright tests of all pages. Projects, browsers and variables: [README.md](README.md).

| Path | Role |
|---|---|
| `tests/demos.spec.ts`, `tests/topics/` | The algorithm pages, one file per topic. `demos()` in `pages.ts` checks each page once: the text, that every demo draws, and the phone width |
| `tests/editor.spec.ts` | Dimension Studio, through `window.DimensionStudio` and `data-testid` |
| `tests/pages.ts`, `tests/3d.ts` | Helpers |
| `serve.mjs` | A file server without packages |
| `pictures.mjs` | Takes the pictures for the boxes, no test |

- A test asks for a behavior with a number, such as "the lava has cooled by 100 °C", not for a pixel.
- GitHub has no graphics card and slow processors. Wait for a state with `expect.poll`, never for a time.
- The pages need their WASM first: `just build-demos-wasm`, `just build-editor-wasm`.

```bash
cd e2e && npx playwright test --project=demos -g "fluid"
```
