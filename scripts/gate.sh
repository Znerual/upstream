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
#
# Save identity: `save_check compare` plays a campaign on the Ybbs and on the Austria package, saves it and lets a new process
# load it. The resumed run must equal the uninterrupted one, and both must equal those of main byte by byte. "Main" is the
# commit of main the branch contains (the merge base), so merge main first. With --changed-results a difference from main is
# reported and does not fail: for a branch that is meant to change results. Main is built once per commit and its runs are
# kept in $UPSTREAM_GATE_CACHE (default ~/.cache/upstream-gate) for all worktrees; a lock lets a second worktree wait
# instead of building the same again.
# Environment: GATE_THREADS (3) threads of the tests and the campaigns, CARGO_BUILD_JOBS (4), GODOT as in frontend/check.sh.
set -uo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
tier="${1:-}"
changed_results=0
[[ "${2:-}" == --changed-results ]] && changed_results=1
case "$tier" in fast | merge | identity) ;; *) sed -n '2,10p' "$0" >&2; exit 2 ;; esac
threads="${GATE_THREADS:-3}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
unset DISPLAY WAYLAND_DISPLAY
renice -n 10 $$ > /dev/null 2>&1 || true
logs="$root/data/logs/gate"
mkdir -p "$logs"
cache="${UPSTREAM_GATE_CACHE:-$HOME/.cache/upstream-gate}"
base="$(git merge-base HEAD main)"
failed=0
summary=()

# stage NAME COMMAND...: runs the command with its output in the log and prints result and seconds.
stage() {
    local name="$1" start=$SECONDS result=ok
    shift
    "$@" > "$logs/$name.log" 2>&1 || { result=FAIL; failed=1; }
    summary+=("$(printf '%-4s %5d s  %s' "$result" $((SECONDS - start)) "$name")")
    echo "${summary[-1]}"
    if [[ $result == FAIL ]]; then grep -E "^(FAIL|error|test .* FAILED)|panicked at|differ" "$logs/$name.log" | head -20; echo "     log: $logs/$name.log"; fi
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
    git archive "$base" | tar -x -C "$source"
    CARGO_TARGET_DIR="$cache/target" cargo build --release --manifest-path "$source/Cargo.toml" -p upstream-godot --bin save_check || return 1
    rm -rf "$to/regions"
    cp -r "$source/regions" "$to/regions"
    cp "$cache/target/release/save_check" "$to/save_check.new" && mv "$to/save_check.new" "$to/save_check"
    # The commits before the last five are not needed any more.
    find "$cache" -mindepth 2 -maxdepth 2 -name save_check -printf '%T@ %h\n' | sort -rn | tail -n +6 | cut -d' ' -f2- | xargs -r rm -rf
}
# play PROGRAM REGIONS PACKAGE BEFORE AFTER FOLDER: one campaign with its save; the last states go to FOLDER.
play() {
    mkdir -p "$6"
    rm -f "$6"/*.msgpack
    env UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_COMPUTE=cpu RAYON_NUM_THREADS="$threads" UPSTREAM_REGIONS="$2" UPSTREAM_SAVE_DUMP="$6" \
        "$1" compare "$3" "$4" "$5" campaign:2100
}
# Content of a package without its caches, for the key of the runs of main.
package_key() { (cd "$1" && find -L . -path ./cache -prune -o -type f -print0 | sort -z | xargs -0 sha256sum | sha256sum | cut -c1-16); }
identity() {
    local status=0 name package before after main_runs mine
    cargo build --release -p upstream-godot --bin save_check || return 1
    mkdir -p "$cache"
    (flock 9; build_main) 9> "$cache/lock" || return 1
    for run in "ybbs ybbs-greimpersdorf 560 30" "austria austria 12 4"; do
        read -r name package before after <<< "$run"
        package="$root/data/export/$package"
        [[ -f "$package/manifest.json" ]] || { echo "FAIL $name: no package at $package"; status=1; continue; }
        main_runs="$cache/$base/$name-$(package_key "$package")"
        mine="$logs/identity-$name"
        ( flock 9
          [[ -f "$main_runs/done" ]] || { play "$cache/$base/save_check" "$cache/$base/regions" "$package" "$before" "$after" "$main_runs" && touch "$main_runs/done"; }
        ) 9> "$cache/$base/$name.lock" || { echo "FAIL $name: main"; status=1; continue; }
        play "$root/target/release/save_check" "$root/regions" "$package" "$before" "$after" "$mine" || { echo "FAIL $name: the resumed run differs"; status=1; }
        cmp "$mine/uninterrupted.msgpack" "$mine/resumed.msgpack" || { echo "FAIL $name: uninterrupted and resumed differ"; status=1; }
        for k in uninterrupted resumed; do
            if cmp "$main_runs/$k.msgpack" "$mine/$k.msgpack"; then
                echo "ok   $name $k = main ${base:0:7}"
            elif [[ $changed_results == 1 ]]; then
                echo "note $name $k differs from main ${base:0:7}"
            else
                echo "FAIL $name $k differs from main ${base:0:7}"; status=1
            fi
        done
    done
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
    grep -E "^(note|ok) " "$logs/identity.log"
fi
echo "---- gate $tier, $(git rev-parse --abbrev-ref HEAD) $(git rev-parse --short HEAD) on main ${base:0:7}, load $(cut -d' ' -f1 /proc/loadavg), $SECONDS s"
printf '%s\n' "${summary[@]}"
exit $failed
