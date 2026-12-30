# parse

Multi-format parsers for Dimension: JSON, BJSON, TOON, XML, OBJ, MTL, BVH, glTF, PLY, PNG, JPEG, ZIP, TAR.

## Features

- **Data**: `json`, `bjson`, `toon`, `xml`
- **3D**: `obj`, `mtl`, `bvh`, `gltf`, `vrm`, `ply`, `stl`, `msh`
- **Media**: `image` (PNG, JPEG), `archive` (ZIP, TAR)
- **Perf**: `simd`, `parallel` (native only)
- **Integration**: `wasm`, `serde` (both switch nothing on any more, the names stay for old settings)

## Usage

```toml
[dependencies]
parse = { path = "../parse", features = ["json", "obj"] }
mathlib = { path = "../mathlib" }
```

## Own code

All parsers are written here. The only dependencies are `mathlib` for the vectors and `algorithms`
for the cosine transform of JPEG and the checksum of PNG and ZIP.

| Format | Works | Gives an error |
|--------|-------|----------------|
| PNG | all colors and depths, interlaced | |
| JPEG | baseline and progressive, gray, YCbCr, RGB, CMYK | lossless, arithmetic coding, 12 bits |
| ZIP | stored and deflated, zip64 | encrypted files, other methods |
| TAR | ustar, long names of GNU and pax | reading files with gaps (GNU sparse) |
| PLY | text, binary in both byte orders | |
| glTF | `.gltf` with base64, `.glb`, sparse accessors | buffers in other files, Draco, meshopt |

Files may come from anywhere, so there are limits:

- An image has at most 16384 × 16384 pixels.
- A file in a ZIP archive has at most 1 GiB.
- XML is at most 256 levels deep and JSON 128.
- A glTF file makes at most 4 vertices for each of its bytes.

## WASM

Use `--features wasm` or `--features "wasm simd"`. Do not use `parallel` with wasm32.
