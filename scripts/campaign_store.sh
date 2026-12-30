# shellcheck shell=bash
# The store of played campaigns, for all worktrees. Read by scripts/gate.sh and scripts/campaign_cache.sh, not run by itself.
# What the key of a run covers and why: docs/testing.md, "The store of campaigns".
#
# $store = ${UPSTREAM_GATE_CACHE:-~/.cache/upstream-gate}/v3
#   programs/<key>/        program, key.txt, made, sums, commits (the commits it served), used (time of the last use)
#   runs/<key>/            key.txt, made, out/ (stdout, stderr and the files the run wrote), sums, used: one run
#   records/<key>/         the flood record of a package, which the program computes at its first load and checks by a key of its own
#   locks/ (never removed), tmp/ (unfinished entries), source/ and target/ (builds of commits)
# An entry is made in tmp/ and moved into place when it is complete. Its files are compared with their checksums at every use.
# Whatever is in doubt is played again.
#
# The caller has set $root (the worktree) and may set $threads (3), the threads of a run, which do not change its result.

store="${UPSTREAM_GATE_CACHE:-$HOME/.cache/upstream-gate}/v3"
limit_gb="${UPSTREAM_GATE_CACHE_GB:-8}"
limit_days="${UPSTREAM_GATE_CACHE_DAYS:-7}"
limit_programs="${UPSTREAM_GATE_CACHE_PROGRAMS:-24}"
limit_runs="${UPSTREAM_GATE_CACHE_RUNS:-1000}"
for number in "$limit_gb" "$limit_days" "$limit_programs" "$limit_runs"; do
    [[ "$number" =~ ^[0-9]+$ ]] || { echo "UPSTREAM_GATE_CACHE_GB, _DAYS, _PROGRAMS and _RUNS are whole numbers" >&2; exit 2; }
done
threads="${threads:-3}"

kilobytes() { du -sk "$@" 2> /dev/null | awk '{ n += $1 } END { print n + 0 }'; }
gigabytes() { awk -v k="$1" 'BEGIN { printf "%.1f GB", k / 1048576 }'; }
digest() { sha256sum | cut -c1-40; }
# whole FOLDER: the files of the entry are those that were written, no more and no fewer.
whole() {
    [[ -f "$1/sums" ]] && (cd "$1" && sha256sum --check --status --strict sums 2> /dev/null &&
        [[ "$(find . -type f ! -name used ! -name commits ! -path './sums*' | wc -l)" == "$(wc -l < sums)" ]])
}
# seal FOLDER: writes the checksums of its files.
seal() { (cd "$1" && find . -type f ! -name used ! -name commits ! -path './sums*' -print0 | sort -z | xargs -0 sha256sum > sums.new && mv sums.new sums) && touch "$1/used"; }
# discard FOLDER: out of its place first, so that nobody finds half of it.
discard() { local to; to="$(mktemp -d "$store/tmp/old.XXXXXX")" && mv "$1" "$to/" && rm -rf "$to"; }
# locked NAME COMMAND...: the command under this lock of the store; says when it had to wait for another process.
locked() {
    local name="$1" start=$SECONDS
    shift
    ( flock -n 9 || { flock 9; ((SECONDS - start < 2)) || echo "waited $((SECONDS - start)) s for another run of the store (${name:0:20})"; }
      "$@" ) 9> "$store/locks/$name.lock"
}
open_store() { mkdir -p "$store"/{programs,runs,records,locks,tmp} && how="$(how_built)"; }

# ---- The sources of a program
#
# The program is made from Cargo.toml, Cargo.lock, .cargo/, regions/ and sim/ alone, without the files that only tests and the
# other examples compile (tests.rs, *_tests.rs, sim/*/tests/, sim/*/examples/). This is not assumed: a program of a commit is built
# from an archive with exactly these files, and that of a worktree is kept only when the list of files that cargo writes beside it
# (dep-info) names no other. The key holds the names, modes and contents of the files.

# belongs PROGRAM: of lines that end in a tab and a path, those of the sources of this program.
belongs() {
    awk -F'\t' -v own="sim/upstream-godot/examples/$1.rs" '
        $2 !~ /^(Cargo\.toml$|Cargo\.lock$|\.cargo\/|regions\/|sim\/)/ { next }
        $2 == own { print; next }
        $2 ~ /^sim\/[^\/]*\/(tests|examples)\// || $2 ~ /^sim\/.*(\/|_)tests\.rs$/ { next }
        { print }'
}
# listed_commit COMMIT PROGRAM, listed_tree PROGRAM: a line "mode blob<tab>path" for each source, of a commit and of the worktree.
listed_commit() { git -C "$root" -c core.quotePath=false ls-tree -r --full-tree "$1" | awk -F'\t' '{ split($1, a, " "); print a[1] " " a[3] "\t" $2 }' | belongs "$2" | LC_ALL=C sort -t$'\t' -k2; }
listed_tree() (
    cd "$root" || exit 1
    # Files that git ignores count too. The contents are taken as they are, without the filters of git.
    git -c core.quotePath=false ls-files -co -- Cargo.toml Cargo.lock .cargo regions sim | sort -u | sed 's/^/\t/' | belongs "$1" | cut -f2 |
        while IFS= read -r path; do if [[ -e "$path" || -L "$path" ]]; then echo "$path"; fi; done > "$2" || exit 1
    paste -d' ' <(while IFS= read -r path; do
        if [[ -L "$path" ]]; then echo 120000; elif [[ -x "$path" ]]; then echo 100755; else echo 100644; fi; done < "$2") \
        <(git hash-object --no-filters --stdin-paths < "$2") | paste - "$2" | LC_ALL=C sort -t$'\t' -k2
)
sources_commit() { local list; list="$(listed_commit "$1" "$2")" && [[ -n "$list" ]] && ! grep -q '^120000' <<< "$list" && digest <<< "$list"; }
sources_tree() {
    local list file
    file="$(mktemp)"
    list="$(listed_tree "$1" "$file")" && [[ -n "$list" ]] && ! grep -q '^120000' <<< "$list" && digest <<< "$list"
    local code=$?
    rm -f "$file"
    return $code
}
# How the program was built, beside the sources: compiler, linker settings, library of the mathematical functions, processor.
how_built() {
    local dir="$root"
    { echo "layout 4, --release -p upstream-godot"; rustc -vV; cargo -V; cc --version; getconf GNU_LIBC_VERSION; uname -m
      grep -m1 'model name' /proc/cpuinfo
      env | grep -E '^(RUSTFLAGS|RUSTC|RUSTUP_TOOLCHAIN|CARGO_|CC|CXX|CFLAGS|CXXFLAGS|LDFLAGS)' | grep -vE '^CARGO_(BUILD_JOBS|HOME|TARGET_DIR|TERM_)' | sort
      cat "${CARGO_HOME:-$HOME/.cargo}"/config "${CARGO_HOME:-$HOME/.cargo}"/config.toml 2> /dev/null
      # cargo reads the settings of every folder above, too.
      while dir="$(dirname "$dir")"; [[ "$dir" != / && "$dir" != "$HOME" ]]; do cat "$dir"/.cargo/config "$dir"/.cargo/config.toml 2> /dev/null; done
      true
    } | digest
}

# ---- Programs

# Only programs that read nothing but their package, the region tables and the flood record (scripts/campaign_store_test.sh looks at the
# files they open), and write nothing but their output, the flood record and files that a variable names.
known_program() {
    case "$1" in
        save_check) kind=--bin made_in=release ;;
        modes_run) kind=--example made_in=release/examples ;;
        *) echo "error: $1 is not a program of the store (save_check, modes_run): see known_program in scripts/campaign_store.sh" >&2; return 1 ;;
    esac
}
program_text() { echo "program $1 of the sources $2, built by $how"; }
# keep_program NAME SOURCES FILE FROM: puts a program into its place (under the lock of its key).
keep_program() {
    local new
    new="$(mktemp -d "$store/tmp/program.XXXXXX")" || return 1
    cp "$3" "$new/program" && program_text "$1" "$2" > "$new/key.txt" &&
        echo "made $(date '+%Y-%m-%d %H:%M') by $(basename "$root") from $4" > "$new/made" && seal "$new" &&
        mv -T "$new" "$store/programs/$(program_text "$1" "$2" | digest)"
}
# has_program NAME SOURCES: it is there and whole; a damaged one goes.
has_program() {
    local at
    at="$store/programs/$(program_text "$1" "$2" | digest)"
    [[ -e "$at" ]] || return 1
    if whole "$at" && [[ "$(cat "$at/key.txt")" == "$(program_text "$1" "$2")" ]]; then touch "$at/used"; return 0; fi
    echo "program $1 ${2:0:7} damaged, made again"
    discard "$at"
    return 1
}
# build_commit NAME SOURCES COMMIT: the program of a commit, from an archive of its sources. (Under the locks of the key and of the build.)
build_commit() {
    local source="$store/source" start=$SECONDS list
    list="$(mktemp)"
    listed_commit "$3" "$1" | cut -f2 > "$list"
    rm -rf "$source"
    mkdir -p "$source" || return 1
    # The examples and tests are left out of what is unpacked. -m: the files take the time of unpacking, not that of the commit.
    # With commit times cargo reused a library built later from another commit, because its sources looked older.
    git -C "$root" archive "$3" | tar -x -m -C "$source" --verbatim-files-from -T "$list" || return 1
    rm -f "$list"
    CARGO_TARGET_DIR="$store/target" cargo build --release --manifest-path "$source/Cargo.toml" -p upstream-godot "$kind" "$1" || return 1
    keep_program "$1" "$2" "$store/target/$made_in/$1" "commit ${3:0:7} in $((SECONDS - start)) s" || return 1
    echo "program $1 ${2:0:7} built from ${3:0:7} in $((SECONDS - start)) s"
}
# build_tree NAME SOURCES: the program of the worktree, from its own build folder. It is kept only when it is certain that it is made
# of these sources and of nothing else; else the result is 3, and the program stands in the build folder alone.
build_tree() {
    local start=$SECONDS began file list path target="${CARGO_TARGET_DIR:-$root/target}"
    # Cargo compares times: a file that came back with an old time (mv, cp -p) would not be compiled again. The time of the last change of
    # the entry in the file system tells: such a file gets the time of now.
    (cd "$root" && find Cargo.toml Cargo.lock .cargo regions sim -type f -printf '%T@ %C@ %p\n' | awk '$2 - $1 > 1 { sub(/^[^ ]* [^ ]* /, ""); print }' |
        xargs -d '\n' -r touch -c --) || return 1
    began="$(mktemp)"
    (cd "$root" && cargo build --release -p upstream-godot "$kind" "$1") || { rm -f "$began"; return 1; }
    file="$target/$made_in/$1"
    list="$(mktemp)"
    listed_tree "$1" "$list.paths" | cut -f2 > "$list"
    # The files that cargo says it has read, one a line, without the program itself, and without what the build script of a crate of the
    # repository has made: it is made of files that the script names to cargo, and these are in the list too.
    path="$(sed -e 's/^[^:]*: *//' -e 's/\\ /\x01/g' "$file.d" | tr ' ' '\n' | tr '\001' ' ' | grep . | grep -vE "^$target/release/build/upstream-[a-z]+-[0-9a-f]+/out/" |
        while IFS= read -r path; do realpath -ms --relative-to="$root" "$path"; done | sort -u | grep -vxFf "$list")"
    if [[ -n "$path" ]]; then
        echo "not kept: the program is made of files outside its key: $(head -3 <<< "$path" | paste -sd' ')"
    elif [[ -n "$(cd "$root" && find Cargo.toml Cargo.lock .cargo regions sim -newercm "$began" -print -quit)" || "$(sources_tree "$1")" != "$2" ]]; then
        echo "not kept: the sources changed during the build"
    elif keep_program "$1" "$2" "$file" "its worktree at $(git -C "$root" rev-parse --short HEAD) in $((SECONDS - start)) s"; then
        echo "program $1 ${2:0:7} built in the worktree in $((SECONDS - start)) s"
        rm -f "$began" "$list" "$list.paths"
        return 0
    else
        return 1
    fi
    rm -f "$began" "$list" "$list.paths"
    return 3
}
ensure_program() { has_program "$1" "$2" || if [[ "$3" == tree ]]; then build_tree "$1" "$2"; else locked build build_commit "$1" "$2" "$3"; fi; }
# program NAME SOURCES FROM: sets $program_file to the program; FROM is a commit, or "tree" for the worktree. The result is 3 when the
# program must not be kept, and neither what it plays: SOURCES is empty, or see build_tree.
program() {
    local kind made_in key code
    known_program "$1" || return 1
    key="$(program_text "$1" "$2" | digest)"
    program_file="$store/programs/$key/program"
    if [[ -n "$2" ]]; then
        locked "program-$key" ensure_program "$1" "$2" "$3"
        code=$?
        [[ $code == 3 ]] || return $code
    else
        echo "not kept: the sources have no key (a link among them?)"
        (cd "$root" && cargo build --release -p upstream-godot "$kind" "$1") || return 1
    fi
    program_file="${CARGO_TARGET_DIR:-$root/target}/$made_in/$1"
    return 3
}

# ---- Runs

# Names and contents of a folder, without `cache/`: a package, or region tables.
folder_key() {
    (cd "$1" && { find -L . -path ./cache -prune -o -printf '%y %P\n' | LC_ALL=C sort; find -L . -path ./cache -prune -o -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum; }) | digest
}
# The variables of the caller that reach a run: all UPSTREAM_* except those of the checks and those that only say where something is.
caller_variables() {
    env | grep -E '^UPSTREAM_' | grep -vE '^UPSTREAM_(GATE_|CHECK_|DATA=|REGIONS=|RUNS_REGIONS=|CACHE_DIR=|SAVES=|COMPUTE=)' | LC_ALL=C sort
}
# run_text PROGRAM SOURCES PACKAGE CONTENT REGIONS: all that decides the result of a run; its digest is the key. The arguments and the
# variables are in the arrays $arguments and $variables.
run_text() {
    program_text "$1" "$2"
    echo "package $(basename "$3") $4"
    echo "regions $5"
    printf 'argument %q\n' "${arguments[@]}"
    printf 'variable %q\n' UPSTREAM_COMPUTE=cpu "${variables[@]}" | LC_ALL=C sort
}
# start_run PACKAGE REGIONS FOLDER RECORDS COMMAND: plays with FOLDER as working folder. Nothing of the environment of the caller reaches
# it but the variables of the key, so a variable that is not in the key cannot change the result.
start_run() {
    local package regions to records
    package="$(realpath "$1")" regions="$(realpath "$2")" to="$3" records="$4"
    # The folder name of the package is part of the run (grades, scenarios): a link keeps its name.
    [[ "$(basename "$package")" == "$(basename "$1")" ]] || package="$(realpath -s "$1")"
    mkdir -p "$to" "$records" || return 1
    (cd "$to" && exec env -i PATH="$PATH" HOME="$to" LANG=C.UTF-8 TMPDIR="${TMPDIR:-/tmp}" RAYON_NUM_THREADS="$threads" \
        UPSTREAM_REGIONS="$regions" UPSTREAM_RUNS_REGIONS="$regions" UPSTREAM_CACHE_DIR="$records" \
        UPSTREAM_COMPUTE=cpu "${variables[@]}" "$program_file" "${arguments[@]//PACKAGE/$package}" > stdout 2> stderr)
}
# The flood record of a package is kept by program, package, tables and by the path and file times that the program asks for, so that two
# runs do not overwrite the record of each other.
records_folder() { # PROGRAM SOURCES PACKAGE CONTENT REGIONS
    echo "$store/records/$({ program_text "$1" "$2"; echo "$4 $5"; realpath "$3"; find -L "$3" -type f -printf '%P %s %T@\n' | LC_ALL=C sort; } | digest)"
}
# play_run LABEL PROGRAM SOURCES FROM PACKAGE CONTENT REGIONS_FOLDER REGIONS TO PLACE: plays one run and puts it at PLACE; when it must not
# be kept, its files go to TO alone and the result is 3. (Under the lock of the run.)
play_run() {
    local label="$1" package="$5" content="$6" folder="$7" new start program_file records keep=1 code=0
    program "$2" "$3" "$4"
    case $? in 0) ;; 3) keep=0 ;; *) return 1 ;; esac
    start=$SECONDS
    records="$(records_folder "$2" "$3" "$package" "$content" "$8")"
    new="$(mktemp -d "$store/tmp/run.XXXXXX")" || return 1
    if [[ $keep == 0 ]]; then
        # A copy, so that a build beside the run does not change the program; and its flood record goes with it.
        cp "$program_file" "$new/program" && program_file="$new/program" records="$new/records" || return 1
    fi
    # In use until the run ends, so that nobody removes them: save_check starts itself a second time.
    exec 5> "$store/locks/use-$(basename "$(dirname "$program_file")").lock" 6> "$store/locks/use-$(basename "$records").lock"
    flock -s 5; flock -s 6
    mkdir -p "$records" && touch "$records/used"
    start_run "$package" "$folder" "$new/out" "$records" || code=$?
    if ((code)); then
        # The caller sees what the run said, and its exit code in the file exit-code of TO; a failed run is not kept.
        echo "error: the run failed: $label"
        tail -n 20 "$new/out/stdout" "$new/out/stderr"
        [[ -z "$9" ]] || { rm -rf "$9"; mkdir -p "$(dirname "$9")"; cp -a "$new/out" "$9"; echo "$code" > "$9/exit-code"; }
        rm -rf "$new"
        return 1
    fi
    if [[ "$(folder_key "$package")" != "$content" || "$(folder_key "$folder")" != "$8" ]]; then
        echo "error: the package $package or the tables $folder changed during the run: $label"
        rm -rf "$new"
        return 1
    fi
    # Two equal states of save_check: one file is enough.
    if [[ -f "$new/out/resumed.msgpack" ]] && cmp -s "$new/out/uninterrupted.msgpack" "$new/out/resumed.msgpack"; then
        ln -f "$new/out/uninterrupted.msgpack" "$new/out/resumed.msgpack"
    fi
    if [[ $keep == 0 ]]; then
        [[ -z "$9" ]] || { rm -rf "$9" && mkdir -p "$(dirname "$9")" && cp -a "$new/out" "$9"; } || return 1
        rm -rf "$new"
        echo "$label played in $((SECONDS - start)) s, not kept"
        return 3
    fi
    run_text "$2" "$3" "$package" "$content" "$8" > "$new/key.txt"
    echo "played $(date '+%Y-%m-%d %H:%M') by $(basename "$root") in $((SECONDS - start)) s: $label" > "$new/made"
    seal "$new" && mv -T "$new" "${10}" || return 1
    echo "$label played in $((SECONDS - start)) s"
}
# fetch_run LABEL PROGRAM SOURCES FROM PACKAGE CONTENT REGIONS_FOLDER REGIONS TO KEY: under the lock of the run.
fetch_run() {
    local at="$store/runs/${10}" text
    text="$(run_text "$2" "$3" "$5" "$6" "$8")"
    if [[ -e "$at" ]]; then
        if whole "$at" && [[ "$(cat "$at/key.txt")" == "$text" ]]; then
            echo "$1 kept ($(cut -d: -f1-2 "$at/made"))"
        else
            echo "$1 damaged, played again"
            discard "$at" || return 1
        fi
    fi
    if [[ ! -e "$at" ]]; then
        play_run "${@:1:9}" "$at"
        case $? in 0) ;; 3) return 0 ;; *) return 1 ;; esac
    fi
    touch "$at/used"
    [[ -z "$9" ]] || { rm -rf "$9" && mkdir -p "$(dirname "$9")" && cp -a "$at/out" "$9"; }
}
# campaign LABEL PROGRAM SOURCES FROM PACKAGE CONTENT REGIONS_FOLDER REGIONS TO: the run of the arrays $arguments (with the word PACKAGE for
# the package) and $variables, from the store or played; a copy of its files goes to the folder TO, which it replaces (empty: none).
campaign() {
    local key
    key="$(run_text "$2" "$3" "$5" "$6" "$8" | digest)"
    locked "run-$key" fetch_run "$@" "$key"
}

# without_clock FOLDER: names and contents of the files of a run, without the clock readings of modes_run and save_check.
without_clock() {
    (cd "$1" && find . -type f ! -name '*.msgpack' ! -name '*.csv' -print0 | LC_ALL=C sort -z | xargs -0 -r sed -E -s \
        -e 's/\[load [0-9]+ s, play [0-9]+ s\]/[clock]/' -e 's/[0-9]+\.[0-9]+ s\b/clock/g' -e 's/^/line /'
     # The column turn_ms is the last of the economy series.
     for f in ./*.csv; do [[ ! -f "$f" ]] || { echo "$f"; if head -1 "$f" | grep -q ',turn_ms$'; then awk -F, -v OFS=, '{ if (NF == n || NR == 1) { n = NF; $NF = "clock" } print }' "$f"; else cat "$f"; fi; }; done | sha256sum
     find . -name '*.msgpack' -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum)
}

# ---- Limits

# The entries, the longest unused first.
entries() { find "$store"/programs "$store"/runs "$store"/records -mindepth 2 -maxdepth 2 -name used -printf '%T@ %h\n' 2> /dev/null | sort -n | cut -d' ' -f2-; }
# remove ENTRY: unless it is in use.
remove() {
    local lock
    case "$1" in */runs/*) lock=run- ;; *) lock=use- ;; esac
    ( flock -n 9 && discard "$1" ) 9> "$store/locks/$lock$(basename "$1").lock"
}
# prune: removes what was not used for $limit_days days, then the longest unused beyond the numbers and $limit_gb.
prune() {
    local entry total removed=0 programs runs size old
    find "$store/tmp" -mindepth 1 -maxdepth 1 -mmin +1440 -exec rm -rf {} +
    # The folder of cargo grows with every commit; the next build starts it again.
    if (($(kilobytes "$store/target") * 4 > limit_gb * 1048576)); then locked build rm -rf "$store/target"; fi
    total="$(kilobytes "$store")"
    programs="$(find "$store/programs" -mindepth 1 -maxdepth 1 | wc -l)"
    runs="$(find "$store/runs" -mindepth 1 -maxdepth 1 | wc -l)"
    while read -r entry; do
        [[ -n "$entry" ]] || continue
        old=0
        [[ -z "$(find "$entry/used" -mmin "+$((limit_days * 1440))" 2> /dev/null)" ]] || old=1
        case "$entry" in
            */programs/*) ((programs <= limit_programs)) || old=1 ;;
            */runs/*) ((runs <= limit_runs)) || old=1 ;;
        esac
        ((old || total > limit_gb * 1048576)) || continue
        size="$(kilobytes "$entry")"
        remove "$entry" || continue
        removed=$((removed + 1)) total=$((total - size))
        case "$entry" in */programs/*) programs=$((programs - 1)) ;; */runs/*) runs=$((runs - 1)) ;; esac
    done <<< "$(entries)"
    echo "store: $(gigabytes "$(kilobytes "$store")") of at most $limit_gb GB, $programs programs of at most $limit_programs, $runs runs of at most $limit_runs, $limit_days days; $removed removed"
}
# One line for each program with the runs played with it, the last used first.
store_state() {
    local entry sources
    echo "store $store: $(gigabytes "$(kilobytes "$store")") of at most $limit_gb GB, $limit_days days, $(find "$store/programs" -mindepth 1 -maxdepth 1 2> /dev/null | wc -l) programs of at most $limit_programs," \
        "$(find "$store/runs" -mindepth 1 -maxdepth 1 2> /dev/null | wc -l) runs of at most $limit_runs"
    # The sources of a run stand in the first line of its key.
    find "$store/runs" -mindepth 2 -maxdepth 2 -name key.txt -exec head -qn1 {} + 2> /dev/null | sort | uniq -c | while read -r count _ name _ _ _ sources _; do
        sources="${sources%,}"
        entry="$(grep -lsF "program $name of the sources $sources" "$store"/programs/*/key.txt | head -1)"
        entry="${entry%/key.txt}"
        echo "$(date -r "${entry:-$store}/used" '+%Y-%m-%d %H:%M' 2> /dev/null || echo "program removed")  $name ${sources:0:7}  $count runs  $(cat "${entry:-/none}/made" 2> /dev/null)" \
            "$(if [[ -f "${entry:-/none}/commits" ]]; then echo " commits: $(cut -c1-7 "$entry/commits" | paste -sd' ')"; fi)"
    done | sort -r | sed 's/^/  /'
    if [[ -d "$(dirname "$store")/v2" ]]; then
        echo "older cache $(dirname "$store")/v2: $(gigabytes "$(kilobytes "$(dirname "$store")/v2")"), used only by gates of branches with the older script"
    fi
}
