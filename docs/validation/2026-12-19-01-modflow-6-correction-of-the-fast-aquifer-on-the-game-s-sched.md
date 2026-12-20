# 2026-12-19: MODFLOW 6 correction of the fast aquifer on the game's schedule: no benefit, not coupled (Ybbs)

Question (user decision of 2026-12-19): does the yearly MODFLOW 6 run of the valley aquifers, fed back into the game's
fast aquifer (one cell per unit) as `docs/modules/modflow.md` and design 5.2 described it, improve groundwater heads and
low flows on data the fast model was not tuned on, at a cost the background slot can carry? A review had found that the
coupling existed only in `upstream-cli modflow`; nothing in `sim/upstream-godot` called `Coupler` or `Assimilator`.

Set-up: `upstream-cli modflow data/processed/ybbs-greimpersdorf validate --units 200 --block B --latency L`
(commit 4b303cf), on the network and the basin parameters of the game package (38 units; `units.csv` and the parameter
set are those of `data/export/ybbs-greimpersdorf`). Valley grid 100 m, 7,660 active cells (76.6 km2), valley parameters
of `modflow/params-modflow.txt` (calibrated against the wells on 1980-2000, entry of 2026-11-23). The pass runs MODFLOW
in blocks of `B` months (12: a game year, 3: a season) from the heads of the previous block and applies each block's
correction (`Assimilator::update`, `Correction::apply`) `L` months after the block: `L = 0` is a slot that is always
ready before the next season starts, `L = 3` one that is a season late. The head correction is booked as an
assimilation increment; with it the basin's water balance closes to 1.5e-8 mm over 1977-2023 in every run. Periods:
1980-2000 for choices (the valley parameters and the basin's discharge calibration, 1979-2000, were fitted there),
2001-2023 held out. Heads: 14 eHYD wells inside the valley grid, monthly anomalies from the mean seasonal cycle (r),
mean |ln| of the anomaly amplitude ratio and mean |level bias|; the objective of the valley calibration is
`r - 0.5 |ln amplitude| - 0.01 |bias|`. Low flows: gauge Greimpersdorf, Q95 and MAM7.

## Heads, mean over 14 wells, 2001-2023 (held out)

| Source | r | abs ln amplitude | abs bias, m | wells with higher r than the fast aquifer | objective (1980-2000 / 2001-2023) |
|---|---|---|---|---|---|
| Fast aquifer alone | 0.22 | 0.90 | 12.4 | | -0.383 / -0.340 |
| MODFLOW 6 alone | 0.52 | 1.19 | 7.7 | | 0.010 / -0.153 |
| Corrected, yearly, at once (B 12, L 0), relax 0.5 | 0.23 | 0.85 | 13.3 | 9 | -0.303 / -0.318 |
| Corrected, yearly, a season late (B 12, L 3), relax 0.5 | 0.20 | 0.85 | 13.3 | 7 | -0.338 / -0.345 |
| Corrected, every season, a season late (B 3, L 3), relax 0.5 | 0.21 | 0.91 | 13.5 | 6 | -0.308 / -0.373 |
| Corrected, yearly, at once, relax 1.0 | 0.23 | 0.98 | 13.5 | 8 | -0.273 / -0.389 |
| Corrected, yearly, a season late, relax 1.0 | 0.20 | 0.97 | 13.5 | 5 | -0.310 / -0.412 |
| Corrected, yearly, a season late, relax 0.25 | 0.21 | 0.85 | 13.0 | 8 | -0.367 / -0.337 |

The strength of the coupling (`coupling_relax_head` and `coupling_relax_drain`) chosen on 1980-2000 is 1.0 for both
schedules; on 2001-2023 it is the worst of the variants. The only held-out gain (+0.022 in the objective, r 0.22 to
0.23) needs a correction that is always ready before the next season, which the game cannot promise (cost below), and
it comes with a larger level bias.

## Low flows at the gauge Greimpersdorf, 2001-2023 (held out), m3/s

| Source | KGE | KGE of log flows | Q95 (observed 9.13) | MAM7 (observed 9.65) |
|---|---|---|---|---|
| Fast aquifer alone | 0.869 | 0.866 | 9.09 | 8.90 |
| Corrected, yearly, at once, relax 0.5 | 0.868 | 0.867 | 9.10 | 8.86 |
| Corrected, yearly, a season late, relax 0.5 | 0.868 | 0.867 | 9.07 | 8.85 |
| Corrected, every season, a season late | 0.866 | 0.868 | 9.27 | 8.95 |
| Corrected, yearly, a season late, relax 1.0 | 0.867 | 0.867 | 9.07 | 8.84 |

Every change is within 2 % of the flow; the error of MAM7 (-8 %) stays. MODFLOW alone has no gauge row: it covers the
valleys only. Opponitz (`build_region.py ... ybbs-opponitz.toml --steps wells,modflow`, built for this entry): no eHYD
well within 3 km of the catchment, so no head score and no valley calibration; the valley grid has 528 cells (5.3 km2).
With the default valley parameters and with those of Greimpersdorf transferred, the correction leaves the validation
scores unchanged (KGE 0.860, Q95 6.10 / 6.11 against 6.14, MAM7 5.68 / 5.69 against 6.19).

## Water the correction adds

The head correction is no physical flux. Over 1977-2023 it added 122.6 mm over the basin (2.7 mm per year) with yearly
runs and relax 0.5, 249 mm with relax 1.0 and 438 mm (9.5 mm per year) with seasonal runs, always a gain: the fast
aquifer's slow reference drifts against the valley model's. In the game this would be water without a source in the
ledger of the player's basin.

## Cost

| Item | Greimpersdorf (38 units) | Opponitz (23 units) |
|---|---|---|
| Game season on the CPU (`season_bench`, Campaign::advance) | 0.03 s | 0.01 to 0.02 s |
| MODFLOW run of a year (write, run, read), median / max | 1.46 s / 2.01 s | 0.08 s / 0.09 s |
| MODFLOW run of a season, median / max | 0.44 s / 0.84 s | |
| Memory of the `mf6` process; files per run | 23 MB; 22 MB | |
| Peak memory of the game process | 55 MB | 40 MB |

A year of MODFLOW takes 50 times as long as the four seasons it corrects. A player who clicks through the seasons as
fast as they compute would leave the slot 1.4 s further behind every game year; the runs chain (each starts from the
previous heads), so the backlog would grow without bound and the corrections would arrive years late. The country has no
MODFLOW inputs (one 200 m DEM, 1,216 units) and was not built.

Decision: MODFLOW 6 stays an offline reference tool (`upstream-cli modflow`); the game's fast aquifer is not corrected
by it. No game wiring was built: the scheme measured here is the code the slot would have called (`Coupler::run`,
`Assimilator::update`, `Correction::apply`) on the game's network, parameters and season schedule, and it showed no
benefit. The valley model on its own follows the wells better than the fast aquifer (r 0.52 against 0.22 held out); the
correction cannot carry that into one head per unit, because a unit-wide mean head is moved by the unit's valley share (above 1 % in
15 of the 38 units, below 15 % in 11 of those), once a year and late. Docs: `docs/modules/modflow.md`, `docs/modules/groundwater.md`,
`docs/design.md` 5.2 and section 9.

Limits: one catchment with wells (14 wells in one valley); the basin of the CLI is the calibration basin (no water use,
reservoirs or land cover of the game package), whose pumping is zero; a coupling that changes the fast model's
parameters (for example the drain time or the specific yield per unit from the valley model, offline) was not tested.
