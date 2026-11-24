# 2026-11-24: compact storage of the weather generator: binary format, low-rank and neighbour forms of the residual field on the country network


Branch `sim/weather-params-compact`. The trained generator is stored in a compact binary file (`generator.bin`,
`upstream_sim::weather::binary`) with only what the generator uses: the small parameter fields and, per month, the
factors of the occurrence, amount and residual fields (no correlation matrices; Cholesky factors as packed triangles).
Three forms of the residual field of the other variables (`5 x units` elements) were compared with the full Cholesky
factor: the `K` leading components plus a nugget that keeps every variance (low rank), and the nearest-neighbour
(Vecchia) form with 20 neighbours per element. Details and formulas: `docs/modules/weather-generator.md`, "Storage".

**Test.** `upstream-cli weather validate <country forcing> --members 30 --threads 10 --residual-ranks 50,100,200,400,800
--residual-neighbours 20`: country network (1,216 units), trained on 1961-1999, 30 realisations of 2000-2023 per form.
The realisations of every form use the same random numbers except those of the residual field (common random
numbers), so precipitation is identical in all forms (marked `=` in the report) and the differences of the other
statistics come from the residual field. For each of 86 statistics (monthly ones grouped): `d` = mean difference to the
full form over the realisations / scale, scale = larger of the full form's 5-95 % range over the realisations and its
error against the held-out observations. A form passes when no statistic has a significant (|t| >= 2) `|d|` above
0.1. New statistics for this test: correlation between neighbouring units (for 48 units the unit with the most
correlated daily precipitation in the training years) of daily precipitation, wet-day occurrence and day-to-day changes
of t_min, t_max, vapour pressure, radiation and wind (`corr_near_*`); site correlations of vapour pressure and wind and
their 10th percentile; occurrence and amount correlations between sites; the share of units wet per day (mean, sd,
days with 90 % wet, days with fewer than 10 % wet).

| Form of the residual field | File MB | s per simulated year (one realisation, 10 threads) | Significant `\|d\|` > 0.1 | Largest `\|d\|` | Passes |
|---|---:|---:|---:|---|---|
| full Cholesky factor | 994.1 | 0.143 | - | - | reference |
| rank 50 + nugget (65 % of the residual variance in the components) | 121.6 | 0.046 | 10 of 86 | 0.49 (neighbour correlation of radiation, minimum) | no |
| rank 100 (69 %) | 136.2 | 0.051 | 5 of 86 | 0.29 (neighbour correlation of t_min, minimum) | no |
| **rank 200 (72 %)** | **165.4** | **0.062** | **0 of 86** | **0.09** (neighbour correlation of t_min, minimum) | **yes** |
| rank 400 (74 %) | 223.8 | 0.090 | 0 of 86 | 0.05 | yes |
| rank 800 (77 %) | 340.5 | 0.141 | 0 of 86 | 0.10 | yes |
| 20 neighbours (Vecchia) | 118.7 | 0.053 | 29 of 86 | 3.92 (neighbour correlation of radiation, minimum) | no |

The statistics that the reduced forms move are the correlations of neighbouring units (medians over the realisations):

| Statistic | Observed 2000-2023 | Full | Rank 50 | Rank 100 | Rank 200 | Rank 400 | 20 neighbours |
|---|---:|---:|---:|---:|---:|---:|---:|
| neighbours, day-to-day t_min, mean | 0.985 | 0.779 | 0.734 | 0.759 | 0.776 | 0.786 | 0.732 |
| neighbours, day-to-day t_max, mean | 0.992 | 0.852 | 0.821 | 0.838 | 0.849 | 0.855 | 0.740 |
| neighbours, day-to-day vapour pressure, mean | 0.994 | 0.918 | 0.895 | 0.907 | 0.914 | 0.919 | 0.788 |
| neighbours, day-to-day radiation, minimum | 0.982 | 0.885 | 0.837 | 0.874 | 0.882 | 0.886 | 0.504 |
| neighbours, day-to-day wind, mean | 0.982 | 0.771 | 0.728 | 0.754 | 0.768 | 0.776 | 0.578 |
| sites, daily t_min, mean | 0.943 | 0.916 | 0.915 | 0.916 | 0.916 | 0.916 | 0.921 |

Everything else (means, variability, spells, extremes, droughts, site correlations of distant units, cross-variable
correlations) is unchanged within the scatter of the realisations in every low-rank form. The nearest-neighbour form
fails: without coordinates its neighbours are the most correlated earlier elements, which leaves the field's large-scale
structure to long chains, and the weights are ill-conditioned among nearly collinear neighbours. On Greimpersdorf
(38 units, 190 residual elements, 40 realisations) the smallest passing form is rank 40 (94 %); rank 20 fails on the
neighbour correlation of t_max (`|d|` 0.15), the neighbour forms with 10 to 40 neighbours fail as well.

The new neighbour statistic also shows a limit of the generator itself: day-to-day changes at neighbouring units
correlate at 0.98 to 0.99 in the observations but at 0.77 to 0.92 in the full generator (the residual field is fitted
from rank scores within each month window and class, which adds independent noise to the local residuals). Not addressed
here.

**Loading** (`weather generate` and `weather compact`, release build, 10 threads; the game reads the same file with
the same function, `weather::binary::load_generator`):

| File | Size | Load | Peak memory of loading |
|---|---:|---:|---:|
| `params.txt` (text, before) | 5.6 GB | text parsing plus 12 Cholesky factorisations of 6,080 x 6,080 (about 35 s on 10 threads, not timed here) | above 7 GB (matrices and factors) |
| `generator.bin`, full factors | 994 MB | 3.0 s | 4.2 GB (with the forcing package of `generate`) |
| `generator.bin`, rank 200 | 165 MB | 0.44 s | 0.64 GB (load and rewrite alone) |

Converting the full country file to rank 200 takes 44 s (`weather compact --residual-rank 200`); rewriting a read file
reproduces it byte for byte. The country fit with the new code gives the same `params_digest` (09ddc4ba9c7f5667) as
before, and generators of the full form give the same weather as before the change (the random stream is unchanged).
