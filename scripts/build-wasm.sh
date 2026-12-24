#!/usr/bin/env bash
# Build the compiler and verifier for WebAssembly into packages/sdk/wasm.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/rust-env.sh

# The CLI must match the wasm-bindgen version in Cargo.lock exactly.
version=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p}' Cargo.lock)
bindgen=target/tools/bin/wasm-bindgen
if [[ "$("$bindgen" --version 2>/dev/null || true)" != "wasm-bindgen $version" ]]; then
  # It needs a newer compiler than the one pinned for this repository.
  RUSTUP_TOOLCHAIN=stable cargo install wasm-bindgen-cli --version "$version" --locked --root target/tools
fi

cargo build --release --locked -p zql-wasm --target wasm32-unknown-unknown
"$bindgen" target/wasm32-unknown-unknown/release/zql_wasm.wasm \
  --target web --out-dir packages/sdk/wasm --out-name zql
