# Landscape and supply in the game

Code: `sim/upstream-godot/src/` `landscape.rs` (layers and day hooks), `supply_quality.rs` (quality
chain), `landscape_actions.rs` (player actions, rules in `regions/common/landscape.toml`),
`landscape_views.rs` (land-cover and glacier views, inspector rows), `landscape_export.rs` with the
binary `export_landscape` (package), `landscape_api.rs` (GDScript calls); front end
`frontend/scripts/landuse.gd`, `landscape_checks.gd`. Tests: `actions/landscape_tests.rs`.
The simulation of every layer is in `upstream-sim`; this page is about how the game uses it.

## Package

`pipeline/build_region.py ... --steps display` calls `export_landscape`, which copies what the
catchment has into `<package>/landscape/` (a component the catchment lacks is absent; nothing is
region specific, the tables of the region are passed as arguments):

| Component | Files | Used for |
|---|---|---|
| `landcover` | `shares.csv` (year, unit, class, share), `landcover.toml`, `co2.csv` | tiles per class, land-use history, CO2 |
| `waterbodies` | `waterbodies.csv` (region table with construction years) | lakes and dams |
| `glaciers` | `glacier-bands.csv`, `glaciers.json` | glacier layer, year-end hook |
| `boundaries` | `boundaries.csv` and the series | boundary inflows |
| `quality` | `landuse-units.csv`, `plants.csv`, `surplus.csv`, optional `nitrogen-units.csv` and `roads-units.csv`, `quality-common.toml`, `quality-region.toml` | quality chain |
| `irrigation` | `class_areas.csv`, `crops.toml`, `irrigation.toml` | irrigation fields |
| `wetlands` | `wetlands.csv` (present extent), `wetlands.toml` (store parameters), `potential.csv` (restoration potential) | wetland store, drain and restore order, Wetlands view (`docs/modules/wetlands.md`) |

The upper Ybbs has land cover, one lake (Lunzer See from HydroLAKES), quality loads and a few ha
of irrigated crops; it has no glaciers and no boundary inflow. The land-cover and crop rasters of
the catchment are cut out of the larger Ybbs catchment on the same grid (`[raster_window]` in
the catchment TOML, `pipeline/raster_window.py`) because HILDA+ is a 2.7 GB download.

## What happens in the season loop

- **Spin-up** (`Game::with_landscape`): land cover (shares of the first year), glaciers, boundary
  inflows and the water bodies that exist at the start are in the basin during the spin-up. The
  quality chain is attached after it, with the water system, from a pass over one forcing cycle
  (mean flows give channel depths, mean recharge the vadose travel times).
- **Every day** (`Landscape::before_day` / `after_day`, called from `Game::step_day`): at the start
  of a year the land-cover shares of the history are applied with `Basin::change_land_use` (units
  the player changed follow the year-to-year change of the history instead of its absolute shares)
  and the CO2 of the year is set (`Landscape::co2_override` takes the climate layer's series, else
  `co2.csv`); dams are placed in their construction year (`WaterbodySchedule::place_due`); the
  basin calendar follows the real day of year when glaciers or rule curves exist; irrigation fields
  set the demand of the public-agriculture claim (when the package has irrigated fields; the
  delivered share goes back to the fields); the quality loads of the day enter the reaches. The
  glacier year end runs inside `Basin::step`.
- **Every season** (`Campaign::prepare_landscape`): population and sewer connection of the year,
  fertiliser and road-salt multipliers of the laws in force, the border-flow factors of the
  neighbours (`apply_border_flow_factors`), effects of finished projects, treatment trains of
  working plants. After the season the node reports (cases, tap water, compliance) go to the
  society crate through `SummaryBuilder::add_health` (scaled to the country like the volumes) and
  messages name nitrate and microbial failures.
- The river-aware allocation needs nothing extra: it is on in every water system
  (`WaterSystem::river_aware`) and applies when the law selects seniority (test in
  `landscape_tests.rs`).
- Water balance: the season report counts the boundary inflow and the initial storage of dams
  placed during the season, so `balance_error_mm` stays at zero (tests).
- Previews run without the quality layer (it does not feed back into the water balance and would
  slow the ensembles).

## Player actions

| Action | Order | Cost and delay | Effect |
|---|---|---|---|
| Land-use change | shares of forest, wetland, farmland, town of a unit | project `land_use` (kind `monitoring`, the only kind without a capacity effect, because the society crate has no land-use kind yet); cost weight = converted area x cost factor of the target class | when the project is finished: `Basin::change_land_use` (conserves all stores); loads follow crop and grass area |
| Wetland drain or restore | wetland share of a unit (up to its restoration potential) | project `land_use`, weight = changed area x drain or restore factor | when finished: `Basin::set_wetland_share` (conserves water); message `wetland`; every season the net change against the start shifts the approval of farmers and environmental groups (`Decisions::shocks`) |
| Wastewater upgrade | level of the plants of a unit | project `wastewater_plant`, units = persons x 0.2 m3/day x upgrade factor / 10,000 | plants raised to the level; domestic loads use the removal of the level |
| Treatment plant | capacity, train | project `treatment_plant` x train cost factor | the node's drinking-water train (`SupplySystem::node_trains`) when the capacity covers the public demand |
| Fertiliser, road salt | laws of the society crate, in the section "Land, fields and roads" of the law window (with soil protection) | quote with political capital, delay, one-off cost, enforcement per year and the target approval of every group (`Campaign::policy_effects`) | `fertiliser_surplus_multiplier = 1 - 0.5 q_eff` on the nitrogen surplus of cropland and grassland, `road_salt_multiplier = 1 - 0.5 q_eff` on the salted road length (compliance-adjusted strictness `q_eff`); the inspector of the nitrate view shows the unit's nitrogen surplus and the cut in force, that of the water-quality view the salted roads, the salt of a frost day and the cut (`landscape_views::law_rows`) |
| Floodplain or polder | hectares of the unit's restorable floodplain | projects `floodplain_restoration`, `retention_polder` | store beside the reach (`docs/modules/floodplains.md`) |
| Storm water | retention, unsealing or separation for a share of the sealed area | projects `storm_retention`, `storm_unsealing`, `sewer_separation` | basin, soakaways, overflow factor (`docs/modules/stormwater.md`) |
| Soil care, soil-protection law | farmland of a unit; national law | project `soil_care`; policy `soil_protection` | compaction of the fields (`docs/modules/soil.md`) |

The trains are in `regions/common/landscape.toml`: disinfection, slow sand and UV, coagulation and
filtration, membrane, nitrate ion exchange, reverse osmosis (stages from `quality/treatment.rs`).
The old plant flag (`TreatmentLevel`) remains for the intake capacity ("treatment plant at capacity"
in the why panel); safe water is now the share of people whose tap water meets the guidelines.

## Views

Nitrate (mg NO3/L, from the laboratory channel `nitrogen` times 4.43), faecal bacteria, river
temperature and dissolved solids are measurand views (measured where a laboratory stands, estimated
elsewhere, `regions/common/views.toml`). Land cover and glaciers are built from the layers
(`landscape_views.rs`); the land-cover map places the classes inside a unit by elevation, which is an
illustration, the shares are data. The Wetlands view (`wetland_views.rs`) shows the wetland layer: mapped extent, the
player's changes, the restoration potential with a survey and the storage state with a model. The lakes view inspector shows the data of the water body.

## Limits and open points

- Land-cover levels (`landcover_kc_scale` and the interception scale) are the defaults: the
  calibrated parameters of the package were fitted without land cover. The first seasons agree with
  the plain model within a few percent (spring discharge 1951 to 1960).
- Wastewater upgrades need an existing plant in the unit; no new plants.
- The land-use project is permanent in the project list (no running cost, no decay).
- The reference mix for the land-cover parameters is the mean over all years of the history.
- Glaciers use the temperature-index path (the game has no daily radiation); glacier parameters come
  from `params.txt` keys if present, else the defaults of `docs/modules/snow-glacier.md`.
- The quality chain starts in 1950 with the plant list of the reference year scaled by population;
  sewer connection and nutrient surplus follow the national series (constant before their first year).
- Library changes: `SupplySystem::node_trains` (additive field, documented in `quality/supply.rs`).
