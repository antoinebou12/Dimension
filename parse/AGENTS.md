# parse

Reads files, one format per file in `src/`, each behind a feature of the same name. List of formats and examples: [docs/parse.md](../docs/parse.md).

- `json.rs` is the JSON of the whole repository: `json!`, `Value`, `from_str`, and `ToJson` / `FromJson` for types of your own. `derive/` has the macros for them.
- Files come from strangers. A parser returns `ParseError` for damaged input and never panics or takes endless memory: `tests/damaged.rs` cuts and changes every format to make sure.
- Whole scenes with materials and motion belong in [exchange](../exchange/AGENTS.md).

```bash
just test-parse
just bench-parse
```
