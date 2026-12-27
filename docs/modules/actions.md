# Player actions and water use in the season loop

Code: `sim/upstream-godot/src/water.rs` (demand, water system, supply report),
`actions.rs` (`Campaign`: validation, quotes, queue, research, laws, preview, season cycle),
`actions_api.rs` (class `UpstreamActions`), front end `frontend/scripts/{actions,build_mode,action_panels}.gd`.
Parameters: `regions/common/actions.toml` (every value `estimated`, game design). Costs, build
times, operation, decay and retirement of projects come from `regions/common/projects.toml`
through the society crate; laws, budget, approval and events from `upstream_game::resolve_turn`.
Land-use change, wastewater upgrades and the treatment train of the plant action are described in
`docs/modules/landscape.md` (the plant action now has a `train`; the quality flag is replaced by
the drinking-water chain of the quality module).

## Water use

`export_demand` copies the `demand-<year>.csv` tables of `upstream-cli demand` and the region's
`water_use.toml` into the package (`demand/`, `water_use.toml`). Between years the demand is
interpolated linearly, outside the range the nearest year holds. One demand node per unit with
six claims (household public and self-supplied, services and public industry, public agriculture,
self-supplied industry, livestock), supplied from spring, reservoir, aquifer, river. Household
demand follows the season (summer peak of the table, mirrored in winter). The water system is
attached after the spin-up (`Game::with_water`).

Capacities of the existing intakes at the start are multiples of the start demand
(`baseline_*_factor`): demand growth exhausts them and the player builds wells. The real upper
Ybbs uses a few hundred m3/day against m3/s of flow, so it has no natural shortage; the sandbox
factor `UPSTREAM_DEMAND_STRESS` (or `Campaign::set_demand_stress`) multiplies all demands.

Supply reliability: `SupplyReport` per sector and per unit from the daily allocations, with the
shortage reasons named by source ("intake capacity of the river of unit 8 used up"). Day Zero:
the largest unit is the town; its reserve is the storage of reservoirs above it plus
`usable_reserve_fraction` of its groundwater; the countdown is the society crate's
`day_zero_days` or the days until the reserve is empty at the last season's rate of decline, shown
below `show_below_days`.

## Actions

| Action | Project | Effect when finished |
|---|---|---|
| Reservoir (unit, capacity) | `reservoir`, units = capacity / 10 Mm3 | `Basin::set_waterbody`, built empty with a monthly rule curve; the unit's node draws on it; lake drawn on the map |
| Wells (unit, m3/day) | `well` | raises the aquifer source capacity of the unit |
| Pipeline (from, to, m3/day) | `pipeline`, length = centroid distance x 1.3 | supply link of the receiving node to the sending unit's river source (water is taken from that reach: balance preserved) |
| Treatment plant (unit, m3/day) | `treatment_plant` | treatment level none/basic/advanced from capacity / public demand; sets the supplied-quality flag and the safe-water share of the score only |
| Station (type, unit) | `monitoring`, units = cost factor of the type | `Knowledge::add_station`; type must be unlocked by research |
| Research node | none (own price: `cost_units` x `meur_per_cost_unit` over `build_turns`) | `Knowledge::grant_node` after `KnowledgeTree::can_start` (prerequisites, real year) |
| Laws | policies of the society crate | allocation rule, environmental flow fraction, pumping quota (permits), tariff; delay and capital from the crate |
| Floodplain, polder, storm water, soil care | `floodplain_restoration`, `retention_polder`, `storm_retention`, `storm_unsealing`, `sewer_separation`, `soil_care` (kind `landscape`) | applied every season from the working projects, scaled by condition (`actions/flood_land.rs`; `docs/modules/floodplains.md`, `stormwater.md`, `soil.md`) |

Orders are queued during the turn and go to `resolve_turn` when the season ends; a project ordered
now has its first construction season in that call. Placement limits (reservoir fill time and lake
area, wells per km2, pipeline share of the exporting river, unit exists, one station per type and
unit) are checked by `Campaign::quote`, which the build mode calls on hover (green/red unit).

## With and without the work

"Preview effect" in the build panel answers what a work changes. `Campaign::trial` (`sim/upstream-godot/src/actions/trial.rs`)
takes a copy of the campaign and of the game (`game/fork.rs`), and `Trial::play` plays the next four seasons twice on
threads, once with the work and once without it. These are whole seasons of the game: water, supply, floods, fund,
politics and, when it runs, the economic model. The front end (`work_preview.gd`) polls `trial_state` and goes on drawing.

- **The work counts as finished** on the first day (phase `Operating`). Its building cost and building time are named beside
  the table; the fund row holds its running cost only. What was built counts as public water capital, as in the campaign. A reservoir starts empty.
  A caller can ask for the work as ordered instead, with its building time (`as_ordered`). A law is in force and obeyed from the first day (`start_law_trial`). The open plan of the player is not part of either run.
- **Weather.** A course is one contiguous stretch of the weather record from the same day of the year, warmed to the climate
  of the game years. Years next to the present one are left out: the campaign itself plays the record, and the preview would
  show the weather that really comes. Three courses are played, the first alone and shown at once, the others after it; the
  table then holds means, with the range of the differences in brackets. The text says that this is not a forecast.
- **Chance.** Both runs get the same random seeds at the start of every season, not those of the campaign. Within a season the draws
  can still part once the work has changed what happens, so small differences of events are not always an effect of the work.
  Roads, railways and rivers that are closed now stay closed in both runs as long as in the campaign; which lines the borrowed weather
  closes next, and for how long, is drawn from the seeds of the preview. The cost of closed lines is part of the lost output.
- **What is shown.** First what the work is built for (`purpose`), then every other quantity that changes by more than 0.1 %. Water
  supply: delivered and missing water. Levees: damage and people. Retention: damage in the country, highest and lowest
  flow. Treatment: days with tap water within the guidelines and illness of the place. Wastewater and strips: phosphorus, nitrate. Rivers: status class. Plants:
  electricity. With the economic model also the lost output and the output of the state and of the country,
  for the years that its data cover (`economy.md`, 8a): from 2022, the output of the country from 1995. Before that one line says so. The rows of the
  state are always there, also when next to nothing changes: a single work in a small place is far below 0.1 % of a state.
- **Output of the country.** Its difference is split by cause (`economy.md`, 8c). The part that the building itself is worth as public water capital has a row of its own under it, if the tables give that capital a return (they do not since 2026-12-27).
- **Floods are rare**, and four seasons mostly hold none. For levees the panel therefore adds the flood of the design return
  period from the damage rule: damage and people without and with the work.
- **Knowledge.** Nitrate, phosphorus, water temperature, silt, river status, tap water and illness show "?" for both values while the map view of the
  quantity is locked (illness: before the health surveillance); the calculated difference stays.
- **What is left out.** The quality chain runs only for works that act on it, the natural reference of the ecology only for fish
  passes and river restoration. Neither acts on the water balance. Weather maps, facts and advisors are not made.
- **Memory.** After the first course two or more run at once. With less than 4 GB free in the machine (`Os.get_memory_info`) they run
  one after the other: the same result, later. Freed memory goes back to the system after the last course (`give_back_memory`).
- The preview ends with the next season, another place, size or tool, or a loaded game.

**A station** changes what is known, not the water, so nothing is played. `Knowledge::station_gain` runs the observation step of the game
for the season that ended, once with the network as it is and once with the planned station. The panel shows one standard deviation
today and with the station (percent of the value; degrees or metres for temperatures and the groundwater level), how many other places
get a first or a clearly better estimate (below 90 % of today's uncertainty), and why a station cannot measure there (a lake gauge
without a lake). A satellite is shown for its next pass. The measured value itself is not given away.

**The debrief** compares the order with this preview. When the order is given and the last preview was for exactly this work,
`Campaign::expect` keeps what it expected of the quantities the work is built for, season by season: least, middle and largest value over the
courses. Quantities the player cannot measure are left out. See `modes.md`, section 4.

The campaign and its save stay as they were, bit for bit (`trial_tests.rs`, `preview_checks.gd`). A copy with the days and the chance
of the campaign plays the same seasons bit for bit, with and without a climate package. Times on the Austrian package
are in `docs/validation/`, entries 2026-12-25-24 and 25; `cargo run --release -p upstream-godot --example trial_bench` measures them.

## Preview ghost

The ensemble below stands behind the button "Range of the river flow" of the comparison and serves the laws. It runs on
the main thread. Only its previews of laws are remembered for the debrief; those of works come from the comparison above.

`Campaign::preview` runs two ensembles (`observe::ensemble::run_set`, on the GPU path `ensemble::run_batched` with the
members chosen by the benchmark of `docs/modules/gpu.md`, section 4) from clones of the basin, with and without
the finished action (the one without is kept for the next previews of the same state), same seed and same resampled weather; bands (5, 25, 50, 75, 95 percent) of the
outlet discharge, the undelivered demand and the affected store for the next four seasons, narrowed
by `KnowledgeTree::band_width` of the owned nodes. It shows the effect after completion, not the build
delay. A wetland order is applied to the cloned basin and adds the highest and lowest daily flow of the unit's
reach (with and without), because a wetland acts on floods and low flows more than on season means. `preview_policy` does the same for a law (legal delay not applied).

## Hooks

- Society crate: all money flows through `Decisions` and `TurnResult`. The catchment stands for the
  country: the season summary volumes are multiplied by `country population / catchment population`
  (`Campaign::scale`), so shortage shares are unchanged and revenue and debt keep country scale.
- Zoning laws (`actions/zoning.rs`, `docs/modules/zoning.md`): `prepare` steps the building ban on the growth of the
  record people (`ZoningState::step_ban`) before the demand rows are taken; `demand_now` moves the people that a unit
  without room sends to its neighbours (`ZoningState::adjust_rows`); `flood_zone_share` and `flood_sites` take the
  people and assets kept out of the zones (`Campaign::zone_people_factor`, `zone_factor`); `advance` keeps a running
  mean of the public abstraction from the wells and springs of every unit (`step_intakes`), and `prepare_landscape`
  hands the protection-zone factors to the quality chain (`SupplyQuality::set_protection_multipliers`). Without a
  zoning law every factor is 1 and the vectors stay empty. `prepare` also steps the land take once a year
  (`step_land_take`): after the record the new households take new building land, allocated by the fitted rule,
  moved by the settlement boundaries and capped by the land-take cap; the result goes to the land cover as built-up
  offsets (`Landscape::set_built_offsets`). `quote`, `plan` and the projects view price floodplain orders with
  `retention_priced` while the retention areas are kept free.
- Knowledge views: owned nodes and stations are `Game::knowledge` (`knowledge_state.rs`); the
  campaign only calls `grant_node`, `add_station` and reads `tree` and `network`.

## Gaps of the society crate

Works on transport lines (galleries, dams along a line, second routes) are not offered: tested and not built, `docs/research/transport.md`, section 22.

Per-project costs for station types (cost factor on `monitoring` units), research as a money item
with a tree (the crate only has `research_meur`), fixed environmental flow in m3/day (only the
Tennant fraction), a permit baseline, projects with a unit site, a `Node` role field, and a seasonal
household factor. See the report of the branch.
