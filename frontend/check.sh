#!/usr/bin/env bash
# Builds the GDExtension and checks that every script loads (check_scripts.gd), the game package is
# complete and current (check_package.gd: its manifest matches the region tables, processed inputs
# and exporter code of the checkout), the smoke tests and the loading check (load_timing.gd: threaded
# load with progress against the blocking one) pass and the game starts and exits cleanly.
# Run it after any merge or change that touches sim/, frontend/ or pipeline/ (it also runs scripts/check_pipeline.sh:
# ruff and the pipeline unit tests).
# Usage: frontend/check.sh [fast [audio]]
#   fast: the steps for the work on a change (build, import, script and language checks, package, smoke test) with the
#   library of the debug build, which the Rust tests have built already; the library that was in frontend/bin/ comes back
#   at the end. "audio" adds the sound check. Without "fast" every step runs with the library as it is shipped. The full
#   list is the one of the rule in AGENTS.md: before a commit is merged (docs/testing.md).
# UPSTREAM_CHECK_JOBS (default 3): steps that run at the same time; 1 runs them one after the other.
# (The package is UPSTREAM_DATA or data/export/ybbs-opponitz; the game
# start needs xvfb-run and is skipped without it; the Greimpersdorf smoke test runs when
# data/export/ybbs-greimpersdorf exists.)
set -uo pipefail
tier="${1:-full}"
[[ "$tier" == full || "$tier" == fast ]] && [[ "${2:-}" == "" || "$tier ${2:-}" == "fast audio" ]] ||
    { echo "usage: frontend/check.sh [fast [audio]]" >&2; exit 2; }
jobs_max="${UPSTREAM_CHECK_JOBS:-3}"
# Godot never opens a window on the user's desktop from here: headless runs or xvfb with the x11 driver,
# and no Wayland display to fall back to.
unset WAYLAND_DISPLAY
here="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$here")"
godot="${GODOT:-$root/.tools/godot-4.7.2/Godot_v4.7.2-stable_linux.x86_64}"
# UPSTREAM_CHECK_LOGS=FOLDER keeps the output of every step there; without it the logs go with the run.
if [[ -n "${UPSTREAM_CHECK_LOGS:-}" ]]; then
    logs="$UPSTREAM_CHECK_LOGS"
    mkdir -p "$logs"
else
    logs="$(mktemp -d)"
fi
status=0
user_data="$(mktemp -d)"
failed="$user_data/failed"  # one file per failed step: the steps run in processes of their own
mkdir "$failed"
clean_up() { rm -rf "$user_data"; [[ -n "${UPSTREAM_CHECK_LOGS:-}" ]] || rm -rf "$logs"; }
trap clean_up EXIT
pattern="SCRIPT ERROR|Can't load the script|"'Parse Error|Failed to load script|Compile Error|not declared in the current scope|Invalid call|CHECK SCRIPTS FAIL|PACKAGE FAIL|BORDERS FAIL|CONTINENT FAIL|NAVIGATION FAIL|AUDIO FAIL|LICENCE FAIL|SAVE FAIL|CHARTS FAIL|CHART FAIL|PREVIEW FAIL|EXPLAIN FAIL|ANALYSIS FAIL|CLASS MARKS FAIL|ECONOMY FAIL|MARKET FAIL|LANGUAGE CHECK FAIL|LANGUAGE CATALOGUES FAIL|resources still in use at exit|instances were leaked at exit'

# seconds_since START: seconds since a value of EPOCHREALTIME, one decimal.
seconds_since() { awk -v a="${1/,/.}" -v b="${EPOCHREALTIME/,/.}" 'BEGIN { printf "%.1f", b - a }'; }

# step NAME EXPECT COMMAND...: runs COMMAND; fails on a script error in its output, or when
# EXPECT is not empty and missing from the output. Every step has its own folder for `user://` (settings, saves), so that
# steps at the same time, checks in other worktrees and the settings of the player do not reach each other.
step() {
    local name="$1" expect="$2" start="$EPOCHREALTIME" took
    shift 2
    mkdir -p "$user_data/$name"
    # (uv keeps its Python installations in XDG_DATA_HOME, so it gets the usual one.)
    ([[ "$1" == uv ]] || export XDG_DATA_HOME="$user_data/$name"; exec "$@") > "$logs/$name.log" 2>&1
    took="$(seconds_since "$start")"
    if grep -Eq "$pattern" "$logs/$name.log" || { [[ -n "$expect" ]] && ! grep -q "$expect" "$logs/$name.log"; }; then
        echo "FAIL $name ($took s)"
        grep -E "$pattern" -A2 "$logs/$name.log" | head -20
        [[ -n "$expect" ]] && tail -5 "$logs/$name.log"
        touch "$failed/$name"
    else
        echo "ok   $name ($took s)"
    fi
}

# together COMMAND...: runs COMMAND (a step, or a function with steps that need each other) beside the others, at most
# UPSTREAM_CHECK_JOBS at a time. Its lines come out in one piece when it ends. `finish` waits for all of them.
together() {
    if ((jobs_max <= 1)); then "$@"; return; fi
    while (($(jobs -rp | wc -l) >= jobs_max)); do wait -n || true; done
    { out="$("$@")"; echo "$out"; } &
}
finish() {
    wait
    [[ -z "$(ls "$failed")" ]] || status=1
}

start="$EPOCHREALTIME"
build=("$here/build.sh")
if [[ "$tier" == fast ]]; then
    build+=(--debug)
    library="$here/bin/libupstream_godot.so"
    # A hard link keeps the file: build.sh puts a new one in its place. Without a library before, none stays.
    if [[ -f "$library" ]]; then ln -f "$library" "$library.kept"; else rm -f "$library.kept"; fi
    give_back() { if [[ -f "$library.kept" ]]; then mv -f "$library.kept" "$library"; else rm -f "$library"; fi; }
    trap 'give_back; clean_up' EXIT
fi
"${build[@]}" > "$logs/build.log" 2>&1 || { echo "FAIL build"; tail -20 "$logs/build.log"; exit 1; }
echo "ok   build ($(seconds_since "$start") s)"
# The validation index (docs/validation.md) is generated from docs/validation/*.md.
if (cd "$root" && uv run -q --project pipeline python -I pipeline/validation_index.py --check) > "$logs/validation.log" 2>&1; then
    echo "ok   validation_index"
else
    echo "FAIL validation_index"; cat "$logs/validation.log"; status=1
fi
# The Python pipeline: ruff at zero findings and the unit tests (scripts/check_pipeline.sh).
start="$EPOCHREALTIME"
"$root/scripts/check_pipeline.sh" || status=1
echo "time check_pipeline ($(seconds_since "$start") s)"
# A fresh clone has no import cache yet: the first import parses the theme before it has imported the
# fonts it references ("referenced non-existent resource ... Kalam-Bold.ttf") and only the second one
# is clean. Build the cache once without checking its messages, then check the real import.
if [[ ! -d "$here/.godot/imported" ]]; then
    "$godot" --headless --path "$here" --import > "$logs/first-import.log" 2>&1 || true
    echo "ok   first import (fresh clone: import cache built)"
fi
# The import aborts on exit in this Godot version but writes the cache; only its messages count.
step import "" "$godot" --headless --path "$here" --import
gd=("$godot" --headless --path "$here" -s)
# The first game of a new library simulates the flood record of the package and keeps it in the user cache; the others read it.
step smoke "SMOKE OK" "${gd[@]}" res://scripts/smoke.gd
together step parse "CHECK SCRIPTS OK" "${gd[@]}" res://scripts/check_scripts.gd
together step theme "THEME OK" "${gd[@]}" res://scripts/make_theme.gd -- --check
together step charts "CHARTS OK" "${gd[@]}" res://scripts/chart_checks.gd
together step energy_regions "ENERGY REGIONS OK" "${gd[@]}" res://scripts/energy_regions_checks.gd
# The marks "From the record" and "Untested range" (docs/design/feature-classes.md), in English and German.
together step class_marks "CLASS MARKS OK" "${gd[@]}" res://scripts/class_mark_checks.gd
# The translation (docs/modules/language.md): every text has a German entry, nothing is cut off in German.
together step language_files "LANGUAGE CATALOGUES OK" uv run -q --no-project python -I "$here/tools/language.py" check
together step package "PACKAGE OK" "${gd[@]}" res://scripts/check_package.gd
if [[ "$tier" == fast ]]; then
    if [[ "${2:-}" == audio ]]; then together step audio "AUDIO OK" "${gd[@]}" res://scripts/audio_checks.gd; fi
    finish
    exit $status
fi

# Steps that belong together: the second needs the files of the first.
# Saved campaigns (docs/modules/save.md): one process plays and saves, a new one loads and goes on as the first.
save_steps() { # save_steps PREFIX [VARIABLE=VALUE...]
    local prefix="$1" saves
    shift
    saves="$(mktemp -d)"
    step "${prefix}save_write" "SAVE WRITE OK" env "$@" UPSTREAM_SAVES="$saves" UPSTREAM_SAVE_PHASE=write "${gd[@]}" res://scripts/save_checks.gd
    step "${prefix}save_continue" "SAVE OK" env "$@" UPSTREAM_SAVES="$saves" UPSTREAM_SAVE_PHASE=continue "${gd[@]}" res://scripts/save_checks.gd
    rm -rf "$saves"
}
# The Economy window (docs/modules/economy.md, "Window"): absent, with a note, on a package without the tables of the economic
# model, absent when the player refused the model, and complete, in English and German, in a game with it (invented tables of
# economy_fixture.py on the Opponitz package). A save of such a game goes on in a new process as the uninterrupted one.
economy_fixture() { # economy_fixture STEP FOLDER
    step "$1" "economy fixture" uv run -q --no-project python -I "$here/tools/economy_fixture.py" "$root/data/export/ybbs-opponitz" "$2"
    economy_game=(UPSTREAM_DATA="$2/ybbs-opponitz" UPSTREAM_REGIONS="$2/regions" UPSTREAM_ECONOMY_CHECK=on UPSTREAM_DEMAND_STRESS=1500)
}
economy_steps() {
    local fixture
    fixture="$(mktemp -d)"
    economy_fixture economy_fixture "$fixture"
    step economy_refused "ECONOMY OK" env UPSTREAM_DATA="$fixture/ybbs-opponitz" UPSTREAM_ECONOMY=off "${gd[@]}" res://scripts/economy_checks.gd
    save_steps economy_ UPSTREAM_DATA="$fixture/ybbs-opponitz"
    step economy "ECONOMY OK" env "${economy_game[@]}" "${gd[@]}" res://scripts/economy_checks.gd
    step preview_economy "PREVIEW OK" env "${economy_game[@]}" "${gd[@]}" res://scripts/preview_checks.gd
    step economy_language "ECONOMY OK" env "${economy_game[@]}" "${gd[@]}" res://scripts/economy_language_checks.gd
    rm -rf "$fixture"
}
# The accessors of the share market and of the simulated news (docs/modules/market.md) and the tab "Market" filled from them
# (charts, firms, news of every season; MARKET FAIL) in the same game with both on. A fixture of its own, because market_fixture.py changes the rules in the folder.
market_steps() {
    local fixture
    fixture="$(mktemp -d)"
    economy_fixture economy_fixture_market "$fixture"
    step market_fixture "market fixture" uv run -q --no-project python -I "$here/tools/market_fixture.py" "$fixture"
    step economy_market "ECONOMY OK" env "${economy_game[@]}" UPSTREAM_MARKET_CHECK=on "${gd[@]}" res://scripts/economy_checks.gd
    step economy_market_language "ECONOMY OK" env "${economy_game[@]}" UPSTREAM_MARKET_CHECK=on "${gd[@]}" res://scripts/economy_language_checks.gd
    step market "MARKET OK" env "${economy_game[@]}" "${gd[@]}" res://scripts/market_checks.gd
    rm -rf "$fixture"
}
# The national flat-rate ticket (docs/modules/economy.md, section 5e) in the same game, from 2023 with the recorded ticket in force: the tab
# "Travel this season", the preview in the Law window and the page Why, in English and German.
ticket_steps() {
    local fixture
    fixture="$(mktemp -d)"
    economy_fixture economy_fixture_ticket "$fixture"
    step ticket_fixture "ticket fixture" uv run -q --no-project python -I "$here/tools/ticket_fixture.py" "$fixture"
    step ticket "ECONOMY OK" env "${economy_game[@]}" UPSTREAM_MODE=scenario:ticket-check "${gd[@]}" res://scripts/ticket_checks.gd
    step ticket_language "ECONOMY OK" env "${economy_game[@]}" UPSTREAM_MODE=scenario:ticket-check "${gd[@]}" res://scripts/ticket_language_checks.gd
    rm -rf "$fixture"
}
# The same with the tickets of the nine states.
state_ticket_steps() {
    local fixture
    fixture="$(mktemp -d)"
    economy_fixture economy_fixture_state_ticket "$fixture"
    step state_ticket_fixture "ticket fixture" uv run -q --no-project python -I "$here/tools/ticket_fixture.py" "$fixture" states
    local game=("${economy_game[@]}" UPSTREAM_MODE=scenario:ticket-check UPSTREAM_STATE_TICKETS=on)
    step state_ticket "ECONOMY OK" env "${game[@]}" "${gd[@]}" res://scripts/ticket_checks.gd
    step state_ticket_language "ECONOMY OK" env "${game[@]}" "${gd[@]}" res://scripts/ticket_language_checks.gd
    rm -rf "$fixture"
}
# The recorded tickets as history in a game without their model, which is the default: from 2021, before the national ticket, to 2027.
ticket_history_steps() {
    local fixture
    fixture="$(mktemp -d)"
    economy_fixture economy_fixture_ticket_history "$fixture"
    step ticket_history_fixture "ticket fixture" uv run -q --no-project python -I "$here/tools/ticket_fixture.py" "$fixture" history
    step ticket_history "ECONOMY OK" env "${economy_game[@]}" UPSTREAM_MODE=scenario:ticket-history "${gd[@]}" res://scripts/ticket_history_checks.gd
    step ticket_history_language "ECONOMY OK" env "${economy_game[@]}" UPSTREAM_MODE=scenario:ticket-history "${gd[@]}" res://scripts/ticket_history_language_checks.gd
    rm -rf "$fixture"
}
# The accessors of the avalanche danger (docs/modules/avalanche.md): a note on a package without its tables, and levels with invented ones.
avalanche_steps() {
    local fixture
    fixture="$(mktemp -d)"
    step avalanche_off "AVALANCHE OK" "${gd[@]}" res://scripts/avalanche_checks.gd
    step avalanche_fixture "avalanche fixture" uv run -q --no-project python -I "$here/tools/avalanche_fixture.py" "$root/data/export/ybbs-opponitz" "$fixture"
    step avalanche "AVALANCHE OK" env UPSTREAM_DATA="$fixture/ybbs-opponitz" "${gd[@]}" res://scripts/avalanche_checks.gd
    rm -rf "$fixture"
}
# The start of the game with a window under xvfb.
game_step() {
    local runtime
    runtime="$(mktemp -d)"
    step game "" env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY XDG_RUNTIME_DIR="$runtime" UPSTREAM_SEASONS=2 UPSTREAM_SCREENSHOT="$logs/game.png" \
        xvfb-run -a -n "$((200 + RANDOM % 4000))" -s "-screen 0 1440x810x24" "$godot" --path "$here" --display-driver x11 --rendering-driver opengl3
    rm -rf "$runtime"
    [[ -f "$logs/game.png" ]] || { echo "FAIL game: no screenshot"; touch "$failed/game"; }
}

# The long ones first, so that they do not run alone at the end.
together step audio "AUDIO OK" "${gd[@]}" res://scripts/audio_checks.gd
together economy_steps
together market_steps
together ticket_steps
together state_ticket_steps
together ticket_history_steps
together avalanche_steps
# The larger Greimpersdorf package (more units, no lake from data) catches faults that the small
# Opponitz one hides; skipped when it has not been exported.
greim="$root/data/export/ybbs-greimpersdorf"
if [[ -f "$greim/manifest.json" ]]; then
    together step smoke_greimpersdorf "SMOKE OK" env UPSTREAM_DATA="$greim" UPSTREAM_SMOKE_NO_LAKE=1 "${gd[@]}" res://scripts/smoke.gd
else
    echo "skip smoke_greimpersdorf (no package at $greim)"
fi
together save_steps ""
together step theme_checks "THEME CHECK OK" "${gd[@]}" res://scripts/theme_checks.gd
together step loading "LOADING OK" "${gd[@]}" res://scripts/load_timing.gd
together step language "LANGUAGE CHECK OK" env UPSTREAM_LANG=de "${gd[@]}" res://scripts/language_checks.gd
# Modes: a scenario from its start year to its end with the debrief, free play, the sandbox.
together step smoke_modes "SMOKE MODES OK" "${gd[@]}" res://scripts/smoke_modes.gd
# Chain of causes, water balance, advisors and the guided tour (docs/modules/explain.md).
together step explain "EXPLAIN OK" "${gd[@]}" res://scripts/explain_checks.gd
together step explain_stress "EXPLAIN OK" env UPSTREAM_DEMAND_STRESS=1500 UPSTREAM_DEV_PRESET=gauges,weather,groundwater_model \
    "${gd[@]}" res://scripts/explain_checks.gd
# The preview "with and without the work" (docs/modules/actions.md): beside the running game, and it leaves the save as it was.
together step preview "PREVIEW OK" "${gd[@]}" res://scripts/preview_checks.gd
together step preview_de "PREVIEW OK" env UPSTREAM_LANG=de "${gd[@]}" res://scripts/preview_checks.gd
# The search for regions and the first goals (docs/modules/analysis.md).
together step analysis "ANALYSIS OK" "${gd[@]}" res://scripts/analysis_checks.gd
# The licence key in the front end (docs/modules/licence.md); the key itself is checked by the Rust tests.
together step licence "LICENCE OK" "${gd[@]}" res://scripts/licence_checks.gd
together step smoke_climate "SMOKE CLIMATE OK" "${gd[@]}" res://scripts/smoke_climate.gd
together step economy_off "ECONOMY OK" "${gd[@]}" res://scripts/economy_checks.gd
# Wheel, drag and edge of the map with real input events (docs/ui-design.md 4.7, "Moving the map").
together step navigation "NAVIGATION OK" "${gd[@]}" res://scripts/navigation_checks.gd
# National borders: in the package and drawn, for the default package and every exported one.
packages="$(find "$root/data/export" -mindepth 2 -maxdepth 2 -name borders.json -printf '%h:' 2> /dev/null)"
together step borders "BORDERS OK" env UPSTREAM_BORDER_PACKAGES="$packages" "${gd[@]}" res://scripts/border_checks.gd
# The continent drawn around the map (docs/modules/views.md, "The land around the map").
together step continent "CONTINENT OK" env UPSTREAM_BORDER_PACKAGES="$packages" "${gd[@]}" res://scripts/continent_checks.gd
if command -v xvfb-run > /dev/null; then together game_step; else echo "skip game start (no xvfb-run)"; fi
finish
exit $status
