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
#        scripts/gate.sh warm [--economy off] [--start YEAR] [--seasons N]   plays the campaigns of the head of main into the store, so
#                                                   that no gate waits for them: in main after every merge. After a merge that gives main
#                                                   the sources that the gate of the branch has checked, there is nothing left to play
#        scripts/gate.sh status                     the stages of the run of this worktree so far, and the store
#        scripts/gate.sh stop                       ends the run of this worktree and nothing else
#
# Save identity: `save_check compare` plays a campaign, saves it and lets a new process load it. The resumed run must equal the
# uninterrupted one, and both must equal those of main byte by byte. Three campaigns: the Ybbs, Austria from 1950, and Austria
# from 2023 into the years in which the economic model acts on the game (from 2028). The last one must have met a closed transport
# link, an economic loss, two winters and a summer after its save, else it fails, because it would prove nothing.
# "Main" is the commit of main the branch contains (the merge base), so merge main first. The programs and the campaigns of main and of
# the branch are kept in one store for all worktrees, by the contents of what they are made of (scripts/campaign_store.sh, docs/testing.md):
# what has been played once with the same sources, package, tables, arguments and variables is not played again. The summary says what was
# kept and what was played. scripts/campaign_cache.sh uses the same store for campaigns outside the gate.
# Options of merge and identity:
#   --changed-results   for a branch that is meant to change results: a difference from main is reported and does not fail, but a
#                       campaign that reaches the simulated economy and equals main does. When the loader of main's program rejects
#                       the package (`save_check` exits with 3, e.g. a parameter that main does not know), a note says so and the
#                       campaign is not compared with main; that of the branch is played and checked all the same. Every other
#                       failure of main's run fails, as does this one without --changed-results
#   --economy off       also Austria from 2023 with the economic model refused: equal to main with it refused
#   --with SWITCHES     also Austria from 2023 with switches set, e.g. austria/market:enabled=true,austria/news:enabled=true
#                       (scripts/region_switches.py): the resumed run equals the uninterrupted one, and it differs from the
#                       defaults, else the switches did nothing. Can be given several times
#   --with-elections SWITCHES
#                       as --with, for switches that act only on elections: the other campaigns keep the office whatever the
#                       election says (UPSTREAM_DEV_KEEP_OFFICE), these do not. The defaults are played the same way for the
#                       comparison
#   --start YEAR, --seasons N
#                       one more Austria campaign against main, and the two options above on it: from this year (default 2023, not
#                       after the last year of the record of the package) and this long (default 28, at least 7), the last 6 seasons
#                       after the save. 28 seasons from 2023 end in winter 2029/30; the simulated economy begins in spring 2028
#
# A run has a process group of its own and goes on when the shell that started it ends; Ctrl-C ends it. One run per worktree.
# Environment: GATE_THREADS (3) threads of the tests and the campaigns and steps of the frontend check at a time,
# CARGO_BUILD_JOBS (4), GODOT as in frontend/check.sh, UPSTREAM_GATE_CACHE (~/.cache/upstream-gate), and the limits of the store
# UPSTREAM_GATE_CACHE_GB (8), UPSTREAM_GATE_CACHE_DAYS (7), UPSTREAM_GATE_CACHE_RUNS (1000), UPSTREAM_GATE_CACHE_PROGRAMS (24).
set -uo pipefail
root="${UPSTREAM_GATE_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$root" || exit 1
logs="$root/data/logs/gate"
mkdir -p "$logs"
usage() { sed -n '2,15p' "$root/scripts/gate.sh" >&2; exit 2; }

threads="${GATE_THREADS:-3}"
# Beside this script: the copy of a run has its own.
# shellcheck source=scripts/campaign_store.sh
source "$(dirname "${BASH_SOURCE[0]}")/campaign_store.sh" || exit 1

tier="${1:-}"
shift || true
case "$tier" in
    fast | merge | identity | warm) ;;
    status) [[ ! -f "$logs/summary.txt" ]] || cat "$logs/summary.txt"; store_state; exit ;;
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
elections=()
first_year=""
length=""
while (($#)); do
    [[ $tier != fast ]] || usage
    [[ $tier != warm || "$1" != --changed-results && "$1" != --with && "$1" != --with-elections ]] || usage
    case "$1" in
        --changed-results) changed_results=1 ;;
        --economy) [[ "${2:-}" == off ]] || usage; economy_off=1; shift ;;
        --with) [[ -n "${2:-}" ]] || usage; switches+=("$2"); shift ;;
        --with-elections) [[ -n "${2:-}" ]] || usage; elections+=("$2"); shift ;;
        --start) [[ "${2:-}" =~ ^[0-9]{4}$ ]] || usage; first_year="$2"; shift ;;
        --seasons) [[ "${2:-}" =~ ^[0-9]+$ && "$2" -ge 7 ]] || usage; length="$2"; shift ;;
        *) usage ;;
    esac
    shift
done
if [[ -n "$first_year" ]]; then
    dates="$root/data/export/austria/dates.txt"
    [[ -f "$dates" ]] || { echo "no package at $(dirname "$dates")" >&2; exit 2; }
    from="$(head -c 4 "$dates")"
    to="$(tail -n 1 "$dates" | head -c 4)"
    if ((first_year < from || first_year > to)); then
        echo "--start $first_year: the record of the Austria package covers $from to $to, and a campaign starts in one of these years." \
            "For later years play longer from $to: --start $to --seasons N (4 a year)" >&2
        exit 2
    fi
fi
# The run is a copy of this script in a session of its own: a merge that changes the script does not reach it, and neither does
# the end of the calling shell. Its name says whose run it is.
if [[ -z "${UPSTREAM_GATE_ROOT:-}" ]]; then
    exec 8> "$logs/lock"
    flock -n 8 || { echo "a run is going on in this worktree (scripts/gate.sh status, scripts/gate.sh stop)" >&2; exit 1; }
    copy="$logs/checks-of-$(basename "$root")"
    cp "$0" "$copy"
    cp "$root/scripts/campaign_store.sh" "$logs/campaign_store.sh"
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
export UPSTREAM_CHECK_JOBS="${UPSTREAM_CHECK_JOBS:-$threads}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
unset DISPLAY WAYLAND_DISPLAY
renice -n 10 $$ > /dev/null 2>&1 || true
if [[ $tier == warm ]]; then base="$(git rev-parse main)"; else base="$(git merge-base HEAD main)"; fi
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

settings=(UPSTREAM_DEV_KEEP_OFFICE=1)
# met FOLDER NUMBER: from the line "simulated economy after the save" of a run its seasons (1), winters (2), summers (3),
# transport closures (4) and the loss in million EUR (6).
met() { sed -n 's/^simulated economy after the save: //p' "$1/stdout" | grep -oE -- '-?[0-9]+(\.[0-9]+)?' | sed -n "$2p"; }
# resumes NAME FOLDER: the resumed run equals the uninterrupted one.
resumes() {
    if cmp "$2/uninterrupted.msgpack" "$2/resumed.msgpack"; then echo "ok   $1: resumed = uninterrupted"; return; fi
    echo "FAIL $1: uninterrupted and resumed differ"
    return 1
}
# compare SIDE NAME PACKAGE CONTENT TABLES TABLES_KEY FOLDER: `save_check compare` with the arrays $played and $variables, for "main" or for
# the "branch"; its output and last states go to FOLDER.
compare() {
    local side="$1" sources from label arguments=(compare PACKAGE "${played[@]}")
    if [[ $side == main ]]; then
        sources="$main_sources" from="$base" label="main ${base:0:7} $2"
    else
        sources="$branch_sources" from=tree label="branch $2"
    fi
    variables+=(UPSTREAM_SAVE_DUMP=.)
    campaign "$label" save_check "$sources" "$from" "$3" "$4" "$5" "$6" "$7"
}
# as_main NAME PACKAGE BEFORE AFTER RUN [VARIABLE=VALUE...]: a campaign of main and the same of the branch; `warm` ends after main.
as_main() {
    local name="$1" package="$root/data/export/$2" played=("${@:3:3}") variables=("${settings[@]}" "${@:6}") mine="$logs/identity-$1" theirs="" unread="" status=0 k content
    [[ -f "$package/manifest.json" ]] || { echo "FAIL $name: no package at $package"; return 1; }
    content="$(folder_key "$package")" || { echo "FAIL $name: package not readable"; return 1; }
    # No exit code of an earlier campaign is left there when main's program cannot be built.
    [[ $tier == warm ]] || { theirs="$logs/identity-main"; rm -rf "$theirs"; }
    if ! (compare main "$name" "$package" "$content" "$logs/regions-main" "$main_tables" "$theirs"); then
        # 3: the loader of save_check rejects the package.
        if [[ $changed_results == 1 && "$(cat "$theirs/exit-code" 2> /dev/null)" == 3 ]]; then
            unread=1
            echo "note $name: main ${base:0:7} cannot read this package ($(head -n 1 "$theirs/stderr")); no comparison with main"
        else
            echo "FAIL $name: main"; return 1
        fi
    fi
    [[ $tier != warm ]] || return 0
    (compare branch "$name" "$package" "$content" "$root/regions" "$branch_tables" "$mine") || { echo "FAIL $name: the resumed run differs"; status=1; }
    [[ ! -f "$mine/stdout" ]] || cat "$mine/stdout"
    resumes "$name" "$mine" || status=1
    [[ -z "$unread" ]] || { rm -rf "$theirs"; return $status; }
    for k in uninterrupted resumed; do
        if cmp "$theirs/$k.msgpack" "$mine/$k.msgpack"; then
            echo "ok   $name $k = main ${base:0:7}"
            if [[ $changed_results == 1 && "$(met "$mine" 1)" -gt 0 ]]; then
                echo "FAIL $name $k: --changed-results, but it equals main in the years of the simulated economy"; status=1
            elif [[ $changed_results == 1 ]]; then
                echo "note $name $k: no changed results here; this campaign does not reach the change"
            fi
        elif [[ $changed_results == 1 ]]; then
            echo "note $name $k differs from main ${base:0:7}"
        else
            echo "FAIL $name $k differs from main ${base:0:7}"; status=1
        fi
    done
    rm -rf "$theirs"
    return $status
}
# reaches NAME: the campaign met what it is there for, after its save.
reaches() {
    local mine="$logs/identity-$1"
    if [[ "$(met "$mine" 2)" -ge 2 && "$(met "$mine" 3)" -ge 1 && "$(met "$mine" 4)" -ge 1 ]] &&
        awk -v lost="$(met "$mine" 6)" 'BEGIN { exit !(lost > 0) }'; then
        echo "ok   $1 met $(sed -n 's/^simulated economy after the save: //p' "$mine/stdout")"
        return
    fi
    echo "FAIL $1 needs 2 winters, a summer, a transport closure and a loss in the simulated economy after the save, to prove anything;" \
        "it met: $(sed -n 's/^simulated economy after the save: //p' "$mine/stdout"). Other seasons in identity() of scripts/gate.sh?"
    return 1
}
# austria_branch NAME BEFORE AFTER RUN TABLES: a campaign of the branch alone, with these region tables, into the folder of NAME.
austria_branch() {
    local package="$root/data/export/austria" played=("${@:2:3}") variables=("${settings[@]}") mine="$logs/identity-$1"
    (compare branch "$1" "$package" "$(folder_key "$package")" "$5" "$(folder_key "$5")" "$mine") || { echo "FAIL $1: the resumed run differs"; return 1; }
}
# switched NAME SWITCHES BEFORE AFTER RUN DEFAULTS: a campaign of the branch with switches set, against the one with the defaults.
switched() {
    local mine="$logs/identity-$1" tables="$logs/regions-$1" status=0
    rm -rf "$tables"
    uv run -q --no-project python -I "$root/scripts/region_switches.py" "$root/regions" "$tables" "$2" || { echo "FAIL $1: switches $2"; return 1; }
    austria_branch "$1" "${@:3:3}" "$tables" || status=1
    resumes "$1 ($2)" "$mine" || status=1
    if cmp -s "$mine/uninterrupted.msgpack" "$logs/identity-$6/uninterrupted.msgpack"; then
        echo "FAIL $1: $2 changes nothing in this campaign, so it proves nothing (tables missing in the package? other years: --start, --seasons)"; status=1
    fi
    return $status
}
identity() {
    # Austria from 2023, the latest start the record allows: 22 seasons to the summer of 2028, then 6 to the winter of 2029/30.
    # The closures of the autumn of 2028 are the first after the save.
    local status=0 i late="austria-2023" seasons=(22 6 campaign:2023-2100)
    local main_sources main_tables branch_sources branch_tables
    open_store || return 1
    # The sources of the branch are those of the working tree. Without a key (empty) its campaigns are played and not kept.
    main_sources="$(sources_commit "$base" save_check)" || { echo "FAIL main ${base:0:7}: its sources cannot be listed"; return 1; }
    rm -rf "$logs/regions-main" && mkdir -p "$logs/regions-main"
    git archive "$base" regions | tar -x -C "$logs/regions-main" --strip-components=1 || return 1
    main_tables="$(folder_key "$logs/regions-main")"
    if [[ $tier != warm ]]; then
        branch_sources="$(sources_tree save_check)" || branch_sources=""
        branch_tables="$(folder_key "$root/regions")"
        if [[ "$branch_sources $branch_tables" == "$main_sources $main_tables" ]]; then
            echo "note the program and the region tables of the branch have the sources of main ${base:0:7}: one run serves both"
        fi
    fi
    as_main ybbs ybbs-greimpersdorf 560 30 campaign:2100 || status=1
    as_main austria austria 12 4 campaign:2100 || status=1
    as_main "$late" austria "${seasons[@]}" || status=1
    [[ $tier == warm ]] || reaches "$late" || status=1
    if [[ -n "$first_year$length" ]]; then
        first_year="${first_year:-2023}"
        length="${length:-28}"
        late="austria-$first_year-$length"
        seasons=($((length - 6)) 6 "campaign:$first_year-2100")
        as_main "$late" austria "${seasons[@]}" || status=1
        [[ $tier == warm ]] || echo "note $late met $(sed -n 's/^simulated economy after the save: //p' "$logs/identity-$late/stdout")"
    fi
    if [[ $economy_off == 1 ]]; then as_main "$late-economy-off" austria "${seasons[@]}" UPSTREAM_ECONOMY=off || status=1; fi
    for i in "${!switches[@]}"; do switched "with-$((i + 1))" "${switches[i]}" "${seasons[@]}" "$late" || status=1; done
    if (( ${#elections[@]} )); then
        # Elections count: without UPSTREAM_DEV_KEEP_OFFICE, the defaults too.
        local settings=()
        austria_branch "$late-elections" "${seasons[@]}" "$root/regions" || status=1
        for i in "${!elections[@]}"; do switched "elections-$((i + 1))" "${elections[i]}" "${seasons[@]}" "$late-elections" || status=1; done
    fi
    # The programs of main and of the branch note the commit that they served.
    for i in "$main_sources $base" "${branch_sources:-none} $(git rev-parse HEAD)"; do
        i="$store/programs/$(program_text save_check "${i% *}" | digest)/commits ${i#* }"
        [[ ! -d "$(dirname "${i% *}")" ]] || grep -qsx "${i#* }" "${i% *}" || echo "${i#* }" >> "${i% *}"
    done
    prune
    return $status
}

if [[ $tier == fast || $tier == merge ]]; then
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
    # Warm keeps the log of the last identity.
    log=identity
    [[ $tier != warm ]] || log=warm
    stage "$log" identity
    say "$(grep -E "^(note|ok|main|branch|program|store|waited|store:) " "$logs/$log.log")"
fi
# The store itself, when its scripts or its programs differ from main (after the identity, which has built save_check).
if [[ $tier == merge ]] && touches scripts/campaign_store.sh scripts/campaign_cache.sh scripts/campaign_store_test.sh sim/upstream-godot/src/bin/save_check.rs; then
    stage store scripts/campaign_store_test.sh --gate
fi
say "---- gate $tier, $(git rev-parse --abbrev-ref HEAD) $(git rev-parse --short HEAD) on main ${base:0:7}, load $(cut -d' ' -f1 /proc/loadavg), $SECONDS s"
for line in "${summary[@]}"; do say "$line"; done
exit $failed
