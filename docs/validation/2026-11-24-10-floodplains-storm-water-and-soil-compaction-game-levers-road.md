# 2026-11-24: floodplains, storm water and soil compaction (game levers, roadmap item 14)

Effect of the new levers (`docs/modules/floodplains.md`, `stormwater.md`, `soil.md`) in the game loop on the two Ybbs
packages, same observed weather with and without the orders, 292 seasons from spring 1950, recorded from 1954 (after the
build times) to 2023: `UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_SEASONS_CHECK=292 cargo test --release -p upstream-godot
measure_flood_land -- --include-ignored --nocapture` (`UPSTREAM_DATA` selects the package). Scenarios, each alone against the
base (which carries the compaction path):

- floodplain: every own unit's whole restorable floodplain reconnected (Greimpersdorf 2,206 ha = 2.1 % of the area, capex
  110 MEUR; Opponitz 1,121 ha, 56 MEUR);
- polder: the same land diked as polders instead (66 Mm3, 265 MEUR; 33 Mm3, 134 MEUR);
- storm: retention, unsealing and separation for a quarter of the sealed area of every town unit (246 ha and 39 ha sealed);
- soil: the strict soil-protection law and a soil-care programme on every unit with fields (50,284 ha, 5.0 MEUR capex and
  7.5 MEUR a year; Opponitz 14,813 ha);
- no path: the field compaction held at the calibration reference (0.19) instead of the path (0.05 in 1950 to 0.35 in 2020).

| Scenario | Greimpersdorf: mean annual outlet max (m3/s) | largest | flood repair (MEUR, 1954-2023) | recharge (mm) | Opponitz: mean annual outlet max | largest | flood repair | recharge |
|---|---|---|---|---|---|---|---|---|
| base | 231.3 | 587.8 | 306.0 | 7,292 | 152.8 | 407.0 | 419.2 | 1,858 |
| floodplain | 199.9 (-13.6 %) | 534.6 | 177.7 (-42 %) | 7,341 (+0.7 %) | 134.4 (-12.1 %) | 390.3 | 305.3 (-27 %) | 1,917 (+3.2 %) |
| polder | 222.5 (-3.8 %) | 407.2 (-31 %) | 27.6 (-91 %) | 7,294 | 147.8 (-3.3 %) | 355.3 (-13 %) | 87.0 (-79 %) | 1,861 |
| storm | 231.3 (0.0 %) | 587.8 | 305.9 | 7,312 (+0.3 %) | 152.8 | 407.0 | 419.2 | 1,863 |
| soil | 231.0 (-0.1 %) | 578.5 (-1.6 %) | 298.8 (-2.4 %) | 7,296 | 152.8 | 406.4 | 418.2 | 1,858 |
| no path | 231.0 (-0.1 %) | 580.9 | 295.9 (-3.3 %) | 7,294 | 152.8 | 406.7 | 418.8 | 1,858 |

Outlet mean flow changes by less than 0.03 % in every scenario. At the unit with the most restorable floodplain the mean
annual maximum falls by 11.9 % (Greimpersdorf unit 10) and 10.3 % (Opponitz unit 8), inside the -10 to -16 % of Acreman et
al. 2003 (table 1) for a reconnected reach and below the up to -17 % of active Danube floodplains for a 100-year flood (Eder et
al. 2024): the reference check of the floodplain share `a = 0.5`. Polders, opening at the 10-year flood, leave the frequent
floods alone and cut the large ones (largest flood -31 % and -13 %), so they remove most of the flood repair.

Storm water: the towns are 0.2 % (Greimpersdorf) and 0.08 % (Opponitz) of the land, so the urban measures do not move the
daily river peaks; they add recharge (+20 mm and +5 mm over the 70 years) and cut the combined-sewer overflow load of the
served units (overflow factor 0.33 for a quarter each of retention, unsealing and separation;
`actions::flood_land_tests::storm_water_orders_reach_the_basin_and_the_overflows`).

Compaction acts on summer storms on fields, not on the annual floods of the Ybbs (long rain and snowmelt). One 60 mm summer
storm on the unit with the most farmland after the first summer of 1950 (`measure_compaction_storm`):

| Field compaction | Greimpersdorf unit 0 (37 % crop, 43 % grass): runoff of the day (mm) | basin (mm) | Opponitz unit 13 (51 % grass): unit (mm) | basin (mm) |
|---|---|---|---|---|
| 0.05 (path 1950) | 9.3 | 3.9 | 6.5 | 5.1 |
| 0.19 (calibration reference) | 13.2 | 4.9 | 7.3 | 5.5 |
| 0.35 (path 2020) | 18.2 | 6.3 | 8.3 | 6.1 |
| 0.08 (2020 with the strict law and a soil-care programme) | 10.2 | 4.1 | 6.7 | 5.2 |

The law and the programme together take back most of the rise since 1950 (-44 % of the storm-day runoff of the Greimpersdorf
field unit against 2020); grassland units respond less (exposure 0.5). Water balance closed to below 1e-3 mm per season in
every run.
