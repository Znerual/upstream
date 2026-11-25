#!/usr/bin/env bash
# Screenshots of every map view (with its inspector), every build tool, every window and law section, on a package,
# for the UI audit (docs/ui-design.md, section 9). Never on the user's display: xvfb with the x11 driver.
# Usage: frontend/tools/audit_shots.sh OUT_DIR PACKAGE_DIR [GROUP ...]
#   GROUP: views, tools, windows, start (default all). JOBS (default 3) at a time, SHOT_TIMEOUT seconds per shot (240),
#   SEASONS played before the shot (8), INSPECT the unit inspected in the views (6; on the country package
#   an Austrian unit such as 431, Vienna), ONLY a list of shot names, NO_BUILD=1 to skip the library build.
set -uo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
root="$(dirname "$here")"
godot="${GODOT:-$root/.tools/godot-4.7.2/Godot_v4.7.2-stable_linux.x86_64}"
out="${1:?usage: audit_shots.sh OUT_DIR PACKAGE_DIR [GROUP ...]}"
package="${2:?usage: audit_shots.sh OUT_DIR PACKAGE_DIR [GROUP ...]}"
shift 2
groups=" ${*:-views tools windows start} "
mkdir -p "$out"
out="$(cd "$out" && pwd)"
package="$(cd "$package" && pwd)"
jobs_max="${JOBS:-3}"
seasons="${SEASONS:-8}"
inspect="${INSPECT:-6}"

views=(terrain rivers snow soil frost geology groundwater lakes springs quality nitrate bacteria sediment watertemp
  landcover water_use glaciers wetlands floodplains ecology hydropower health)
tools=(reservoir wells pipeline treatment station flood_protection landuse wastewater wetland floodplain storm_water
  soil_care buffer_strip infiltration_basin injection_well bank_filtration hydropower hydropower_upgrade pumped_storage
  fish_pass hazard_protection)
windows=(research law law_buildings law_health law_land law_energy law_food supply budget energy food health climate)

shots=()
base="UPSTREAM_DATA=$package UPSTREAM_DEV_PRESET=all UPSTREAM_SEASONS=$seasons"
[[ "$groups" == *" start "* ]] && shots+=("start|UPSTREAM_DATA=$package UPSTREAM_SEASONS=0 UPSTREAM_INTRO=0"
  "summary|$base UPSTREAM_SUMMARY=1" "newspaper|$base UPSTREAM_NEWS=1")
if [[ "$groups" == *" views "* ]]; then
  for v in "${views[@]}"; do shots+=("view-$v|$base UPSTREAM_VIEW=$v UPSTREAM_INSPECT=$inspect"); done
fi
if [[ "$groups" == *" tools "* ]]; then
  for t in "${tools[@]}"; do shots+=("tool-$t|$base UPSTREAM_TOOL=$t UPSTREAM_PICK=$inspect"); done
fi
if [[ "$groups" == *" windows "* ]]; then
  for w in "${windows[@]}"; do shots+=("window-$w|$base UPSTREAM_PANEL=$w"); done
fi

run_one() {
  local name="$1" envs="$2"
  local -a env_args
  read -r -a env_args <<< "$envs"
  # Never the user's display: no Wayland socket can be found (an empty runtime folder) and xvfb
  # starts at a server number of its own (the process id: background subshells can share the
  # RANDOM seed); a shot whose X server was not ready is taken again, up to three times.
  local runtime attempt
  rm -f "$out/$name.png"
  for attempt in 1 2 3; do
    runtime="$(mktemp -d)"
    timeout "${SHOT_TIMEOUT:-240}" env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY XDG_RUNTIME_DIR="$runtime" "${env_args[@]}" UPSTREAM_SCREENSHOT="$out/$name.png" \
      xvfb-run -a -n "$((200 + (BASHPID * 7 + attempt * 131) % 4000))" -s "-screen 0 1440x810x24" "$godot" --path "$here" --display-driver x11 --rendering-driver opengl3 \
      > "$out/$name.log" 2>&1
    rm -rf "$runtime"
    grep -q "X11 Display is not available" "$out/$name.log" || break
  done
  if [[ -f "$out/$name.png" ]]; then echo "ok   $name"; else echo "FAIL $name (see $out/$name.log)"; fi
}

# The game rebuilds a stale library at start and restarts itself, which loses the X server of
# the shot; build it once before (NO_BUILD=1 skips this).
if [[ "${NO_BUILD:-0}" != 1 ]]; then
  "$here/build.sh" > "$out/build.log" 2>&1 || { echo "FAIL build (see $out/build.log)"; exit 1; }
fi

only=" ${ONLY:-} "
for entry in "${shots[@]}"; do
  name="${entry%%|*}"
  envs="${entry#*|}"
  [[ "$only" != "  " && "$only" != *" $name "* ]] && continue
  while (( $(jobs -rp | wc -l) >= jobs_max )); do wait -n; done
  run_one "$name" "$envs" &
done
wait
