# Contributing to OpenPM

Thanks for your interest! OpenPM is a small, durable, self-hosted system —
keep changes focused and prefer boring, maintainable solutions over SaaS-scale
machinery.

## Development setup

```bash
git clone https://github.com/hieudoanm/open.pm
cd open.pm

# Rust backend
cargo build --workspace
cargo test --workspace
cargo run -p pm -- serve          # API + static UI on :8080

# Web UI
pnpm install
pnpm --filter @open-pm/app dev    # workspace UI on :3100
pnpm --filter @open.pm/landing dev  # landing/docs site on :3200
```

## Ground rules

- **Rust**: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`
  and `cargo test --workspace` must stay green. Dependency versions are pinned
  exactly; prefer versions published at least seven days ago.
- **Crate boundaries**: `pm-core` stays small and feature-free, `pm-store`
  owns all SQL, `pm-server` owns HTTP, the `pm` binary stays thin. The
  dependency graph must stay acyclic.
- **Data safety**: SQLite migrations must be idempotent and preserve existing
  self-hosted data. Never delete or reset user data implicitly.
- **Self-host first**: no external service, queue, cache, or database server —
  one Rust process serves everything.
- **Frontend**: `pnpm lint`, `pnpm typecheck`, `pnpm test`, `pnpm build` must
  pass. Keep API access in `src/lib/api.ts` and follow the monochrome-first
  DaisyUI system. `output: "export"` stays in both Next.js apps.
- **Coverage**: `make coverage` enforces the 80% floor.
- **Commits**: Conventional Commits (`feat:`, `fix:`, `docs:`, …) — enforced
  by commitlint via Husky.

## Pull requests

1. Fork and branch from `master`.
2. Run `make verify` (the full local gate).
3. Open a PR with a clear Conventional Commit-style title and a short
   explanation of the _why_.

## Reporting issues

Use the [issue tracker](https://github.com/hieudoanm/open.pm/issues). For API
bugs, include the request/response JSON — errors use the shared
`{ "error": "..." }` shape.
