# E2E tests (Playwright)

Browser end-to-end tests for the website and its WASM demos. Requires Node.js and Playwright browsers.

## What the tests do

All tests use the whole website. The configuration starts a small file server for it (`serve.mjs`, no packages needed), which reads the source folders, so there is nothing to copy first.

Each folder has its own port (`folder.cjs`), so several git worktrees can run their tests at the same time. A server that is already running is only used if it serves the same folder. `E2E_PORT` picks another port.

| Project | Pages | Checks |
|---|---|---|
| `dimension` | Start page | Topics and their boxes, every link and picture, a way back from every demo, dark mode, phone width of all pages |
| `demos` | `/demos/bvh/` and so on | Every page explains its demos, they start and draw, beams move, controls change the numbers, no errors |
| `mathlib` | `/mathlib/graph/` and so on | One demo per address, and the results of K-means, DBSCAN, SVM, SVD and more |
| `pointsetregistration` | `/pointsetregistration/` | ICP brings both scans together |
| `physics`, `render`, `kinematics`, `geometry` | 3D demos | Pictures, buttons, solvers, loading a skeleton (needs WebGPU, skipped without it) |

The 3D demos draw with WebGPU, which needs a graphics card. Playwright's own Chromium has no access to it on most computers, so use the Edge or Chrome that you have:

```bash
BROWSER_CHANNEL=msedge npx playwright test --project=physics --project=render --project=kinematics --project=geometry
```

## Commands (from repo root)

- **Everything**: `just e2e` (builds all demos first)
- **Algorithm pages only**: `just e2e-demos`
- **3D arms only**: `just e2e-kinematics`
- **With the Playwright window**: `just e2e-ui`

If the WASM is already built, run one project directly:

```bash
cd e2e && npm install && npx playwright test --project=demos
```

`pictures.mjs` is not a test. It takes the pictures for the boxes on the start page (`just website-pictures`).

To use a Chromium that is already on your computer, set `CHROMIUM_PATH` to its program file.

Install browsers once: `npx playwright install` (or `npx playwright install chromium` for Chromium only). In headless/Docker environments, install [Playwright system dependencies](https://playwright.dev/docs/ci#docker) if the browser fails to launch (e.g. missing `libatk-1.0`, `libX11`, etc.).

## Manual WASM verification with Playwright MCP

The [Playwright MCP server](https://github.com/microsoft/playwright-mcp) lets an AI agent (e.g. in Cursor) drive a browser via tools like `browser_navigate`, `browser_snapshot`, and `browser_click`. Use it for manual or exploratory checks of the WASM demos alongside the automated e2e tests.

1. **Add Playwright MCP to your MCP client** (e.g. Cursor Settings → MCP → Add new MCP Server). Use command type with:
   ```bash
   npx -y @playwright/mcp@latest
   ```
2. **Serve a WASM demo** from the repo root, e.g. `just wasm-kinematics-demo` or `just wasm-render-serve`.
3. **Use the MCP browser tools** to open the demo URL (e.g. `http://localhost:3000/kinematics/`) and take snapshots or interact. This does not replace the automated e2e tests; it complements them for manual verification.
