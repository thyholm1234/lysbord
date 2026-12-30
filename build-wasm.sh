#!/usr/bin/env bash
# Rebuilds web/wasm from source. Needs Rust 1.95+ with the wasm32-unknown-unknown target and wasm-bindgen-cli 0.2.129.
# The built files are in the repo, so you only need this after changing engine/ or camera/.
set -euo pipefail
cd "$(dirname "$0")"
# The remapping keeps the names of folders on your computer out of the built files.
export RUSTFLAGS="-C target-feature=+simd128 --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/lysbord --remap-path-prefix=$HOME=/home"
for part in ${1:-engine camera}; do
  (cd "$part" && cargo build --release --target wasm32-unknown-unknown --lib)
  wasm-bindgen --target web --no-typescript --out-dir web/wasm --out-name "$part" "$part/target/wasm32-unknown-unknown/release/lysbord_$part.wasm"
  mv "web/wasm/${part}_bg.wasm" "web/wasm/$part.wasm"
  sed -i "s/${part}_bg\.wasm/$part.wasm/g" "web/wasm/$part.js"
done
ls -la web/wasm
