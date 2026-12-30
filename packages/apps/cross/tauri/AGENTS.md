# AGENTS.md — @open-pm/app

Next.js workspace UI for OpenPM — a static export served by `pm-server`
alongside the API, wrapped in a Tauri v2 shell for desktop. See the root
[`AGENTS.md`](../../../../AGENTS.md).

## Layout

- `src/app/app-shell.tsx` — single-page workspace shell: sidebar navigation
  across dashboard, projects, board, table, roadmap, calendar, workload,
  search, files, activity, users and settings
- `src/lib/api.ts` — all API access; bearer session cookie +
  `x-workspace-id` header from localStorage
- `src/lib/useWorkspace.ts` — workspace state
- `e2e/screenshots.mjs` — self-contained capture harness: spawns the seeded
  `pm` server, logs in and saves authenticated workspace views
- `screenshots/` — generated capture output; do not hand-edit

## Commands

```bash
pnpm dev            # Next dev server on :3100
pnpm build          # static export -> out/
pnpm lint && pnpm typecheck && pnpm test
pnpm e2e:screenshots  # capture production screenshots into screenshots/
                      # (requires `cargo build -p pm` and a fresh `pnpm build`)
```

## Conventions

- The app is a client of the Rust backend: it renders empty or error states
  without a reachable API. `NEXT_PUBLIC_PM_API_URL` overrides the API origin
  for desktop/non-same-origin deployments.
- Keep API access in `src/lib/api.ts` and workspace state in
  `src/lib/useWorkspace.ts`.
- Monochrome-first DaisyUI system; color is for status and project identity.

<!-- BEGIN:nextjs-agent-rules -->

## This is NOT the Next.js you know

This version has breaking changes — APIs, conventions, and file structure may
all differ from your training data. Read the relevant guide in
`node_modules/next/dist/docs/` (resolved from this file's directory; in
monorepos the `next` package may not be visible from the repo root) before
writing any code. Heed deprecation notices.

This block is written and re-added by `next dev` — verify at
`node_modules/next/dist/server/lib/generate-agent-files.js`. Removing it from a
diff only re-creates the uncommitted change; committing it with your work keeps
the tree clean.

<!-- END:nextjs-agent-rules -->

<!-- BEGIN:nextjs-agent-upgrade -->

## Next.js upgrade reminders

Upgrade reminders emitted by this project's installed Next.js CLI during
`next dev` or `next build` are part of the `experimental.agentUpgrade` workflow.
Follow these reminders' instructions while respecting user instructions
declining upgrades.

<!-- END:nextjs-agent-upgrade -->
