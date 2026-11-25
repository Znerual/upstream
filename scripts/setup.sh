#!/usr/bin/env bash
# Bootstrap of a fresh clone (docs/reproduce.md): checks the toolchains, installs the missing ones into the
# user's home or the repository (never system-wide), then hands over to pipeline/reproduce.py.
#
#   scripts/setup.sh [--install] [reproduce.py options...]
#
# --install   install what is missing: rustup (stable toolchain, into ~/.rustup and ~/.cargo), uv (into
#             ~/.local/bin) and Godot 4.7.2 (into .tools/godot-4.7.2/ of the repository). Without it the script
#             only reports what is missing and the command that would install it.
# Everything after that goes to `pipeline/reproduce.py` (for example `--quick`, `--steps build,check`, `--list`).
# System packages are never installed; the script names the ones it needs (a C toolchain for Rust crates with C
# code, xvfb-run for the headless game start of frontend/check.sh, unzip).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
install=0
if [[ "${1:-}" == "--install" ]]; then install=1; shift; fi
GODOT_VERSION=4.7.2
GODOT_DIR="$root/.tools/godot-$GODOT_VERSION"
GODOT_BIN="$GODOT_DIR/Godot_v${GODOT_VERSION}-stable_linux.x86_64"
GODOT_URL="https://github.com/godotengine/godot/releases/download/${GODOT_VERSION}-stable/Godot_v${GODOT_VERSION}-stable_linux.x86_64.zip"
missing=0

have() { command -v "$1" > /dev/null 2>&1; }

need() {  # need NAME HOW-TO-INSTALL
    echo "missing: $1"
    echo "  install: $2"
    missing=1
}

# Rust (cargo) through rustup, into the home directory.
if ! have cargo; then
    if [[ $install == 1 ]]; then
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
        # shellcheck disable=SC1091
        source "$HOME/.cargo/env"
    else
        need cargo "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   (or scripts/setup.sh --install)"
    fi
fi
# uv (Python and the pipeline's environment), into ~/.local/bin.
if ! have uv; then
    if [[ $install == 1 ]]; then
        curl -LsSf https://astral.sh/uv/install.sh | sh
        export PATH="$HOME/.local/bin:$PATH"
    else
        need uv "curl -LsSf https://astral.sh/uv/install.sh | sh   (or scripts/setup.sh --install)"
    fi
fi
# Godot 4.7.2 editor binary, into .tools/ of the repository (git-ignored).
if [[ -z "${GODOT:-}" && ! -x "$GODOT_BIN" ]]; then
    if [[ $install == 1 ]]; then
        have unzip || { echo "unzip is needed to unpack Godot (system package)"; exit 1; }
        mkdir -p "$GODOT_DIR"
        curl -L --fail -o "$GODOT_DIR/godot.zip" "$GODOT_URL"
        unzip -q -o "$GODOT_DIR/godot.zip" -d "$GODOT_DIR"
        rm -f "$GODOT_DIR/godot.zip"
        chmod +x "$GODOT_BIN"
    else
        need "Godot $GODOT_VERSION" "scripts/setup.sh --install (downloads $GODOT_URL into $GODOT_DIR)"
    fi
fi
# System tools that are only reported.
for tool in cc unzip xvfb-run; do
    have "$tool" || echo "note: '$tool' not found (system package; cc for crates with C code, unzip for archives, xvfb-run for the headless game start)"
done
if [[ $missing == 1 ]]; then
    echo "Install the missing tools (see above) and run scripts/setup.sh again."
    exit 1
fi
cd "$root"
exec uv run --project pipeline python -I pipeline/reproduce.py "$@"
