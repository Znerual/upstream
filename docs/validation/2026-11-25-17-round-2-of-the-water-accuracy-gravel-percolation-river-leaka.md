# 2026-11-25: Round 2 of the water accuracy: gravel percolation, river leakage with disconnected plateaus, running leaching surplus, country glaciers on the 1969 surface


Branch `sim/accuracy-water-2` (main e9d3072 merged). Round 2 of the entry "River leakage, recharge of the Pannonian
lowland, Hintereisferner start surface and sediment trapping in run-of-river chains" (2026-11-25-12). Passive campaigns
to 2019 with the GZUEV split of round 8 (model = mean nitrate-N of the unit's aquifer cell 2015-2019, observed = nitrate
report 2024; score = mean absolute log ratio, decision half: Marchfeld, Weinviertel March, Wulkatal, Suedliches Wiener
Becken, Traun-Enns-Platte, Leibnitzer Feld, Inntal, Zentralzone; reported half: the others); the experiments ran on the
country package of main with an overlay of `unit_attributes.csv`, the final campaign on the re-exported package
(`data/export/austria` of this worktree). Discharge: `upstream-cli country run` (the validation of `build_country.py`),
gauges split alternately by number into a decision and a reported half.

## 1. Running surplus of the leaching rule

The leached-share factor (MITERRA step table) took the precipitation surplus of the spin-up cycle, the dry year 1950. It
now follows a running mean over 365 days of the unit's runoff with its drain (less leaked river water), started at the
spin-up value and taken at every change of year (`sources::running_surplus_mm`, `nutrients.leaching_surplus_days`). No
tuning. On the GZUEV bodies (column "running surplus" below): decision half 0.59 -> 0.56, reported half 0.52 -> 0.52; the
Traun-Enns-Platte rises from 7.0 to 8.4 mg/L (observed 8.5; its surplus is 427 mm over 1993-2019 against 110 in 1950).

## 2. Percolation of the gravel plains

The units of the Pannonian gravel plains take the parameters of the Goellersbach (loess hills, percolation at most 0.17
mm/day), which sends 40 to 60 % of their seepage to interflow. New: a region table of percolation per lithology class
(`regions/austria/lithology_percolation.csv`, the Quaternary alluvium class of the 1:500,000 map); on the unit's share of
the listed classes the value replaces the donor's when it is larger (`land::blended_percolation`; country runs and the
country package only). Sand and gravel conduct far more than any HBV percolation (1e-5 to 1e-1 m/s, Freeze and Cherry
1979), so the value is a regionalisation constant, chosen among 1, 2, 4 and 8 mm/day.

| Body (unit) | Half | Observed | Round 8 | Running surplus | 1 mm/day | 2 mm/day |
|---|---|---:|---:|---:|---:|---:|
| Marchfeld (390) | decide | 11.0 | 15.6 | 15.5 | 10.1 | 9.2 |
| Weinviertel March (260) | decide | 11.3 | 15.3 | 14.4 | 10.8 | 9.7 |
| Wulkatal (601) | decide | 14.3 | 18.4 | 18.1 | 13.4 | 11.2 |
| Suedl. Wiener Becken (478) | decide | 5.9 | 10.8 | 11.3 | 8.7 | 7.5 |
| Traun-Enns-Platte (506) | decide | 8.5 | 7.0 | 8.4 | 5.2 | 3.4 |
| Leibnitzer Feld (1133) | decide | 7.5 | 2.0 | 2.0 | 2.0 | 1.9 |
| Inntal (891) | decide | 2.2 | 1.0 | 1.0 | 1.0 | 1.0 |
| Zentralzone (1070) | decide | 0.7 | 1.7 | 1.7 | 1.7 | 1.7 |
| Parndorfer Platte (561) | report | 20.6 | 21.4 | 21.4 | 11.2 | 10.0 |
| Weinviertel Danube (300) | report | 7.1 | 11.4 | 11.4 | 10.3 | 9.6 |
| Seewinkel (649) | report | 7.5 | 17.9 | 17.7 | 10.0 | 9.1 |
| Tullnerfeld (386) | report | 4.9 | 11.4 | 12.0 | 7.9 | 7.2 |
| Grazer Feld (1056) | report | 6.2 | 3.4 | 3.6 | 3.6 | 3.3 |
| Klagenfurter Becken (1184) | report | 3.3 | 3.2 | 3.2 | 3.2 | 3.2 |
| Rheintal (878) | report | 1.1 | 2.4 | 2.4 | 2.3 | 2.0 |
| Score, decision half | | | 0.59 (1.01) | 0.56 (1.03) | 0.51 (0.83) | 0.60 (0.73) |
| Score, reported half | | | 0.52 (1.40) | 0.52 (1.42) | 0.44 (1.10) | 0.41 (1.01) |

(In brackets the geometric mean ratio.) Discharge of the gauges whose KGE moves by more than 0.01 in any variant (128;
medians, 1963-1992 / 1993-2023):

| Variant | Decision half | Reported half | Country median |
|---|---:|---:|---:|
| Without | 0.662 / 0.618 | 0.615 / 0.553 | 0.664 / 0.631 |
| 1 mm/day | 0.663 / 0.618 | 0.611 / 0.553 | 0.666 / 0.631 |
| 2 mm/day | 0.663 / 0.617 | 0.601 / 0.548 | 0.666 / 0.630 |
| 4 mm/day | 0.668 / 0.604 | 0.574 / 0.541 | 0.668 / 0.626 |
| 8 mm/day | 0.676 / 0.600 | 0.566 / 0.524 | 0.670 / 0.622 |

**Decision: 1 mm/day** (decision half 0.51, the best; discharge of the decision half unchanged). Recharge over 1993-2019
(mm/yr; `real_unit_water_balance`, final package):

| Unit (body) | Before (land runoff / recharge) | After (land runoff / recharge) | Published recharge |
|---|---:|---:|---|
| 390 (Marchfeld) | 38 / 33 | 16 / 54 | 48 (100 with the Danube) |
| 649 (Seewinkel) | 65 / 41 | 18 / 88 | 52 to 75 |
| 561 (Parndorfer Platte) | 23 / 32 | 0 / 56 | 55 |
| 260 (Weinviertel, March) | 27 / 33 | 12 / 48 | about 30 |
| 300 (Weinviertel, Danube) | 29 / 33 | 24 / 39 | about 30 |
| 386 (Tullnerfeld) | 47 / 39 | 15 / 71 | |
| 478 (Suedliches Wiener Becken) | 58 / 38 | 30 / 66 | 92 |
| 1133 (Leibnitzer Feld) | 154 / 232 | 153 / 232 | 318 to 381 |

The plains now recharge most of their seepage: Marchfeld and Parndorf within the published values, Seewinkel 1.2 to 1.7
times, the Weinviertel 1.3 to 1.6 times its regional value, the Suedliches Wiener Becken 0.7. The Leibnitzer Feld keeps
its donor (Lafnitz, 0.99 mm/day, above the table's value) and its 0.27 of the observed nitrate (the cell-size limit of
round 1).

## 3. River leakage: the fault and the retest

The season nitrate of several hundred mg/L with leakage on came from units with a reservoir: their request was taken from
the water body (the routing takes a withdrawal of such a unit from its body), a small reservoir emptied within days, and
its nitrate stood in a few cubic metres (unit 747: 9,400 mg/L on 26 April 1950, while its reach carried 0.5 to 3 mg/L).
Fixed: units with a lake or reservoir do not leak. New: cells whose steady head without leakage lies more than
`max_head_below_m` below their river are disconnected (terrace plateaus above incised valleys, judged once in the
spin-up). On top of the running surplus and 1 mm/day of gravel percolation (`K_b` 1e-5 m/s):

| Body (unit) | Half | Observed | No leakage | All cells | 10 m | 5 m |
|---|---|---:|---:|---:|---:|---:|
| Marchfeld (390) | decide | 11.0 | 10.1 | 9.0 | 9.0 | 9.9 |
| Weinviertel March (260) | decide | 11.3 | 10.8 | 10.7 | 10.8 | 10.8 |
| Wulkatal (601) | decide | 14.3 | 13.4 | 13.3 | 13.4 | 13.4 |
| Suedl. Wiener Becken (478) | decide | 5.9 | 8.7 | 5.4 | 6.7 | 6.7 |
| Traun-Enns-Platte (506) | decide | 8.5 | 5.2 | 2.3 | 5.2 | 5.2 |
| Leibnitzer Feld (1133) | decide | 7.5 | 2.0 | 2.0 | 2.0 | 2.0 |
| Inntal (891) | decide | 2.2 | 1.0 | 0.9 | 1.0 | 1.0 |
| Zentralzone (1070) | decide | 0.7 | 1.7 | 1.7 | 1.7 | 1.7 |
| Parndorfer Platte (561) | report | 20.6 | 11.2 | 11.2 | 11.2 | 11.2 |
| Weinviertel Danube (300) | report | 7.1 | 10.3 | 10.3 | 10.2 | 10.2 |
| Seewinkel (649) | report | 7.5 | 10.0 | 9.9 | 9.9 | 10.0 |
| Tullnerfeld (386) | report | 4.9 | 7.9 | 6.5 | 6.6 | 6.6 |
| Grazer Feld (1056) | report | 6.2 | 3.6 | 3.5 | 3.6 | 3.6 |
| Klagenfurter Becken (1184) | report | 3.3 | 3.2 | 2.8 | 3.2 | 3.2 |
| Rheintal (878) | report | 1.1 | 2.3 | 2.0 | 2.3 | 2.3 |
| Score, decision half | | | 0.51 (0.83) | 0.60 (0.68) | 0.49 (0.79) | 0.48 (0.80) |
| Score, reported half | | | 0.44 (1.10) | 0.41 (1.03) | 0.41 (1.07) | 0.41 (1.07) |

No reach exceeds 16 mg/L nitrate-N from the 1990s in any variant (round 1 with leakage: 250 to 630 mg/L). Every cell leaking
drowns the Traun-Enns-Platte again (5.2 -> 2.3 mg/L, observed 8.5); with the plateau cells disconnected, the Suedliches
Wiener Becken (8.7 -> 6.7, observed 5.9), the Marchfeld at 5 m (10.1 -> 9.9, observed 11.0) and the Tullnerfeld (7.9 ->
6.6, observed 4.9) take river water. **Decision: on, `max_head_below_m = 5`** (decision half 0.48 against 0.51 without,
reported half 0.41 against 0.44; `regions/common/groundwater.toml`). Country discharge with the final settings (surface
glacier bands, gravel percolation, leakage): KGE median 0.666 / 0.631 (round 1: 0.664 / 0.631); `build_country.py` passes
the leakage table to every country run.

## 4. Country glaciers on the 1969 surface

`build_country.py --steps glaciers` with `[glaciers] start_surface = true`: the GI 1 bands of the country grid (units-50,
Copernicus GLO-90 of the 2010s) raised by the ice lost until GI 4 (2015, rasterised for that), 20.5 m on average. The glacier
donor was recalibrated on the catchment with the donor settings (velocity reference 25 km2; DDS 1,500, batch 4, seeds 1-3,
`data/processed/oetztaler-ache-tumpen/donor-r9/`: objectives 0.9272, 0.9434, 0.9469) and its seed chosen by the recorded
rule of the country (`seeds` step: 0.5 x (calibration objective + median KGE 1963-1992 of the eleven served gauges)):

| Donor | Objective | Served KGE 1963-1992 (11) | Score | Served KGE 1993-2023 (17) |
|---|---:|---:|---:|---:|
| Round 8 donor (on the raised bands) | 0.9367 | 0.423 | 0.6801 | 0.769 |
| Seed 1 | 0.9272 | 0.482 | **0.7045** | 0.741 |
| Seed 2 | 0.9434 | 0.290 | 0.6167 | 0.740 |
| Seed 3 | 0.9469 | 0.406 | 0.6762 | 0.800 |

The rule picks seed 1, but its glaciers shrink faster still (ice and area below) and the served gauges lose in
1993-2023; the country glaciers are already too small. **The round-8 donor is kept**; the raised bands are adopted.
Glacier rivers (KGE 1963-1992 / 1993-2023):

| Gauge | Round 1 (bands on the terrain model) | Raised bands, round-8 donor | Raised bands, seed 1 | Final (with percolation and leakage) |
|---|---:|---:|---:|---:|
| Inn, Innsbruck | 0.884 / 0.935 | 0.885 / 0.935 | 0.864 / 0.892 | 0.887 / 0.936 |
| Inn, Imst | 0.898 / 0.903 | 0.898 / 0.903 | 0.892 / 0.930 | 0.898 / 0.904 |
| Inn, Prutz | 0.905 / 0.839 | 0.905 / 0.839 | 0.911 / 0.857 | 0.905 / 0.839 |
| Ötztaler Ache, Tumpen | 0.897 / 0.924 | 0.900 / 0.924 | 0.902 / 0.905 | 0.905 / 0.927 |
| Ötztaler Ache, Brunau | 0.844 / 0.842 | 0.847 / 0.846 | 0.865 / 0.855 | 0.842 / 0.841 |
| Ötztaler Ache, Huben | 0.806 / 0.814 | 0.804 / 0.819 | 0.777 / 0.799 | 0.798 / 0.812 |
| Ruetz, Krössbach | 0.794 / 0.766 | 0.797 / 0.769 | 0.766 / 0.741 | 0.794 / 0.768 |

Ice volume and area of all glaciers of the domain (start: the 1969 geometry on 1 January 1950; `country run
--glacier-out`, at the end of the hydrological year), against the Austrian inventories on the same grid (GI 2 1998,
GI 3 2006, GI 4 2015, rasterised for this check):

| | 1950 | 1969 | 1998 | 2006 | 2015 | 2023 | Mean balance 1963-1992 / 1993-2023 (mm w.e.) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Inventory area, km2 | | 542 (GI 1) | 470 | 413 | 329 | | |
| Round 1, km3 / km2 | 26.9 / 542 | 22.1 / 441 | 17.2 / 327 | 15.3 / 284 | 13.2 / 239 | 10.9 / 194 | -313 / -814 |
| Raised bands, round-8 donor (final) | 26.9 / 542 | 22.9 / 450 | 18.4 / 338 | 16.4 / 297 | 14.2 / 252 | 11.9 / 207 | -267 / -798 |
| Raised bands, seed 1 | 26.9 / 542 | 20.5 / 416 | 14.8 / 282 | 12.8 / 240 | 10.6 / 197 | 8.5 / 155 | -426 / -984 |

The raised surface keeps 11 to 13 km2 more ice area in every year, but the country glaciers still lose area far too fast
(252 against 329 km2 in 2015). Most of the gap opens before the inventory date: the run puts the 1969 outlines on 1950
and melts 92 km2 of them by 1969. Open: a start geometry for 1950 (or holding the inventory geometry until its year).

## 5. Passive campaign 1950-2025 on the re-exported package

`build_country.py --steps display` into this worktree's `data/export/austria` (percolation attributes, raised glacier
bands; leakage and running surplus are game code); `check_package.gd` and `smoke.gd` pass on it. GZUEV bodies over
2015-2019 from this run: decision half 0.48 (geometric mean ratio 0.80), reported half 0.41 (1.07); round 8 0.59 / 0.52.

| Period | Revenue | Cost | Debt | Day Zero | Deaths per 100,000 | Max reach nitrate N mg/L (unit) | Flood damage MEUR/yr |
|---|---:|---:|---:|---:|---:|---|---:|
| 1950s | 99 | 102 | 38 | 0 | 3.11 | 121.6 (73) | 91.0 |
| 1960s | 165 | 196 | 354 | 0 | 2.75 | 53.7 (73) | 256.4 |
| 1970s | 247 | 284 | 720 | 0 | 2.46 | 28.0 (73) | 200.1 |
| 1980s | 286 | 347 | 1332 | 0 | 2.18 | 17.0 (73) | 33.3 |
| 1990s | 400 | 467 | 2004 | 0 | 2.00 | 15.7 (481) | 454.9 |
| 2000s | 447 | 503 | 2569 | 0 | 1.92 | 11.5 (605) | 544.7 |
| 2010s | 420 | 473 | 3104 | 0 | 1.84 | 11.5 (605) | 193.8 |
| 2020s | 424 | 508 | 3629 | 0 | 1.78 | 11.9 (122) | 87.4 |

Against round 8: reach nitrate maxima 11 to 12 mg/L from 2000 (round 8: 17 to 19), deaths per 100,000 1.78 in the 2020s
(1.83), budget and debt within 1.5 % (debt 2025 3.63 against 3.67 bn EUR), no Day Zero.

## 6. What changed

- Game and country runs: running surplus of the leaching rule; percolation of sand and gravel (country package and
  country runs); river leakage on (5 m disconnection, no leakage below lakes and reservoirs).
- Country glaciers start from the 1969 bands on the 1969 surface; the glacier donor is unchanged (the recalibrated seeds
  are kept in `data/processed/oetztaler-ache-tumpen/donor-r9/` and `regions/austria/params/donor-calibration/oetztaler-ache-tumpen/r9/`).
- New tooling: `country run --glacier-out`, `--percolation-table`; `export_package --percolation-table`.

Gates: `cargo fmt --check`, clippy `-D warnings`, `cargo test --workspace`, ruff and the pipeline tests, `frontend/check.sh`,
`check_package.gd` and `smoke.gd` on the country package pass.
