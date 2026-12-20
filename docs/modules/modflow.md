# MODFLOW 6 valley aquifer (offline reference tool)

Code: `sim/upstream-sim/src/modflow/`, CLI `sim/upstream-cli/src/modflow_cmd.rs`, defaults
`regions/common/modflow.toml`, wells step `pipeline/ehyd_wells.py`. Units: m, days, m3/day unless stated.

## Role

MODFLOW 6 is an offline reference tool: `upstream-cli modflow` builds a valley-aquifer model of a catchment, calibrates it
against groundwater wells and compares it with the game's fast aquifer (one cell per unit, `docs/modules/groundwater.md`).
It is **not coupled to the game**: no background slot runs it, and the game's aquifer is not corrected by it. The season
model with the fast aquifer is the game's only groundwater.

Why (decision of 2026-12-19, `docs/validation/`, entry "MODFLOW 6 correction of the fast aquifer on the game's schedule"):
design 5.2 had planned a background slot that runs MODFLOW for each game year and corrects the fast aquifer. Measured on
the game's network and parameters of Greimpersdorf (38 units, 14 eHYD wells, held-out period 2001-2023), the correction
does not help:

- Heads: anomaly correlation 0.22 for the fast aquifer alone, 0.20 to 0.23 with the correction (0.52 for MODFLOW alone);
  with the coupling strength chosen on 1980-2000 the calibration objective of the wells falls from -0.340 to -0.412 on
  2001-2023, and the level bias grows from 12.4 to 13.5 m.
- Low flows at the gauge: Q95 9.09 against 9.07 to 9.27 m3/s (observed 9.13), MAM7 8.90 against 8.84 to 8.95 m3/s
  (observed 9.65), KGE 0.869 against 0.866 to 0.868. Opponitz (no wells, 5.3 km2 of valley) is unchanged.
- The head correction is a source of water without a physical flux: 2.7 mm per year over the basin with yearly runs,
  9.5 mm per year with seasonal ones.
- Cost: a year of MODFLOW takes 1.46 s (median, 2.0 s at most), the four seasons it would correct 0.12 s in the game. The
  runs chain from one year's heads to the next, so a player who clicks through the seasons leaves the slot further
  behind every year; a correction a season late is already worse than none (table of the entry).

The valley model on its own follows the wells better than the fast aquifer; the scheme cannot carry that into one head per
unit, which a unit's valley share (above 1 % in 15 of the 38 units) moves only a little, once a year and late. What the tool
is for: checking the fast aquifer and its parameters against a physically resolved valley model and the wells, and
testing changes to the fast aquifer offline.

## Binary and licence

Official USGS Linux build v6.8.2 in `.tools/modflow6/mf6` (downloaded by `pipeline/build_region.py`,
`mf6_binary()`; no system install). The repository's `LICENSE.md`
(https://raw.githubusercontent.com/MODFLOW-ORG/modflow6/develop/LICENSE.md) states: public domain in
the United States, plus a CC0 1.0 waiver worldwide. The USGS software page itself
(usgs.gov/software/modflow-6-usgs-modular-hydrologic-model) names version 6.8.2 but states no licence;
the licence rests on the repository file. Run as a subprocess (`run.rs`); `MF6_BIN` overrides the path.

## Model

- **Grid** (`grid.rs`): from the DEM only. D8 flow accumulation, height above the nearest valley
  stream (HAND, Renno et al. 2008), slope of block means; cells of `cell_m` (100 m) with HAND <=
  `hand_max_m`, slope <= `slope_max`, near a stream draining >= `valley_stream_km2`, within `buffer_m` of
  the catchment. Base = stream bed - `base_below_channel_m`, thickness 2 to 60 m. Each cell belongs to
  the unit that holds most of it. Written as one DISU grid of active cells only (`input.rs`).
- **Packages**: NPF (convertible, Newton under-relaxation), STO (specific yield), RCH (list, the basin's
  recharge of the unit times `recharge_factor`), RIV (river cells where streams >= `channel_km2` cross;
  stage from unit discharge by hydraulic geometry, Leopold and Maddock 1953; conductance from bed K,
  channel length, width), DRN (terrace-edge seepage face plus a land-surface drain), WEL (unit pumping spread
  over the unit's cells), OC, IMS (`COMPLEXITY COMPLEX`).
- **Properties**: conductivity and specific yield from the region's aquifer table, row named by
  `valley_fill_class`; calibration scales in `modflow.toml`.

## Binary output formats

Documented in `output.rs`: head file (`kstp, kper, pertim, totim, text, ncol, nrow, ilay`, float64 heads;
for DISU `ncol = nodes, nrow = 1`) and the compact cell-by-cell budget (`imeth` 1 arrays, `imeth` 6 lists:
four 16-character names, `ndat`, aux names, `nlist`, records `node1, node2, q`). Cross-checked against the
listing file (percent discrepancy) and by budget closure in the tests.

## Correction scheme (`couple.rs`; measured, not used by the game)

`Coupler::run` takes monthly `PeriodForcing` (recharge mm/day, river discharge m3/s, pumping m3/s per
unit), runs a block of months from the previous block's end heads, returns heads, river and drain discharge,
recharge and pumping per period and unit. `Assimilator` + `Correction::apply` correct the fast aquifer:
head anomaly moved by `relax * valley share * (MODFLOW anomaly - fast anomaly)` (anomalies against slow
references, since datums differ; `Assimilator::with_updates_per_year` keeps the reference window in years for
seasonal blocks) and drain conductance scaled by `1 + relax * share * (r - 1)`,
`r` = MODFLOW discharge / (share * fast discharge), bounded. The head correction changes stored volume;
it is returned for booking as an assimilation increment. `BasinDay` carries `aquifer_recharge_mm`,
`aquifer_pumping_m3s`, `aquifer_drain_m3` for this. The `validate` mode runs the scheme as the game's slot would
have run it (`--block`, `--latency`, below) and books the increment in the basin's water balance.

## Run

```sh
uv run --project pipeline python -I pipeline/build_region.py \
  regions/austria/catchments/ybbs-greimpersdorf.toml --steps wells,modflow
# or by hand
upstream-cli modflow data/processed/<catchment> domain|calibrate|validate \
  --karst-table ... --aquifer-table ... --valley-class "<class>" --settings regions/common/modflow.toml,<catchment>.toml
```
`validate` options: `--cal Y0-Y1`, `--val Y0-Y1` (scoring periods), `--block 12|3` (months per MODFLOW run: a game year
or a season; default 12), `--latency M` (months between the end of a block and the month whose first day receives its
correction; default 0, 3 for a slot one season late), `--no-coupled 1`. Outputs in
`data/processed/<catchment>/modflow/`: `domain.csv`, `params-modflow.txt`, `well-scores.csv`, `well-series.csv`,
`lowflow-scores.csv` (gauge KGE, KGE of log flows, Q95 and MAM7 per period, with and without the correction). The log
reports run times per block and per year and the water balance residual of the coupled pass with and without the
booked increment.

Inputs present (2026-12-19): Ybbs at Greimpersdorf (14 wells in the grid, calibrated valley parameters) and Ybbs at
Opponitz (no well within 3 km, so no calibration; 528 valley cells). The country has none: its terrain is a 200 m
grid for 1,216 units, and the tool is not needed for the game.

## How to add a region

1. `regions/<country>/region.toml`: `[sources] groundwater_wells = "<source>"` and
   `[lithology_settings] valley_fill_class = "<class>"` (a class of the country's aquifer table,
   `aquifer_table`, that describes valley gravels).
2. If the country's wells come from another service, add a source function and a converter next to
   `pipeline/ehyd_wells.py` (output `modflow/wells/wells.csv` with `hzb,name,row,col,ground_m,...,csv` and
   one `date,head_m` series per well) and a branch in `Catchment.wells` of `build_region.py`.
3. Optional per catchment: a `[modflow]` table with overrides of `regions/common/modflow.toml` keys and
   `[modflow_run]` (evaluations, calibration and validation years), `[wells]` (buffer, minimum years).
4. Run the `wells,modflow` steps. No Rust change: grid, properties and forcing come from the DEM, the
   unit network, the tables and the basin run.
