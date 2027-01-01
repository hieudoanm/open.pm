# @open.pm/tauri

The OpenPM workspace UI — Next.js 16 (App Router) + Tailwind CSS v4 + DaisyUI,
statically exported and served by `pm-server` in production, plus a Tauri
desktop shell in `src-tauri/`.

## Commands

```bash
pnpm dev           # next dev on :3100
pnpm build         # static export → out/
pnpm lint && pnpm typecheck && pnpm test
pnpm tauri:dev     # desktop shell against the dev server
pnpm tauri:build   # desktop production bundle
```

## Desktop (Tauri)

The workspace UI also ships as a desktop app via the Tauri shell in
`src-tauri/`. The shell is thin — all behaviour lives in the Next.js app. API
access follows the browser rules: same-origin in production, localhost in
development, overridable with `NEXT_PUBLIC_PM_API_URL` — in the desktop shell
there is no same-origin backend, so set it explicitly when building for
desktop.

## Docker

The root `Dockerfile` builds the `pm` server binary and bakes in this
package's static export (`out/`), which `pm-server` serves alongside the API.
