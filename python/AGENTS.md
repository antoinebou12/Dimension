# python

The module `dimension`: algorithms and linear algebra for Python, with PyO3. Functions and examples: [README.md](README.md).

- One file per Python module: `src/<topic>.rs`, registered in `src/lib.rs`. No algorithm lives here.
- `convert.rs` takes lists and NumPy arrays without needing NumPy. Wrong input raises `ValueError`.
- A new function needs a line in the README and a test in `tests/`.

```bash
just build-python        # needs uv
just test-python
```
