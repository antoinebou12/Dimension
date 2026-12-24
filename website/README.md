# Dimension — unified WASM demos website

Single static site that serves all WASM demos from one origin: one box per algorithm on the start page, one address per demo.

## Build and serve (local)

From **repo root**:

```bash
just website-build        # Build all WASM demos and populate website/
just website-build-simd   # Same as website-build, but render demo built with SIMD (can improve frame rate)
just website-serve        # Serve website/ (e.g. http://localhost:3000)
just website-dev          # Serve the source folders instead: edit a page, then reload
```

Then open <http://localhost:3000/>. How the pages fit together, and how to add a demo: [docs/website.md](../docs/website.md).

## Docker

From **repo root**:

```bash
just website-docker-build   # Build image (builds WASM inside container)
just website-docker-run    # Run container (http://localhost:8080)
```

Requires Docker. The image builds all WASM in the container and serves the static site with nginx.
