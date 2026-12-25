#!/bin/bash
set -euo pipefail

if ! command -v wasm-opt >/dev/null 2>&1; then
    echo "wasm-opt is required for the web build (install Binaryen, e.g. brew install binaryen)." >&2
    exit 1
fi

echo "Creating web source files in directory ./public"
mkdir -p ./public
echo "Building bevy_snake.wasm"
cargo build --release --locked --target wasm32-unknown-unknown
echo "Generating JavaScript bindings"
wasm-bindgen --out-dir ./public --no-typescript --target web target/wasm32-unknown-unknown/release/bevy_snake.wasm
# Optimize only the published WASM after wasm-bindgen has generated its glue.
# Stripping the name section saves many megabytes without changing JS bindings.
wasm=./public/bevy_snake_bg.wasm
optimized=./public/bevy_snake_bg.opt.wasm
trap 'rm -f "$optimized"' EXIT
before=$(wc -c < "$wasm")
echo "Optimizing WebAssembly for download size"
wasm-opt -Oz --strip-debug --strip-producers "$wasm" -o "$optimized"
after=$(wc -c < "$optimized")
if (( after >= before )); then
    echo "WASM optimization did not reduce size; keeping original ($before bytes)"
    rm -f "$optimized"
else
    mv "$optimized" "$wasm"
    echo "WASM size: $before -> $after bytes"
fi

echo "Copying assets from ./assets into ./public/assets"
rm -f -r ./public/assets
cp -r ./assets ./public
