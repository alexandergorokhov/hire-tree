#!/usr/bin/env bash
# Build the hosted demo: a static site (page + wasm + logo) into out/pages-demo.
# The page runs the real rule code (demo-local, ht_core::rules) as wasm in the
# browser: no server, nothing recorded. Publish the folder with any static
# host (GitHub Pages: see scripts/pages.sh).
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=out/pages-demo
cargo build --locked --release --target wasm32-unknown-unknown -p hire-tree-demo --lib
mkdir -p "$OUT"
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/hire_tree_demo.wasm" "$OUT/"
if command -v wasm-opt >/dev/null; then wasm-opt -Oz "$OUT/hire_tree_demo.wasm" -o "$OUT/hire_tree_demo.wasm"; fi
cp web/brand/sprout-256.png "$OUT/logo.png"
sed 's|<meta charset="utf-8">|<meta charset="utf-8">\n<meta name="ht-static" content="1">|' demo-local/src/page.html > "$OUT/index.html"
touch "$OUT/.nojekyll"
ls -la "$OUT"
echo "pages-demo: open $OUT/index.html through any static server (python3 -m http.server -d $OUT)"
