.PHONY: install dev-api dev-ui dev verify fmt test build clean export assets

install:
	pnpm install

dev-api:
	cargo run -p pm -- serve

dev-ui:
	pnpm --filter @open-pm/app dev

dev:
	$(MAKE) -j2 dev-api dev-ui

fmt:
	cargo fmt --all
	pnpm format

test:
	cargo test --workspace
	pnpm test

build:
	cargo build --workspace
	pnpm build

verify:
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace
	pnpm lint
	pnpm typecheck
	pnpm test
	pnpm build

export:
	cargo run -p pm -- export openpm-backup.json

assets:
	./assets/svg-to-png.sh
	./assets/sync-assets.sh

clean:
	cargo clean
	rm -rf node_modules packages/app/node_modules packages/app/.next packages/app/out
