# Climate layer (roadmap module 7)

Modules in `sim/upstream-sim/src/`: `fair.rs` (FaIR simple climate model), `pgw.rs`
(pseudo-global-warming deltas), `pattern_fit.rs` (CMIP6 pattern scaling coefficients),
`climate_delta.rs` (the warming signal of the game: patterns, global temperature, the delta
function), `world_emissions.rs` (world emissions bookkeeping and the yearly run). Command line:
`upstream-cli climate patterns|gmt|perturb` (`sim/upstream-cli/src/climate_cmd.rs`). Pipeline step
`climate_patterns`. Part 2 (integration) is described from "Integration of the layer" on. Not yet done in
module 7: land-use kernels, ENSO and AMOC.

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
concentrations for checks. The Zenodo record gives the licence as CC BY-SA 4.0: attribution is in the
file header, and the file stays under CC BY-SA 4.0 (share-alike applies to the adapted data file, not
to the game code, which only reads it in tests; if the file is ever shipped inside a game build,
revisit). The upstream sources (CEDS, GCP, PRIMAP, Meinshausen et al. 2020) have their own terms,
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

## Open questions

1. Parameter set: one central set (current) or the calibrated 841-member ensemble with a member per
   difficulty setting? The medians of the ensemble give a slightly cool historical run.
2. Past years: use observed or FaIR temperature for `T_hist`? Observed global series (HadCRUT5,
   Berkeley Earth) avoids model error in `dT` for the record; FaIR only for future minus now.
3. Patterns: source and fit for CMIP6 (which models, which scenarios, per month, `t_min` and `t_max`
   separately, precipitation sign and wet-day frequency).
4. Sub-annual forcing: annual steps are enough for seasonal turns; ENSO and volcanic years enter as
   the other-forcing input.
5. CH4 and N2O: replace the Leach 2021 lifetime scaling with the Thornhill 2021 chemistry if
   methane policy becomes a mechanic.
6. Emission accounting units: CO2 as GtCO2 per year (not GtC), CH4 Mt, N2O Mt N2O (not N2).
7. Data licence: the bundled RCMIP extract is CC BY-SA 4.0; decide whether to regenerate a
   fully permissive extract from Global Carbon Budget (CC BY 4.0) and CEDS.
