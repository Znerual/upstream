# 2026-11-25: Neighbour correlation of the weather generator: tapered residual field

Branch `sim/quality-weather-glacier`. The compact-storage validation (entry 2026-11-24-17) showed that the day-to-day
changes of t_min, t_max, vapour pressure, radiation and wind at neighbouring units correlate at 0.98 to 0.99 in the
observations but at 0.77 to 0.92 in the generator. Task: find the cause in the fit or the generator, fix it with a
published multi-site formulation, keep the other statistics within tolerance.

**Diagnosis.** The score of these variables is `e = beta B + sqrt(1 - beta^2) eps` with a basin factor `B` and a
residual `eps` that is AR(1) per unit with a coefficient `phi` pooled per month and variable, driven by innovations
with the residual correlation `C`. The basin factor and the slow components are persistent and shared, so they carry
much of the lag-0 variance but little of the day-to-day changes: the neighbour correlation of the changes is governed
by `C`, that of the daily values mostly by the shared parts. A loss in `C` therefore shows up almost undamped in the
day-to-day correlation and hardly in the lag-0 one. Checks on Greimpersdorf (38 units) and a cut-out of the 200 country units around
the centroid of the network, latent values of the observations and of the fitted generator:

- the AR(1) structure is not the cause: per unit the lag-1 coefficients equal the pooled one, the
  observed cross-lag correlations of neighbours equal `phi rho`, and the residual correlation of the day-to-day changes
  is the lag-0 one;
- the regularisation of `C` is: every fit shrank `C` by 0.05 towards the block average per pair of variables
  (`FitOptions::shrink`), a nugget on every element. It lowered the stored residual correlation of neighbours from
  0.936 to 0.889 on the cut-out, exactly the lag-0 loss that the day-to-day correlation amplifies. The shrinkage was
  needed only because the country field (5 x 909 = 4,545 elements) has more elements than training days per monthly
  window, so its sample matrix is singular;
- a smaller remainder (about 0.01 on Greimpersdorf) comes from the class-conditional quantile tables: on days when
  the weather class changes, the neighbour correlation of the day-to-day changes is 0.014 below the observed one,
  on other days 0.008.

**Fix** (`weather/fit.rs`, stage 3c; `docs/modules/weather-generator.md`, "Residual field"): covariance tapering.
With the unit centroids (from `<forcing>/../labels.bin`, present in every pipeline-built package) `C` is multiplied
element by element by the Gaspari-Cohn function (Gaspari and Cohn 1999, QJRMS 125, 723-757, eq. 4.10) of the distance
over a half-width of 150 km (zero beyond 300 km). The Schur product with a positive definite taper keeps the matrix
positive semi-definite and leaves close pairs almost untouched (Furrer and Bengtsson 2007, J. Multivariate Analysis
98, 227-255; localisation as in Houtekamer and Mitchell 2001, MWR 129, 123-137). The shrinkage default is now 0; it
stays at 0.05 only for a singular field without positions. Options `--taper-km C`, `--no-taper 1` (fit and validate),
`--shrink S` and `--unit-subset FILE` (validate).

**Half-width.** Cut-out of 200 units, fit 1961-1999, check 2000-2023, 20 realisations; neighbour correlation of the
day-to-day changes (mean over the neighbour pairs, synthetic median):

| | Observed | Shrink 0.05 (before) | Shrink 0 | Taper 75 km | Taper 150 km | Taper 300 km |
|---|---:|---:|---:|---:|---:|---:|
| t_min | 0.978 | 0.953 | 0.968 | 0.961 | 0.966 | 0.968 |
| t_max | 0.989 | 0.973 | 0.984 | 0.979 | 0.983 | 0.984 |
| vapour pressure | 0.993 | 0.979 | 0.987 | 0.983 | 0.986 | 0.986 |
| radiation | 0.997 | 0.988 | 0.995 | 0.991 | 0.994 | 0.995 |
| wind | 0.983 | 0.954 | 0.971 | 0.963 | 0.969 | 0.970 |
| sites, daily wind, mean | 0.716 | 0.658 | 0.659 | 0.690 | 0.680 | 0.666 |

The cut-out's field (1,000 elements) is still regular, so shrink 0 is possible there and the taper loses little
against it. On the whole country network (909 units, 20 realisations, 4 threads, 8 to 9 minutes and 5.4 GB per run)
shrink 0 is not possible; there 150 km is clearly better than 300 km (the wider taper keeps more of the sampling noise
of the singular matrix):

| Neighbour correlation of day-to-day changes, mean (minimum) | Observed | Before (shrink 0.05) | Taper 150 km | Taper 300 km |
|---|---:|---:|---:|---:|
| t_min | 0.980 (0.849) | 0.849 (0.749) | **0.971** (0.837) | 0.911 (0.788) |
| t_max | 0.990 (0.954) | 0.900 (0.847) | **0.983** (0.940) | 0.946 (0.897) |
| vapour pressure | 0.993 (0.960) | 0.948 (0.886) | **0.984** (0.917) | 0.971 (0.906) |
| radiation | 0.996 (0.985) | 0.964 (0.937) | **0.991** (0.969) | 0.987 (0.969) |
| wind | 0.977 (0.781) | 0.838 (0.643) | **0.963** (0.782) | 0.912 (0.729) |

Site correlations of the daily values (all unit pairs) move towards the observations in the mean (t_min 0.923 to
0.935, observed 0.941; wind 0.437 to 0.492, observed 0.511); the 10th percentile and minimum of the pairs now lie
slightly above the observed ones (t_min 0.897 against 0.887, wind 0.290 against 0.210): the taper cannot represent the
small negative residual correlations of distant units across the Alps.

**Greimpersdorf** (38 units, fit 1961-1999, check 2000-2023, 100 realisations; before = `--no-taper 1 --shrink
0.05`): neighbour day-to-day correlation t_min 0.969 to 0.973 (observed 0.984), t_max 0.982 to 0.986 (0.992), vapour
pressure 0.991 to 0.992 (0.997), radiation 0.996 to 0.997 (0.998), wind 0.979 to 0.982 (0.991). The basin is smaller
than the taper's half-width, so the gain is that of the removed shrinkage; the remainder is the class-table effect
above.

**Other statistics.** Precipitation is identical (its fields are not touched). Tolerance as in entry 2026-11-24-17:
shift of the synthetic median over the larger of the realisation range (5-95 %) and the error against the held-out
observations, at most 0.1. Apart from the site and neighbour correlations that the fix is meant to move, every scalar
statistic stays within it on Greimpersdorf (largest 0.01). On the country three exceed it, by small absolute amounts
and slightly away from the observations: lag-1 autocorrelation of the t_max anomaly 0.787 to 0.780 (observed 0.814,
0.26 of the scale), correlation of t_min and t_max 0.938 to 0.936 (0.947, 0.22), of t_max and radiation 0.761 to
0.758 (0.779, 0.16); with 20 realisations the range is narrow, and the report gives no per-realisation values for a
significance test. A plausible cause: with more spatially coherent residuals, the fast residual weighs more in the
basin mean, whose persistence is lower than that of the basin factor. Monthly statistics (means, standard deviations, day-to-day standard deviations): mean
absolute error of the synthetic median against the held-out years unchanged on Greimpersdorf (for example t_max 0.683
and 0.684 K) and equal or smaller on the country (t_min 0.392 to 0.369 K, radiation day-to-day 0.214 to 0.179 MJ m-2,
t_max mean 0.659 to 0.669 K).

**Storage.** The tapered field is less compressible: on the country network (909 units, 20 realisations, same test as
entry 2026-11-24-17: a form passes when no statistic shifts significantly by more than 0.1 of the scale against the
full form):

| Form of the residual field | File MB | s per simulated year (4 threads) | Significant `\|d\|` > 0.1 | Largest `\|d\|` | Passes |
|---|---:|---:|---:|---|---|
| full Cholesky factor | 562.3 | 0.16 to 0.21 | - | - | reference |
| rank 200 | 110.3 | 0.083 | 10 of 86 | 4.15 (neighbour t_max, minimum) | no |
| rank 400 (configured before) | 153.9 | 0.131 | 6 of 86 | 0.58 (neighbour t_max, mean) | no |
| rank 600 | 197.5 | 0.164 | 2 of 86 | 0.18 (neighbour radiation, mean) | no |
| **rank 800** | **241.1** | **0.199** | **0 of 86** | **0.11** (neighbour wind, minimum; not significant) | **yes** |
| rank 1200 | 328.4 | 0.311 | 0 of 86 | 0.07 | yes |
| 20 neighbours (Vecchia) | 75.3 | 0.071 | 23 of 86 | 47 (neighbour radiation, mean) | no |

Even rank 400 keeps most of the gain (neighbour day-to-day t_min 0.967 against 0.972 full, 0.849 before), but rank 800
is the smallest form within the tolerance; `regions/austria/country.toml` now sets `residual_rank = 800` (241 MB
instead of 224 MB before for rank 400 of the old field). Everything else is unchanged in every low-rank form.

**Refit.** The stored generators are not refitted on this branch. The country `generator.bin` is refitted by the
Austria-package build: remove `generator.bin` and `params.txt` from `data/processed/austria/weather/` (the step skips
a folder holding either; `--force` also works) and run
`uv run --project pipeline python -I pipeline/build_country.py regions/austria/country.toml --steps weather` (equivalent:
`target/release/upstream-cli weather fit data/processed/austria/units-50/forcing --out data/processed/austria/weather
--residual-rank 800`), then the package export. The catchment generators likewise with `build_region.py
regions/austria/catchments/<name>.toml --steps weather,display` after removing the same two files from
`data/processed/<name>/weather/`.
