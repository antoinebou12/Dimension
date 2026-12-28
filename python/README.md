# dimension

The algorithms of this repository, callable from Python. The code behind each function is Rust, from the crates [`algorithms`](../algorithms/README.md) and [`mathlib`](../docs/DOCS.md).

```python
from dimension import language, linear, structures

linear.solve([[2, 1], [1, 3]], [3, 5])        # [0.8, 1.4]

index = language.SearchIndex(["A cat and a dog", "The dog eats", "Birds sing"])
index.search("dog eats")                      # [(1, 1.51...), (0, 0.39...)]

packed = structures.huffman_encode(b"abracadabra " * 20)
len(packed)                                   # 87 bytes instead of 240
```

Numbers go in as lists or as NumPy arrays, and come back as lists and tuples. Wrong input raises a `ValueError`. NumPy is not needed.

## Build it

You need [Rust](https://rustup.rs) and [uv](https://docs.astral.sh/uv/). From the root of the repository:

```bash
just build-python   # into python/.venv
just test-python
```

To use it in a project of your own, run this in the folder of that project:

```bash
uv add ../Dimension/python    # or: pip install ../Dimension/python
```

One build works for Python 3.11 and all later versions.

## What is inside

| Module | Functions and classes |
|---|---|
| `more_statistic` | `fit_line`, `hidden_states`, `imitate_text`, `long_run_shares`, `mean_interval`, `memory_test`, `normal_cdf`, `normal_quantile`, `pagerank`, `t_test`, `way_to_end` |
| `circuits` | `settle`, `simulate` |
| `fields` | `coil`, `dipole_field`, `dipole_force`, `electric_field`, `electric_potential`, `magnetic_field`, `solve_poisson`, `spread_heat` |
| `images` | `blur`, `encode_jpeg`, `find_edges`, `lighthouse`, `median`, `similarity` |
| `language` | `LetterModel`, `SearchIndex`, `TextClassifier`, `Tokenizer`, `edit_distance`, `suggest`, `word_vectors` |
| `learning` | `dbscan`, `gaussian_mixture`, `kmeans`, `pca` |
| `linear` | `cholesky`, `conjugate_gradient`, `determinant`, `lasso`, `least_squares`, `linear_program`, `multiply`, `pseudoinverse`, `qr`, `solve`, `solve_bounded`, `svd` |
| `mechanics` | `Rubbing`, `archard`, `glue_force`, `largest_step`, `slide`, `solve_ode`, `truss_forces` |
| `meshes` | `combine`, `distances`, `path`, `volume` |
| `networks` | `RoutingTable`, `block_hash`, `crc32`, `internet_checksum`, `merkle_root`, `mine`, `parse_packet`, `sha256` |
| `numerical` | `derivative`, `integrate`, `root` |
| `rendering` | `draw_blobs`, `draw_line`, `fill_triangle`, `fresnel`, `island`, `trace_room` |
| `simulation` | `Cloth`, `Drops`, `Smoke`, `Springs`, `Water`, `WetCloth` |
| `sound` | `alias`, `band_pass`, `high_pass`, `low_pass`, `sine` |
| `structures` | `BPlusTree`, `BloomFilter`, `entropy`, `find`, `fnv1a`, `hilbert_decode`, `hilbert_encode`, `huffman_decode`, `huffman_encode`, `lz77_decode`, `lz77_encode`, `morton_decode`, `morton_encode`, `radix_sort`, `run_length_decode`, `run_length_encode` |

`help(dimension.linear)` shows the parameters, and editors know the types.

## Add a function

There is one file per topic in `src/`, and no algorithms in it: a function checks its input, calls the Rust crate and hands back the result. Return a `ValueError` with `require` for everything that would panic in Rust. A new file also needs its two lines in `src/lib.rs`. The tests in `tests/` check that values arrive on both sides. The algorithms themselves have their tests in Rust.

The module has its own build profile, `python` in the `Cargo.toml` of the repository. The usual release build ends the whole program on a panic. Here a panic becomes an exception instead.
