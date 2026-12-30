# Parse crate

Multi-format parser library for the Dimension repository. Supports JSON, BJSON, TOON, XML, OBJ, MTL, BVH, glTF, PLY, PNG, JPEG, ZIP, and TAR.

## Architecture

```
parse crate
├── json, bjson, toon, xml   (data formats)
├── obj, mtl, bvh, gltf, vrm, ply (3D formats)
├── image                    (PNG, JPEG)
└── archive                  (ZIP, TAR)
```

All 3D output types use mathlib (`Point3`, `Vector3f`, `Matrix4f`). Shared types: `Vertex`, `Mesh`, `Material`.

## Features

| Feature | Formats |
|---------|---------|
| `json` | JSON |
| `bjson` | BJSON (bjson.org) |
| `toon` | TOON (Token-Oriented Object Notation) |
| `xml` | XML |
| `obj` | Wavefront OBJ |
| `mtl` | Wavefront MTL |
| `bvh` | BVH (motion capture) |
| `gltf` | glTF / GLB |
| `vrm` | VRM (GLB + VRM 0.x / VRMC_vrm 1.0 extensions) |
| `ply` | PLY |
| `image` | PNG, JPEG, and JPEG with a second picture for the real brightness (HDR) |
| `archive` | ZIP, TAR |
| `simd` | SIMD in mathlib |
| `parallel` | Threads in mathlib (native only) |

All readers are written here, without other libraries. Their limits are in the [README](../parse/README.md#own-code).

## Usage

```rust
// JSON
let v = parse::json::parse(br#"{"a":1}"#)?;

// JSON from and to a type of your own (feature "derive")
use parse::json::{self, FromJson, ToJson};
#[derive(ToJson, FromJson)]
struct Lamp {
    power: f32,
    #[json(default)]
    warm: bool,
}
let lamp: Lamp = json::from_str(r#"{"power": 40}"#)?;
let text = lamp.to_json().to_string();

// OBJ
let obj = parse::obj::parse(obj_bytes, None)?;

// BVH
let bvh = parse::bvh::parse(bvh_bytes)?;

// PNG
let img = parse::image::parse_png(png_bytes)?;
let png_bytes = img.to_png();

// VRM (requires feature "vrm")
let vrm = parse::vrm::parse(vrm_bytes)?;
// vrm.meshes, vrm.humanoid (bone name -> node index), vrm.meta
```

## WASM

Build with `--features "json,bjson,toon,xml,obj,ply,image"`. Do not use `parallel` with wasm32.

## Commands

```bash
just build-parse
just test-parse
just bench-parse
just build-parse-wasm
```
