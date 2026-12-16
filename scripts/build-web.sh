#!/usr/bin/env bash
# Builds the engine and the model runtime to WebAssembly for the web app.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --target wasm32-unknown-unknown -p web
cp target/wasm32-unknown-unknown/release/web.wasm web/khatwa.wasm
ls -l web/khatwa.wasm | awk '{print "web/khatwa.wasm:", $5, "bytes"}'
