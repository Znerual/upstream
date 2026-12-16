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

**Open (work in progress).** The run of the country with the simulated elements beside the new indices was stopped, so the limits
are not checked with them and the `[agreement]` figures of `ecology.toml` are missing; until then the view leaves out its
sentence on the agreement and shows only the row "How sure". The effect on the ecology index, scores and scenarios is not measured.

Reproduce: `pipeline/ecology_reaches.py --landcover ... --status ...`, `pipeline/ecology_pressure_fit.py`,
`pipeline/ecology_biology_obs.py data/raw`.
