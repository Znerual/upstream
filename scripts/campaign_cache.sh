#!/usr/bin/env bash
# Plays campaigns once for all worktrees: a run that somebody has played with the same key comes from the store in a second.
# It is the store of scripts/gate.sh (docs/testing.md, "The store of campaigns"), so a measurement, the gate and main share a run.
#
# Usage: scripts/campaign_cache.sh set six|references|scenarios [--jobs N] [--seeds 1,2,3] [--regions DIR] --out DIR
#            the standard measurements of docs/modules/modes.md, one run for each package, strategy and seed, each into DIR/<name>/ with
#            stdout, stderr, economy-<seed>.csv and series-<seed>.csv:
#              six         Austria to 2100, passive and steady, seeds 1 to 3
#              references  the same for Austria and the two packages of the Ybbs (18 runs, the six among them)
#              scenarios   every scenario of the packages, passive and scripted (78 runs)
#        scripts/campaign_cache.sh run [--regions DIR] [--out DIR] [--fresh] -- PROGRAM PACKAGE ARGUMENTS...
#            one run of modes_run or save_check, e.g.  run --out o -- modes_run data/export/austria campaign:2100 passive 1
#            Its output is printed. Give one seed a run: a list of seeds is another run than its parts.
#            --fresh plays again and fails when the result differs from the stored one (clock readings apart)
#        scripts/campaign_cache.sh key [--regions DIR] -- PROGRAM PACKAGE ARGUMENTS...    prints the key and what it is made of
#        scripts/campaign_cache.sh status | prune | clear     lists the store; applies its limits; empties it, but for what is in use
#
# The key of a run covers, by contents and not by file times:
#   - the sources of the program: Cargo.toml, Cargo.lock, .cargo/, regions/ and sim/ of this worktree as they are now, committed or
#     not, without the files that only tests and other examples compile; compiler, linker and its settings, C library, processor;
#   - the package: its folder name, the names and contents of its files (without cache/, the flood record, which has a key of its own);
#   - the region tables that the run reads (--regions, else regions/ of this worktree);
#   - the arguments, and every variable UPSTREAM_* of the caller (UPSTREAM_RUNS_*, UPSTREAM_ECONOMY, UPSTREAM_DEV_*, ...).
# A change of any of them is another run. No other variable reaches the program. Not in the key, because the result does not depend on
# them: the number of threads, docs/, pipeline/, frontend/, scripts/. Runs use the CPU path; the GPU path is refused.
# A run from the store has the bytes of the run that was played, so the times that a program prints (load, play, the column turn_ms) are
# those of that run: do not measure speed with it, or use --fresh.
# Variables that name a file (UPSTREAM_RUNS_SERIES, _ECONOMY, _SEDIMENT) take a plain name; the file comes to --out.
# Editing sources while a set is playing is safe for the set: it uses the program and a copy of the tables of its start.
#
# Environment: GATE_THREADS (threads of a run: 3, in a set 1), CARGO_BUILD_JOBS (4), and the store: UPSTREAM_GATE_CACHE, _GB, _DAYS, _RUNS, _PROGRAMS.
set -uo pipefail
{ # Read as a whole before it runs: a merge that changes this file does not reach a set that is playing.
root="$(cd "$(dirname "$0")/.." && pwd)"
usage() { sed -n '2,31p' "$root/scripts/campaign_cache.sh" >&2; exit 2; }
command="${1:-}"
shift || true
[[ "$command" == set ]] && threads="${GATE_THREADS:-1}"
threads="${threads:-${GATE_THREADS:-3}}"
# shellcheck source=scripts/campaign_store.sh
source "$root/scripts/campaign_store.sh" || exit 1
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
unset DISPLAY WAYLAND_DISPLAY
renice -n 10 $$ > /dev/null 2>&1 || true

which_set="" jobs_max=3 seeds=1,2,3 regions="$root/regions" out="" fresh=0 run=()
case "$command" in
    set) which_set="${1:-}"; shift || true; [[ "$which_set" =~ ^(six|references|scenarios)$ ]] || usage ;;
    run | key) ;;
    status) store_state; exit ;;
    prune) open_store && prune; exit ;;
    clear)
        open_store
        entries | while read -r entry; do remove "$entry" || echo "in use, kept: $entry"; done
        locked build rm -rf "$store/target" "$store/source"
        store_state
        exit ;;
    *) usage ;;
esac
while (($#)); do
    case "$1" in
        --jobs) [[ "${2:-}" =~ ^[1-9][0-9]*$ && $command == set ]] || usage; jobs_max="$2"; shift ;;
        --seeds) [[ "${2:-}" =~ ^[0-9]+(,[0-9]+)*$ && $command == set ]] || usage; seeds="$2"; shift ;;
        --regions) [[ -d "${2:-}" ]] || usage; regions="$(realpath "$2")"; shift ;;
        --out) [[ -n "${2:-}" && $command != key ]] || usage; out="$(realpath -m "$2")"; shift ;;
        --fresh) [[ $command == run ]] || usage; fresh=1 ;;
        --) shift; run=("$@"); break ;;
        *) usage ;;
    esac
    shift
done
[[ "${UPSTREAM_COMPUTE:-cpu}" == cpu ]] || { echo "error: the store keeps runs of the CPU path only (UPSTREAM_COMPUTE=$UPSTREAM_COMPUTE)" >&2; exit 2; }
mapfile -t variables < <(caller_variables)
for v in "${variables[@]}" "${run[@]:2}"; do
    # A path is a file outside the key, to read or to write.
    [[ "$v" != */* ]] || { echo "error: $v: a path is not part of the key; give files a plain name, they come to --out" >&2; exit 2; }
done
open_store || exit 1

# sources_now PROGRAM: sets $sources.
sources_now() { sources="$(sources_tree "$1")" || { sources=""; echo "the sources have no key; the run is not kept" >&2; }; }

if [[ $command != set ]]; then
    ((${#run[@]} >= 2)) || usage
    name="${run[0]}" package="$(realpath -s "${run[1]}")"
    known_program "$name" || exit 2
    [[ -f "$package/manifest.json" ]] || { echo "error: no package at $package" >&2; exit 2; }
    arguments=(PACKAGE "${run[@]:2}")
    # save_check takes its command first.
    [[ $name != save_check ]] || arguments=(compare PACKAGE "${run[@]:2}")
    sources_now "$name"
    content="$(folder_key "$package")" tables="$(folder_key "$regions")"
    if [[ $command == key ]]; then
        run_text "$name" "$sources" "$package" "$content" "$tables"
        run_text "$name" "$sources" "$package" "$content" "$tables" | digest
        exit
    fi
    label="$(basename "$package") ${run[*]:2}"
    work="$(mktemp -d "$store/tmp/call.XXXXXX")" || exit 1
    trap 'rm -rf "$work"' EXIT
    if [[ $fresh == 1 ]]; then
        # Played beside the store, then compared with what the store has.
        play() (
            program "$name" "$sources" tree
            [[ $? =~ ^[03]$ ]] || exit 1
            start_run "$package" "$regions" "$work/out" "$work/records" || { tail "$work/out/stderr"; exit 1; }
        )
        play >&2 || exit 1
        at="$store/runs/$(run_text "$name" "$sources" "$package" "$content" "$tables" | digest)"
        if [[ -d "$at" ]]; then
            if whole "$at" && difference="$(diff -r <(without_clock "$at/out") <(without_clock "$work/out"))"; then
                echo "the stored run is equal, clock readings apart" >&2
            else
                echo "error: the stored run is damaged or differs from a fresh one: $at" >&2; head -20 <<< "${difference:-}" >&2; exit 1
            fi
        fi
    else
        campaign "$label" "$name" "$sources" tree "$package" "$content" "$regions" "$tables" "$work/out" >&2 || exit 1
    fi
    cat "$work/out/stdout"
    [[ -z "$out" ]] || { mkdir -p "$out" && cp -a "$work/out/." "$out/"; } || exit 1
    prune >&2
    exit
fi

# ---- The standard sets

[[ -n "$out" && ${#run[@]} == 0 ]] || usage
mkdir -p "$out" || exit 1
((${#variables[@]} == 0)) || echo "with ${variables[*]}: other runs than the standard ones"
# Lines "package run strategy".
jobs_of() {
    local package scenario strategy
    case "$1" in
        six) printf '%s\n' "austria campaign:2100 passive" "austria campaign:2100 steady" ;;
        references) for package in ybbs-opponitz ybbs-greimpersdorf austria; do printf '%s\n' "$package campaign:2100 passive" "$package campaign:2100 steady"; done ;;
        scenarios)
            # As measured on 2026-12-27 (docs/validation/2026-12-27-22): scripts by scenario, borrowing up to 0.1 % of the GDP.
            for package in ybbs-opponitz ybbs-greimpersdorf austria; do
                for scenario in recovery clean-rivers floods drought-2003 dry-years last-ice; do
                    case "$package $scenario" in
                        ybbs-opponitz\ [fdl]* | ybbs-greimpersdorf\ last-ice) continue ;;
                        *\ floods) strategy=laws,floods ;;
                        *\ last-ice) strategy=laws,rivers,health,supply,climate ;;
                        *) strategy=laws,rivers,health,supply ;;
                    esac
                    printf '%s\n' "$package scenario:$scenario passive" "$package scenario:$scenario $strategy"
                done
            done ;;
    esac
}
sources_now modes_run
[[ -n "$sources" ]] || exit 1
# The program and the tables of now, whatever is edited while the set plays.
program modes_run "$sources" tree
case $? in 0) ;; 3) echo "error: no set without a program that can be kept" >&2; exit 1 ;; *) exit 1 ;; esac
frozen="$(mktemp -d "$store/tmp/set.XXXXXX")" || exit 1
trap 'rm -rf "$frozen"' EXIT
cp -rL "$regions" "$frozen/regions"
cp "$program_file" "$frozen/program"
tables="$(folder_key "$frozen/regions")"
declare -A contents
for name in $(jobs_of "$which_set" | cut -d' ' -f1 | sort -u); do
    [[ -f "$root/data/export/$name/manifest.json" ]] || { echo "error: no package at $root/data/export/$name" >&2; exit 1; }
    contents[$name]="$(folder_key "$root/data/export/$name")"
done
# The program of the set, back in the store if it was removed in the meantime.
again() { has_program modes_run "$sources" || keep_program modes_run "$sources" "$frozen/program" "a set"; }
first_load() ( # the flood record of the package, once before several runs need it at the same time
    # shellcheck disable=SC2030
    arguments=(PACKAGE campaign:1950 passive 1) variables=()
    package="$root/data/export/$1"
    records="$(records_folder modes_run "$sources" "$package" "${contents[$1]}" "$tables")"
    [[ ! -e "$records/used" ]] || exit 0
    mkdir -p "$frozen/first" && start_run "$package" "$frozen/regions" "$frozen/first" "$records" && touch "$records/used"
)
play_job() {
    local package="$1" what="$2" strategy="$3" seed="$4" label kind=scripted key
    [[ $strategy != passive ]] || kind=passive
    label="$package-${what#*:}-$kind-$seed"
    # shellcheck disable=SC2031
    arguments=(PACKAGE "$what" "$strategy" "$seed")
    variables+=(UPSTREAM_RUNS_ECONOMY=economy UPSTREAM_RUNS_SERIES=series)
    if [[ $which_set == scenarios && "${variables[*]}" != *UPSTREAM_RUNS_DEBT=* ]]; then variables+=(UPSTREAM_RUNS_DEBT=0.001); fi
    key="$(run_text modes_run "$sources" "$root/data/export/$package" "${contents[$package]}" "$tables" | digest)"
    if [[ ! -e "$store/runs/$key" ]]; then
        program_file="$frozen/program"
        locked "first-$(digest <<< "$sources $package ${contents[$package]} $tables")" first_load "$package" || { echo "FAIL $label: loading"; return 1; }
        locked "program-$(program_text modes_run "$sources" | digest)" again
    fi
    campaign "$label" modes_run "$sources" tree "$root/data/export/$package" "${contents[$package]}" "$frozen/regions" "$tables" "$out/$label" || { echo "FAIL $label"; return 1; }
    grep -m1 -oE 'seed [0-9]+: .* points [0-9.]+' "$out/$label/stdout" | sed "s/^/    $label /"
}
failed="$frozen/failed"
start=$SECONDS
while read -r seed; do
    while read -r package what strategy; do
        while (($(jobs -rp | wc -l) >= jobs_max)); do wait -n || true; done
        { text="$(play_job "$package" "$what" "$strategy" "$seed")" || touch "$failed"; echo "$text"; } < /dev/null &
    done < <(jobs_of "$which_set")
done < <(tr ',' '\n' <<< "$seeds")
wait
prune
echo "$which_set, seeds $seeds: $((SECONDS - start)) s, results in $out"
[[ ! -e "$failed" ]]
exit
}
