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

## Preview ghost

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

Per-project costs for station types (cost factor on `monitoring` units), research as a money item
with a tree (the crate only has `research_meur`), fixed environmental flow in m3/day (only the
Tennant fraction), a permit baseline, projects with a unit site, a `Node` role field, and a seasonal
household factor. See the report of the branch.
