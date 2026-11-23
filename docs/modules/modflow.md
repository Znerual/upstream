# MODFLOW 6 valley aquifer (background compute slot)

Code: `sim/upstream-sim/src/modflow/`, CLI `sim/upstream-cli/src/modflow_cmd.rs`, defaults
`regions/common/modflow.toml`, wells step `pipeline/ehyd_wells.py`. Units: m, days, m3/day unless stated.

## Role

The season model (daily basin run with the fast single-layer aquifer, one cell per unit catchment)
stays the game's truth and runs in the foreground. While the player plays four seasons, the
background slot (design 5.2) runs MODFLOW 6 for the valley aquifers of the same year and feeds a
correction back, so the game stays fast and its groundwater follows the heavier model.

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

## Coupling (`couple.rs`)

`Coupler::run` takes monthly `PeriodForcing` (recharge mm/day, river discharge m3/s, pumping m3/s per
unit), runs the year from the previous year's end heads, returns heads, river and drain discharge,
recharge and pumping per period and unit. `Assimilator` + `Correction::apply` correct the fast aquifer:
head anomaly moved by `relax * valley share * (MODFLOW anomaly - fast anomaly)` (anomalies against slow
references, since datums differ) and drain conductance scaled by `1 + relax * share * (r - 1)`,
`r` = MODFLOW discharge / (share * fast discharge), bounded. The head correction changes stored volume;
it is returned for booking as an assimilation increment. `BasinDay` carries `aquifer_recharge_mm`,
`aquifer_pumping_m3s`, `aquifer_drain_m3` for this.

## Run

```sh
uv run --project pipeline python -I pipeline/build_region.py \
  regions/austria/catchments/ybbs-greimpersdorf.toml --steps wells,modflow
# or by hand
upstream-cli modflow data/processed/<catchment> domain|calibrate|validate \
  --karst-table ... --aquifer-table ... --valley-class "<class>" --settings regions/common/modflow.toml,<catchment>.toml
```
Outputs in `data/processed/<catchment>/modflow/`: `domain.csv`, `params-modflow.txt`, `well-scores.csv`,
`well-series.csv`.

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
