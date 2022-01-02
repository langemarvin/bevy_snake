#!/bin/bash
set -e
echo "Creating web source files in directory ./public"
mkdir -p ./public
echo "Building bevy_snake.wasm"
cargo build --release --target wasm32-unknown-unknown
echo "Generating JavaScript bindings"
wasm-bindgen --out-dir ./public --no-typescript --target web target/wasm32-unknown-unknown/release/bevy_snake.wasm
echo "Copying assets from ./assets into ./public/assets"
rm -f -r ./public/assets
cp -r ./assets ./public
