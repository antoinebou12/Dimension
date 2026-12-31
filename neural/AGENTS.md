# neural

Vectors from text, images, point clouds and graphs, and text from PDF files. Guide: [docs/neural.md](../docs/neural.md).

- Each kind is a feature: `embed-text`, `embed-image`, `pointcloud`, `embed-graph`, `pdf`. Without one the crate is nearly empty.
- It runs trained models with outside libraries (fastembed, ONNX). Nothing else depends on it. Learning from scratch, without a library, is in `algorithms/src/learning/`.
- Models are not in git: `just download-neural-models` puts them into `models/`.

```bash
cargo test -p neural
```
