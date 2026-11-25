# 2026-11-25: Round 8: nitrogen leaching by the precipitation surplus, homogenised Oetztal in the country forcing, Oetztal donor recalibrated


Branch `sim/country-calibration`. Decisions of the coordinator (2026-11-25, under the accuracy goal): the leached share
of the nitrogen surplus depends on the water; the Oetztal homogenisation goes into the country forcing with a
recalibrated glacier donor. Package `data/export/austria` re-exported after the weather refit on the homogenised
forcing (rank 800, fit 612 s, generator 483 s, 18 min at 6 threads, 9.2 GB peak).

## 1. Recharge of the Pannonian lowland

Model: mean recharge of the aquifer cell in the spin-up cycle (round 7 diagnostic `real_nitrate_carriers`). Published:
Wasserschatz Oesterreichs, Hintergrunddokument (BMLRT 2021, read by a research agent), and regional studies.

| Area | Model recharge mm/yr | Published mm/yr | Source |
|---|---:|---:|---|
| Parndorfer Platte | 33 | 55 (46 from P and PET) | Wasserschatz, regional studies, no edge inflow |
| Seewinkel | 35 | 52 to 75 | Wasserschatz 75 and 64, CWATM 52 (IIASA Tech Brief 2024) |
| Marchfeld | 31 | 48 (1988, soil water balance), 100 with Danube infiltration | Nachtnebel and Holzmann 1993; Wasserschatz |
| Weinviertel | 27 to 29 | about 30 | Wasserschatz (region) |
| Suedliches Wiener Becken | 36 | 92 (range below 25 to above 200) | Land NOe groundwater model 1993-2022 |
| Leibnitzer Feld | 191 | 318 to 381 | Land Steiermark 1993-2017 |

The model's recharge is about right in the Weinviertel and 0.5 to 0.7 of the published values elsewhere (Danube and
March infiltration, which the published Marchfeld value includes, is not recharge of the model's cell). Not changed: the
recharge comes from the calibrated hydrology; the low values raise the seepage concentration and are a reason why a
leached share independent of the water overestimates the east.

## 2. Leached share by the water, chosen on half of the GZUEV bodies

Rules (`nutrients.leaching_water`): constant 0.30; IPCC 2019 Refinement Tier 1 (FracLEACH applies where P/PET > 1, zero
in a dry climate; read in the IPCC chapter, Table 11.3 and its note); MITERRA-Europe precipitation surplus factor
(Velthof et al. 2009, sand and loam: below 50 mm 0.25, 50-100 0.5, 100-300 0.75, from 300 mm 1) on the unit's
precipitation surplus (runoff with groundwater drain, spin-up cycle). Passive campaign to 2019 for each, model = mean
nitrate-N of the unit's aquifer cell 2015-2019; observed = nitrate report 2024 (Zusatzband, table 4, 2015-2019 means,
nitrate converted with 14/62). Score: mean absolute natural log of model/observed (model floored at 0.1 mg/L).

| Body (unit) | Half | Observed | Constant | IPCC | Surplus | Surplus mm/yr | Factor |
|---|---|---:|---:|---:|---:|---:|---:|
| Marchfeld (390) | decide | 11.0 | 48.6 | 0.0 | 15.6 | 29 | 0.25 |
| Weinviertel, March (260) | decide | 11.3 | 30.5 | 0.0 | 15.3 | 52 | 0.5 |
| Wulkatal (601) | decide | 14.3 | 27.9 | 0.0 | 18.5 | 112 | 0.75 |
| Suedliches Wiener Becken (478) | decide | 5.9 | 16.8 | 0.2 | 10.9 | 141 | 0.75 |
| Traun-Enns-Platte (506) | decide | 8.5 | 9.3 | 2.3 | 7.1 | 110 | 0.75 |
| Leibnitzer Feld (1133) | decide | 7.5 | 2.2 | 0.1 | 2.0 | 317 | 1 |
| Inntal, Tirol (891) | decide | 2.2 | 1.0 | 1.0 | 1.0 | 1,164 | 1 |
| Zentralzone, Tirol (1070) | decide | 0.7 | 1.7 | 1.7 | 1.7 | 1,107 | 1 |
| **Score, decision half** | | | **0.90** | **3.13** | **0.59** | | |
| Parndorfer Platte (561) | report | 20.6 | 43.7 | 0.0 | 21.4 | 63 | 0.5 |
| Weinviertel, Danube (300) | report | 7.1 | 45.4 | 0.0 | 11.4 | 48 | 0.25 |
| Seewinkel (649) | report | 7.5 | 39.3 | 0.0 | 18.0 | 73 | 0.5 |
| Tullnerfeld (386) | report | 4.9 | 42.4 | 0.1 | 11.5 | 19 | 0.25 |
| Grazer Feld (1056) | report | 6.2 | 4.9 | 0.1 | 3.5 | 218 | 0.75 |
| Klagenfurter Becken (1184) | report | 3.3 | 3.5 | 3.0 | 3.2 | 381 | 1 |
| Rheintal (878) | report | 1.1 | 2.4 | 2.4 | 2.4 | 1,604 | 1 |
| **Score, reported half** | | | **1.07** | **3.26** | **0.52** | | |

Chosen: the surplus factor (`regions/austria/quality.toml`). The geometric mean ratio model/observed is 1.02 on the
decision half and 1.41 on the reported half (constant: 1.48 and 2.73). The IPCC rule leaves the Pannonian aquifers
without agricultural nitrate (P/PET of 0.45 to 0.6 with the uncorrected forcing precipitation), which the monitoring
contradicts. Remaining: the dry east still 1.5 to 2.4 times high in Seewinkel, Weinviertel (Danube) and Tullnerfeld
(Danube bank filtration dilutes the real groundwater; the model's recharge is low, section 1); Leibnitzer Feld 0.27
(recharge 0.6 of the published value, and the factor 1 at 317 mm). The catchment packages take the same rule; the Ybbs
units have surpluses far above 300 mm (factor 1, unchanged). Packages `ybbs-opponitz` and `ybbs-greimpersdorf` were
re-exported in the worktree (`data/export/`), `check_package.gd` passes on both.

## 3. Oetztal homogenisation in the country forcing

`build_country.py --steps homogenise` with `[[homogenise]] reference = 66, upstream_of_hzb = 201434`: the ten units above
Tumpen, eight adjusted (winter factors 1.31 to 1.71 before 1968, 1.21 to 1.40 up to 1978; summer 1.10 to 1.25 and
1.02 to 1.07), the same breaks as in the catchment forcing.

Screen of the other high-Alpine units (mean elevation above 2,100 m, Austrian) against their nearest long GeoSphere
station within 20 km (`--test-only 1`, eleven stations downloaded to `data/raw/geosphere-daily/`):

| Reference (id) | Units | Breaks |
|---|---|---|
| Obergurgl (66), also Pitztal unit 1071 | 1071 | 1970, winter factor 1.25 (outside the Oetztal; not adjusted) |
| Umhausen (136) | 985, 986, 1026, 1028 | 1981 in 1026 and 1028 (1.09 to 1.16) |
| Galtuer (28) | Paznaun, Silvretta (6) | 1967, 1974, 1988 (0.78 to 1.50); the reference is a combined record (substation to 1989) |
| Brenner (16) | 3 | 1980, 0.90 (combined record, substation to 1992) |
| Rudolfshuette (82) | 5 | 1981, 0.75 to 0.79 (combined record: Weisssee 1961-1978) |
| St. Jakob im Defereggen (185) | 8 | 1968, 1.07 to 1.12 |
| Nauders (121), Kals (43), Bad Gastein (7), St. Anton (119) | 1 each | single breaks, factors 0.86 to 1.19 |
| Krimml (47), Sonnblick (213) | 3 | none |

Only the Oetztal has independent evidence (the level Vernagtferner winter balance and Obergurgl gauge, round of
2026-11-25 on the catchment); elsewhere the references changed stations themselves, so the screen does not decide
which series moved. Not adjusted; candidates for a check against glacier or snow-course data.

## 4. Oetztal donor recalibrated

On the homogenised catchment forcing (`data/processed/oetztaler-ache-tumpen/units-200/forcing`, homogenised since the
merge of the glacier work), DDS 1,500 evaluations, batch 4, seeds 1-3, layered soil, velocity reference 25 km2,
degree-day glacier model with firn, objective `kge-logkge-mam7-balance-var`, calibration 1963-1992. Runs in
`data/processed/oetztaler-ache-tumpen/donor-r8/`, installed as `donor-calibration/oetztaler-ache-tumpen/seed-1..3`
(the round-7 seeds in `donor-calibration-r7/`); seed chosen by the recorded rule (step `seeds`).

| | Objective | KGE cal / val | VF balance cal / val (obs -149 / -875) | HEF balance cal / val (obs -380 / -1137) | Median served KGE 1963-1992 (11 gauges) | Score |
|---|---:|---:|---:|---:|---:|---:|
| Before (seed 2, unhomogenised) | 0.9232 | 0.907 / 0.893 | -147 / -901 | -633 / -957 | 0.101 | 0.5121 |
| Seed 1 (kept) | 0.9367 | 0.929 / 0.906 | -143 / -895 | -596 / -982 | 0.423 | 0.6798 |
| Seed 2 | 0.9395 | 0.935 / 0.931 | -96 / -887 | -563 / -954 | 0.298 | 0.6186 |
| Seed 3 | 0.9414 | 0.948 / 0.926 | -145 / -944 | -669 / -1010 | 0.417 | 0.6790 |

The other sets kept their seeds (their selection runs were reused).

Country validation (`validation-r8-final`, all sets, homogenised country forcing): KGE median 0.663 (1963-1992, 170
gauges) and 0.631 (1993-2023, 219 gauges), round 6: 0.662 and 0.624. Gauges served by the Oetztal set, 1993-2023:
Tumpen 0.812 to 0.924, Innsbruck 0.885 to 0.935, Magerbach 0.897 to 0.948, Trisanna at See 0.13 to 0.46, Gerlosbach
0.05 to 0.34, Ruetz 0.67 to 0.77; Huben 0.845 to 0.814 and Brunau 0.892 to 0.842 lower; the Ziller and Zemmbach gauges
(hydropower diversions) stay far below zero.

## 5. Passive campaign 1950-2025

| Period | Revenue | Cost | Debt | Day Zero | Max reach nitrate N mg/L (unit) | Flood damage MEUR/yr |
|---|---:|---:|---:|---:|---|---:|
| 1950s | 99 | 102 | 37 | 0 | 121.6 (73) | 91 |
| 1960s | 165 | 197 | 361 | 0 | 53.7 (73) | 261 |
| 1970s | 247 | 284 | 728 | 0 | 28.0 (73) | 200 |
| 1980s | 286 | 348 | 1,343 | 0 | 18.3 (605) | 34 |
| 1990s | 400 | 467 | 2,019 | 0 | 19.0 (605) | 452 |
| 2000s | 446 | 504 | 2,596 | 0 | 17.5 (605) | 544 |
| 2010s | 420 | 474 | 3,140 | 0 | 17.0 (605) | 194 |
| 2020s | 424 | 509 | 3,672 | 0 | 17.4 (605) | 88 |

Against round 7: reach nitrate maxima from 35-43 to 17-19 mg/L from 1980; deaths per 100,000 slightly lower (2020s 1.83
against 1.89, nitrate in drinking water); budget and debt within 0.6 %; no water shortage of the capital in 304
seasons. Worst flood beyond 300 years in every decade from the 1960s, as in round 7.

Gates: `cargo fmt --check`, clippy `-D warnings`, `cargo test --workspace`, `frontend/check.sh` pass; `check_package.gd`
passes on the country package and the re-exported `ybbs-greimpersdorf`, `smoke.gd` on the country package. The
Oetztal catchment package fails `check_package.gd` on main too (it is a glacier package without demand, climate and
sites exports); not changed.
