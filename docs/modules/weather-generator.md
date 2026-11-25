# Weather generator (roadmap module 9)

Code: `sim/upstream-sim/src/weather/` (`calendar`, `numeric`, `params`, `fit`, `pairs`, `generator`, `change`,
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
  class, correlated between variables) and local residual `eps` (spatially correlated; "Residual field" below). Gaussian
  copula keeps skewness and bounds (radiation is clamped to its tabulated range); constraints:
  t_max above t_min by at least the 0.5 % quantile of the range, vapour pressure at most saturation.
- Trend: the linear trend of the basin mean of t_min, t_max and vapour pressure is removed;
  the generator describes the climate of `reference_year` (end of training).
- Slow amplitudes `alpha`, long share `beta` and `c` are found by simulation so that the standard deviation
  across years of monthly and annual means and the inter-unit correlation match the training period.

### Residual field

The residual `eps` of every unit and variable is AR(1) with a coefficient pooled over the units per month and
variable; its innovations are drawn from the residual correlation `C` (`5 x units` elements) scaled to keep the
lag-0 correlation (`C_ij (1 - phi_i phi_j)`). `C` is the sample correlation of the training residuals in the
month's window, regularised because the country network has more elements (4,545) than training days per window:

- with unit positions (centroids from `<forcing>/../labels.bin`, which every forcing package built by the pipeline
  has), `C` is tapered: multiplied element by element by the Gaspari-Cohn function (Gaspari and Cohn 1999, eq. 4.10)
  of the distance between the two units over a half-width `c` (`--taper-km`, default 150 km; correlations vanish
  beyond 300 km). The product of a positive semi-definite sample matrix with a positive definite taper is positive
  semi-definite, and the correlations of close units are kept (covariance tapering, Furrer and Bengtsson 2007;
  the localisation of ensemble data assimilation, Houtekamer and Mitchell 2001);
- without positions, `C` is shrunk towards its block average per pair of variables, `(1 - s) C + s B`: `s` is 0
  where the sample matrix is regular and 0.05 (`SINGULAR_SHRINK`) where it is singular.

Until 2026-11-25 every fit shrank by 0.05. The shrinkage acts as a nugget: it lowers the correlation of
neighbouring units' residuals by about 0.05 (0.94 to 0.89 on a cut-out of 200 country units). The persistent shared
parts (basin factor, slow components) carry little of the day-to-day changes, so the neighbour correlation of the
changes follows the residual correlation: it was 0.84 to 0.96 on the country network against 0.98 to 0.99 observed,
and is 0.96 to 0.99 with the taper (validation entry 2026-11-25-08, "neighbour correlation of the weather
generator"). The AR(1) structure itself was checked and is not the cause: per unit the lag-1 coefficients equal the
pooled one and the observed cross-lag correlations equal `phi rho`. A remainder of about 0.01 (Greimpersdorf) comes
from the class-conditional tables: the gap is larger on days when the weather class changes.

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
upstream-cli weather fit <forcing_dir> --out data/processed/<c>/weather [--train 1961-2023] [--threads N] [--gpu] \
    [--taper-km 150 | --no-taper 1]
upstream-cli weather generate <forcing_dir> --params <c>/weather/generator.bin --years 2024-2060 \
    --out DIR [--seed N] [--members N] [--warming-k K | --warming-per-decade K]
upstream-cli weather validate <forcing_dir> --out DIR --members 100 --units <units_dir> \
    --discharge <discharge.csv> --basin-args "<args of upstream-cli basin after the latitude>"
```

`weather validate` takes the same taper options, `--shrink S` (the shrinkage without positions) and
`--unit-subset FILE` (one unit index per line: fit and check a cut-out of a large package).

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
   `generator.bin` (all region-specific numbers, compact binary form; `--text 1` also writes the text `params.txt`)
   and `fit.json`. Nothing in Rust names a region.
3. Run `weather validate` on a split (train first part, test the rest) and read the report; check
   inter-unit correlation, wet-day spells, extremes and the flow statistics.
4. Provide per-unit `PgwPattern`s from the climate layer for warming.
5. Limits: the full parameters grow with `(5 x units)^2` per month (38 units: 8 MB of `params.txt`; 1,216 units:
   5.6 GB of text, 994 MB as `generator.bin` with full factors); large regions store the residual field in low-rank
   form ("Storage" below; the country: `--residual-rank 800`, 241 MB). Fit cost and threads in "Fit cost" below.
   Training needs at least three years and, for good tails, 30.

## Storage

`weather fit` writes `generator.bin` (`weather::binary`): little-endian sections after a versioned header
(`UPWTHGEN`, format 1) and an FNV-1a 64 checksum at the end, holding only what the generator uses. The small parameter
fields are f64 (fields of more than 4 million values, the quantile tables of a large region, f32: the text form keeps
single precision anyway). The correlation matrices are not stored; per month the factors of the three Gaussian fields
are (`weather::factor::FieldFactor`): the occurrence and amount fields (`units` elements) and the residual field of the
other variables (`5 x units`). A factor is either the lower Cholesky factor as its packed triangle, or for the residual
field one of two reduced forms:

- low rank: `Sigma ~ W W^T + diag(d^2)`, `W` the `K` leading eigen-components (randomised subspace iteration on products
  with the Cholesky factor, Halko, Martinsson and Tropp 2011) and the nugget `d` keeping every variance; innovations
  `W x + d z` (`--residual-rank K`);
- nearest neighbours (Vecchia 1988): element `i` drawn given its `M` most correlated earlier elements, with weights from
  the form's own covariance so that variances and neighbour covariances are exact (`--residual-neighbours M`).

Factors are f64 when all of them have at most 4 million values (small regions keep the exact factors and the weather of
`params.txt`), else f32. The `n` deviates of a field are the same in every form; the `K` extra deviates of the low-rank
form come from a separate position of the random stream, so forms can be compared realisation by realisation (common
random numbers) and a full-form generator gives the weather of before. `weather compact` converts a file or a
`params.txt` into another form; `weather generate` and the game read either form or the text.

Validation on the country network (2026-11-24, `weather validate --residual-ranks ... --residual-neighbours ...`,
validation entry 2026-11-24-17): rank 200 is the smallest form whose 86 statistics stay within the tolerance (a
significant shift of at most a tenth of the larger of the realisation spread and the full generator's error against the
held-out observations); it moves only the correlation of neighbouring units' day-to-day changes (by at most 0.004 in the mean over the pairs and
0.023 in the lowest pair, against a gap of 0.07 to 0.21 between the full generator and the observations). Ranks
50 and 100 and the neighbour form with 20 neighbours fail on these neighbour correlations.

| Country (1,216 units) | File | Load (game and CLI) | s per simulated year |
|---|---:|---:|---:|
| `params.txt` (before) | 5.6 GB | parsing plus 12 Cholesky factorisations of 6,080 x 6,080, above 7 GB of memory | 0.143 |
| `generator.bin`, full factors | 994 MB | 3.0 s, 3.5 GB in memory | 0.143 |
| `generator.bin`, rank 200 (recommended) | 165 MB | 0.44 s, 0.64 GB peak | 0.062 |

With the tapered residual field (2026-11-25, "Residual field" above) the field is less compressible: on the
909-unit network rank 400 fails the same tolerance on the neighbour correlations and rank 800 (241 MB) is the
smallest passing form; the country configuration uses it (validation entry 2026-11-25-08).

Of the 165 MB, 71 MB are the occurrence and amount factors (full, f32) and 30 MB the quantile tables; reducing the two
precipitation fields as well is the next step if the package must shrink further (not validated yet).

## Fit cost

`weather fit --threads N` (default `RAYON_NUM_THREADS`, else all cores but one) runs the fit on a rayon pool.
The parameters do not depend on the thread count: every stage keeps the summation order of the serial code
(parallel over months, units, unit pairs and matrix rows; tiled kernels with in-order accumulators; random
deviates from fixed positions of the SplitMix64 stream), so `params.txt` is byte-identical and the
full-precision `params_digest` in `fit.json` equal to the serial fit (checked on Greimpersdorf with 1, 4 and
10 threads and on 100-, 300- and 600-unit cut-outs of the country forcing; test
`the_fit_does_not_depend_on_the_number_of_threads`).

Where the time goes (serial profile, 300 country units, 742 s): 93 % in the 16 calibration probes (60 to
120 simulated years each), which rebuilt the generator every time (12 Cholesky factors of the
`5 units` residual field, growing with `units^3`) and then generated with one dense lower-triangular product
per day (memory bound); the rest in the pair statistics (tetrachoric correlations, amount correlations), the
Jacobi clipping of the 24 unit-by-unit matrices (`units^3`) and the residual covariance. The parallel fit
factorises the residual field once (alongside the clipping), generates in blocks of up to 32 days with one
register-tiled product per block, runs independent probes concurrently, and keeps only the basin means and a
dozen site series of each probe. The pair stages are plain-array functions in `weather/pairs.rs`
(replaceable by other backends).

Wall time, 1961-2023 training, release build, Intel Core Ultra 7 265H shared with other jobs (load average
15 to 30 on 16 cores during the measurements, so times vary by about 20 %):

| Units | Serial fit (before) | Parallel fit, 10 threads | Peak memory (parallel) |
|---|---|---|---|
| 38 (Greimpersdorf) | 11 to 15 s | 7 s (1 thread: 14 to 17 s; 4 threads: 7 s) | 0.13 GB |
| 100 (country cut-out) | 64 to 74 s | 31 s | 0.3 GB |
| 300 (country cut-out) | 742 to 866 s | 90 s | 1.1 GB |
| 600 (country cut-out) | 3,039 s | 267 s | 2.9 GB |
| 1,216 (Austria) | about 5 h extrapolated (a serial run had not finished after 6.5 h) | 26 min (1,578 s, plus 37 s to read and write) | 9.6 GB |

In the full-country run the stages took: statistics up to the pair kernels 57 s; quantile tables and
residual covariance 373 s, sharing the threads with the eigenvalue clipping, which started with them and
ended 150 s after them (523 s; the residual factor was computed in that time); slow calibration 618 s (three
rounds of two concurrent 120-year probes); coupling search 378 s. The Jacobi clipping (serial per matrix,
24 matrices of 1,216 x 1,216) and the probes are now the largest parts.

### Pair statistics on the GPU

`weather fit --gpu [--gpu-adapter nvidia|intel|amd|INDEX]` (also `weather validate`) computes the pair
statistics (dry-day co-occurrence, tetrachoric and amount correlations, residual cross products) with
`wgpu` compute shaders (crate `upstream-gpu`; Vulkan, Metal or DX12, no vendor toolkit); `weather gpus`
lists the adapters. Without a usable adapter the fit runs on the CPU. The kernels work in f32 with
compensated sums, so the parameters are not bit-identical to the CPU fit; the tolerance
(`upstream_gpu::compare`, checked by `cargo test -p upstream-gpu` on every GPU present) is 1e-5 on
`p_corr`, `amount_corr` and `other_ceps`, 1e-3 on `alpha`, `beta` and `amount_coupling`, and every
other parameter identical. Runs on the same GPU and driver are bit-identical. Compare two parameter files
with `cargo run --release -p upstream-gpu --example compare_params -- A/params.txt B/params.txt`.
On the country network (1,216 units, 10 threads, NVIDIA laptop GPU) the GPU cut the pair stages from
122 s to 26 s, but the fit took 576 s against 474 s on the CPU alone in a run right after it: the Jacobi
clipping, which runs alongside the pair stages, and the calibration probes set the time; the parameters
were within the tolerance (largest correlation difference 1.2e-6, `alpha` and `beta` 3e-8). For the fit as
it is, `--gpu` does not pay off; it is there for regions where the pair stages dominate and as the base for
further GPU work.
Background, options and measurements: `docs/research/gpu-compute.md`.

The serial extrapolation to 1,216 units uses the 600-unit profile: statistics 313 s (growing with
`units^2` to `units^3`), 16 x 12 serial Cholesky factors of the `5 units` residual field about 960 s
(`units^3`, x 8.4) and generation about 1,760 s (`units^2`, x 4.1), together about 16,000 to 18,000 s. `params.txt` of the country is 5.6 GB, almost all of it `other_ceps`.

## Finer networks (change factors)

The fit grows with the square of the units in memory and about their cube in time (table above): the 5 km network of
the country (4,776 units, `docs/modules/country.md`, "Unit size") would need about 100 GB and a day. A finer network of
the same domain therefore takes the generator of the coarser one and maps its days onto its own units by the
change-factor (delta) method (Fowler, Blenkinsop and Tebaldi 2007, International Journal of Climatology 27, 1547-1578,
section 3.1; Hay, Wilby and Leavesley 2000, Journal of the American Water Resources Association 36, 387-397;
`upstream_sim::weather::downscale`):

- every fine unit has a parent, the coarse unit that holds most of its 200 m cells (`parents_by_overlap`);
- per calendar month a factor carries the parent's weather to the fine unit's observed climate over the generator's
  training years: the ratio of the monthly means for precipitation, vapour pressure, solar radiation and wind
  (`x = f x_parent`), the difference for the minimum and maximum temperature (`x = x_parent + f`; the minimum is kept
  at or below the maximum);
- the generator starts from the end of the record with the history carried back to the parents (each fine unit through
  its factor, weighted by its cells).

`upstream-cli weather downscale <fine forcing> --labels <fine labels.bin> --parent-forcing <coarse forcing>
--parent-labels <coarse labels.bin> --out weather/downscale.csv` writes the table; `build_country.py` runs it in the
step `weather` when the country table sets `[weather] downscale_from` (the coarse network's folder, whose
`weather/generator.bin` is linked); `export_climate` puts it into the package as `climate/weather_downscale.csv`, and
the game generates on the parents and carries every season and preview year to the package's units
(`time.rs`, `Continuation::with_downscale`). The fine units of one parent keep their own monthly means but share the
parent's day-to-day weather: the variability between them inside a 10 km unit is what the method leaves out (checked
in the validation entry of the 5 km network). The rank of the coarse generator's residual field stands as chosen by
its storage validation.

## Tests

`cargo test -p upstream-sim weather`: normal CDF and quantile against reference values, bivariate normal
against Sheppard's closed form, tetrachoric round trip, GPD fit recovery, Gumbel return level, calendar;
end to end on a synthetic region: non-negative precipitation, t_max above t_min, humidity at most 100 %,
wet-day frequency and monthly means reproduced, determinism, season independence of previews, continuity
with the observed state, text round trip, zero warming is the identity, warming and conditioning act;
storage: the binary form reproduces the generator (bit for bit for small regions) and every form round-trips,
damage and truncation are detected, the low-rank form keeps the variances and the leading covariance, the
neighbour form keeps the variances and neighbour covariances and is exact with all earlier elements, batched and
single products agree; the Gaspari-Cohn function is continuous, 0 beyond `2 c` and positive definite on scattered
points, and the taper keeps the residual correlation of close units and removes that of units 1000 km apart; unit
positions are the centroids of the unit raster (`upstream-cli`, `weather_cmd`).

## Known limits

- Wet days are slightly too cool and the persistence of temperature anomalies slightly too weak at the
  chosen `class_lag_weight` 0.5 (see validation).
- Slow components target the variance of monthly and annual means; annual precipitation has almost no
  multi-year memory in this record, so the fitted long share of precipitation is zero.
- No circulation change, no ENSO or volcanic years, no change of variance with warming.
- The tapered residual field has no correlation beyond 300 km, so the small negative residual correlations of
  distant units across the Alps are lost: the lowest site correlations of the country are slightly too high (wind,
  10th percentile of the pairs 0.29 against 0.21).
