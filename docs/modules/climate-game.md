# Time and climate in the game

Code: `sim/upstream-godot/src/time.rs` (record and simulated weather), `climate_game.rs` (world emissions,
climate engine, summits, warming), `climate_export.rs` and `bin/export_climate.rs` (package files, heavy-day shares,
land parameters),
`climate_api.rs` (class `UpstreamClimate`); front end `frontend/scripts/climate_panel.gd`. Hooks in shared files:
`game.rs` (field `climate`, `current_date`, `has_full_season`, the start of `advance_season`), `actions.rs`
(five delimited blocks, see "Hooks"), `package.rs` (`forcing_from`, `append_days`), `lib.rs` (modules and `attach`).
Package files (`<package>/climate/`): `config.toml`, `scenario_<id>.csv` (one per `[scenario] available`), `gmt_observed.csv`, `co2_observed.csv`, `player_emissions.csv`,
`patterns.csv`, `heavy_share.csv`, `land_params.csv`, `weather_generator.bin` (packages exported before it: `weather_params.txt`).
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
  `data/processed/<catchment>/weather/generator.bin` (compact binary form, `weather::binary`; an older fit's text
  `params.txt` is converted); `export_climate` writes it to `<package>/climate/weather_generator.bin` and records it in the
  manifest. The game still reads `weather_params.txt` from packages exported before.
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

`EmissionsLedger` with one source per emitter: the player's country (share of the world's greenhouse-gas emissions derived from the data, see below,
0.15 % for Austria), three AI groups (neighbouring countries 2.86 %, major economies 55.93 %, rest of the world 41.06 % for
Austria, derived from PRIMAP-hist, see below). World emissions of a gas in
year `y` are `B(y) (1 + sum share_s weight_s (index_s(y) - 1))`.

- **Baseline** `B`: one table per scenario, `world_<id>.csv` (`year,co2_gtco2,ch4_mt,n2o_mt,other_erf_wm2`, 1750 to 2100), built
  by the pipeline step `emissions` (`pipeline/emissions_download.py` downloads RCMIP v4.0.0 (CC BY 4.0, MD5-identical to v5.1.0) and PRIMAP-hist v2.6.1 (CC BY 4.0) with checksums,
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
  The tables are derived data under CC BY 4.0 (attribution: Nicholls et al. 2021, Gueschow et al. 2025; header of every file) and stay in `data/processed/`, not in git.
  **Fitted FaIR response** (`[climate_response]` in `climate_game.toml`, `upstream_sim::fair_fit`, command `upstream-cli climate fit`):
  the central parameter set of FaIR (median of the AR6-constrained ensemble, ECS 3.03 K, TCR 1.78 K) runs cool against HadCRUT5, so
  four response numbers are fitted to the repository's observations with DDS (8000 evaluations, 10 seeds): ECS (`k_1`), the
  exchange coefficient `k_2` (ocean heat uptake), a scale on the aerosol forcing of the table (`aerosol_erf_wm2`, the aerosol part of
  `other_erf_wm2`) and a scale on the CO2 sinks (`iirf_0`). Objective: RMSE of the temperature 1850 to 2023 over 0.1 K plus RMSE of
  the CO2 concentration (1950 to 2023) over 2 ppm, a TCR outside 1.4 to 2.2 K rejected, plus AR6 priors on TCR (1.8 K, sigma 0.24)
  and ECS (3 K, sigma 0.6), because the record fixes the TCR but not the ECS (without the priors ECS and `k_2` drift together along a
  ridge to the bounds with the same fit). Bounds: ECS 2.5 to 4 K, `k_2` factor 0.5 to 4, aerosol factor 0.5 to 1.5, CO2 sinks 0.85 to
  1.15. Result: ECS 3.02 K, TCR 1.76 K, `k_2` x 1.10, aerosol x 0.58 (aerosol ERF 2014 -0.76 W m-2 against RCMIP's -1.31; AR6 likely
  range -2.0 to -0.6, so it sits near the weak end), CO2 sinks x 1.00; **no parameter is at a bound** (aerosol, the nearest, is 0.08 above
  it). Total anthropogenic ERF 2014 2.69 W m-2 (AR6 best estimate 2.72 for 2019); CO2 concentration in 2023 is 425 ppm against 419
  observed (RMSE 1950 to 2023 2.4 ppm, central set 2.65 ppm).
  Fit statistics against HadCRUT5 (`upstream-cli climate check --config regions/common/climate_game.toml`, `climate fit` for the
  hold-out): 1850 to 2023 bias -0.006 K and RMSE 0.114 K (central set: -0.129 K, 0.206 K); **1930 to 1990 bias -0.06 K (central
  set -0.24 K)**; 1951 to 1980 -0.03 K, 1981 to 2010 -0.03 K, 2011 to 2023 +0.09 K (the fit runs slightly warm in the last
  decade; 2023 1.43 K against the observed El Nino year 1.48 K). Hold-out (fit to 1850 to 1989, test 1990 to 2023): test bias
  +0.08 K and RMSE 0.138 K against -0.243 K and 0.268 K of the central set (train RMSE 0.114 K); the CO2 term is worse in the test
  (5.8 ppm against 1.7 ppm of the central set: 40 years of concentrations constrain the sinks poorly, the full fit is
  unaffected). Warming in 2081 to 2100 (2100 alone) against AR6 (1.8, 2.7, 3.6 K): SSP1-2.6 1.84 K (1.81), SSP2-4.5 2.71 K
  (2.80), SSP3-7.0 3.71 K (4.09); concentrations in 2100 443, 598 and 866 ppm. The central set ran 0.05 to 0.15 K below AR6.
  The fit uses the ssp245 table; the history to 2023 is the same in all tables.
- **Player share** (`[region] player_share` of the package, computed by `export_climate`, not set by hand): the country's PRIMAP-hist total
  over the world total of the same entity and category (`KYOTOGHG (AR6GWP100)`, `M.0.EL`; the table `country_<ISO3>.csv` carries both),
  mean of the yearly ratios over the last `[player] share_years` = 3 years of the table (2021 to 2023): **0.1498 %** for Austria
  (2023 alone 0.141 %; the earlier hand-set 0.12 % divided the Umweltbundesamt inventory by a world total with LULUCF and aviation). The
  share multiplies the world baseline of every gas (CO2, CH4, N2O) in the ledger, a slightly different basis from the
  PRIMAP-hist total (F-gases in, land-use CO2 out), accepted as the same order.
- **AI group shares** (`[region] ai_shares` of the package, computed by `export_climate`, not set by hand; `climate_export::ai_shares`):
  each `[[ai]]` group of `climate_game.toml` names its countries by PRIMAP-hist code (`members`), or a list of the region
  (`region_members = "neighbours"`, the key `[emissions] neighbours` of `region.toml`), or `members = "rest"`, the world minus the
  player and the other groups. A country counts in the first group that lists it and never when it is the player's. The share of a
  country is the one of the player (`KYOTOGHG (AR6GWP100)`, `M.0.EL`, mean of the yearly ratios over `share_years`), from
  `countries.csv` of the `emissions` step (every PRIMAP-hist area from 1990). Austria: neighbours (DEU, ITA, CZE, SVK, HUN, SVN, CHE,
  LIE) 2.86 % (estimate before: 3 %), major economies (CHN 29.8 %, USA 12.8 %, IND 7.2 %, JPN 2.3 % and the 20 EU members that are
  not the player or a neighbour) 55.93 % (50 %), rest of the world 41.06 % (46 %). A package exported before carries the hand-set
  `share` of the groups, which the game still reads.
- **Player**: index = the multiplier of the energy system (`upstream_game::energy`, `docs/modules/hydropower.md`; since
  2026-11-24 it replaces the law "energy transition"): `(bau + (P - P_b) - e(c) (bau - P_b)) / bau` with the power-sector
  emissions of the season's mix `P` against its baseline `P_b` over the last four seasons and the cut of the carbon price
  `e(c)` on the rest of the economy (`SimInputs::energy_emissions`, `ClimateGame::bau_mt`). The lever sizes below were
  measured with the old multiplier (0.2 = full transition); a carbon price of 100 EUR/t gives about 0.8 (measured on the
  Ybbs package in the 1950s, test `real_campaign_energy_mix_and_levers`), 200 EUR/t about 0.65 (computed from the same
  responses). Plus the land change `L / bau` (`ClimateGame::set_land_change_mt`, since 2026-11-25): `L` is the change
  of the emissions of the peat soils of the player's units by the player's wetland orders against the land of the
  start (`Campaign::peat_change_t`, `docs/modules/land-levers.md`; rewetting lowers, draining mapped wetland on peat
  raises them). The business-as-usual path (PRIMAP-hist, national total without land use) does not hold the peat
  soils, so only the change is added; `YearRecord::land_mt` keeps it, the climate window names it. The society crate's `emissions_index` (relative to 1950, which
  summit pledges refer to) is `bau(year) / bau(start) * multiplier`; `bau` is the country's PRIMAP-hist history (`country_<ISO3>.csv`, MtCO2e, `KYOTOGHG (AR6GWP100)`,
  category `M.0.EL` = national total without LULUCF, country-reported priority; ISO3 code from `region.toml [emissions] iso3`;
  Austria 70.5 Mt in 2023, 36 Mt in 1950) up to 2023 and **the world path at a constant share afterwards**: `bau(y) = bau(2023) W(y) / W(2023)` with `W` the baseline
  in CO2 equivalents (`CO2 + 27.9 CH4 + 273 N2O`, `[scenario] gwp_*`; `extend_with_world`), so it follows the chosen SSP. An official projection
  (Umweltbundesamt WEM/WAM) was not used: the reports were not checked for a licence that allows redistribution, and a region that
  has one can end its history file later. The numbers of the lever calibration in the next bullets were measured with the earlier
  placeholder baseline and the estimated Austrian path; the orders of magnitude hold, the figures were not re-measured.
- **Game weight** of the player's emissions: `[player] game_weight = 25` in `climate_game.toml`, override
  `UPSTREAM_CLIMATE_WEIGHT`. Reason: at weight 1 even a complete phase-out changes the 2100 temperature by about 0.003 K
  (`climate-layer.md`), so no decision could be seen. Weight 25 makes the country stand for a leading bloc of about 3 % of the
  world that follows its lead. The UI states the weight and prints the effect on the global temperature with the weight and for
  the player's emissions alone at real size (third engine `real`).
- Size of the levers (re-measured 2026-11-23 with the SSP2-4.5 baseline, the fitted response and the derived share 0.15 %; a run from 1990,
  `measure_the_levers` in `climate_game/tests.rs`, temperature in 2100 against the baseline run): at weight 1 a complete phase-out
  (multiplier 0) is -0.0031 K and the full energy transition (multiplier 0.2) -0.0024 K; at weight 25 the player alone
  -0.061 K; at weight 60 -0.147 K; with a pledge of 30 % at every summit from 1995 (reputation 70) and weight 25 the AI reaction adds
  up to -0.48 K in total (world CO2 in 2100 5.5 instead of 9.7 GtCO2, the baseline of SSP2-4.5 now ends lower than the placeholder
  with 17.5). With the AI group shares derived from PRIMAP-hist (re-measured 2026-11-23) only the summit lever changed (-0.462 K and
  5.6 GtCO2 with the rounded shares 3, 50 and 46 %): the major economies, which follow more than the rest, are larger. Earlier values (placeholder baseline, share 0.12 %, default FaIR): -0.003, -0.05, -0.11, -0.41 K. The summit
  diplomacy is the larger lever, as intended: a small country moves the world by leading.
- **AI countries** react at summits (`ClimateGame::after_turn`): at an open summit each group moves its target cut by
  `follow * pledge * reputation / 100` (capped at `max_cut`); a player who stays away lets them slip by `slip * follow`; a missed
  pledge (the society crate's `PledgeEvaluated`, share below 0.8) cuts every target by `credibility_loss * (0.8 - ratio) / 0.8`.
  Their index glides towards `1 - target cut` by 20 % of the gap per year. All numbers are game design (`climate_game.toml`).

### Engine, clock and anchoring

`ClimateEngine` (FaIR with the fitted `[climate_response]`: `fair_fit::Response::params` on `Params::default()`) is advanced once per game year at the first season of the year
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
    (`unit,...`, from the package's `params.txt`). One set for every unit is correct for now: every calibration of the
    pipeline (`upstream-cli basin --calibrate`, also the GLHYMPS spatial variant, the glacier and the land-cover runs)
    fits one value per catchment of these four parameters, and the basin model applies that value in every unit
    (the spatial variant varies only the aquifer; the land-cover layer takes the basin's snow and rain parameters), so
    the replayed model sees the same corrections in every unit. The file is per unit so that a calibration with
    per-unit or per-zone corrections needs only `climate_export.rs` changed. The heavy-day share covers the whole
    record of the package (1950 to 2023) on purpose: the closure has to hold for the weather the pattern is applied
    to, which is any record year (warmed previews) and the generated weather trained on the record; a share of the
    pattern's baseline period (1985 to 2014) would differ by the record's drift in heavy-day share, which is part of
    the replayed weather.
  A package exported before these two files existed loads with a warning and the plain pattern (no closure, no conservation);
  rerun `export_climate`.
- **CO2 stomatal effect** (Yang et al. 2019, `pet::co2_resistance_ratio`): in a game without the land-cover layer
  (which applies the effect per class from the same CO2 series) `Game::advance_season` hands the package the **rise of
  CO2 against the conditions of the weather** (`ClimateGame::co2_rise_series`, `Package::pet_co2_rise`) and
  `Package::forcing_from` multiplies the reference ET by the ratio for that rise with the day's mean temperature, the
  unit's pressure and wind. The rule is the one of the warming (`T_game - T_hist`): the rise is the engine's CO2 of the
  game year minus the CO2 under which the day's weather was observed (`ClimateGame::weather_co2_ppm`: the observed
  concentration of a record year, for generated days that of the generator's reference year); warmed preview years of
  the record use the CO2 of the game year against that of the record year, generated preview years against the
  reference year. The calibrations of packages without land cover ran without a CO2 term, so the record days, replayed
  in their own years, have a rise of exactly 0 and the record replays as the calibrated basin model bit for bit (test
  `record_replays_unchanged_with_a_climate_and_warming_of_zero_is_the_identity`, which compares every season report of
  a game with a climate with the run without one). Before (2026-11-23) the record was replayed with the observed CO2
  against 300 ppm: ET0 lower by 0.1 % in the 1950s to 1.1 % in the 2020s (April to September, `ybbs-opponitz`) against
  the model as calibrated. Rejected alternative: the effect against the mean observed CO2 of the calibration years
  (336 ppm for 1963 to 1992) still changes the replayed ET0 by +0.2 % (1950s) to -0.75 % (2020s), not float noise;
  calibrating with the CO2 term would need every such package recalibrated. Consequence: the future CO2 effect counts
  from the CO2 of the replayed year (419 ppm for the generated weather of reference year 2023), not from 300 ppm or the
  calibration period; the rise of the record itself is part of the calibrated model. The recalibration of all donors
  with the layered soil (2026-11-24, `docs/validation.md`, "layered soil and new donors") retested calibrating with the
  observed CO2 term (`[calibration] pet_co2`): the fit did not change beyond the seed noise, so the calibrations stay
  without the term and this rule stays. Since then the **land-cover layer** follows the same rule: its per-class effect
  is computed at the class table's reference concentration plus the same rise (`Landscape::layer_co2_ppm`,
  `Landscape::co2_rise`), so a package with land cover also replays the record as calibrated; before, it applied the
  observed CO2 against 300 ppm (about 1 % less evapotranspiration in the 2020s than the calibrated model). The
  displayed concentration (`Landscape::co2_ppm`) still follows the observed and engine series. The relative humidity change of the pattern is in `perturb_day` (the generator's `ClimateChange`, which
  lacked it and the radiation and wind sensitivities, is not used). Wet-day frequency change is not applied (the light-day
  change of the pattern contains it).
- Patterns: `data/processed/<catchment>/climate/patterns-monthly.csv` (monthly CMIP6 ensemble of 15 models, totals,
  temperatures, humidity, radiation and wind; the heavy and light split comes from the daily models) or
  `patterns.csv`; `export_climate` copies the first that exists to `<package>/climate/patterns.csv`. For the upper Ybbs
  they are fitted from the model cut-outs of `ybbs-greimpersdorf` (`climate_patterns_from` in the catchment TOML).
  **Licence flag**: they come from `cmip6-pangeo` (some models CC BY-SA); the package is for development, not for
  distribution, until the ISIMIP3b (CC0) fit replaces them (`climate-layer.md`).

## 3. Collapse of the Atlantic circulation (sandbox)

A sandbox can let the Atlantic meridional overturning circulation (AMOC) collapse: the player sets whether, the year the decline
begins and the share of the circulation that is lost. Campaigns and scenarios never do. Code: `upstream-sim/src/amoc.rs`
(equations, fit), `climate_game/amoc.rs` (the game's side); rules with status and source per value:
`regions/common/amoc.toml`; regional pattern: `regions/<region>/amoc_pattern.csv`, read when a game is loaded, so no package
has to be exported again. A region without that file does not offer the lever.

**Why a term of its own.** Pattern scaling ties the weather to the global mean temperature. A collapse cools the globe by 0.5 K
(CESM1) and the country by several kelvin, so it cannot be a part of it. In CESM1 the two effects add up: the collapse changes
the country box by -3.4 K and -19 % precipitation with RCP4.5 forcing and by -3.3 to -3.6 K and -14 to -17 % without.

**Time course.** Loss `L = S w(x)` with `w = x^2 (3 - 2 x)`, `x` the share of the 50 years of the decline that has passed. 50 years
is on the fast side of the published 15 to 300 (Armstrong McKay et al. 2022); in the hosing runs half of the loss is reached
after 15 to 35 years.

**No double counting.** The CMIP6 models behind the warming patterns weaken their own circulation as they warm, about 12 % per
kelvin (AR6: 24 % by 2100 under SSP1-2.6, 39 % under SSP5-8.5). A day with the warming `dT` gets the loss
`E = max(0, L - 0.12 dT)`. A record day replayed in its own year has `dT = 0` and takes the whole loss.

**Change of a day** (calendar month `m`): `t_min` and `t_max` shift by `a_m E`; precipitation, relative humidity, radiation and wind
are multiplied by `exp(b_m E)`; the vapour pressure follows the temperature at the changed relative humidity; the true
precipitation is kept across the gauge corrections of snow and rain, as for the warming. It is applied after the warming to the
record days of a coming season (`weaken_record_days`), to the generated days (`extend`) and to the weather of the
previews, where days that the package holds changed already get the rest only.

**Pattern.** `upstream-cli climate amoc` from the box means of `pipeline/amoc_download.py` (country box 46.15 to 49.95 N, 9.3 to
17.4 E, widened by 1 degree): hosing runs with 0.3 Sv of fresh water against their control runs (NAHosMIP, Jackson et al. 2023),
change divided by the share of the circulation lost, mean of four model families, two harmonics of the year. For the loss
of the whole circulation:

| Season | Pattern | CanESM5 | HadGEM3-GC31-LL | IPSL-CM6A-LR | MPI-ESM1-2-LR |
|---|---|---|---|---|---|
| DJF | -3.8 K, -11 % | -2.6, -3 | -3.2, -14 | -4.9, -25 | -4.5, +3 |
| MAM | -3.1 K, -24 % | -3.0, -26 | -3.4, -18 | -4.3, -24 | -1.9, -31 |
| JJA | -1.8 K, -16 % | -0.5, -22 | -2.7, -17 | -2.9, -20 | -1.4, -5 |
| SON | -3.0 K, -17 % | -2.4, -5 | -3.4, +3 | -3.4, -17 | -2.7, -42 |
| Year | -2.9 K, -17 % | -2.1, -15 | -3.1, -12 | -3.9, -22 | -2.6, -22 |

- **Consensus:** colder in every season in every model, the least in summer; drier over the year in every model, and in
  spring and summer. The models disagree on the size (annual cooling by a factor of two) and on the sign of the winter and autumn
  precipitation.
- **Independent check:** CESM1 (van Westen et al. 2025), not used for temperature and precipitation: -5.5 K and -11 % from October to
  March, -2.5 K and -27 % from April to September; the pattern has -3.6 K, -15 % and -2.3 K, -19 %.
- **One model only:** relative humidity (-4 % and -9 % in the two halves of the year), radiation (+2 %, +4 %) and wind (+15 %, +9 %)
  come from CESM1, as half years, because the other data set does not hold them.
- **Extrapolated:** the models lost 42 to 64 % of their circulation; the pattern takes the response as linear in the loss. CESM1, with
  72 to 99 % lost, does not contradict it.
- **Data gaps:** the years are 51 to 100 of the hosing against 1 to 100 of the control; MPI-ESM1-2-LR has 30 years each. CESM2,
  HadGEM3-GC31-MM, MPI-ESM1-2-HR and EC-Earth3 of the same archive are not used (download volume).

**What it does not do.** The global mean temperature shown does not fall by the half kelvin. The day-to-day variability stays:
storyline runs at 2 K of warming (Kumar et al., doi:10.5281/zenodo.24954407) cool the coldest night of the year about twice as much
as the mean. The flood design statistics, sea level and the economy of other countries do not follow.

**How likely it is** stays open, and the game says so in both windows: the IPCC has medium confidence that no collapse happens
before 2100 (AR6 WGI 9.2.3.1); Drijfhout et al. (2025) find shutdowns after 2100 in many extended CMIP6 runs.

**Interface.** `configure_run` and `set_sandbox_levers` take `amoc`, `amoc_year`, `amoc_strength`; `UpstreamClimate.amoc()` gives the
state for the climate window. The lever is fixed once the decline has begun. Messages come at the begin, half-way and
at the end; the debrief lists them.

Measured on the maps: `docs/validation.md`, entry "Collapse of the Atlantic circulation".

## 4. Front end

- `climate_panel.gd`: badge at the bottom left (year and "observed record" or "simulated weather"), button "Climate" opens the window
  (`UPSTREAM_PANEL=climate` for screenshots): global temperature, CO2, world emissions and forcing; temperature chart 1950 to 2100;
  the country's emissions chart with and without the law and a slider for the energy transition law (quote, enact at the end of the
  turn); the AI groups; the summit with the pledge slider (what the standing would do when the pledge is kept, half kept or missed, and what the country cut over the last five years) and the list of past summits with the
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
| `preview_weather.rs`, `time.rs` | a record day of a preview carries a `DayChange` (warming and loss of the Atlantic circulation), `preview_years` takes a further change of the generated days |
| `modes.rs` (`upstream-game`), `actions/run.rs`, `modes_api.rs` | the sandbox lever `amoc` |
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

Collapse of the Atlantic circulation: `cargo test -p upstream-sim amoc` (time course, no double counting, no loss changes no bit,
steps add up, the true precipitation is kept, the fit recovers a known pattern), `climate_game` (record and generated
days get the part that the warming does not hold; a collapse under way cannot be taken back), `preview_tests` (the preview
equals a fresh computation, also after a save). Every test of a campaign runs with the tables loaded and no lever. `smoke_modes.gd`
plays the lever through the interface. `examples/amoc_run.rs` measures the climate with and without it.

## How to add a region

1. Steps `climate_patterns` (or `climate_patterns_from`, which also takes the donor's `patterns-monthly.csv`) and `weather` of
   `pipeline/build_region.py`, then `emissions` (shared tables, downloaded once) and `display` (which runs `export_climate` after
   `export_package`; it needs the package's `forcing.f32`, `dates.txt` and `params.txt` for the heavy-day shares and land
   parameters), or `export_climate --catchment C --out PKG --region <country>` by hand.
2. In `regions/<country>/region.toml`: `[emissions] iso3` (the PRIMAP-hist code, which selects the country history and gives the share)
   and `[emissions] neighbours` (PRIMAP-hist codes of the AI group of the neighbouring countries). Nothing else: the baseline, the
   history and the AI group shares come from the shared data (`countries.csv` of the `emissions` step).

## Open issues

- The climate response is fitted to the global record and the priors fix the ECS; the fit runs 0.09 K warm in 2011 to 2023 and 6 ppm
  high in CO2 in 2023, and the aerosol forcing sits near the weak end of its AR6 range. The AI groups are fixed lists; their shares are those of 2021 to 2023
  for the whole campaign (the world path of the baseline, not each group's own path).
- The test fixtures (`sim/upstream-sim/tests/data/rcmip_v5_1_0_world_1750_2100.csv`) are an older extract of the same RCMIP files.
- Patterns come from raw CMIP6 (licences); no change of the wet-day frequency; one pattern for all units.
- The seasonal precipitation of the generated weather is a few percent below the record mean in the first decades
  (generator limit, `weather-generator.md`); the smoke test allows 40 %.
- The emissions index starts the BAU path at the real 1950 level, but the player's law cannot change the years before the first
  summit: summits begin in 1995 (`rules.toml`).
- Preview ensembles of a fixed set of generated years; a per-member generator would also let members share the starting state
  and differ only after it (requested library change).
