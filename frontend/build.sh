#!/usr/bin/env bash
# Builds the GDExtension and copies it to frontend/bin/ where upstream.gdextension looks.
# Usage: frontend/build.sh [--debug]   (default: release build; CARGO_TARGET_DIR and RUSTFLAGS are honoured;
# UPSTREAM_FEATURES names Cargo features of upstream-godot, which scripts/release.sh sets to licence-required)
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$here")"
profile=release
flag=--release
if [[ "${1:-}" == "--debug" ]]; then profile=debug; flag=; fi
cargo build $flag -p upstream-godot ${UPSTREAM_FEATURES:+--features "$UPSTREAM_FEATURES"} --manifest-path "$root/Cargo.toml"
mkdir -p "$here/bin"
# Copy, then rename: a running game keeps its mapped library intact (new inode).
cp "${CARGO_TARGET_DIR:-$root/target}/$profile/libupstream_godot.so" "$here/bin/libupstream_godot.so.new"
mv -f "$here/bin/libupstream_godot.so.new" "$here/bin/libupstream_godot.so"
echo "copied $profile library to $here/bin/"
