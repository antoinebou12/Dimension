# Tiny-NeDO weights

`tiny_nedo_v2_w32.f16.bin` holds the trained weights of the 2-level Tiny-NeDO network
(11,272 half-precision numbers, 22,544 bytes), copied unchanged from
<https://github.com/wrong-nebula/tinyNeDO> (`weights/`), licensed under Apache-2.0.
See [LICENSE](LICENSE) and [NOTICE](NOTICE).

The network follows *Neural Deformable Optimizer* by Zhou, Zhou, Cao, Macklin and Chen
(arXiv:2612.31513). The Rust code that runs it is in [`src/nedo.rs`](../../src/nedo.rs).
