# Observation model and forecast ensembles (roadmap module 8)

Code: `sim/upstream-sim/src/observe/` (`stations`, `truth`, `observation`, `knowledge`,
`ensemble`, `briefing`). Data: `regions/common/stations.toml` (station types, error models,
sources) and `regions/common/knowledge_tree.toml` (33 nodes). Both are region independent and
embedded with `include_str!` (`StationTypes::default_table()`, `KnowledgeTree::default_tree()`);
a region can supply its own tables through `from_toml`. The module adds the `toml` crate to
`upstream-sim` (parse only). Design context: `docs/design.md` sections 3.2, 3.4 and 4,
`docs/research/knowledge-tree.md`.

The player never sees the true state. Everything the front end shows comes out of this module:
measured values with errors, gaps, flagged estimates, a qualitative statement at tier 0, and
the preview bands.

## Pipeline

```
Basin::step x season_days --> SeasonRecorder --> SeasonTruth ---> Network::observe --> Observation
                                                       |                                    |
Basin clone + history --> ensemble::run ----> Ensemble (raw bands) --> briefing::build --> Briefing
                                                                          (KnowledgeTree, owned nodes)
```

### 1. Season truth (`truth.rs`)

`SeasonRecorder::new(units)`, then `record(&forcing, &BasinDay)` for every day, then
`finish(&basin)`. The season truth holds: precipitation sum and mean temperature per unit,
mean discharge per reach, end-of-season waterbody storage, aquifer heads, mean spring
discharge, soil saturation (soil over `field_capacity`), snow, the mean frozen fraction of the ground (`frozen_fraction`, from the frozen-ground routine or its diagnostic index, see `soil-frost.md`), river concentrations, basin
storage (the quantity a GRACE-class product sees), shortage and demand (from
`BasinDay::allocation`), and the geometry (local and upstream area, downstream reach). Unit
`i`, reach `i` and aquifer cell `i` coincide.

### 2. Stations and errors (`stations.rs`, `stations.toml`)

A `StationType` has channels (measurand plus `ErrorModel`), a sampling interval, `wide_area`
(radar and satellites serve every location), `min_area_km2` (GRACE-class: basin area; SWOT-class:
upstream area of the reach), failure probability per season and error growth per season
without maintenance. The error of a seasonal true value `v`:

```
measured = v (1 + bias_rel) + bias_abs + decay (v z1 s_rel + z2 s_abs) + e_rand + e_ext
e_rand ~ N(0, decay sqrt((rel v)^2 + abs^2) / sqrt(n))        n = season length / interval
e_ext  ~ N(0, growth x relative excess outside [lo, hi] x reference x v x decay)
z1, z2 ~ N(0,1) fixed per station and channel (persistent: rating curve, datum)
decay  = 1 + decay_sigma_growth x seasons since maintenance
```

Values are clamped at zero except temperatures and heads. Stations are added with
`Network::add(type, Location::Unit(i) | Location::Basin, reference)`; wide-area types stand at
`Basin`. `reference` (for example the mean discharge) scales the calibrated range of a rating
curve. `set_type` upgrades a station (rating campaign: `stream_gauge_uncalibrated` to
`stream_gauge`), `maintain` repairs and resets decay. Sampling intervals longer than a
season give data only in some seasons (`NoOverpass`).

### 3. Observation (`observation.rs`)

`network.observe(&truth, &ObserveConfig::new(seed, season))` returns an `Observation`:
`readings` with `kind` `Measured`, `Estimated` or `Missing(reason)` (`SensorFailure`,
`NoOverpass`, `BelowResolution`, `NotPresent`), the value, and `sigma`, the 1-sigma
uncertainty the briefing may print (not the hidden fixed bias). `observe` also ages the network by
one season. Call it once per season with increasing `season`. Random draws are keyed by
seed, season, station, channel and place: same seed, same output, independent of station order.

Places without a measurement get `Estimated` readings for every measurand that has at least one
measured reading (not waterbody storage and basin storage): inverse-square hop-distance weights over
the river graph; discharge is scaled by upstream area (specific discharge); sigma combines the spread
of the neighbours, their sigma and a method error (25 percent, 1.5 C for temperature, 5 m for heads;
`ObserveConfig`). With no station at all only `Observation::qualitative` is set
(`ProbablyEnough`, `PossiblyTight`, `ProbablyShort`): shortages and dry seasons are noticed, the
expert is one class off with probability 0.2.

### 4. Knowledge tree (`knowledge.rs`, `knowledge_tree.toml`)

`KnowledgeTree::default_tree()`. A set of owned node ids is a `BTreeSet<String>`.

- `can_start(id, year, &owned)` returns `Err(Blocked::TooEarly | MissingPrerequisite |
  MissingAnyOf | AlreadyOwned | UnknownNode)`; `available(year, &owned)` lists startable nodes.
- `unlocks(&owned)` (strings `station:<type>` and `feature:<tag>`), `station_types(&owned)`,
  `shows_numbers(&owned)` (any node above tier 0).
- `band_width(quantity, &owned, basin_area_km2)`: product of the multipliers of the owned nodes
  for that quantity, floor 0.15. Effects with `min_area_km2` (GRACE: 150000 km2) apply only to
  large basins.
- Cost (`cost_units`) and `build_turns` are data; the game keeps the research queue.

### 5. Preview ensemble (`ensemble.rs`)

```rust
let cfg = EnsembleConfig::new(50, 1 /*seasons*/, 91 /*days*/, seed);
let ens = ensemble::run(&basin, &history, &[Target::Discharge(outlet), Target::BasinStorage], &cfg)?;
ens.bands[target][season]  // Band { p05, p25, p50, p75, p95 }
```

`history[year][day][unit]` is the daily forcing of past years (the same table the basin was
calibrated with). Each member clones the basin, perturbs `field_capacity`, `beta`, `k1`, `k2`,
`degree_day_factor` (log-normal, `param_rel_sigma`), the stores and the aquifer head
(`state_rel_sigma`, `head_sigma_m`) and runs each season with the forcing of a randomly drawn
historical year, optionally with a log-normal precipitation factor and a temperature offset
(`WeatherSpread`). Members run on threads; the result does not depend on the thread count.
Targets: outlet discharge, waterbody storage, aquifer head, shortage, basin storage.

The band is the model spread. `Band::scaled(multiplier)` narrows it around the median with the
knowledge level; the median stays. The multiplier is applied to the raw spread, so at the
floor (0.15) the shown band is 15 percent of the model spread. That is a game rule from the
research file, not a claim about physical predictability.

Measured speed (release, 16 cores, synthetic 23-unit tree): 50 members x 1 season take 8 ms
(land only) or 15 ms (aquifer and karst) on one thread, 2.3 ms and 4.4 ms with all threads; the
debug build takes 35 and 120 ms on one thread. Test:
`cargo test --release -p upstream-sim ensemble_speed -- --ignored --nocapture`.

`ensemble::run_set` runs several ensembles with the same members (a preview with and without an action) over one queue
of members. The weather comes from a `Weather`: a stored history, or a source that forms a day when a member first
reads it (`sim/upstream-godot/src/preview_weather.rs`).

`ensemble::run_batched` runs the same ensemble with the land phase of all members as one batch on a land engine (the
GPU, `docs/modules/gpu.md`): the members draw the same perturbations and weather, their season values agree with
`run` within the engine's f32 precision.

## Interface for the game adapter (`sim/upstream-godot`)

State the adapter keeps: `Network`, the set of owned node ids, the season counter, the history
table, the seed of the run. Per season turn, after the season has been simulated:

1. During the simulation feed a `SeasonRecorder` with the forcing and `BasinDay` of every day;
   at the end of the season `truth = rec.finish(&basin)`.
2. `obs = network.observe(&truth, &ObserveConfig::new(run_seed, season))`.
3. If `briefing::preview_enabled(&tree, &owned)`: clone the basin as it stands after the season
   (or a basin with the player's estimate of the state), choose targets (outlet reach, the
   reservoirs, the monitored aquifer cells, `Shortage`) and call `ensemble::run` with a seed
   derived from the run seed and the season.
4. `briefing = briefing::build(obs, ensemble.as_ref(), &tree, &owned, year, basin.total_area_km2())`.

The briefing holds the season and year, the observation (measured values with sigma, gaps
with reason, estimates flagged), the qualitative statement (only without stations), the
preview lines (target, quantity, `width_multiplier`, `raw` and `shown` bands per season ahead)
and the station types the player can build (`buildable_stations`).

The ensemble also serves the preview ghost of a proposal: run it once from the current basin
and once from a clone with the proposed building, with the same seed so that both share
their weather draws, and show the shifted bands.

Further hooks: `tree.can_start(...)` and `available(...)` for the research menu,
`network.maintain`, `set_type` and `add` for monitoring buildings, `Station::failed` for
broken-sensor icons.

## Sources and status of the error values

Status as in `docs/verification.md`. Details per station type are in `stations.toml`.

| Item | Value | Status | Source |
|---|---|---|---|
| Rating curve, median flow, simple site | full width of the 95 percent interval 3 to 17 percent (1 sigma 0.8 to 4.3 percent; 0.03 used) | partial: abstract and USGS summary read | Kiang et al. 2018, Water Resources Research 54, 7149, doi 10.1029/2018WR022708 |
| Rating curve, extrapolated high flow, low flow | full width 41 to 200 percent (Mahurangi) and 28 to 101 percent (Taf); growth 0.25 per unit of excess | partial (USGS summary of the paper) | same |
| Calibrated range 0.3 to 2 times mean flow, uncalibrated gauge 20 percent | | estimated | research node 5 ("40 percent and more") |
| Rain gauge undercatch | bias -6 percent; 3.4 to 11.2 percent for an aerodynamic gauge, a few percent to 15 percent in WMO work | partial | Pollock et al. 2018, Water Resources Research (search summary); Sevruk 1985 and Goodison et al. 1998 as cited in `land.rs` |
| Point-to-unit representativeness of rain 10 percent | | estimated | |
| Groundwater well, tape reading | 0.02 m random; electric tapes about 0.05 ft per 100 ft uncalibrated | partial | USGS OFR 2014-1236, OFR 2015-1137 (abstracts) |
| Well datum and representativeness 0.5 m | | estimated | |
| GRACE-class area limit | 150000 km2 (NASA) to 200000 km2 (Long et al. 2015) | partial | research file section 1; Landerer and Swenson 2012 (WRR 48, W04531) gives measurement error up to about 36 mm water equivalent; 20 mm used (estimated) |
| SWOT-class discharge | 15 percent random and 25 percent systematic, below 30 percent for most reaches; rivers wider than 100 m | partial | Durand et al. 2022 (WRR, search summary); CNES; the proxy 10000 km2 upstream area is estimated |
| Soil-moisture satellite | 0.04 m3/m3 unbiased RMSE (0.035 to 0.038 measured), expressed as 0.09 of relative saturation with an assumed porosity of 0.45 | partial | Colliander et al. 2022, IEEE JSTARS; Reichle et al. (search summaries) |
| Radar, satellite precipitation | bias -15 and -10 percent, 10 to 30 percent random, 15 to 20 percent systematic | estimated (radar-only underestimation is qualitative in the sources found) | |
| Lake gauge, spring gauge, water-quality lab, temperature | | estimated | |
| Failure probabilities, decay growth | | estimated (the research file gives only the qualitative decay of networks, WMO 2005 gauge losses) | |
| Knowledge-tree years and band multipliers | | verified for GRACE, SWOT, TRMM, Cane-Zebiak, GraphCast; the rest partial or estimated, listed per node in `knowledge_tree.toml` | research file section 5 |

Not found: a primary figure for groundwater-storage uncertainty without wells; the full-text
tables of Kiang et al. 2018; radar QPE bias in a reviewed source. These stay flagged.

## Limits and notes for later

- Seasonal values only: the observation works on season means and sums, not on daily series.
  Averaging over the sampling interval is modelled through `n`.
- The soil-moisture satellite sees the whole soil store, not the top few cm.
- GRACE-class values are total storage; the game should show the change against the first season.
- The ensemble starts from the basin it is given. Starting from the true state understates the
  spread a player faces; `state_rel_sigma` and `head_sigma_m` add it back.
- Parameter perturbation touches `basin.params.land` only; reservoir rules, karst parameters,
  aquifer conductivity and demand are not perturbed.
- Knowledge multipliers are applied to the model spread; weather nodes (22 to 27) change the
  multiplier for rain, not the physical forecast of weather. A real NWP or seasonal forecast
  component that conditions the weather draw is future work.
