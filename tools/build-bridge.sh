#!/usr/bin/env sh
# Builds the godot-bridge GDExtension and copies it to godot/bin/linux/.
# Usage (project root): ./tools/build-bridge.sh [--release]
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
profile_dir=debug
release_flag=""
if [ "${1:-}" = "--release" ]; then
    profile_dir=release
    release_flag="--release"
fi

cd "$root"
# shellcheck disable=SC2086
cargo build -p godot-bridge $release_flag
mkdir -p godot/bin/linux
cp "target/$profile_dir/libgodot_bridge.so" godot/bin/linux/
echo "Copied $profile_dir libgodot_bridge.so to godot/bin/linux"
