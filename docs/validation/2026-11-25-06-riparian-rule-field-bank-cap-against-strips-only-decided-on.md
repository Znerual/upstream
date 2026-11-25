# 2026-11-25: Riparian rule: field-bank cap against strips only, decided on the water bodies

Branch `sim/hazards`; models in `docs/modules/ecology.md` and `docs/modules/land-levers.md`.

### Question

The land levers (roadmap item 21) added the riparian zone to the ecological status with the rule: a reach whose streams
have at least 20 % field banks is capped at good unless buffer strips are planted. The alternative: the element acts only
where strips exist (or banks are mapped as degraded, which no open national layer provides). Which fits the NGP 2021 status
better?

### Setup

As the comparison per water body of entry 2026-11-25-04 (`real_country_ecology_against_the_reported_status`, passive
country run 1950-2019, 7,825 water bodies, split by river), now with the field banks in the package: `upstream-cli
sediment prepare` rerun on the calibrated country set (`stream_km`, `field_bank_share` per unit: stream cells of at least
1 km2 with a crop or grass cell beside them), and the field model of the irrigation layer in the package. The riparian
element counts as a land element (side streams of a unit share it). Both rules with the thresholds of `ecology.toml`; the
choice by the weighted kappa of the training half, the report on the held-out half.

### Results

The field-bank rule puts the element on 30,921 of the 30,956 km: nearly every reach in Austria has crop or grass beside its
streams, so the rule caps almost the whole country at good.

| | Field-bank rule, training | Strips only, training | Field-bank rule, held out | Strips only, held out |
|---|---|---|---|---|
| Same class | 47.6 % | 50.2 % | 43.6 % | 46.4 % |
| Within one class | 89.6 % | 87.6 % | 87.9 % | 85.7 % |
| Objective agreement | 74.9 % | 74.9 % | 72.4 % | 72.4 % |
| Weighted kappa | 0.298 | **0.364** | 0.254 | 0.322 |

Held-out half (river km; rows reported, columns simulated), field-bank rule:

| Reported \ simulated | high | good | moderate | poor | bad |
|---|---|---|---|---|---|
| high | 8 | 2,158 | 246 | 17 | 0 |
| good | 0 | 2,656 | 1,668 | 72 | 86 |
| moderate | 6 | 1,704 | 4,174 | 315 | 509 |
| poor | 0 | 449 | 1,016 | 71 | 205 |
| bad | 0 | 168 | 387 | 17 | 60 |

Strips only:

| Reported \ simulated | high | good | moderate | poor | bad |
|---|---|---|---|---|---|
| high | 1,093 | 1,073 | 246 | 17 | 0 |
| good | 632 | 2,024 | 1,668 | 72 | 86 |
| moderate | 352 | 1,357 | 4,174 | 315 | 509 |
| poor | 70 | 379 | 1,016 | 71 | 205 |
| bad | 48 | 120 | 387 | 17 | 60 |

### Decision

Strips only, decided on the training half (kappa 0.364 against 0.298) and confirmed on the held-out half (0.322 against
0.254). The field banks of the terrain grid are no map of degraded banks; with them as a cap the model loses the reported
high status it otherwise finds (1,093 km of the held-out high length). The riparian element is now shown where strips
exist and never caps the class (`upstream_sim::ecology::score`); the strips act through the nutrients, the fine sediment
and the shade (`docs/modules/land-levers.md`), which the status counts.

The held-out kappa of the strips-only rule (0.322) is below the 0.343 of entry -04: the package now has the field model and
the rerun sediment factors, which move fine sediment from 1,444 to 2,195 km as the limiting element. The thresholds were not
tuned again.
