#!/usr/bin/env bash
# Tests a release archive made by scripts/release.sh: unpacks it into an empty folder and starts the game from
# another folder under xvfb with an empty environment (a temporary HOME, no UPSTREAM_DATA or UPSTREAM_REGIONS,
# no path of the repository). First without a licence key: the game must stop at the licence screen. Then with
# one: it plays two seasons and takes a screenshot.
# Usage: scripts/release_test.sh ARCHIVE.tar.xz [SCREENSHOT.png]
# The licence key is the file UPSTREAM_LICENCE_FILE, else a key for one day made here with the signing key of
# this machine (`upstream-cli licence issue`, docs/modules/licence.md; it is not written to the ledger).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$here")"
archive="$(realpath "$1")"
shot="$(realpath -m "${2:-release-test.png}")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/unpack" "$work/home" "$work/run" "$work/xdg"
key="${UPSTREAM_LICENCE_FILE:-}"
if [[ -z "$key" ]]; then
    key="$work/licence.key"
    cargo run -q --release -p upstream-cli --manifest-path "$root/Cargo.toml" -- \
        licence issue --name "Release test" --days 1 --id release-test --ledger /dev/null --out "$key"
fi
key="$(realpath "$key")"
tar -C "$work/unpack" -xf "$archive"
game="$(echo "$work"/unpack/upstream-*)"
cd "$work/run"
# play SCREENSHOT [NAME=VALUE]...: one start of the game; its messages go to $work/log.
play() {
    local picture="$1"
    shift
    env -i PATH=/usr/bin:/bin HOME="$work/home" XDG_RUNTIME_DIR="$work/xdg" UPSTREAM_SEASONS=2 UPSTREAM_SCREENSHOT="$picture" "$@" \
        xvfb-run -a -n "$((200 + RANDOM % 4000))" -s "-screen 0 1440x810x24" \
        "$game/upstream.x86_64" --display-driver x11 --rendering-driver opengl3 > "$work/log" 2>&1 || true
    grep -E "ERROR|SCRIPT ERROR|upstream:|screenshot" "$work/log" || true
}
play "${shot%.png}-no-key.png"
grep -q "upstream: no valid licence key" "$work/log" || { echo "FAIL: the game started without a licence key" >&2; exit 1; }
[[ -s "${shot%.png}-no-key.png" ]] || { echo "FAIL: no screenshot of the licence screen" >&2; exit 1; }
echo "ok: without a key the game stops at the licence screen (${shot%.png}-no-key.png)"
rm -f "$shot"
play "$shot" UPSTREAM_LICENCE_FILE="$key"
if grep -q "upstream: no valid licence key" "$work/log"; then echo "FAIL: the licence key was refused" >&2; exit 1; fi
[[ -s "$shot" ]] || { echo "FAIL: no screenshot" >&2; exit 1; }
echo "ok: $shot"
