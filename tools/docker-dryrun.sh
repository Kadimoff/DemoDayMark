#!/usr/bin/env bash
# Replays the Dockerfile without Docker, to catch missing files and broken steps
# before Coolify builds the image.
#
#   tools/docker-dryrun.sh [WORKDIR]
#
# 1. build context: `git archive HEAD` (what Coolify clones), minus .dockerignore
# 2. tools: the versions pinned in the Dockerfile, `cargo install --locked` from
#    crates.io into a private root (kept between runs like the cached layer)
# 3. `cargo chef prepare` / `cargo chef cook` (server + wasm) in a dir that only
#    has recipe.json, then the sources on top and `cargo leptos build --release`
#    with an empty cargo-leptos cache: if cargo-leptos had to download anything
#    (GitHub), the run fails
# 4. runtime layout as in the image (/app -> $WORK/app) and a smoke test against
#    a throwaway database: health JSON, `munsifim healthcheck`, static files,
#    PRE_MIGRATE_CMD backup on a database with pending migrations (+ rotation),
#    root bootstrap from ROOT_PASSWORD_HASH (idempotent), LEGACY_IMPORT_PATH
#    import at start with the v16 fixture (idempotent)
#
# Env: DRYRUN_ADMIN_URL (postgres URL of a database to run CREATE DATABASE from,
# default TEST_DATABASE_URL), DRYRUN_PG_DUMP (pg_dump path), DRYRUN_PSQL,
# DRYRUN_TOOLS (tools root), KEEP=1 keeps $WORK, DRYRUN_REUSE=1 skips context,
# tools and build when $WORK/build already has a finished build (smoke only).
# Builds use CARGO_BUILD_JOBS from the environment (2-3 on a 12 GB host).
set -euo pipefail

# bash reads scripts while running: run from a copy so edits cannot break a long run
if [ -z "${DRYRUN_SELF:-}" ]; then
  DRYRUN_REPO=$(cd "$(dirname "$0")/.." && pwd)
  self=$(mktemp "${TMPDIR:-/tmp}/docker-dryrun.XXXXXX")
  cp "$0" "$self"
  DRYRUN_SELF=$self DRYRUN_REPO=$DRYRUN_REPO exec bash "$self" "$@"
fi
trap 'rm -f "$DRYRUN_SELF"' EXIT

REPO=$DRYRUN_REPO
WORK=${1:-${TMPDIR:-/tmp}/munsifim-docker-dryrun}
TOOLS=${DRYRUN_TOOLS:-$HOME/.cache/munsifim-docker-tools}
PORT=${DRYRUN_PORT:-3299}
ADMIN_URL=${DRYRUN_ADMIN_URL:-${TEST_DATABASE_URL:-postgres://munsifim@127.0.0.1:5460/munsifim_test}}
PSQL=${DRYRUN_PSQL:-psql}
PG_DUMP_BIN=${DRYRUN_PG_DUMP:-pg_dump}
DB=munsifim_dryrun_$$
step() { printf '\n=== %s\n' "$*"; }
fail() { echo "DRYRUN FAILED: $*" >&2; exit 1; }

dockerfile_ver() { # crate name -> version pinned in the Dockerfile
  grep -oE "cargo install --locked $1 --version [0-9.]+" "$REPO/Dockerfile" | awk '{print $NF}'
}

if [ "${DRYRUN_REUSE:-0}" = 1 ] && [ -x "$WORK/build/target/release/munsifim" ]; then
  step "reuse the build in $WORK/build"
  cd "$WORK/build"
  GIT_REV=$(git -C "$REPO" rev-parse --short HEAD)
  rm -rf "$WORK/app"
  mkdir -p "$WORK/app/bin" "$WORK/app/data"
else
step "context: git archive HEAD -> $WORK/src"
rm -rf "$WORK"
mkdir -p "$WORK/src" "$WORK/build" "$WORK/app/bin" "$WORK/app/data" "$WORK/cache"
git -C "$REPO" archive HEAD | tar -x -C "$WORK/src"
# apply .dockerignore (simple patterns only)
while read -r pat; do
  [ -z "$pat" ] && continue
  case "$pat" in \#*) continue ;; esac
  (cd "$WORK/src" && rm -rf -- $pat 2>/dev/null || true)
done < "$WORK/src/.dockerignore"
for f in Dockerfile Cargo.toml Cargo.lock migrations public style tools/docker/pre-migrate-backup.sh; do
  [ -e "$WORK/src/$f" ] || fail "$f is not in the build context (not committed?)"
done
grep -q '^ARG RUST_IMAGE=rust:1\.[0-9]*\.[0-9]*-' "$WORK/src/Dockerfile" || fail "rust image is not pinned"
RUST_IMG=$(sed -n 's/^ARG RUST_IMAGE=rust:\([0-9.]*\)-.*/\1/p' "$WORK/src/Dockerfile")
LOCAL_RUST=$(rustc --version | awk '{print $2}')
[ "$RUST_IMG" = "$LOCAL_RUST" ] || echo "note: Dockerfile rust $RUST_IMG, local rustc $LOCAL_RUST"
LOCK_WB=$(grep -A1 'name = "wasm-bindgen"' "$WORK/src/Cargo.lock" | sed -n 's/version = "\(.*\)"/\1/p')
[ "$(dockerfile_ver wasm-bindgen-cli)" = "$LOCK_WB" ] || fail "wasm-bindgen-cli $(dockerfile_ver wasm-bindgen-cli) in Dockerfile, $LOCK_WB in Cargo.lock"

step "tools (crates.io only) -> $TOOLS"
rustup target add wasm32-unknown-unknown >/dev/null
need() { # crate binary version [string the --version output must contain]
  local have want=${4:-$3}
  have=$("$TOOLS/bin/$2" --version 2>/dev/null | head -1 || true)
  if [[ "$have" != *"$want"* ]]; then
    echo "install $1 $3"
    cargo install --locked --quiet --root "$TOOLS" "$1" --version "$3"
  else
    echo "have $1 $3"
  fi
}
need cargo-chef cargo-chef "$(dockerfile_ver cargo-chef)"
need cargo-leptos cargo-leptos "$(dockerfile_ver cargo-leptos)"
need wasm-bindgen-cli wasm-bindgen "$(dockerfile_ver wasm-bindgen-cli)"
if [ -n "${DRYRUN_WASM_OPT:-}" ]; then
  # hosts without a C++ toolchain cannot build binaryen from the wasm-opt crate
  echo "wasm-opt from DRYRUN_WASM_OPT ($("$DRYRUN_WASM_OPT" --version)), NOT the Dockerfile version"
  ln -sf "$DRYRUN_WASM_OPT" "$TOOLS/bin/wasm-opt"
else
  need wasm-opt wasm-opt "$(dockerfile_ver wasm-opt)" "version $(dockerfile_ver wasm-opt | cut -d. -f2)"
fi
export PATH="$TOOLS/bin:$PATH"
# Docker's HOME has no cargo-leptos cache: use an empty one
export XDG_CACHE_HOME="$WORK/cache"
export CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never

step "planner: cargo chef prepare"
(cd "$WORK/src" && cargo chef prepare --recipe-path "$WORK/build/recipe.json")

step "deps: cargo chef cook (server, wasm)"
cd "$WORK/build"
cargo chef cook --release --recipe-path recipe.json -p server --bin munsifim
cargo chef cook --profile wasm-release --target wasm32-unknown-unknown --target-dir target/front --recipe-path recipe.json \
  -p frontend --no-default-features --features hydrate

step "build: sources on top, cargo leptos build --release"
cp -a "$WORK/src/." "$WORK/build/"
export GIT_REV=$(git -C "$REPO" rev-parse --short HEAD)
cargo leptos build --release --precompress
if command -v strip >/dev/null; then strip target/release/munsifim; else echo "strip not on this host (the image has binutils), skipped"; fi
test -s target/site/pkg/munsifim.wasm || fail "no wasm"
test -s target/site/pkg/munsifim.js || fail "no js"
if [ -n "$(ls -A "$WORK/cache/cargo-leptos" 2>/dev/null)" ]; then
  fail "cargo-leptos downloaded tools into its cache (network beyond crates.io): $(ls "$WORK/cache/cargo-leptos")"
fi
echo "binary $(du -h target/release/munsifim | cut -f1), wasm $(du -h target/site/pkg/munsifim.wasm | cut -f1)"
fi

step "runtime layout"
cp target/release/munsifim "$WORK/app/munsifim"
cp -a target/site "$WORK/app/site"
cp -a "$WORK/src/style" "$WORK/app/style"
install -m 755 "$WORK/src/tools/docker/pre-migrate-backup.sh" "$WORK/app/bin/pre-migrate-backup.sh"
A="$WORK/app"
# same ENV as the image, with /app -> $WORK/app and a local port
run_env=(
  LEPTOS_OUTPUT_NAME=munsifim LEPTOS_SITE_ROOT="$A/site" LEPTOS_SITE_PKG_DIR=pkg
  LEPTOS_SITE_ADDR="127.0.0.1:$PORT" STYLE_DIR="$A/style" DATA_DIR="$A/data" COOKIE_SECURE=1
  PG_DUMP="$PG_DUMP_BIN" PRE_MIGRATE_CMD="$A/bin/pre-migrate-backup.sh" BACKUP_KEEP=10
  RUST_LOG=info,sqlx=warn
)

step "smoke: throwaway database $DB"
PREFIX=${ADMIN_URL%/*}
URL="$PREFIX/$DB"
"$PSQL" "$ADMIN_URL" -qc "create database $DB" >/dev/null
cleanup() {
  [ -n "${SPID:-}" ] && kill "$SPID" 2>/dev/null || true
  "$PSQL" "$ADMIN_URL" -qc "drop database if exists $DB with (force)" >/dev/null 2>&1 || true
  [ "${KEEP:-0}" = 1 ] || rm -rf "$WORK"
}
trap cleanup EXIT

# a database with only the first migration applied: start-up must back up first
FIRST=$(ls "$WORK/src/migrations" | sort | head -1)
V=$((10#$(echo "$FIRST" | cut -d_ -f1)))
SUM=$(sha384sum "$WORK/src/migrations/$FIRST" | cut -d' ' -f1)
"$PSQL" "$URL" -q -v ON_ERROR_STOP=1 -f "$WORK/src/migrations/$FIRST" >/dev/null
"$PSQL" "$URL" -q -v ON_ERROR_STOP=1 >/dev/null <<SQL
create table _sqlx_migrations (version bigint primary key, description text not null,
  installed_on timestamptz not null default now(), success boolean not null,
  checksum bytea not null, execution_time bigint not null);
insert into _sqlx_migrations (version, description, success, checksum, execution_time)
  values ($V, 'init', true, decode('$SUM', 'hex'), 0);
SQL
mkdir -p "$A/data/backups"
for i in $(seq 1 11); do touch -d "2026-01-01 00:00:$((10 + i))" "$A/data/backups/pre-migrate-old$i.dump"; done

HASH=$(env NEW_PASSWORD=dryrun-root-pass "$A/munsifim" hash-password)
start() {
  (cd "$A" && exec env "${run_env[@]}" DATABASE_URL="$URL" ROOT_USERNAME=dryroot ROOT_PASSWORD_HASH="$HASH" \
     LEGACY_IMPORT_PATH="$WORK/src/crates/server/tests/fixtures/legacy/v16.db" \
     "$A/munsifim" >>"$WORK/server.log" 2>&1) &
  SPID=$!
  for _ in $(seq 1 60); do
    curl -sf "http://127.0.0.1:$PORT/api/health" >/dev/null && return 0
    kill -0 "$SPID" 2>/dev/null || { tail -30 "$WORK/server.log"; fail "server exited"; }
    sleep 0.5
  done
  tail -30 "$WORK/server.log"; fail "server not healthy"
}
stop() { kill "$SPID"; wait "$SPID" 2>/dev/null || true; SPID=
  for _ in $(seq 1 20); do curl -sf "http://127.0.0.1:$PORT/api/health" >/dev/null || return 0; sleep 0.5; done; fail "server still answering after stop"; }

start
H=$(curl -s "http://127.0.0.1:$PORT/api/health")
echo "health: $H"
echo "$H" | grep -q '"ok":true' || fail "health not ok"
echo "$H" | grep -q '"root_bootstrap":"created"' || fail "root not created"
echo "$H" | grep -q '"status":"imported"' || fail "legacy import not done"
echo "$H" | grep -q '"ranking_equal":true' || fail "legacy ranking not equal"
env "${run_env[@]}" "$A/munsifim" healthcheck || fail "healthcheck subcommand"
for p in / /login /pkg/munsifim.wasm /pkg/munsifim.js /style/munsif.css /style/demoday.css /dd/pdfjs/pdf.min.mjs /admin; do
  code=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT$p")
  case "$code" in 200|303|307|308) echo "$p $code" ;; *) fail "$p -> $code" ;; esac
done
ls "$A/data/backups"/pre-migrate-2*.dump >/dev/null 2>&1 || fail "no pre-migrate backup"
n=$(ls "$A/data/backups"/pre-migrate-*.dump | wc -l)
[ "$n" -eq 10 ] || fail "backup rotation: $n dumps, expected 10"
ls "$A/data/backups"/pre-import-*.sql >/dev/null 2>&1 || fail "no pre-import backup"
grep -q 'legacy import: schema v16' "$WORK/server.log" || fail "no import summary in the log"
stop

# second start: nothing pending, nothing imported again, root kept
start
H=$(curl -s "http://127.0.0.1:$PORT/api/health")
echo "health (restart): $H"
echo "$H" | grep -q '"root_bootstrap":"exists"' || fail "root bootstrap not idempotent"
echo "$H" | grep -q '"status":"already_imported"' || fail "import not idempotent"
stop
[ "$(ls "$A/data/backups"/pre-migrate-*.dump | wc -l)" -eq 10 ] || fail "backup on a start without pending migrations"
echo
echo "DRYRUN OK (rev $GIT_REV)"
