# 2026-12-16: Ecological status: two indices, catchment land and the noise of the reports

Question: the status agrees with the pressure-based assignment of the NGP 2021 but not with measured biology. What limits it?

1. **The packages lacked the survey.** The `ecology` step never passed `--morphology`, so the shipped tables had no morphology,
   corridor or straightened length: the index alone reaches kappa 0.23 on the held-out half with that table, 0.47 with the full one.
2. **Label noise.** Surveys of one site in different years agree with a weighted kappa of 0.47 (bed animals, 457 pairs) and 0.48
   (algae and plants, 438), the same class 69 and 66 % (Upper Austria and Carinthia, CC BY 4.0). They agree with the pollution
   component of the NGP (0.57) and not with its habitat component (0.00), which alone sets the class of 55 % of the measured bodies.
3. **Predictability on measured bodies, held out.** Pollution component 0.44 to 0.48 from the cropland and built-up land of the
   catchment, about the noise level; habitat component 0.23 to 0.27, a random forest 0.35. Waste water per km2 adds nothing.

Held-out half of the rivers, index alone (surveyed pressures, no simulated elements):

| | One index (2026-12-15) | Two indices and catchment land |
|---|---:|---:|
| all bodies: weighted kappa | 0.473 | 0.489 |
| same class, within one class | | 0.543, 0.941 |
| measured bodies: kappa by length, by number | 0.058, 0.070 | 0.123, 0.181 |
| recall high, good, moderate, poor, bad | | 0.88, 0.30, 0.74, 0.15, 0.00 |

One index with the catchment land gives 0.498 on all and 0.104 by number on the measured bodies; the two indices were chosen on
the training half (measured by number 0.181 against 0.134). The gain on measured bodies is real but small: the open data do not
carry more, because fish data are not open (the H2O database is non-commercial).

**With the simulated elements** (country run from 2013, status of 2015 to 2019, worst element counts; 4053 held-out bodies, 707 with
sampled biology). These are the figures of `[agreement]` in `ecology.toml`, which the ecology view states:

| Held-out half | Same class | By chance | All called moderate | Within one class | Kappa |
|---|---:|---:|---:|---:|---:|
| all bodies, by length | 0.540 | 0.322 | 0.419 | 0.941 | 0.478 |
| sampled biology, by number | 0.528 | 0.453 | 0.557 | 0.866 | 0.177 |

The simulated elements (temperature, nutrients, flow, silt) take 0.011 of kappa from the index alone: most of the reported status is
itself assigned from pressures, and they decide the class of few rivers. On the sampled bodies the class is right less often than the
constant answer "moderate"; kappa is above zero because the misses are closer. Limits set again on the training half with the simulated
elements give 0.472 on the held-out half, against 0.478: the limits stay.

**What it moves in the game.** Passive runs on the packages of main (4a0cd25) and of this branch, all its changes together (sediment
and nitrate included), seed 1, ecology index of the season report and points:

| Run | Index at the end, main | this branch | Points, main | this branch |
|---|---:|---:|---:|---:|
| Austria, 1950 to 1955 (23 seasons, lowest 0.546 and 0.520) | 0.571 | 0.534 | 37.1 | 34.6 |
| Austria, `recovery` (target 0.563) | 0.560 | 0.525 | 38.8 | 36.2 |
| Austria, `clean-rivers` (target 0.579) | 0.575 | 0.528 | 41.7 | 38.4 |
| Greimpersdorf, `recovery` (0.705) | 0.686 | 0.617 | 59.6 | 56.0 |
| Greimpersdorf, `clean-rivers` (0.715) | 0.695 | 0.617 | 69.5 | 63.8 |
| Greimpersdorf, `clean-rivers`, measures for rivers, health and laws | 0.733 | 0.668 | 72.8 | 67.6 |
| Opponitz, `recovery` (0.735) | 0.718 | 0.658 | 64.3 | 59.9 |
| Opponitz, `clean-rivers` (0.735) | 0.718 | 0.658 | 72.6 | 68.1 |

At the end the index is lower by 0.035 to 0.078, because the surveyed banks, the corridors and the land of the catchment now count; it
still answers to measures (Greimpersdorf: up 0.05, before 0.04). The share of people with safe water is the same in the 23 seasons
and at the end of every run; the largest difference is one season, spring 1970 in Austria (0.896 and 0.889). The targets for the
rivers have to be measured again.

Reproduce: `pipeline/ecology_reaches.py --landcover ... --status ...`, `pipeline/ecology_pressure_fit.py`,
`pipeline/ecology_biology_obs.py data/raw`.
