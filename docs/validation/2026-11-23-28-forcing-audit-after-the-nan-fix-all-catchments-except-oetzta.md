# 2026-11-23: forcing audit after the NaN fix (all catchments except Oetztaler Ache) and coverage guard

Question: which forcing packages built before the `forcing::aggregate` fix (c378b62) contain NaN, and which
calibrations rest on them? Audit of every `data/processed/<catchment>/units-*/forcing` (and the folder linked as
`units-200-nolake/forcing`), the SPARTACUS and ERA5-Land exports they were built from, and the game packages in
`data/export/`. NaN counted per variable (precipitation, t_min, t_max, vapour pressure, radiation, wind; the PET inputs
are the last three) over all 27 027 days; coverage is the share of a unit's fine terrain cells whose forcing cell exists
and holds a value.

| catchment | forcing packages | NaN values | SPARTACUS NaN cells | ERA5-Land | coverage of units (gridded) | verdict |
|---|---|---|---|---|---|---|
| traun-steeg | units-200, units-40 | 0 | 0 of 2745 | 0 NaN, all cells mapped | 100 % for all 24 / 527 units | no gap |
| ybbs-opponitz | units-200, units-40 | 0 | 0 of 2000 | 0 NaN, all cells mapped | 100 % for all 23 / 449 units | no gap |
| ybbs (first catchment, same grid) | units-200, units-40, `forcing_bands.csv` | 0 | 0 of 2000 | 0 NaN | 100 % | no gap |
| ybbs-greimpersdorf-below-opponitz | units-200 | 0 | 0 of 3402 | 0 NaN | minimum 79.9 % (unit 5), units 3 and 8 at 94.4 and 96.6 %, others 100 % | no NaN, see grid window below |
| ybbs-greimpersdorf | units-200 | 0 | 0 of 3402 | 0 NaN | as above (same grid) | no NaN, see grid window below |
| ybbs-greimpersdorf, -below-opponitz | units-40 | 81 081 (unit 201: precipitation, t_min, t_max on every day) | 0 | 0 NaN | 8 of 950 (497) units below 50 %, unit 201 at 0 % | not used for calibration, see below |

Findings:

1. **No NaN in any calibration forcing outside the Oetztaler Ache.** The `units-200` packages of traun-steeg,
   ybbs-opponitz, ybbs-greimpersdorf and ybbs-greimpersdorf-below-opponitz were rebuilt with the fixed code into a
   scratch folder and are **bit-identical** to the existing files (`cmp`), so none of their calibrations, validations
   or numbers in this file changes; no recalibration was needed. SPARTACUS has no NaN cell in these four exports (the
   border cells of the Oetztal export are the only ones), and the Traun and Ybbs catchments lie inside Austria.
2. **ERA5-Land has no gaps** (0 NaN in all nodes of all six exports, every fine cell of every unit has a node).
3. **Game packages:** `data/export/ybbs-opponitz/forcing.f32` has 0 non-finite values and minimum precipitation 0
   (23 units x 27 027 days x 6); its climate files and `data/export/ybbs/forcing_bands.csv` have none either. The 364 NaN
   in `discharge_m3s.f32` are missing gauge days (observations), not forcing. No `--steps display` rebuild is needed.
4. **Grid window of ybbs-greimpersdorf (open).** The terrain grid (56 x 64.5 km) is larger than the SPARTACUS window
   (54 x 63 km of the lat/lon bbox projected to EPSG:3416): 10 773 fine cells (6.7 km2, 0.6 % of the catchment) at the
   western and southern edge have no SPARTACUS cell. These are not NaN: `unit_weights` leaves them out and the unit mean
   rests on the covered part (units 3, 5, 8 of the 200 package at 94 %, 80 %, 97 %), which is unchanged by the fix. In
   the 40 package the edge units are mostly outside (units 183, 166, 141, 114, 129, 154, 98 between 11 and 46 %, unit
   201 at 0 %). Their precipitation and temperature were NaN in the old package and the new `forcing` stops with the
   guard below, so the `units-40` forcing of the two catchments cannot be rebuilt until the SPARTACUS download gets a
   margin around the bbox. The `units-40` packages feed no calibration (calibration reads `units-200`).

Coverage guard (new): `upstream-cli forcing` computes, per unit, the share of fine cells with a valid forcing value on
every day and variable (`forcing::coverage`, `forcing::indexed_share`, `forcing::check_coverage`), for SPARTACUS and for
the ERA5-Land nodes. It prints the units below 100 %, writes `gridded_coverage` and `reanalysis_coverage` (one value per
unit) to `forcing.json`, refuses to build if a unit is below `--min-coverage` (default 0.5) and refuses to write a
package with any non-finite value. `build_region.py` passes `[climate] min_gridded_coverage` (default 0.5) and checks
every forcing package it finds, also kept ones: below the threshold it stops, without a coverage record (built before
the guard) it prints a warning banner. Tests: `aggregate`/`coverage`/`check_coverage` in `forcing.rs`, the report in
`forcing_cmd.rs`, and `pipeline/tests/test_forcing_guard.py`. Dry run on the Oetztal data (not rebuilt here, owned by
another session): minimum coverage 78.6 % (unit 26), 17 of 30 units below 100 %.
