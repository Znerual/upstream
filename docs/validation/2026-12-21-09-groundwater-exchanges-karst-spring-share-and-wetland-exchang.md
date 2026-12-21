# 2026-12-21: Groundwater exchanges: karst spring share and wetland exchange by head

Question: the remaining two groundwater exchanges of the queue are the karst-aquifer exchange and the
wetland-groundwater exchange by head. Both are added as opt-in switches in `[exchanges]` of
`regions/common/groundwater.toml` (default off) and tested on the Ybbs at Greimpersdorf (30 units, stored set
`units-200/params-basin-karst.txt`, calibration 1979-2000, validation 2001-2023; hourly step, layered soil, springs,
karst table, aquifer table; wetland share from the package, `landscape/wetlands/wetlands.csv`, one wetland unit 28 with
1.8 % of the unit area).

## Karst spring share to the aquifer

`karst_spring_aquifer_share` (0..1) moves that share of the karst spring discharge of a unit from the reach runoff to
the unit's aquifer recharge (`Basin::step`, karst block). The basin water balance closes; the karst store itself keeps
its input and state, and the spring mass to the river is reduced in the water quality input (`karst_spring` scaled by
`1 - f`).

| Share `f` | KGE cal / val | KGE Jul-Sep cal / val | NSE(log) cal / val | MAM7 cal / val (sim/obs, m3/s) | Peak cal / val (% of obs) |
|---|---|---|---|---|---|
| 0 (before) | 0.844 / 0.854 | 0.836 / — | 0.741 / 0.736 | 9.22/9.28, 8.75/9.65 | -18.7 / -11.5 |
| 0.05 | 0.838 / 0.865 | 0.832 / — | 0.750 / 0.750 | 9.91/9.28, 9.62/9.65 | -21.5 / -14.5 |
| 0.10 | 0.821 / 0.864 | 0.813 / — | 0.751 / 0.755 | 10.84/9.28, 10.64/9.65 | -24.2 / -17.5 |
| 0.20 | 0.770 / 0.827 | 0.758 / — | 0.731 / 0.741 | 12.80/9.28, 12.70/9.65 | -29.5 / -23.4 |
| 0.30 | 0.708 / 0.767 | 0.691 / — | 0.690 / 0.703 | 14.77/9.28, 14.71/9.65 | -34.7 / -29.3 |
| 0.50 | 0.573 / 0.622 | 0.547 / — | 0.568 / 0.577 | 18.64/9.28, 18.76/9.65 | -44.7 / -40.8 |

The calibration KGE falls with every share (0.844 to 0.838 at 0.05 and 0.821 at 0.1), so the calibration-period
decision keeps the old behaviour (validation rises slightly at 0.05/0.1 but this is not used for the decision). The
springs themselves are unchanged (the exchange only moves the discharge after the spring). Negative; switch stays 0.

## Wetland-groundwater exchange by head

`wetland_bottom_conductivity_ms` (0 off) and `wetland_bottom_thickness_m` (default 1 m) add
`Q = K_b A_wet / M (h_wet - h_aq)` with the wetland stage `h_wet = cell.drain_m + depth_mm / 1000` (the unit outlet
level plus the stored depth over the wetland area) and the aquifer cell head `h_aq`. A positive flux leaves the wetland
as aquifer recharge; a negative flux leaves the cell into the wetland as a sink that is not a water use (the aquifer
step removes it, the wetland store receives it). The exchange is limited to the water present and to half the cell's
storage above its base.

| Conductivity (m/s) | KGE cal / val | NSE(log) cal / val | MAM7 cal / val (sim/obs, m3/s) | Peak cal / val (% of obs) |
|---|---|---|---|---|
| 0 (before) | 0.844 / 0.854 | 0.741 / 0.736 | 9.21/9.28, 8.74/9.65 | -18.7 / -11.5 |
| 1e-5 | 0.845 / 0.856 | 0.742 / 0.737 | 9.25/9.28, 8.82/9.65 | -19.0 / -11.8 |
| 1e-4 | 0.845 / 0.856 | 0.742 / 0.737 | 9.25/9.28, 8.82/9.65 | -19.0 / -11.8 |
| 1e-3 | 0.845 / 0.856 | 0.742 / 0.737 | 9.25/9.28, 8.82/9.65 | -19.0 / -11.8 |

The effect is marginal (0.001 KGE calibration, 0.002 validation) and saturates at 1e-5 m/s; no source for the
conductivity exists and the exchange is not adopted. Switch stays 0.

## Outcome

All three groundwater exchanges are now implemented as opt-in tools in `sim/upstream-sim/src/exchanges.rs`,
`Basin`, the country run and the game, with default 0 (the model unchanged) and validation entries 2026-12-21-08 and
2026-12-21-09. None improved the held-out calibration split, so all remain off. The karst exchange does not transfer
nitrate to the aquifer and the wetland exchange does not transfer nitrate to/from a wetland quality box; both are
water-balance tools for now. Commands and outputs: `data/logs/groundwater-exchange/` (Ybbs runs for the shares and
conductivities). Tests: `exchanges::tests::exchange_table_reads_the_share_and_rejects_out_of_range` and the existing
basin/glacier tests (default 0 bit-identical).
