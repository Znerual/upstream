#!/usr/bin/env bash
# Start the game.
#
#   scripts/play.sh                  the default package (frontend/scripts/data_paths.gd)
#   scripts/play.sh austria          data/export/austria (any folder under data/export/, or a path)
#   scripts/play.sh austria-5km      the 5 km map
#
# On hybrid laptops (an integrated GPU plus an NVIDIA GPU) OpenGL would draw on the integrated GPU: the
# project uses the compatibility renderer, and Mesa cannot load the NVIDIA driver. When `nvidia-smi` finds
# a GPU, the NVIDIA OpenGL library is used instead (PRIME render offload). UPSTREAM_NO_PRIME=1 turns this off.
# The simulation's own GPU path (wgpu, Vulkan) picks the discrete adapter by itself (docs/modules/gpu.md).
# GODOT=/path/to/godot overrides the binary of scripts/setup.sh.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
GODOT="${GODOT:-$ROOT/.tools/godot-4.7.2/Godot_v4.7.2-stable_linux.x86_64}"

if [[ $# -gt 0 ]]; then
    if [[ -d "$1" ]]; then
        export UPSTREAM_DATA="$(cd "$1" && pwd)"
    elif [[ -d "$ROOT/data/export/$1" ]]; then
        export UPSTREAM_DATA="$ROOT/data/export/$1"
    else
        echo "play.sh: no package '$1' (looked in $ROOT/data/export/)" >&2
        exit 1
    fi
    shift
fi

if [[ -z "${UPSTREAM_NO_PRIME:-}" ]] && command -v nvidia-smi >/dev/null 2>&1 && nvidia-smi -L >/dev/null 2>&1; then
    export __NV_PRIME_RENDER_OFFLOAD=1
    export __GLX_VENDOR_LIBRARY_NAME=nvidia
fi

exec "$GODOT" --path "$ROOT/frontend" "$@"
