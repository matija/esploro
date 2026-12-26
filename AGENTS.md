# AGENTS.md

## Before committing

Run the local verification suite and make sure it passes:

```sh
make verify
```

This chains `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked`. Run it after making changes and before committing — do not rely solely on CI to catch these. Run `npm run verify:mcp` when changing MCP, database, or packaging code.
