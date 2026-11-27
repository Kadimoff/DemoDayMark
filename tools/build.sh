#!/usr/bin/env bash
# Build without cargo-leptos (fallback). Produces the same layout:
#   target/release/munsifim          server binary
#   target/site/pkg/munsifim.js      hydrate JS glue
#   target/site/pkg/munsifim_bg.wasm hydrate wasm
#   target/site/...                  copy of public/
# Needs: rustup target wasm32-unknown-unknown and wasm-bindgen-cli with the same
# version as the wasm-bindgen crate in Cargo.lock:
#   cargo install --locked wasm-bindgen-cli --version "$(grep -A1 'name = "wasm-bindgen"' Cargo.lock | sed -n 's/version = "\(.*\)"/\1/p')"
# Note: when the server is built without cargo-leptos, Leptos expects the
# wasm file as <name>_bg.wasm, which is what wasm-bindgen writes here.
set -euo pipefail
cd "$(dirname "$0")/.."
PROFILE=${1:-release}
cargo build -p frontend --lib --target wasm32-unknown-unknown --no-default-features --features hydrate --profile wasm-release
mkdir -p target/site/pkg
wasm-bindgen --target web --no-typescript --out-dir target/site/pkg --out-name munsifim \
  target/wasm32-unknown-unknown/wasm-release/frontend.wasm
cp -r public/. target/site/
if [ "$PROFILE" = release ]; then
  cargo build -p server --bin munsifim --release
else
  cargo build -p server --bin munsifim
fi
echo "built: target/$PROFILE/munsifim and target/site"
