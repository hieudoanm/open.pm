.PHONY: install dev-api dev-ui dev verify fmt test coverage build clean export assets

install:
	pnpm install

dev-api:
	cargo run -p pm -- serve

dev-ui:
	pnpm --filter @open.pm/tauri dev

dev:
	$(MAKE) -j2 dev-api dev-ui

fmt:
	cargo fmt --all
	pnpm format

test:
	cargo test --workspace
	pnpm test

coverage:
	cargo llvm-cov -p pm-core --all-targets --summary-only --fail-under-lines 80
	cargo llvm-cov -p pm-store --all-targets --summary-only --fail-under-lines 80
	cargo llvm-cov -p pm-server --all-targets --summary-only --fail-under-lines 80
	cargo llvm-cov -p pm --all-targets --summary-only --fail-under-lines 80
	pnpm --filter @open.pm/tauri test:coverage
	pnpm --filter @open.pm/landing test:coverage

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
	rm -rf node_modules packages/apps/cross/tauri/node_modules packages/apps/cross/tauri/.next packages/apps/cross/tauri/out
