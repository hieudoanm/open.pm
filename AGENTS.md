# AGENTS.md — OpenPM

OpenPM is an open-source, self-hosted project and product management monorepo.
The backend is Rust + axum + SQLite; the UI is Next.js + Tailwind CSS + DaisyUI.

## Layout

| Path               | Purpose                                                                  |
| ------------------ | ------------------------------------------------------------------------ |
| `crates/pm-core`   | Shared domain models, API request types and `AppError`                   |
| `crates/pm-store`  | SQLite schema, migrations, repositories, seed data, dashboard and export |
| `crates/pm-server` | axum router, handlers, CORS and server bootstrap                         |
| `crates/pm`        | Thin `pm` executable; argument parsing and delegation only               |
| `packages/apps/cross/tauri`     | Next.js workspace UI                                                     |
| `packages/landing` | Static marketing and documentation site                                  |
| `assets`           | Branding masters, generated assets and product screenshots               |
| `docs`             | Product, architecture, API and deployment documentation                  |
| `deploy/k8s`       | Kustomize Kubernetes manifests (`kubectl apply -k deploy/k8s`)           |

## Commands

```bash
cargo fmt --all
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p pm -- serve

pnpm install
pnpm --filter @open.pm/tauri dev
pnpm --filter @open.pm/landing dev
pnpm lint
pnpm typecheck
pnpm test
pnpm build
make assets
make verify
make coverage
```

The API runs on `:8080`; the development UI runs on `:3100` and the
landing/documentation site runs on `:3200` to avoid collisions with other local
Next.js applications. `packages/apps/cross/tauri` is a static export in production and
`pm-server` serves it from `packages/apps/cross/tauri/out` (or `PM_WEB_DIST`) alongside the
API on `:8080`. Browser API access defaults to localhost in development and
same-origin in production; override it with `NEXT_PUBLIC_PM_API_URL`.

## Conventions

- Rust 2024 edition; dependency versions are pinned exactly in workspace or
  crate manifests.
- Keep `pm-core` small and free of feature logic. `pm-store` owns all SQL.
  `pm-server` owns HTTP. The dependency graph must stay acyclic.
- SQLite migrations must be idempotent and preserve existing self-hosted data.
  Never delete or reset user data implicitly.
- The `pm` binary should remain thin; behavior belongs in library crates.
- API errors use the shared `AppError` JSON shape: `{ "error": "..." }`.
- Use conventional, compact repository modules rather than large handler files.
- The UI uses client components for workspace interactivity. Keep API access in
  `src/lib/api.ts` and workspace state in `src/lib/useWorkspace.ts`.
- Next.js 16 has evolving conventions. Before changing routing or framework
  configuration, read the relevant guide under
  `packages/apps/cross/tauri/node_modules/next/dist/docs/` as directed by
  `packages/apps/cross/tauri/AGENTS.md`.
- Follow the existing monochrome-first DaisyUI system; use color meaningfully
  for status and project identity rather than decoration.
- Dependencies are pinned. Prefer versions published at least seven days ago.
- Do not commit secrets, SQLite databases, `target/`, `node_modules/` or build
  output.

## Software-factory workflow

Canonical task columns are exactly `backlog`, `dev`, `test` and `release`.
`test` covers both unit tests and end-to-end tests. Coding agents should use
`GET /api/factory/projects/{id_or_key}` to inspect the machine-readable board,
`POST /api/factory/projects/{id_or_key}/claim` to claim work into `dev`, and
`POST /api/factory/tasks/{id}/advance` to move one column forward. Advancing
from `test` to `release` requires `unit_tests_passed=true`,
`e2e_tests_passed=true`; evidence should be included. Legacy statuses are
aliases only; do not introduce additional columns.

## Validation

`make verify` is the full local gate. At minimum after backend changes run
`cargo fmt`, clippy and `cargo test --workspace`; after frontend changes run
`pnpm lint`, `pnpm typecheck`, `pnpm test` and `pnpm build`. `make coverage`
enforces the 80% coverage floor (requires `cargo-llvm-cov` for Rust crates).
