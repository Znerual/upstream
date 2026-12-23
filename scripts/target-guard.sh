#!/usr/bin/env bash
# target-guard.sh [--dry-run]: keeps the Cargo build folders of this repository and all its worktrees within fixed sizes.
# Incremental compilation is on (faster rebuilds), and its cache only grows; this script is the limit.
# Run by the user timer `upstream-target-guard.timer` every 10 minutes (scripts/install-target-guard.sh) or by hand.
#
# Limits (GB), override through the environment:
#   GUARD_INCREMENTAL_GB  incremental cache of one build folder            (default 8)
#   GUARD_TARGET_GB       one build folder as a whole                       (default 45)
#   GUARD_TOTAL_GB        all build folders together                        (default 150)
#   GUARD_FREE_GB         free space that must remain on the file system    (default 100)
# A build folder in which Cargo is working (its lock is held) is never touched; it is checked again at the next run.
set -euo pipefail
DRY=0; [ "${1:-}" = "--dry-run" ] && DRY=1
INC=${GUARD_INCREMENTAL_GB:-8}; TGT=${GUARD_TARGET_GB:-45}; TOT=${GUARD_TOTAL_GB:-150}; FREE=${GUARD_FREE_GB:-100}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
gb() { if [ -e "$1" ]; then du -s --block-size=1G "$1" 2>/dev/null | cut -f1; else echo 0; fi; }
say() { echo "$(date '+%F %T') $*"; }
# Runs the command while holding the build locks of both profiles; skips when a build holds one.
locked() {
  local t=$1; shift
  ( for p in debug release; do
      [ -d "$t/$p" ] || continue
      exec {fd}>>"$t/$p/.cargo-lock"; flock -n "$fd" || { say "busy, skipped: $t"; exit 0; }
    done
    if [ $DRY = 1 ]; then say "dry run: $*"; else "$@"; fi )
}
drop_incremental() { find "$1" -mindepth 2 -maxdepth 2 -type d -name incremental -exec rm -rf {} +; }
mapfile -t TREES < <(git -C "$ROOT" worktree list --porcelain | sed -n 's/^worktree //p')
TARGETS=(); for w in "${TREES[@]}"; do [ -d "$w/target" ] && TARGETS+=("$w/target"); done
[ ${#TARGETS[@]} -gt 0 ] || exit 0
for t in "${TARGETS[@]}"; do
  i=0; for d in "$t"/*/incremental; do i=$((i + $(gb "$d"))); done
  if [ "$i" -gt "$INC" ]; then say "incremental $i GB > $INC GB: $t"; locked "$t" drop_incremental "$t"; fi
  s=$(gb "$t")
  if [ "$s" -gt "$TGT" ]; then say "build folder $s GB > $TGT GB: $t"; locked "$t" cargo sweep --maxsize "${TGT}GB" "$(dirname "$t")"; fi
done
total=0; for t in "${TARGETS[@]}"; do total=$((total + $(gb "$t"))); done
free=$(df --output=avail --block-size=1G "$ROOT" | tail -1 | tr -d ' ')
if [ "$total" -gt "$TOT" ] || [ "$free" -lt "$FREE" ]; then
  say "all build folders $total GB (limit $TOT), free $free GB (minimum $FREE): dropping every incremental cache"
  for t in "${TARGETS[@]}"; do locked "$t" drop_incremental "$t"; done
  # Still too large: shrink the largest folders first, each to half of the single limit.
  mapfile -t BY_SIZE < <(for u in "${TARGETS[@]}"; do echo "$(gb "$u") $u"; done | sort -rn | cut -d' ' -f2-)
  for t in "${BY_SIZE[@]}"; do
    total=0; for u in "${TARGETS[@]}"; do total=$((total + $(gb "$u"))); done
    free=$(df --output=avail --block-size=1G "$ROOT" | tail -1 | tr -d ' ')
    { [ "$total" -gt "$TOT" ] || [ "$free" -lt "$FREE" ]; } || break
    locked "$t" cargo sweep --maxsize "$((TGT / 2))GB" "$(dirname "$t")"
  done
fi
