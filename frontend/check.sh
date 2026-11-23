#!/usr/bin/env bash
# Builds the GDExtension and checks that every script loads (check_scripts.gd), the game package is
# complete and current (check_package.gd: its manifest matches the region tables, processed inputs
# and exporter code of the checkout), the smoke tests pass and the game starts and exits cleanly.
# Run it after any merge or change that touches sim/ or frontend/.
# Usage: frontend/check.sh   (the package is UPSTREAM_DATA or data/export/ybbs-opponitz; the game
# start needs xvfb-run and is skipped without it)
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$here")"
godot="${GODOT:-$root/.tools/godot-4.7.2/Godot_v4.7.2-stable_linux.x86_64}"
logs="$(mktemp -d)"
trap 'rm -rf "$logs"' EXIT
status=0
pattern="SCRIPT ERROR|Can't load the script|"'Parse Error|Failed to load script|Compile Error|not declared in the current scope|Invalid call|CHECK SCRIPTS FAIL|PACKAGE FAIL|resources still in use at exit|instances were leaked at exit'

# step NAME EXPECT COMMAND...: runs COMMAND; fails on a script error in its output, or when
# EXPECT is not empty and missing from the output.
step() {
    local name="$1" expect="$2"
    shift 2
    "$@" > "$logs/$name.log" 2>&1
    if grep -Eq "$pattern" "$logs/$name.log" || { [[ -n "$expect" ]] && ! grep -q "$expect" "$logs/$name.log"; }; then
        echo "FAIL $name"
        grep -E "$pattern" -A2 "$logs/$name.log" | head -20
        [[ -n "$expect" ]] && tail -5 "$logs/$name.log"
        status=1
    else
        echo "ok   $name"
    fi
}

"$here/build.sh" > "$logs/build.log" 2>&1 || { echo "FAIL build"; tail -20 "$logs/build.log"; exit 1; }
echo "ok   build"
# The import aborts on exit in this Godot version but writes the cache; only its messages count.
step import "" "$godot" --headless --path "$here" --import
step parse "CHECK SCRIPTS OK" "$godot" --headless --path "$here" -s res://scripts/check_scripts.gd
step package "PACKAGE OK" "$godot" --headless --path "$here" -s res://scripts/check_package.gd
step smoke "SMOKE OK" "$godot" --headless --path "$here" -s res://scripts/smoke.gd
step smoke_climate "SMOKE CLIMATE OK" "$godot" --headless --path "$here" -s res://scripts/smoke_climate.gd
if command -v xvfb-run > /dev/null; then
    step game "" env UPSTREAM_SEASONS=2 UPSTREAM_SCREENSHOT="$logs/game.png" \
        xvfb-run -a -s "-screen 0 1440x810x24" "$godot" --path "$here" --rendering-driver opengl3
    [[ -f "$logs/game.png" ]] || { echo "FAIL game: no screenshot"; status=1; }
else
    echo "skip game start (no xvfb-run)"
fi
exit $status
