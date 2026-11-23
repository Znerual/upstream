# Weather generator (roadmap module 9)

Code: `sim/upstream-sim/src/weather/` (`calendar`, `numeric`, `params`, `fit`, `generator`, `change`,
`stats`, `tests`), CLI `sim/upstream-cli/src/weather_cmd.rs` and `weather_validate.rs` (one match arm
in `main.rs`; `basin` got a `--sim-out FILE` option). Decision and alternatives:
`docs/research/weather-generator.md`. Validation: `docs/validation.md`.

## What it does

After the last day of the forcing package, produces daily weather per unit in the package format
(`days x units x 6`: precipitation, t_min, t_max, vapour pressure, solar radiation, wind), season by
season, deterministic in a seed, continuing from the observed state.

## Model (equations and sources in `generator.rs` and `fit.rs` headers)

- Latent value per variable and unit: `x = alpha S + sqrt(1 - alpha^2) f`. `S` is a basin-wide slow
  part: two Ornstein-Uhlenbeck processes (20 days: weather regimes; 730 days: multi-year anomalies)
  correlated between variables; `f` is the fast part.
- Precipitation: censored Gaussian multi-site occurrence (Bardossy and Plate 1992; Wilks 1998), latent
  correlation from tetrachoric correlation of joint dry days, AR(1) persistence from consecutive
  dry days. Amount score `n = c zeta + sqrt(1 - c^2) omega` (`zeta` exceedance of the occurrence
  field, `omega` independent spatial field), amount quantile table to the 95th percentile and a
  generalised Pareto tail. `c` is fitted so that inter-unit correlation of daily precipitation matches.
- Other variables: normal scores of class-conditional quantile tables of the deviation from a smooth
  seasonal cycle (4 harmonics); six weather classes from basin-mean precipitation. Score
  `e = beta B + sqrt(1 - beta^2) eps`: basin factor `B` (AR(1), regression on yesterday's and today's
  class, correlated between variables) and local residual `eps` (spatially correlated). Gaussian
  copula keeps skewness and bounds (radiation is clamped to its tabulated range); constraints:
  t_max above t_min by at least the 0.5 % quantile of the range, vapour pressure at most saturation.
- Trend: the linear trend of the basin mean of t_min, t_max and vapour pressure is removed;
  the generator describes the climate of `reference_year` (end of training).
- Slow amplitudes `alpha`, long share `beta` and `c` are found by simulation so that the standard deviation
  across years of monthly and annual means and the inter-unit correlation match the training period.

## API

```rust
let params = fit(&TrainingData { first_day, units, values: &forcing }, &FitOptions::default())?;
let gen = Generator::new(params);                         // WeatherParams::to_text / from_text
let mut state = gen.from_history(last_day + 1, &tail_400_days, 0.7)?;   // WeatherState, Clone
let season = gen.generate_season(&mut state, 2024, Season::Winter, seed, &GenerateOptions {
    climate: Some(&climate_change),                       // ClimateChange: PgwPattern per unit + warming schedule
    conditioning: &[MonthConditioning { .. }],            // monthly z-scores per variable, e.g. from an emulator
})?;                                                      // Generated { first_day, days, units, values }
```

A season depends only on `(seed, year, season, state)`: shown seasons can be regenerated, previews
run on a clone of the state. The first season after the record is partial (generation starts the day
after the package ends). Winter of year Y is December Y-1 to February Y.

Climate change: `ClimateChange { patterns, warming_k: [(decimal year, K)], wet_day_change_per_k }`.
`warming_k` is global warming relative to the reference year (the climate layer supplies smoothed
`T_game - T_reference`); patterns are `pgw::PgwPattern` (one or one per unit). Temperature, humidity
and heavy-day intensity follow `pgw.rs`; the wet-day frequency moves the latent threshold. Needed
from the climate-layer integration: per-unit patterns and the warming series; nothing else.

## Commands

```sh
upstream-cli weather fit <forcing_dir> --out data/processed/<c>/weather [--train 1961-2023]
upstream-cli weather generate <forcing_dir> --params <c>/weather/params.txt --years 2024-2060 \
    --out DIR [--seed N] [--members N] [--warming-k K | --warming-per-decade K]
upstream-cli weather validate <forcing_dir> --out DIR --members 100 --units <units_dir> \
    --discharge <discharge.csv> --basin-args "<args of upstream-cli basin after the latitude>"
```

`generate` output is a forcing package (`forcing.bin`, `dates.txt`, `forcing.json`) that
`upstream-cli basin` reads. Generated packages are large (about 1 MB per 3 years for 38 units); generate
on demand and delete. The default training start is the year of `gridded_from` in `forcing.json`
(before it, precipitation and temperature are scaled reanalysis with a different drizzle bias).

## Use in the game

The game continues the campaign after the record with `generate_season`; see `climate-game.md` (state from the last 400
observed days, seed per game, previews from synthetic years). It generates without `ClimateChange` and perturbs the days
afterwards with `climate_delta::perturb_day` (the chain of the offline experiments: closure, conservation of the gauge
correction, humidity, radiation and wind); `ClimateChange` remains for experiments with a warming inside the generator.

## How to add a region

1. Build the region's forcing package with `upstream-cli forcing` (same format for every region).
2. `upstream-cli weather fit <forcing_dir> --out data/processed/<catchment>/weather`. Writes
   `params.txt` (all region-specific numbers) and `fit.json`. Nothing in Rust names a region.
3. Run `weather validate` on a split (train first part, test the rest) and read the report; check
   inter-unit correlation, wet-day spells, extremes and the flow statistics.
4. Provide per-unit `PgwPattern`s from the climate layer for warming.
5. Limits: cost grows with `(5 x units)^2` per month (38 units: params 8 MB, fit 13 s; above roughly 150 units fit
   sub-basins separately); training needs at least three years and, for good tails, 30.

## Tests

`cargo test -p upstream-sim weather`: normal CDF and quantile against reference values, bivariate normal
against Sheppard's closed form, tetrachoric round trip, GPD fit recovery, Gumbel return level, calendar;
end to end on a synthetic region: non-negative precipitation, t_max above t_min, humidity at most 100 %,
wet-day frequency and monthly means reproduced, determinism, season independence of previews, continuity
with the observed state, text round trip, zero warming is the identity, warming and conditioning act.

## Known limits

- Wet days are slightly too cool and the persistence of temperature anomalies slightly too weak at the
  chosen `class_lag_weight` 0.5 (see validation).
- Slow components target the variance of monthly and annual means; annual precipitation has almost no
  multi-year memory in this record, so the fitted long share of precipitation is zero.
- No circulation change, no ENSO or volcanic years, no change of variance with warming.
