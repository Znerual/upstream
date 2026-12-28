#!/usr/bin/env bash
# Screenshots of the main screens and states for the visual design review (docs/ui-design.md).
# Usage: frontend/tools/design_shots.sh OUT_DIR [NAME ...]
#   OUT_DIR  folder for the PNG files (created); NAME limits the run to these shots; SHOT_TIMEOUT seconds per shot (180).
#   UPSTREAM_LANG=de takes them in German (docs/modules/language.md).
# Runs the game under xvfb with the opengl3 driver, at most JOBS (default 3) at a time; never
# opens a window on the user's display. Packages: data/export/ybbs-opponitz (default) and
# data/export/austria-1216 for the country map.
set -uo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
root="$(dirname "$here")"
godot="${GODOT:-$root/.tools/godot-4.7.2/Godot_v4.7.2-stable_linux.x86_64}"
out="${1:?usage: design_shots.sh OUT_DIR [NAME ...]}"
shift
mkdir -p "$out"
out="$(cd "$out" && pwd)"
jobs_max="${JOBS:-3}"
wanted=" $* "

# name | environment (space separated KEY=VALUE)
shots=(
  "01-start|UPSTREAM_SEASONS=0 UPSTREAM_INTRO=0"
  "02-intro|UPSTREAM_SEASONS=0 UPSTREAM_INTRO=1"
  "03-summary|UPSTREAM_SEASONS=4 UPSTREAM_SUMMARY=1 UPSTREAM_DEV_PRESET=gauges"
  "04-view-rivers|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=rivers UPSTREAM_DEV_PRESET=all"
  "05-view-water-use|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=water_use UPSTREAM_DEV_PRESET=all"
  "06-view-quality|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=quality UPSTREAM_DEV_PRESET=all"
  "07-view-nitrate|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=nitrate UPSTREAM_DEV_PRESET=quality"
  "08-view-health|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=health UPSTREAM_DEV_PRESET=health"
  "09-view-floodplains|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=floodplains UPSTREAM_DEV_PRESET=all"
  "10-view-landcover|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=landcover"
  "11-view-groundwater-inspector|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=groundwater UPSTREAM_DEV_PRESET=wells UPSTREAM_INSPECT=3"
  "12-inspector-town|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=water_use UPSTREAM_INSPECT_SITE=town:0"
  "13-build-preview|UPSTREAM_SEASONS=4 UPSTREAM_TOOL=wells UPSTREAM_PICK=5 UPSTREAM_PREVIEW=1"
  "14-law|UPSTREAM_SEASONS=4 UPSTREAM_PANEL=law"
  "15-budget|UPSTREAM_SEASONS=4 UPSTREAM_PANEL=budget"
  "16-research|UPSTREAM_SEASONS=4 UPSTREAM_PANEL=research"
  "17-supply|UPSTREAM_SEASONS=4 UPSTREAM_PANEL=supply"
  "18-health-window|UPSTREAM_SEASONS=4 UPSTREAM_PANEL=health"
  "19-climate|UPSTREAM_SEASONS=4 UPSTREAM_PANEL=climate"
  "20-news-page|UPSTREAM_SEASONS=2 UPSTREAM_NEWS=1"
  "21-news-folded|UPSTREAM_SEASONS=2 UPSTREAM_NEWS=paper"
  "22-country|UPSTREAM_SEASONS=1 UPSTREAM_DATA=$root/data/export/austria-1216"
  "24-lead-shortage|UPSTREAM_SEASONS=2 UPSTREAM_SUMMARY=1"
  "25-focus-nitrate|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=nitrate UPSTREAM_DEV_PRESET=quality UPSTREAM_INSPECT=10"
  "26-figure-history|UPSTREAM_SEASONS=8 UPSTREAM_FIGURE=safe"
  "27-chart-enlarged|UPSTREAM_SEASONS=8 UPSTREAM_PANEL=climate UPSTREAM_CHART_ENLARGE=Emissions"
  "28-chart-zoomed|UPSTREAM_SEASONS=12 UPSTREAM_CHART_ENLARGE=discharge UPSTREAM_CHART_ZOOM=0.4 UPSTREAM_DEV_PRESET=gauges"
  "23-loading|UPSTREAM_SEASONS=0 UPSTREAM_LOADING_SHOTS=$out/loading"
  # Hydropower and energy (docs/modules/hydropower.md): the country map has the plants.
  "29-view-hydropower|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=hydropower UPSTREAM_DATA=$root/data/export/austria-1216"
  "30-hydropower-inspector|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=hydropower UPSTREAM_INSPECT=372 UPSTREAM_DATA=$root/data/export/austria-1216"
  "31-energy-window|UPSTREAM_SEASONS=12 UPSTREAM_PLAN_LAW=carbon_price=100,residual_flow=1,renewables=0.5 UPSTREAM_PANEL=energy"
  "32-law-energy|UPSTREAM_SEASONS=4 UPSTREAM_PANEL=law_energy"
  "33-summary-energy|UPSTREAM_SEASONS=12 UPSTREAM_PLAN_LAW=carbon_price=100,residual_flow=1 UPSTREAM_SUMMARY=1"
  "34-build-hydropower|UPSTREAM_SEASONS=4 UPSTREAM_TOOL=hydropower UPSTREAM_PICK=0"
  # River ecology (docs/modules/ecology.md): status classes, the limiting element, fish passes.
  "35-view-ecology|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=ecology UPSTREAM_DATA=$root/data/export/austria-full"
  "36-ecology-inspector|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=ecology UPSTREAM_INSPECT=372 UPSTREAM_DATA=$root/data/export/austria-full"
  "37-view-ecology-ybbs|UPSTREAM_SEASONS=4 UPSTREAM_VIEW=ecology UPSTREAM_INSPECT=6"
  "70-build-restoration|UPSTREAM_SEASONS=4 UPSTREAM_TOOL=river_restoration UPSTREAM_VIEW=ecology UPSTREAM_PICK=3"
  "38-build-fish-pass|UPSTREAM_SEASONS=4 UPSTREAM_TOOL=fish_pass UPSTREAM_PICK=6 UPSTREAM_PREVIEW=1"
  "39-energy-rivers|UPSTREAM_SEASONS=12 UPSTREAM_PLAN_LAW=residual_flow=1 UPSTREAM_PANEL=energy UPSTREAM_CHART_ENLARGE=length"
  # Food and virtual water (docs/modules/food-trade.md): the Food window on the country, the food laws.
  "40-food-window|UPSTREAM_SEASONS=16 UPSTREAM_PANEL=food UPSTREAM_DATA=$root/data/export/austria-full"
  "41-law-food|UPSTREAM_SEASONS=4 UPSTREAM_PANEL=law_food"
  # Hazards (docs/modules/hazards.md): the protection tool with the hazard record of a mountain unit.
  "42-build-protection|UPSTREAM_SEASONS=24 UPSTREAM_TOOL=hazard_protection UPSTREAM_PICK=1"
  # Levers (docs/modules/society.md): diplomacy on the country and on one catchment, enforcement of a law
  # in force, giving up a work, the summit of 1995 with its pledge.
  "48-diplomacy|UPSTREAM_SEASONS=2 UPSTREAM_PANEL=diplomacy UPSTREAM_NEIGHBOUR=germany UPSTREAM_DATA=$root/data/export/austria"
  "49-diplomacy-catchment|UPSTREAM_SEASONS=4 UPSTREAM_PANEL=diplomacy"
  "50-law-enforcement|UPSTREAM_SEASONS=5 UPSTREAM_PLAN_LAW=env_flow=0.3 UPSTREAM_LAW_ENFORCEMENT=env_flow UPSTREAM_PANEL=law"
  "51-removal|UPSTREAM_SEASONS=10 UPSTREAM_PLAN_FLOODPLAIN=8=40 UPSTREAM_PANEL=removal"
  "52-pledge|UPSTREAM_SEASONS=180 UPSTREAM_PANEL=climate_end"
  # Camps, governments and coalitions (docs/modules/society.md): the programme with the means of the opposition, the
  # choice of a partner, the promises, the law window and the New game switch.
  "60-politics-opposition|UPSTREAM_SEASONS=6 UPSTREAM_DEV_OPPOSITION=1 UPSTREAM_PANEL=politics"
  "61-politics-offers|UPSTREAM_SEASONS=0 UPSTREAM_DEV_OFFERS=1 UPSTREAM_PANEL=politics"
  "62-politics-start|UPSTREAM_SEASONS=1 UPSTREAM_PANEL=politics"
  "67-politics-promises|UPSTREAM_SEASONS=2 UPSTREAM_DEV_OFFERS=1 UPSTREAM_ACCEPT_OFFER=1 UPSTREAM_PANEL=politics"
  "68-politics-fallen|UPSTREAM_SEASONS=112 UPSTREAM_PLAN_LAW=tariff=1.5 UPSTREAM_PANEL=politics"
  "63-law-camps|UPSTREAM_SEASONS=1 UPSTREAM_DEV_OFFERS=1 UPSTREAM_ACCEPT_OFFER=1 UPSTREAM_PANEL=law UPSTREAM_LAW_SLIDER=tariff=1.5"
  "64-summary-offers|UPSTREAM_SEASONS=16 UPSTREAM_SUMMARY=1"
  "69-politics-lost|UPSTREAM_SEASONS=96 UPSTREAM_PANEL=politics"
  # Elections of real parties (docs/modules/politics-voters.md, section 17): need UPSTREAM_REGIONS with coupling.elections = true.
  "71-party-choice|UPSTREAM_MODE=ask UPSTREAM_DATA=$root/data/export/austria"
  "72-party-found|UPSTREAM_MODE=ask UPSTREAM_PARTY=split:chr=Klares_Wasser UPSTREAM_DATA=$root/data/export/austria"
  "73-election-result|UPSTREAM_MODE=campaign:2100 UPSTREAM_SEASONS=18 UPSTREAM_PANEL=politics UPSTREAM_DATA=$root/data/export/austria"
  "74-founded-start|UPSTREAM_MODE=campaign:2100 UPSTREAM_PARTY=split:chr=Klares_Wasser UPSTREAM_SEASONS=1 UPSTREAM_PANEL=politics UPSTREAM_DATA=$root/data/export/austria"
  "75-elections-1953|UPSTREAM_MODE=campaign:2100 UPSTREAM_SEASONS=16 UPSTREAM_PANEL=politics UPSTREAM_SCROLL=330"
  "77-seats-1953|UPSTREAM_MODE=campaign:2100 UPSTREAM_SEASONS=16 UPSTREAM_PANEL=politics"
  "76-state-elections|UPSTREAM_MODE=campaign:2100 UPSTREAM_SEASONS=16 UPSTREAM_PANEL=politics UPSTREAM_SCROLL=1000"
  # Play in opposition (section 20): the view, a proposal, the campaign before an election, a change of office.
  "78-opposition|UPSTREAM_MODE=campaign:2100 UPSTREAM_PARTY=nat UPSTREAM_SEASONS=11 UPSTREAM_PANEL=politics"
  "79-opposition-law|UPSTREAM_MODE=campaign:2100 UPSTREAM_PARTY=nat UPSTREAM_SEASONS=11 UPSTREAM_PANEL=law UPSTREAM_LAW_SLIDER=env_flow=0.3 UPSTREAM_SCROLL=545"
  "80-opposition-programme|UPSTREAM_MODE=campaign:2100 UPSTREAM_PARTY=nat UPSTREAM_SEASONS=11 UPSTREAM_PANEL=politics UPSTREAM_SCROLL=420"
  "81-change-of-office|UPSTREAM_MODE=campaign:2100 UPSTREAM_SEASONS=95 UPSTREAM_NEWS=1"
  "82-office-debrief|UPSTREAM_MODE=campaign:2100 UPSTREAM_SEASONS=110 UPSTREAM_PANEL=run"
  # Industry and power stations with their own water (docs/modules/water-use.md, Works).
  "120-works-view|UPSTREAM_MODE=campaign:2100 UPSTREAM_SEASONS=3 UPSTREAM_VIEW=water_use UPSTREAM_DEV_PRESET=all UPSTREAM_INSPECT=418 UPSTREAM_DATA=$root/data/export/austria"
  "121-works-supply|UPSTREAM_MODE=campaign:2100 UPSTREAM_SEASONS=3 UPSTREAM_PANEL=supply UPSTREAM_DATA=$root/data/export/austria"
  # A save from 2028 on (UPSTREAM_LATE_SAVE), when the economic model acts: the sentence on the link to output.
  "122-works-supply-link|UPSTREAM_LOAD=${UPSTREAM_LATE_SAVE:-latest} UPSTREAM_PANEL=supply UPSTREAM_DATA=$root/data/export/austria"
  # Electricity by federal state and over the borders (docs/modules/power.md, section 7): the window, the map.
  "125-energy-states|UPSTREAM_MODE=scenario:dry-years UPSTREAM_SEASONS=5 UPSTREAM_PANEL=energy UPSTREAM_SCROLL=600 UPSTREAM_DATA=$root/data/export/austria"
  "126-energy-map|UPSTREAM_MODE=scenario:dry-years UPSTREAM_SEASONS=5 UPSTREAM_PANEL=energy_map UPSTREAM_DATA=$root/data/export/austria"
  "65-new-game|UPSTREAM_MODE=ask"
  "66-debrief-governments|UPSTREAM_SEASONS=100 UPSTREAM_PANEL=run"
  # Saved campaigns (docs/modules/save.md): run 43 before the others, its automatic saves fill the lists.
  "43-save-window|UPSTREAM_SEASONS=9 UPSTREAM_PANEL=save UPSTREAM_AUTOSAVE=1 UPSTREAM_SAVES=$out/saves"
  "44-load-window|UPSTREAM_SEASONS=2 UPSTREAM_PANEL=load UPSTREAM_SAVES=$out/saves"
  "47-quick-load-question|UPSTREAM_SEASONS=2 UPSTREAM_PANEL=quick_load UPSTREAM_SAVES=$out/saves"
  "45-start-screen|UPSTREAM_START=1 UPSTREAM_SAVES=$out/saves"
  "46-start-screen-saves|UPSTREAM_START=1 UPSTREAM_PANEL=load UPSTREAM_SAVES=$out/saves"
)

run_one() {
  local name="$1" envs="$2"
  local -a env_args
  read -r -a env_args <<< "$envs"
  # Never the user's display: no Wayland socket can be found (an empty runtime folder) and xvfb
  # starts at a random server number, so parallel shots do not race for one.
  local runtime
  # UPSTREAM_LANG=de: the same shots in German, with the texts that have no entry in NAME.misses.
  local -a misses=()
  [[ -n "${UPSTREAM_LANG:-}" ]] && misses=(UPSTREAM_LANG_MISSES="$out/$name.misses")
  runtime="$(mktemp -d)"
  timeout "${SHOT_TIMEOUT:-180}" env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET -u DISPLAY XDG_RUNTIME_DIR="$runtime" "${env_args[@]}" UPSTREAM_SCREENSHOT="$out/$name.png" "${misses[@]}" \
    xvfb-run -a -n "$((200 + RANDOM % 4000))" -s "-screen 0 1440x810x24" "$godot" --path "$here" --display-driver x11 --rendering-driver opengl3 \
    > "$out/$name.log" 2>&1
  rm -rf "$runtime"
  if [[ -f "$out/$name.png" ]]; then echo "ok   $name"; else echo "FAIL $name (see $out/$name.log)"; fi
}

for entry in "${shots[@]}"; do
  name="${entry%%|*}"
  envs="${entry#*|}"
  if [[ "$wanted" != "  " && "$wanted" != *" $name "* ]]; then
    continue
  fi
  [[ "$name" == "23-loading" ]] && mkdir -p "$out/loading"
  while (( $(jobs -rp | wc -l) >= jobs_max )); do wait -n; done
  run_one "$name" "$envs" &
done
wait
