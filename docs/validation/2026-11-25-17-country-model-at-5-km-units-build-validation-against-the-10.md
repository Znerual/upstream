# 2026-11-25: Country model at 5 km units: build, validation against the 10 km network, weather by change factors, game timings

Branch `sim/country-5km`. Decision of 2026-11-25: a finer Austria map for machines that carry it, the 10 km package kept
for weaker ones. Model and build: `docs/modules/country.md`, section 7; weather: `docs/modules/weather-generator.md`,
"Finer networks"; game: `frontend/README.md`, "Map detail".

## 1. Build

`uv run --project pipeline python -I pipeline/build_country.py regions/austria/country-5km.toml` with the steps network,
glaciers, gauges, climate (with homogenise), boundaries, waterbodies, supply, regionalise, validate, population, landcover,
moisture, hydropower, loads, irrigation, wetlands, sediment, ecology, climate_patterns (copied from the 10 km folder: the
patterns are fitted over the box), weather and display. Not run: zones and seeds (the donor and zone sets are reused).

| Step | 10 km (1,216 units) | 5 km (4,776 units) |
|---|---|---|
| Network | 130,784 km2, 36 outlets | the same domain, 73 outlets; slivers merged below a quarter block |
| Owners | 789 Austria, 285 Germany, 104 Czechia ... | 3,085 Austria, 1,112 Germany, 424 Czechia, 76 Slovakia, 43 Hungary, 17 Italy, 10 Switzerland, 7 Slovenia, 2 Liechtenstein |
| Forcing | 153 units on the scaled reanalysis, 288 on HYRAS-DE | 608 (12.7 %) and 1,110; HYRAS matching factor 1.035 (10 km 1.045); check 1991-2020 precipitation bias 0.1 %, daily r 0.848 |
| Glaciers 1969 | 541.6 km2 | 541.6 km2 in 184 units, 4,918 bands |
| Water bodies | 189 on the network | 288 (53 dropped for sharing a unit); 235 enter the country runs |
| Validation gauges placed | 227 | 305 |
| Weather generator | fit, rank 800 (9.2 GB, 18 min) | the 10 km generator with change factors (6 s, 6 GB) |
| Package | 1.0 GB | 3.4 GB: forcing 2.9 GB, climate 332 MB (generator 340 MB linked, change factors 5 MB), landscape 110 MB |
| Settlements / industrial sites | 795 / 1,071 | 795 / 1,102 |

New data on disk: 5.8 GB forcing (adjusted and raw), 3.4 GB package, about 1 GB of layers. The SPARTACUS (22 GB) and
HYRAS-DE (15 GB) exports were made for the forcing step and deleted after it: the year folders of SPARTACUS in the 10 km
folder of main are self-referencing links (`data/processed/austria/spartacus-raw/1961 -> .../spartacus-raw/1961`), so the
10 km forcing can not be rebuilt from main as it stands either, and main holds no HYRAS-DE export. The ERA5-Land nodes
were shared (same domain cells).

Regionalisation: area of each parameter set, per cent of the domain, 10 / 5 km: Bavarian molasse 14.6 / 14.6, Grosse
Rodl 10.8 / 11.9, Gurk 9.5 / 9.7, north-east 9.6 / 9.8, Goellersbach 9.0 / 9.1, Lafnitz 7.8 / 6.8, Traun 7.2 / 6.7,
Kainach 6.0 / 6.1, Kamp 5.8 / 5.6, Oetztal 5.3 / 5.0, Liesing 4.4 / 4.4, Bregenzerach 4.0 / 4.9, Ybbs above Opponitz
3.4 / 3.7, Ybbs below Opponitz 2.6 / 1.8. The donor assignment (footprints, similarity with proximity), the zone rules
(owner, upstream point, mean elevation below 800 m) and the aquifer patterns (each set at its level over the units it
serves) carry over without change; the donor mix above single gauges is within 4 points (Zeltweg: Gurk 75 / 71 %,
Kainach 19 / 22 %; Donauwoerth: Bavarian molasse 80 / 81 %).

## 2. Discharge against the gauges

Both networks run with this branch's binary (`upstream-cli country run`, spin-up as the game, water bodies and tunnels);
the 10 km run reads main's units, forcing and regionalisation (`data/processed/austria-10km-ref/run.sh`, output in its
own folder). The 10 km gauges table of main predates the Munich summation gauge, so Munich is the channel gauge there and
the summation gauge at 5 km (neither is in the common set). Tables by `pipeline/compare_country_validation.py`; gauges
with ten years or more in the period.

| Period | 10 km n | 10 km median | 5 km n | 5 km median | common n | 10 km | 5 km | share > 0.5 10 / 5 km |
|---|---|---|---|---|---|---|---|---|
| 1963-1992 | 170 | 0.663 | 240 | 0.684 | 168 | 0.665 | 0.704 | 72 / 80 % |
| 1993-2023 | 219 | 0.631 | 296 | 0.653 | 214 | 0.633 | 0.658 | 70 / 75 % |

The 72 (1963-1992) and 82 (1993-2023) gauges scored only at 5 km (no 10 km outlet within 20 % of their area; median area
170 km2) have medians of 0.62 and 0.63.

Medians of r, alpha, beta and log-flow KGE on the common gauges, 10 / 5 km:

| Period | Area | n | r | alpha | beta | log KGE |
|---|---|---|---|---|---|---|
| 1963-1992 | < 500 km2 | 91 | 0.752 / 0.763 | 1.044 / 1.007 | 0.989 / 0.998 | 0.514 / 0.573 |
| 1963-1992 | 500-2500 km2 | 47 | 0.838 / 0.853 | 1.045 / 1.003 | 0.967 / 0.975 | 0.737 / 0.777 |
| 1963-1992 | >= 2500 km2 | 30 | 0.899 / 0.912 | 1.132 / 1.114 | 1.018 / 1.011 | 0.821 / 0.859 |
| 1993-2023 | < 500 km2 | 110 | 0.736 / 0.771 | 1.085 / 1.039 | 1.037 / 1.029 | 0.450 / 0.565 |
| 1993-2023 | 500-2500 km2 | 63 | 0.793 / 0.818 | 1.034 / 0.976 | 0.984 / 0.986 | 0.722 / 0.765 |
| 1993-2023 | >= 2500 km2 | 41 | 0.871 / 0.875 | 1.032 / 0.997 | 0.994 / 0.992 | 0.832 / 0.860 |

By region (hydrographic service of the gauge; common gauges):

| Region | 1963-1992 n | 10 km | 5 km | 1993-2023 n | 10 km | 5 km |
|---|---|---|---|---|---|---|
| Bavaria (GKD) | 5 | 0.84 | 0.90 | 5 | 0.88 | 0.89 |
| Burgenland | 8 | 0.56 | 0.53 | 13 | 0.47 | 0.48 |
| Carinthia | 20 | 0.69 | 0.69 | 25 | 0.63 | 0.61 |
| Danube (viadonau) | 5 | 0.78 | 0.81 | 8 | 0.80 | 0.82 |
| Lower Austria | 30 | 0.49 | 0.49 | 39 | 0.52 | 0.53 |
| Salzburg | 13 | 0.68 | 0.72 | 16 | 0.59 | 0.66 |
| Styria | 29 | 0.71 | 0.73 | 37 | 0.62 | 0.65 |
| Tyrol | 26 | 0.62 | 0.73 | 34 | 0.68 | 0.74 |
| Upper Austria | 28 | 0.66 | 0.75 | 31 | 0.64 | 0.76 |
| Vorarlberg | 4 | 0.77 | 0.79 | 6 | 0.70 | 0.71 |

By catchment size (published area; common gauges): the small catchments gain most.

| Area km2 | 1963-1992 n | 10 km | 5 km | 1993-2023 n | 10 km | 5 km |
|---|---|---|---|---|---|---|
| 100-250 | 43 | 0.51 | 0.64 | 59 | 0.52 | 0.57 |
| 250-500 | 48 | 0.61 | 0.64 | 51 | 0.52 | 0.60 |
| 500-1000 | 26 | 0.70 | 0.76 | 38 | 0.59 | 0.61 |
| 1000-2500 | 21 | 0.70 | 0.76 | 25 | 0.71 | 0.73 |
| >= 2500 | 30 | 0.80 | 0.82 | 41 | 0.80 | 0.83 |

The Danube and the main rivers, KGE 10 / 5 km (1963-1992; 1993-2023), alpha and beta of 5 km in 1993-2023:

| Gauge | 1963-1992 | 1993-2023 | alpha / beta |
|---|---|---|---|
| Danube at Donauwoerth | 0.84 / 0.77 | 0.86 / 0.80 | 1.10 / 1.17 |
| Danube at Kelheim | 0.82 / 0.90 | 0.88 / 0.92 | 1.00 / 1.01 |
| Danube at Schwabelweis | 0.92 / 0.94 | 0.91 / 0.91 | 0.93 / 1.02 |
| Danube at Hofkirchen | 0.87 / 0.91 | 0.89 / 0.89 | 0.92 / 0.98 |
| Danube at Achleiten | - | 0.77 / 0.82 | 1.15 / 1.04 |
| Danube at Aschach | 0.64 / 0.69 | 0.74 / 0.79 | 1.18 / 1.06 |
| Danube at Kienstock | 0.78 / 0.81 | 0.82 / 0.84 | 1.11 / 1.03 |
| Danube at Hainburg | 0.78 / 0.81 | 0.81 / 0.82 | 1.12 / 1.04 |
| Inn at Innsbruck | 0.88 / 0.91 | 0.94 / 0.95 | 1.01 / 0.99 |
| Inn at Kirchbichl | 0.81 / 0.84 | 0.89 / 0.91 | 1.05 / 1.00 |
| Inn at Schaerding | 0.61 / 0.65 | 0.73 / 0.77 | 1.19 / 1.06 |
| Isar at Plattling | 0.50 / 0.63 | 0.60 / 0.71 | 1.21 / 0.92 |
| Salzach at Oberndorf | 0.76 / 0.85 | 0.83 / 0.86 | 0.97 / 0.96 |
| Enns at Steyr | 0.79 / 0.81 | 0.80 / 0.83 | 0.93 / 0.91 |
| Traun at Wels | 0.75 / 0.80 | 0.79 / 0.83 | 1.12 / 1.07 |
| Mur at Zeltweg | 0.81 / 0.67 | 0.65 / 0.55 | 0.74 / 0.73 |
| Mur at Graz | 0.88 / 0.89 | 0.82 / 0.85 | 0.97 / 1.01 |
| Mur at Mureck | 0.85 / 0.86 | 0.81 / 0.83 | 0.96 / 0.93 |
| Drau at Amlach | 0.73 / 0.77 | 0.77 / 0.78 | 1.19 / 1.00 |
| Drau at Lavamuend | - | 0.68 / 0.66 | 1.31 / 1.07 |
| Rhine at Lustenau | 0.68 / 0.70 | 0.78 / 0.79 | 1.09 / 1.14 |
| March at Angern | 0.86 / 0.86 | 0.75 / 0.74 | 1.19 / 1.16 |

Halves (gauges sorted by number, every second one; no choice was made on them, they show that the gain is not carried by
a few gauges): common-gauge medians 0.690 -> 0.708 and 0.656 -> 0.676 on the first half, 0.653 -> 0.689 and 0.626 ->
0.640 on the second.

Reading:

- Better at 5 km: the median over the common gauges by 0.039 and 0.025, every region but Burgenland and Carinthia (within
  0.03 either way), every size class, the Danube from Kelheim to Hainburg, the Inn, the Salzach, the Isar at Plattling.
  The small catchments gain most (100-250 km2: +0.13 and +0.05); the gain is in the timing and the low flows (r, alpha,
  log-flow KGE), not in the volume (beta unchanged). The 5 km units have the size of the units the donors were calibrated
  on (5 km blocks of the 25 m terrain; velocity reference 25 km2, the mean unit area at 5 km): the calibrated velocities,
  the reach cascade and the aquifer links now act at the scale they were fitted on, and small gauges get an outlet near
  their own catchment instead of the nearest 100 km2 block.
- Worse at 5 km: the Danube at Donauwoerth (beta 1.11 -> 1.17: the Bavarian molasse zone, calibrated on the 10 km units,
  now holds 662 units below 800 m mean elevation instead of 182, the same area share), the Mur at Zeltweg (beta 0.88 ->
  0.73 with the same donor mix: the upper Mur is drier at 5 km), Burgenland by 0.03 in 1963-1992.
- No structural loss from the unit size was found (alpha falls towards 1 in every size class, beta is unchanged), so no
  scaling rule for velocity or aquifer level was changed and the parameter sets stay as calibrated; a recalibration of the
  Bavarian zone on the 5 km units would address Donauwoerth.

## 3. Weather of the 5 km units

The generator is not fitted on 4,776 units: the fit grows with the square of the units in memory (9.6 GB at 1,216 units,
about 100 GB at 4,776). The 10 km generator (rank 800 of the residual field as chosen by its storage validation, entry
2026-11-25-08) generates on its 1,216 units, and every 5 km unit takes its parent's day through monthly change factors
fitted on 1961-2023 (`upstream-cli weather downscale`; precipitation ratio 0.56 to 2.37, maximum temperature -9.4 to
+5.6 C, the high Alpine units below their valley parents). What the method leaves out is the variability between the 5 km
units of one parent; the observed 5 km forcing shows how small it is (1991-2020, 10,564 pairs of units with the same
parent): daily precipitation r median 0.986 (10th percentile 0.906), day-to-day change of the maximum temperature r
0.989, agreement of wet and dry days (1 mm) median 0.968 (10th percentile 0.921). Generated siblings have r = 1 by
construction. The gridded data are smooth at this scale, so the loss is small; it is largest in the Alpine units with
the 10th-percentile pairs.

## 4. Game

CPU path, release build, rayon pool of 6 threads, shared machine (`real_campaign_season_time`, `smoke.gd`, xvfb game
start):

| | 10 km (1,216 units) | 5 km (4,776 units) |
|---|---|---|
| Load and spin-up, flood-record cache valid | 6 s (entry 2026-11-25-08) | 80 s |
| Load and spin-up without the cache | 75 s | 412 s |
| Campaign season (mean of 8) | 1.03 s | 5.4 s; 4.5 s after the parallel cholera mixing |
| Preview of a reservoir (ghost bands) | 17 s | 75 s; 67 s after the parallel mixing |
| Peak memory, one campaign (load, 8 seasons, preview) | 3.5 GB | 11.5 GB |
| Peak memory, `smoke.gd` (two simulations at once) | - | 20.8 GB |

Checks on the 5 km package: `check_package.gd` PACKAGE OK, `smoke.gd` SMOKE OK (spin-up 3 cycles, converged), the xvfb
game start with a screenshot (package loaded in 81 s, map built in 1.8 s). The map's labels (towns, borders) are the
same as at 10 km and readable; the season report groups the per-unit messages (about 2,000 a season against 500).
`frontend/check.sh` passes on the default package, with the map-detail start screen walked by the theme checks.

The cholera mixing (`quality::epidemic::Mixing::force`, a dense 4,776 x 4,776 matrix read twice a day) runs on the rayon
pool with the same sums; the rest of the season grows about linearly with the units. A season of 4.5 s is far above the
budget of 0.5 s (`docs/modules/country.md`, 1.5): the 5 km package is for strong machines and the GPU core.

## 5. Passive campaign and groundwater nitrate

Passive campaign (`real_campaign_report_of_a_passive_player`, seed 1). The 10 km run went to 2025 (304 seasons in 444 s,
2.0 GB); the 5 km run was stopped after the 1990s for the token budget (about 6 minutes a decade), so the groundwater
nitrate of the GZUEV bodies (2015-2019) is not compared yet (prepared: `UPSTREAM_GW_UNITS` with the 5 km children of each
10 km body unit from `weather/downscale.csv`, aggregated by cells). The 10 km run reproduces round 8 (Marchfeld 15.6,
Parndorfer Platte 21.4 mg/L nitrate-N).

| Decade | Revenue / cost / debt 10 km | 5 km | Served / public / all % 10 km | 5 km | Day Zero seasons 10 / 5 km | Max reach nitrate-N 10 / 5 km | Population 10 / 5 km |
|---|---|---|---|---|---|---|---|
| 1950s | 99 / 102 / 37 | 97 / 101 / 37 | 37.3 / 99.5 / 85.7 | 37.0 / 99.5 / 84.2 | 0 / 0 | 122 / 125 | 7.28 / 7.16 M |
| 1960s | 165 / 197 / 361 | 169 / 204 / 382 | 52.6 / 99.7 / 92.1 | 52.2 / 99.6 / 90.9 | 0 / 0 | 54 / 120 | 7.57 / 7.43 M |
| 1970s | 247 / 284 / 728 | 259 / 293 / 725 | 65.7 / 99.7 / 94.1 | 65.3 / 99.7 / 93.2 | 0 / 0 | 28 / 82 | 7.77 / 7.62 M |
| 1980s | 286 / 348 / 1,343 | 297 / 355 / 1,306 | 76.3 / 99.7 / 95.1 | 75.7 / 99.5 / 94.2 | 0 / 0 | 18 / 67 | 7.95 / 7.78 M |
| 1990s | 400 / 467 / 2,019 | 405 / 482 / 2,076 | 83.4 / 99.7 / 95.6 | 82.0 / 98.5 / 93.7 | 0 / 11 | 19 / 74 | 8.23 / 8.05 M |

Reading: budget, served shares and electricity follow the 10 km package within a few per cent. Open: (1) the population
of the player's own units is 2 % lower (a unit belongs to the country holding most of its cells; at 5 km more border cells
go to the neighbours); (2) 11 Day Zero seasons in the 1990s (none at 10 km): the capital's units are smaller and so are
their own sources; (3) the highest season nitrate of a reach is 2 to 4 times the 10 km value from the 1960s, in a 59 km2
side stream north of Munich (unit 1793, 21 % built up) and later unit 303: small urban side streams no longer mix into
the large river of a 10 km unit. Before the plant outfalls were snapped to their receiving river
(`loads_plants_hydrowaste.py --upstream`), the Munich East plant sat in a 15 km2 headwater and gave 2,384 mg/L in the
1950s.
