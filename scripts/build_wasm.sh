#!/usr/bin/env bash
set -euo pipefail
source "$HOME/.cargo/env"
cd /home/kora/mindtide

echo "=== Building Mindtide (Rust/Bevy -> wasm32-unknown-unknown) ==="
cargo build --release --target wasm32-unknown-unknown

# Ensure wasm-bindgen-cli matches the exact wasm-bindgen version in Cargo.lock
WB_VER=$(awk '/^name = "wasm-bindgen"$/{f=1;next} f && /^version = /{gsub(/"/,"",$3); print $3; exit}' Cargo.lock)
echo "Detected wasm-bindgen version in Cargo.lock: ${WB_VER}"

if ! command -v wasm-bindgen >/dev/null 2>&1 || [[ "$(wasm-bindgen --version | awk '{print $2}')" != "${WB_VER}" ]]; then
  echo "Installing matching wasm-bindgen-cli ${WB_VER}..."
  cargo install --locked wasm-bindgen-cli --version "${WB_VER}"
fi

mkdir -p /home/kora/mindtide/dist
wasm-bindgen \
  --out-dir /home/kora/mindtide/dist \
  --out-name mindtide \
  --target web \
  --no-typescript \
  /home/kora/mindtide/target/wasm32-unknown-unknown/release/mindtide.wasm

cp /home/kora/mindtide/web/index.html /home/kora/mindtide/dist/index.html
ls -lh /home/kora/mindtide/dist/
echo "=== Mindtide WASM build ready in /home/kora/mindtide/dist/ ==="
