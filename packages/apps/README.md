# packages/apps — OpenPM applications

Web app for the open-source, self-hosted project and product manager — projects, kanban boards, sprints, roadmaps and workload.

## Platforms

| Path | App | Status |
| ---- | --- | ------ |
| [`web`](web/) | Next.js project-management app | active |

Future platforms slot in as sibling directories — `apps/mobile/…`,
`apps/desktop/<toolkit>/` — without touching shared logic.

## Conventions

- Apps consume the shared Rust crates in [`crates/`](../../crates/) by path dependency; domain logic lives there, never in the clients.
- Desktop packaging artifacts (`.app` bundles, DMGs, installers) are built per-app and published through the repo's release automation.
- Branding comes from the canonical sources in [`assets/branding/`](../../../assets/branding/) — never hand-edit generated icons or hand-draw replacements.
- No telemetry or analytics in any client.

## See also

- [`crates/`](../../crates/) — the shared Rust workspace
- [`packages/landing/`](../landing/) — the product landing site
