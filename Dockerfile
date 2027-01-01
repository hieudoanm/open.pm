# syntax=docker/dockerfile:1

# ---- Rust API/build binary ----
FROM rust:1-bookworm AS backend
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release -p pm --locked

# ---- Static Next.js export ----
FROM node:26-bookworm-slim AS frontend
RUN npm install --global pnpm@12.30.1
WORKDIR /src
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml turbo.json ./
COPY packages/apps/cross/tauri/package.json packages/apps/cross/tauri/package.json
COPY packages/landing/package.json packages/landing/package.json
RUN pnpm install --frozen-lockfile --filter @open.pm/tauri...
COPY packages/apps/cross/tauri ./packages/apps/cross/tauri
RUN pnpm --filter @open.pm/tauri build

# ---- Self-contained runtime ----
FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates wget \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 999 openpm \
    && useradd --system --uid 999 --gid openpm --home-dir /data \
        --shell /usr/sbin/nologin openpm \
    && mkdir -p /data /opt/openpm/web \
    && chown openpm:openpm /data

COPY --from=backend /src/target/release/pm /usr/local/bin/pm
COPY --from=frontend /src/packages/apps/cross/tauri/out /opt/openpm/web

ENV HOST=0.0.0.0 \
    PORT=8080 \
    PM_DATA=/data \
    PM_WEB_DIST=/opt/openpm/web
VOLUME ["/data"]
EXPOSE 8080

USER openpm
CMD ["pm", "serve"]
