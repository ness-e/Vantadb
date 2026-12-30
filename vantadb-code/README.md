# vantadb-code

Code indexing pipeline for [VantaDB](https://github.com/ness-e/Vantadb): tree-sitter symbol chunking, content-hashed file-per-node records, and graph edges (`defines`, `references`, `calls`, `imports`) for Rust, Python, TypeScript, and Go.

## Usage

`vantadb-code` is consumed by `vantadb-mcp`, `vantadb-python`, and `vantadb-node` and can also be used directly against an open `vantadb::sdk::Embedded` database:

```rust
use std::path::Path;
use vantadb::sdk::Embedded;
use vantadb_code::index_repo;

let report = index_repo(&db, "repo", Path::new("./src"), 200)?;
```

## Benchmark

```bash
cargo bench -p vantadb-code --bench code_index
```

## License

Apache-2.0
