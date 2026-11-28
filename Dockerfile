# syntax=docker/dockerfile:1
# munsif.im v2 (Rust: Leptos SSR + hydrate, Axum, PostgreSQL)
#
# Build:   docker build -t munsifim .
# Run:     docker run -p 3000:3000 -e DATABASE_URL=postgres://... -v munsifim-data:/app/data munsifim
# Seed:    docker run --rm -e DATABASE_URL=... -e DEMO_PASSWORD=... munsifim seed
# Import:  docker run --rm -e DATABASE_URL=... -v munsifim-data:/app/data munsifim import-legacy /app/data/ignite.db --dry-run
#
# Network during the build: Docker Hub (base images), crates.io (cargo install +
# dependencies) and the Debian mirror (postgresql-client in the runtime stage).
# Nothing is downloaded from GitHub: wasm-bindgen and wasm-opt come from crates.io
# and cargo-leptos uses them from PATH. tools/docker-dryrun.sh replays these steps
# without Docker.

ARG RUST_IMAGE=rust:1.100.0-trixie
ARG RUNTIME_IMAGE=debian:trixie-20261123-slim

# ---------- build tools (cached until the versions change) ----------
FROM ${RUST_IMAGE} AS tools
# shared 12 GB host: more parallel rustc jobs get OOM-killed while linking the app crate
ARG CARGO_BUILD_JOBS=2
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS}
ENV CARGO_INCREMENTAL=0 \
    CARGO_TERM_COLOR=never
RUN rustup target add wasm32-unknown-unknown
# cargo-leptos as used locally; wasm-bindgen-cli must equal the wasm-bindgen
# crate in Cargo.lock; wasm-opt (binaryen) optimises the release wasm
RUN cargo install --locked cargo-chef --version 0.1.78 \
 && cargo install --locked cargo-leptos --version 0.3.12 \
 && cargo install --locked wasm-bindgen-cli --version 0.2.130 \
 && cargo install --locked wasm-opt --version 0.133.0 \
 && rm -rf /usr/local/cargo/registry/src
WORKDIR /src

# ---------- dependency recipe ----------
FROM tools AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# ---------- dependencies only (cached until Cargo.toml / Cargo.lock change) ----------
# cargo-leptos builds the wasm with --target-dir target/front and the server in target/
FROM tools AS deps
COPY --from=planner /src/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json -p server --bin munsifim \
 && cargo chef cook --profile wasm-release --target wasm32-unknown-unknown --target-dir target/front --recipe-path recipe.json \
      -p frontend --no-default-features --features hydrate

# ---------- application ----------
FROM deps AS build
COPY . .
# Coolify passes SOURCE_COMMIT when "Include Source Commit in Build" is on
ARG SOURCE_COMMIT=dev
ENV GIT_REV=${SOURCE_COMMIT}
RUN cargo leptos build --release --precompress \
 && strip target/release/munsifim \
 && test -s target/site/pkg/munsifim.wasm \
 && test -s target/site/pkg/munsifim.js

# ---------- runtime ----------
FROM ${RUNTIME_IMAGE} AS runtime
# pg_dump 17 (Debian trixie) for the pre-migration and pre-import backups;
# the PostgreSQL server must be version 17 or older (Coolify: postgres:17-alpine).
RUN apt-get update \
 && apt-get install -y --no-install-recommends postgresql-client-17 \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd --system --gid 10001 munsifim \
 && useradd --system --uid 10001 --gid 10001 --home-dir /app --shell /usr/sbin/nologin munsifim \
 && mkdir -p /app/data /app/bin \
 && chown -R munsifim:munsifim /app/data
WORKDIR /app
COPY --from=build /src/target/release/munsifim /app/munsifim
COPY --from=build /src/target/site /app/site
COPY --from=build /src/style /app/style
COPY --chmod=755 tools/docker/pre-migrate-backup.sh /app/bin/pre-migrate-backup.sh
ENV LEPTOS_OUTPUT_NAME=munsifim \
    LEPTOS_SITE_ROOT=/app/site \
    LEPTOS_SITE_PKG_DIR=pkg \
    LEPTOS_SITE_ADDR=0.0.0.0:3000 \
    STYLE_DIR=/app/style \
    DATA_DIR=/app/data \
    COOKIE_SECURE=1 \
    PG_DUMP=/usr/lib/postgresql/17/bin/pg_dump \
    PRE_MIGRATE_CMD=/app/bin/pre-migrate-backup.sh \
    BACKUP_KEEP=10 \
    RUST_LOG=info,sqlx=warn
VOLUME /app/data
EXPOSE 3000
USER munsifim:munsifim
HEALTHCHECK --interval=30s --timeout=5s --start-period=90s --retries=3 CMD ["/app/munsifim", "healthcheck"]
ENTRYPOINT ["/app/munsifim"]
