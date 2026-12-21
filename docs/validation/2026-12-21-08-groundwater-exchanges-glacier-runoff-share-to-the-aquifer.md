# 2026-12-21: Groundwater exchanges: glacier runoff share to the aquifer

Question: the remaining queue's groundwater exchanges include the share of glacier runoff that recharges the aquifer
instead of entering the reach directly (the open question 5 of `docs/modules/snow-glacier.md`). Does it improve the
discharge of a glacierised catchment? Tested on the Oetztal above Tumpen (30 units, 1961-2023; calibration
1963-1992, validation 1993-2023; stored set `units-200/params-basin-karst-glacier.txt`, hourly step, layered soil,
degree-day glacier with firn, glacier balance of Vernagtferner and Hintereisferner). The exchange moves the share `g`
of the glacier runoff (`rain`, snow melt, ice melt) from the unit's reach runoff to the unit's aquifer recharge; the
basin water balance closes unchanged (`glacier_aquifer_share_moves_runoff_to_recharge_and_closes_balance`).

## Results

| Share `g` | KGE cal / val | KGE Jul-Sep cal / val | NSE(log) cal / val | MAM7 cal / val (sim/obs, m3/s) | Peak cal / val (% of obs) |
|---|---|---|---|---|---|
| 0 (before) | 0.951 / 0.949 | 0.872 / 0.883 | 0.938 / 0.949 | 3.17/3.35, 3.66/3.78 | +1.1 / -2.2 |
| 0.05 | 0.951 / 0.941 | 0.881 / 0.873 | 0.942 / 0.948 | 3.31/3.35, 3.79/3.78 | -0.3 / -3.0 |
| 0.10 | 0.947 / 0.932 | 0.886 / 0.859 | 0.943 / 0.948 | 3.40/3.35, 3.86/3.78 | -1.7 / -3.7 |
| 0.20 | 0.931 / 0.914 | 0.881 / 0.829 | 0.941 / 0.944 | 3.54/3.35, 3.98/3.78 | -4.3 / -5.2 |
| 0.30 | 0.911 / 0.896 | 0.861 / 0.796 | 0.936 / 0.939 | 3.69/3.35, 4.12/3.78 | -6.7 / -6.5 |
| 0.50 | 0.867 / 0.858 | 0.799 / 0.728 | 0.917 / 0.921 | 4.11/3.35, 4.53/3.78 | -11.2 / -9.0 |

The exchange raises low flows (MAM7 3.17 to 3.40 at `g = 0.1` in calibration; validation 3.66 to 3.86) and improves
NSE(log) and summer KGE slightly in calibration, but lowers the overall KGE in calibration and more in validation:
the beta and alpha terms move away as the summer melt peak is delayed and lowered. The calibration-period best is
`g = 0` (or 0.05, equal at 0.951) and the validation falls from 0.949 to 0.941 at 0.05 and 0.932 at 0.1. The rule of
the round (decide on calibration, report validation) keeps the old behaviour.

## Outcome

The glacier runoff share to the aquifer is a negative result on the Oetztal: not adopted. The tool is kept as an
opt-in switch like the mixing volume (`[exchanges] glacier_runoff_aquifer_share` of
`regions/common/groundwater.toml`, default 0.0; `upstream-cli basin --glacier-aquifer-share F` for catchment runs).
The karst-aquifer exchange and the wetland-groundwater exchange by head remain open: they need a karst head/stage and a
wetland bottom conductance/stage reference that the model does not carry; no open data for them was found in this
round. Code: `sim/upstream-sim/src/exchanges.rs`, `Basin::glacier_aquifer_share`, the glacier block of
`Basin::step`, `sim/upstream-cli/src/main.rs`, `sim/upstream-cli/src/country_model.rs`,
`sim/upstream-godot/src/game.rs`. Tests: `exchanges::tests::exchange_table_reads_the_share_and_rejects_out_of_range`,
`glacier_layer::tests::glacier_aquifer_share_moves_runoff_to_recharge_and_closes_balance`. Logs/commands:
`data/logs/groundwater-exchange/` (Oetztal runs at shares 0, 0.05, 0.1, 0.2, 0.3, 0.5).
