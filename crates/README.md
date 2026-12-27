# crates/ — open.pm Rust workspace

The Rust workspace behind OpenPM — the project-management server, storage layer and client protocol.

Members of the root Cargo workspace. Clients (CLI, desktop, extensions,
landing) never reimplement shared logic — they consume these crates.

| Crate | Kind | Purpose |
| ----- | ---- | ------- |
| [`pm`](pm/) | binary (`pm`) | OpenPM self-hosted project and product management server |
| [`pm-core`](pm-core/) | library | OpenPM shared domain models and errors |
| [`pm-server`](pm-server/) | library | OpenPM HTTP API server |
| [`pm-store`](pm-store/) | library | OpenPM SQLite schema, migrations, repositories and seed data |

## Layering

```
pm        ──┐
pm-server ──┼─▶ pm-core
pm-store  ──┘
```

`pm-core` owns the shared logic; consumers stay thin shells over it.

## Commands

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo run -p pm           # start the server
```

