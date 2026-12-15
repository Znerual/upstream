# 2026-12-15: Combined pressure index in the ecological status: better against the NGP 2021, not against the measured bodies

Branch `sim/sediment-ecology`; model in `docs/modules/ecology.md`. Same comparison per NGP 2021 water body and the same split by
river as the entries of 2026-11-25 (training half 14,964 km, held-out half 15,992 km). Country package of 2026-12-15 19:28
(hourly parameter sets) with the sediment tables of this branch, played passively to 2019; "before" and "after" are scored on
the same simulation (`data/processed/austria/limits/eco-out3`, log `eco-test3.log`).

### Result

| Held-out half | before | after |
|---|---:|---:|
| Weighted kappa | 0.367 | 0.453 |
| Same class, % of length | 48.1 | 54.1 |
| Within one class, % | 88.3 | 92.1 |
| Objective (good or better) agrees, % | 73.9 | 77.7 |
| Recall high / good / moderate / poor / bad | 0.52 / 0.46 / 0.62 / 0.08 / 0.09 | 0.89 / 0.19 / 0.84 / 0.02 / 0.00 |
| Weighted kappa, measured bodies only (type A, 4,473 km) | 0.079 | 0.037 |

Training half: kappa 0.400 to 0.442. The published 0.384 was on the package of 2026-11-25; the same rules give 0.367 on this
one. With the rivers of the held-out half drawn with replacement (1,221 rivers, 1,000 draws) the gain of the index alone (0.373 to
0.453, side streams scored alike) is 0.080, 95 % interval 0.057 to 0.104.

Confusion on the held-out half, km (rows reported 1 high to 5 bad, columns simulated):

| | before 1 | 2 | 3 | 4 | 5 | after 1 | 2 | 3 | 4 | 5 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1254 | 946 | 229 | 2 | 0 | 2156 | 155 | 119 | 0 | 0 |
| 2 | 385 | 2074 | 1780 | 158 | 86 | 1242 | 871 | 2292 | 69 | 10 |
| 3 | 148 | 1377 | 4172 | 497 | 514 | 341 | 596 | 5602 | 156 | 12 |
| 4 | 29 | 216 | 1159 | 131 | 205 | 30 | 44 | 1637 | 30 | 0 |
| 5 | 11 | 137 | 345 | 79 | 60 | 21 | 48 | 563 | 0 | 0 |

### What the gain means

**The gain is agreement with the way the plan assigns the status, not skill against measured biology.** The method paper of
the NGP 2021 (BMLUK, "Methodik: Risiko und Zustand", table 15, read) defines three assessment types: A, measured in the water
body; B and C, grouped without a measurement: no pressure is high, no risk is good, a strong hydromorphological pressure
is poor, a lesser one moderate. B and C are 72 % of the held-out length. Their status is therefore partly a function of the
surveyed pressures that the index uses.

Index alone (no simulated elements), held-out half, weighted kappa with 95 % interval over rivers:

| Fitted on the training bodies of | measured (A) | grouped (B, C) | all |
|---|---:|---:|---:|
| all types (adopted weights) | 0.06 (0.03-0.11) | 0.53 (0.49-0.55) | 0.47 (0.43-0.51) |
| A only | 0.17 (0.11-0.22) | 0.28 (0.25-0.30) | 0.31 (0.28-0.33) |
| B and C only | 0.06 (0.02-0.11) | 0.53 (0.50-0.56) | 0.47 (0.43-0.50) |

The rank correlation of the index with the measured status is 0.17 to 0.25, so the surveyed pressures say little about the
class that fish, invertebrates and algae give. The earlier entries carry the same limit: their thresholds were tuned on the same status.

**Poor and bad are not reproduced, and less often than before.** The former poor and bad calls were near chance: 15 % of the
length called poor was reported poor (11 % of all length is), 7 % of the length called bad was reported bad (4 % is). The
index gives them up. The good class loses recall too (0.46 to 0.19): it lies between the limits of high and moderate.

### Method

- Index `sum(weight x pressure)` over ten surveyed pressures; proportional-odds regression (McCullagh 1980), weights bounded at
  zero, training half only, length-weighted (`pipeline/ecology_pressure_fit.py`). Limits from the out-of-fold predictions (five
  folds by river) for the class after one out all out with the simulated elements (`--simulated`, on the run before this one;
  the refit on this run gives the same limits).
- The single surveyed elements no longer set the class. Keeping them beside the index: training kappa 0.41.
- Side streams (bodies whose catchment is below the main-river share) no longer take nutrients and fine sediment of the unit's
  river: training kappa 0.40 with them, 0.44 without. This changes the comparison, not the game, which scores the main river.
- The forms were compared on the training half; the held-out scores of some were printed in the same runs but not used to choose.
- A regression-tree ensemble (not in the model) reaches 0.52 on the held-out half with the same pressures and 0.55 with elevation,
  river type and upstream land use, and no bad body either. Elevation and upstream land use were left out: they describe where
  the bodies lie, not a pressure the player can change.

### Search for other predictors

No openly licensed national layer was found beyond those in use.

| Source | Finding |
|---|---|
| data.gv.at, hydromorphology | Tirol, Salzburg and Upper Austria only, as before |
| BMLUK water-body tables of the NGP 2021 | licence restricts use; risk and pressure columns feed the status (circular) |
| EEA WISE WFD reporting (significant pressures per water body) | service returned 503 all evening, not examined; reported with the status, so circular as a predictor |
| Copernicus riparian zones | download needs a login; not obtained. CORINE in the 100 m corridor stays |
