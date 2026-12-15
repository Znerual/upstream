#!/usr/bin/env bash
# Tests a release archive made by scripts/release.sh: unpacks it into an empty folder, starts the game from
# another folder under xvfb with an empty environment (a temporary HOME, no UPSTREAM_DATA or UPSTREAM_REGIONS,
# no path of the repository), plays two seasons and takes a screenshot.
# Usage: scripts/release_test.sh ARCHIVE.tar.xz [SCREENSHOT.png]
set -euo pipefail
archive="$(realpath "$1")"
shot="$(realpath -m "${2:-release-test.png}")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/unpack" "$work/home" "$work/run" "$work/xdg"
tar -C "$work/unpack" -xf "$archive"
game="$(echo "$work"/unpack/upstream-*)"
cd "$work/run"
env -i PATH=/usr/bin:/bin HOME="$work/home" XDG_RUNTIME_DIR="$work/xdg" UPSTREAM_SEASONS=2 UPSTREAM_SCREENSHOT="$shot" \
    xvfb-run -a -n "$((200 + RANDOM % 4000))" -s "-screen 0 1440x810x24" \
    "$game/upstream.x86_64" --display-driver x11 --rendering-driver opengl3 2>&1 | grep -E "ERROR|SCRIPT ERROR|upstream:|screenshot" || true
[[ -s "$shot" ]] || { echo "FAIL: no screenshot" >&2; exit 1; }
echo "ok: $shot"
