#!/usr/bin/env bash
# Builds the GDExtension and checks that every script loads (check_scripts.gd), the game package is
# complete and current (check_package.gd: its manifest matches the region tables, processed inputs
# and exporter code of the checkout), the smoke tests and the loading check (load_timing.gd: threaded
# load with progress against the blocking one) pass and the game starts and exits cleanly.
# Run it after any merge or change that touches sim/, frontend/ or pipeline/ (it also runs scripts/check_pipeline.sh:
# ruff and the pipeline unit tests).
# Usage: frontend/check.sh   (the package is UPSTREAM_DATA or data/export/ybbs-opponitz; the game
# start needs xvfb-run and is skipped without it; the Greimpersdorf smoke test runs when
# data/export/ybbs-greimpersdorf exists)
set -uo pipefail
# Godot never opens a window on the user's desktop from here: headless runs or xvfb with the x11 driver,
# and no Wayland display to fall back to.
unset WAYLAND_DISPLAY
here="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$here")"
godot="${GODOT:-$root/.tools/godot-4.7.2/Godot_v4.7.2-stable_linux.x86_64}"
logs="$(mktemp -d)"
trap 'rm -rf "$logs"' EXIT
status=0
pattern="SCRIPT ERROR|Can't load the script|"'Parse Error|Failed to load script|Compile Error|not declared in the current scope|Invalid call|CHECK SCRIPTS FAIL|PACKAGE FAIL|BORDERS FAIL|CONTINENT FAIL|NAVIGATION FAIL|AUDIO FAIL|SAVE FAIL|CHARTS FAIL|CHART FAIL|PREVIEW FAIL|EXPLAIN FAIL|ANALYSIS FAIL|ECONOMY FAIL|MARKET FAIL|LANGUAGE CHECK FAIL|LANGUAGE CATALOGUES FAIL|resources still in use at exit|instances were leaked at exit'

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
# The validation index (docs/validation.md) is generated from docs/validation/*.md.
if (cd "$root" && uv run -q --project pipeline python -I pipeline/validation_index.py --check) > "$logs/validation.log" 2>&1; then
    echo "ok   validation_index"
else
    echo "FAIL validation_index"; cat "$logs/validation.log"; status=1
fi
# The Python pipeline: ruff at zero findings and the unit tests (scripts/check_pipeline.sh).
"$root/scripts/check_pipeline.sh" || status=1
# A fresh clone has no import cache yet: the first import parses the theme before it has imported the
# fonts it references ("referenced non-existent resource ... Kalam-Bold.ttf") and only the second one
# is clean. Build the cache once without checking its messages, then check the real import.
if [[ ! -d "$here/.godot/imported" ]]; then
    "$godot" --headless --path "$here" --import > "$logs/first-import.log" 2>&1 || true
    echo "ok   first import (fresh clone: import cache built)"
fi
# The import aborts on exit in this Godot version but writes the cache; only its messages count.
step import "" "$godot" --headless --path "$here" --import
step parse "CHECK SCRIPTS OK" "$godot" --headless --path "$here" -s res://scripts/check_scripts.gd
step theme "THEME OK" "$godot" --headless --path "$here" -s res://scripts/make_theme.gd -- --check
step charts "CHARTS OK" "$godot" --headless --path "$here" -s res://scripts/chart_checks.gd
step theme_checks "THEME CHECK OK" "$godot" --headless --path "$here" -s res://scripts/theme_checks.gd
# The translation (docs/modules/language.md): every text has a German entry, nothing is cut off in German.
step language_files "LANGUAGE CATALOGUES OK" uv run -q --no-project python -I "$here/tools/language.py" check
step language "LANGUAGE CHECK OK" env UPSTREAM_LANG=de "$godot" --headless --path "$here" -s res://scripts/language_checks.gd
step audio "AUDIO OK" "$godot" --headless --path "$here" -s res://scripts/audio_checks.gd
step package "PACKAGE OK" "$godot" --headless --path "$here" -s res://scripts/check_package.gd
step smoke "SMOKE OK" "$godot" --headless --path "$here" -s res://scripts/smoke.gd
step smoke_de "SMOKE OK" env UPSTREAM_LANG=de "$godot" --headless --path "$here" -s res://scripts/smoke.gd
# The larger Greimpersdorf package (more units, no lake from data) catches faults that the small
# Opponitz one hides; skipped when it has not been exported.
greim="$root/data/export/ybbs-greimpersdorf"
if [[ -f "$greim/manifest.json" ]]; then
    step smoke_greimpersdorf "SMOKE OK" env UPSTREAM_DATA="$greim" UPSTREAM_SMOKE_NO_LAKE=1 \
        "$godot" --headless --path "$here" -s res://scripts/smoke.gd
else
    echo "skip smoke_greimpersdorf (no package at $greim)"
fi
# National borders: in the package and drawn, for the default package and every exported one.
packages="$(find "$root/data/export" -mindepth 2 -maxdepth 2 -name borders.json -printf '%h:' 2> /dev/null)"
step borders "BORDERS OK" env UPSTREAM_BORDER_PACKAGES="$packages" "$godot" --headless --path "$here" -s res://scripts/border_checks.gd
# The continent drawn around the map (docs/modules/views.md, "The land around the map").
step continent "CONTINENT OK" env UPSTREAM_BORDER_PACKAGES="$packages" "$godot" --headless --path "$here" -s res://scripts/continent_checks.gd
# Wheel, drag and edge of the map with real input events (docs/ui-design.md 4.7, "Moving the map").
step navigation "NAVIGATION OK" "$godot" --headless --path "$here" -s res://scripts/navigation_checks.gd
step loading "LOADING OK" "$godot" --headless --path "$here" -s res://scripts/load_timing.gd
# Saved campaigns (docs/modules/save.md): one process plays and saves, a new one loads and goes on as the first.
saves="$(mktemp -d)"
step save_write "SAVE WRITE OK" env UPSTREAM_SAVES="$saves" UPSTREAM_SAVE_PHASE=write "$godot" --headless --path "$here" -s res://scripts/save_checks.gd
step save_continue "SAVE OK" env UPSTREAM_SAVES="$saves" UPSTREAM_SAVE_PHASE=continue "$godot" --headless --path "$here" -s res://scripts/save_checks.gd
rm -rf "$saves"
step smoke_climate "SMOKE CLIMATE OK" "$godot" --headless --path "$here" -s res://scripts/smoke_climate.gd
# Chain of causes, water balance, advisors and the guided tour (docs/modules/explain.md).
step explain "EXPLAIN OK" "$godot" --headless --path "$here" -s res://scripts/explain_checks.gd
step explain_stress "EXPLAIN OK" env UPSTREAM_DEMAND_STRESS=1500 UPSTREAM_DEV_PRESET=gauges,weather,groundwater_model \
    "$godot" --headless --path "$here" -s res://scripts/explain_checks.gd
# The preview "with and without the work" (docs/modules/actions.md): beside the running game, and it leaves the save as it was.
step preview "PREVIEW OK" "$godot" --headless --path "$here" -s res://scripts/preview_checks.gd
step preview_de "PREVIEW OK" env UPSTREAM_LANG=de "$godot" --headless --path "$here" -s res://scripts/preview_checks.gd
# The search for regions and the first goals (docs/modules/analysis.md).
step analysis "ANALYSIS OK" "$godot" --headless --path "$here" -s res://scripts/analysis_checks.gd
# The Economy window (docs/modules/economy.md, "Window"): absent, with a note, on a package without the tables of the economic
# model, absent when the player refused the model, and complete, in English and German, in a game with it (invented tables of
# economy_fixture.py on the Opponitz package). A save of such a game goes on in a new process as the uninterrupted one.
step economy_off "ECONOMY OK" "$godot" --headless --path "$here" -s res://scripts/economy_checks.gd
fixture="$(mktemp -d)"
step economy_fixture "economy fixture" uv run -q --no-project python -I "$here/tools/economy_fixture.py" "$root/data/export/ybbs-opponitz" "$fixture"
economy_game=(UPSTREAM_DATA="$fixture/ybbs-opponitz" UPSTREAM_REGIONS="$fixture/regions" UPSTREAM_ECONOMY_CHECK=on UPSTREAM_DEMAND_STRESS=1500)
step economy_refused "ECONOMY OK" env UPSTREAM_DATA="$fixture/ybbs-opponitz" UPSTREAM_ECONOMY=off "$godot" --headless --path "$here" -s res://scripts/economy_checks.gd
saves="$(mktemp -d)"
step economy_save_write "SAVE WRITE OK" env UPSTREAM_DATA="$fixture/ybbs-opponitz" UPSTREAM_SAVES="$saves" UPSTREAM_SAVE_PHASE=write "$godot" --headless --path "$here" -s res://scripts/save_checks.gd
step economy_save_continue "SAVE OK" env UPSTREAM_DATA="$fixture/ybbs-opponitz" UPSTREAM_SAVES="$saves" UPSTREAM_SAVE_PHASE=continue "$godot" --headless --path "$here" -s res://scripts/save_checks.gd
rm -rf "$saves"
step economy "ECONOMY OK" env "${economy_game[@]}" "$godot" --headless --path "$here" -s res://scripts/economy_checks.gd
step preview_economy "PREVIEW OK" env "${economy_game[@]}" "$godot" --headless --path "$here" -s res://scripts/preview_checks.gd
step economy_language "ECONOMY OK" env "${economy_game[@]}" "$godot" --headless --path "$here" -s res://scripts/economy_language_checks.gd
# The accessors of the share market and of the simulated news (docs/modules/market.md) in the same game with both on.
step market_fixture "market fixture" uv run -q --no-project python -I "$here/tools/market_fixture.py" "$fixture"
step economy_market "ECONOMY OK" env "${economy_game[@]}" UPSTREAM_MARKET_CHECK=on "$godot" --headless --path "$here" -s res://scripts/economy_checks.gd
step economy_market_language "ECONOMY OK" env "${economy_game[@]}" UPSTREAM_MARKET_CHECK=on "$godot" --headless --path "$here" -s res://scripts/economy_language_checks.gd
step market "MARKET OK" env "${economy_game[@]}" "$godot" --headless --path "$here" -s res://scripts/market_checks.gd
rm -rf "$fixture"
# Modes: a scenario from its start year to its end with the debrief, free play, the sandbox.
step smoke_modes "SMOKE MODES OK" "$godot" --headless --path "$here" -s res://scripts/smoke_modes.gd
if command -v xvfb-run > /dev/null; then
    runtime="$(mktemp -d)"
    step game "" env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY XDG_RUNTIME_DIR="$runtime" UPSTREAM_SEASONS=2 UPSTREAM_SCREENSHOT="$logs/game.png" \
        xvfb-run -a -n "$((200 + RANDOM % 4000))" -s "-screen 0 1440x810x24" "$godot" --path "$here" --display-driver x11 --rendering-driver opengl3
    rm -rf "$runtime"
    [[ -f "$logs/game.png" ]] || { echo "FAIL game: no screenshot"; status=1; }
else
    echo "skip game start (no xvfb-run)"
fi
exit $status
