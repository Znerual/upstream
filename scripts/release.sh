#!/usr/bin/env bash
# Builds a self-contained Linux x86_64 release of the game: the exported game, the GDExtension library,
# the region tables (regions/), one or more game packages (data/export/<name>/), CREDITS.md, the font
# licences and a README, as a folder and as a .tar.xz archive in build/. Nothing is published, tagged
# or uploaded.
#
# Test the result with scripts/release_test.sh build/release/<name>.tar.xz.
# Usage: scripts/release.sh [--package NAME]... [--out DIR] [--no-archive] [--skip-build]
#   --package NAME   a package folder of data/export/ to ship (repeatable; default ybbs-opponitz).
#                    The first one is the package the game starts with when the default one is absent;
#                    every one can be chosen with `./upstream.x86_64 -- --package NAME`.
#   --out DIR        where the release folder and the archive go (default build/release)
#   --no-archive     leave the folder only
#   --skip-build     do not build the library (use frontend/bin/libupstream_godot.so as it is; it is then not
#                    path-remapped, so it may name /home/<user> in panic messages)
#
# Needs: cargo (the Rust toolchain), the Godot 4.7.2 editor binary (GODOT, else .tools/godot-4.7.2/,
# which in a worktree may be a link into the main checkout), curl and unzip.
#
# Export templates. Godot cannot export without the official export templates of its own version. They
# are not in the repository and not in ~/.local/share/godot: on the first run this script downloads the
# official `Godot_v<version>-stable_export_templates.tpz` (about 1.3 GB) from
#   https://github.com/godotengine/godot-builds/releases
# into .release-tools/download/ (git-ignored), unpacks only the Linux templates into
# .release-tools/xdg/godot/export_templates/<version>/ and runs the export with XDG_DATA_HOME pointing at
# .release-tools/xdg, so that the home folder of the developer stays untouched. Delete .release-tools/
# to get rid of it. By hand: download the .tpz, `unzip -j` templates/linux_release.x86_64 and
# templates/version.txt into that folder.
#
# The release runs from wherever it is unpacked: the game finds regions/ and data/export/ next to its
# executable (frontend/scripts/data_paths.gd) and the library next to it (the .gdextension of the
# export). No path of the developer's machine is compiled in; the game writes only its settings
# (user://, ~/.local/share/godot/app_userdata/Upstream) and the flood-record cache of a package that
# ships none (~/.cache/upstream, or $UPSTREAM_CACHE_DIR).
#
# Windows (not built here): add a "Windows Desktop" preset to frontend/export_presets.cfg, install the
# Windows templates (windows_release_x86_64.exe) the same way, add the Rust target
# `rustup target add x86_64-pc-windows-gnu` with `mingw-w64`, build upstream_godot.dll with
# `cargo build --release -p upstream-godot --target x86_64-pc-windows-gnu`, list it under
# [libraries] `windows.release.x86_64` in frontend/upstream.gdextension and ship it next to the .exe.
# The GPU path (wgpu) needs a test on Windows before a release.
set -euo pipefail
unset WAYLAND_DISPLAY

here="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$here")"
tools="$root/.release-tools"
godot="${GODOT:-$root/.tools/godot-4.7.2/Godot_v4.7.2-stable_linux.x86_64}"
out="$root/build/release"
archive=1
build=1
packages=()

while [[ $# -gt 0 ]]; do
    case "$1" in
        --package) packages+=("$2"); shift 2 ;;
        --out) out="$(realpath -m "$2")"; shift 2 ;;
        --no-archive) archive=0; shift ;;
        --skip-build) build=0; shift ;;
        -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done
[[ ${#packages[@]} -gt 0 ]] || packages=(ybbs-opponitz)

[[ -x "$godot" ]] || { echo "Godot not found: $godot (set GODOT)" >&2; exit 1; }
version_full="$("$godot" --version | head -1)"            # 4.7.2.stable.official.ed1daf0bf
templates_version="${version_full%.official*}"             # 4.7.2.stable
godot_release="${templates_version%.stable}-stable"        # 4.7.2-stable

# The packages must be complete before anything is built.
for pkg in "${packages[@]}"; do
    [[ -f "$root/data/export/$pkg/manifest.json" && -f "$root/data/export/$pkg/basin.json" ]] \
        || { echo "package data/export/$pkg is missing or incomplete" >&2; exit 1; }
done

# --- export templates -------------------------------------------------------------------------
templates="$tools/xdg/godot/export_templates/$templates_version"
if [[ ! -f "$templates/linux_release.x86_64" ]]; then
    mkdir -p "$tools/download" "$templates"
    tpz="$tools/download/Godot_v${godot_release}_export_templates.tpz"
    if [[ ! -f "$tpz" ]]; then
        echo "downloading the export templates (about 1.3 GB) ..."
        curl -fL --retry 3 -o "$tpz.part" \
            "https://github.com/godotengine/godot-builds/releases/download/${godot_release}/Godot_v${godot_release}_export_templates.tpz"
        mv "$tpz.part" "$tpz"
    fi
    unzip -j -o -q "$tpz" 'templates/linux_release.x86_64' 'templates/linux_debug.x86_64' 'templates/version.txt' -d "$templates"
    echo "export templates in $templates"
fi

# --- the library and the game -----------------------------------------------------------------
# The library is built in its own target folder with the paths of this machine removed from the binary
# (panic messages would otherwise carry /home/<user>/.cargo/... and the checkout's path).
if [[ $build -eq 1 ]]; then
    CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$root/target/release-remapped" \
        RUSTFLAGS="--remap-path-prefix=$HOME=/build/home --remap-path-prefix=$root=/build/upstream" \
        "$root/frontend/build.sh"
fi
[[ -f "$root/frontend/bin/libupstream_godot.so" ]] || { echo "frontend/bin/libupstream_godot.so is missing" >&2; exit 1; }

crate_version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/sim/upstream-godot/Cargo.toml" | head -1)"
commit="$(git -C "$root" rev-parse --short HEAD 2> /dev/null || echo unknown)"
name="upstream-${crate_version}-${commit}-linux-x86_64"
stage="$out/$name"
rm -rf "$stage"
mkdir -p "$stage/data/export"

# Import the project once (the import aborts on exit in this Godot version but writes the cache).
"$godot" --headless --path "$root/frontend" --import > /dev/null 2>&1 || true
XDG_DATA_HOME="$tools/xdg" "$godot" --headless --path "$root/frontend" --export-release "Linux x86_64" "$stage/upstream.x86_64" \
    > "$out/export.log" 2>&1 || { tail -30 "$out/export.log" >&2; echo "the export failed (log: $out/export.log)" >&2; exit 1; }
if grep -E "^(ERROR|SCRIPT ERROR)" "$out/export.log" > /dev/null; then grep -E "^(ERROR|SCRIPT ERROR)" -A2 "$out/export.log" >&2; echo "the export reported errors" >&2; exit 1; fi
[[ -x "$stage/upstream.x86_64" ]] || { echo "the export produced no executable" >&2; exit 1; }

# Strip the symbols of the library and of the engine binary (about a third of their size).
if command -v strip > /dev/null; then
    strip --strip-unneeded "$stage/upstream.x86_64" "$stage"/libupstream_godot.so 2> /dev/null || true
fi

# --- region tables, packages, documents -------------------------------------------------------
cp -r "$root/regions" "$stage/regions"
for pkg in "${packages[@]}"; do
    cp -rL "$root/data/export/$pkg" "$stage/data/export/$pkg"
done
# Provenance strings of the exporters name the checkout the package was built in (basin.json, wetland tables).
# Nothing reads them; they are made repository-relative, and the release must then hold no /home/ path at all.
find "$stage/data" -type f \( -name '*.csv' -o -name '*.json' -o -name '*.toml' -o -name '*.txt' \) -print0 \
    | xargs -0 sed -i -E 's#/home/[^/", :]+/[^", :]*/data/(processed|raw|export)/#data/\1/#g'
if leaks="$(grep -rIl "/home/" "$stage" 2> /dev/null)" && [[ -n "$leaks" ]]; then
    echo "the release still names a /home/ path:" >&2; echo "$leaks" >&2; exit 1
fi
cp "$root/CREDITS.md" "$stage/CREDITS.md"
mkdir -p "$stage/licenses"
cp "$root"/frontend/assets/fonts/OFL-*.txt "$stage/licenses/"
cp "$root/frontend/assets/news/CREDITS.md" "$stage/licenses/news-pictures.md"
# The licence of the Godot Engine and of the components bundled in the export (the engine knows them).
"$godot" --headless --path "$root/frontend" -s "$here/dump_godot_licenses.gd" -- "$stage/licenses/godot-engine.txt" > /dev/null 2>&1 || true
[[ -s "$stage/licenses/godot-engine.txt" ]] || { echo "could not write the Godot licence texts" >&2; exit 1; }
cat > "$stage/README.txt" << README
Upstream, a strategy game about drinking water on a simulated catchment (Linux x86_64).
Version ${crate_version}, commit ${commit}.

Run:    ./upstream.x86_64
Needs:  a desktop with OpenGL 3.3 (the game uses the Compatibility renderer); a GPU with Vulkan is used for the
        simulation preview when there is one, otherwise the CPU does it. About 2 GB of memory for a catchment.

Maps in this folder (data/export/): ${packages[*]}
Choose one:   ./upstream.x86_64 -- --package NAME      (or UPSTREAM_DATA=data/export/NAME ./upstream.x86_64)

The folders regions/ and data/export/ must stay next to upstream.x86_64, together with libupstream_godot.so and
upstream.pck. The game writes its settings (sound, map detail) to ~/.local/share/godot/app_userdata/Upstream/ and
caches computed flood records in ~/.cache/upstream/ (UPSTREAM_CACHE_DIR changes it).

Data sources, fonts, pictures and software licences: CREDITS.md and licenses/.
No licence for the game itself has been chosen yet; see CREDITS.md. This build is for testing: CREDITS.md lists
flags (for example an OpenStreetMap-derived table inside the packages) that must be settled before it is passed on.
README
echo "$name" > "$stage/VERSION"
echo "NOTE: not for public distribution before the flags of CREDITS.md are settled (no licence chosen, ODbL table, DEM terms)." >&2

# --- archive ----------------------------------------------------------------------------------
if [[ $archive -eq 1 ]]; then
    (cd "$out" && tar --sort=name --owner=0 --group=0 --numeric-owner -cf - "$name" | xz -T3 -6 > "$name.tar.xz")
    ls -l "$out/$name.tar.xz"
fi
du -sh "$stage"
echo "release: $stage"
