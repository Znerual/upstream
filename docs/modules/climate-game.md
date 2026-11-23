# Time and climate in the game

Code: `sim/upstream-godot/src/time.rs` (record and simulated weather), `climate_game.rs` (world emissions,
climate engine, summits, warming), `climate_export.rs` and `bin/export_climate.rs` (package files, heavy-day shares,
land parameters),
`climate_api.rs` (class `UpstreamClimate`); front end `frontend/scripts/climate_panel.gd`. Hooks in shared files:
`game.rs` (field `climate`, `current_date`, `has_full_season`, the start of `advance_season`), `actions.rs`
(five delimited blocks, see "Hooks"), `package.rs` (`forcing_from`, `append_days`), `lib.rs` (modules and `attach`).
Package files (`<package>/climate/`): `config.toml`, `scenario_<id>.csv` (one per `[scenario] available`), `gmt_observed.csv`, `co2_observed.csv`, `player_emissions.csv`,
`patterns.csv`, `heavy_share.csv`, `land_params.csv`, `weather_params.txt`.
Data: `regions/common/climate_game.toml` (with `[scenario]`), the tables of the pipeline step `emissions` (`data/processed/emissions/world_<scenario>.csv`, `country_<ISO3>.csv`; not in git),
the policy `energy_transition` in `regions/common/policies.toml`. Libraries used unchanged: `world_emissions.rs`,
`fair.rs`, `climate_delta.rs`, `pgw.rs`, `weather/` (docs `climate-layer.md`, `weather-generator.md`).

## 1. The campaign beyond the record

The forcing package ends on 2023-12-31. The campaign goes on season by season to autumn 2100 with the weather
generator (`Generator::generate_season`):

- At the first season that reaches past the record the generator state is built from the last 400 observed days
  (`from_history`, shrink 0.7). Winter 2024 starts on 1 December 2023, so it is split: December observed, January and
  February generated.
- A season depends on `(game seed, season, state)`: same seed and same decisions give the same weather
  (`Knowledge::seed`, environment `UPSTREAM_SEED`). The generated days are appended to the `Package`
  (`Package::append_days`), so the season loop, the observation model and the views read them like observed days; they have no
  observed discharge (`NaN`).
- `Game::current_date` and `has_full_season` know the next season before its days exist; the days are generated when the
  season is played, after the player's decisions (a shown season is never recomputed).
- Trained parameters: pipeline step `weather` (`upstream-cli weather fit`, 7 s for 23 units, 3.6 MB text) writes
  `data/processed/<catchment>/weather/params.txt`; `export_climate` copies it to `<package>/climate/weather_params.txt`.
  Without it the campaign ends with the record as before.
- `time::era(date, record_end)` is `Record` or `Simulated`; the HUD badge and `UpstreamClimate.era()` use it.
- Preview ensembles (`Campaign::preview_history` -> `ClimateGame::preview_history`): previews whose seasons stay in the
  record resample the record years **warmed to the current game year** (`dT = T_game(year) - T_hist(record year)`, the
  `warmed_day` rule); previews that reach past the record use 16 synthetic years of the generator, generated from the
  weather state at the cursor with their own random streams (not the stream of the real season, so a preview never
  contains the coming weather), warmed like the real continuation. Library change requested below: the ensemble should
  take a per-member generator instead of a fixed set of years.

## 2. Climate change in the game

### World emissions

`EmissionsLedger` with one source per emitter: the player's country (share from `region.toml [emissions] player_share`,
0.12 %), three AI groups (neighbouring countries 3 %, major economies 50 %, rest of the world 46 %). World emissions of a gas in
year `y` are `B(y) (1 + sum share_s weight_s (index_s(y) - 1))`.

- **Baseline** `B`: one table per scenario, `world_<id>.csv` (`year,co2_gtco2,ch4_mt,n2o_mt,other_erf_wm2`, 1750 to 2100), built
  by the pipeline step `emissions` (`pipeline/emissions_download.py` downloads RCMIP v5.1.0 and PRIMAP-hist v2.6.1 with checksums,
  `upstream-cli climate emissions` = `upstream-sim/src/emissions_data.rs` splices; licences in `docs/verification.md` 7.2).
  Splice: RCMIP `historical` to 2014; 2015 to 2023 the PRIMAP-hist world totals (fossil CO2, CH4, N2O; `HISTCR`, category `M.0.EL`)
  scaled to the RCMIP level of 2012 to 2014 (factors 1.02 CO2, 1.35 CH4, 1.12 N2O, the inventories differ in scope), land use and the non-gas
  forcing from the reference scenario SSP2-4.5 so that the history to 2023 is identical in all baselines; after 2023 the SSP marker
  plus the offset at 2023 fading to zero over 20 years. The other forcing is RCMIP's anthropogenic forcing minus the CO2, CH4 and
  N2O forcing, plus solar and volcanic forcing relative to 1750 to 1850; RCMIP's volcanic series has a background of about
  0.18 W m-2 up to 2014 that the scenarios drop, which taken as a forcing would cool FaIR by 0.2 to 0.3 W m-2, so the background is
  removed and no volcanic forcing is assumed after 2014.
  **Selectable** with `[scenario] baseline` in `climate_game.toml` (`ssp126`, `ssp245` default, `ssp370`; override
  `UPSTREAM_BASELINE`); `export_climate` puts every id of `available` into the package as `scenario_<id>.csv`.
  The tables are derived data and stay out of git; the RCMIP licence reading is open (see the verification table).
  **FaIR against the record** (`upstream-cli climate check`, central parameters, ssp245 table; the history is the same in all
  three): 1850 to 2023 bias -0.13 K and RMSE 0.21 K against HadCRUT5 (decades: 1850 to 1920 within 0.07 K, 1930 to 1990 cold by
  0.2 to 0.35 K, 2010 to 2023 -0.17 K), 2023 1.20 K (observed single year 1.48 K, El Nino), 422 ppm CO2 (observed 419), 1882 ppb CH4
  (observed about 1920), 337 ppb N2O; 2011 to 2020 mean 0.94 K against 1.12 K (HadCRUT5) and the AR6 assessed 1.09 K (very likely
  0.95 to 1.20). Warming in 2081 to 2100 (2100 alone): SSP1-2.6 1.76 K (1.73), SSP2-4.5 2.56 K (2.65), SSP3-7.0 3.46 K (3.85) against the
  AR6 assessed 1.8, 2.7 and 3.6 K (very likely 1.3 to 2.4, 2.1 to 3.5, 2.8 to 4.6): all inside, 0.05 to 0.15 K low. Investigation
  of the cold bias: FaIR's own gas forcing in 2014 matches RCMIP's (CO2 2.00 against 2.04, CH4 0.52 against 0.53, N2O 0.21 against
  0.17 W m-2) and the concentrations are within 3 ppm, 40 ppb and 0.3 ppb of the observed ones, so the emissions are not the cause;
  the cold years are the mid-century, where RCMIP's aerosol forcing is strong (-0.77 W m-2 in 1950, -1.31 in 2014) and the observed record
  warm, and the response of the median parameter set (ECS 3.03 K, TCR 1.78 K). A warmer set helps the present but not the shape:
  ECS 3.5 K gives bias -0.12 K, 2011 to 2020 1.01 K and 1.94, 2.81, 3.79 K in 2081 to 2100; ECS 4 K gives -0.11 K and 2.12, 3.05, 4.10 K.
  The parameters were not changed (the game anchors on the observed record up to 2025 and uses FaIR only for the change after it;
  an ECS around 3.3 K would sit nearest the AR6 numbers, a decision for the engine owner).
- **Player**: index = `SimInputs::emissions_multiplier`, the effect of the new law **energy transition**
  (`PolicyKind::EnergyTransition`, level 0 to 1, `effect_scale` 0.8: emissions cut by 80 % at full strictness, with compliance,
  delay, capital cost and group stances like the other laws). The society crate's `emissions_index` (relative to 1950, which
  summit pledges refer to) is `bau(year) / bau(start) * multiplier`; `bau` is the country's PRIMAP-hist history (`country_<ISO3>.csv`, MtCO2e, `KYOTOGHG (AR6GWP100)`,
  category `M.0.EL` = national total without LULUCF, country-reported priority; ISO3 code from `region.toml [emissions] iso3`;
  Austria 70.5 Mt in 2023, 36 Mt in 1950, share of the world total 0.141 % on this basis against `player_share` 0.12 % of the
  inventory with LULUCF) up to 2023 and **the world path at a constant share afterwards**: `bau(y) = bau(2023) W(y) / W(2023)` with `W` the baseline
  in CO2 equivalents (`CO2 + 27.9 CH4 + 273 N2O`, `[scenario] gwp_*`; `extend_with_world`), so it follows the chosen SSP. An official projection
  (Umweltbundesamt WEM/WAM) was not used: the reports were not checked for a licence that allows redistribution, and a region that
  has one can end its history file later. The numbers of the lever calibration in the next bullets were measured with the earlier
  placeholder baseline and the estimated Austrian path; the orders of magnitude hold, the figures were not re-measured.
- **Game weight** of the player's emissions: `[player] game_weight = 25` in `climate_game.toml`, override
  `UPSTREAM_CLIMATE_WEIGHT`. Reason: at weight 1 even a complete phase-out changes the 2100 temperature by about 0.003 K
  (`climate-layer.md`), so no decision could be seen. Weight 25 makes the country stand for a leading bloc of about 3 % of the
  world that follows its lead. The UI states the weight and prints the effect on the global temperature with the weight and for
  the player's emissions alone at real size (third engine `real`).
- Size of the levers (a calibration run from 1990, full energy transition from the start, other values as in the table above;
  temperature in 2100 against the baseline run): at weight 1 a complete phase-out is about 0.003 K (`climate-layer.md`); at weight 25 the player alone -0.05 K; at weight 60
  -0.11 K; with a pledge of 30 % at every summit from 1995 (reputation 70) and weight 25 the AI reaction adds up to -0.41 K in
  total (world CO2 in 2100 10.2 instead of 17.5 GtCO2). The summit diplomacy is therefore the larger lever, as intended: a small
  country moves the world by leading.
- **AI countries** react at summits (`ClimateGame::after_turn`): at an open summit each group moves its target cut by
  `follow * pledge * reputation / 100` (capped at `max_cut`); a player who stays away lets them slip by `slip * follow`; a missed
  pledge (the society crate's `PledgeEvaluated`, share below 0.8) cuts every target by `credibility_loss * (0.8 - ratio) / 0.8`.
  Their index glides towards `1 - target cut` by 20 % of the gap per year. All numbers are game design (`climate_game.toml`).

### Engine, clock and anchoring

`ClimateEngine` (FaIR, `Params::default()`) is advanced once per game year at the first season of the year
(`ensure_year`, from `Game::advance_season`), with the multiplier and the AI indices in force then; a policy therefore acts
from the next year. Three engines run in lockstep (microseconds per step): the game's (player and AI), `base` (no deviation)
and `real` (the player alone, weight 1).

`GlobalWarming` uses the observed record (HadCRUT5, `regions/common/gmt_observed.csv`) up to its last year `a` (2025) and FaIR
after it (decision of `climate-layer.md`). One change to the documented series `S(y) = O(a) + F(y) - F(a)`: the game puts the
**baseline run's** `F_base(a)` at the anchor, so that everything the player and the AI countries changed in 1950 to `a` still
shows in the later temperature. With `F(a)` of the same run the earlier changes cancel in the difference and a player who cut
emissions in 1990 would see no effect (test `a_cut_before_the_last_observed_year_still_shows_in_the_later_warming`).

### Warming of the weather

The chain is the one of the offline experiments (`pipeline/climresp_experiments.py`, `upstream-cli climate perturb`,
`docs/validation.md` entry "climate response"); both call `climate_delta::perturb_day` and the test
`sim/upstream-cli/tests/game_equivalence.rs` shows that they give the same perturbed forcing bit for bit (constant warming
and game year; the package is exported by `export_climate`, the CLI reads the pattern file and parameters of the package).

- Record days of the campaign: `T_game(y) = T_hist(y)` exactly for every observed year, so `dT = 0` and the record replays
  (the weather bit for bit, test `record_replays_unchanged...`).
- Generated days: the generator runs **without** a climate (it reproduces the climate of its reference year, 2023); the days
  are then perturbed by `perturb_day` (`time::perturb_values`) with the constant warming of the season's year
  `dT = T_game(year) - T_hist(reference year)`. Preview years of the record use the same function (`time::warm_values`,
  `dT = T_game(game year) - T_hist(record year)`). `perturb_day` applies per unit, in this order:
  - the pattern of the unit from `climate/patterns.csv` (the 15-model monthly ensemble `patterns-monthly.csv` of the
    catchment when it exists, else the daily-model patterns): t_min, t_max, relative humidity (vapour pressure), heavy and
    light day precipitation, solar radiation and wind sensitivities per K;
  - **closure on the record**: the light-day sensitivity is `(s_total - f s_heavy) / (1 - f)` with the heavy-day share `f` of
    the record's precipitation per unit and month (`ClimatePattern::with_closure`), so that the pattern changes the monthly
    totals of the record by the ensemble's total sensitivity. `f` is region data: `climate/heavy_share.csv` (`unit,month,share`),
    computed by `export_climate` from the package's forcing with the unit's heavy-day threshold;
  - **conservation of the true precipitation** across the snow and rain gauge corrections (1.47 and 1.14 for the Ybbs): a day
    that turns from snow to rain keeps its true precipitation (`Undercatch`), with the four land parameters
    `snow_correction`, `rain_correction`, `t_rain`, `t_snow` per unit in `climate/land_params.csv`
    (`unit,...`, from the package's `params.txt`, one set for every unit today).
  A package exported before these two files existed loads with a warning and the plain pattern (no closure, no conservation);
  rerun `export_climate`.
- **CO2 stomatal effect** (Yang et al. 2019, `pet::co2_resistance_ratio`): in a game without the land-cover layer
  (which applies the effect per class from the same CO2 series) `Game::advance_season` hands the package the series of
  the climate engine's records (`ClimateGame::co2_series`: observed CO2 in record years, FaIR after the anchor) and
  `Package::forcing_from` multiplies the reference ET by the ratio with the day's mean temperature, the unit's pressure and
  wind; previews use the CO2 of the current game year. The record is therefore replayed with the observed CO2 (a game
  without land cover loses 1 to 2 % of ET in the recent record against the model as calibrated, `baseline_co2obs` of the
  experiments). The relative humidity change of the pattern is in `perturb_day` (the generator's `ClimateChange`, which
  lacked it and the radiation and wind sensitivities, is not used). Wet-day frequency change is not applied (the light-day
  change of the pattern contains it).
- Patterns: `data/processed/<catchment>/climate/patterns-monthly.csv` (monthly CMIP6 ensemble of 15 models, totals,
  temperatures, humidity, radiation and wind; the heavy and light split comes from the daily models) or
  `patterns.csv`; `export_climate` copies the first that exists to `<package>/climate/patterns.csv`. For the upper Ybbs
  they are fitted from the model cut-outs of `ybbs-greimpersdorf` (`climate_patterns_from` in the catchment TOML).
  **Licence flag**: they come from `cmip6-pangeo` (some models CC BY-SA); the package is for development, not for
  distribution, until the ISIMIP3b (CC0) fit replaces them (`climate-layer.md`).

## 3. Front end

- `climate_panel.gd`: badge at the bottom left (year and "observed record" or "simulated weather"), button "Climate" opens the window
  (`UPSTREAM_PANEL=climate` for screenshots): global temperature, CO2, world emissions and forcing; temperature chart 1950 to 2100;
  the country's emissions chart with and without the law and a slider for the energy transition law (quote, enact at the end of the
  turn); the AI groups; the summit with the pledge buttons (Stay away, 10, 20, 30, 50 %) and the list of past summits with the
  judged pledges; the weight statement.
- Knowledge (`climate_api.rs`): the past is public. `climate_downscaling` (feature `multi_decade_plume`) shows the plume to 2100
  (climate sensitivity 2.5 to 4 K at the emissions of today) and the regional warming lines in the preview ghost;
  `ghg_scenarios` (feature `emission_scenario_sliders`) adds the path at the full energy transition. Without them the preview says
  the future change is unknown.
- Messages: summits and judged pledges appear in the season messages (`kind` "climate").

## Hooks in shared files

| File | Edit |
|---|---|
| `game.rs` | field `climate`; `current_date`, `has_full_season`, `cursor`; engine and generated weather at the start of `advance_season` |
| `actions.rs` | `Campaign::load` attaches the climate; `prepare` hands over the multiplier; `summary` uses the emissions index; `advance` hands over the pledge and processes the turn; `run_preview` uses `preview_history` |
| `actions_api.rs` | the law `energy_transition` is listed as a water-window law |
| `package.rs` | `forcing_from` (refactor of `forcing`), `append_days` |
| `lib.rs` | modules, `attach` in `UpstreamSim::load`, Godot class registration (by the macro) |
| `main.gd` | the climate panel is created, refreshed after a season, opened by `UPSTREAM_PANEL=climate` |
| `upstream-game` | `PolicyKind::EnergyTransition`, `SimInputs::emissions_multiplier` |

## Tests

`cargo test -p upstream-godot climate_game` (synthetic package of 12 years, a generator trained on it, the repository's
scenario, temperature and CO2): the record replays bit for bit with a climate attached and warming of zero is the identity;
the continuation starts where the record ends (no gap, same units, steps across the boundary like inside, observed discharge
only in the record); the game runs to 2008 with a balanced water budget; determinism in the seed; a warming of 2 K shifts
generated temperatures by exactly the pattern times the warming; emissions bookkeeping (world CO2 equals baseline times the
ledger factor each year, cut lowers the temperature, the real-size effect is far smaller); anchoring; one engine step per year;
summit logic (pledge, free riding, credibility, glide); plume ordering; previews after the record use the generator and are
deterministic; the export round trip; the chain: generated days equal the unperturbed generator days through `perturb_day`, the closure keeps the record's totals, the CO2 factor equals the offline one, and `sim/upstream-cli/tests/game_equivalence.rs` (game against `upstream-cli climate perturb`, bit for bit). `cargo test -p upstream-game energy` tests the mapping of the law. Headless
`frontend/scripts/smoke_climate.gd` plays 1950 to 2028 (`UPSTREAM_SMOKE_UNTIL=2100` the whole campaign: 603 seasons in about a
second; `UPSTREAM_SMOKE_DUMP=PREFIX` writes the seasons and the daily discharge to CSV for analysis, results in `validation.md`) and checks the first simulated season, balances, precipitation of the simulated weather against the record, temperature, CO2, the
knowledge gates and the plume.

## How to add a region

1. Steps `climate_patterns` (or `climate_patterns_from`, which also takes the donor's `patterns-monthly.csv`) and `weather` of
   `pipeline/build_region.py`, then `emissions` (shared tables, downloaded once) and `display` (which runs `export_climate` after
   `export_package`; it needs the package's `forcing.f32`, `dates.txt` and `params.txt` for the heavy-day shares and land
   parameters), or `export_climate --catchment C --out PKG --region <country>` by hand.
2. In `regions/<country>/region.toml`: `[emissions] iso3` (the PRIMAP-hist code, which selects the country history) and `player_share`.
   Nothing else: the baseline and the history come from the shared data.

## Open issues

- The RCMIP licence reading is ambiguous (verification table): the baseline tables are not distributed; FaIR with the central
  parameters runs 0.05 to 0.15 K below the AR6 assessed 2081 to 2100 warming and 0.13 K below HadCRUT5 on average.
- `player_share` (0.12 %) and the AI group shares are inventory-based or rounded estimates and were not re-derived from PRIMAP-hist.
- The land parameters are one set for the package today (`land_params.csv` has a row per unit for later per-unit calibration);
  the heavy-day share is taken over the whole record of the package. A package exported before `heavy_share.csv` and
  `land_params.csv` existed still loads, with a warning and without the closure and the conservation: re-export it.
- Without the land-cover layer the record is replayed with the observed CO2 effect on ET (see above), which differs a little from
  the model as calibrated without it.
- Patterns come from raw CMIP6 (licences); no change of the wet-day frequency; one pattern for all units.
- The seasonal precipitation of the generated weather is a few percent below the record mean in the first decades
  (generator limit, `weather-generator.md`); the smoke test allows 40 %.
- The emissions index starts the BAU path at the real 1950 level, but the player's law cannot change the years before the first
  summit: summits begin in 1995 (`rules.toml`).
- Preview ensembles of a fixed set of generated years; a per-member generator would also let members share the starting state
  and differ only after it (requested library change).
