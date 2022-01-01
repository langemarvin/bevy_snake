#!/bin/bash
set -e
echo "Creating web source files in directory ./public"
rm -f -r ./public/*
mkdir -p ./public
echo "Building bevy_snake.wasm"
cargo build --release --target wasm32-unknown-unknown
echo "Generating JavaScript bindings"
wasm-bindgen --out-dir ./public --no-typescript --target web target/wasm32-unknown-unknown/release/bevy_snake.wasm
echo "Copying assets from ./assets into ./public/assets"
cp -r ./assets ./public
echo "Creating ./public/index.html"
SOURCE=$(cat << EOF
<!doctype html>
<html lang="en">
    <head>
        <meta charset="UTF-8">
        <meta name='viewport' content="width=device-width, initial-scale=1" />
        <title>Bevy Snake Game</title>
    </head>
    <body>
        <style>
            canvas {
                padding: 0;
                margin: auto;
                display: block;
                position: absolute;
                top: 0;
                bottom: 0;
                left: 0;
                right: 0;
            }
        </style>
        <script type="module" crossorigin="anonymous">
            import init from './bevy_snake.js';
            init()
        </script>
        <canvas id="bevy_snake" width="1200" height="800"></canvas>
    </body>
</html>
EOF
)
echo $SOURCE > ./public/index.html
