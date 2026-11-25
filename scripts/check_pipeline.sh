#!/usr/bin/env bash
# Checks of the Python pipeline: the linter (ruff, default rule set of the pinned version, no findings allowed) and
# the unit tests of pipeline/ (pytest). Called by frontend/check.sh; runs on its own as well.
# Usage: scripts/check_pipeline.sh
# A justified exception is a per-line `# noqa: <code> - <reason>`; no rule is switched off for whole files.
set -uo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
# Pinned: a newer ruff may add default rules, which must not turn the check red without a change in the code.
ruff_version="0.17.6"
status=0
if out="$(cd "$root" && uvx -q "ruff@$ruff_version" check pipeline 2>&1)"; then
    echo "ok   ruff (pipeline, ruff $ruff_version)"
else
    echo "FAIL ruff (pipeline, ruff $ruff_version)"
    echo "$out" | tail -40
    status=1
fi
if out="$(cd "$root" && uv run -q --project pipeline --with pytest python -m pytest -q -p no:cacheprovider pipeline 2>&1)"; then
    echo "ok   pipeline tests ($(echo "$out" | tail -1))"
else
    echo "FAIL pipeline tests"
    echo "$out" | tail -40
    status=1
fi
exit $status
