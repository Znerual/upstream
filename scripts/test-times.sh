#!/usr/bin/env bash
# Seconds of every Rust test, slowest first: each test runs in a process of its own from the test binaries of `cargo test`
# (libtest prints times only on a nightly compiler). A fixture shared within a binary is therefore built once per test here,
# so the sum is an upper bound of the time of `cargo test`.
# Usage: scripts/test-times.sh [--ignored] [FILTER] > times.tsv     columns: seconds, result, binary, test
#   --ignored  times the ignored tests (the slow tier and the tests that need a package) instead of the others
#   TIMES_JOBS tests at the same time (default 3)
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
ignored=0
if [[ "${1:-}" == "--ignored" ]]; then ignored=1; shift; fi
filter="${1:-}"
# One line per test: binary, folder of its crate (the working folder under cargo), name.
one() {
    local start result=ok
    start=$(date +%s.%N)
    (cd "$2" && "$1" --exact "$3" --include-ignored) > /dev/null 2>&1 || result=FAILED
    printf '%.3f\t%s\t%s\t%s\n' "$(echo "$(date +%s.%N) - $start" | bc)" "$result" "$(basename "$1" | sed 's/-[0-9a-f]*$//')" "$3"
}
export -f one
names() { "$@" --list --format terse 2> /dev/null | sed -n 's/: test$//p' | sort; }
# The variables that cargo sets for a test and that the tests read, and the settings of .cargo/config.toml.
export RUST_MIN_STACK=16777216
cargo test --manifest-path "$root/Cargo.toml" --workspace --no-run --message-format=json 2> /dev/null \
    | python3 -c '
import json, os, sys
for line in sys.stdin:
    m = json.loads(line)
    if m.get("reason") == "compiler-artifact" and m.get("executable") and m["profile"]["test"]:
        print(m["executable"], os.path.dirname(m["manifest_path"]), sep="\t")' \
    | while IFS=$'\t' read -r binary folder; do
        # `--list` alone names the ignored tests too.
        if ((ignored)); then names "$binary" --ignored; else comm -23 <(names "$binary") <(names "$binary" --ignored); fi | { grep -F -- "$filter" || true; } | awk -v b="$binary" -v d="$folder" '{print b; print d; print}'
    done \
    | xargs -d '\n' -r -n 3 -P "${TIMES_JOBS:-3}" bash -c 'one "$@"' _ | sort -rn
