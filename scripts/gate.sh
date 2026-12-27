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
#        scripts/gate.sh warm [--economy off] [--start YEAR] [--seasons N]   builds the head of main and plays its campaigns into
#                                                   the cache, so that no gate waits for them: in main after every merge
#        scripts/gate.sh status                     the stages of the run of this worktree so far, and the cache
#        scripts/gate.sh stop                       ends the run of this worktree and nothing else
#
# Save identity: `save_check compare` plays a campaign, saves it and lets a new process load it. The resumed run must equal the
# uninterrupted one, and both must equal those of main byte by byte. Three campaigns: the Ybbs, Austria from 1950, and Austria
# from 2023 into the years in which the economic model acts on the game (from 2028). The last one must have met a closed transport
# link, an economic loss, two winters and a summer after its save, else it fails, because it would prove nothing.
# "Main" is the commit of main the branch contains (the merge base), so merge main first. Its program and its runs are made once
# for all worktrees and for all commits with the same sources ("The cache of main" below, docs/testing.md); the summary says what
# was kept and what was made.
# Options of merge and identity:
#   --changed-results   for a branch that is meant to change results: a difference from main is reported and does not fail, but a
#                       campaign that reaches the simulated economy and equals main does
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
# CARGO_BUILD_JOBS (4), GODOT as in frontend/check.sh, UPSTREAM_GATE_CACHE (~/.cache/upstream-gate), UPSTREAM_GATE_CACHE_GB (8).
set -uo pipefail
root="${UPSTREAM_GATE_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$root" || exit 1
logs="$root/data/logs/gate"
mkdir -p "$logs"
usage() { sed -n '2,14p' "$root/scripts/gate.sh" >&2; exit 2; }

store="${UPSTREAM_GATE_CACHE:-$HOME/.cache/upstream-gate}/v2"
limit_gb="${UPSTREAM_GATE_CACHE_GB:-8}"
limit_days=7
limit_builds=12
[[ "$limit_gb" =~ ^[0-9]+$ ]] || { echo "UPSTREAM_GATE_CACHE_GB is a whole number" >&2; exit 2; }
kilobytes() { du -sk "$@" 2> /dev/null | awk '{ n += $1 } END { print n + 0 }'; }
gigabytes() { awk -v k="$1" 'BEGIN { printf "%.1f GB", k / 1048576 }'; }
# The entries of the cache, the last used first.
entries() { find "$store/builds" -mindepth 2 -maxdepth 2 -name used -printf '%T@ %h\n' 2> /dev/null | sort -rn | cut -d' ' -f2-; }
# One line for each entry: the first seven digits of its sources, last use, size, number of campaigns, the commits of main it serves
# (an entry of the older layout has the commit in its name).
cache_state() {
    local entry
    echo "cache $store: $(gigabytes "$(kilobytes "$store")") of at most $limit_gb GB, $(entries | wc -l) builds of at most $limit_builds"
    entries | while read -r entry; do
        echo "  $(basename "$entry" | cut -c1-7)  used $(date -r "$entry/used" '+%Y-%m-%d %H:%M')  $(gigabytes "$(kilobytes "$entry")")" \
            " $(find "$entry/runs" -mindepth 1 -maxdepth 1 | wc -l) campaigns  $(cat "$entry/made")" \
            " commits: $(if [[ -f "$entry/commits" ]]; then cut -c1-7 "$entry/commits" | paste -sd' '; else basename "$entry" | cut -c1-7; fi)"
    done
}

tier="${1:-}"
shift || true
case "$tier" in
    fast | merge | identity | warm) ;;
    status) [[ ! -f "$logs/summary.txt" ]] || cat "$logs/summary.txt"; cache_state; exit ;;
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

# The cache of main, for all worktrees:
#   builds/<sources>-<how built>/         save_check, regions/, records/ (flood records), made, sums, used (time of the last use),
#                                         commits (those of main with these sources that a gate has asked for)
#       runs/<key>/                       last states, run.log, key.txt, sums: one campaign
#   locks/, tmp/, source/, target/        locks (never removed), unfinished entries, sources and cargo folder of the builds
# An entry is made in tmp/ and moved into place when it is complete, and its files are compared with their checksums at every use.
# The key of a campaign holds all the program reads: the contents of the package, the command, the variables; the regions and the
# program are those of the sources. Whatever is in doubt is made again. While a run uses a build it holds a lock on it, against removal.
#
# The sources are the whole commit without docs/ and the *.md files of the top folder: commits that differ in these alone share an entry.
# The build gets no other files, so a program that needed one of those left out would not build. Checks that read docs/ (the index of
# the validation log, the table of the danger panel) run in the worktree of the branch at every gate and are not kept here.

# The names, modes and contents of the sources of commit $1.
sources() { git ls-tree -r --full-tree "$1" | grep -vP '\t"?(docs/|[^/]*\.md"?$)' | sha256sum | cut -c1-40; }
unpack() { git archive "$1" -- . ':(top,exclude)docs' ':(top,exclude,glob)*.md'; }

# How the program was built, beside the sources: compiler, linker settings, library of the mathematical functions.
how_built() {
    { echo "layout 3, --release -p upstream-godot --bin save_check"; rustc -vV; cargo -V; cc --version; getconf GNU_LIBC_VERSION
      env | grep -E '^(RUSTFLAGS|RUSTC|RUSTUP_TOOLCHAIN|CARGO_|CC|CXX|CFLAGS|CXXFLAGS|LDFLAGS)' | grep -vE '^CARGO_(BUILD_JOBS|HOME|TARGET_DIR|TERM_)' | sort
      cat "${CARGO_HOME:-$HOME/.cargo}"/config "${CARGO_HOME:-$HOME/.cargo}"/config.toml 2> /dev/null; } | sha256sum | cut -c1-12
}
# locked NAME COMMAND...: the command under this lock of the cache; says when it had to wait for another gate.
locked() {
    local name="$1" start=$SECONDS
    shift
    ( flock -n 9 || { flock 9; echo "main waited $((SECONDS - start)) s for another gate"; }
      "$@" ) 9> "$store/locks/$name.lock"
}
# whole FOLDER: the files of the entry are those that were written.
whole() { [[ -f "$1/sums" ]] && (cd "$1" && sha256sum --check --status --strict sums); }
# discard FOLDER: out of its place first, so that nobody finds half of it.
discard() { local to; to="$(mktemp -d "$store/tmp/old.XXXXXX")" && mv "$1" "$to/" && rm -rf "$to"; }
# Notes that the entry serves commit $base (under the lock of the build).
serves() { grep -qx "$base" "$main/commits" 2> /dev/null || echo "$base" >> "$main/commits"; }
# The save_check and the regions of main at commit $base, built from an archive of its sources.
build_main() {
    local source="$store/source" new start=$SECONDS
    if whole "$main"; then echo "main ${base:0:7} program kept: $(cat "$main/made")"; serves; return; fi
    [[ ! -e "$main" ]] || { echo "main ${base:0:7} program damaged, made again"; discard "$main" || return 1; }
    rm -rf "$source"
    new="$(mktemp -d "$store/tmp/build.XXXXXX")" && mkdir -p "$source" "$new/runs" "$new/records" || return 1
    # -m: the unpacked files take the time of unpacking, not the commit time. With commit times cargo
    # reused a library built later from another commit of main, because its sources looked older.
    unpack "$base" | tar -x -m -C "$source" || return 1
    CARGO_TARGET_DIR="$store/target" cargo build --release --manifest-path "$source/Cargo.toml" -p upstream-godot --bin save_check || return 1
    cp -r "$source/regions" "$new/regions" && cp "$store/target/release/save_check" "$new/save_check" || return 1
    echo "made $(date '+%Y-%m-%d %H:%M') by $(basename "$root") from ${base:0:7} in $((SECONDS - start)) s" > "$new/made"
    touch "$new/used"
    (cd "$new" && find save_check regions made -type f -print0 | sort -z | xargs -0 sha256sum > sums) && mv -T "$new" "$main" || return 1
    serves
    echo "main ${base:0:7} program made in $((SECONDS - start)) s"
}
# Removes what was not used for $limit_days days, then the builds longest unused beyond $limit_builds and $limit_gb; never one in use.
prune() {
    local entry n=0 total removed=0
    find "$store/tmp" -mindepth 1 -maxdepth 1 -mmin +720 -exec rm -rf {} +
    # The folder of cargo grows with every commit; the next build starts it again.
    if (($(kilobytes "$store/target") > limit_gb * 1048576 / 2)); then locked build rm -rf "$store/target"; fi
    total="$(kilobytes "$store")"
    n="$(entries | wc -l)"
    while read -r entry; do
        [[ -n "$entry" ]] || continue
        ((n > limit_builds || total > limit_gb * 1048576)) || [[ -n "$(find "$entry/used" -mtime "+$((limit_days - 1))")" ]] || continue
        if ( flock -n 9 && discard "$entry" ) 9> "$store/locks/use-$(basename "$entry").lock"; then
            removed=$((removed + 1)); n=$((n - 1)); total="$(kilobytes "$store")"
        fi
    done <<< "$(entries | tac)"
    echo "main cache: $n builds of at most $limit_builds, $(gigabytes "$total") of at most $limit_gb GB, $limit_days days; $removed removed"
}
# play PROGRAM REGIONS RECORDS PACKAGE BEFORE AFTER FOLDER RUN [VARIABLE=VALUE...]: one campaign with its save; the last states go to
# FOLDER. The variables of the game that the caller has set do not reach it.
play() {
    local program="$1" regions="$2" records="$3" package="$4" before="$5" after="$6" to="$7" run="$8" name clean=()
    shift 8
    for name in $(compgen -e | grep -E '^(UPSTREAM_|RAYON_)'); do clean+=(-u "$name"); done
    mkdir -p "$to"
    rm -f "$to"/*.msgpack
    # The flood record of a package (over 2 minutes for Austria) is kept beside the program. In the common folder of the user there
    # is one file per package, and programs of different source, as main and the branch are, overwrite that of each other.
    env "${clean[@]}" "${settings[@]}" RAYON_NUM_THREADS="$threads" UPSTREAM_REGIONS="$regions" UPSTREAM_SAVE_DUMP="$to" \
        UPSTREAM_CACHE_DIR="$records" "$@" "$program" compare "$package" "$before" "$after" "$run" | tee "$to/run.log"
}
settings=(UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_COMPUTE=cpu)
# Names and contents of a package without its caches.
package_key() {
    (cd "$1" && { find -L . -path ./cache -prune -o -printf '%y %P\n' | sort; find -L . -path ./cache -prune -o -type f -print0 | sort -z | xargs -0 sha256sum; }) |
        sha256sum | cut -c1-32
}
# run_key PACKAGE CONTENT BEFORE AFTER RUN [VARIABLE=VALUE...]: all that decides the result of a campaign, beside the build; and its name.
run_key() { echo "package $(basename "$1") $2; seasons and run ${*:3:3}; ${settings[*]} ${*:6}"; }
run_name() { run_key "$@" | sha256sum | cut -c1-32; }
# main_run NAME PACKAGE CONTENT BEFORE AFTER RUN [VARIABLE=VALUE...]: the campaign of main in $main/runs, played when it is not there.
main_run() {
    local name="$1" package="$2" content="$3" to new start=$SECONDS text
    shift 3
    text="$(run_key "$package" "$content" "$@")"
    to="$main/runs/$(run_name "$package" "$content" "$@")"
    if whole "$to" && [[ "$(cat "$to/key.txt")" == "$text" ]]; then echo "main ${base:0:7} $name kept"; return; fi
    [[ ! -e "$to" ]] || { echo "main ${base:0:7} $name damaged, played again"; discard "$to" || return 1; }
    new="$(mktemp -d "$store/tmp/run.XXXXXX")" || return 1
    play "$main/save_check" "$main/regions" "$main/records" "$package" "$1" "$2" "$new" "$3" "${@:4}" || { rm -rf "$new"; return 1; }
    if [[ "$(package_key "$package")" != "$content" ]]; then
        echo "error: the package $package changed while main played $name"
        rm -rf "$new"
        return 1
    fi
    # The two states are equal in a sound main: one file is enough.
    if cmp -s "$new/uninterrupted.msgpack" "$new/resumed.msgpack"; then ln -f "$new/uninterrupted.msgpack" "$new/resumed.msgpack"; fi
    echo "$text" > "$new/key.txt"
    (cd "$new" && sha256sum uninterrupted.msgpack resumed.msgpack run.log key.txt > sums) && mv -T "$new" "$to" || return 1
    echo "main ${base:0:7} $name played in $((SECONDS - start)) s"
}
# met FOLDER NUMBER: from the line "simulated economy after the save" of a run its seasons (1), winters (2), summers (3),
# transport closures (4) and the loss in million EUR (6).
met() { sed -n 's/^simulated economy after the save: //p' "$1/run.log" | grep -oE -- '-?[0-9]+(\.[0-9]+)?' | sed -n "$2p"; }
# resumes NAME FOLDER: the resumed run equals the uninterrupted one.
resumes() {
    if cmp "$2/uninterrupted.msgpack" "$2/resumed.msgpack"; then echo "ok   $1: resumed = uninterrupted"; return; fi
    echo "FAIL $1: uninterrupted and resumed differ"
    return 1
}
# as_main NAME PACKAGE BEFORE AFTER RUN [VARIABLE=VALUE...]: a campaign of main and the same of the branch; `warm` ends after main.
as_main() {
    local name="$1" package="$root/data/export/$2" before="$3" after="$4" run="$5" main_runs mine status=0 k content
    shift 5
    [[ -f "$package/manifest.json" ]] || { echo "FAIL $name: no package at $package"; return 1; }
    content="$(package_key "$package")" || { echo "FAIL $name: package not readable"; return 1; }
    main_runs="$main/runs/$(run_name "$package" "$content" "$before" "$after" "$run" "$@")"
    mine="$logs/identity-$name"
    locked "run-$(basename "$main")-$(basename "$main_runs")" main_run "$name" "$package" "$content" "$before" "$after" "$run" "$@" ||
        { echo "FAIL $name: main"; return 1; }
    [[ $tier != warm ]] || return 0
    play "$program" "$root/regions" "$logs/records" "$package" "$before" "$after" "$mine" "$run" "$@" || { echo "FAIL $name: the resumed run differs"; status=1; }
    [[ "$(package_key "$package")" == "$content" ]] || { echo "FAIL $name: the package changed during the run"; return 1; }
    resumes "$name" "$mine" || status=1
    for k in uninterrupted resumed; do
        if cmp "$main_runs/$k.msgpack" "$mine/$k.msgpack"; then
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
    return $status
}
# reaches NAME: the campaign met what it is there for, after its save.
reaches() {
    local mine="$logs/identity-$1"
    if [[ "$(met "$mine" 2)" -ge 2 && "$(met "$mine" 3)" -ge 1 && "$(met "$mine" 4)" -ge 1 ]] &&
        awk -v lost="$(met "$mine" 6)" 'BEGIN { exit !(lost > 0) }'; then
        echo "ok   $1 met $(sed -n 's/^simulated economy after the save: //p' "$mine/run.log")"
        return
    fi
    echo "FAIL $1 needs 2 winters, a summer, a transport closure and a loss in the simulated economy after the save, to prove anything;" \
        "it met: $(sed -n 's/^simulated economy after the save: //p' "$mine/run.log"). Other seasons in identity() of scripts/gate.sh?"
    return 1
}
# switched NAME SWITCHES BEFORE AFTER RUN DEFAULTS: a campaign of the branch with switches set, against the one with the defaults.
switched() {
    local mine="$logs/identity-$1" status=0
    rm -rf "$mine"
    uv run -q --no-project python -I "$root/scripts/region_switches.py" "$root/regions" "$mine/regions" "$2" || { echo "FAIL $1: switches $2"; return 1; }
    play "$program" "$mine/regions" "$logs/records" "$root/data/export/austria" "$3" "$4" "$mine" "$5" || { echo "FAIL $1: the resumed run differs"; status=1; }
    resumes "$1 ($2)" "$mine" || status=1
    if cmp -s "$mine/uninterrupted.msgpack" "$logs/identity-$6/uninterrupted.msgpack"; then
        echo "FAIL $1: $2 changes nothing in this campaign, so it proves nothing (tables missing in the package? other years: --start, --seasons)"; status=1
    fi
    return $status
}
identity() {
    # Austria from 2023, the latest start the record allows: 22 seasons to the summer of 2028, then 6 to the winter of 2029/30.
    # The closures of the autumn of 2028 are the first after the save.
    local status=0 i program="$logs/save_check" from late="austria-2023" seasons=(22 6 campaign:2023-2100)
    if [[ $tier != warm ]]; then
        cargo build --release -p upstream-godot --bin save_check || return 1
        # A copy, so that a build beside the run does not change the program.
        cp "$root/target/release/save_check" "$program"
    fi
    mkdir -p "$store"/{builds,locks,tmp}
    from="$(sources "$base")" || { echo "FAIL main ${base:0:7}: its sources cannot be listed"; return 1; }
    main="$store/builds/$from-$(how_built)"
    # In use until this run ends, so that nobody removes it.
    exec 7> "$store/locks/use-$(basename "$main").lock"
    flock -s 7
    locked build build_main || { echo "FAIL main ${base:0:7}: no program"; return 1; }
    touch "$main/used"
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
        [[ $tier == warm ]] || echo "note $late met $(sed -n 's/^simulated economy after the save: //p' "$logs/identity-$late/run.log")"
    fi
    if [[ $economy_off == 1 ]]; then as_main "$late-economy-off" austria "${seasons[@]}" UPSTREAM_ECONOMY=off || status=1; fi
    for i in "${!switches[@]}"; do switched "with-$((i + 1))" "${switches[i]}" "${seasons[@]}" "$late" || status=1; done
    if (( ${#elections[@]} )); then
        # Elections count: without UPSTREAM_DEV_KEEP_OFFICE, the defaults too.
        local settings=(UPSTREAM_COMPUTE=cpu) office="$logs/identity-$late-elections"
        rm -rf "$office"
        play "$program" "$root/regions" "$logs/records" "$root/data/export/austria" "${seasons[@]:0:2}" "$office" "${seasons[2]}" || { echo "FAIL $late with elections: the resumed run differs"; status=1; }
        for i in "${!elections[@]}"; do switched "elections-$((i + 1))" "${elections[i]}" "${seasons[@]}" "$late-elections" || status=1; done
    fi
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
    say "$(grep -E "^(note|ok|main) " "$logs/$log.log")"
fi
say "---- gate $tier, $(git rev-parse --abbrev-ref HEAD) $(git rev-parse --short HEAD) on main ${base:0:7}, load $(cut -d' ' -f1 /proc/loadavg), $SECONDS s"
for line in "${summary[@]}"; do say "$line"; done
exit $failed
