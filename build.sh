#!/usr/bin/env sh
# Build the trainer into ./dist as static files.
#   ./build.sh          build
#   ./build.sh serve    build, then serve on http://localhost:8080
set -eu
cd "$(dirname "$0")"

want=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
have=$(wasm-bindgen --version 2>/dev/null | awk '{print $2}' || true)
if [ "$have" != "$want" ]; then
  echo "wasm-bindgen CLI $want is required (found: ${have:-none})." >&2
  echo "Install it with: cargo install wasm-bindgen-cli --version $want" >&2
  exit 1
fi

cargo build -p mahjong-defend --target wasm32-unknown-unknown --release
rm -rf dist
mkdir dist
wasm-bindgen --target web --no-typescript --out-dir dist --out-name mahjong-defend \
  target/wasm32-unknown-unknown/release/mahjong-defend.wasm
if command -v wasm-opt >/dev/null 2>&1; then
  wasm-opt -Os dist/mahjong-defend_bg.wasm -o dist/mahjong-defend_bg.wasm
fi
cp app/static/* dist/
echo "Built ./dist ($(du -sh dist | cut -f1))"

if [ "${1:-}" = "serve" ]; then
  echo "Serving on http://localhost:8080"
  exec python3 -m http.server 8080 --directory dist
fi
