#!/usr/bin/env bash
# The checks of a change in two tiers (docs/testing.md). Every stage runs, also after a failure; the end lists the time and
# the result of each, and the exit code is 0 only when all passed. Logs: data/logs/gate/<stage>.log.
# Usage: scripts/gate.sh fast                       while working on a change: format, clippy, the Rust tests without the slow
#                                                   tier; the pipeline checks only if pipeline/ differs from main, the quick
#                                                   frontend checks (frontend/check.sh fast) only if frontend/ does, with the
#                                                   sound check only if the sounds or their code do, the slow tier only if
#                                                   sim/upstream-gpu/ does
#        scripts/gate.sh merge [--changed-results]  before a merge into main: the same for everything, the slow tier, every
#                                                   step of frontend/check.sh, and the save identity against main
#        scripts/gate.sh identity [--changed-results]   the save identity alone
#        scripts/gate.sh status                     the stages of the run of this worktree so far
#        scripts/gate.sh stop                       ends the run of this worktree and nothing else
#
# Save identity: `save_check compare` plays a campaign on the Ybbs and on the Austria package, saves it and lets a new process
# load it. The resumed run must equal the uninterrupted one, and both must equal those of main byte by byte. "Main" is the
# commit of main the branch contains (the merge base), so merge main first. Main is built once per commit and its runs are
# kept in $UPSTREAM_GATE_CACHE (default ~/.cache/upstream-gate) for all worktrees; a lock lets a second worktree wait
# instead of building the same again. Options of merge and identity:
#   --changed-results   a difference from main is reported and does not fail: for a branch that is meant to change results
#   --economy off       also the Austria campaign with the economic model refused: equal to main with it refused
#   --with SWITCHES     also the Austria campaign with switches set, e.g. austria/market:enabled=true,austria/news:enabled=true
#                       (scripts/region_switches.py): the resumed run equals the uninterrupted one, and both differ from the
#                       defaults, else the switches did nothing. Can be given several times
#   --start YEAR        the campaigns of the two options above start in this year, e.g. 1995 for models without earlier years
#
# A run has a process group of its own and goes on when the shell that started it ends; Ctrl-C ends it. One run per worktree.
# Environment: GATE_THREADS (3) threads of the tests and the campaigns and steps of the frontend check at a time,
# CARGO_BUILD_JOBS (4), GODOT as in frontend/check.sh.
set -uo pipefail
root="${UPSTREAM_GATE_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$root" || exit 1
logs="$root/data/logs/gate"
mkdir -p "$logs"
usage() { sed -n '2,12p' "$root/scripts/gate.sh" >&2; exit 2; }

tier="${1:-}"
shift || true
case "$tier" in
    fast | merge | identity) ;;
    status) cat "$logs/summary.txt"; exit ;;
    stop)
        # The lock tells a run from a number that another process has got since.
        if flock -n "$logs/lock" true; then echo "no run in $root"; exit 1; fi
        kill -TERM -- "-$(cat "$logs/pid")" && echo "stopped the run of $root"
        exit ;;
    *) usage ;;
esac
options=("$@")
changed_results=0
economy_off=0
switches=()
first_year=""
while (($#)); do
    [[ $tier != fast ]] || usage
    case "$1" in
        --changed-results) changed_results=1 ;;
        --economy) [[ "${2:-}" == off ]] || usage; economy_off=1; shift ;;
        --with) [[ -n "${2:-}" ]] || usage; switches+=("$2"); shift ;;
        --start) [[ "${2:-}" =~ ^[0-9]{4}$ ]] || usage; first_year="$2"; shift ;;
        *) usage ;;
    esac
    shift
done
# The run is a copy of this script in a session of its own: a merge that changes the script does not reach it, and neither does
# the end of the calling shell. Its name says whose run it is.
if [[ -z "${UPSTREAM_GATE_ROOT:-}" ]]; then
    exec 8> "$logs/lock"
    flock -n 8 || { echo "a run is going on in this worktree (scripts/gate.sh status, scripts/gate.sh stop)" >&2; exit 1; }
    copy="$logs/checks-of-$(basename "$root")"
    cp "$0" "$copy"
    UPSTREAM_GATE_ROOT="$root" setsid bash "$copy" "$tier" "${options[@]}" &
    run=$!
    trap 'kill -TERM -- "-$run"' INT
    # Interrupted by a signal, `wait` returns before the run has ended.
    while true; do wait "$run"; code=$?; kill -0 "$run" 2> /dev/null || exit "$code"; done
fi
echo $$ > "$logs/pid"
: > "$logs/summary.txt"
unset UPSTREAM_GATE_ROOT
# To the summary first, and to the caller from a shell of its own: the caller may be gone, and writing to it is then fatal.
say() { echo "$*" >> "$logs/summary.txt"; (echo "$*") 2> /dev/null || true; }
trap 'say "---- stopped"; exit 143' TERM
threads="${GATE_THREADS:-3}"
export UPSTREAM_CHECK_JOBS="${UPSTREAM_CHECK_JOBS:-$threads}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
unset DISPLAY WAYLAND_DISPLAY
renice -n 10 $$ > /dev/null 2>&1 || true
cache="${UPSTREAM_GATE_CACHE:-$HOME/.cache/upstream-gate}"
base="$(git merge-base HEAD main)"
failed=0
summary=()

# stage NAME COMMAND...: runs the command with its output in the log and prints result and seconds.
stage() {
    local name="$1" start=$SECONDS result=ok
    shift
    "$@" > "$logs/$name.log" 2>&1 || { [[ $? -gt 128 ]] && echo "error: ended by a signal from outside" >> "$logs/$name.log"; result=FAIL; failed=1; }
    summary+=("$(printf '%-4s %5d s  %s' "$result" $((SECONDS - start)) "$name")")
    say "${summary[-1]}"
    if [[ $result == FAIL ]]; then grep -E "^(FAIL|error|test .* FAILED)|panicked at|differ" "$logs/$name.log" | head -20 | while read -r line; do say "$line"; done; say "     log: $logs/$name.log"; fi
}
# Whether the branch or the working tree differs from main in one of the folders.
touches() { [[ -n "$(git diff --name-only "$base" -- "$@")$(git ls-files --others --exclude-standard -- "$@")" ]]; }

# What the sound check (74 s in real time) depends on.
sound=(frontend/assets/audio frontend/assets/music frontend/scripts/audio.gd frontend/scripts/music.gd
    frontend/scripts/audio_checks.gd scripts/fetch_audio.py scripts/make_sounds.py scripts/ambience_sources.cfg)

# The library, the program and the integration tests; not the examples, which clippy checks.
tests() { cargo test --workspace --tests -- --test-threads="$threads"; }
# The slow tier: every test marked `#[ignore = "slow tier"]`, and the examples in the documentation. All marked tests must
# have run: a mark that this does not find, or a test that a filter misses, fails the stage.
slow_tests() {
    local marks names ran
    marks="$(grep -rhE --include=*.rs '^ *#\[ignore = "slow tier"\]$' sim | wc -l)"
    names="$(grep -rhF -A3 --include=*.rs '#[ignore = "slow tier"]' sim | sed -n 's/^ *fn \([a-z0-9_]*\)().*/\1/p' | sort -u)"
    echo "slow tier: $marks tests"
    [[ "$(grep -c . <<< "$names")" == "$marks" ]] || { echo "error: the names of the slow tests are not clear: $names"; return 1; }
    [[ "$marks" -gt 0 ]] || return 0
    # shellcheck disable=SC2086
    cargo test --workspace --tests -- $names --ignored --test-threads="$threads" 2>&1 | tee "$logs/slow-tests.txt"
    [[ ${PIPESTATUS[0]} == 0 ]] || return 1
    ran="$(awk '/^test result/ { n += $4 } END { print n + 0 }' "$logs/slow-tests.txt")"
    [[ "$ran" -ge "$marks" ]] || { echo "error: $ran of $marks slow tests ran"; return 1; }
    cargo test --workspace --doc
}

# The save_check of main at commit $base, built from an archive of the commit: $cache/<commit>/{save_check,regions}.
build_main() {
    local to="$cache/$base" source
    [[ -x "$to/save_check" ]] && return
    source="$cache/source"
    rm -rf "$source"
    mkdir -p "$source" "$to"
    # With the time of now: an archive has the time of the commit, and after a build of an older main cargo would take the new sources as built.
    git archive "$base" | tar -xm -C "$source"
    CARGO_TARGET_DIR="$cache/target" cargo build --release --manifest-path "$source/Cargo.toml" -p upstream-godot --bin save_check || return 1
    rm -rf "$to/regions"
    cp -r "$source/regions" "$to/regions"
    cp "$cache/target/release/save_check" "$to/save_check.new" && mv "$to/save_check.new" "$to/save_check"
    # The commits before the last five are not needed any more.
    find "$cache" -mindepth 2 -maxdepth 2 -name save_check -printf '%T@ %h\n' | sort -rn | tail -n +6 | cut -d' ' -f2- | xargs -r rm -rf
}
# play PROGRAM REGIONS PACKAGE BEFORE AFTER FOLDER RUN [VARIABLE=VALUE...]: one campaign with its save; the last states go to FOLDER.
play() {
    local program="$1" regions="$2" package="$3" before="$4" after="$5" to="$6" run="$7"
    shift 7
    mkdir -p "$to"
    rm -f "$to"/*.msgpack
    env UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_COMPUTE=cpu RAYON_NUM_THREADS="$threads" UPSTREAM_REGIONS="$regions" UPSTREAM_SAVE_DUMP="$to" \
        "$@" "$program" compare "$package" "$before" "$after" "$run"
}
# Content of a package without its caches, for the key of the runs of main.
package_key() { (cd "$1" && find -L . -path ./cache -prune -o -type f -print0 | sort -z | xargs -0 sha256sum | sha256sum | cut -c1-16); }
# resumes NAME FOLDER: the resumed run equals the uninterrupted one.
resumes() {
    if cmp "$2/uninterrupted.msgpack" "$2/resumed.msgpack"; then echo "ok   $1: resumed = uninterrupted"; return; fi
    echo "FAIL $1: uninterrupted and resumed differ"
    return 1
}
# as_main NAME PACKAGE BEFORE AFTER RUN [VARIABLE=VALUE...]: a campaign of the branch and the same of main.
as_main() {
    local name="$1" package="$root/data/export/$2" before="$3" after="$4" run="$5" main_runs mine status=0 k
    shift 5
    [[ -f "$package/manifest.json" ]] || { echo "FAIL $name: no package at $package"; return 1; }
    main_runs="$cache/$base/$name-$(package_key "$package")"
    mine="$logs/identity-$name"
    ( flock 9
      [[ -f "$main_runs/done" ]] || { play "$cache/$base/save_check" "$cache/$base/regions" "$package" "$before" "$after" "$main_runs" "$run" "$@" && touch "$main_runs/done"; }
    ) 9> "$cache/$base/$name.lock" || { echo "FAIL $name: main"; return 1; }
    play "$program" "$root/regions" "$package" "$before" "$after" "$mine" "$run" "$@" || { echo "FAIL $name: the resumed run differs"; status=1; }
    resumes "$name" "$mine" || status=1
    for k in uninterrupted resumed; do
        if cmp "$main_runs/$k.msgpack" "$mine/$k.msgpack"; then
            echo "ok   $name $k = main ${base:0:7}"
            [[ $changed_results == 0 ]] || echo "note $name $k: no changed results here; this campaign does not reach the change"
        elif [[ $changed_results == 1 ]]; then
            echo "note $name $k differs from main ${base:0:7}"
        else
            echo "FAIL $name $k differs from main ${base:0:7}"; status=1
        fi
    done
    return $status
}
# switched NAME SWITCHES RUN DEFAULTS: a campaign of the branch with switches set, against the one with the defaults in DEFAULTS.
switched() {
    local mine="$logs/identity-$1" status=0
    rm -rf "$mine"
    uv run -q --no-project python -I "$root/scripts/region_switches.py" "$root/regions" "$mine/regions" "$2" || { echo "FAIL $1: switches $2"; return 1; }
    play "$program" "$mine/regions" "$root/data/export/austria" 12 4 "$mine" "$3" || { echo "FAIL $1: the resumed run differs"; status=1; }
    resumes "$1 ($2)" "$mine" || status=1
    if cmp -s "$mine/uninterrupted.msgpack" "$4/uninterrupted.msgpack"; then
        echo "FAIL $1: $2 changes nothing in this campaign, so it proves nothing (--start YEAR?)"; status=1
    fi
    return $status
}
identity() {
    local status=0 late="campaign:${first_year:+$first_year-}2100" defaults="$logs/identity-austria" i program="$logs/save_check"
    cargo build --release -p upstream-godot --bin save_check || return 1
    # A copy, so that a build beside the run does not change the program.
    cp "$root/target/release/save_check" "$program"
    mkdir -p "$cache"
    (flock 9; build_main) 9> "$cache/lock" || return 1
    as_main ybbs ybbs-greimpersdorf 560 30 campaign:2100 || status=1
    as_main austria austria 12 4 campaign:2100 || status=1
    if [[ -n "$first_year" ]]; then
        as_main "austria-$first_year" austria 12 4 "$late" || status=1
        defaults="$logs/identity-austria-$first_year"
    fi
    if [[ $economy_off == 1 ]]; then as_main "austria${first_year:+-$first_year}-economy-off" austria 12 4 "$late" UPSTREAM_ECONOMY=off || status=1; fi
    for i in "${!switches[@]}"; do switched "with-$((i + 1))" "${switches[i]}" "$late" "$defaults" || status=1; done
    return $status
}

if [[ $tier != identity ]]; then
    stage fmt cargo fmt --all --check
    stage clippy cargo clippy --workspace --all-targets -- -D warnings
    stage tests tests
fi
if [[ $tier == fast ]]; then
    if touches pipeline; then stage pipeline scripts/check_pipeline.sh; fi
    if touches "${sound[@]}"; then
        stage frontend frontend/check.sh fast audio
    elif touches frontend; then
        stage frontend frontend/check.sh fast
    fi
    if touches sim/upstream-gpu; then stage slow slow_tests; fi
elif [[ $tier == merge ]]; then
    stage slow slow_tests
    stage frontend frontend/check.sh
fi
if [[ $tier != fast ]]; then
    stage identity identity
    say "$(grep -E "^(note|ok) " "$logs/identity.log")"
fi
say "---- gate $tier, $(git rev-parse --abbrev-ref HEAD) $(git rev-parse --short HEAD) on main ${base:0:7}, load $(cut -d' ' -f1 /proc/loadavg), $SECONDS s"
for line in "${summary[@]}"; do say "$line"; done
exit $failed
