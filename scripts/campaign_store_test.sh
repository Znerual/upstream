#!/usr/bin/env bash
# Tests of the store of campaigns (scripts/campaign_store.sh): a kept run equals a fresh one byte by byte, every change of what the key
# covers is another run, a damaged entry is played again, and the programs read nothing outside the key.
# Usage: scripts/campaign_store_test.sh [--gate]     about a minute, with the build of save_check and modes_run; in a store of its own.
#   --gate: with save_check alone, which the save identity has built already (the stage "store" of scripts/gate.sh)
# Needs data/export/ybbs-opponitz.
set -uo pipefail
checkout="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d "${TMPDIR:-/tmp}/campaign-store-test.XXXXXX")"
trap 'rm -rf "$work"' EXIT
export UPSTREAM_GATE_CACHE="$work/cache"
for name in $(compgen -e | grep -E '^UPSTREAM_' | grep -v '^UPSTREAM_GATE_CACHE$'); do unset "$name"; done
root="$checkout" threads=2
# shellcheck source=scripts/campaign_store.sh
source "$checkout/scripts/campaign_store.sh"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
failures=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; failures=$((failures + 1)); }
# same NAME A B, other NAME A B: two keys.
same() { if [[ -n "$2" && "$2" == "$3" ]]; then ok "$1"; else bad "$1: '$2' and '$3'"; fi; }
other() { if [[ -n "$2" && -n "$3" && "$2" != "$3" ]]; then ok "$1"; else bad "$1: '$2' and '$3'"; fi; }

if open_store && [[ -n "$how" ]]; then ok "the store opens"; else bad "the store does not open"; fi

# ---- The key of the sources, in a small copy of the repository
root="$work/repo"
mkdir -p "$root" && git -C "$checkout" archive HEAD Cargo.toml Cargo.lock .cargo regions sim README.md | tar -x -m -C "$root"
(cd "$root" && printf '*.nc\n' > .gitignore && git init -q . && git add -A && git -c user.name=test -c user.email=test@localhost -c commit.gpgsign=false commit -qm test)
key="$(sources_tree save_check)"
same "sources: worktree = its commit" "$key" "$(sources_commit HEAD save_check)"
same "sources: commit of the copy = commit of the repository" "$key" "$(root="$checkout"; sources_commit HEAD save_check)"
change() { # change NAME same|other PROGRAM FILE COMMAND...: the key after a change of the copy, which is then taken back
    local name="$1" expected="$2" program="$3" before
    shift 3
    before="$(sources_tree "$program")"
    (cd "$root" && eval "$1")
    "$expected" "sources: $name" "$before" "$(sources_tree "$program")"
    (cd "$root" && git reset -q --hard && git clean -qfdx)
}
change "a source file" other save_check 'echo "// x" >> sim/upstream-sim/src/basin.rs'
change "a region table" other save_check 'echo "# x" >> regions/austria/scenarios.toml'
change "the lock file of cargo" other save_check 'echo "# x" >> Cargo.lock'
change "the settings of cargo" other save_check 'echo "# x" >> .cargo/config.toml'
change "a new file" other save_check 'touch sim/upstream-sim/src/new.rs'
change "a new file that git ignores" other save_check 'touch regions/austria/new.nc'
change "a file removed" other save_check 'rm sim/upstream-sim/src/basin.rs'
change "the mode of a file" other save_check 'chmod +x sim/upstream-sim/src/basin.rs'
change "line ends" other save_check 'sed -i "s/$/\r/" sim/upstream-sim/src/basin.rs'
change "file times" same save_check 'touch sim/upstream-sim/src/basin.rs'
change "documents" same save_check 'echo x >> README.md'
change "a file of tests" same save_check 'echo "// x" >> sim/upstream-sim/src/power/tests.rs'
change "another example" same modes_run 'echo "// x" >> sim/upstream-godot/examples/season_bench.rs'
change "its own example" other modes_run 'echo "// x" >> sim/upstream-godot/examples/modes_run.rs'
(cd "$root" && ln -s /etc/hostname regions/link)
if sources_tree save_check > /dev/null; then bad "sources: a link has a key"; else ok "sources: a link has no key"; fi
(cd "$root" && git clean -qfdx)
other "how built: a flag of the compiler" "$(how_built)" "$(RUSTFLAGS=-Cdebuginfo=1 how_built)"

# ---- When a build of the worktree is kept: cargo is played by a function
(
    cargo() { mkdir -p target/release && echo program > target/release/save_check && echo "$root/target/release/save_check: $root/sim/upstream-sim/src/basin.rs $extra" > target/release/save_check.d && eval "$during"; }
    kind=--bin made_in=release extra="" during=""
    unset CARGO_TARGET_DIR
    touch -d '2 days ago' "$root/sim/upstream-sim/src/basin.rs"
    build_tree save_check "$key" > "$work/log" || echo "FAIL build: kept"
    [[ -n "$(find "$root/sim/upstream-sim/src/basin.rs" -mmin -5)" ]] || echo "FAIL build: a file with an old time gets a new one"
    extra="$root/README.md"
    build_tree save_check "$key" >> "$work/log"; [[ $? == 3 ]] || echo "FAIL build: made of a file outside the key"
    extra="$root/sim/upstream-sim/src/power/tests.rs"
    build_tree save_check "$key" >> "$work/log"; [[ $? == 3 ]] || echo "FAIL build: made of a file of tests"
    extra="" during='sleep 0.1; echo "// x" >> sim/upstream-sim/src/basin.rs'
    build_tree save_check "$key" >> "$work/log"; [[ $? == 3 ]] || echo "FAIL build: a source changed meanwhile"
    during='sleep 0.1; touch sim/upstream-sim/src/basin.rs'
    build_tree save_check "$(sources_tree save_check)" >> "$work/log"; [[ $? == 3 ]] || echo "FAIL build: a source written again meanwhile"
) > "$work/builds"
if [[ -s "$work/builds" ]]; then while read -r line; do bad "${line#FAIL }"; done < "$work/builds"; else ok "build: kept only when made of its key"; fi
rm -rf "$store"/programs/*

# ---- Runs
root="$checkout"
sources="$(sources_tree save_check)"
package="$root/data/export/ybbs-opponitz" tables="$root/regions"
[[ -f "$package/manifest.json" ]] || { echo "FAIL no package at $package"; exit 1; }
arguments=(compare PACKAGE 3 2 campaign:1960)
variables=(UPSTREAM_SAVE_DUMP=.)
# go FOLDER [PACKAGE [TABLES]]: the run, from the store or played; says which.
go() {
    local p="${2:-$package}" t="${3:-$tables}"
    campaign run save_check "$sources" tree "$p" "$(folder_key "$p")" "$t" "$(folder_key "$t")" "$work/$1" > "$work/$1.log" 2>&1 || { cat "$work/$1.log"; return 1; }
    grep -oE '^run (played|kept|damaged)' "$work/$1.log" | paste -sd' '
}
expect() { if [[ "$2" == "$3" ]]; then ok "$1"; else bad "$1: '$2', expected '$3'"; fi; }
expect "run: the first is played" "$(go a)" "run played"
expect "run: the second is kept" "$(go b)" "run kept"
if diff -r "$work/a" "$work/b"; then ok "run: kept = played, byte by byte"; else bad "run: kept and played differ"; fi
program save_check "$sources" tree
for threads in 1 3; do
    start_run "$package" "$tables" "$work/fresh$threads" "$work/records$threads"
    if [[ -s "$work/fresh$threads/resumed.msgpack" ]] && diff -r <(without_clock "$work/a") <(without_clock "$work/fresh$threads"); then
        ok "run: kept = a fresh one with $threads threads, clock readings apart"
    else bad "run: a fresh one with $threads threads differs"; fi
done
threads=2
cp -a "$package" "$work/ybbs-opponitz" && find "$work/ybbs-opponitz" -type f -exec touch {} +
expect "run: a copy of the package with other times" "$(go c "$work/ybbs-opponitz")" "run kept"
file="$(find "$work/ybbs-opponitz" -name '*.txt' -not -path '*/cache/*' | sort | head -1)"
before="$(folder_key "$work/ybbs-opponitz")"
echo >> "$file"
other "run: other contents of the package" "$before" "$(folder_key "$work/ybbs-opponitz")"
touch "$work/ybbs-opponitz/new"
other "run: a new empty file in the package" "$before" "$(folder_key "$work/ybbs-opponitz")"
cp -a "$package" "$work/other-name"
expect "run: another name of the package" "$(go d "$work/other-name")" "run played"
cp -r "$tables" "$work/tables" && echo "# x" >> "$work/tables/austria/scenarios.toml"
expect "run: other region tables" "$(go e "$package" "$work/tables")" "run played"
variables+=(UPSTREAM_ECONOMY=off)
expect "run: another variable" "$(go f)" "run played"
variables=(UPSTREAM_SAVE_DUMP=.) arguments=(compare PACKAGE 2 2 campaign:1960)
expect "run: another argument" "$(go g)" "run played"
arguments=(compare PACKAGE 3 2 campaign:1960)
text() { run_text save_check "${1:-$sources}" "$package" x y; }
other "run: other sources" "$(text | digest)" "$(text 0000000 | digest)"
other "run: another build" "$(text | digest)" "$(how=0; text | digest)"
expect "run: the environment of the caller does not reach it" "$(UPSTREAM_DEV_KEEP_OFFICE=1 go h)" "run kept"
entry="$store/runs/$(run_text save_check "$sources" "$package" "$(folder_key "$package")" "$(folder_key "$tables")" | digest)"
printf x | dd of="$entry/out/stdout" bs=1 seek=5 conv=notrunc status=none
expect "damage: a byte" "$(go i)" "run damaged run played"
if diff -r <(without_clock "$work/a") <(without_clock "$work/i"); then ok "damage: the new run is equal"; else bad "damage: the new run differs"; fi
rm "$entry/out/stderr"
expect "damage: a file is missing" "$(go i)" "run damaged run played"
touch "$entry/out/more"
expect "damage: a file too many" "$(go i)" "run damaged run played"
rm "$entry/sums"
expect "damage: no checksums" "$(go i)" "run damaged run played"
printf x >> "$program_file"
rm -rf "$entry"
expect "damage: the program" "$(go i)$(grep -c 'program save_check .* damaged' "$work/i.log")" "run played1"
arguments=(compare PACKAGE 3 2 nonsense:1)
if go j > /dev/null; then bad "a failed run passes"; else ok "a failed run fails"; fi
expect "a failed run is not kept" "$(grep -rl nonsense "$store"/runs/*/key.txt | wc -l)" 0
expect "a failed run: its exit code" "$(cat "$work/j/exit-code")" 1
arguments=(compare PACKAGE 3 2 campaign:1960)
cp -a "$package" "$work/rejected" && echo "no_such_parameter = 1" >> "$work/rejected/params.txt"
if go l "$work/rejected" > /dev/null; then bad "a rejected package passes"; else expect "a package that the loader rejects: exit code" "$(cat "$work/l/exit-code")" 3; fi
arguments=(compare PACKAGE 1 1 campaign:1960)
sources=""
expect "sources without a key: played" "$(go k)" "run played"
expect "sources without a key: played again" "$(go k)" "run played"
sources="$(sources_tree save_check)"

# ---- What the programs open: the package, the tables, the record, the save, and the system
opened() { # opened PROGRAM ARGUMENTS...
    local others
    program "$1" "$(sources_tree "$1")" tree > "$work/build.log" 2>&1 || { bad "opened: $1 does not build"; tail -5 "$work/build.log"; return; }
    arguments=("${@:2}")
    printf '#!/usr/bin/env bash\nexec strace -f -qq -e trace=open,openat,openat2,creat,execve -o %q %q "$@"\n' "$work/$1.trace" "$program_file" > "$work/traced"
    chmod +x "$work/traced"
    program_file="$work/traced" start_run "$package" "$tables" "$work/opened-$1" "$work/opened-records" || { bad "opened: $1 fails"; return; }
    others="$(grep -v ENOENT "$work/$1.trace" | sed -nE 's/^[0-9]+ +[a-z0-9]+\((AT_FDCWD, )?"([^"]*)".*/\2/p' | sort -u |
        grep -E "^(/|\.\./)" | grep -vE "^($(realpath "$package")(/|$)|$(realpath "$tables")(/|$)|$work/|${TMPDIR:-/tmp}/save-check-[0-9]+\.upsave|/(lib|lib64|usr/lib|usr/bin|usr/share/locale|proc|sys|dev)/|/etc/ld\.so\.|/usr/bin/|/bin/)")"
    if [[ -z "$others" && -s "$work/$1.trace" ]]; then ok "opened: $1 reads nothing outside its key"; else bad "opened by $1 outside its key: $others"; fi
}
if command -v strace > /dev/null; then
    opened save_check compare PACKAGE 3 2 campaign:1960
    [[ "${1:-}" == --gate ]] || opened modes_run PACKAGE campaign:1955 steady 1
else echo "note no strace: the files that the programs open were not looked at"; fi

# ---- Limits
count() { find "$store/runs" -mindepth 1 -maxdepth 1 | wc -l; }
entry="$(find "$store/runs" -mindepth 1 -maxdepth 1 | head -1)"
touch -d '8 days ago' "$entry/used"
prune > /dev/null
if [[ -e "$entry" ]]; then bad "limits: an old entry stays"; else ok "limits: an old entry goes"; fi
entry="$(find "$store/runs" -mindepth 1 -maxdepth 1 | head -1)"
touch -d '1 hour ago' "$entry/used"
( flock 9; limit_runs=0; prune > /dev/null ) 9> "$store/locks/run-$(basename "$entry").lock"
if [[ -e "$entry" && "$(count)" == 1 ]]; then ok "limits: an entry in use stays, the others go"; else bad "limits: number, $(count) left, $(ls -d "$entry")"; fi
limit_gb=0 prune > /dev/null
expect "limits: size" "$(count)" 0

if [[ $failures == 0 ]]; then echo "STORE OK"; else echo "STORE FAIL: $failures"; exit 1; fi
