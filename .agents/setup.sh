#!/usr/bin/env bash
set -euo pipefail

# Ensure non-interactive bash shells (via BASH_ENV) run ~/.bashrc exports.
sed -i '/case \$- in/,/esac/d' "$HOME/.bashrc" 2>/dev/null || true

APT_PACKAGES=(
  pkg-config
  libasound2-dev
  libudev-dev
  libwayland-dev
  libxkbcommon-dev
  libfontconfig-dev
  mesa-vulkan-drivers
  vulkan-tools
  xvfb
  xauth
  libx11-6
  libx11-xcb1
  libxcursor1
  libxi6
  libxrandr2
  libxkbcommon-x11-0
  libxrender1
  libxfixes3
  libsm6
  libgl1
  libxxf86vm1
  zstd
)

MISSING_APT=()
for pkg in "${APT_PACKAGES[@]}"; do
  if ! dpkg-query -W -f='${Status}\n' "$pkg" 2>/dev/null | grep -q "^install ok installed$"; then
    MISSING_APT+=("$pkg")
  fi
done

if [ "${#MISSING_APT[@]}" -gt 0 ]; then
  sudo DEBIAN_FRONTEND=noninteractive apt-get update -q
  sudo DEBIAN_FRONTEND=noninteractive apt-get install -qy --no-install-recommends "${MISSING_APT[@]}"
fi

# Python dependencies used by island baking, asset scripts, and kitchen tests.
if ! python3 -c "import numpy, PIL" 2>/dev/null; then
  python3 -m pip install --no-input -q numpy pillow
fi

# Install Blender 5.3.1 (required to read the repo's Blender 5.3 .blend files).
BLENDER_VER="5.3.1"
BLENDER_SERIES="5.3"
BLENDER_DIR="$HOME/.local/opt/blender-${BLENDER_VER}-linux-x64"
mkdir -p "$HOME/.local/bin" "$HOME/.local/opt"
if [ ! -x "$BLENDER_DIR/blender" ]; then
  curl -fsSL "https://download.blender.org/release/Blender${BLENDER_SERIES}/blender-${BLENDER_VER}-linux-x64.tar.xz" \
    | tar -xJ -C "$HOME/.local/opt"
fi
ln -sfn "$BLENDER_DIR/blender" "$HOME/.local/bin/blender"
grep -qxF 'export PATH="$HOME/.local/bin:$PATH"' "$HOME/.bashrc" \
  || echo 'export PATH="$HOME/.local/bin:$PATH"' >> "$HOME/.bashrc"
export PATH="$HOME/.local/bin:$PATH"

# Install Pillow into Blender's bundled Python for texture/preview scripts.
BLENDER_PY="$(echo "$BLENDER_DIR/${BLENDER_SERIES}/python/bin/python3"*)"
if ! "$BLENDER_PY" -c "import PIL" 2>/dev/null; then
  "$BLENDER_PY" -m pip install --no-input -q pillow
fi

# Pre-fetch Rust crate dependencies for the game and sound engine.
cargo fetch --locked
cargo fetch --locked --manifest-path sound/rust/Cargo.toml

blender --version | head -n 1
