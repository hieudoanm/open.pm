# AGENTS.md — OpenPM landing page

Next.js 16 App Router static-export site + Tailwind CSS v4 + DaisyUI 5. It is
intended for GitHub Pages at `https://hieudoanm.github.io/open.pm/` and uses
`basePath: "/open.pm"` in production. CI uploads `packages/landing/out` and
deploys it from master after the workspace web-quality job passes.

## Layout

- `src/app/page.tsx` — product landing page
- `src/app/docs/[[...slug]]/page.tsx` — statically rendered documentation
- `src/lib/docs.ts` — Markdown loading, link rewriting, heading anchors and TOC
- `src/components/molecules/` — shared navigation, hero, feature, CTA and footer
  primitives
- `src/components/templates/DocsTemplate.tsx` — documentation shell
- `public/logo.svg` and `src/app/icon.svg` — OpenPM mark

Documentation content is canonical in the repository-root `docs/` directory.
`src/lib/docs.ts` reads that directory at build time; do not duplicate Markdown
into this package.

## Commands

```bash
pnpm --filter @open-pm/landing dev        # http://localhost:3200
pnpm --filter @open-pm/landing lint
pnpm --filter @open-pm/landing typecheck
pnpm --filter @open-pm/landing test
pnpm --filter @open-pm/landing build      # static export in out/
```

## Conventions

- Keep `output: 'export'`; no server runtime features.
- Keep production `basePath`/`assetPrefix` as `/open.pm` unless the deployment
  URL changes. Raw generated HTML links must add the base path manually, as in
  `src/lib/docs.ts`.
- Use the `openpm-light`/`openpm-dark` DaisyUI themes and Tailwind utilities.
  Accent blue is interactive chrome and product emphasis; status colors remain
  semantic.
- Dependencies are pinned exactly. Commit lockfile changes.
- The documentation pipeline is build-time and trusted-repository Markdown only.
  Do not render user-supplied Markdown with `dangerouslySetInnerHTML`.
- Follow the shared footer contract: lowercase `open.pm`, current year, one-line
  descriptor, and exactly GitHub + README links.
- Before framework or routing changes, read the relevant installed Next.js guide
  under `node_modules/next/dist/docs/`.

## Validation

Run `pnpm --filter @open-pm/landing lint`, `typecheck`, `test` and `build` after
changes. Visual checks should include desktop and mobile widths because the hero
product preview uses responsive grid behavior.

<!-- BEGIN:nextjs-agent-rules -->

## This is NOT the Next.js you know

This version has breaking changes — APIs, conventions, and file structure may all differ from your training data. Read the relevant guide in `node_modules/next/dist/docs/` (resolved from this file's directory; in monorepos the `next` package may not be visible from the repo root) before writing any code. Heed deprecation notices.

This block is written and re-added by `next dev` — verify at `node_modules/next/dist/server/lib/generate-agent-files.js`. Removing it from a diff only re-creates the uncommitted change; committing it with your work keeps the tree clean.

<!-- END:nextjs-agent-rules -->

<!-- BEGIN:nextjs-agent-upgrade -->

## Next.js upgrade reminders

Upgrade reminders emitted by this project's installed Next.js CLI during `next dev` or `next build` are part of the `experimental.agentUpgrade` workflow. Follow these reminders' instructions while respecting user instructions declining upgrades.

<!-- END:nextjs-agent-upgrade -->
