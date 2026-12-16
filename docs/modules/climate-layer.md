# Climate layer (roadmap module 7)

Modules in `sim/upstream-sim/src/`: `fair.rs` (FaIR simple climate model), `pgw.rs`
(pseudo-global-warming deltas), `pattern_fit.rs` (CMIP6 pattern scaling coefficients),
`climate_delta.rs` (the warming signal of the game: patterns, global temperature, the delta
function), `world_emissions.rs` (world emissions bookkeeping and the yearly run). Command line:
`upstream-cli climate patterns|patterns-monthly|patterns-regional|gmt|perturb` (`sim/upstream-cli/src/climate_cmd.rs`). Pipeline step
`climate_patterns`. Part 2 (integration) is described from "Integration of the layer" on. Not yet done in
module 7: land-use kernels and ENSO. The collapse of the Atlantic overturning circulation (AMOC) is a term of its own beside
the pattern scaling: `amoc.rs`, `upstream-cli climate amoc`, described in `climate-game.md`, section 3.

## Role

Design section 5.1: observed weather is the backbone; emissions make the climate diverge from it.
Chain: emissions per year (player, AI countries, background) -> `fair::Fair` -> global mean
temperature anomaly -> warming between the weather day's year and the game year ->
`pgw::PgwPattern::apply` -> `DailyWeather` for the land column. Everything global lives in `fair`,
everything local and monthly in `pgw`; the crate stays region independent, patterns and scenarios
are inputs.

## fair.rs: API

```rust
let mut model = Fair::new(Params::default());     // state at a time bound, zero anomalies
let s: GlobalState = model.step_year(&Emissions {
    co2_gtco2, ch4_mt, n2o_mt,                      // per year
    other_erf_wm2,                                  // aerosols, ozone, albedo, other GHG, solar, volcanic
});
// s.co2_ppm, ch4_ppb, n2o_ppb, erf_*, temperature_k, layer_temperature_k, toa_imbalance_wm2,
// co2_airborne_gtco2, co2_cumulative_gtco2
```

`Fair` is `Clone` (branch a scenario to preview a decision, then drop or keep the branch). `Params`
holds the gas cycle (`GasCycle` per gas), the forcing scales and the energy balance model; the
`ecs()`, `tcr()` and `forcing_2co2()` methods report the sensitivities of a parameter set. `run`
steps a slice of years. A step takes microseconds.

Time convention: a `Fair` holds the state at a time bound (start of a year). `step_year` takes the
emissions of that year and returns the state at its end, with temperature driven by the ERF of the
new bound (as in the FaIR main loop). `GlobalState::temperature_k` is the surface layer anomaly
relative to the start of the run; subtract the mean of 1850-1900 for an AR6-style anomaly.

### Equations

Cited in the module header with paper and equation numbers: gas cycle (Leach et al. 2021, eqs. 1-5:
four boxes, state-dependent lifetime scaling `alpha = g0 exp(iirf / g1)`, iirf from cumulative
uptake, airborne burden and temperature), ERF (Meinshausen et al. 2020, section 2.7 and Table 3, with
`forcing_scale * (1 + tropospheric adjustment)` and an offset so ERF is zero at baseline), energy
balance (Geoffroy et al. 2013; Leach 2021 eqs. 9-10; exact discretisation with a 4x4 matrix
exponential after Cummins et al. 2020, as in FaIR). Not ported: stochastic variability,
temperature-forcing feedback, CH4 chemistry (Thornhill 2021), aerosol and ozone emissions to
forcing, land-use and halogen gases, 4-layer ocean. Aggregated non-CO2/CH4/N2O forcing is an input.

### Default parameters

| Group | Value | Source |
| --- | --- | --- |
| CO2 boxes | partition 0.2173, 0.2240, 0.2824, 0.2763; lifetimes 1e9, 394.4, 36.54, 4.304 yr | FaIR v2 default `species_configs_properties.csv` |
| CO2 iIRF | `iirf_0` 29 yr, uptake 0.00846, airborne 0.000819 (yr per GtCO2), temperature 4 yr/K | same (FaIR default, also the `central` member of its example ensemble) |
| CH4, N2O | lifetime 8.25 and 109 yr, iIRF as in FaIR default; baseline emissions 19.02 Mt CH4 and 0.086 Mt N2O (RCMIP 1750) | same; baseline from the bundled series |
| Baseline concentrations | CO2 278.3 ppm, CH4 729.2 ppb, N2O 270.1 ppb; forcing reference 277.15, 731.41, 273.87 | same |
| Forcing scale | CO2 1.05, CH4 1.017 x 0.86, N2O 1.007 x 1.07 | tropospheric adjustments from FaIR defaults, scales = medians of the 841-member AR6-constrained ensemble (fair-calibrate v1.4.1, `calibrated_constrained_parameters_calibration1.4.1.csv`) |
| Energy balance | gamma 5.91 /yr, C 4.13, 17.2, 85.4 W yr m-2 K-1, k 1.30, 2.45, 1.16 W m-2 K-1, efficacy 1.29, F4x 7.79 | medians of the same ensemble |

The ensemble median of the CO2 iIRF coefficients was tried and rejected: medians of individual
parameters are not one consistent member and gave 404.5 ppm CO2 in 2020. The energy balance
medians give ECS 3.03 K and TCR 1.78 K (AR6 best estimates 3.0 K and 1.8 K). For a difficulty
setting or uncertainty, replace `Params` fields (for example scale `heat_transfer[0]` to change ECS)
or pick a member of the calibrated ensemble offline.

### Tests and results

`cargo test -p upstream-sim fair`, with the numbers printed by `-- --nocapture`:

| Check | Result | Reference |
| --- | --- | --- |
| Reproduction of the Python `fair` 2.x (CO2, CH4, N2O concentration, ERF and temperature at six years, same emissions and parameters) | agrees to 1e-3 ppm, 1e-2 ppb, 2e-5 W m-2, 1e-4 K | fair package run via `uv run --with fair` |
| ECS | 3.03 K, equals `F2x / k_1` (3.936 / 1.298); long run converges to it in all layers to 1e-6 | analytic |
| 2 x CO2 ERF | 3.94 W m-2 | AR6 3.93 +- 0.47 |
| TCR (1 % per year, years 61-80) | 1.78 K | AR6 1.8 K (1.2-2.4) |
| TCRE (10 GtC per year for 100 years) | 1.59 K per 1000 GtC | AR6 1.65 (1.0-2.3) |
| Historical run (RCMIP emissions and ERF 1750-2014, SSP2-4.5 to 2020) | CO2 413.6 ppm, CH4 1838 ppb, N2O 335 ppb in 2020; warming 1.05 K in 2020 and 0.91 K for 2011-2020 against 1850-1900 | observed CO2 about 412-414 ppm; AR6 2011-2020 1.09 K |
| SSP2-4.5 2081-2100 | 2.45 K, CO2 592 ppm in 2100 | AR6 2.7 K (2.1-3.5); RCMIP 603 ppm |
| Carbon pools | per-box budget exact, boxes sum to the airborne burden, cumulative = airborne + removed to 1e-6, uptake non-negative and monotone | mass conservation |

The historical run is slightly cool (0.91 K against 1.09 K for 2011-2020): the central energy
balance parameters and the RCMIP aerosol forcing (-1.3 W m-2 in 2014) are not tuned jointly. Do not
retune the game; if the game wants observed temperature in the record, use the observed warming for
historical years and use `Fair` only for the difference (see integration).

### Test data and licence

`sim/upstream-sim/tests/data/rcmip_v5_1_0_world_1750_2100.csv`: extract of RCMIP v5.1.0 (Nicholls
et al. 2021, Geoscientific Model Development 14, 5203-5233; Zenodo record 4589756). World total CO2,
CH4, N2O emissions (CEDS, Global Carbon Project, PRIMAP; `historical` to 2014, then `ssp245`
interpolated annually between 2015, 2020, 2030, ...), the non-CO2/CH4/N2O ERF series and the RCMIP
concentrations for checks. The v5.1.0 Zenodo record gives the licence as CC BY-SA 4.0, but its
emissions file is MD5-identical to the v4.0.0 record (doi:10.5281/zenodo.4589727), which offers it
under CC BY 4.0; the extract is therefore CC BY 4.0, with attribution in the file header
(`docs/verification.md` 7.2). The upstream sources (CEDS, GCP, PRIMAP, Meinshausen et al. 2020) have their own terms,
checked only through the RCMIP record.

FaIR (OMS-NetZero/FAIR) is Apache-2.0. The port is a re-implementation of published equations in
Rust; structure and default numbers follow the Python package, so keep with the Apache-2.0 terms:
retain the notice (the `fair.rs` header and this page), state that the code is a modified
re-implementation, and include the Apache-2.0 licence text with any distributed build that
incorporates it (third-party notices file of the game). No NOTICE file exists in the FaIR repository
at the time of reading, so no further notice text is required.

## pgw.rs: API

```rust
let pattern = PgwPattern::uniform_land_amplification();   // placeholder; patterns are inputs
let delta = pattern.monthly_delta(month, dt);              // MonthlyDelta, for display
let day2 = pattern.apply(&day, month, dt);                 // DailyWeather
let dt = warming_between(&global_t_series, historical_idx, target_idx);
```

A `PgwPattern` holds twelve monthly values each for the change of `t_min` and `t_max` per K of
global warming, the fractional precipitation change per K on light days and on heavy days, the
heavy-day threshold and a switch that limits the heavy-day rate to the Clausius-Clapeyron rate at
the day's temperature. One pattern per cell or unit catchment, fitted offline from CMIP6
(regression of local monthly change on global mean temperature). Equations in the module header:
pattern scaling (Mitchell 2003), PGW (Schaer et al. 1996, Prein et al. 2017), constant relative humidity
(FAO-56 eq. 19: vapour pressure scales with the mean saturation vapour pressure of the warmed
`t_min`, `t_max`). Solar radiation, wind and pressure are unchanged.

Tests: zero warming leaves the day unchanged for all months; relative humidity is preserved for
warming and cooling; the temperature delta follows the pattern; precipitation scaling (light days,
heavy days, cap at the Clausius-Clapeyron rate, never negative); finite-difference check of the
Clausius-Clapeyron rate.

Placeholder values (not for results): land warming 1.45 times global (AR6 WGI SPM A.1.2: 1.59 K over
land and 1.09 K global, 2011-2020; to be checked against the report), precipitation 2 % per K (AR6
WGI chapter 8: very likely 1-3 % per K, global mean), heavy days 7 % per K (AR6 WGI chapter 8).
Known limits: the hydrological response over land varies in sign by region and season; relative
humidity over land falls slightly in GCMs; heavy-day weighting does not renormalise monthly totals;
wet-day frequency is not changed.

## Integration (design, part 1)

Superseded in detail by "Integration of the layer" below; kept for the reasoning.

### Forcing pipeline (`forcing_cmd.rs`)

The forcing package stays the historical, bias-corrected record. The delta is not baked into
`forcing.bin`: store per day only the history, and apply `PgwPattern::apply` when the day is read for
the game (cheap, per unit and day). If a pre-computed scenario package is wanted, `forcing` can take
a global warming series (CSV, one anomaly per year) and a pattern table per unit (12 x 5 values) and
write a second `forcing_pgw.bin`; the loop over days needs the calendar month and the year of each
day, which `dates.txt` has. Pattern tables are region data in `regions/<region>/` (not in Rust).

### Game loop

1. At start run `Fair` from 1750 (RCMIP-style history: emissions and the aggregated other forcing)
   to the start of the record; this is a one-off, 2 x 10^2 steps. Keep the global temperature series
   `T_hist[year]` for all historical years (the history is fixed: use the historical series for past
   years, never recompute them from player actions).
2. Each game year (four season turns): sum the emissions of the player, AI countries and background
   scenario into one `Emissions`, call `step_year` and append the state to the global series. Emission
   changes act from the next year (design 5.1: a shown season is never recomputed).
3. For the weather of a game year the loop picks a historical weather year `h` (the record is replayed
   or resampled by the weather module); the warming for that day is
   `dT = T_game(year) - T_hist(h)`. Smooth both with a running mean of 10-30 years so that FaIR's
   small interannual wiggle from forcing is not read as climate.
4. Per unit and day: `pattern.apply(&day, month, dT)`, then feed the land column.
5. Previews: clone the `Fair` and run candidate emission paths to the horizon for the plume of
   climate futures; ranges come from running several parameter sets (for example the ECS difficulty
   levels) rather than from one run.
6. UI values: `co2_ppm`, `temperature_k` (add the 1850-1900 offset), `erf_total_wm2`, `toa_imbalance_wm2`.

Inputs the game must supply: annual emissions per scenario (SSP-like background for others), the
aggregated non-CO2/CH4/N2O forcing per year (a scenario input; later from aerosol and land-use
modules), the per-unit patterns, the baseline of the emission inventory.

## Integration of the layer

Implemented in `climate_delta.rs`, `pattern_fit.rs`, `world_emissions.rs` and `climate_cmd.rs`.

### Interface for the game, the replay and the weather generator

```rust
use upstream_sim::climate_delta::{climate_delta, warmed_day, ClimatePattern, GlobalWarming, HistoricalBasis, PatternTable};

// Region data, once per catchment: patterns (data/processed/<catchment>/climate/patterns.csv) and the
// observed global temperature (regions/common/gmt_observed.csv).
let table = PatternTable::parse(&patterns_csv)?;
let pattern: ClimatePattern = table.pattern(&unit.to_string(), false).unwrap();   // unit or the default "*"
let mut warming = GlobalWarming::new(GlobalWarming::parse_observed(&gmt_csv)?, 20, HistoricalBasis::Observed);

// Each game year, after ClimateEngine::advance(): the FaIR temperature enters the warming signal.
engine.fill(&mut warming);

// When the game reads a day (per unit and day, a few floating point operations, nothing stored):
let day2 = warmed_day(&day, weather_year, month, game_year, &pattern, &warming);

// The delta alone, for the observation and preview module (display, plumes):
let d = climate_delta(&pattern, month, d_t);       // ClimateDelta { t_min_k, t_max_k, precipitation_light, ... }
```

Contract with the weather generator (branch `sim/weather-generator`): a generator produces days of the
climate of the record years `a..=b` it was fitted on (the historical state); its days are turned into days of
the game year with `warming.warming_vs_reference(game_year, (a, b))` and `ClimatePattern::apply`. A day
resampled from record year `h` uses `warming.warming_for_day(h, game_year)`. Both are smoothed, positive
for later warming, and zero when a record year is replayed in its own year. Nothing in the generator needs
FaIR, patterns or emissions: it only has to hand over the calendar month (1-12) and, for resampling, the
record year of each day. If the generator calibrates its precipitation or temperature on the record, the pattern
applies on top of that (the delta is relative to the climate of the record years, not an absolute level).

### Historical baseline: which global temperature defines `T_hist`

Decision (answers open question 2): **the observed global mean temperature (HadCRUT5) defines `T_hist`
of every historical day; FaIR defines only the change after the end of the record.** The game series is
`S(y) = O(y)` up to the last observed year `a` and `S(y) = O(a) + F(y) - F(a)` after it (`O` observed, `F` FaIR),
both smoothed with a trailing mean of 20 years (`GlobalWarming`; the window is a parameter).

Why: (a) the record is replayed without any delta (`T_game(y) = T_hist(y)` exactly), while a FaIR-based
`T_hist` would shift every day by the model error of the historical run; (b) FaIR's central run is too
cool (table below), and retuning it to the record would hide the emission response in the fit; (c) future
warming is a response to emissions, which is what the player changes, so only differences of FaIR matter
and its constant offset cancels. Trailing windows let the game compute `T_game` in the year it simulates;
the lag (about 0.1 K for 20 years at 0.01 K per year) cancels in `dT` for steady trends. The fallback
`HistoricalBasis::Fair` uses FaIR for both, for scenarios without a record.

HadCRUT5 (Morice et al. 2021): Met Office, Open Government Licence v3 (ship-safe with the acknowledgement in the header of
`regions/common/gmt_observed.csv`; terms page checked 2026-11-23). Berkeley Earth (licence CC BY 4.0 per its data page; not re-checked here) would be an alternative source.

### Patterns: CMIP6 pattern scaling (`pattern_fit.rs`, pipeline step `climate_patterns`)

Answers open question 3. Per calendar month the local change of `t_min`, `t_max`, relative humidity,
vapour pressure, precipitation (total, on light days, on heavy days) per K of global warming, fitted for each
model and pooled over its scenarios, then averaged over the models; the spread across models is kept
for the observation and preview module (`PatternEnsemble::sd, min, max`).

Method (module header of `pattern_fit.rs`): baseline period 1985-2014; per model and scenario the box mean
of the daily fields is aggregated to monthly means per year; global warming `x(y)` is the model's own global
mean temperature minus its baseline mean; local change `d(y, m)` is absolute for temperatures and fractional
for the others; both are smoothed with a centred 21-year running mean; the sensitivity is the least-squares
slope through the origin pooled over the years of all the model's scenario runs (historical years counted
once). Precipitation is fitted so that the application reproduces the model: the heavy-day sensitivity `s_x`
is the fractional change per K of the mean of the three heaviest days of the month (an intensity, as the per-day
scaling of `pgw.rs` needs), the total monthly change `s_tot` is fitted too, and the light-day sensitivity follows by
closure, `s = (s_tot - f s_x) / (1 - f)`, with `f` the baseline share of the weighted precipitation `sum w P / sum P`
(`w = min(P / P_h, 1)` as in `pgw.rs`, `P_h` the 95th percentile of the model's baseline wet-day precipitation, mean over
the models stored as `heavy_day_mm`). Changes in wet-day frequency are therefore part of `s`. Vapour pressure
is computed from the models' relative humidity and the saturation vapour pressure of `t_min` and `t_max` (FAO-56
eq. 12, as in `pet.rs`) and stored for display and checks; the application holds the pattern's relative humidity (a
small negative change over land in CMIP6) and lets the vapour pressure follow (`ClimatePattern::apply`).

Output `data/processed/<catchment>/climate/patterns.csv`: one row per unit (`*` = default for all units), quantity
and month with mean, standard deviation, minimum, maximum across the models and their number; month 0 holds
the heavy-day threshold. The format has a unit column so that large catchments can get per-unit patterns
(fit the model cells nearest the unit); a catchment of a few 0.5 degree cells has one pattern.

Data sources, chosen by name in `regions/<country>/region.toml` `[climate_patterns] source`:

| Source | Content | Licence | Status |
| --- | --- | --- | --- |
| `isimip3b` | ISIMIP3b bias-adjusted (W5E5) CMIP6 daily `tasmin, tasmax, pr, hurs` for the box and global-mean `tas`, 5 models (GFDL-ESM4, IPSL-CM6A-LR, MPI-ESM1-2-HR, MRI-ESM2-0, UKESM1-0-LL), historical, SSP1-2.6, SSP3-7.0, SSP5-8.5, via the ISIMIP files API (`cutout_bbox`, `select_bbox` with `compute_mean`) | CC0 1.0 (DataCite rights field of the dataset record, read via the ISIMIP API 2026-11-23, in agreement with `docs/verification.md`) | downloader written and jobs submitted; the public job queue processed only a few jobs per hour on 2026-11-23, so the results below do not use it. Rerun `build_region.py --steps climate_patterns` after switching `source` to `isimip3b` to replace them. |
| `cmip6-pangeo` | CMIP6 raw daily output from the Pangeo Google Cloud archive (box and monthly global-mean `tas`), 4 models used (GFDL-ESM4, IPSL-CM6A-LR, MRI-ESM2-0, NorESM2-MM; run 1, `r1i1p1f1`), historical, SSP1-2.6 and SSP5-8.5 (no SSP3-7.0, no UKESM1-0-LL, whose Pangeo archive has no daily `tasmax`; ACCESS-CM2 was dropped because its archive splits SSP runs into stores that do not match) | CC BY 4.0 for every model used (WCRP-CMIP table CMIP6_source_id_licenses, read 2026-11-23: GFDL-ESM4, IPSL-CM6A-LR, MRI-ESM2-0, NorESM2-MM, ACCESS-CM2, MPI-ESM1-2-HR, UKESM1-0-LL; originally CC BY-SA 4.0 or, for IPSL, CC BY-NC-SA 4.0, relaxed 2021-2022). The `license` attribute of the archived zarr stores (`licences.json`) still has the old text for GFDL, MRI, NCC, CSIRO (BY-SA) and IPSL (BY-NC-SA); the table governs (docs/verification.md 7.2) | raw output stays offline by project policy; the coefficient table (a statistical summary, 12 x 9 numbers per model) may ship with attribution to the models (data citations) |

#### Result for the Ybbs catchment (`cmip6-pangeo`, 4 models, box 46.4-49.4 N, 13.45-16.45 E)

Multi-model mean per month, `patterns.csv` (sd across the models in brackets; fitted years 1961-2090, global warming
up to 3.2-5.0 K above 1985-2014):

| Month | t_min K/K | t_max K/K | RH %/K | P total %/K | P light %/K | P heavy %/K |
|---|---|---|---|---|---|---|
| Jan | 1.21 (0.48) | 1.13 (0.25) | -0.6 (0.4) | -0.5 (1.9) | -3.9 (1.4) | +4.6 (3.3) |
| Feb | 1.11 (0.60) | 1.09 (0.28) | -0.8 (0.8) | +1.1 (7.2) | -1.2 (8.4) | +4.2 (6.1) |
| Mar | 0.97 (0.47) | 1.11 (0.24) | -1.0 (0.7) | +3.3 (1.8) | +1.4 (2.6) | +5.7 (4.4) |
| Apr | 1.04 (0.34) | 1.30 (0.35) | -1.2 (0.5) | +0.5 (3.0) | -2.3 (4.7) | +2.8 (4.0) |
| May | 0.98 (0.19) | 1.31 (0.16) | -2.0 (0.9) | +0.5 (4.5) | -3.1 (9.7) | +2.9 (0.8) |
| Jun | 1.38 (0.07) | 1.66 (0.30) | -2.6 (1.5) | -0.8 (2.1) | -4.6 (2.6) | +2.1 (3.5) |
| Jul | 1.61 (0.29) | 1.79 (0.61) | -3.6 (3.1) | -1.8 (5.5) | -6.2 (4.3) | +1.7 (6.5) |
| Aug | 1.77 (0.23) | 2.03 (0.54) | -3.4 (2.9) | -5.4 (6.3) | -6.7 (6.7) | -4.5 (6.6) |
| Sep | 1.31 (0.19) | 1.53 (0.42) | -2.7 (2.1) | -1.1 (3.0) | -5.5 (3.0) | +1.8 (3.1) |
| Oct | 1.14 (0.19) | 1.38 (0.30) | -1.5 (1.1) | +0.4 (6.4) | -8.5 (8.6) | +5.9 (6.9) |
| Nov | 1.03 (0.27) | 1.18 (0.19) | -0.5 (0.8) | +3.7 (5.6) | -1.7 (6.9) | +8.5 (5.1) |
| Dec | 1.10 (0.30) | 1.10 (0.13) | -0.2 (0.7) | +5.9 (4.4) | +4.0 (5.7) | +8.1 (3.8) |

Annual mean temperature sensitivity 1.30 K per K of global warming (DJF 1.12, JJA 1.71); precipitation +2.2 %/K in
winter, -2.7 %/K in summer, +0.5 %/K annual; vapour pressure +6 to +9 %/K (Clausius-Clapeyron times local warming,
`e_a` column of the CLI output). The month-to-month noise of the precipitation sensitivities is large (the spread of
four models, one run each, is as large as the signal in most months): do not read single months. A smoother or larger
ensemble (all five ISIMIP3b models and further runs) is the planned improvement.

Check against ÖKS15 (Chimani et al. 2016, ÖKS15 Zusammenfassung für Entscheidungstragende, 13 EURO-CORDEX
simulations, median, Austria, against 1971-2000): annual mean temperature +1.3 K for 2021-2050 and +2.3 K for 2071-2100
under RCP4.5 (RCP8.5: +1.4 and +4.0 K); winter precipitation +11 % (RCP4.5, 2021-2050) and +23 % (RCP8.5, 2071-2100),
summer precipitation +0.5 % and -0.7 %. The game's global series for SSP2-4.5 (observed to 2025, FaIR after, `climate gmt`)
is 1.15 K (2021-2050) and 2.12 K (2071-2100) above 1971-2000; times the pattern's 1.30 K per K this gives +1.5 and +2.8 K,
about 15-20 % above the ÖKS15 RCP4.5 median (the CMIP6 SSP2-4.5 and the FaIR central parameters are warmer than the
CMIP5 RCP4.5 driven ÖKS15 ensemble). Winter precipitation (+2.2 %/K) undershoots ÖKS15 and the pattern's summer drying (-2.7 %/K)
is stronger than the ÖKS15 median, which shows no significant summer change.

The raw CMIP6 models are not bias-adjusted. Pattern scaling uses the change per K of global warming, which the
trend-preserving ISIMIP3b method keeps (Lange 2019); the heavy-day threshold and the relative humidity
level depend on the model bias but enter only as ratios.

Region data lives in `data/processed/<catchment>/climate/` (cut-outs in `data/raw/<source>/<catchment>/`),
the global temperature record in `regions/common/gmt_observed.csv`.

### Applying the warming: perturbed forcing package (experiments)

The game and the experiments perturb weather through one function, `climate_delta::perturb_day` (pattern per unit
closed on the record, conservation of the true precipitation across the gauge corrections, humidity, radiation,
wind), and the CO2 stomatal effect of `pet::co2_resistance_ratio`; the game applies the delta when it reads or
generates a day (`docs/modules/climate-game.md`), the test `sim/upstream-cli/tests/game_equivalence.rs` checks
that both give the same forcing. For experiments and checks (give `--params <calibrated params.txt>` for the
conservation across the gauge corrections; the closure on the record is the default):

```text
upstream-cli climate perturb --forcing <units>/forcing --out <new dir> --pattern patterns-monthly.csv \
    --params <params.txt> --delta-k 2
upstream-cli climate perturb --forcing <units>/forcing --out <new dir> --pattern patterns-monthly.csv \
    --params <params.txt> --game-year 2050 --obs regions/common/gmt_observed.csv --scenario <emissions csv>
upstream-cli climate gmt --obs regions/common/gmt_observed.csv --scenario <emissions csv> --until 2100
```

The first adds a constant warming `K` to every day of the record; the second turns every day of the record into
a day of the climate of the game year (`dT = T_game(2050) - T_hist(day's year)`, so early record years get a
larger delta); `gmt` prints observed, FaIR, `T_hist` and `T_game` per year. The package has the layout of
`forcing` output (`forcing.bin`, `dates.txt`, `forcing.json` with a `perturbation` entry). The heavy-day cap at the
Clausius-Clapeyron rate (`--limit-cc 1`) is off by default: the pattern sensitivities are per K of global warming,
local warming is 1.2-1.5 times larger.

### World emissions bookkeeping (`world_emissions.rs`)

The game sums the world's emissions per year and runs FaIR once per game year:

```rust
let mut ledger = EmissionsLedger::new(ScenarioTable::parse(&scenario_csv)?);   // baseline: history and an SSP
let home = ledger.add_source("home", 0.0013, 1.0);       // share of world emissions, game weight (region data)
let ai = ledger.add_source("neighbour", 0.002, 1.0);
let mut engine = ClimateEngine::new(Params::default(), ledger, start_year)?;  // runs the history to start_year - 1
// per game year:
engine.ledger_mut().set_index(home, year, summary.emissions_index);            // emissions relative to the baseline
engine.ledger_mut().set_index(ai, year, ai_index);
engine.advance()?;                                    // FaIR: one step, year -> state
engine.fill(&mut warming);                            // GlobalWarming of climate_delta.rs
let plume = engine.preview(&hypothetical_ledger, 2100)?;   // temperature path under another policy
```

World emissions of a gas in year `y` are `B(y) (1 + sum share_s weight_s (index_s(y) - 1))`; the aggregated
non-CO2/CH4/N2O forcing is the baseline's. The result is realistic and small for a small country (a complete
phase-out of a 0.2 % source changes the 2100 warming by 0.003 K, test `small_country_has_a_small_effect`), so the
design choice is between a game weight above 1 for the player (the game then deviates from reality, documented in the
UI) and the world's reaction to the player (AI countries copy pledges). Summits: `Pledge::target_index` of
`upstream-game` is a future index of the player's emissions; it enters the ledger only through the
`emissions_index` of the seasons that follow, averaged over each year; a summit changes the AI countries' indices
the same way (their model decides how much of a pledge they follow). Previews for the knowledge tree
(10-year plumes) use `preview` with a ledger copy and `params_with_ecs` for the climate-sensitivity spread. The
adapter is `sim/upstream-godot/src/climate_game.rs` (`climate-game.md`). Scenario tables are inputs:
`year,co2_gtco2,ch4_mt,n2o_mt,other_erf_wm2`; the repository's test extract is RCMIP v5.1.0 (files identical to v4.0.0, CC BY 4.0; tests only); the game's tables come from `climate-game.md`, "World emissions".

Scenario sources and licences (checked 2026-11-23, details in `docs/verification.md` 7.2): the shipped baseline is built by
`upstream-cli climate emissions` (`emissions_data.rs`) from RCMIP v4.0.0 (CC BY 4.0; the files are MD5-identical to v5.1.0, which is
labelled CC BY-SA 4.0) for the history to 2014 and the SSP markers and PRIMAP-hist v2.6.1 (CC BY 4.0; later versions are
non-commercial) for the world totals to 2023. The IIASA SSP Public Database was not used (its licence adapts CC BY 4.0 but limits
sharing to "parts" of the data). The derived tables are CC BY 4.0 with attribution and live in `data/processed/`, not in git.

### How to add a region

1. In `regions/<country>/region.toml` add `[climate_patterns]` with `source` (`isimip3b` once its queue allows, or
   `cmip6-pangeo`), `margin_deg` (the catchment box is widened by it: about 0.5 degree for the 0.5 degree ISIMIP grid,
   1.5 for the 1 degree CMIP6 grids) and optionally `baseline_years`, and `[emissions] iso3` (the share of the world's emissions is derived from the data; formerly `player_share`, the share of the world's
   greenhouse-gas emissions of the country, with source).
2. Run `uv run --project pipeline python -I pipeline/build_region.py regions/<country>/catchments/<name>.toml --steps climate_patterns`.
   It downloads the model runs for the catchment box (`data/raw/<source>/<catchment>/`), converts them
   (`export_climate_patterns.py`) and fits `data/processed/<catchment>/climate/patterns.csv` with
   `upstream-cli climate patterns`. A new data source is a new branch of `Catchment.climate_patterns` and a script that
   writes the same cut-out layout; the Rust code is unchanged. For a station-based country with a different
   record, nothing else changes: patterns need only the models, not the observations.
3. The global temperature record `regions/common/gmt_observed.csv` is shared (`hadcrut_download.py`).
4. The weather replay of the region applies `warmed_day` with the region's patterns; no region name, coordinate or
   fitted number appears in Rust.

## Climate response: components, closure, gauge correction, CO2, larger ensemble

Added after the attribution study of the Ybbs response (`docs/validation.md`, "climate response of the Ybbs").

- **Components** (`climate_delta::Components`, `ClimatePattern::apply_with`): temperature, precipitation, humidity mode
  (`Pattern`, `ConstantRelativeHumidity`, `FixedVapourPressure`), radiation, wind; `Components::ALL` is what the
  game uses. `ClimatePattern` has two new monthly fields, `solar_radiation_per_k` and `wind_per_k` (fractional change
  per K; pattern table quantities `solar_radiation` and `wind`, zero in tables that do not have them), and
  `precipitation_total_per_k` (the fitted monthly total). `climate perturb` selects them with `--components`,
  `--humidity`, `--flat-precipitation 1`, `--solar-per-k`, `--wind-per-k`.
- **Precipitation closure on the record** (`ClimatePattern::with_closure`, `heavy_share_of_record`): the light-day
  sensitivity is recomputed from the fitted monthly total and the heavy-day sensitivity with the heavy-day share
  `sum w P / sum P` of the record the pattern is applied to, `s = (s_tot - f s_x) / (1 - f)`. Fitting `s` with the
  models' share and applying it to a record with another share changed the totals by 2.5 times the fitted annual
  change (Ybbs). `climate perturb` closes on the record by default (`--closure model` restores the old behaviour).
  The game must compute the share per unit and month from the unit's weather record once (region data) and call
  `with_closure`; open item for the game wiring.
- **True precipitation across the snow-rain transition** (`Undercatch`, `Components::undercatch`): the land column's
  `snow_correction` and `rain_correction` differ (1.47 and 1.14 for the Ybbs), so warming a snow day into a rain day
  removed 22 % of its water. With the calibrated land parameters (`climate perturb --params`, or the four values
  `snow_correction`, `rain_correction`, `t_rain`, `t_snow` in the game) the measured precipitation of the warmed day is
  scaled by `factor(T_old) / factor(T_new)`, so the true precipitation changes only by the pattern. In the game this
  belongs in the same place as `warmed_day`.
- **CO2 and evaporative demand** (`pet::co2_resistance_ratio`, constants `CO2_REFERENCE_PPM` 300 and
  `CO2_SLOPE_PER_PPM` 2.4e-4, Yang et al. 2019): shared by the land-cover tiles and, for runs without land cover, by
  `basin --pet-co2 FILE` (series `year,ppm`) and `--pet-co2-ppm X`; with the land-cover layer use `--co2` and the new
  `--co2-ppm X` (hold a scenario concentration). The game takes the concentration from `fair.rs` (`GlobalState::co2_ppm`).
  `upstream-cli climate pet` tabulates monthly reference ET and its drivers of a forcing package (for example the
  per-K sensitivity of a perturbed package).
- **Larger ensemble**: `climate patterns-monthly --data DIR --daily patterns.csv --out patterns-monthly.csv` fits the
  same pattern scaling to monthly model output (`pattern_fit::monthly_run`) and merges it into a daily table
  (`PatternEnsemble::with_monthly`: temperatures, humidity, vapour pressure, total precipitation, radiation, wind from the
  monthly ensemble; heavy and light precipitation shifted by the change of the total so that their difference stays that
  of the daily models). Data: `pipeline/cmip6_pangeo_monthly.py` (Pangeo table Amon, one member per model family, 15
  models, historical, SSP2-4.5 and SSP5-8.5; the box is widened by 1 degree), enabled in `regions/<country>/region.toml`
  `[climate_patterns] monthly_ensemble = true` (the `climate_patterns` step then also writes
  `patterns-monthly.csv`; for a region whose `patterns.csv` exists run the two commands by hand). Ybbs result: precipitation
  +5.9 %/K in DJF, -3.8 %/K in JJA, +1.4 %/K annual mean over the months, temperature 1.40 K/K, solar radiation +1.9 %/K, wind
  -1.0 %/K (table in `docs/validation.md`). `climresp_experiments.py` uses `patterns-monthly.csv` when it exists.
- **Regional precipitation (EURO-CORDEX)**: `climate patterns-regional --data DIR --table patterns-monthly.csv --out
  patterns-monthly-cordex.csv [--regional-out FILE] [--balance driver|none]` fits regional climate model runs with the same
  definition as `patterns-monthly` (change per K of the driving global model's own global warming; baseline 1985-2014,
  21-year smoothing, slope through the origin on history plus scenario) and replaces **only the total precipitation
  sensitivity** of the table: temperatures, humidity, vapour pressure, radiation and wind stay with the CMIP6 patterns, the
  heavy and light sensitivities move by the change of the total (`PatternEnsemble::with_regional_precipitation`), so the
  intensification of the global table is kept. Input `DIR/<driver>__<rcm>__<member>/{historical,rcp*}.csv` with the columns
  `year,month,gmt_k,tas_k,pr_kgm2s` (box mean; `tas_k` may be empty), made by `pipeline/cordex_download.py` (ESGF; the
  box cut-out of EUR-11 monthly `pr`, `tas` of HIRHAM5, and the driving CMIP5 model's global mean `tas`) and
  `pipeline/cordex_convert.py` (box mean over the cells within `regional_margin_deg`, single missing months at the
  joint of the files filled, broken runs skipped). With `--balance driver` (default) the runs of one driving model are
  averaged first. Output format = the existing pattern table (same columns, `*` row, `models` column is the CMIP6 count),
  so the game reads it like `patterns-monthly.csv`. **Config switch**: `[climate_patterns] precipitation_source =
  "euro-cordex"` in `regions/<country>/region.toml` (default `"cmip6"`: nothing changes); the `climate_patterns` step then
  also writes `climate/patterns-monthly-cordex.csv` (and `patterns-cordex-regional.csv`, the regional ensemble itself), and
  a consumer that wants the regional precipitation reads that file instead of `patterns-monthly.csv`:
  `climresp_experiments.py --precipitation-source euro-cordex` does; the game package export (`export_climate`, now reads
  `climate/patterns.csv`) is not switched by this change and has to pick the file from the same config key. The CMIP6
  files are never changed. Region independence: the
  runs and the box come from the region's bounding box, the RCM list is in `cordex_download.py` (EUR-11 only: another
  domain needs its own run list and the CDS/ESGF facets); a region outside Europe sets `"cmip6"`.
  Ybbs result (5 driving models, 15 runs): precipitation JJA +0.9 %/K (CMIP6 -3.8), DJF +3.5 (CMIP6 +5.9), annual +2.6 (CMIP6
  +1.3); the experiment table gives Q -0.2 % (CMIP6 pattern -5.9 %) and MAM7 -0.9 % (-9.4 %) at +2 K with CO2. Runs, licences,
  comparison with ÖKS15 and caveats (winter signal below ÖKS15, CMIP5-driven RCP8.5 only, one run per pair): `docs/validation.md`
  ("regional-model precipitation"), `docs/verification.md` 7.4 (CORDEX: unrestricted per the Copernicus CDS catalogue,
  none used under non-commercial terms; CMIP5: unrestricted since 2020). The pattern table is a statistical summary and
  may ship with the CORDEX and CMIP5 acknowledgements (see the verification entry); the raw model output stays in
  `data/raw/euro-cordex/`.
- **Licences**: the WCRP-CMIP table of source licences (CMIP6_CVs, read 2026-11-23) lists CC BY 4.0 for 14 of the 15 models
  of the monthly ensemble and for the daily models (GFDL-ESM4, IPSL-CM6A-LR, MRI-ESM2-0, NorESM2-MM), and CC0 1.0 for
  GISS-E2-1-G; each was originally CC BY-SA 4.0 (IPSL: CC BY-NC-SA 4.0) and relaxed in 2021-2022. The `license` attribute of the
  archived zarr stores (`licences.json`) still carries the old text for some centres; the table governs (docs/verification.md
  7.2). Pattern tables derived from the models may ship with the model citations (attribution); the raw output stays offline
  by the project's policy.

Superseded numbers: the Ybbs result table above is the 4-model pattern with the old closure; the experiment table of the
new chain is in `docs/validation.md`.

## Open questions

1. Parameter set: one central set (current) or the calibrated 841-member ensemble with a member per
   difficulty setting? The medians of the ensemble give a slightly cool historical run.
2. (Decided, see "Historical baseline".) Observed global temperature (HadCRUT5) defines `T_hist`; FaIR only the change after the record.
3. (Decided, see "Patterns" and "Climate response".) CMIP6 multi-model pattern per month, now from 15 models, with
   the total precipitation optionally from EURO-CORDEX (`precipitation_source`). Open: wet-day frequency, per-unit patterns
   for large basins, the winter precipitation signal of the regional ensemble (+3.5 %/K, below ÖKS15), CMIP6-driven
   and RCP4.5 EURO-CORDEX runs, the ISIMIP3b fit (queue too slow).
4. Sub-annual forcing: annual steps are enough for seasonal turns; ENSO and volcanic years enter as
   the other-forcing input.
5. CH4 and N2O: replace the Leach 2021 lifetime scaling with the Thornhill 2021 chemistry if
   methane policy becomes a mechanic.
6. Emission accounting units: CO2 as GtCO2 per year (not GtC), CH4 Mt, N2O Mt N2O (not N2).
7. Data licence: the test extract is CC BY 4.0 (v4.0.0 record, identical files) and stays in tests. The game's baseline tables (RCMIP v4.0.0 and PRIMAP-hist v2.6.1) are
   CC BY 4.0 with attribution (`docs/verification.md` 7.2).
8. (Decided, see `climate-game.md`.) Game weight 25 for the player's emissions plus AI countries that follow summit pledges; the realistic effect is shown next to it.
