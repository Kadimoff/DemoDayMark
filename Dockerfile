# syntax=docker/dockerfile:1
# munsif.im v2 (Rust, Leptos SSR + hydrate, Axum, PostgreSQL)
#
# Build:  docker build -t munsifim .
# Run:    docker run -p 3000:3000 -e DATABASE_URL=postgres://... -v munsifim-data:/data munsifim
# Seed:   docker run --rm -e DATABASE_URL=... -e DEMO_PASSWORD=... munsifim /app/munsifim seed

# ---------- build stage ----------
FROM rust:1-bookworm AS build
RUN rustup target add wasm32-unknown-unknown \
 && cargo install --locked cargo-leptos --version 0.3.12
WORKDIR /src
COPY . .
# pure domain tests run in the image build; DB tests need PostgreSQL and run in CI/locally
RUN cargo test -p domain --release \
 && cargo leptos build --release \
 && strip target/release/munsifim

# ---------- runtime stage ----------
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates postgresql-client \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home /app munsifim \
 && mkdir -p /data && chown munsifim /data
WORKDIR /app
COPY --from=build /src/target/release/munsifim /app/munsifim
COPY --from=build /src/target/site /app/site
COPY --from=build /src/style /app/style
ENV LEPTOS_OUTPUT_NAME=munsifim \
    LEPTOS_SITE_ROOT=/app/site \
    LEPTOS_SITE_PKG_DIR=pkg \
    LEPTOS_SITE_ADDR=0.0.0.0:3000 \
    STYLE_DIR=/app/style \
    DATA_DIR=/data \
    COOKIE_SECURE=1 \
    RUST_LOG=info,sqlx=warn
# optional: PRE_MIGRATE_CMD='pg_dump "$DATABASE_URL" -Fc -f /data/backups/pre-$(date +%s).dump'
VOLUME /data
EXPOSE 3000
USER munsifim
HEALTHCHECK --interval=30s --timeout=3s CMD ["/bin/bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/3000"]
CMD ["/app/munsifim"]
