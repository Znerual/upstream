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

Reproduce: `pipeline/ecology_reaches.py --landcover ... --status ...`, `pipeline/ecology_pressure_fit.py`,
`pipeline/ecology_biology_obs.py data/raw`.
