# Validation log

Results of the simulation against observations, newest first. Scores are daily KGE and NSE
(Kling-Gupta and Nash-Sutcliffe efficiency, 1 = perfect). Calibration by DDS on 1963-1992,
validation on 1993-2023, unless stated. Gauge: Ybbs at Opponitz (eHYD HZB 207654,
506.9 km2).

## 2026-11-24: steady-state spin-up, twelve donors and parameter zones (country model, 1,216 units)

Decisions of 2026-11-24, in this order: (1) start the groundwater heads from a steady state (no aquifer cap, no relaxed
spin-up criterion), in the simulation so that the country runs and the game package both use it; (2) rerun the
regionalisation and validation on the extended domain (1,216 units) with all donors, after adding a donor for the western
flysch; (3) calibrate parameter zones for the Bavarian molasse and the north-east and assign them to the foreign units.
Ownership of the units stays by area. Branch `sim/country-calibration`; outputs in `data/processed/austria/` (folders named
below), the flysch donor in `data/processed/bregenzerach-au/`.

### 1. Steady-state spin-up

`docs/modules/groundwater.md`. The aquifer heads are set to the steady state of a spin-up cycle's mean recharge
(pseudo-transient continuation with Newton steps, `Aquifer::steady_state`) after the first cycle and after any later cycle
whose recharge still changed by more than the tolerance; the active storage is measured against the water below the steady
heads. The spin-up now also rewinds the boundary-inflow series with the calendar (they ran on through the spin-up, so a
package's cut inflows were shifted by the spin-up length). The country run (`country run`) spins up the same way over the
first year (`--spinup-years`, default 1).

| Model | Before | After |
|---|---|---|
| Country package, `smoke.gd` spin-up | not converged after 40 cycles, still -10 mm per cycle | eleven donors: 3 cycles (2 steady starts), last change 2.3 mm of 591 mm; final package with the zones: 4 cycles (3 steady starts), 1.1 mm of 594 mm; `smoke.gd` passes |
| Country run, 1,216 units | no spin-up (heads at the drain levels in 1950) | twelve donors: 3 cycles, steady storage error 0.22 mm; with the zones: 5 cycles, 0.49 mm; 2 to 7 s |
| Opponitz package (`frontend/check.sh`) | converged | converged, `check.sh` passes |

Effect on the scores (twelve donors, cold start against the steady start): the median KGE is unchanged (0.639 / 0.603
against 0.638 / 0.603); single gauges change by at most 0.03 in 1963-1992 and 0.013 in 1993-2023, mostly in the thick Traun
and Liesing aquifers, whose steady heads lie below the drain levels (Traun at Steeg beta 0.92 -> 0.87 in 1963-1992). The 13
years before 1963 removed most of the transient; the game, which starts in 1950, needed the steady state.

### 2. Donor for the western flysch: Bregenzerach at Au

eHYD 200253, 147.1 km2, record from 1951 (`regions/austria/catchments/bregenzerach-au.toml`). On the country grid 45 %
Rhenodanubian flysch (the largest class), 28 % carbonate rock and 19 % Helvetic margin sediments; the only gauge with
more flysch, the Frutz at Laterns (83 %), drains 33 km2, less than half a 10 km unit, so it could not give the
regionalisation its attributes. Built and calibrated like the seven donors of 2026-11-24 (layered soil,
`kge-logkge-mam7`, 3000 DDS runs, 1963-1992 / 1993-2023):

| Seed | Objective | Cal. KGE / NSE / NSE(log) | Val. KGE / NSE / NSE(log) | Val. MAM7 sim/obs m3/s |
|---|---|---|---|---|
| 1 | 0.932 | 0.883 / 0.773 / 0.828 | 0.843 / 0.701 / 0.769 | 1.28 / 1.30 |
| **2 (kept)** | **0.934** | **0.889 / 0.779 / 0.825** | **0.860 / 0.717 / 0.767** | 1.05 / 1.30 |
| 3 | 0.928 | 0.880 / 0.772 / 0.813 | 0.843 / 0.691 / 0.751 | 1.40 / 1.30 |

Selected: field capacity 543 mm, beta 12.9, snow correction 1.27, rain correction 1.08, velocity 0.13 m/s (at the bound),
topsoil share 0.32, infiltration capacity 499 mm/day (at the bound), uptake_critical 0.98, karst 29 % of the area. The
similarity gives it 63 units (6,418 km2): 28 Austrian (23 in Vorarlberg, 4 in the Lech valley and the Ausserfern, 1 in the Hohe Tauern), 33 German (the Allgaeu and the
Bavarian Alpine rim) and 2 Swiss; before, 34 of them took the Oetztal set and 12 each the Gurk and Traun sets.

| Gauges (same set) | Period | n | 11 donors | 12 donors |
|---|---|---|---|---|
| Vorarlberg | 1963-1992 | 4 | 0.54 | 0.76 |
| Vorarlberg | 1993-2023 | 7 | 0.50 | 0.66 |
| Tyrol | 1963-1992 | 26 | 0.39 | 0.56 |
| Tyrol | 1993-2023 | 34 | 0.60 | 0.63 |

Bregenzerach at Au 0.53 / 0.50 -> 0.82 / 0.79, at Kennelbach 0.72 / 0.75 -> 0.75 / 0.69 (beta 1.15 -> 0.95), Ill at
Gisingen 0.55 / 0.54 -> 0.76 / 0.66, Rhine at Lustenau 0.50 / 0.61 -> 0.68 / 0.75.

### 3. Regionalisation and validation on 1,216 units with all donors

`build_country.py --steps regionalise,validate`, the same 1,216 units, forcing, cut inflows and 227 placed gauges as in the
entry "country model with the returning rivers" below. Runs: `validation-extended-4donors` (that entry: four donors, no
spin-up), `validation-11donors` (the eleven donors of the entry "layered soil and new donors", steady-state spin-up) and
`validation-12donors` (with the Bregenzerach). Median KGE over the gauges with 10 years or more:

| Run | Gauges | Median KGE 1963-1992 / 1993-2023 | Quartiles 1993-2023 | KGE > 0.5 (1993-2023) |
|---|---|---|---|---|
| 909 units, 11 donors (entry "layered soil and new donors") | 167 / 219 | 0.606 / 0.561 | 0.364 / 0.695 | 61 % |
| 1,216 units, 4 donors | 170 / 219 | 0.221 / 0.188 | -0.45 / 0.51 | 26 % |
| 1,216 units, 11 donors | 170 / 219 | 0.626 / 0.594 | 0.389 / 0.690 | 65 % |
| 1,216 units, 12 donors | 170 / 219 | 0.638 / 0.603 | 0.407 / 0.690 | 67 % |

Median KGE by region (hydrographic service of the gauge; Vienna with Lower Austria, viadonau for the Danube; GKD for the
Bavarian gauges), the same gauges in every run:

| Region | Period | n | 4 donors | 11 donors | 12 donors | KGE > 0.5: 4 / 11 / 12 donors |
|---|---|---|---|---|---|---|
| Burgenland | 1963-1992 | 8 | -0.19 | 0.58 | 0.58 | 0 / 62 / 62 % |
| Burgenland | 1993-2023 | 13 | 0.09 | 0.53 | 0.53 | 8 / 54 / 54 % |
| Carinthia | 1963-1992 | 20 | -0.11 | 0.67 | 0.65 | 0 / 75 / 75 % |
| Carinthia | 1993-2023 | 26 | -0.54 | 0.61 | 0.60 | 0 / 65 / 62 % |
| Lower Austria | 1963-1992 | 30 | 0.30 | 0.51 | 0.51 | 33 / 50 / 50 % |
| Lower Austria | 1993-2023 | 39 | 0.25 | 0.54 | 0.54 | 31 / 59 / 59 % |
| Upper Austria | 1963-1992 | 29 | 0.39 | 0.63 | 0.63 | 34 / 79 / 79 % |
| Upper Austria | 1993-2023 | 32 | 0.36 | 0.62 | 0.62 | 31 / 72 / 72 % |
| Salzburg | 1963-1992 | 13 | 0.33 | 0.68 | 0.65 | 38 / 85 / 85 % |
| Salzburg | 1993-2023 | 16 | 0.44 | 0.61 | 0.60 | 31 / 75 / 75 % |
| Styria | 1963-1992 | 29 | -0.06 | 0.73 | 0.73 | 7 / 90 / 90 % |
| Styria | 1993-2023 | 37 | -0.23 | 0.64 | 0.64 | 8 / 84 / 84 % |
| Tyrol | 1963-1992 | 26 | 0.27 | 0.39 | 0.56 | 35 / 46 / 54 % |
| Tyrol | 1993-2023 | 34 | 0.41 | 0.60 | 0.63 | 44 / 53 / 56 % |
| Vorarlberg | 1963-1992 | 4 | 0.61 | 0.54 | 0.76 | 100 / 100 / 100 % |
| Vorarlberg | 1993-2023 | 7 | 0.53 | 0.50 | 0.66 | 57 / 43 / 71 % |
| Danube (viadonau) | 1963-1992 | 5 | 0.43 | 0.68 | 0.70 | 20 / 80 / 80 % |
| Danube (viadonau) | 1993-2023 | 9 | 0.53 | 0.67 | 0.68 | 67 / 100 / 100 % |
| Bavaria (GKD) | 1963-1992 | 6 | 0.10 | 0.22 | 0.33 | 0 / 0 / 17 % |
| Bavaria (GKD) | 1993-2023 | 6 | 0.25 | 0.29 | 0.41 | 0 / 0 / 17 % |
| all (Austrian services) | 1963-1992 | 164 | 0.22 | 0.64 | 0.65 | 25 / 70 / 71 % |
| all (Austrian services) | 1993-2023 | 213 | 0.19 | 0.60 | 0.61 | 26 / 67 / 68 % |

Donor areas with twelve donors (share of 130,784 km2): Grosse Rodl 24.3 %, Goellersbach 16.1 %, Gurk 9.8 %, Kamp 8.3 %,
Lafnitz 7.8 %, Traun 7.3 %, Kainach 5.9 %, Oetztal 5.3 %, Bregenzerach 4.9 %, Liesing 4.4 %, Opponitz 3.4 %, Greimpersdorf
(below Opponitz) 2.6 %. The Grosse Rodl set (Muehlviertel granite) takes 222 of the 285 German units, the Goellersbach and
Kamp sets the Czech ones.

### 4. Parameter zones: Bavarian molasse and north-east

`docs/modules/country.md`, 1.3; `upstream-cli country calibrate`, `build_country.py --steps zones`. Each zone is calibrated
inside the country model on the part upstream of its gauges, every other unit with its donor of the twelve-donor
regionalisation, with the donors' conventions: layered soil, `kge-logkge-mam7` (mean over the gauges), 3000 DDS runs,
1963-1992 / 1993-2023, seeds 1 to 3, the best calibration objective kept. Difference: the precipitation corrections may
go down to 0.6 (scaled ERA5-Land; the donors' bounds stand for gauge undercatch). Runs in
`data/processed/austria/zone-calibration/<zone>/seed-<n>/`; 0.6 s per evaluation for the north-east (141 units, 25
minutes per seed), 1.3 to 3 s for Bavaria (226 units, 2.2 to 2.4 hours per seed).

| Zone | Units | Gauges of the objective | Start | Objective start -> seeds 1 / 2 / 3 | Kept |
|---|---|---|---|---|---|
| bavarian-molasse | German units of the Danube above Hofkirchen below 800 m (182 units, 19,120 km2) | Danube at Donauwoerth, Kelheim, Schwabelweis, Hofkirchen; Isar at Plattling | Grosse Rodl | 0.588 -> 0.796 / 0.799 / 0.799 | seed 2 |
| north-east | Czech and Slovak units above the March at Angern (114 units, 12,546 km2) | Thaya at Raabs, Moravian Thaya at Alberndorf, Thaya at Hardegg, March at Hohenau | Goellersbach | 0.582 -> 0.813 / 0.799 / 0.793 | seed 1 |

KGE of the calibration gauges in the zone calibration (kept seed; calibration / validation; r, alpha, beta of 1993-2023):

| Gauge | KGE cal. / val. | r | alpha | beta |
|---|---|---|---|---|
| Danube at Donauwoerth | 0.81 / 0.82 | 0.90 | 1.00 | 1.15 |
| Danube at Kelheim | 0.77 / 0.83 | 0.89 | 1.07 | 1.11 |
| Danube at Schwabelweis | 0.89 / 0.86 | 0.92 | 0.97 | 1.11 |
| Danube at Hofkirchen | 0.79 / 0.84 | 0.87 | 1.01 | 1.10 |
| Isar at Plattling | 0.25 / 0.42 | 0.72 | 1.50 | 1.11 |
| Thaya at Raabs | 0.70 / 0.74 | 0.81 | 0.81 | 1.01 |
| Moravian Thaya at Alberndorf | 0.83 / 0.72 | 0.73 | 1.02 | 1.06 |
| Thaya at Hardegg | 0.67 / 0.75 | 0.76 | 0.94 | 0.99 |
| March at Hohenau | 0.83 / 0.68 | 0.91 | 1.23 | 1.20 |

Selected values. Bavarian molasse: rain correction 0.72, snow correction 0.61 (at the bound), field capacity 503 mm, beta
0.51, velocity 1.91 m/s, aquifer log10 K -2.02 (at the bound), specific yield 0.026, thickness 200 m and drain time 999
days (both at the bound), percolation 8.0 mm/day (at the bound), topsoil share 0.28, uptake_critical 0.64. North-east: rain
correction 1.18, snow correction 1.40, field capacity 188 mm, beta 2.7, velocity 0.33 m/s, aquifer log10 K -6.60,
thickness 197 m (at the bound), drain time 51 days, topsoil share 0.41, uptake_critical 0.98.

Findings on the zones:

1. **The Bavarian zone fits the Danube, partly by compensation.** The three seeds reach the same objective (0.796 to 0.799)
   with different precipitation corrections (rain / snow 0.85 / 0.88, 0.72 / 0.61, 0.60 / 0.79): the two trade off, and
   the kept seed cuts the foreland precipitation by about 30 %. The forcing of the zone (988 mm a year, area-weighted) is
   perhaps 10 to 20 % above the foreland's climate, so the rest compensates the units outside the zone: the Alpine rim
   keeps the Traun and Bregenzerach sets on scaled ERA5-Land and stays too wet (Isar at Munich beta 1.52 with the zone,
   1.95 before; the Walchensee and Munich diversions add to it). Seed 1 (0.85 / 0.88, objective 0.796) is the more
   plausible set at nearly the same score; the rule of the donors kept seed 2. Several aquifer parameters end at their
   bounds (a thick, very permeable, slowly draining aquifer with maximum percolation): the zone turns the foreland into a
   large slow store, which damps the flashy runoff of the Alpine tributaries in the Danube.
2. **The north-east zone makes the Czech Thaya wetter** (rain 1.18, snow 1.40): the Thaya at Raabs, Alberndorf and Hardegg
   lose their dry bias (beta 0.63 to 0.80 -> 0.92 to 1.03). The March at Hohenau stays too wet and flashy in 1993-2023
   (beta 1.20, alpha 1.23); the cut series of those years (Hohenau minus Bernhardsthal) carries the March above the Thaya.
3. **Zone extent.** A first assignment by owner and elevation alone (all 241 German units below 800 m) also took the
   Bavarian Forest granite near Passau, which drains to the Grosse Muehl (Vorderanger 0.73 -> -0.38 in 1993-2023), and the
   Inn and Lake Constance foreland. The zone now takes only the part it is calibrated on (upstream of Hofkirchen).

### 5. Country model with the zones

Runs `validation-12donors` (step 3) and `validation-zones` (twelve donors and the two zones; `unit_donors.csv` beside it).
After merging main (floodplains, country layers, radiation glacier model selectable) the run was repeated on the merged code
(`validation-zones-merged`): the same unit assignment and every KGE identical (largest difference 0); the glacier donor
selects the temperature-index model.

| Run | Median KGE 1963-1992 / 1993-2023 | Quartiles 1993-2023 | KGE > 0.5 (1993-2023) |
|---|---|---|---|
| 909 units, 11 donors (entry "layered soil and new donors") | 0.606 / 0.561 | 0.364 / 0.695 | 61 % |
| 1,216 units, 4 donors (entry "returning rivers") | 0.221 / 0.188 | -0.45 / 0.51 | 26 % |
| 1,216 units, 12 donors | 0.638 / 0.603 | 0.407 / 0.690 | 67 % |
| **1,216 units, 12 donors and 2 zones** | **0.650 / 0.618** | 0.414 / 0.718 | 68 % |

| Region | Period | n | 4 donors | 12 donors | 12 donors and zones | KGE > 0.5: 4 / 12 / zones |
|---|---|---|---|---|---|---|
| Burgenland | 1963-1992 | 8 | -0.19 | 0.58 | 0.58 | 0 / 62 / 62 % |
| Burgenland | 1993-2023 | 13 | 0.09 | 0.53 | 0.53 | 8 / 54 / 54 % |
| Carinthia | 1963-1992 | 20 | -0.11 | 0.65 | 0.65 | 0 / 75 / 75 % |
| Carinthia | 1993-2023 | 26 | -0.54 | 0.60 | 0.60 | 0 / 62 / 62 % |
| Lower Austria | 1963-1992 | 30 | 0.30 | 0.51 | 0.53 | 33 / 50 / 53 % |
| Lower Austria | 1993-2023 | 39 | 0.25 | 0.54 | 0.55 | 31 / 59 / 59 % |
| Upper Austria | 1963-1992 | 29 | 0.39 | 0.63 | 0.63 | 34 / 79 / 79 % |
| Upper Austria | 1993-2023 | 32 | 0.36 | 0.62 | 0.62 | 31 / 72 / 72 % |
| Salzburg | 1963-1992 | 13 | 0.33 | 0.65 | 0.66 | 38 / 85 / 85 % |
| Salzburg | 1993-2023 | 16 | 0.44 | 0.60 | 0.60 | 31 / 75 / 75 % |
| Styria | 1963-1992 | 29 | -0.06 | 0.73 | 0.73 | 7 / 90 / 90 % |
| Styria | 1993-2023 | 37 | -0.23 | 0.64 | 0.64 | 8 / 84 / 84 % |
| Tyrol | 1963-1992 | 26 | 0.27 | 0.56 | 0.56 | 35 / 54 / 54 % |
| Tyrol | 1993-2023 | 34 | 0.41 | 0.63 | 0.63 | 44 / 56 / 56 % |
| Vorarlberg | 1963-1992 | 4 | 0.61 | 0.76 | 0.76 | 100 / 100 / 100 % |
| Vorarlberg | 1993-2023 | 7 | 0.53 | 0.66 | 0.66 | 57 / 71 / 71 % |
| Danube (viadonau) | 1963-1992 | 5 | 0.43 | 0.70 | 0.77 | 20 / 80 / 100 % |
| Danube (viadonau) | 1993-2023 | 9 | 0.53 | 0.68 | 0.72 | 67 / 100 / 100 % |
| Bavaria (GKD) | 1963-1992 | 6 | 0.10 | 0.33 | 0.80 | 0 / 17 / 67 % |
| Bavaria (GKD) | 1993-2023 | 6 | 0.25 | 0.41 | 0.84 | 0 / 17 / 67 % |
| all (Austrian services) | 1963-1992 | 164 | 0.22 | 0.65 | 0.65 | 25 / 71 / 73 % |
| all (Austrian services) | 1993-2023 | 213 | 0.19 | 0.61 | 0.61 | 26 / 68 / 68 % |

The Danube and the returning rivers, KGE 1963-1992 / 1993-2023 (r, alpha, beta of 1993-2023 with the zones). "Before the
extension" is the model with the observed inflow at Achleiten (entry "returning rivers"):

| Gauge | before the extension | 4 donors | 12 donors | 12 donors and zones | r | alpha | beta |
|---|---|---|---|---|---|---|---|
| Danube at Donauwoerth | - | 0.23 / 0.32 | 0.40 / 0.47 | 0.88 / 0.90 | 0.90 | 1.00 | 1.04 |
| Danube at Kelheim | - | 0.03 / 0.19 | 0.28 / 0.37 | 0.80 / 0.85 | 0.88 | 1.06 | 0.93 |
| Danube at Schwabelweis | - | 0.31 / 0.38 | 0.52 / 0.53 | 0.90 / 0.90 | 0.92 | 0.97 | 0.95 |
| Danube at Hofkirchen | - | 0.18 / 0.34 | 0.39 / 0.46 | 0.79 / 0.84 | 0.87 | 1.01 | 0.91 |
| Isar at Munich | - | -1.03 / -0.67 | -0.82 / -0.43 | -0.43 / -0.05 | 0.70 | 1.86 | 1.52 |
| Isar at Plattling | - | -0.20 / -0.03 | -0.03 / 0.12 | 0.25 / 0.41 | 0.72 | 1.49 | 0.86 |
| Danube at Achleiten | - / 0.69 | - / 0.38 | - / 0.61 | - / 0.73 | 0.79 | 1.13 | 1.10 |
| Danube at Aschach | 0.64 / 0.70 | 0.22 / 0.38 | 0.50 / 0.57 | 0.61 / 0.68 | 0.73 | 1.13 | 1.11 |
| Danube at Melk | 0.65 / 0.70 | 0.40 / 0.50 | 0.70 / 0.74 | 0.77 / 0.80 | 0.82 | 1.03 | 1.08 |
| Danube at Kienstock | 0.68 / 0.71 | 0.43 / 0.51 | 0.71 / 0.74 | 0.78 / 0.81 | 0.82 | 1.03 | 1.07 |
| Danube at Hainburg | 0.70 / 0.72 | 0.47 / 0.53 | 0.65 / 0.65 | 0.70 / 0.69 | 0.70 | 1.02 | 1.08 |
| March at Hohenau | - | 0.71 / 0.72 | 0.76 / 0.73 | 0.84 / 0.70 | 0.91 | 1.23 | 1.17 |
| March at Angern | - | 0.66 / 0.69 | 0.79 / 0.76 | 0.85 / 0.74 | 0.94 | 1.20 | 1.15 |
| Thaya at Raabs | 0.03 / 0.03 | 0.26 / 0.25 | 0.45 / 0.50 | 0.67 / 0.72 | 0.81 | 0.80 | 0.92 |
| Thaya at Hardegg | - | 0.15 / 0.19 | 0.42 / 0.53 | 0.62 / 0.73 | 0.76 | 0.93 | 0.91 |
| Moravian Thaya at Alberndorf | - | 0.05 / 0.10 | 0.22 / 0.28 | 0.82 / 0.72 | 0.73 | 1.02 | 1.03 |

Findings on the country:

1. **The Austrian Danube is back above 0.7 with the returning rivers in the model**: Melk and Kienstock 0.77 to 0.81,
   Achleiten 0.73 in 1993-2023, better than with the observed inflow at Achleiten before the extension (0.69 to 0.73);
   Aschach and Hainburg 0.61 to 0.70. Most of the gain came from the donors (Kienstock 0.43 / 0.51 with four donors, 0.71 /
   0.74 with twelve), the rest from the Bavarian zone (Bavarian Danube 0.33 / 0.41 -> 0.80 / 0.84). The Thaya gauges gain
   0.2 to 0.5 with the north-east zone.
2. **The Danube's timing is the remaining error** (r 0.70 to 0.82 in Austria, 0.92 before the extension). Every reach
   takes the flow velocity of its unit's donor, and seven donors were calibrated to 0.13 to 0.52 m/s on small streams, so
   flood waves travel too slowly down the Danube, the Inn and the Mur. A diagnostic run (twelve donors, every velocity below
   1 m/s raised to 1.5 m/s; not adopted) restores r to 0.92 to 0.94 on the Danube but raises alpha to 1.3 to 1.6 and lowers
   the KGE (Kienstock 0.74 -> 0.67): the slow routing hides runoff that is too flashy.
3. **Two side effects of the zones.** 15 gauges gain more than 0.05 in 1993-2023, 3 lose more than 0.05:
   - `build_aquifer_zoned` moves the map pattern of each parameter set to its calibrated level by the mean over the units
     the set serves; when a zone takes units from a donor, the donor's other units change their aquifer. The north-east
     zone took 32 Czech units from the Kamp set and lowered the Krems at Imbach from 0.56 to 0.36 (beta 0.76 -> 0.51) and
     the Melk at Matzleinsdorf by 0.06.
   - The Bavarian zone's aquifer (log10 K -2.0, 200 m) passes groundwater across the divide into the Inn foreland. The zone
     calibration ran on the part upstream of its gauges, without the aquifer links across the part's edge, so it did not
     see this: the Danube at Hofkirchen has beta 1.10 in the calibration and 0.91 in the whole model, and the Inn at
     Schaerding goes from 0.73 to 0.67 (beta 1.05 -> 1.19). A diagnostic run with the zone's conductivity at 1e-4 m/s (not
     adopted) gives Hofkirchen beta 1.02, Kelheim 1.10 and Schaerding 1.09 (KGE 0.72), median 0.652 / 0.620.

Open points: (0) the zone calibration on a part of the domain leaves out the aquifer links across the part's edge, which
matters for a very permeable zone aquifer (finding 3): calibrate with those links (the outside cells held at their
steady heads of the whole model) or bound the zone's conductivity, then recalibrate the Bavarian zone; (1) the pattern
normalisation of the zoned aquifer: normalising each donor by its own catchment's pattern mean
(its calibration's reference) would remove the coupling of finding 3 (it changes every unit's aquifer, and the zones would
have to be recalibrated); (2) the flow velocity of large rivers (finding 2): a velocity that grows with the upstream area or
the discharge (hydraulic geometry) instead of the donor's small-stream value, together with the flashiness it uncovers;
(3) the Alpine rim of Bavaria (Isar at Munich -0.05) on scaled ERA5-Land: a zone or a forcing of its own (the DWD gridded
data would replace the border scaling over Bavaria and the Czech Thaya); (4) the game builds the zoned aquifer without the
lithology pattern (`game.rs` passes none), unlike the country runs; (5) the weather generator of the extended package (the
fit was still running at the export, so `check_package` reports the missing `climate/weather_params.txt`).

## 2026-11-24: no double counting of the waterworks (network share of the grants base, pipe share of the running cost)

The 1,600 EUR per newly connected person of the grants base came from the whole drinking-water investment (17.3 bn EUR), which
holds the waterworks; since the works grow by themselves and enter the base at 300 EUR per m3/day, they were counted twice.
`[grants] supply_eur_per_person` is now the network share, 1,390 EUR (86.8 %); `[network] eur_per_km_year` 1,300 to 1,130 EUR
(the same share; its staff and maintenance part held the works, now the works line). Sources and arithmetic: `regions/common/rules.toml`
[grants] and `docs/modules/society.md` (Municipal waterworks). Split: replacement value of the Austrian supply stock by asset type, calculated
from counts and KPC unit prices of the study "Technische Herausforderungen in der Siedlungswasserwirtschaft" (data of 2011,
Tabellen 12 to 17): production 2.27 bn EUR (springs 0.20, wells 0.11, treatment 0.07, buildings 0.71, reservoirs 0.89, pumps 0.23,
control 0.06) = 13.2 %; network 14.98 bn EUR (mains 11.24, house connections 3.43, hydrants 0.30) = 86.8 %; sum 17.2 bn EUR, as
the 17.3 bn EUR of the BMLUK sum. The study itself gives no stock split (new investment 93 % network, renewal 86 % network).
No tests needed new expected values: the mandatory and grants tests read the constants from the rules.
Passive player 1950-2020, seed 1, no decisions, same command as the entry below (`real_campaign_budget`), million EUR, negative
debt is a reserve; "grants only" keeps the per-km rate at 1,300 (Ybbs runs only).

| Package | Debt end of 2020 before | grants base only | both changes | Balance 2020 before | after | Grants payout 2020 before | after |
|---|---|---|---|---|---|---|---|
| Ybbs at Opponitz | +383 | +8 | -903 | +48 | +73 | 81.1 | 79.0 |
| Ybbs at Greimpersdorf | +675 | +287 | -853 | +39 | +73 | 81.2 | 79.0 |
| Country with the layers (`austria-layers`) | +8,628 | not run | +6,613 | -216 | -145 | not noted | 79.2 |

The grants base moves little (-2 MEUR a year of payout in 2020), the largest part comes from the network line (-10 MEUR a year in
2020, -13 % of the per-km half: 162.5 against 172.6 MEUR) and the interest on the cumulated difference. The passive player now has
a reserve on both Ybbs packages (without the works cost it was -1,156 and -1,103), the country is still 6.6 bn EUR in debt (6.1 bn
without the works cost).

Open points. (1) The works of the start year (about 4 MEUR a year, 6 % of the 1950 network line of 60 MEUR) are no longer charged
anywhere. (2) The renewal base is the pipes only; the renewal of the works (about 25 MEUR a year of eligible investment) is not
counted. (3) The split uses replacement values of the stock as a proxy for the investment shares of the last 65 years, and the
investment shares as a proxy for the running-cost shares. (4) The grants column of the 2026-11-24 entry below and the table in
`society.md` were stale; the sizes in `society.md` were replaced by the measured values.

## 2026-11-24: population and connection rates abroad (country package)

Foreign units kept the GHS-POP pattern of 1975 before 1975 and Austria's connection rates. Now the pattern abroad is scaled
to municipal totals (Bavaria: GENESIS 12411-002 and Heft 451; Czechia: CZSO censuses 1950-2021; population indices for the
German cells outside Bavaria and the small parts) and the demand tables of foreign units take their owner's connection
rates (`docs/research/foreign-population.md`, Implementation; `docs/modules/water-use.md`). Rebuilt with
`build_country.py --steps population,display` on the extended package (1,216 units).

Sample check, municipal totals that scale the grid, at mid-year as the demand tables use them, against the census (and the
GENESIS value of 31 December before; 2020: GENESIS 31.12.2020 and the Czech census of 2021):

| Place | 1950 census / model | 1961 census, 31.12.1960 / model | 1970 census, 31.12.1970 / model | 2020 reference / model |
|---|---|---|---|---|
| Munich | 830,833 / 830,833 | 1,085,067, 1,101,389 / 1,111,919 | 1,293,599, 1,311,987 / 1,301,457 | 1,488,202 / 1,481,451 |
| Augsburg | 208,549 / 208,549 | 244,206, 241,671 / 242,417 | 254,233, 256,595 / 255,849 | 295,830 / 294,274 |
| Regensburg | 119,633 / 119,633 | 127,343, 126,018 / 126,442 | 133,066, 134,491 / 134,067 | 152,270 / 151,433 |
| Passau | 47,789 / 47,789 | 47,056, 47,760 / 47,827 | 48,797, 49,100 / 49,033 | 52,415 / 52,324 |
| Brno | 299,099 / 299,870 | 324,173 / 324,868 | 344,218 / 343,365 | 398,510 (2021) / 397,119 |
| Znojmo | 25,146 / 25,217 | 27,456 / 27,532 | 29,645 / 29,552 | 33,736 (2021) / 33,760 |

The model equals the census at its date; the differences are the interpolation to mid-year (Bavaria from 1961 on the
year-end Fortschreibung, which lies 1.5 to 2.5 % above the census of 1961 in the big cities). The part of a municipality inside the
unit network is 99 to 101.5 % of its total for five of the six (cell rasterisation at the border); Munich's is 71 %: the west
and north of the city drain to the cut Wuerm and Amper and lie outside the unit network.

Country package, units abroad (demand tables, mid-year):

| | 1951 before | 1951 after | 2023 before | 2023 after |
|---|---|---|---|---|
| People in units abroad | 6.92 million | 5.58 million | 8.34 million | 8.43 million |
| German / Czech units | 5.28 / 1.38 million | 4.12 / 1.25 million | 6.59 / 1.44 million | 6.66 / 1.47 million |
| Connection rate German / Czech units | 0.35 / 0.35 | 0.74 / 0.40 | 0.93 / 0.93 | 0.995 / 0.950 |
| Public withdrawal of the units abroad (m3/day) | 248,000 | 371,000 | 1.68 million | 1.80 million |

Map: Munich's cluster 982,000 people in 1951 (before 1.6 million; city 830,833 plus suburbs; the research note estimated
0.93 million for city and Landkreis) and 1.93 million in 2023 (before 2.03 million); Augsburg 250,000 / 401,000,
Regensburg 141,000 / 205,000, Passau 45,000 / 49,000, Brno 309,000 / 413,000, Znojmo 25,000 / 35,000 (1951 / 2023). 432 towns
abroad hold 4.0 million people in 1951 and 6.6 million in 2023. Headless screenshots (water use view, `UPSTREAM_SITES_YEAR`
1951 and 2020, Munich, Brno and the Bavarian Danube; `screenshots/foreign-population/`, not in git) were looked at by eye:
the towns abroad keep their places and names, carry the hatching of household wells in 1951 (Bavaria 15 %, Czechia 42 %,
Austria 48 % of the town's water use from wells) and none in 2020, and their water use grows four- to fivefold (Munich 87,000 to
413,000 m3/day, Brno 22,000 to 85,000).

Heft 451 parse: 1,322 of 2,078 Bavarian municipalities read for 1950 (80 % of the 1950 population of the Bavarian domain),
the rest from the Kreis sums; every city of the table equals its printed value.

## 2026-11-24: cost of the municipal waterworks that follow the demand (grant share plus operation)

The works grew for free (`follow_demand`, country package entry below). Now the capacity they add is eligible investment
and its operation is a budget line (`docs/modules/society.md`, Mandatory costs). Passive player 1950-2020, seed 1, no
decisions: `UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_BUDGET_YEARS=71 UPSTREAM_DATA=<package> cargo test --release -p upstream-godot
real_campaign_budget -- --include-ignored --nocapture` (the test prints the new column "works"). Same code with both unit costs
set to 0 against the real values, million EUR; negative debt is a reserve.

| Package | Debt end of 2020 before | after | Works operation 2020 (per year) | Capacity added 1950-2020 (m3/day, country scale) | Balance 2020 before | after |
|---|---|---|---|---|---|---|
| Ybbs at Opponitz (k = 772 to 939) | -1,156 | +383 | 20.9 | 1.95 million | +82 | +48 |
| Ybbs at Greimpersdorf | -1,103 | +675 | 17.9 | 2.15 million | +78 | +39 |
| Country with the layers (`austria-layers`, copy of the package of the layers branch, 789 units) | +6,104 | +8,628 | 18.4 | 2.44 million | -124 | -216 |
| Country, older 909-unit package (`austria`, its `water_use.toml` has no `[supply.municipal_works]`) | +15,078 | unchanged (the works do not grow there) | 0 | 0 | -521 | -521 |

The passive country budget gets 2.5 bn EUR (41 %) worse by 2020; the balance of the country package was negative before
(-124 MEUR in 2020, interest 181 MEUR) and the extra interest on the extra debt (255 MEUR in 2020) is most of the
2020 difference. Of the 2.5 bn about 0.9 bn is the operation itself (works line 9 to 18 MEUR a year from 1970) and the rest
interest on it; the grant share on the added capacity is small (1.95 to 2.4 million m3/day times 300 EUR = 0.6 to 0.7 bn EUR
of eligible investment, 5 to 11 % of it granted: at most 0.08 bn EUR over 25 years, outstanding commitments +3 MEUR in 2020).
The grant rate was not changed.

Unit costs (estimates, sources in `regions/common/rules.toml`): 300 EUR per m3/day of added capacity (EUR 2020; a production
well of the Wasserwerk Grossharthau, Saxony, 2024: 265,000 EUR for 55 m3/h = 200 EUR per m3/day, about 170 at 2020 prices;
154 to 412 USD per m3/day for new treatment plants in a survey, search summary only; well plus simple plant rounded to 300),
operation 9 EUR per m3/day and year (3 % of the investment; no sourced Austrian or German value found). The capacity is the
town's wells (0.8 times the demand), spring catchment (1.2) and river intake (0.5) of `regions/common/actions.toml`, so one
m3/day of demand growth adds 2.5 m3/day and costs 750 EUR of eligible investment and 22.5 EUR a year to run.

Choices and caveats. (1) The operation is charged on the capacity added since the start, not on the installed stock: with
the stock of 1950 (2.5 times the 1950 demand) the line starts at 28 MEUR a year against a 64 MEUR network line that is already
calibrated to the supply of 1950, and the passive country debt would be 10.2 bn instead of 8.6 (Opponitz 6.6 bn, Greimpersdorf
2.7 bn); that first variant was measured and dropped. (2) The investment per connected person (1,600 EUR) comes from the whole
drinking-water investment (17.3 bn EUR) and already holds works, so the eligible base counts them partly twice. (3) The
operation line multiplies the cumulative catchment capacity with the current country scale `k` (k rises with the population
share of the catchment, 772 to 939 at Opponitz), the grants add the capacity at the `k` of its season.

## 2026-11-24: floodplains, storm water and soil compaction (game levers, roadmap item 14)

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

## 2026-11-24: country package layers (land cover, lakes, quality, irrigation, supply) against observations

The landscape layers of `docs/modules/country.md` section 6 on the country package (909 units). The quality, water
body and supply numbers come from the game itself, a passive campaign from 1950 (`real_campaign_quality_validation`,
`real_campaign_supply_of_the_largest_units`, `real_campaign_budget_of_a_passive_player` in
`sim/upstream-godot/src/actions/tests.rs`), sampled at the end of every season.

**Land cover** (step `landcover`, area-weighted over the domain): forest 45.5 % in 1950 and 50.8 % in 2018 (conifer
33.8 to 36.8, broadleaf 11.7 to 14.0), grass 30.8 to 26.5 %, crop 17.2 to 15.5 %, built 0.6 to 3.0 %. Austria's forest
share in the national forest inventory is about 48 % (not re-read here); the domain holds Bavarian farmland and the
Alpine foreland.

**Lakes** (step `waterbodies`): 78 lakes and 29 reservoirs kept (8.2 and 1.26 km3). HydroLAKES with GLOBathy against
the lake data of the Land Oberoesterreich (Basisdaten der groessten Seen von Oberoesterreich, read 2026-11-24): Attersee
1,655 against 3,943 Mm3 (-58 %), Wolfgangsee 346 against 619 (-44 %), Irrsee 16 against 53 (-70 %), Traunsee 1,928
against 2,302 (-16 %), Mondsee 461 against 510 (-10 %), Hallstaetter See 263 against 557 (-53 %); greatest depths 30
to 49 m against 32 to 191 m. The five lakes outside the Traun donor take the published volume, area and depth
(`regions/austria/reservoirs.csv`); the Hallstaetter See keeps the GLOBathy volume its donor was calibrated with.
The largest reservoirs (Koelnbrein 205, Gepatsch 140, Schlegeis 129, Zillergruendl 90, Mooserboden 87 Mm3) come from
GDW as before.

**Reservoir filling** (stored over full volume of all placed reservoirs, 1990-2019, end of season): winter 42 %, spring
49 %, summer 67 %, autumn 61 %. The rule curves fill the Alpine storage reservoirs over the melt season and draw them
down in winter, the pattern of Austrian storage hydropower; the spring value is high because it is the end of May,
after the start of the melt (the minimum of the hydropower storages is in April).

**River nitrate** (96 stations of table 1 of the Austrian Nitrate Directive report 2024, mean 2015-2019, placed on the
units with the GZUEV station list, `pipeline/quality_obs_nitrate_at.py`; simulated: mean of the 20 season-end values
2015-2019, nitrogen times 4.43): median observed 6.4, simulated 4.3 mg NO3/L, Spearman rank correlation 0.40, median of
the station ratios 1.37 (quartiles 0.59 and 2.30), 47 % of the stations within a factor of 2. Of the 79 stations whose
snapped upstream area is at least 50 km2: Spearman 0.47, 52 % within a factor of 2. The misfit is the dry east: the
Thaya, Zaya, Pulkau, Wulka and Leitha stations get 80 to 460 mg/L against 10 to 19 observed, where the hydrology has too
little runoff (the poorest KGE of the country validation; no donor for the Pannonian lowland) and the loads are diluted
in too little water; the Thaya above Hohenau also leaves the model at the cut. Without those rivers (57 stations) the
median ratio is 1.22.

**River temperature** (300 eHYD gauges with monthly water temperature, 2000-2019; season-end value against the observed
mean of its month, 15,649 station-seasons): mean simulated 7.6, observed 8.8 degrees C, r 0.86, RMSE 2.95 K.

**Public supply** (2001-2010, domain): before the supply changes only a third of the public demand was delivered
(household 164 of 485, industry 57 of 170 Mm3 per year; Vienna's units 0.09 to 0.25 of their demand), because the
intakes stayed at their 1951 size while the connection rate rose from 35 to 93 %. With the municipal works following the
demand and the two Vienna spring water mains: household 482 of 485, industry 169 of 170 Mm3 per year, Vienna 0.96 to
0.97. Austria's public supply in the statistics is 0.6 to 0.7 bn m3 per year; the domain's public withdrawal of 2011 is
0.74 bn m3 per year, of which about 1.5 million people abroad, so about 0.63 bn m3 for Austria.

**Irrigation** (step `irrigation`: INVEKOS 2024 parcels of the whole country, 2,956,449 parcels in 222 crop uses,
FAO-56 run of the units 1991-2020 with the region table): 18,536 ha irrigated, 19.5 Mm3 per year gross, 105 mm on the
irrigated area. The statistics give 69 Mm3 per year for Austria (BMLRT 2021b, `regions/austria/irrigation.toml`) and
about 20,000 ha irrigated per year in the Marchfeld alone (AREAL): the national scale 0.07 of `default_unit_scale`
spreads the irrigation evenly over all farmland, so the model has a quarter to a third of the national volume.
Open: an irrigable-area table per unit (irrigation districts) instead of the national scale. In the game the farm
wells (10 mm per day over the irrigated area) deliver 22 Mm3 per year in 1950-1951.

**Budget of a passive player** (1950-2020, `UPSTREAM_DEV_KEEP_OFFICE=1`):

| Package | Debt (+) or reserve (-) end of 2020 | Tariff revenue 2020 | Drought response | Grants 2020 |
|---|---|---|---|---|
| main's country package (old supply, no quality layer) | +15.1 bn EUR | 57 MEUR | 100 to 130 MEUR per year | 17 MEUR |
| new supply, no quality layer | -2.1 bn EUR | 181 MEUR | 2 to 23 MEUR per year | 17 MEUR |
| new supply with all layers (this package) | +6.1 bn EUR | 183 MEUR | 0 to 16 MEUR per year | 81 MEUR |

With the quality layer the sewer share of the region's series applies (`CostDrivers::sewer_connected`, 0 without the
layer), so the fund pays the sewer connection grants of the national build-out (65 to 80 MEUR per year more from the
1990s, 1.04 bn EUR outstanding in 2020); the floods of 1965 (512 MEUR repairs), 1975 and 2002 (597 MEUR) are the
largest single costs. The supply changes remove the drought emergency supply and raise the tariff revenue threefold.

**Speed**: a campaign turn of the country package 151 ms before the layers, 1,255 ms with them before tuning (plus
about 1 s from the irrigation fields), about 300 ms after (sparse supply volumes, row-wise mixing, empty tiles skipped,
irrigation efficiency cached, rainfed fields not stepped in the game; `real_campaign_season_time`, 8 seasons; 340 ms
measured at a load average of 25).

## 2026-11-24: radiation glacier model in the game and the country model (Oetztaler Ache at Tumpen)

Task: make the radiation glacier model of the albedo work (variant B) available where the game and the country model run, calibrate
it on the Oetztal with the layered soil and the WGMS balances of Vernagtferner (VF) and Hintereisferner (HEF), and try to fix its
lost validation balance and the retreat timing. Implementation: `docs/modules/snow-glacier.md`, sections "One glacier model in every
driver", "Terrain factor of the radiation" and "Initial thickness shaped by the slope". Data written to
`data/processed/glacier-radiation/` (band tables with terrain columns, all runs, packages and campaign tables; see the end).

### The model in every driver

The calibration, the country model (`upstream-cli country run`) and the game (`landscape.rs`) now build their glacier layer from one
`GlacierConfig` read from the parameter file. The temperature-index layer is unchanged bit for bit (the Oetztal runs of the donor and
of variant B give byte-identical simulated series and glacier series before and after; test
`temperature_index_config_builds_the_layer_the_game_built_before`). The game and the country model hand the day's forcing-package
weather to the glacier layer only (the other layers see the same inputs as before), the game's spin-up and previews use the mean
weather of the calendar day. Tests: basin water balance with the radiation model, snow radiation melt, terrain factors and slope
thickness over 25 warm years within 1e-6 mm; handing the weather to the layer equals passing it to the basin (bit for bit); the
climatology keeps the radiation model on days without weather; the terrain factor of an equator-facing 30 degree slope matches the
daily `R_b` of Klein (1977) within 1 %; a ridge shades a cell in winter and not in summer; the game's season loop with a radiation
`params.txt` closes the balance and uses the weather of every day.

### Calibrations (Oetztal, layered soil)

Set-up as the donor: `kge-logkge-mam7-balance-var`, 1500 DDS runs, Hargreaves, 1963-1992 / 1993-2023, start 1961 from the 1969
inventory, firn on, `--soil-layers 1`. The radiation variants use the band table with terrain columns
(`upstream-cli glaciers --latitude`), the terrain factor on and a constant bare-ice albedo of 0.23 (the late-summer satellite mean of
the albedo work, 1985-2025, no trend), so that the parameters transfer to the country and to the years after the record without an
albedo series. All rows are evaluations of the stored parameter files with the final code; balances in mm w.e. per year (WGMS), glacier
area inside the catchment in km2 on 1 October (Austrian Glacier Inventories 1998, 2006, 2015: 114, 102, 82). The calibration objective
of the current model is that of a re-run from its file (the file itself, 1 extra DDS step); B's files were fitted with the earlier code
(before the aquifer fix of the layered-soil entry), hence its low MAM7 now.

| Variant | Cal. objective | Cal. KGE / NSE | Val. KGE / NSE | Jul-Sep val. KGE | Val. MAM7 (obs 3.78) | VF cal. / val. (obs -149 / -875) | HEF cal. / val. (obs -380 / -1137) | Area 1998 / 2006 / 2015 (obs 114 / 102 / 82) |
|---|---|---|---|---|---|---|---|---|
| Current model, temperature index, seed 1 (donor) | 0.9307 | 0.926 / 0.878 | 0.902 / 0.877 | 0.814 | 3.97 | -144 / -895 | -652 / -974 | 94 / 83 / 70 |
| Current model, seed 2 | 0.9165 | 0.887 / 0.811 | 0.867 / 0.764 | 0.667 | 3.94 | -150 / -905 | -630 / -955 | 93 / 82 / 68 |
| B of the albedo work (observed albedo series, no terrain), seed 1 |  | 0.935 / 0.903 | 0.928 / 0.901 | 0.890 | 2.90 | -150 / -826 | -645 / -887 | 98 / 88 / 75 |
| B, seed 2 |  | 0.916 / 0.903 | 0.939 / 0.904 | 0.877 | 1.61 | -154 / -789 | -547 / -820 | 98 / 88 / 74 |
| R1: radiation ice, degree-day snow, seed 1 | 0.8995 | 0.877 / 0.805 | 0.869 / 0.778 | 0.689 | 4.18 | -154 / -754 | -456 / -794 | 103 / 92 / 80 |
| R2: radiation ice and snow, seed 1 | 0.9319 | 0.947 / 0.899 | 0.919 / 0.889 | 0.845 | 3.31 | -151 / -692 | -452 / -719 | 114 / 105 / 93 |
| R2, seed 2 | 0.9168 | 0.912 / 0.884 | 0.888 / 0.871 | 0.777 | 4.48 | -155 / -690 | -382 / -676 | 117 / 110 / 100 |
| R2, seed 3 | 0.9207 | 0.936 / 0.892 | 0.882 / 0.866 | 0.845 | 3.71 | -143 / -601 | -374 / -657 | 113 / 105 / 93 |
| R3: R2 with temperature factor at least 3, seed 1 | 0.9303 | 0.933 / 0.882 | 0.929 / 0.864 | 0.820 | 3.65 | -155 / -708 | -489 / -787 | 103 / 93 / 81 |
| R3, seed 2 | 0.9130 | 0.949 / 0.899 | 0.946 / 0.908 | 0.855 | 1.70 | -152 / -672 | -494 / -768 | 105 / 95 / 83 |
| R3, seed 3 | 0.9338 | 0.955 / 0.911 | 0.922 / 0.901 | 0.872 | 3.85 | -143 / -653 | -485 / -770 | 103 / 93 / 81 |
| R4: R2 with slope thickness, seed 1 | 0.9269 | 0.914 / 0.872 | 0.906 / 0.856 | 0.791 | 3.80 | -156 / -772 | -379 / -810 | 124 / 117 / 104 |
| R4, seed 2 | 0.9188 | 0.907 / 0.871 | 0.904 / 0.852 | 0.787 | 4.54 | -157 / -749 | -381 / -796 | 125 / 118 / 105 |
| R5: R2 with the change term, seed 1 | 0.8538 | 0.874 / 0.830 | 0.914 / 0.831 | 0.709 | 4.79 | -142 / -684 | -445 / -712 | 115 / 106 / 94 |
| T1: temperature index with slope thickness, seed 1 | 0.9087 | 0.931 / 0.871 | 0.926 / 0.867 | 0.851 | 4.24 | -140 / -847 | -770 / -1126 | 105 / 92 / 78 |
| T2: temperature index with the change term, seed 1 | 0.8923 | 0.922 / 0.871 | 0.892 / 0.856 | 0.723 | 4.48 | -156 / -776 | -555 / -876 | 97 / 86 / 74 |

Mean balance by part of the period, mm w.e. per year:

| Glacier, years | Observed | Current model s1 | R2 s1 | R3 s1 | T1 s1 |
|---|---|---|---|---|---|
| HEF 1963-1977 | -169 | -664 | -518 | -486 | -723 |
| HEF 1978-1992 | -591 | -639 | -385 | -493 | -816 |
| HEF 1993-2007 | -924 | -789 | -611 | -655 | -931 |
| HEF 2008-2023 | -1337 | -1148 | -820 | -911 | -1308 |
| VF 1963-1977 | 99 | -34 | -146 | -87 | -66 |
| VF 1978-1992 | -365 | -240 | -155 | -213 | -203 |
| VF 1993-2007 | -640 | -631 | -491 | -506 | -575 |
| VF 2008-2023 | -1096 | -1141 | -881 | -897 | -1102 |

Glacier area per size class of the 1969 outlines in 1998 (observed / current model / R2 s1, km2): below 1 km2 30 / 22 / 31, 1 to 5 km2
37 / 31 / 37, 5 to 10 km2 36 / 34 / 35, above 10 km2 9 / 8 / 10.

Findings:

1. **Snow on the glacier melting by the radiation model (R2) is the structure that pays off.** With degree-day snow (R1, the structure of
   B) the calibration objective drops to 0.90; with the same temperature and shortwave factor for snow and ice and the snow albedo scheme
   (R2) it is 0.917 to 0.932 over three seeds, the same as the current model (0.917 and 0.931), and the discharge is better in every
   seed: calibration KGE 0.91 to 0.95 against 0.89 to 0.93, July to September validation KGE up to 0.85 against 0.67 to 0.81.
2. **The terrain factor fixes the early retreat.** The small glaciers, mostly north-facing cirques, now survive to 1998 as observed
   (31 against 30 km2 below 1 km2; the current model 22), and the catchment area in 1998 is 113 to 117 km2 (observed 114, current
   93 to 94). The HEF calibration balance comes close (-374 to -452 against -380; current -630 to -652).
3. **The validation balance is still lost, in every radiation variant and seed:** VF -601 to -772 (observed -875, current -895 to
   -905), HEF -657 to -810 (observed -1137, current -955 to -974). The radiation model does not respond enough to the warming: from
   1963-1977 to 2008-2023 HEF changes by -302 mm (R2) against -1168 observed (current -484), VF by -735 against -1195 (current -1107).
   With it the retreat after 1998 is too slow (2015: 93 to 100 km2 against 82).
4. **Attempts to restore the sensitivity:** a temperature factor of at least 3 mm K-1 day-1 (R3, my choice; it ends at 3.1 to 3.9 with a
   shortwave factor of 0.0 to 0.5, so in effect a degree-day model for snow and ice) gives the best calibration objective (0.913 to
   0.934) and the best areas (103 to 105 / 93 to 95 / 81 to 83), but the validation balance stays at VF -653 to -708, HEF -768 to -787.
   A change term in the objective (R5 and T2, change of the mean balance between the halves of the calibration years) costs discharge
   and helps neither. The slope-shaped thickness keeps the tongues longer: with the temperature index (T1) it brings the validation
   balances to the observed level (VF -847, HEF -1126) and the areas closer (105 / 92 / 78), but the HEF calibration balance gets worse
   (-770) and the objective drops to 0.909; with the radiation model (R4) the glaciers retreat too slowly (124 / 117 / 104).
5. **Why:** the calibration years contain too little warming and their HEF balance is matched only by small melt factors. Every model
   that meets the HEF calibration balance (-380) has a weak temperature response; the current model keeps a large degree-day factor
   (6.8) and with it the right response, at the price of HEF -652 in the calibration years. All models are too negative on HEF in
   1963-1977 (-486 to -723 against -169), which points at the forcing of the 1960s (sparse high stations in SPARTACUS, undercatch of
   snow at high elevation) rather than at the melt model.

### Country model and game

`upstream-cli country run` on main's 909-unit country model (four donors, the regionalisation and gauges of the layered-soil entry),
only the Oetztal donor file and the glacier band table changed (median KGE over the gauges with 10 years or more):

| Glacier donor | 1963-1992 | 1993-2023 | Oetztal-zone gauges 1963-1992 / 1993-2023 | Inn at Innsbruck, 1993-2023 | Oetztaler Ache at Tumpen, 1993-2023 | Isel at Lienz, 1993-2023 | Salzach at Mittersill, 1993-2023 |
|---|---|---|---|---|---|---|---|
| current model | 0.338 | 0.301 | 0.448 / 0.404 | 0.839 | 0.842 | 0.578 | 0.750 |
| R2 s1 | 0.348 | 0.297 | 0.459 / 0.417 | 0.910 | 0.921 | 0.610 | 0.695 |
| R3 s1 | 0.348 | 0.310 | 0.402 / 0.473 | 0.878 | 0.858 | 0.641 | 0.717 |

The country model runs the radiation model (27 s instead of 21 s for 1950 to 2023). In the game the country package (main's export,
909 units, record years only: it has no weather generator) runs it too; glacier area and ice volume of Austria (observed: 542 km2 in
1969, 471 in 1998, 415 in 2006; volume about 21 km3 in 1969, Patzelt, and 15.9 km3 in 2006, Helfricht et al. 2019, Front. Earth Sci.
7, 68):

| Glacier model | 1969 | 1998 | 2006 | 2015 | 2023 |
|---|---|---|---|---|---|
| current model, area km2 / volume km3 | 454 / 23.4 | 372 / 21.3 | 334 / 19.6 | 290 / 17.4 | 242 / 14.9 |
| R2 s1 | 500 / 27.1 | 454 / 28.5 | 433 / 27.7 | 400 / 26.1 | 366 / 24.0 |

The radiation set of the Oetztal, carried to the wetter and lower glaciers of the Tauern, lets them gain ice until the 1990s (volume
26.1 km3 in 1950, 28.5 in 1998); the observed volume fell by about a quarter from 1969 to 2006.

Campaign to 2100 (Oetztal package with the stand-in climate of the country, patterns of `austria-main/climate`, weather generator
fitted on the Oetztal forcing, default scenario, no player action; test `glacier_campaign_to_2100`), glacier area in km2 and volume in
km3 after the year end:

| Glacier model | 1969 | 1998 | 2023 | 2050 | 2075 | 2100 |
|---|---|---|---|---|---|---|
| current model | 114 / 5.37 | 88 / 4.14 | 53 / 2.38 | 23 / 0.97 | 8 / 0.35 | 2 / 0.12 |
| R2 s1 | 122 / 5.66 | 106 / 4.86 | 75 / 3.33 | 39 / 1.64 | 17 / 0.72 | 7 / 0.29 |
| R3 s1 | 119 / 5.59 | 96 / 4.42 | 63 / 2.81 | 30 / 1.34 | 13 / 0.57 | 5 / 0.22 |

Glaciers retreat plausibly in every model (91 to 95 % of the 2023 volume gone by 2100 at about 2.7 K of global warming); the
radiation model keeps more ice because it reacts less to the warming.

### Decision

**Not adopted; the radiation model stays selectable.** It fits discharge better (Oetztal and the glacier rivers of the country model),
the HEF calibration balance and the retreat to 2006, but in every variant and seed its validation balance is 100 to 270 (VF) and 330
to 480 (HEF) mm w.e. per year less negative than observed (current model: 20 to 30 too negative and 160 to 180 too little), its
balance follows the warming of the last decades at a quarter (HEF) to three fifths (VF) of the observed change, and carried to the rest
of Austria it lets the glaciers grow until the 1990s. A game whose glaciers must follow the warming to 2100 needs the
temperature response more than the better discharge. The Oetztal donor, its package and the country's `[glaciers]` donor are unchanged.
To select it: `glacier_model = "radiation"`, `glacier_snow_model = "radiation"`, `glacier_terrain = true`, `glacier_ice_albedo = 0.23`
and `glacier_bands = "data/processed/glacier-radiation/oetztaler-ache-tumpen/inventory-1969/units-200/glacier-bands.csv"` in the
catchment's `[calibration]` (parameter file of R2 s1: `data/processed/glacier-radiation/runs/cal-radsnow-s1/params.txt`, for the package
`package_params`), and for the country `[glaciers] bands` with the country band table of the same folder.

Data (`data/processed/glacier-radiation/`): `oetztaler-ache-tumpen/inventory-1969/units-200/` and `austria/inventory-1969/units-50/` band
tables with `slope_deg` and `radiation_01..12`; `runs/cal-*` calibrations (`params.txt`, `log.txt`, `simulated.csv`), `runs/ev-*` and
`base-*` evaluations with glacier series; `country/` the country runs; `package-*` the package copies of the campaign runs and
`campaign-*.csv` their tables; `oetztal-climate/` the stand-in climate and weather generator of the Oetztal campaign; `eval.sh`,
`summary.py`, `table.py`, `areas.py` the scripts.

Open points: (1) the forcing of the 1960s on HEF (too negative in every model); a precipitation check against the HEF accumulation
measurements would separate forcing from melt; (2) the temperature response of the radiation model: an hourly or energy-balance
temperature term, or a temperature-dependent turbulent flux, rather than a bound on the factor; (3) the game starts in 1950 from the 1969
outlines (the Oetztal is at 114 to 122 km2 in 1969 instead of 134); (4) horizon of the Oetztal terrain model ends at the border
(Italian ridges cast no shadow); (5) the Oetztal package has no climate files of its own (stand-in patterns of the country here).

## 2026-11-24: layered soil and new donors (recalibration of all donors, country model)

Roadmap item 12 (`docs/modules/soil.md`) and seven new donor catchments for the regions where the country model had no
donor (`regions/austria/catchments/`, see the commit of the catchments for the gauge choice). Every donor was calibrated
once, with the layered soil: the four existing donors with their configured objectives and split-sample periods (Ybbs at
Greimpersdorf 1979-2000 / 2001-2023, the others 1963-1992 / 1993-2023; Oetztal 1500 DDS runs, Hargreaves, glacier balance
term) and the seven new ones with `kge-logkge-mam7`, 3000 runs, 1963-1992 / 1993-2023 (the Kamp record starts in 1976, the
Kainach and the Lafnitz in 1966, the Goellersbach in 1971). Three DDS seeds per catchment (two for the Oetztal); the donor
parameter file is the seed with the best calibration objective (`data/processed/<catchment>/units-200/params-basin-karst.txt`,
`params-source.txt` names the run; all runs in `data/processed/<catchment>/soil/<variant>/`). The new donors take their
forcing like the country units: SPARTACUS cut from the national files and ERA5-Land from the country model's 0.2 x 0.3 degree
lattice. All scores below are evaluations of the stored parameter files with the final code (including the aquifer fix at
the end of this entry).

### Donor calibrations, old against new

Old: the parameter file of the donor before (single soil store), scored with the same code and inputs. KGE / NSE / NSE(log)
per period; MAM7 in m3/s.

| Catchment | Run | Cal. KGE / NSE / NSE(log) | Val. KGE / NSE / NSE(log) | Val. MAM7 sim/obs |
|---|---|---|---|---|
| Ybbs at Opponitz | old | 0.793 / 0.698 / 0.723 | 0.851 / 0.745 / 0.710 | 6.18 / 6.03 |
| Ybbs at Opponitz | new (seed 2) | 0.816 / 0.666 / 0.715 | 0.770 / 0.669 / 0.687 | 6.53 / 6.03 |
| Ybbs at Greimpersdorf | old | 0.854 / 0.729 / 0.773 | 0.886 / 0.772 / 0.760 | 9.06 / 9.65 |
| Ybbs at Greimpersdorf | new (seed 1) | 0.853 / 0.734 / 0.777 | 0.882 / 0.769 / 0.750 | 8.59 / 9.65 |
| Traun at Steeg | old | 0.905 / 0.814 / 0.817 | 0.885 / 0.781 / 0.804 | 6.72 / 7.22 |
| Traun at Steeg | new (seed 2) | 0.906 / 0.813 / 0.828 | 0.881 / 0.770 / 0.785 | 5.76 / 7.22 |
| Oetztaler Ache at Tumpen | old | 0.922 / 0.878 / 0.914 | 0.927 / 0.868 / 0.932 | 4.24 / 3.78 |
| Oetztaler Ache at Tumpen | new (seed 1) | 0.926 / 0.878 / 0.932 | 0.902 / 0.877 / 0.944 | 3.97 / 3.78 |
| Lafnitz at Rohrbach (210997) | new (seed 3) | 0.763 / 0.534 / 0.618 | 0.666 / 0.399 / 0.503 | 1.25 / 1.22 |
| Gurk at Maitratten-Gnesau (212860) | new (seed 1) | 0.867 / 0.738 / 0.817 | 0.834 / 0.684 / 0.735 | 1.26 / 1.10 |
| Liesing at Kammern (211169) | new (seed 3) | 0.859 / 0.717 / 0.773 | 0.675 / 0.329 / 0.596 | 2.84 / 2.69 |
| Kainach at Voitsberg (211334) | new (seed 1) | 0.738 / 0.516 / 0.586 | 0.778 / 0.547 / 0.622 | 0.79 / 0.86 |
| Grosse Rodl at Rottenegg (205088) | new (seed 3) | 0.796 / 0.597 / 0.758 | 0.623 / 0.533 / 0.748 | 0.88 / 0.87 |
| Kamp at Zwettl (207944) | new (seed 1) | 0.815 / 0.628 / 0.645 | 0.796 / 0.685 / 0.719 | 1.48 / 1.44 |
| Goellersbach at Obermallebarn (208058) | new (seed 3) | 0.609 / 0.185 / 0.160 | 0.569 / 0.070 / 0.255 | 0.24 / 0.18 |

Before, the regionalised country model scored these seven gauges at KGE -1.94 (Lafnitz), -1.14 (Gurk), -1.23 (Liesing),
-0.66 (Kainach), 0.19 (Kamp), -0.63 (Goellersbach) in 1993-2023; the Grosse Rodl was not placed.

Seed noise and the soil structure (means over the seeds; validation KGE range; layered = the new soil, bucket = the single
store recalibrated in the same way, same seeds):

| Catchment | Bucket val. KGE (range) | Layered val. KGE (range) | Bucket / layered val. NSE(log) | Best cal. objective bucket / layered |
|---|---|---|---|---|
| Ybbs at Opponitz | 0.799 (0.793-0.805) | 0.811 (0.770-0.854) | 0.681 / 0.619 | 0.895 / 0.892 |
| Ybbs at Greimpersdorf | 0.886 (0.885-0.887) | 0.878 (0.872-0.882) | 0.742 / 0.726 | 0.912 / 0.913 |
| Traun at Steeg | 0.878 (0.871-0.885) | 0.879 (0.876-0.881) | 0.784 / 0.798 | 0.937 / 0.940 |
| Oetztaler Ache at Tumpen | 0.898 (1 seed) | 0.885 (0.867-0.903) | 0.895 / 0.913 | 0.905 / 0.932 |
| Lafnitz | 0.673 (0.665-0.680) | 0.655 (0.643-0.666) | 0.474 / 0.483 | 0.855 / 0.859 |
| Gurk | 0.807 (0.800-0.815) | 0.816 (0.801-0.834) | 0.696 / 0.693 | 0.916 / 0.925 |
| Liesing | 0.673 (0.659-0.687) | 0.663 (0.634-0.679) | 0.593 / 0.575 | 0.910 / 0.915 |
| Kainach | 0.768 (0.756-0.781) | 0.766 (0.750-0.778) | 0.645 / 0.555 | 0.835 / 0.845 |
| Grosse Rodl | 0.605 (0.587-0.624) | 0.619 (0.616-0.623) | 0.689 / 0.722 | 0.885 / 0.891 |
| Kamp | 0.732 (0.730-0.734) | 0.725 (0.647-0.797) | 0.650 / 0.661 | 0.873 / 0.879 |
| Goellersbach | 0.372 (0.130-0.614) | -0.132 (-1.274-0.569) | 0.236 / 0.170 | 0.731 / 0.741 |

Findings on the donors:

1. **The layered soil fits discharge as well as the bucket, not better.** The best calibration objective is higher with
   the layered soil in 10 of 11 catchments (by 0.001 to 0.027), the validation scores are equal within the seed noise
   (the spread of three seeds reaches 0.08 in validation KGE at Opponitz and the Kamp). Daily discharge at a gauge does
   not resolve where the soil water sits; the value of the layers is the game physics (section 4 of `soil.md`).
2. **The infiltration capacity is not identified by daily discharge.** It ends at or near the upper bound (500 mm/day,
   no infiltration excess) in 6 of 11 selected runs; Opponitz 80, Kainach 140, Greimpersdorf 185, Goellersbach 202 and the
   Grosse Rodl 319 mm/day keep some. `topsoil_share` lies between 0.12 (Traun) and 0.57 (Oetztal), `uptake_critical`
   between 0.30 (Kamp, at its bound) and 0.99. The levers stay active in the game: the class factors (cropland 0.6),
   compaction (one order of magnitude) and the dry-topsoil repellency bring even 500 mm/day into the range of summer storms.
3. **Opponitz is worse in validation than the old file** (KGE 0.770 against 0.851, NSE(log) 0.687 against 0.710): the seed
   with the best calibration objective (0.892; the old file reaches 0.882) is the weakest of three in validation (seed 3:
   0.854). The rule (best calibration objective) was kept; the other donors are within 0.02 of their old files.
4. **The new donors** are moderate to good in calibration (KGE 0.74 to 0.87) except the Goellersbach (0.61; an ephemeral
   Weinviertel brook with NSE near 0, beta 1.11 in validation and very unstable seeds: a known weakness of conceptual
   models in semi-arid lowland catchments). Validation drops at the Liesing (0.675, alpha fine, too dry 1993-2023) and the
   Grosse Rodl (0.623, too variable, alpha 1.31).

### Retest of frozen ground, the CO2 term and the glacier albedo

Same set-up, two seeds each, layered soil; families as above (mean validation KGE, range, mean validation NSE(log)).

| Catchment | Layered | Frozen ground (band 16.5 / 43.5) | CO2 term in calibration |
|---|---|---|---|
| Ybbs at Opponitz | 0.811 / 0.619 | 0.807 (0.792-0.822) / 0.661 | 0.796 (0.778-0.815) / 0.675 |
| Ybbs at Greimpersdorf | 0.878 / 0.726 | 0.873 (0.864-0.882) / 0.688 | 0.879 (0.879-0.879) / 0.754 |
| Traun at Steeg | 0.879 / 0.798 | 0.881 (0.876-0.887) / 0.782 | 0.885 (0.884-0.885) / 0.794 |
| Oetztaler Ache at Tumpen | 0.885 / 0.913 | not run | 0.822 (seed 2; layered seed 2: 0.867) / 0.857 |
| Lafnitz | 0.655 / 0.483 | 0.478 (0.466-0.490) / 0.216 | 0.654 (0.649-0.659) / 0.516 |
| Gurk | 0.816 / 0.693 | 0.639 (0.614-0.663) / 0.446 | 0.812 (0.807-0.818) / 0.678 |
| Liesing | 0.663 / 0.575 | 0.577 (0.562-0.592) / 0.397 | 0.671 (0.650-0.693) / 0.595 |
| Kainach | 0.766 / 0.555 | 0.716 (0.713-0.718) / 0.409 | 0.756 (0.751-0.760) / 0.560 |
| Grosse Rodl | 0.619 / 0.722 | 0.577 (0.515-0.638) / 0.526 | 0.641 (0.630-0.651) / 0.720 |
| Kamp | 0.725 / 0.661 | 0.632 (0.587-0.677) / 0.343 | 0.776 (0.718-0.834) / 0.710 |
| Goellersbach | -0.132 / 0.170 | -1.722 / -0.236 | -0.304 / 0.229 |

- **Frozen ground: not adopted.** No catchment improves beyond the seed noise; in the seven new donors, the colder and
  drier crystalline and Bohemian Massif catchments where frozen ground should matter most, the calibration objective drops
  by 0.03 to 0.16 and the validation KGE by 0.04 to 0.18, the Goellersbach by far more (Kamp calibration KGE 0.47 against
  0.81). With the band of the earlier retest the frozen share of rain and melt runs off at the surface and percolation is
  closed on many winter days, which the observed winter flows of these catchments do not show. `soil_frost` stays off
  everywhere.
- **CO2 term in the calibration: not adopted.** Calibrating with the observed CO2 stomatal effect (`[calibration]
  pet_co2`, Yang et al. 2019 against 300 ppm) changes the mean validation KGE by -0.05 to +0.05 with no sign common to the
  catchments (the Goellersbach, whose seeds scatter by more than 1, aside), within the seed noise. The calibrations stay without the term and the game rule stays: the effect counts from
  the CO2 of the replayed weather (`docs/modules/climate-game.md`). Made consistent: the land-cover layer of the game
  applied the observed CO2 against 300 ppm in the record (about 1 % less evapotranspiration in the 2020s than the
  calibrated model); it now uses the same rise as packages without land cover, so every package replays the record as
  calibrated.
- **Glacier albedo variants (Oetztal, with the Hintereisferner calibration): not adopted.**

  | Variant (layered soil) | Cal. / val. KGE | Val. NSE | Jul-Sep val. KGE | HEF cal. / val. (obs -380 / -1137) | VF val. (obs -875) |
  |---|---|---|---|---|---|
  | constant albedo, seed 1 / 2 | 0.926 / 0.903, 0.887 / 0.867 | 0.878, 0.764 | 0.815, 0.668 | -652 / -976, -631 / -952 | -902, -890 |
  | A: ice factor x observed albedo, seed 1 / 2 | 0.916 / 0.926, 0.910 / 0.918 | 0.857, 0.872 | 0.816, 0.783 | -724 / -943, -691 / -975 | -917, -943 |
  | B: radiation model with observed ice albedo, seed 1 / 2 | 0.950 / 0.919, 0.953 / 0.935 | 0.900, 0.904 | 0.890, 0.881 | -645 / -885, -548 / -819 | -820, -784 |
  | C: albedo-dependent snow melt, seed 2 | 0.946 / 0.930 | 0.872 | 0.816 | -613 / -914 | -863 |

  B is the only variant that is better on discharge in both seeds (validation NSE 0.90 against 0.76 to 0.88, July to
  September KGE 0.88 to 0.89) and brings the Hintereisferner calibration balance closer (-548 to -645 against -631 to
  -652), but it loses validation balance on both glaciers (HEF -819 to -885 against -952 to -976, observed -1137;
  Vernagtferner -784 to -820 against -890 to -902, observed -875), so the retreat after 1993 is slower. A loses the HEF
  calibration balance, C the low flows (validation MAM7 3.20 against 3.97, observed 3.78). Moreover the game's and the
  country model's glacier layer is the temperature-index model without observed albedo (`package::parse_params` refuses
  `glacier_radiation`, `glacier_albedo_weight` and `glacier_snow_albedo`, the country model the radiation model), so a
  variant could not be used there. The Oetztal donor keeps the constant albedo (seed 1); B with a validation balance as
  good as the constant albedo would be worth porting the radiation model to the game (open point).

### Country model before and after

`pipeline/build_country.py regions/austria/country.toml --steps regionalise,validate`, the same 909 units, forcing, cut
inflows and 226 placed gauges as in the entry below; every variant rerun with the final code. Median KGE over the gauges
with 10 years or more (167 in 1963-1992, 219 in 1993-2023):

| Variant | Donors | Median KGE 1963-1992 / 1993-2023 | Quartiles 1993-2023 | KGE > 0.5 (1993-2023) |
|---|---|---|---|---|
| before | 4 donors, old parameter files | 0.249 / 0.225 | -0.562 / 0.527 | 28 % |
| layered soil only | 4 donors recalibrated with the layered soil | 0.338 / 0.301 | -0.293 / 0.546 | 30 % |
| new donors, bucket | 11 donors, single store recalibrated | 0.602 / 0.550 | 0.332 / 0.692 | 57 % |
| **after** | 11 donors, layered soil | **0.606 / 0.561** | 0.364 / 0.695 | 61 % |

Donor areas after (share of the 96,184 km2): Grosse Rodl 15.0 %, Gurk 13.3 %, Goellersbach 12.8 %, Traun 10.3 %,
Oetztal 9.5 %, Kainach 9.1 %, Lafnitz 8.5 %, Kamp 7.6 %, Liesing 6.2 %, Opponitz 4.3 %, Greimpersdorf (below Opponitz)
3.3 % (before: Greimpersdorf 66 %).

Median KGE by region (hydrographic service of the gauge in the eHYD master data; Vienna and MA 31 with Lower Austria,
viadonau for the Danube), same gauges before and after:

| Region | Period | n | before | layered soil only | new donors, bucket | after | KGE > 0.5 before / after | median beta before / after | median alpha before / after |
|---|---|---|---|---|---|---|---|---|---|
| Burgenland | 1963-1992 | 8 | -0.03 | 0.09 | 0.52 | 0.53 | 0 / 62 % | 1.07 / 0.91 | 1.77 / 0.66 |
| Burgenland | 1993-2023 | 13 | 0.11 | 0.26 | 0.46 | 0.51 | 15 / 54 % | 0.96 / 1.04 | 1.41 / 0.65 |
| Carinthia | 1963-1992 | 20 | -0.42 | -0.16 | 0.45 | 0.55 | 0 / 60 % | 1.31 / 1.06 | 2.29 / 1.27 |
| Carinthia | 1993-2023 | 28 | -0.88 | -0.44 | 0.37 | 0.47 | 0 / 43 % | 1.34 / 1.15 | 2.78 / 1.42 |
| Lower Austria | 1963-1992 | 32 | 0.33 | 0.34 | 0.44 | 0.48 | 34 / 47 % | 0.97 / 0.96 | 1.26 / 0.96 |
| Lower Austria | 1993-2023 | 43 | 0.22 | 0.11 | 0.42 | 0.47 | 28 / 47 % | 0.96 / 1.01 | 1.09 / 1.00 |
| Upper Austria | 1963-1992 | 29 | 0.38 | 0.42 | 0.62 | 0.65 | 31 / 72 % | 1.02 / 0.95 | 1.57 / 1.16 |
| Upper Austria | 1993-2023 | 31 | 0.26 | 0.40 | 0.59 | 0.62 | 35 / 65 % | 1.06 / 0.95 | 1.68 / 1.23 |
| Salzburg | 1963-1992 | 13 | 0.50 | 0.49 | 0.66 | 0.66 | 54 / 85 % | 1.14 / 0.86 | 1.44 / 1.03 |
| Salzburg | 1993-2023 | 16 | 0.47 | 0.49 | 0.64 | 0.63 | 38 / 81 % | 1.10 / 0.80 | 1.44 / 0.95 |
| Styria | 1963-1992 | 30 | -0.02 | 0.27 | 0.69 | 0.70 | 10 / 90 % | 1.21 / 0.88 | 1.95 / 0.88 |
| Styria | 1993-2023 | 39 | -0.23 | 0.10 | 0.58 | 0.63 | 10 / 82 % | 1.15 / 0.86 | 2.18 / 0.87 |
| Tyrol | 1963-1992 | 26 | 0.35 | 0.42 | 0.49 | 0.51 | 31 / 54 % | 1.17 / 1.05 | 1.61 / 1.45 |
| Tyrol | 1993-2023 | 34 | 0.45 | 0.49 | 0.55 | 0.54 | 47 / 56 % | 1.14 / 1.03 | 1.43 / 1.39 |
| Vorarlberg | 1963-1992 | 5 | 0.57 | 0.56 | 0.63 | 0.51 | 100 / 100 % | 1.20 / 1.13 | 1.26 / 1.36 |
| Vorarlberg | 1993-2023 | 8 | 0.52 | 0.52 | 0.49 | 0.51 | 50 / 50 % | 1.24 / 1.29 | 1.30 / 1.39 |
| Danube (viadonau) | 1963-1992 | 4 | 0.67 | 0.68 | 0.82 | 0.79 | 100 / 100 % | 1.08 / 1.05 | 1.31 / 1.04 |
| Danube (viadonau) | 1993-2023 | 7 | 0.71 | 0.72 | 0.80 | 0.78 | 100 / 100 % | 1.07 / 1.04 | 1.27 / 0.99 |
| all | 1963-1992 | 167 | 0.25 | 0.34 | 0.60 | 0.61 | 28 / 68 % | 1.12 / 0.96 | 1.65 / 1.05 |
| all | 1993-2023 | 219 | 0.23 | 0.30 | 0.55 | 0.56 | 28 / 61 % | 1.11 / 0.99 | 1.60 / 1.07 |

Selected gauges, KGE 1963-1992 / 1993-2023 before -> after: Mur at Graz 0.03 / -0.25 -> 0.71 / 0.63; Gurk at Moelbling
- / -1.01 -> - / 0.75; Lavant at Krottendorf -1.83 / -1.48 -> 0.41 / 0.51; Feistritz at Anger -0.52 / -1.84 -> 0.73 / 0.69;
Lafnitz at Eltendorf -0.04 / 0.18 -> 0.51 / 0.55; Grosse Muehl at Teufelmuehle 0.19 / -0.20 -> 0.71 / 0.55; Kamp at Stiefern
0.52 / 0.43 -> 0.63 / 0.75; Zaya at Niederabsdorf -0.65 / -0.63 -> 0.03 / 0.61; Wulka at Schuetzen -0.01 / -0.16 -> 0.65 /
0.51; Danube at Kienstock 0.68 / 0.71 -> 0.82 / 0.82; the donor gauges Ybbs at Opponitz 0.80 / 0.86 -> 0.82 / 0.77, Ybbs at
Greimpersdorf 0.83 / 0.88 -> 0.84 / 0.87, Traun at Steeg 0.73 / 0.65 -> 0.72 / 0.63, Oetztaler Ache at Tumpen 0.87 / 0.91
-> 0.86 / 0.89. Still poor: the regulated rivers of entry below (Zemmbach -8.7, Malta -2.7 in 1993-2023), the Thaya at
Raabs (0.14, the Czech Thaya outside the domain) and the Pulkau (0.19).

Findings on the country:

1. **The new donors carry the gain** (median 0.23 -> 0.55 in 1993-2023 with the bucket); the recalibration with the
   layered soil alone gives 0.23 -> 0.30 (mostly the four donors' new aquifer and karst values, Styria and Carinthia),
   and the layered soil on top of the new donors adds 0.01 (0.550 -> 0.561, 57 -> 61 % above 0.5), within what a change
   of seeds would give.
2. The too flashy and too wet flows of the south and east are gone: median alpha 1.60 -> 1.07, beta 1.11 -> 0.99;
   Styria 82 % and Carinthia 43 % of the gauges above 0.5 (before 10 % and 0 %). Lower Austria (0.47) and Burgenland
   (0.51) are the weakest regions now: the Weinviertel brooks have one weak donor (Goellersbach), and the Thaya and March
   tributaries are cut by the domain.
3. Vorarlberg and Tyrol change little: their units keep the Oetztal and Traun sets; the Bregenzerach and the Ill would
   need a donor of the flysch and Helvetic nappes of the west.

### Aquifer: mass balance with very permeable aquifers (fix)

The game's season check (`frontend/scripts/smoke.gd`, balance within 1e-6 mm per 100 units) failed with the new
Ybbs parameter files (Opponitz 3.2e-6 mm, Greimpersdorf 1.4 mm in the first season), with or without the layered soil;
the old files gave 1e-10 mm. Two causes in `groundwater.rs`: (1) the conjugate-gradient solve was for the heads, whose
right-hand side is the stored volume (storage coefficient times head above sea level), so its relative tolerance allowed
0.02 m3 per day and cell; it now solves for the head change, whose right-hand side is of the size of the fluxes; (2) with
a very permeable aquifer (Greimpersdorf `log10_conductivity_ms` -2.36, gravel) lateral flow can drain a cell below its base
within one step (lagged transmissivity); the clamp at the base added that water. The water is now taken back from the
neighbours that received it (and from the drains for what they cannot give), test
`a_cell_drained_below_its_base_keeps_the_balance`. All packages now close to 1e-10 mm per season. The calibrations ran
with the earlier aquifer; the scores above are re-evaluations with the fixed one (Greimpersdorf validation MAM7 9.06 ->
8.59 m3/s, the other scores within 0.004).

Open points: Opponitz validation below the old file (more seeds or more DDS runs for the 3 extra parameters); a donor for the
west (Vorarlberg flysch) and a second Pannonian donor; the infiltration capacity needs sub-daily data or a soil map to be
identified; the radiation glacier model in the game (variant B). The re-exported country package
(`data/export/austria`) fails the spin-up of `frontend/scripts/smoke.gd`: the active storage falls by 48 mm in the second
cycle and still 10 mm in the 40th (the old package converged in 4). The new zone aquifers are thick and permeable (Traun set
173 m, specific yield 0.21; Opponitz 157 m; Liesing 108 m; Greimpersdorf log10 K -2.36) and the 10 km units are linked
across drain levels hundreds of metres apart, so the upland cells drain slowly into the valleys below their drain levels
(the CLI runs start in 1950 from the drain levels and carry the same transient). To decide: cap the zone aquifers in the
country model, start the heads from a steady state, or relax the spin-up criterion. The Greimpersdorf and Oetztal packages
fail `smoke.gd` as main's do (a season-0 disease outbreak; the Oetztal package has no demand tables); the Opponitz package
passes `frontend/check.sh`.

Note at the merge (2026-11-24): the scores of this entry were computed on the 909-unit country model, before the
extended domain below was merged. The rerun on the 1,216-unit domain and the decision on the spin-up (steady-state start)
are in the entry "steady-state spin-up, twelve donors and parameter zones" above.

## 2026-11-24: country model with the returning rivers (extended domain)

Decision of 2026-11-24: Austrian water that leaves the country and comes back must stay in the model, so player
actions on the Lech, Isar, Breitach and Thaya reach the Danube and the March (`docs/modules/country.md`, 1.1). The
Passau and Hohenau cuts are replaced by cuts on foreign rivers above the point where they meet Austrian water: the
Danube at Neu-Ulm above the Iller, twelve gauged Bavarian tributaries without Austrian water (Woernitz, Altmuehl,
Naab, Regen, Amper, Mindel, Guenz, Zusam, Schwarze Laber, Grosse Laber, Vils, Ilz; GKD Bayern, CC BY 4.0) and the
March above the Thaya (Hohenau minus Bernhardsthal from 1999, Hohenau scaled by 0.62 1986-1998, Angern scaled by 0.60
1977-1985). The domain grows from 96,184 to 130,784 km2 (46,789 km2 abroad: 30,943 km2 Germany, 11,408 km2 Czechia)
and from 909 to 1,216 units; 441 units run on scaled ERA5-Land (337 lattice nodes). Same donors, same method, no
recalibration; the Greimpersdorf set now takes 71 % of the area (276 of the 285 German units and all 104 Czech units).
Run: `pipeline/build_country.py regions/austria/country.toml --steps network,glaciers,climate,boundaries,regionalise,validate`
(5 minutes with the ERA5-Land nodes cached; 40 ms per season of 1,216 units).

| Gauges | Period | n before | KGE median before | n now | KGE median now | same gauges before / now | KGE > 0.5 before / now |
|---|---|---|---|---|---|---|---|
| all | 1963-1992 | 167 | 0.25 | 170 | 0.22 | 0.25 / 0.25 (149) | 28 % / 24 % |
| all | 1993-2023 | 219 | 0.22 | 219 | 0.19 | 0.22 / 0.21 (193) | 28 % / 26 % |
| 1000 km2 and more | 1963-1992 | 44 | 0.31 | 52 | 0.26 | 0.32 / 0.28 (43) | 34 % / 23 % |
| 1000 km2 and more | 1993-2023 | 61 | 0.40 | 70 | 0.34 | 0.41 / 0.37 (60) | 36 % / 30 % |

The rivers that changed (KGE 1963-1992 / 1993-2023; r, alpha, beta of 1993-2023 in the new model):

| Gauge | River | Station | km2 | before | now | r | alpha | beta |
|---|---|---|---|---|---|---|---|---|
| gkd:10039802 | Donau | Donauwoerth | 12017 (grid) | - / - | 0.23 / 0.32 | 0.91 | 1.46 | 1.49 |
| gkd:10053009 | Donau | Kelheim | 20450 (grid) | - / - | 0.03 / 0.19 | 0.92 | 1.67 | 1.46 |
| gkd:10062000 | Donau | Schwabelweis | 32825 (grid) | - / - | 0.31 / 0.38 | 0.93 | 1.47 | 1.40 |
| gkd:10088003 | Donau | Hofkirchen | 45132 (grid) | - / - | 0.18 / 0.34 | 0.93 | 1.55 | 1.37 |
| gkd:16005701 | Isar | Muenchen | 3220 (grid) | - / - | -1.03 / -0.67 | 0.76 | 2.24 | 2.08 |
| gkd:16008506 | Isar | Plattling | 9028 (grid) | - / - | -0.20 / -0.03 | 0.84 | 1.99 | 1.26 |
| 207019 | Donau | Achleiten | 76653 | - / 0.69 | - / 0.38 | 0.92 | 1.56 | 1.25 |
| 207035 | Donau | Aschach | 78190 | 0.64 / 0.70 | 0.22 / 0.38 | 0.92 | 1.55 | 1.26 |
| 207134 | Donau | Melk | 94813 | 0.65 / 0.70 | 0.40 / 0.50 | 0.91 | 1.45 | 1.20 |
| 207357 | Donau | Kienstock | 95970 | 0.68 / 0.71 | 0.43 / 0.51 | 0.91 | 1.44 | 1.20 |
| 207274 | Donau | Hainburg | 104727 | 0.70 / 0.72 | 0.47 / 0.53 | 0.89 | 1.41 | 1.20 |
| 207308 | March | Hohenau | 24138 | - / - | - / 0.72 | 0.97 | 0.84 | 0.77 |
| 207324 | March | Angern | 25624 | - / - | 0.66 / 0.69 | 0.96 | 0.83 | 0.75 |
| 208629 | Thaya | Raabs | 1406 | 0.03 / 0.03 | 0.26 / 0.25 | 0.65 | 0.75 | 0.39 |
| 209171 | Thaya | Hardegg | 2382 | - / - | 0.15 / 0.19 | 0.66 | 0.70 | 0.33 |
| 209601 | Maehrische Thaya | Alberndorf | 622 | - / - | - / 0.10 | 0.55 | 0.66 | 0.30 |

Findings:

1. **The Danube loses its observed inflow and pays for it.** Before, 47,000 km2 of the Danube above Passau were the
   observed Achleiten minus Schaerding series; now the Iller, Lech, Isar and the ungauged Bavarian tributaries are
   simulated with Austrian donor sets on scaled ERA5-Land. They give too much and too flashy water (Danube at Kelheim
   beta 1.46, alpha 1.67; Isar at Munich beta 2.08, where the Walchensee and Munich diversions also take water past
   the gauge), and the Austrian Danube drops from KGE 0.69-0.73 to 0.38-0.54 in 1993-2023 (r stays 0.89-0.92; the
   error is volume and variability). A first version with only the five large Bavarian cuts scored 0.30-0.49; cutting
   the eight gauged smaller tributaries (7,800 km2 less simulated land) gave the numbers above.
2. **The March and the Thaya are now in the model.** Hohenau (0.72) and Angern (0.69) are scored for the first time
   (below the cut before), driven by the observed March above the Thaya plus the simulated Thaya. The Austrian Thaya
   gains (Raabs 0.03 to 0.25) but stays far too dry (beta 0.3-0.4, Hardegg, Alberndorf); the Czech units get 549 mm of
   precipitation (median) and the Greimpersdorf set: no donor fits the dry crystalline north-east (finding 2 of the
   previous section).
3. **Elsewhere nothing changes in kind.** The same 193 gauges score a median of 0.21 instead of 0.22 (1993-2023);
   small shifts come from the attribute spreads of the larger unit set, which move a few units to another donor
   (Lech at Steeg 0.44 to 0.37, Gurk at Maitratten-Gnesau -1.14 to 0.14).

Next steps (for the user): a regional calibration of the Bavarian molasse and of the north-east (the GKD gauges of the
Isar, the Danube and the Lech, and Hohenau, Raabs and Hardegg for the Thaya) as new parameter zones; or observed-anomaly
coupling (a cut series plus the simulated change caused by the player) where a hindcast matters more than closure.

## 2026-11-24: Austria as one model (country model, stage 3), KGE per eHYD gauge

The country model of `docs/modules/country.md`: 909 units of 10 km on the 200 m country grid (96,184 km2: Austria and
12,190 km2 of foreign headwaters), forcing from the national SPARTACUS files and the ERA5-Land lattice (123 units
outside SPARTACUS on scaled reanalysis; check 1991-2020 of the scaled reanalysis against SPARTACUS over the
gridded units: precipitation bias +0.1 %, daily r 0.85, 30-day r 0.97, t_max bias -0.14 C), the four cut inflows
(Danube above the Inn 659 m3/s, Inn at Kajetansbruecke 59 m3/s, Alpenrhein at Bangs 161 m3/s, March at Hohenau
98 m3/s; the Danube and the March before 1977 are day-of-year means), glaciers of the 1969 inventory (542 km2) with
the Oetztal melt parameters, and no recalibration: every unit runs the parameter set of one of the four calibrated
catchments, chosen by attribute similarity (mean elevation, karst share, mean annual precipitation, aridity) with
a proximity term of 100 km. The Greimpersdorf set (flysch, molasse) takes 66 % of the area, the Oetztal set 17 %,
the Traun set 13 %, the Opponitz set 4 %. Gauges: every eHYD daily series of at least 100 km2 (372); 226 lie on a
unit outlet whose upstream area is within 20 % of the published one and on the gauge's own flow path; scores where
a period has at least 10 years. Run: `pipeline/build_country.py regions/austria/country.toml --steps validate`
(13 s for 1950-2023, 44 ms per season); table `data/processed/austria/validation/validation.csv`.

| Gauges | Period | n (10 years or more) | KGE median | quartiles | KGE > 0.5 | r median | alpha median | beta median |
|---|---|---|---|---|---|---|---|---|
| all | 1963-1992 | 167 | 0.25 | -0.23 / 0.54 | 28 % | 0.73 | 1.65 | 1.13 |
| all | 1993-2023 | 219 | 0.22 | -0.57 / 0.53 | 28 % | 0.71 | 1.60 | 1.11 |
| donor oetztaler-ache-tumpen | 1963-1992 | 33 | 0.36 | 0.20 / 0.63 | 39 % | 0.86 | 1.48 | 1.21 |
| donor oetztaler-ache-tumpen | 1993-2023 | 44 | 0.42 | -0.22 / 0.68 | 45 % | 0.83 | 1.44 | 1.20 |
| donor traun-steeg | 1963-1992 | 23 | 0.34 | -0.07 / 0.55 | 30 % | 0.77 | 1.63 | 1.12 |
| donor traun-steeg | 1993-2023 | 26 | 0.35 | -0.14 / 0.51 | 27 % | 0.76 | 1.58 | 1.13 |
| donor ybbs-greimpersdorf-below-opponitz | 1963-1992 | 102 | 0.09 | -0.38 / 0.42 | 21 % | 0.68 | 1.76 | 1.13 |
| donor ybbs-greimpersdorf-below-opponitz | 1993-2023 | 135 | 0.03 | -0.69 / 0.45 | 19 % | 0.66 | 1.75 | 1.09 |
| donor ybbs-opponitz | 1963-1992 | 9 | 0.64 | 0.48 / 0.74 | 67 % | 0.78 | 1.31 | 0.99 |
| donor ybbs-opponitz | 1993-2023 | 14 | 0.70 | 0.50 / 0.78 | 71 % | 0.77 | 1.12 | 1.00 |
| 1000 km2 and more | 1963-1992 | 44 | 0.31 | 0.06 / 0.65 | 34 % | 0.86 | 1.60 | 1.15 |
| 1000 km2 and more | 1993-2023 | 61 | 0.40 | -0.08 / 0.67 | 36 % | 0.82 | 1.50 | 1.12 |

The donor column is the donor of the gauge's own unit (larger catchments mix donors upstream). Variants on the same
inputs (1963-1992 / 1993-2023, median KGE over the same gauges): spatial proximity only (nearest donor catchment,
`--method proximity`) 0.11 / 0.06; similarity without glaciers 0.26 / 0.23.

Findings:

1. **Where a donor fits, the regionalised model is good.** The donor catchments themselves score as in their own
   models (Opponitz 0.86, Greimpersdorf 0.88, Tumpen 0.91, Steeg 0.65 in 1993-2023), the Tyrolean Inn with the Oetztal
   set 0.80 to 0.90 from Prutz to Jenbach, the units of the Opponitz set (limestone Pre-Alps) a median of 0.70. The
   Danube scores 0.69 to 0.72 in 1993-2023 (Achleiten to Hainburg), mostly the observed inflow at Passau, with a too variable
   Austrian contribution (alpha 1.25 to 1.29).
2. **Where no donor fits, it fails.** The Greimpersdorf set on the crystalline hills of the south and east (Mur,
   Lavant, Gurk, Raab, Lafnitz, Feistritz), the molasse of the Innviertel and the Waldviertel gives far too flashy
   flows (median alpha 1.75, peaks several times the observed) and too much water (beta 1.1 to 1.4): median KGE
   0.03 in 1993-2023, Mur at Graz -0.25. The four donors are all from wet limestone or high Alpine catchments; no
   donor represents the drier crystalline and lowland east. Attribute similarity is still much better than
   proximity alone (0.22 against 0.06).
3. **Regulated and losing rivers** cannot be matched by a natural model: the Zillertal (Zemmbach beta 8.9), the
   Malta (Koelnbrein diversion, beta 5.5), the Ill above the Illwerke (beta 4.4), the Schwarza (springs piped to
   Vienna, beta 4.8) and the Leitha (losing into the Steinfeld gravels, beta 6.1). The glaciers help the
   unregulated glacier rivers (Oetztaler Ache at Tumpen 0.77 without, 0.91 with; Ruetz 0.64 to 0.72) and make the
   regulated ones worse (Zemmbach, Malta, Moell), where the glacier water is diverted.
4. **Boundary inflows and missing areas:** the Thaya at Raabs scores beta 0.25 because the Czech part of the
   Moravian Thaya drains through the March cut and is not in the domain (accepted limit of the cut at the time; since the
   extension of 2026-11-24 the Thaya is in the model, see above).
   146 gauges were not placed: mostly smaller than a unit (100 to 200 km2 between unit outlets), and the March and
   Thaya gauges above the cut.

Next step (decision for the user, not done here): regional calibration of new parameter zones against the gauges
of the regions without a donor (multi-gauge DDS on the country model, split sample in time and a hold-out of
gauges), or new catchment calibrations (for example the Lafnitz, the Gurk, the Kamp) as donors. Done 2026-11-24 with
seven new donors and the layered soil: entry "layered soil and new donors" above (median KGE 0.25 / 0.22 -> 0.61 / 0.56).

Per gauge (1993-2023 r, alpha, beta; "-" where the period has less than 10 years):

| HZB | River | Gauge | km2 | unit km2 | donor | KGE 1963-1992 | KGE 1993-2023 | r | alpha | beta |
|---|---|---|---|---|---|---|---|---|---|---|
| 205369 | Ager | Raudaschlsäge | 463 | 429 | Traun | -0.22 | -0.23 | 0.47 | 2.11 | 1.06 |
| 205427 | Ager | Schalchham | 950 | 958 | Ybbs lower | -0.34 | -0.33 | 0.70 | 2.29 | 1.10 |
| 205450 | Ager | Fischerau | 1256 | 1270 | Ybbs lower | -0.34 | -0.28 | 0.74 | 2.25 | 1.08 |
| 205500 | Alm | Friedlmühle | 326 | 347 | Ybbs lower | 0.43 | 0.19 | 0.80 | 1.73 | 1.30 |
| 204750 | Antiesen | Haging | 165 | 164 | Ybbs lower | 0.31 | 0.51 | 0.74 | 1.42 | 0.95 |
| 201822 | Brandenberger Ache | Mariathal | 273 | 247 | Traun | 0.45 | 0.63 | 0.77 | 1.26 | 1.12 |
| 200253 | Bregenzerach | Au | 147 | 147 | Traun | 0.50 | 0.47 | 0.85 | 1.46 | 1.22 |
| 200329 | Bregenzerach | Kennelbach | 824 | 825 | Oetztal | 0.75 | 0.75 | 0.83 | 0.87 | 1.11 |
| 201863 | Brixentaler Ache | Bruckhäusl | 322 | 325 | Ybbs lower | 0.27 | 0.46 | 0.71 | 1.44 | 1.14 |
| 208611 | Deutsche Thaya | Schwarzenau (Süd) | 176 | 150 | Ybbs lower | 0.27 | 0.35 | 0.59 | 0.93 | 0.50 |
| 214460 | Deutsche Thaya | Dobersberg (B30) | 598 | 672 | Ybbs lower | - | - | - | - | - |
| 207019 | Donau | Achleiten | 76653 | 70963 | Ybbs lower | - | 0.69 | 0.94 | 1.29 | 1.08 |
| 207035 | Donau | Wehrstelle KW Aschach | 78190 | 72242 | Ybbs lower | 0.64 | 0.70 | 0.94 | 1.28 | 1.09 |
| 207134 | Donau | Melk (Strom-km 2035 98) | 94813 | 89741 | Ybbs lower | 0.65 | 0.70 | 0.92 | 1.28 | 1.08 |
| 207357 | Donau | Kienstock | 95970 | 89963 | Ybbs lower | 0.68 | 0.71 | 0.92 | 1.27 | 1.07 |
| 207241 | Donau | Korneuburg | 101537 | 95742 | Ybbs lower | - | 0.73 | 0.89 | 1.24 | 1.06 |
| 207373 | Donau | Wildungsmauer | 103993 | 99644 | Ybbs lower | - | 0.71 | 0.89 | 1.25 | 1.08 |
| 207274 | Donau | Hainburg an der Donau | 104727 | 99644 | Ybbs lower | 0.70 | 0.72 | 0.90 | 1.25 | 1.07 |
| 200212 | Dornbirnerach | Hoher Steg | 114 | 98 | Oetztal | 0.51 | 0.58 | 0.73 | 0.73 | 1.19 |
| 202523 | Drau | Arnbach | 162 | 186 | Oetztal | - | -0.97 | 0.73 | 2.82 | 1.72 |
| 231092 | Drau | Lienz-Falkensteinsteg | 668 | 614 | Oetztal | - | -0.17 | 0.85 | 2.08 | 1.44 |
| 212316 | Drau | Lienz-Peggetz | 1876 | 1900 | Oetztal | 0.31 | 0.41 | 0.87 | 1.49 | 1.30 |
| 212324 | Drau | Oberdrauburg Ort | 2108 | 2083 | Oetztal | 0.39 | 0.40 | 0.87 | 1.50 | 1.30 |
| 213660 | Drau | Dellach | 2195 | 2193 | Traun | - | 0.24 | 0.86 | 1.66 | 1.34 |
| 212357 | Drau | Sachsenburg Süd | 2558 | 2564 | Ybbs lower | 0.32 | 0.22 | 0.85 | 1.66 | 1.38 |
| 213215 | Drau | Amlach | 4785 | 4813 | Ybbs lower | 0.21 | 0.15 | 0.85 | 1.78 | 1.30 |
| 213173 | Drau | Lavamünd Ort | 11043 | 11023 | Ybbs lower | - | -0.38 | 0.83 | 2.33 | 1.34 |
| 203711 | Enns | Altenmarkt im Pongau | 134 | 116 | Ybbs lower | 0.50 | 0.45 | 0.68 | 1.44 | 0.99 |
| 210641 | Enns | Schladming | 649 | 730 | Ybbs lower | -0.10 | -0.05 | 0.63 | 1.98 | 1.11 |
| 210740 | Enns | Trautenfels | 1517 | 1402 | Ybbs lower | - | 0.32 | 0.62 | 1.55 | 0.88 |
| 210799 | Enns | Liezen (Röthelbrücke) | 2132 | 2317 | Ybbs lower | 0.21 | 0.04 | 0.61 | 1.87 | 1.07 |
| 210823 | Enns | Admont (Enns) | 2651 | 2563 | Ybbs lower | - | 0.15 | 0.59 | 1.74 | 0.98 |
| 205757 | Enns | Jägerberg | 4998 | 4738 | Ybbs lower | 0.63 | 0.57 | 0.80 | 1.38 | 0.97 |
| 205922 | Enns | Steyr (Ortskai) | 5919 | 5862 | Ybbs lower | 0.70 | 0.56 | 0.81 | 1.40 | 0.99 |
| 210856 | Erzbach | Hieflau | 245 | 243 | Traun | 0.14 | 0.13 | 0.55 | 1.74 | 1.08 |
| 211029 | Feistritz | Anger | 408 | 408 | Ybbs lower | -0.52 | -1.84 | 0.54 | 3.77 | 1.37 |
| 214353 | Feistritz mit Kraftwerksdurchfluss | Feistritz am Wechsel (Summenpegel) | 114 | 108 | Ybbs lower | -1.35 | -0.43 | 0.06 | 0.13 | 0.35 |
| 212670 | Gail | Rattendorf | 595 | 571 | Traun | -0.61 | -0.56 | 0.74 | 2.42 | 1.59 |
| 212753 | Gail | Nötsch | 908 | 924 | Traun | -0.47 | -0.60 | 0.74 | 2.48 | 1.54 |
| 212787 | Gail | Federaun | 1305 | 1251 | Ybbs lower | -0.14 | -0.08 | 0.78 | 2.01 | 1.32 |
| 212761 | Gailitz | Thörl | 188 | 220 | Traun | 0.07 | 0.24 | 0.67 | 1.68 | 1.10 |
| 203208 | Gasteiner Ache | Bad Hofgastein | 221 | 257 | Oetztal | 0.72 | 0.71 | 0.71 | 1.00 | 1.00 |
| 201772 | Gerlosbach | Rohr | 197 | 184 | Oetztal | -0.02 | 0.05 | 0.56 | 1.84 | 1.00 |
| 211730 | Granitzenbach | Eppenstein | 153 | 155 | Ybbs lower | - | -1.83 | 0.48 | 3.78 | 1.18 |
| 205294 | Griesler Ache | St. Lorenz | 109 | 100 | Ybbs lower | 0.40 | 0.31 | 0.73 | 1.63 | 1.09 |
| 202382 | Großache | Kössen-Hütte | 701 | 675 | Traun | - | 0.33 | 0.76 | 1.61 | 1.17 |
| 207738 | Große Erlauf | Kienberg (Neuhaus) | 203 | 192 | Ybbs upper | 0.74 | 0.79 | 0.82 | 1.06 | 0.91 |
| 209882 | Große Erlauf | Scheibbs (Kardinal König Brücke) | 330 | 314 | Ybbs upper | - | 0.80 | 0.83 | 1.09 | 0.96 |
| 204891 | Große Mühl | Vorderanger | 125 | 144 | Ybbs lower | 0.20 | 0.18 | 0.74 | 1.78 | 1.02 |
| 204917 | Große Mühl | Furtmühle | 256 | 256 | Ybbs lower | 0.09 | 0.08 | 0.71 | 1.87 | 0.94 |
| 204933 | Große Mühl | Teufelmühle | 453 | 486 | Ybbs lower | 0.19 | -0.20 | 0.71 | 2.16 | 1.01 |
| 208017 | Große Tulln | Siegersdorf | 202 | 199 | Ybbs lower | 0.60 | 0.57 | 0.66 | 0.94 | 0.74 |
| 210526 | Grundlseer-Traun | Archkogl | 114 | 107 | Traun | 0.60 | 0.53 | 0.77 | 1.39 | 1.13 |
| 210773 | Gulling | Aigen im Ennstal-Ketten | 156 | 133 | Ybbs lower | 0.02 | -0.58 | 0.41 | 2.46 | 0.91 |
| 212860 | Gurk | Maitratten-Gnesau | 201 | 224 | Ybbs lower | -0.66 | -1.14 | 0.45 | 3.04 | 1.36 |
| 212878 | Gurk | Urschwirtbrücke | 230 | 224 | Ybbs lower | -0.38 | -0.75 | 0.46 | 2.65 | 1.24 |
| 213397 | Gurk | Mölbling | 1061 | 969 | Ybbs lower | - | -1.01 | 0.51 | 2.95 | 1.05 |
| 208058 | Göllersbach | Obermallebarn | 380 | 389 | Ybbs lower | -0.69 | -0.63 | 0.17 | 0.01 | 0.00 |
| 212936 | Görtschitz | Brückl | 316 | 293 | Ybbs lower | -2.07 | -2.45 | 0.44 | 4.40 | 1.15 |
| 210310 | Güns | Rattersdorf | 265 | 258 | Ybbs lower | -0.75 | -0.56 | 0.59 | 2.49 | 1.21 |
| 231662 | Ill | Lorüns-Äule | 535 | 546 | Oetztal | - | -3.01 | 0.53 | 3.00 | 4.44 |
| 231688 | Ill | Beschling | 1136 | 1144 | Oetztal | - | -0.61 | 0.84 | 2.20 | 2.05 |
| 200147 | Ill | Gisingen | 1278 | 1272 | Oetztal | 0.68 | 0.67 | 0.80 | 1.24 | 0.91 |
| 211920 | Ingeringbach | Hammerjäger | 198 | 207 | Ybbs lower | - | -1.05 | 0.37 | 2.93 | 1.24 |
| 201194 | Inn | Prutz | 2462 | 2439 | Oetztal | 0.88 | 0.80 | 0.95 | 0.88 | 0.85 |
| 201319 | Inn | Imst (Bahnhof) | 3842 | 3640 | Oetztal | - | 0.88 | 0.93 | 1.01 | 0.90 |
| 201459 | Inn | Magerbach | 5119 | 5094 | Oetztal | 0.79 | 0.89 | 0.93 | 1.08 | 1.00 |
| 230078 | Inn | Telfs (Fußgängersteg) | 5290 | 5344 | Oetztal | - | 0.90 | 0.91 | 1.05 | 0.98 |
| 201525 | Inn | Innsbruck (oberh. Sill) | 5772 | 5788 | Oetztal | 0.82 | 0.88 | 0.90 | 1.07 | 1.00 |
| 201681 | Inn | Jenbach-Rotholz | 7231 | 7228 | Traun | 0.78 | 0.88 | 0.90 | 1.07 | 1.01 |
| 201806 | Inn | Brixlegg | 8504 | 8379 | Oetztal | - | - | - | - | - |
| 201889 | Inn | Kirchbichl-Bichlwang | 9310 | 9490 | Ybbs lower | 0.72 | 0.79 | 0.88 | 1.16 | 1.07 |
| 206201 | Inn | Schärding (Schreibpegel) | 25520 | 25127 | Ybbs lower | 0.39 | 0.53 | 0.86 | 1.42 | 1.14 |
| 201095 | Isar | Scharnitz (Weidach) | 204 | 201 | Traun | -1.57 | -1.07 | 0.75 | 2.99 | 1.53 |
| 205187 | Ischl | Bad Ischl (Giselabrücke) | 252 | 212 | Traun | 0.70 | 0.63 | 0.79 | 1.31 | 1.05 |
| 212092 | Isel | Brühl | 518 | 538 | Oetztal | 0.46 | 0.54 | 0.89 | 1.37 | 1.25 |
| 212167 | Isel | Lienz | 1199 | 1147 | Oetztal | 0.49 | 0.58 | 0.89 | 1.36 | 1.19 |
| 211334 | Kainach | Voitsberg | 210 | 231 | Ybbs lower | -0.38 | -0.66 | 0.55 | 2.52 | 1.48 |
| 211342 | Kainach | Lieboch | 767 | 849 | Ybbs lower | -0.18 | -0.36 | 0.69 | 2.27 | 1.39 |
| 207944 | Kamp | Zwettl (Bahnbrücke) | 622 | 657 | Ybbs lower | -0.05 | 0.19 | 0.71 | 1.75 | 0.97 |
| 207985 | Kamp | Rosenburg (EVN) | 1150 | 1151 | Ybbs lower | 0.06 | 0.23 | 0.71 | 1.70 | 0.87 |
| 207993 | Kamp | Stiefern | 1493 | 1491 | Ybbs lower | 0.52 | 0.43 | 0.73 | 1.46 | 0.78 |
| 201848 | Kelchsauer Ache | Hörbrunn | 134 | 114 | Oetztal | 0.34 | 0.53 | 0.62 | 1.28 | 1.04 |
| 201913 | Kitzbüheler Ache | Kitzbühel (Bahnhofsbrücke) | 153 | 169 | Ybbs lower | 0.23 | 0.44 | 0.69 | 1.42 | 1.21 |
| 210591 | Koppentraun | Bad Aussee (Hadeksteg) | 306 | 286 | Traun | - | - | - | - | - |
| 205641 | Krems | Kremsmünster (Ort) | 147 | 154 | Ybbs lower | 0.48 | 0.26 | 0.76 | 1.68 | 1.17 |
| 207878 | Krems | Imbach | 306 | 285 | Ybbs lower | 0.40 | 0.40 | 0.65 | 1.06 | 0.52 |
| 205658 | Krems | Kremsdorf | 365 | 329 | Ybbs lower | 0.56 | 0.49 | 0.76 | 1.45 | 0.97 |
| 210997 | Lafnitz | Rohrbach an der Lafnitz | 268 | 283 | Ybbs lower | -1.16 | -1.94 | 0.58 | 3.87 | 1.51 |
| 211680 | Lafnitz | Hammerkastell | 286 | 283 | Ybbs lower | -0.94 | -1.87 | 0.58 | 3.80 | 1.48 |
| 211003 | Lafnitz | Wörth an der Lafnitz | 439 | 477 | Ybbs lower | -0.25 | -0.70 | 0.62 | 2.62 | 1.34 |
| 210211 | Lafnitz | Dobersdorf | 925 | 904 | Ybbs lower | -0.33 | 0.10 | 0.62 | 1.80 | 1.11 |
| 210401 | Lafnitz | Eltendorf (Hackenwiesen) | 1956 | 1983 | Ybbs lower | -0.04 | 0.18 | 0.70 | 1.75 | 1.14 |
| 208462 | Lainsitz | Ehrendorf | 268 | 270 | Ybbs lower | 0.10 | -0.08 | 0.61 | 2.00 | 1.07 |
| 203307 | Lammer | Obergäu | 394 | 338 | Traun | 0.69 | 0.73 | 0.75 | 1.07 | 0.93 |
| 213363 | Lavant | Bad St. Leonhard | 201 | 201 | Ybbs lower | - | -2.49 | 0.49 | 4.44 | 1.35 |
| 213371 | Lavant | Fischering | 716 | 666 | Ybbs lower | - | -1.68 | 0.58 | 3.63 | 1.27 |
| 213090 | Lavant | Krottendorf | 954 | 931 | Ybbs lower | -1.83 | -1.48 | 0.61 | 3.44 | 1.22 |
| 211797 | Laßnitz | Wettmannstätten | 216 | 188 | Ybbs lower | - | -0.25 | 0.71 | 2.20 | 1.19 |
| 201012 | Lech | Steeg | 248 | 249 | Traun | 0.22 | 0.44 | 0.84 | 1.54 | 1.08 |
| 201087 | Lech | Lechaschau | 1012 | 1016 | Traun | 0.26 | 0.33 | 0.88 | 1.64 | 1.16 |
| 200352 | Leiblach | Unterhochsteg | 102 | 109 | Oetztal | - | - | - | - | - |
| 200394 | Leiblach mit Werkskanal | Unterhochsteg (Summenpegel) | 102 | 109 | Oetztal | - | - | - | - | - |
| 209288 | Leitha | Zillingdorf | 1242 | 1056 | Ybbs lower | -3.72 | -4.44 | 0.73 | 2.82 | 6.12 |
| 215517 | Leitha | Götzendorf | 1710 | 1960 | Ybbs lower | - | - | - | - | - |
| 203489 | Leoganger Ache | Uttenhofen | 112 | 110 | Traun | -0.69 | -0.99 | 0.63 | 2.79 | 1.79 |
| 212431 | Lieser | Gmünd-Ort | 359 | 347 | Oetztal | 0.20 | 0.36 | 0.69 | 1.45 | 1.34 |
| 211169 | Liesing | Kammern im Liesingtal | 266 | 236 | Ybbs lower | -0.82 | -1.23 | 0.41 | 3.15 | 1.07 |
| 212472 | Malta | Pflüglhof | 130 | 119 | Oetztal | 0.21 | -5.21 | 0.54 | 5.25 | 5.51 |
| 212498 | Malta | Sandriesen | 267 | 234 | Oetztal | 0.22 | -2.01 | 0.76 | 3.30 | 2.93 |
| 204677 | Mattig | Jahrsdorf | 447 | 409 | Ybbs lower | -5.05 | -4.16 | 0.55 | 6.03 | 2.05 |
| 202846 | Melach | In der Au (Summenpegel) | 205 | 216 | Oetztal | - | -1.29 | 0.77 | 3.11 | 1.84 |
| 207837 | Melk | Matzleinsdorf | 285 | 281 | Ybbs lower | 0.56 | 0.37 | 0.59 | 0.66 | 0.67 |
| 213306 | Metnitz | Grades-Zwatshof | 145 | 154 | Ybbs lower | -2.18 | -2.14 | 0.41 | 4.07 | 1.35 |
| 212894 | Metnitz | Hirt | 469 | 410 | Ybbs lower | -1.30 | -1.67 | 0.49 | 3.62 | 1.16 |
| 203752 | Mur | St. Michael i. Lg. (Mur) | 289 | 293 | Oetztal | 0.36 | 0.42 | 0.63 | 1.44 | 1.08 |
| 203794 | Mur | Mörtelsdorf | 367 | 338 | Ybbs lower | 0.58 | 0.48 | 0.67 | 1.40 | 1.00 |
| 203976 | Mur | Kendlbruck | 955 | 1002 | Ybbs lower | - | 0.31 | 0.59 | 1.56 | 0.97 |
| 211086 | Mur | Gestüthof | 1700 | 1764 | Ybbs lower | 0.26 | 0.09 | 0.61 | 1.81 | 1.07 |
| 211102 | Mur | St. Georgen ob Judenburg | 2368 | 2379 | Ybbs lower | 0.15 | 0.12 | 0.61 | 1.79 | 1.05 |
| 211136 | Mur | Zeltweg | 2958 | 3348 | Ybbs lower | 0.00 | -0.26 | 0.55 | 2.17 | 1.14 |
| 211292 | Mur | Bruck an der Mur unter Mürz | 6214 | 6261 | Ybbs lower | 0.06 | -0.31 | 0.62 | 2.25 | 1.17 |
| 211763 | Mur | Friesach | 6792 | 6927 | Ybbs lower | - | -0.25 | 0.67 | 2.20 | 1.18 |
| 211326 | Mur | Graz | 6993 | 6927 | Ybbs lower | 0.03 | -0.25 | 0.66 | 2.18 | 1.27 |
| 211466 | Mur | Spielfeld | 9480 | 9477 | Ybbs lower | -0.05 | -0.21 | 0.74 | 2.17 | 1.17 |
| 211490 | Mur | Mureck (Schreibpegel) | 9770 | 9600 | Ybbs lower | -0.04 | -0.17 | 0.75 | 2.13 | 1.17 |
| 211516 | Mur mit Ausleitung | Mureck mit Ausleitung (Summenpegel) | 9770 | 9600 | Ybbs lower | - | -0.10 | 0.75 | 2.06 | 1.14 |
| 211573 | Mur mit Mühlkanal | Graz mit MK (Summenpegel) | 6993 | 6927 | Ybbs lower | 0.06 | -0.23 | 0.66 | 2.18 | 1.16 |
| 211870 | Mur mit Mühlkanal | Mellach mit MK (Summenpegel) | 7296 | 7233 | Ybbs lower | - | -0.23 | 0.69 | 2.18 | 1.16 |
| 213926 | Möll | Heiligenblut-Winkl | 142 | 138 | Oetztal | - | -2.20 | 0.82 | 3.64 | 2.80 |
| 212373 | Möll | Winklern | 413 | 476 | Oetztal | -0.95 | -1.41 | 0.90 | 2.90 | 2.48 |
| 213124 | Möll | Flattach | 706 | 609 | Oetztal | -0.16 | 0.03 | 0.85 | 1.90 | 1.33 |
| 212399 | Möll | Kolbnitz-Verbund | 1047 | 1088 | Oetztal | -0.46 | -0.37 | 0.79 | 2.20 | 1.62 |
| 214536 | Mürz | Totes Weib | 104 | 101 | Ybbs upper | - | 0.76 | 0.78 | 1.06 | 0.93 |
| 211227 | Mürz | Neuberg an der Mürz | 232 | 200 | Ybbs upper | 0.74 | 0.67 | 0.75 | 1.16 | 0.86 |
| 213405 | Olsa | Guldendorf | 162 | 154 | Ybbs lower | - | -2.76 | 0.49 | 4.71 | 1.30 |
| 208009 | Perschling | Atzenbrugg (Bundesstraßenbrücke) | 268 | 255 | Ybbs lower | 0.56 | 0.54 | 0.63 | 1.07 | 0.74 |
| 214312 | Pielach | Loich | 144 | 144 | Ybbs upper | - | 0.72 | 0.75 | 0.88 | 1.01 |
| 207852 | Pielach | Hofstetten (Bad) | 290 | 332 | Ybbs lower | 0.70 | 0.77 | 0.80 | 1.06 | 1.09 |
| 208140 | Piesting | Oed (Brücke) | 226 | 265 | Ybbs lower | - | -1.89 | 0.66 | 3.20 | 2.84 |
| 208280 | Piesting | Wöllersdorf (Hydro) | 284 | 293 | Ybbs lower | -0.29 | -0.49 | 0.75 | 2.42 | 1.35 |
| 208306 | Piesting | Tattendorf | 315 | 293 | Ybbs lower | -0.81 | -0.96 | 0.74 | 2.87 | 1.54 |
| 210419 | Pinka | Pinkafeld | 134 | 145 | Ybbs lower | - | -2.37 | 0.57 | 4.29 | 1.61 |
| 210229 | Pinka | Oberwart (Landeshauptstraße L382) | 172 | 188 | Ybbs lower | -0.60 | -1.01 | 0.60 | 2.94 | 1.32 |
| 210260 | Pinka | Burg | 664 | 663 | Ybbs lower | - | 0.29 | 0.63 | 1.61 | 0.96 |
| 215038 | Pinka | Moschendorf | 791 | 807 | Ybbs lower | - | 0.46 | 0.57 | 1.32 | 0.92 |
| 214395 | Pitten | Petersbaumgarten | 271 | 251 | Ybbs lower | - | -1.28 | 0.53 | 3.22 | 1.21 |
| 208843 | Pitten | Bad Erlach | 413 | 386 | Ybbs lower | -1.12 | -1.31 | 0.64 | 3.25 | 1.37 |
| 204867 | Pram | Pramerdorf | 341 | 349 | Ybbs lower | 0.57 | 0.66 | 0.72 | 1.18 | 0.92 |
| 209155 | Pulkau | Haugsdorf | 277 | 275 | Ybbs lower | - | -0.64 | 0.17 | 0.00 | 0.00 |
| 211128 | Pölsfluß | Pöls | 422 | 397 | Ybbs lower | -0.00 | -0.69 | 0.36 | 2.56 | 1.04 |
| 211599 | Raab | Mitterdorf an der Raab | 184 | 191 | Ybbs lower | -0.60 | -0.92 | 0.72 | 2.82 | 1.54 |
| 210971 | Raab | Takern II | 499 | 489 | Ybbs lower | -0.11 | -0.11 | 0.70 | 2.06 | 1.16 |
| 210989 | Raab | Feldbach | 689 | 657 | Ybbs lower | 0.22 | 0.18 | 0.72 | 1.76 | 1.11 |
| 210468 | Raab | Neumarkt | 986 | 920 | Ybbs lower | - | 0.50 | 0.72 | 1.41 | 1.00 |
| 210500 | Rabnitz | Lutzmannsburg (Weingartenbrücke) | 555 | 566 | Ybbs lower | - | 0.52 | 0.58 | 0.97 | 0.76 |
| 204875 | Ranna | Oberkappel | 132 | 149 | Ybbs lower | 0.09 | 0.23 | 0.72 | 1.71 | 0.86 |
| 205740 | Reichramingbach | Reichraming | 169 | 161 | Ybbs upper | 0.77 | 0.76 | 0.79 | 0.89 | 1.03 |
| 200014 | Rhein | Bangs | 4654 | 4867 | Oetztal | - | 0.42 | 0.95 | 1.36 | 1.45 |
| 200196 | Rhein | Lustenau (Höchster Brücke) | 6301 | 6088 | Oetztal | 0.57 | 0.66 | 0.89 | 1.19 | 1.26 |
| 202283 | Ruetz | Krössbach | 128 | 109 | Oetztal | - | 0.72 | 0.83 | 1.22 | 0.96 |
| 208769 | Rußbach | Wolkersdorf (Rückhaltebecken) | 137 | 127 | Ybbs lower | - | -0.70 | 0.06 | 0.00 | 0.00 |
| 203463 | Saalach | Viehhofen | 151 | 148 | Oetztal | 0.50 | 0.52 | 0.69 | 1.33 | 1.18 |
| 211011 | Safen | Waltersdorf in Oststeiermark | 343 | 351 | Ybbs lower | -0.27 | 0.30 | 0.58 | 1.55 | 1.07 |
| 210864 | Salza | Gußwerk | 280 | 288 | Ybbs upper | 0.48 | 0.38 | 0.77 | 1.56 | 1.13 |
| 210898 | Salza | Wildalpen | 592 | 609 | Ybbs upper | 0.58 | 0.53 | 0.77 | 1.41 | 0.98 |
| 203075 | Salzach | Mittersill | 583 | 588 | Oetztal | 0.63 | 0.65 | 0.80 | 1.07 | 1.27 |
| 204388 | Salzach | Bruck-Neuwiesen | 1101 | 974 | Oetztal | - | - | - | - | - |
| 204032 | Salzach | Werfen | 2953 | 3093 | Ybbs lower | - | 0.48 | 0.78 | 1.44 | 1.15 |
| 203323 | Salzach | Golling | 3556 | 3781 | Traun | 0.29 | 0.42 | 0.80 | 1.52 | 1.17 |
| 203539 | Salzach | Oberndorf | 6120 | 6076 | Ybbs lower | 0.42 | 0.55 | 0.84 | 1.41 | 1.12 |
| 203968 | Salzach m. KW-Schwarzach | Wallnerau (Summenpegel) | 2143 | 2319 | Ybbs lower | - | 0.44 | 0.77 | 1.47 | 1.19 |
| 204297 | Salzach mit Almkanal | Salzburg (Summenpegel) | 4426 | 4680 | Ybbs lower | 0.29 | 0.45 | 0.84 | 1.49 | 1.19 |
| 208686 | Schwarza | Schwarzau im Gebirge (Bundesstraße) | 128 | 121 | Ybbs upper | 0.46 | 0.22 | 0.74 | 1.65 | 1.35 |
| 208710 | Schwarza | Gloggnitz (Adlerbrücke) | 472 | 470 | Ybbs lower | 0.26 | -0.31 | 0.73 | 2.22 | 1.41 |
| 208785 | Schwarza | Loipersbach | 717 | 741 | Ybbs lower | -3.04 | -3.17 | 0.76 | 2.79 | 4.76 |
| 212100 | Schwarzach | Hopfgarten im Def. Zwenewald | 269 | 232 | Oetztal | 0.36 | 0.40 | 0.88 | 1.57 | 1.15 |
| 208090 | Schwechat | Cholerakapelle | 181 | 201 | Ybbs lower | 0.66 | 0.65 | 0.66 | 1.04 | 0.94 |
| 206839 | Schwemmbach | Kolming | 152 | 175 | Ybbs lower | - | -6.15 | 0.58 | 7.75 | 3.32 |
| 206078 | Schwemmbach | Furth (Bundesstraße) | 185 | 175 | Ybbs lower | -10.50 | -8.43 | 0.54 | 9.97 | 3.89 |
| 206185 | Seeache | See am Mondsee (Au) | 247 | 255 | Ybbs lower | -0.40 | -0.37 | 0.49 | 2.27 | 1.09 |
| 209759 | Seebsbach | Aigen | 114 | 114 | Ybbs lower | - | 0.21 | 0.55 | 0.83 | 0.37 |
| 201624 | Sill | Innsbruck-Reichenau | 854 | 841 | Oetztal | 0.60 | 0.63 | 0.83 | 1.30 | 1.14 |
| 205864 | Steyr | Klaus an der Pyhrnbahn | 546 | 626 | Ybbs upper | 0.64 | 0.55 | 0.80 | 1.40 | 1.06 |
| 210062 | Stoober Bach | Oberpullendorf  (Fußgeherbrücke) | 149 | 128 | Ybbs lower | 0.23 | 0.38 | 0.49 | 1.32 | 0.86 |
| 210286 | Strem | Güssing (Kulturzentrum) | 316 | 316 | Ybbs lower | 0.37 | 0.05 | 0.32 | 0.60 | 0.47 |
| 210294 | Strem | Heiligenbrunn | 400 | 425 | Ybbs lower | 0.41 | 0.08 | 0.34 | 0.62 | 0.48 |
| 208520 | Taffa | Rosenburg | 222 | 230 | Ybbs lower | - | -0.48 | 0.21 | 0.16 | 0.08 |
| 203786 | Taurach | Tamsweg (Taurach) | 378 | 338 | Ybbs lower | 0.74 | 0.58 | 0.62 | 0.94 | 0.84 |
| 205831 | Teichl | St. Pankraz | 231 | 247 | Traun | 0.38 | 0.19 | 0.72 | 1.75 | 1.13 |
| 208629 | Thaya | Raabs an der Thaya | 1406 | 1535 | Ybbs lower | 0.03 | 0.03 | 0.62 | 0.52 | 0.25 |
| 211250 | Thörlbach | Hansenhütte | 324 | 324 | Ybbs lower | -1.75 | -2.34 | 0.55 | 4.21 | 1.82 |
| 207894 | Traisen | Lilienfeld-Marktl | 345 | 329 | Ybbs upper | 0.11 | 0.49 | 0.77 | 1.45 | 0.97 |
| 207910 | Traisen | Windpassing | 733 | 758 | Ybbs lower | 0.46 | 0.50 | 0.80 | 1.45 | 1.08 |
| 208777 | Traisen | Herzogenburg (Straßenbrücke) | 824 | 824 | Ybbs lower | - | -2.01 | 0.79 | 1.60 | 3.94 |
| 205021 | Trattnach | Bad Schallerbach | 184 | 163 | Ybbs lower | 0.15 | 0.51 | 0.67 | 1.33 | 0.85 |
| 205104 | Traun | Obertraun | 317 | 286 | Traun | 0.60 | 0.52 | 0.71 | 0.87 | 0.64 |
| 205146 | Traun | Steeg (Seeausfluss) | 615 | 611 | Traun | 0.73 | 0.65 | 0.76 | 1.24 | 0.92 |
| 205153 | Traun | Bad Ischl (Maxquelle) | 720 | 836 | Traun | 0.34 | 0.38 | 0.77 | 1.56 | 1.12 |
| 205203 | Traun | Ebensee | 1223 | 1300 | Traun | 0.48 | 0.47 | 0.82 | 1.49 | 1.11 |
| 206409 | Traun mit Welser Mühlbach | Wels-Lichtenegg (Summenpegel) | 3387 | 3603 | Ybbs lower | 0.25 | 0.23 | 0.82 | 1.74 | 1.13 |
| 208116 | Triesting | Fahrafeld | 186 | 187 | Ybbs lower | 0.60 | 0.64 | 0.68 | 1.15 | 0.94 |
| 208124 | Triesting | Hirtenberg | 287 | 312 | Ybbs lower | 0.60 | 0.64 | 0.68 | 1.01 | 0.84 |
| 201236 | Trisanna | See | 385 | 387 | Oetztal | -0.12 | 0.26 | 0.83 | 1.70 | 1.20 |
| 201723 | Tuxbach | Persal | 129 | 122 | Oetztal | -0.24 | -0.45 | 0.75 | 2.32 | 1.53 |
| 208868 | Unrechttraisen | Hohenberg (Süd) | 104 | 112 | Ybbs upper | - | -2.03 | 0.53 | 3.99 | 1.11 |
| 203471 | Urslau | Saalfelden | 120 | 110 | Traun | 0.34 | 0.43 | 0.66 | 1.45 | 1.06 |
| 212852 | Vellach | Miklauzhof | 194 | 174 | Traun | -0.47 | -0.58 | 0.67 | 2.42 | 1.61 |
| 211193 | Vordernberger Bach | St. Peter-Freienstein | 167 | 161 | Ybbs lower | -1.42 | -1.37 | 0.31 | 3.25 | 1.33 |
| 206680 | Wald-(Schwarze) Aist | Weitersfelden | 104 | 94 | Ybbs lower | - | 0.03 | 0.57 | 1.87 | 1.01 |
| 213454 | Weißenbach | Gassen | 153 | 163 | Traun | - | -1.85 | 0.68 | 3.67 | 1.93 |
| 208082 | Wien | Kennedybrücke | 199 | 176 | Ybbs lower | 0.42 | 0.47 | 0.66 | 1.34 | 0.77 |
| 210096 | Wulka | Schützen am Gebirge | 384 | 377 | Ybbs lower | -0.01 | -0.16 | 0.36 | 0.49 | 0.18 |
| 214254 | Ybbs | Göstling (Weidenauer Brücke) | 315 | 336 | Ybbs upper | - | 0.80 | 0.86 | 0.91 | 1.09 |
| 207654 | Ybbs | Opponitz (Mirenau) | 507 | 471 | Ybbs upper | 0.80 | 0.86 | 0.86 | 1.00 | 1.00 |
| 207688 | Ybbs | Greimpersdorf | 1117 | 1104 | Ybbs lower | 0.83 | 0.88 | 0.88 | 1.00 | 1.01 |
| 209189 | Zaya | Niederabsdorf | 516 | 534 | Ybbs lower | -0.65 | -0.63 | 0.18 | 0.01 | 0.00 |
| 201715 | Zemmbach | Sausteinaste | 225 | 230 | Oetztal | -1.78 | -9.45 | 0.52 | 7.89 | 8.85 |
| 201749 | Ziller | Mayrhofen | 611 | 690 | Oetztal | 0.10 | 0.16 | 0.58 | 1.68 | 1.28 |
| 201756 | Ziller | Zell am Ziller-Zellbergeben | 696 | 690 | Oetztal | 0.27 | 0.29 | 0.62 | 1.57 | 1.17 |
| 201780 | Ziller | Hart im Zillertal | 1095 | 1003 | Oetztal | 0.36 | 0.35 | 0.72 | 1.58 | 1.09 |
| 207936 | Zwettl | Zwettl (Sportplatz) | 269 | 226 | Ybbs lower | 0.49 | 0.46 | 0.69 | 1.41 | 0.83 |
| 210302 | Zöbernbach | Kirchschlag in der Buckl.Welt | 114 | 120 | Ybbs lower | -1.13 | -1.00 | 0.54 | 2.90 | 1.46 |
| 201392 | Ötztaler Ache | Huben | 517 | 538 | Oetztal | 0.86 | 0.89 | 0.92 | 1.05 | 0.95 |
| 201434 | Ötztaler Ache | Tumpen | 786 | 777 | Oetztal | 0.88 | 0.91 | 0.91 | 1.03 | 0.98 |
| 230342 | Ötztaler Ache | Brunau | 890 | 882 | Oetztal | - | 0.89 | 0.91 | 0.96 | 0.95 |

## 2026-11-24: Ybbs at Greimpersdorf assembled from two catchment models (country model, stage 2)

Test of the assembly mechanism of the country model (`docs/modules/country.md`): the Ybbs at Greimpersdorf
(HZB 207688) as one network joined from the catchment models `ybbs-opponitz` (23 units, 506.8 km2) and
`ybbs-greimpersdorf-below-opponitz` (19 units, 554.2 km2) at the Opponitz gauge, against the monolithic
`ybbs-greimpersdorf` model (38 units, 1061.0 km2; the same 1061.0 km2 in total). The connection replaces the
lower model's boundary inflow: the Opponitz outlet reach drains into the reach that received the boundary
water. Every unit keeps its member's land parameters, flow velocity, karst parameters and aquifer cell; no
aquifer links across the join (the members lie on different terrain grids). All runs through the same code
path (`upstream-cli assemble`, specs in `regions/austria/assembly/`), forcing packages of the catchments,
1950-2023, no water bodies, no recalibration. Outputs: `data/processed/austria/assembly/<variant>/simulated.csv`.

| Model at Greimpersdorf | Cal. KGE 1979-2000 | Val. KGE 2001-2023 | Val. NSE | Val. KGE(log) | Val. MAM7 sim/obs m3/s | Val. mean m3/s |
|---|---|---|---|---|---|---|
| Monolithic Greimpersdorf model | 0.854 | 0.886 | 0.772 | 0.881 | 9.06 / 9.65 | 30.82 |
| Assembled, both members with the Greimpersdorf parameters | 0.854 | 0.886 | 0.769 | 0.880 | 9.08 / 9.65 | 30.83 |
| Assembled, Opponitz member with its own calibrated parameters | 0.842 | 0.883 | 0.785 | 0.890 | 9.00 / 9.65 | 30.46 |
| Lower member alone with the observed Opponitz inflow | 0.886 | 0.893 | 0.909 | 0.966 | 9.11 / 9.65 | 29.54 |

Agreement of the daily series, 1979-2023:

| Assembled variant | against | r | NSE | means m3/s | largest daily difference m3/s |
|---|---|---|---|---|---|
| same parameters | monolithic | 0.9995 | 0.9990 | 31.27 / 31.26 | 14.5 |
| own Opponitz parameters | monolithic | 0.9960 | 0.9903 | 30.90 / 31.26 | 37.7 |
| own Opponitz parameters | same parameters | 0.9962 | 0.9902 | 30.90 / 31.27 | 30.3 |

Findings:

1. **The join itself changes almost nothing.** With one parameter set the assembled model reproduces the
   monolithic one to NSE 0.999 and the mean to 0.03 %; the scores agree to the third decimal (validation KGE
   0.886 both). The remaining daily differences (at most 14.5 m3/s, at flood peaks of several hundred) come from
   the different unit shapes of the two grids (42 against 38 units, forcing and karst shares averaged over other
   areas) and the missing aquifer links across the join.
2. **The donor parameters matter more than the partition.** Giving the upper member its own Opponitz
   calibration moves the series as much as the earlier lock-step run with the stored Opponitz output did
   (`boundary inflow` entry below: r 0.996, NSE 0.990): the mean falls by 1.2 % (the Opponitz set evaporates more),
   low flows and the log score improve slightly, the KGE falls by 0.003 to 0.012. Neither set is better at
   Greimpersdorf; the regionalisation of stage 3 has to live with differences of this size between donors.
3. The mechanism equals two basins run in lock step with a live boundary coupling exactly (test
   `assembled_equals_lock_step`, 500 days, members with different land, velocity, aquifer and karst parameters,
   agreement to 1e-9); the assembled balance closes with an aquifer link across members
   (`assembled_balance_closes`), and one member assembled alone is bit-identical to its own basin.

## 2026-11-24: historic GDP, grant rates and flood damage on the country package

Task: GDP follows a real Austrian series instead of 2 % a year; the grant rate is set to what the fund can
pay; the flood costs are checked on the whole-country package. Series and double-counting rule:
`docs/modules/society.md`, Historic GDP series (`regions/austria/gdp.csv`, `pipeline/gdp_series.py`).

### GDP series

| Year | Real GDP, million EUR at 2020 prices | Before (flat 2 % trend from 45,000) |
|---|---|---|
| 1950 | 46,613 (Maddison growth chained to AMECO) | 45,000 |
| 1960 | 83,326 (AMECO) | 54,855 |
| 1973 | 154,588 | 70,960 |
| 2000 | 303,485 | 121,121 |
| 2009 | 347,201 (-3.8 %) | 144,751 |
| 2020 | 380,318 (-6.3 %) | 174,000 |
| 2024 | 414,261 | 194,816 |
| 2100 | 1,040,359 (trend projection 1.24 % a year) | 877,482 |

Events: the output and potential effects of world events are off while the series observes the year (test
`events_do_not_cut_output_again_where_the_series_observes_it`); research, cost, approval and law effects stay.

### Passive player, Ybbs at Opponitz (seed 1, no decisions, grants 5 % from 1950, 11 % from 1959)

`UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_BUDGET_YEARS=74 cargo test --release -p upstream-godot real_campaign_budget
-- --include-ignored --nocapture`. Million EUR a year at 2020 prices; levy = 0.04 % of GDP, tariffs at the 1950 price.

| Year | Revenue (levy + tariffs) | Network | Grants | Administration | Flood repair | Interest | Balance | Debt at year end (negative: reserve) |
|---|---|---|---|---|---|---|---|---|
| 1951 | 78.9 (19.5 + 59.4) | 64.4 | 0.6 | 6.9 | 0.0 | 0.0 | +7.0 | -13.6 |
| 1957 | 107.1 (28.2 + 78.9) | 77.1 | 8.7 | 6.9 | 0.0 | 0.0 | +14.3 | -88.8 |
| 1970 | 173.1 (51.9 + 121.2) | 115.0 | 48.9 | 6.9 | 0.0 | 0.0 | +2.2 | -197.0 |
| 1980 | 218.7 (73.8 + 144.9) | 149.7 | 85.1 | 6.9 | 0.0 | 0.0 | -23.0 | -93.1 |
| 1990 | 250.2 (89.0 + 161.2) | 153.3 | 106.2 | 6.9 | 0.0 | 2.2 | -18.4 | +84.1 |
| 2000 | 279.9 (116.2 + 163.7) | 156.6 | 100.3 | 6.9 | 0.0 | 4.5 | +11.6 | +141.7 |
| 2007 | 299.4 (135.7 + 163.7) | 157.5 | 91.8 | 6.9 | 282.4 | 0.0 | -239.3 | +243.8 |
| 2010 | 300.3 (136.4 + 163.9) | 158.0 | 87.8 | 6.9 | 0.0 | 8.9 | +38.7 | +270.4 |
| 2020 | 315.6 (150.7 + 164.9) | 161.2 | 81.1 | 6.9 | 0.0 | 0.0 | +66.4 | -327.1 |

Grant rates tried (debt, negative = reserve, in MEUR, end of 1957 / 1970 / 2000 / 2020; flood parameters of the
earlier commit of the series): 2 % and 5 % (the earlier values): reserve 425 (1970), 1,629 (2000), 2,974 (2020) with the new GDP, so
the fund swims in money (3.3 bn by 2024); 10 % and 20 % (real federal share): -57 / +175 / +4,423 /
+9,628, bankrupt by 1980; 4 % and 10 %: -95 / -253 / -222 / -913, still a growing reserve;
5 % and 12 %: -89 / -177 / +510 / +540; chosen 5 % and 11 %: -89 / -197 / +142 / -327 (1957 / 1970 / 2000 / 2020).
With the real 20 % the grants alone would reach 190 MEUR a year in 1990 against a revenue of 250.

### Floods on the country package (`data/export/austria`, 909 units, k = 1)

Passive player 1950 to 2023 with `UPSTREAM_DEV_KEEP_OFFICE=1`, simulated total damage of all payers (million
EUR at 2020 prices; the fund pays 15 %). Two defects of the single-catchment tuning showed up: dry valleys with
annual maxima near 1e-3 m3/s made every rain event a flood of record (two units charged 70 MEUR in every season,
250 to 280 MEUR a year in years without a flood), and the damage per person was too high for a country with
unprotected 1950 conditions. Fixes: `[flood] min_flood_m3s = 1.0` in `regions/common/actions.toml` (units whose mean
annual maximum is below 1 m3/s have no flood statistics) and `value_eur_per_person` 80,000 to 60,000. Protection
HQ30, exposure table, fund share (15 %) and `record_years` (80, the whole record; the Gumbel fit does not need
more) stay.

| Event | Simulated (before the fixes) | Simulated (now) | Record |
|---|---|---|---|
| Mean annual damage 1950 to 2023 | 618 | 248 | 240 to 285 expected (Prettenthaler, in the Rechnungshof 2025/35 coverage, [orf.at](https://orf.at/stories/3407966/)) |
| August 2002 | 5,003 | 3,564 | about 3.0 to 3.2 bn (FloodRisk project, BMLFUW; BMLUK flood chronicle) |
| August 2005 | 608 | 267 | "several hundred million" (government bill, parlament.gv.at XXII/I/1065); no total found |
| June 2013 | 2,655 | 1,798 | 866 (Austrian EU Solidarity Fund application; Land Oberoesterreich) |
| 1965, 1966, 1975, 1997, 1999, 1981 | 5,560, 1,609, 3,136, 3,017, 1,110, 1,319 | 3,311, 945, 2,162, 2,078, 633, 800 | not compared (the weather of the record is the model's own, with its own peaks) |

Reading: the mean and the 2002 flood agree with the records within about 15 %. 2013 is 2 times too high because the
passive player has only HQ30 protection (about 2.2 bn EUR of protection works were built after 2002; the 2013
flood stayed below HQ100 at many places), and the older floods have no comparable figure in the record. Fund
repair in the country package: 37 MEUR a year on average. The single-catchment package: 2007 flood 1.9 bn EUR
region damage (282 MEUR for the fund, a 282-year peak), 2009 1.0 bn (145 MEUR), 2002 52 MEUR.

### Open: the country package passive budget is not balanced

Revenue 180 MEUR (2020) against network 107, grants 15, drought emergency supply 126 and interest 433: debt
14.7 bn EUR by 2020. Two causes outside this task: the billed volume is about a third of the Ybbs package scaled
to the country (tariff revenue 57 MEUR against 165), and the drought line charges 15 to 37 MEUR a year in the
1990s and up to 126 in 2020 for shortages ("intake capacity of the river used up" in unit 0, Vienna, and others,
reliability 0.4 to 0.6) of a passive player whose capacities do not grow with demand. Grant rates cannot fix it
(at 0 % the balance would still be -60 MEUR a year). The country demand and capacities belong to the country-domain work.

## 2026-11-24: budget of a passive player with the mandatory costs (Ybbs at Opponitz)

Task: the national water fund paid only a flat 60 MEUR a year besides what the player built, so a
passive player piled up reserves (208 MEUR at the end of 1957, 1,063 MEUR by 1970 and 8,115 MEUR by 2020 on
main 1941ebe). The fund now pays the mandatory recurring costs of `docs/modules/society.md`
(Mandatory costs). Run: `UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_BUDGET_YEARS=71 cargo test --release -p
upstream-godot real_campaign_budget -- --include-ignored --nocapture` (package
`data/export/ybbs-opponitz` re-exported in this branch; seed 1, no decisions, election losses
ignored). Million EUR at 2020 prices, sums of the seasons of the year (1950 has three seasons).
Research staff is 0 throughout (no node bought) and not shown.

| Year | Revenue (levy + tariffs) | Network | Grants | Administration | Outbreak | Flood repair | Drought | Interest | Balance | Debt at year end (negative: reserve) |
|---|---|---|---|---|---|---|---|---|---|---|
| 1951 | 77.9 (18.5 + 59.4) | 64.4 | 0.2 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +6.2 | -12.7 |
| 1955 | 92.5 (20.0 + 72.4) | 71.3 | 2.4 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +11.8 | -58.7 |
| 1957 | 99.6 (20.7 + 78.9) | 77.1 | 3.5 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +12.0 | -82.8 |
| 1960 | 111.1 (22.1 + 89.0) | 86.0 | 6.0 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +12.1 | -119.6 |
| 1965 | 129.5 (24.4 + 105.1) | 100.5 | 13.6 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +8.4 | -168.8 |
| 1970 | 148.1 (26.9 + 121.2) | 115.0 | 21.6 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +4.6 | -199.4 |
| 1975 | 164.0 (29.3 + 134.7) | 140.7 | 30.9 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | -14.5 | -170.7 |
| 1980 | 177.1 (32.1 + 144.9) | 149.7 | 38.4 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | -17.9 | -130.4 |
| 1985 | 188.5 (35.3 + 153.2) | 144.7 | 45.1 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | -8.1 | -96.6 |
| 1990 | 199.9 (38.7 + 161.2) | 153.3 | 48.3 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | -8.6 | -54.2 |
| 1995 | 206.0 (43.0 + 163.0) | 155.7 | 47.9 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | -4.5 | -21.3 |
| 2000 | 211.8 (48.1 + 163.7) | 156.6 | 45.6 | 6.9 | 0.0 | 0.0 | 0.0 | 0.0 | +2.6 | -19.9 |
| 2005 | 216.6 (53.0 + 163.6) | 157.2 | 42.9 | 6.9 | 0.1 | 0.0 | 0.0 | 0.0 | +9.5 | -42.9 |
| 2007 | 218.9 (55.2 + 163.7) | 157.5 | 41.7 | 6.9 | 0.0 | 376.5 | 0.0 | 0.0 | -363.8 | 310.5 |
| 2009 | 219.4 (55.5 + 163.9) | 157.9 | 40.5 | 6.9 | 0.0 | 193.5 | 0.0 | 10.6 | -190.0 | 495.5 |
| 2010 | 221.6 (57.7 + 163.9) | 158.0 | 39.9 | 6.9 | 0.0 | 0.0 | 0.0 | 14.9 | +1.9 | 493.6 |
| 2015 | 228.8 (64.6 + 164.2) | 159.4 | 36.7 | 6.9 | 0.0 | 0.0 | 0.0 | 13.8 | +12.0 | 451.6 |
| 2020 | 234.4 (69.5 + 164.9) | 161.2 | 36.9 | 6.9 | 0.0 | 0.0 | 0.0 | 11.4 | +18.0 | 369.3 |

Findings:

- 1950 to 1970: small surpluses of 6 to 12 MEUR a year, reserve 199 MEUR at the end of 1970 (before:
  1,063). The grants line starts in 1950 (2 % of the eligible investment), rises after the fund of
  1959 (5 %) and reaches 48 MEUR in 1990; commitments still to pay peak at 655 MEUR in 1989.
- 1974 to 1995: small deficits (oil-price factor on the network, grants at their peak); the reserve
  falls to about 20 MEUR by 2000.
- Floods: the hydrology-only record (1950 to 2023, Gumbel per unit) gives seasons above the HQ30
  protection in 1997 and 2006 (below 1 MEUR for the fund), 2002 (10 MEUR), autumn 2007 (a 282-year peak: 2.5 bn EUR of damage across the
  region, 377 MEUR for the fund) and 2009 (149 years, 194 MEUR). The fund ends 2007 in debt (311
  MEUR) and 2009 at 496 MEUR, then repays 10 to 18 MEUR a year: 369 MEUR at the end of 2020, 1.6
  years of revenue. Mean flood repair 1951 to 2020: 8.3 MEUR a year.
- Drought emergency supply stays 0: the passive player's household shortages after 1970 (up to 18 %
  in 2007) come from full intakes (missing capacity), which the line does not charge.
- Outbreak response stays below 0.5 MEUR a year: the Ybbs supply (springs and groundwater) rarely
  fails the microbial check.
- Flood statistics from the gauge record would not work for the game: the model's daily peaks at
  Opponitz are 0.36 to 1.0 (mostly 0.5 to 0.8) of the observed annual maxima 1951 to 1990, so no
  season reached the observed HQ30 (largest peak 0.35 of it); the game's own record is used.

## 2026-11-24: Oetztaler Ache at Tumpen, glacier albedo from Landsat and Sentinel-2

Task: derive the glacier surface albedo from satellite imagery and test whether observed albedo improves the glacier
model (HEF calibration balance -695 against -380 mm w.e., retreat too fast before 1998 and too slow after 2006).
Method and equations: `docs/modules/snow-glacier.md`, "Glacier albedo from satellite imagery"; licences:
`docs/verification.md`, section 11. Outputs: `data/processed/oetztaler-ache-tumpen/albedo/` (tables) and
`albedo/runs/<variant>/` (parameters and logs of the calibrations).

### Data

Planetary Computer, anonymous: 1296 Landsat acquisitions (May to October 1984 to 2025, scene cloud cover below 80 %)
and 329 Sentinel-2 datatakes (June to September 2015 to 2025, below 60 %) searched; 202 Landsat and 241 Sentinel-2
scenes have at least a quarter of the glacier mask clear and were kept (2.5 GB of clipped windows, 415,069 cells of 25 m).
Many Landsat acquisitions of paths 192 and 194 cover only the edge of the window. In-situ albedo: only off-glacier
stations are open (Vernagtbach 2640 m, 2002 to 2012; Hintereis 3026 m on rock, 2010 to 2012; PANGAEA, CC BY 3.0); the
on-glacier stations of the University of Innsbruck and the Bavarian Academy are available on request only. MODIS was
skipped (500 m, no licence stated on the Planetary Computer).

### Albedo validation

| Check | Result |
| --- | --- |
| Satellite (3 x 3 cells) against station, Vernagtbach | bias +0.011, RMSE 0.044, r 0.52, n 32 days (all snow-free, station albedo 0.12 to 0.16) |
| Satellite against station, Hintereis | bias +0.003, RMSE 0.024, n 4 days (snow-free) |
| Sentinel-2 (Li et al. 2018) minus Landsat (Liang 2001), same glacier and year, 2015 to 2025 | bias +0.026, RMSE 0.053, n 271 glacier-years |
| End-of-summer snowline minus WGMS ELA, Vernagtferner | +45 m, RMSE 136 m, r 0.41, n 14 years |
| same, Hintereisferner | +53 m, RMSE 253 m, r -0.01, n 16 |
| same, Kesselwandferner | +70 m, RMSE 118 m, r 0.64, n 4 |
| Modelled snow albedo on the glacier (final model, Oerlemans and Knap 1998, t* 21.9 days) minus satellite snow albedo, scene dates, 29 glaciers | bias +0.044, RMSE 0.087, r 0.40, n 2375; May -0.054, July +0.064, August +0.070 |
| same with t* 10 days | bias +0.005, RMSE 0.077, r 0.41 |
| same with t* 40 days | bias +0.066, RMSE 0.100 |
| same with Brock et al. 2000 (accumulated daily mean temperature) | bias -0.033, RMSE 0.087, r 0.47 |

No snow-covered station day survived the cloud and illumination masks, so the snow and ice albedo itself has no
ground truth here; the station check covers dark surfaces only. The snowline matches the level of the ELA (with the
snow/ice threshold 0.4; with 0.5 it lies 130 to 240 m too high, and the bare-ice albedo becomes 0.250 instead of 0.228) but follows its year-to-year variations only on
Vernagtferner and Kesselwandferner: in most years one to three late-summer scenes are clear, so the highest snowline
seen is often not the end-of-summer line, and in the very negative years (2003, 2015 to 2018, 2022, 2023) the snow is
gone from Hintereisferner altogether (WGMS reports the glacier top as ELA).

Satellite snow albedo through the melt season (all glaciers, Sentinel-2): 0.67 in mid-May, 0.65 in June, 0.57 to 0.56
from mid-July to mid-August, 0.62 to 0.64 in September (fresh snow). Landsat OLI gives 0.81 in May and about 0.49 to 0.55 in
August.

### Bare-ice albedo and its trend

Late-summer (1 August to 30 September) bare-ice albedo, all glaciers: mean 0.228 over 28 years 1985 to 2025, trend
-0.002 per decade; decade means 0.235 (1980s, 4 years), 0.220 (1990s), 0.240 (2000s), 0.232 (2010s), 0.218 (2020s).
Hintereisferner 0.230 (29 years, -0.001 per decade), Vernagtferner 0.220 (26 years, -0.004 per decade); of the 29
glaciers above 1 km2 the trends lie between -0.020 and +0.008 per decade. The year-to-year spread (single scenes before
2015: 0.17 to 0.36 on Hintereisferner) is much larger than any trend. Result: no detectable darkening of the bare ice in
the catchment since 1985, in line with Naegeli et al. (2019, no significant glacier-wide trend in the Swiss Alps,
darkening only on about 12 % of the bare-ice area at the lowest margins). The observed bare ice (0.22 to 0.23) is darker
than the 0.34 of Oerlemans and Knap (1998) that the model used.

### Model test

Configuration of the final model (`regions/austria/catchments/oetztaler-ache-tumpen.toml`, objective
`kge-logkge-mam7-balance-var`, 1500 DDS runs, seed 2 unless stated), run with `build_region.py ... --steps calibrate
--variant-root albedo/runs --variant <name> --set ...`. All rows are evaluations of the stored parameter files with the
final albedo table.

| Variant | Cal. KGE | Val. KGE | Val. NSE(log) | Jul-Sep val. KGE | MAM7 val. (obs 3.78) | VF cal. / val. | HEF cal. / val. | Area 1998 / 2006 / 2015, km2 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Final model, seed 2 (temperature index, firn) | 0.922 | 0.927 | 0.932 | 0.822 | 4.24 | -145 / -843 | -695 / -940 | 97 / 86 / 74 |
| Final model, seed 1 (in-run values, earlier round) | 0.892 | 0.898 | 0.895 | 0.729 | 4.68 | -149 / -784 | -666 / -914 | n/a |
| A: ice degree-day factor x (1 - alpha_obs) / 0.66, first value before 1985 | 0.927 | 0.927 | 0.929 | 0.806 | 4.61 | -153 / -829 | -620 / -857 | 97 / 87 / 74 |
| A, seed 1 | 0.947 | 0.929 | 0.947 | 0.881 | 3.77 | -156 / -735 | -598 / -841 | 100 / 90 / 79 |
| A with the fitted trend before 1985 | 0.953 | 0.944 | 0.872 | 0.866 | 2.05 | -160 / -832 | -602 / -903 | 97 / 87 / 72 |
| B: radiation model (Pellicciotti 2005) with observed ice albedo | 0.938 | 0.921 | 0.926 | 0.789 | 3.29 | -148 / -860 | -623 / -882 | 96 / 86 / 73 |
| B, seed 1 | 0.938 | 0.937 | 0.944 | 0.872 | 3.46 | -163 / -829 | -607 / -881 | 97 / 85 / 73 |
| Control: radiation model, constant ice albedo 0.34 | 0.929 | 0.880 | 0.920 | 0.723 | 3.34 | -149 / -830 | -627 / -851 | 97 / 87 / 75 |
| C: albedo-dependent snow degree-day factor (reference 0.53), t* 21.9 days | 0.940 | 0.936 | 0.870 | 0.825 | 2.26 | -151 / -903 | -680 / -961 | 95 / 84 / 71 |
| C with t* 10 days (best fit to the satellite snow albedo) | 0.933 | 0.905 | 0.893 | 0.800 | 3.70 | -154 / -953 | -702 / -971 | 94 / 82 / 69 |
| Observed | | | | | 3.78 | -149 / -875 | -380 / -1137 | 114 / 102 / 82 |

Balances in mm w.e. per year (WGMS), calibration 1963-1992, validation 1993-2023. Calibrated glacier parameters: A ice
factor 6.9 (seed 1: 4.4), trend 5.0; B temperature factor 2.8 and shortwave factor 2.4 (seed 1: 5.2 and 0.8); control
3.6 and 2.7; C ice factor 8.1, t* 10: 9.1. `glacier_precip_gradient` went to its lower bound 0 in every seed-2 fit and
in B seed 1 (0.0003 in the final model and A seed 1). `snow_correction` left its upper bound in the trend variant (1.28),
C (1.28, 1.31) and the radiation control (1.01), but stays at 1.49 in A.

Reading. (i) Every recalibration brings the Hintereisferner calibration balance from -695 to -600 to -630, the
radiation control without observed albedo included (-627): the gain comes from the recalibration (precipitation
gradient 0), not from the observed albedo, and it costs validation balance on Hintereisferner (-840 to -900 against
-940 before; observed -1137). (ii) The retreat timing does not change: from the 1969 outline (134 km2) to 1998 all variants lose 34 to
40 km2 (observed 20), between 2006 and 2015 11 to 15 km2 (observed 20). With no trend in the observed bare-ice albedo
the albedo cannot shift melt from the early to the late period; the year-to-year albedo variations add noise. (iii) The
observed albedo replaces a constant (0.34) by a darker one (0.23); the calibrated factors absorb the level (the
ablation of A seed 1 with the albedo switched off gives VF -69 / -634 and HEF -497 / -776). (iv) Discharge: the
variants scatter around the final model as much as the two seeds do (validation KGE 0.905 to 0.944, MAM7 2.05 to 4.61);
the trend variant has the best KGE but the worst low flows. (v) The albedo-dependent snow melt (C) moves the snow
correction off its bound but loses the low flows (MAM7 2.26 with t* 21.9 days) or the validation KGE (0.905 with 10 days),
and leaves the HEF balances where they were (-680 to -702 / -961 to -971).

Decision: no variant becomes the catchment default. None improves the HEF calibration balance beyond what the
recalibration without albedo gives, none changes the retreat timing, and each loses either validation balance
(HEF), low flows (A trend, C) or validation KGE (B seed 2, C t* 10). The observed albedo stays an option
(`glacier_albedo` and `glacier_snow_albedo` in `[calibration]`, off by default); the game shows the observed bare-ice
albedo in the glacier view (level 3) without using it in the simulation.

Open issues. (1) No on-glacier albedo ground truth (the Innsbruck stations need a data request). (2) One to three clear
late-summer Landsat scenes per year before 2015 make the yearly ice albedo and the end-of-summer snowline noisy. (3)
Topographic correction without anisotropy and terrain reflection, diffuse fraction assumed; Italian ridges cast no
shadow (Austrian terrain model only). (4) TM/ETM+ saturation over fresh snow is not detected (no QA_RADSAT). (5) The
Li et al. (2018) Sentinel-2 coefficients were checked in secondary sources only; Sentinel-2 reads 0.026 brighter than
Landsat. (6) The Oetztal package cannot be exported at the moment: `export_package` rejects `glacier_firn` in the
parameter file (a check of main, not of this work), so the glacier view level 3 is tested with a fixture only.

## 2026-11-23: SPARTACUS download margin (Ybbs at Greimpersdorf)

The SPARTACUS window was the catchment bbox, so the western and southern edge of the terrain grid had no cell (finding 4 of
the forcing audit below). `pipeline/spartacus_download.py --margin-deg` and `build_region.py` (`[climate]
spartacus_margin_deg`, default 0.05 degrees for every region, raw folder `data/raw/spartacus/<name>-margin<m>`) widen it.
Rebuilt into new folders only (`data/processed/ybbs-greimpersdorf/margin0.05/`: `spartacus-raw/`, `units-40-forcing/`,
`units-200-forcing/`); the forcing and parameter files of the catchment are unchanged.

- Window 47.60-48.25 N, 14.55-15.35 E (before 47.65-48.20 N, 14.60-15.30 E): 73 x 62 cells instead of 63 x 54, 100 % of the
  terrain cells mapped.
- **units-40 builds**: all 950 units at 100 % gridded and reanalysis coverage (before: unit 201 at 0 %, seven more between 11 and
  46 %, the guard stopped the build).
- **units-200**, forcing difference (1961-2023, the gridded period; before 1961 the scaled reanalysis follows the same change):
  only units 3, 5 and 8 change. Unit 5 (80 % covered before): precipitation 957.9 -> 965.6 mm/yr (+0.81 %, daily r 0.9999,
  largest daily change 1.6 mm), t_min -0.03 K, t_max -0.04 K. Unit 3: +0.21 %; unit 8: -0.05 %. Catchment mean precipitation
  1366.1 -> 1366.4 mm/yr (+0.02 %).
- Simulation with the default parameters (`units-200/params-basin-karst.txt`) on the new forcing: calibration 1979-2000 KGE 0.854
  (unchanged), validation 2001-2023 KGE 0.886 (0.887 on the old forcing), NSE 0.772 (unchanged), MAM7 validation 9.06 against 9.05
  m3/s (observed 9.65).
- Recalibration with the configured objective (`kge-logkge-mam7`), 3000 evaluations and the default seed, on the new forcing
  (`margin0.05/calibration/`) and, as a control, on the old forcing (`margin0.05/control-old-forcing/`), 369 s each:

| run | cal. KGE | val. KGE | val. NSE | val. KGE(log) | val. MAM7 sim/obs m3/s | val. Jul-Sep KGE |
|---|---|---|---|---|---|---|
| default parameters, old forcing | 0.854 | 0.887 | 0.772 | 0.881 | 9.05 / 9.65 | 0.873 |
| default parameters, new forcing | 0.854 | 0.886 | 0.772 | 0.881 | 9.06 / 9.65 | 0.873 |
| recalibrated, old forcing (control) | 0.850 | 0.875 | 0.754 | 0.871 | 9.29 / 9.65 | 0.775 |
| recalibrated, new forcing | 0.847 | 0.885 | 0.770 | 0.865 | 8.55 / 9.65 | 0.812 |

  The two recalibrations differ by as much from each other as from the default (the DDS optimum of 3000 evaluations moves
  between equally good parameter sets), and neither beats the default parameters, which keep their scores on the new forcing.

Proposal: switch ybbs-greimpersdorf (and ybbs-greimpersdorf-below-opponitz, same grid and window) to the margin forcing and keep the
current parameters; no recalibration is needed. Steps for the switch: `build_region.py <toml> --steps climate --force` (downloads into
the margin folder and rebuilds `spartacus-raw/` and both forcing packages; `--force` also redoes the other outputs of that step),
or copy the three folders of `margin0.05/` into place. Until then `build_region.py` warns that `spartacus-raw/` was converted from a
download without the margin.

Switched on 2026-11-24: ybbs-greimpersdorf uses the three folders of `margin0.05/` (old ones in `pre-margin-backup/`), and
ybbs-greimpersdorf-below-opponitz was rebuilt with `--steps climate` from the same margin download (all 19 and 497 units at 100 %
gridded coverage). The calibrated parameters are kept.

## 2026-11-23: the corrected chain in the game, campaign to 2100 (Ybbs at Opponitz)

The game's post-2023 weather and the previews use the chain of the offline climate-response experiments
(`docs/modules/climate-game.md`): 15-model monthly pattern, closure on the record (heavy-day share per unit and month in
`climate/heavy_share.csv`), conservation of the true precipitation across the gauge corrections (`land_params.csv`), humidity,
solar radiation and wind sensitivities, CO2 from the game's FaIR state. The test `sim/upstream-cli/tests/game_equivalence.rs`
shows that the game and `upstream-cli climate perturb` give the same perturbed forcing bit for bit (constant 2 K and game year 2050).

Campaign 1950 to 2100 under the default scenario (placeholder baseline, no player action; 2.54 K and 549 ppm in 2100),
package `data/export/ybbs-opponitz-climwire` with the land-cover layer, waterbodies and the rest of the landscape (the offline
table is the lumped basin without them), five seeds (`UPSTREAM_SEED` 0 to 4; `UPSTREAM_SMOKE_DUMP` of
`frontend/scripts/smoke_climate.gd` writes the seasons and daily discharge). Changes of the 2071-2100 mean (global warming
+1.47 K against 1991-2020, CO2 533 ppm), mean of the seeds (standard deviation between seeds):

| Quantity | against 1991-2020 | against the same weather without warming |
|---|---|---|
| Mean discharge | -7.4 % (3.0) | -2.4 % (0.2) |
| MAM7 | -6.7 % (3.4) | -3.9 % (0.8) |
| Evapotranspiration | +7.4 % (0.8) | +8.0 % (0.2) |
| Precipitation | -2.3 % (2.1) | +1.0 % (0.1) |
| Winter / spring / summer / autumn discharge | +31 / -25 / -12 / -11 % | +21 / -13 / -11 / -3 % |

The second column is a control campaign with the same seed and a zero pattern (the generator's weather is identical, so the
difference is the warming and the CO2 effect alone). The first column also contains the weather generator's own bias: its
precipitation runs 2 to 5 % below the record mean in these decades (known limit, `weather-generator.md`), which lowers
discharge by about 5 % with it. Consistency with the offline table (Greimpersdorf, +1 K at 500 ppm: Q -2.8 %, MAM7 -2.8 %, ET +5.5 %;
+2 K at 600 ppm: Q -5.9 %, MAM7 -9.4 %, ET +11.7 %; linear at +1.47 K: Q -4.3 %, MAM7 -6.1 %, ET +8.6 %): evapotranspiration
(+8.0 %), precipitation (+1.0 % against +1.0 %) and the seasonal pattern (winter up, spring and summer down) agree;
discharge and MAM7 fall less in the game (-2.4 % and -3.9 % against -4.3 % and -6.1 %). Reasons not separated here: the other
catchment (Opponitz, 507 km2, wetter) and its land-cover layer, glaciers and water bodies, the lower CO2 (533 against about
550 ppm), a transient run against an equilibrium experiment. The earlier chain (a package without the two new files, 4-model
pattern, no closure) gave -3.7 to -5.2 % discharge against 1991-2020 for the default seed, with ET +5.6 to +6.4 %.

## 2026-11-23: forcing audit after the NaN fix (all catchments except Oetztaler Ache) and coverage guard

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

## 2026-11-23: regional-model (EURO-CORDEX) precipitation for the climate response of the Ybbs

Question: the 15-model CMIP6 pattern dries the summer (-3.8 %/K, 14 of 15 models negative) and with it the runoff
(-5.9 % at +2 K with CO2), where regional models (ÖKS15) show no summer change. Do EURO-CORDEX models agree with ÖKS15 for
the Ybbs box, and what does the climate response of the Ybbs look like with their precipitation?

### Runs and licences

Source: ESGF (the Copernicus CDS needs a licence accepted in the web account, which the agent did not do; see
`docs/verification.md` 7.4), EUR-11 (0.11 degree), monthly `pr` and, for HIRHAM5 only, `tas`; historical and RCP8.5
(RCP4.5 was not fetched: the data nodes of DKRZ and CEDA deliver whole files at 2 to 3 MB/s and their OPeNDAP services
were down, 0.9 GB of precipitation per run and experiment; only the DMI node subsets). The mean of the 71 model cells
within 0.25 degree of the catchment box (47.65-48.2 N, 14.6-15.3 E) is used. Global warming `x` is the driving CMIP5
model's own global mean `tas` (ESGF CMIP5, area weighted, same ensemble member as the RCM run), baseline 1985-2014, 21-year
smoothing, slope through the origin on 1960-2090: exactly the definition of the CMIP6 fit (`climate patterns-monthly`).
15 of the 16 requested GCM-RCM pairs (5 RCMs, 5 driving models) are usable; run table (P and the seasons per K of global
warming; all runs "unrestricted" on the evidence of the CDS catalogue, see the verification entry; data in
`data/raw/euro-cordex/`, converted tables in `data/processed/ybbs-greimpersdorf/cordex/`):

| Driving model | RCM, member | Node, file version | tas K/K | P annual %/K | P DJF %/K | P JJA %/K |
|---|---|---|---|---|---|---|
| CNRM-CM5 | CCLM4-8-17 (CLMcom) r1i1p1 | DKRZ v20140515 | n/a | +2.6 | +4.0 | +1.5 |
| CNRM-CM5 | HIRHAM5 (DMI) r1i1p1 | DMI v20190208 | 0.97 | +1.7 | +3.7 | -0.9 |
| CNRM-CM5 | RACMO22E (KNMI) r1i1p1 | DKRZ v20181212 | n/a | +4.0 | +1.6 | +5.1 |
| CNRM-CM5 | REMO2015 (GERICS) r1i1p1 | DKRZ v20200713 | n/a | +1.6 | -1.1 | +0.3 |
| HadGEM2-ES | HIRHAM5 r1i1p1 | DMI v20190512 | 1.02 | +2.2 | +5.7 | -0.3 |
| HadGEM2-ES | HadREM3-GA7-05 (MOHC) r1i1p1 | CEDA v20200330 | n/a | +1.8 | +7.0 | -3.9 |
| HadGEM2-ES | RACMO22E r1i1p1 | DKRZ v20160620 | n/a | +3.3 | +4.8 | +2.6 |
| IPSL-CM5A-MR | HIRHAM5 r1i1p1 | DMI v20201101 | 0.98 | +2.4 | +3.2 | +2.9 |
| MPI-ESM-LR | CCLM4-8-17 r1i1p1 | DKRZ v20140515 | n/a | +0.8 | +4.1 | -3.8 |
| MPI-ESM-LR | HIRHAM5 r1i1p1 | DMI v20200113 | 0.99 | +3.2 | +5.1 | +0.6 |
| MPI-ESM-LR | RACMO22E r1i1p1 | DKRZ v20190619 | n/a | +4.4 | +5.3 | +2.4 |
| MPI-ESM-LR | REMO2015 r3i1p1 | DKRZ v20190925 | n/a | +2.9 | +5.5 | -1.1 |
| NorESM1-M | HIRHAM5 r1i1p1 | DMI v20190522 | 1.09 | +3.3 | +2.7 | +2.3 |
| NorESM1-M | RACMO22E r1i1p1 | DKRZ v20190415 | n/a | +2.7 | 0.0 | +1.5 |
| NorESM1-M | REMO2015 r1i1p1 | DKRZ v20181107 | n/a | +2.9 | +1.5 | +0.1 |

Left out and why: MOHC-HadGEM2-ES driven CCLM4-8-17 (the published files, v20150320, hold precipitation of +-3e38; the
SHA-256 of the downloaded file equals the one of the ESGF index, so the data are broken at the source); all
EC-EARTH-driven runs (the CMIP5 global temperature of EC-EARTH is only on the ICHEC node, which was down) and
the MIROC5-driven runs (only RCP2.6 in EUR-11 monthly on the ESGF); runs with other RCMs for volume (COSMO-crCLIM, ALADIN, WRF, RegCM). The
December 2005 of the HadGEM2-driven HIRHAM5 and RACMO22E runs is missing between the historical and the scenario file and
was filled with the mean of December in the five years before and after (`filled_months` in `cordex/runs.csv`). With the
driving models as the unit (the regional runs of one driver averaged first) the ensemble has 5 members; averaging the 15
runs gives the same within 0.5 %/K (table below).

### Monthly precipitation sensitivities, %/K of global warming (mean, standard deviation across members in brackets)

| Month | CMIP6, 15 models | EURO-CORDEX, 5 drivers (15 runs) | EURO-CORDEX range of the driver means |
|---|---|---|---|
| Jan | +5.4 (5.3) | +3.4 (4.7) | +0.6 to +11.7 |
| Feb | +7.2 (6.2) | +3.7 (4.9) | -1.1 to +11.9 |
| Mar | +5.2 (4.8) | +1.3 (2.4) | -1.1 to +4.3 |
| Apr | +2.1 (4.3) | +2.3 (4.3) | -3.9 to +8.1 |
| May | +0.2 (5.0) | +2.9 (2.6) | -1.3 to +5.5 |
| Jun | -3.2 (5.3) | +0.9 (1.6) | -1.8 to +2.2 |
| Jul | -4.5 (5.6) | 0.0 (2.4) | -3.6 to +2.7 |
| Aug | -3.8 (3.7) | +1.9 (4.5) | -2.5 to +9.2 |
| Sep | -3.3 (4.1) | +2.3 (7.6) | -5.0 to +14.4 |
| Oct | +0.9 (3.7) | +3.8 (3.4) | +0.1 to +7.7 |
| Nov | +4.4 (3.9) | +5.5 (3.3) | +1.3 to +10.1 |
| Dec | +5.1 (3.9) | +3.3 (3.0) | +1.0 to +8.4 |
| DJF | +5.9 | +3.5 | |
| MAM | +2.5 | +2.2 | |
| JJA | **-3.8** | **+0.9** | |
| SON | +0.7 | +3.9 | |
| year (mean of the months) | +1.3 | **+2.6** | |

(CMIP6 column: `patterns-monthly.csv`; EURO-CORDEX: `patterns-cordex-regional.csv`, written by `upstream-cli climate
patterns-regional --regional-out`; unweighted over the 15 runs: DJF +3.5, JJA +0.6, year +2.7.) Temperature per K of
global warming in the box: CMIP6 1.42 (t_max) and 1.29 K/K (t_min), annual mean 1.36; EURO-CORDEX (HIRHAM5 only, 5 runs
with `tas`) 1.01 K/K (DJF 1.07, JJA 1.00): the CMIP5-driven regional runs warm the box less per K of global warming than
the CMIP6 models, in line with ÖKS15 (Austria +4.0 K for RCP8.5 2071-2100, which is 1.04 per K of the 3.85 K global warming of these drivers).

### Comparison in ÖKS15 terms (RCP8.5/SSP5-8.5 2071-2100 and 2021-2050 against 1971-2000, `pipeline/cordex_check.py`)

| Source | Global K | Local T K | P DJF | P JJA | P year |
|---|---|---|---|---|---|
| ÖKS15 (Chimani et al. 2016, 13 EURO-CORDEX runs, median, Austria), RCP8.5 2071-2100 | - | +4.0 | +23 % | -0.7 % | - |
| ÖKS15, RCP4.5 2021-2050 | - | +1.3 | +11 % | +0.5 % | - |
| This ensemble, EURO-CORDEX RCP8.5 2071-2100 (5 drivers) | 3.85 | 3.9 (HIRHAM5) | +13.4 % | +3.0 % | +9.4 % |
| This ensemble, RCP8.5 2021-2050 | 1.45 | 1.3 | +6.6 % | +4.2 % | +6.4 % |
| CMIP6 15 models, SSP5-8.5 2071-2100 | 4.23 | 5.7 | +22.1 % | **-18.2 %** | +1.9 % |
| CMIP6 15 models, SSP5-8.5 2021-2050 | 1.53 | 2.4 | +10.7 % | -1.9 % | +5.4 % |

Per K of global warming ÖKS15 gives about +6 %/K in winter (RCP8.5 late, dividing by the 3.85 K of our drivers) to
+8 to +9 %/K (RCP4.5 near, about 1.2 to 1.4 K assumed; the report states local temperature only), and about zero in
summer. The regional ensemble reproduces the **summer** (+0.9 %/K, range -3.9 to +5.1 across runs, ÖKS15 about 0)
and the annual precipitation, but its **winter** (+3.5 %/K, +13 % late in the century) is lower than ÖKS15 (+23 %); the
ÖKS15 median is over 13 runs with different drivers and the whole of Austria, this ensemble is 15 runs of 5 drivers and
a 1 degree box. The CMIP6 ensemble has the winter signal (+22 %) of ÖKS15 but not the summer one (-18 % against about 0):
the summer drying of the raw global models is not found in the regional models driven by CMIP5 models. The runs differ
more by RCM than by driver (JJA from -3.9 %/K for HadREM3 and -3.8 for CCLM driven by MPI-ESM-LR to +5.1 for
RACMO22E driven by CNRM-CM5); the five HIRHAM5 runs give -0.9 to +2.9.

### Climate-response experiment with the regional precipitation (`climresp_experiments.py --set table --precipitation-source euro-cordex`, `climresp/table-cordex/`)

Same set-up as the table below: calibrated `mam7/params.txt`, record 1951-2023 warmed day by day, CO2 held at 500/600/700 ppm
for +1/+2/+3 K and 507 ppm for SSP2-4.5 2050, changes of the CO2 runs against the observed-CO2 baseline. The
pattern is `patterns-monthly-cordex.csv`: temperature, humidity, radiation and wind from the 15 CMIP6 models, total
precipitation from EURO-CORDEX, the heavy/light split shifted as for the CMIP6 table. CMIP6-pattern column from
`climresp/table-ens15/`.

| Quantity | baseline (obs. CO2) | +1 K, 500 ppm | +2 K, 600 ppm | +3 K, 700 ppm | SSP2-4.5 2050, 507 ppm |
|---|---|---|---|---|---|
| Mean discharge, EURO-CORDEX P (m3/s) | 30.6 | 30.7 (+0.1 %) | 30.6 (-0.2 %) | 30.5 (-0.6 %) | 30.6 (-0.2 %) |
| Mean discharge, CMIP6 P | 30.6 | 29.8 (-2.8 %) | 28.8 (-5.9 %) | 27.8 (-9.2 %) | 29.4 (-3.9 %) |
| MAM7 (m3/s), EURO-CORDEX P | 8.69 | 8.82 (+1.5 %) | 8.62 (-0.9 %) | 8.37 (-3.7 %) | 8.79 (+1.1 %) |
| MAM7, CMIP6 P | 8.69 | 8.45 (-2.8 %) | 7.88 (-9.4 %) | 7.23 (-16.8 %) | 8.30 (-4.6 %) |
| Winter 7-day minimum, EURO-CORDEX P (m3/s) | 10.54 | 11.75 (+11.5 %) | 12.25 (+16.2 %) | 12.55 (+19.1 %) | 12.00 (+13.9 %) |
| Winter 7-day minimum, CMIP6 P | 10.54 | +8.8 % | +10.8 % | +10.3 % | +10.4 % |
| Jul-Nov 7-day minimum, EURO-CORDEX P (m3/s) | 10.39 | 9.93 (-4.4 %) | 9.45 (-9.1 %) | 9.01 (-13.2 %) | 9.74 (-6.2 %) |
| Jul-Nov 7-day minimum, CMIP6 P | 10.39 | -9.2 % | -18.4 % | -27.1 % | -12.3 % |
| Q DJF, EURO-CORDEX P | 27.65 | +22.9 % | +37.7 % | +45.7 % | +28.7 % |
| Q DJF, CMIP6 P | 27.65 | +23.2 % | +38.6 % | +47.1 % | +29.2 % |
| Q JJA, EURO-CORDEX P | 29.43 | -4.4 % | -8.6 % | -12.6 % | -6.1 % |
| Q JJA, CMIP6 P | 29.43 | -11.9 % | -22.9 % | -32.8 % | -15.7 % |
| Q SON, EURO-CORDEX P | 24.81 | +2.5 % | +3.7 % | +4.2 % | +2.7 % |
| Q SON, CMIP6 P | 24.81 | -4.3 % | -10.1 % | -16.7 % | -5.9 % |
| Evapotranspiration, EURO-CORDEX P (mm/yr) | 644 | +5.5 % | +11.7 % | +18.1 % | +7.5 % |
| Evapotranspiration, CMIP6 P | 644 | +5.5 % | +11.7 % | +17.9 % | +7.5 % |
| Precipitation, EURO-CORDEX P (mm/yr) | 1557 | +2.4 % | +4.8 % | +7.2 % | +3.0 % |
| Precipitation, CMIP6 P | 1557 | +0.7 % | +1.4 % | +2.1 % | +0.9 % |

(Without CO2 the +2 K runs give Q -2.0 % with EURO-CORDEX against -7.8 % with CMIP6 precipitation; MAM7 -3.3 % against
-11.7 %; the other rows of the table, Q MAM -21.8 %, Q95 -6.6 %, annual maximum +13.0 %, snow store -59 %, are in
`climresp/table-cordex/report.md`.)

Reading: with the summer change of the regional models the annual runoff change at +2 K with CO2 goes from -5.9 % to
-0.2 % (+0.1 % at +1 K, -0.6 % at +3 K) and MAM7 from -9.4 % to -0.9 %, i.e. into the 0 to +1 % range that the
literature implied; the winter changes (Q DJF +38 %, winter minimum +16 %), the evapotranspiration (+11.7 %, driven by
temperature, radiation and CO2, not by precipitation) and the snow store are unchanged. The remaining negative values
are in the autumn minimum (Jul-Nov 7-day -9 % at +2 K) and summer discharge (-8.6 %): the precipitation of the regional
ensemble is +4.8 % at +2 K (+0.9 %/K in summer, +3.9 %/K in autumn), the extra precipitation of 75 mm per year is
matched by an extra evapotranspiration of 75 mm. The rising winter low flow in the literature is reproduced (+16 %).

### Caveats and open issues

- The winter signal of the regional ensemble (+3.5 %/K) is below ÖKS15 (about +6 %/K) and below CMIP6 (+5.9 %/K); the
  experiment table takes the regional value in every month. A blend that uses the regional precipitation only where
  it differs systematically from the global models (June to October) is an option; the file switch does not do it.
- 5 drivers, 15 runs: one run each, CMIP5-driven (RCP8.5, not RCP4.5), not the CMIP6-driven EURO-CORDEX runs; RCP8.5 is
  the high-warming end (fit range 3.1 to 4.4 K). Spread across drivers is as large as the signal in single months
  (standard deviations in the table); the seasonal means are the robust numbers.
- The regional models are not bias-adjusted (precipitation of the box 1090 to 1640 mm/yr in 1985-2005, the observed
  mean in the model record 1557 mm/yr); only relative changes enter, as for the CMIP6 patterns.
- Temperature of the regional runs was fetched for HIRHAM5 only; temperature, humidity, radiation and wind of the game
  stay with the CMIP6 patterns (1.36 K per K in the annual mean in the box, against 1.0 in the regional runs). The pair of
  CMIP6 temperature and regional precipitation is internally inconsistent in local warming (precipitation per K of global
  warming from CMIP5-driven models, temperature from CMIP6): it is the stated definition (per K of global warming) and
  the winter/summer comparison with ÖKS15 above is the check.
- `heavy_day_mm` and the number of models of the table are those of the CMIP6 daily ensemble (the `models` column of
  `patterns-monthly-cordex.csv` says 15, which is the CMIP6 count).

## 2026-11-23: climate response of the Ybbs (why runoff fell, what was wrong, what changed)

Question: under +1/+2/+3 K the model gave falling annual runoff (-7 % at +2 K) and falling MAM7 (-6.6 %), while
Austrian studies find annual runoff and low flows in pre-Alpine catchments stable to rising. Set-up as in the
climate-layer entry below (calibrated `mam7/params.txt`, record 1951-2023 warmed day by day), now through
`pipeline/climresp_experiments.py` (outputs in `data/processed/ybbs-greimpersdorf/climresp/<set>/`, nothing existing
is overwritten). All changes are against the unwarmed record; "CO2" runs hold 500/600/700 ppm for +1/+2/+3 K
(SSP2-4.5 of the RCMIP extract reaches 507 ppm in 2050 and 603 ppm in 2100) and compare with the baseline run
under the observed CO2 series (`baseline_co2obs`, 0.4 % higher runoff than the CO2-free baseline).

### Findings (evidence first)

1. **The model's response to warming is not the problem.** Observed-forcing trends 1951-2023 (Opponitz gauge, its
   own calibrated model, `params-basin-karst.txt`; Theil-Sen, % per decade): annual Q obs -0.3 / sim +1.5; DJF +4.4 /
   +8.9; MAM -1.5 / -3.2; JJA -4.7 / -1.1; SON +2.8 / +5.8; MAM7 obs **+3.6** (p 0.00) / sim **+2.5**; winter 7-day
   minimum +4.9 / +3.9; Jul-Nov minimum +0.3 / +1.2. Greimpersdorf 1978-2023: annual Q -1.5 / -1.2, MAM7 +2.2 / -0.1,
   winter minimum +3.6 / +4.2 (not significant, 46 years). The forcing record itself warmed by 2.7 K (local mean
   temperature, +0.38 K per decade), precipitation rose 14 % (+1.9 % per decade), solar radiation +5.8 %, vapour
   pressure +12 %; modelled ET rose 16 % (+103 mm) and runoff 7 %. So the model reproduces the observed rise of low
   flows and winter flows with the observed climate change; it overshoots the winter increase (+8.9 against +4.4 %
   per decade) and the spring decrease, which points to the snow routine and to the precipitation trend of the
   forcing, not to the karst stores.
2. **Reference ET sensitivity is at the upper edge of the literature, not above it.** Penman-Monteith reference ET
   (`upstream-cli climate pet`, area-weighted, 1951-2023, annual 647.5 mm): +9.1 % at +2 K with constant relative
   humidity (local mean temperature +2.6 K, so 3.5 % per local K, 4.5 % per global K; literature range for PM ET0 about
   2-4 % per K), +11.5 % with the pattern's relative humidity change (-0.1 to -4.4 % per K), +19.9 % with vapour
   pressure held fixed (the upper bound), +2.7 % from the pattern's solar radiation (+1.9 % per K) and wind (-1 % per K)
   change, +14.3 % for everything; the CO2 effect at 600 ppm takes off another 2.7 %. Actual ET equals reference ET
   (647.3 against 647.5 mm baseline): with `field_capacity` 451 mm and `lp_ratio` 0.42 the soil never limits
   evaporation in this wet catchment. Relative humidity is held constant
   correctly (test `relative_humidity_is_preserved`, FAO-56 eq. 19 with the mean of `e_s(T_min)`, `e_s(T_max)`).
3. **Two bookkeeping errors of the experiment chain, now fixed (both lowered precipitation or raised the share of
   it that the pattern did not intend):**
   a. *Precipitation closure.* The light-day sensitivity is fitted by closure with the heavy-day share of the
      climate models (precipitation in the models falls on many light days), but applied to the record, whose
      heavy-day share (P above the model threshold 15.3 mm) is 0.66-0.80. Applying the fitted pattern to the record
      changed the annual forcing precipitation by +2.6 % at +2 K where the pattern's total change was +0.3 %/K
      (+1.3 % per K against 0.15 % per K once the share of the record is used). The closure is now done on the record
      (`ClimatePattern::with_closure`, `heavy_share_of_record`; `climate perturb --closure record`, default), which
      makes the monthly totals reproduce the fitted totals exactly (test) and removes a spurious +2.5 % of
      precipitation at +2 K. The old closure partly masked the second error.
   b. *Phase-dependent gauge correction.* The calibrated land column multiplies measured precipitation by
      `snow_correction` (1.47) on snow days and `rain_correction` (1.14) on rain days, so a day that turns from snow to rain
      through warming loses 22 % of its water although the true precipitation is unchanged: snowfall falls 44 % at
      +2 K, which removed 30 mm (1.9 % of precipitation, 3.3 % of runoff) with no climatic reason. The perturbation now
      conserves the true precipitation (`Undercatch`, `climate perturb --params <calibrated params>`; test
      `undercatch_conserves_true_precipitation_when_snow_turns_to_rain`).
4. **Missing physics added:** the CO2 effect on stomatal resistance (Yang et al. 2019, as printed in HESS Discussions
   hess-2019-701 eq. 2) was only in the land-cover layer; `pet::co2_resistance_ratio` now serves both and `basin
   --pet-co2 FILE|--pet-co2-ppm X` applies it to runs without land cover. Solar radiation and wind sensitivities are
   part of the pattern (`solar_radiation`, `wind` quantities, from the monthly ensemble; zero for old tables).
   Not added: leaf-area growth under CO2 (works against the stomatal effect), a vapour-pressure-dependent stomatal
   response, and radiation changes beyond the raw CMIP6 models. The 2025 HESS paper (hess-29-5645-2025) argues that
   the Yang coefficient 2.4e-4 per ppm, derived from CMIP5-era models, may exaggerate the ET reduction at high CO2;
   it is kept as the published reference value.
5. **Pattern ensemble:** the four daily CMIP6 models are replaced for totals, temperatures, humidity, radiation and
   wind by 15 CMIP6 models (monthly output of table Amon from the Pangeo archive, one member per model family,
   ACCESS-CM2, CNRM-CM6-1, CanESM5, EC-Earth3, FGOALS-g3, FIO-ESM-2-0, GFDL-ESM4, GISS-E2-1-G, INM-CM5-0,
   IPSL-CM6A-LR, KACE-1-0-G, MIROC6, MPI-ESM1-2-HR, MRI-ESM2-0, UKESM1-0-LL; historical, SSP2-4.5, SSP5-8.5; box
   46.4-49.4 N, 13.45-16.45 E widened by 1 degree; `pipeline/cmip6_pangeo_monthly.py`, `upstream-cli climate
   patterns-monthly`). The heavy/light split keeps the daily models' difference between heavy and light days
   (`PatternEnsemble::with_monthly`). Result, per K of global warming (sd across 15 models in brackets):

   | | 4 daily models | 15 monthly models | ÖKS15 (13 EURO-CORDEX, earlier log entry, not re-checked) |
   |---|---|---|---|
   | Precipitation DJF | +2.2 %/K | **+5.9 %/K** (sd 4-6) | winter +11 % (RCP4.5 2021-2050), +23 % (RCP8.5 2071-2100): 6-8 %/K |
   | Precipitation JJA | -2.7 %/K | **-3.8 %/K** (14 of 15 models negative) | +0.5 % and -0.7 %: about 0 |
   | Precipitation annual (month mean) | +0.5 %/K | **+1.4 %/K** (model range -0.9 to +7.7) | about +2 to +3 %/K |
   | Temperature annual | 1.30 K/K | 1.40 K/K | |
   | Solar radiation, wind | not in the table | +1.9 %/K, -1.0 %/K | |

   The winter signal now agrees with ÖKS15; the summer drying (JJA -3.8 %/K, July -4.5 %/K) is a feature of the raw
   CMIP6 ensemble over central Europe and stays well below the EURO-CORDEX median. The ISIMIP3b download was retried:
   2 of 100 jobs finished after about 5 hours in the public queue, so the Pangeo ensemble (CC BY 4.0 per the WCRP-CMIP
   licence table, verified per model) is used instead; `build_region.py` keeps the ISIMIP source for later.

### Attribution at +2 K (15-model pattern; changes against the baseline, in % unless noted; CO2 runs against the observed-CO2 baseline)

Each row changes the driver listed, nothing else (components selected with `climate perturb --components`).

| Run | Q mean | Q DJF | Q JJA | MAM7 | winter 7-d min | Jul-Nov 7-d min | P | ET (mm) |
|---|---|---|---|---|---|---|---|---|
| Temperature only, relative humidity constant | -6.5 | +27.1 | -10.2 | -3.3 | +12.0 | -10.1 | 0 | +58 |
| + relative humidity change of the pattern | -8.2 | +25.6 | -12.8 | -5.8 | +10.1 | -12.6 | 0 | +74 |
| Temperature only, vapour pressure fixed (bound) | -14.1 | +16.8 | -17.9 | -13.0 | +1.9 | -18.8 | 0 | +127 |
| Precipitation only (seasonal pattern) | +2.4 | +8.6 | -9.6 | -2.8 | +0.6 | -5.5 | +1.4 | 0 |
| Precipitation only, annual mean (no seasonal shift) | +4.6 | +2.8 | +7.8 | +2.6 | +2.3 | +2.6 | +2.7 | 0 |
| Radiation and wind only (+1.9 %/K, -1 %/K) | -1.9 | -0.9 | -3.6 | -2.9 | -1.6 | -3.1 | 0 | +17 |
| CO2 only, 600 ppm | +1.8 | +1.4 | +2.4 | +2.3 | +1.6 | +2.3 | 0 | -16 |
| All drivers (pattern) | -7.8 | +36.8 | -25.1 | -11.7 | +8.8 | -20.6 | +1.4 | +92 |
| All drivers, flat precipitation | -5.6 | +27.9 | -9.0 | -6.1 | +10.1 | -12.8 | +2.7 | +92 |
| All drivers + CO2 600 ppm | **-5.9** | +38.6 | -22.9 | **-9.4** | +10.8 | -18.4 | +1.4 | +75 |
| All drivers, flat precipitation + CO2 | -3.8 | +29.5 | -6.6 | -3.7 | +12.0 | -10.5 | +2.7 | +75 |
| Before the fixes (model closure, no phase conservation) | -7.8 | +31.9 | -21.6 | -9.4 | +9.2 | -17.7 | +1.4 | +92 |
| Closure on the record, no phase conservation | -11.8 | +27.2 | -26.0 | -14.8 | +4.6 | -22.8 | -1.0 | +92 |

(Last two rows: the two bookkeeping errors partly cancelled in the 15-model pattern, and did not in the 4-model one;
with the 4-model pattern the old chain gave Q -6.9 %, MAM7 -6.6 %, the corrected chain -7.5 % and -9.5 %, CO2 included -5.7 % and -7.1 %.)

Attribution of runoff (mm of 907 mm per year; ET is nearly one for one): warming at constant relative humidity
-59, relative humidity decline -15, radiation and wind -17, seasonal precipitation +22, CO2 +16; the sum is -53 mm
and the run with all drivers and CO2 gives -54 mm (-5.9 %), so the drivers add up. Without CO2 the all-driver run is
-71 mm (-7.8 %). For MAM7: the annual minimum of the 7-day mean falls in July to November in most years (the 7-day
minima of both seasons are 10.3 and 10.5 m3/s in the baseline), and warming moves the two in opposite directions:
winter minima rise 9-12 % (less snow storage, rain and melt in winter, more winter precipitation), the late summer
and autumn minima fall 18-21 % (ET +92 mm, summer precipitation -3.8 %/K), so MAM7 follows the latter. This is the
shift of the annual minimum from winter to autumn that Hanus et al. (2021, HESS 25, 3429; confirmed on the
journal page) describe for low-elevation catchments, with a decrease of its value in our case.

### Experiment table (the new chain: 15-model pattern, CO2 at the SSP2-4.5 relation, `pipeline/climresp_experiments.py --set table`)

| Quantity | baseline (obs. CO2) | +1 K (500 ppm) | +2 K (600 ppm) | +3 K (700 ppm) | SSP2-4.5 2050 (507 ppm) |
|---|---|---|---|---|---|
| Mean discharge (m3/s) | 30.6 | 29.8 (-2.8 %) | 28.8 (-5.9 %) | 27.8 (-9.2 %) | 29.4 (-3.9 %) |
| Winter (DJF) | 27.7 | +23.2 % | +38.6 % | +47.1 % | +29.2 % |
| Spring (MAM) | 40.5 | -12.5 % | -20.9 % | -25.1 % | -16.2 % |
| Summer (JJA) | 29.4 | -11.9 % | -22.9 % | -32.8 % | -15.7 % |
| Autumn (SON) | 24.8 | -4.3 % | -10.1 % | -16.7 % | -5.9 % |
| MAM7 (m3/s) | 8.69 | 8.45 (-2.8 %) | 7.88 (-9.4 %) | 7.23 (-16.8 %) | 8.30 (-4.6 %) |
| Winter 7-day minimum | 10.54 | +8.8 % | +10.8 % | +10.3 % | +10.4 % |
| Jul-Nov 7-day minimum | 10.39 | -9.2 % | -18.4 % | -27.1 % | -12.3 % |
| Q95 | 9.20 | -7.6 % | -17.7 % | -27.7 % | -9.8 % |
| Mean annual maximum daily flow | 242 | +3.7 % | +8.3 % | +12.6 % | +5.1 % |
| Snow store, annual maximum (mm) | 163 | -33 % | -57 % | -72 % | -42 % |
| Precipitation (mm per year) | 1557 | +0.7 % | +1.4 % | +2.1 % | +0.9 % |
| Evapotranspiration (mm per year) | 644 | +5.5 % | +11.7 % | +17.9 % | +7.5 % |

With the land-cover layer (calibrated `landcover/run` parameters, observed CO2 in every run so the CO2 columns of the
CO2-free runs are the same) the 4-model pattern gives Q -7.4 % and MAM7 -8.8 % at +2 K, -5.9 % and -6.6 % with CO2 at
600 ppm, close to the same pattern without land cover (-7.5 %, -9.5 % and -5.3 %, -6.6 %); the land-cover files are
`climresp/table-p4-lc/`. The earlier table of the climate-layer entry (Q -6.9 %, MAM7 -6.6 % at +2 K) came from the
old chain.

### Comparison with the literature, and what remains different

- Winter discharge up (+39 % at +2 K, ÖKS15-consistent precipitation), spring and summer down, snow store and
  snowfall strongly down, annual maximum flow +4 to +13 %: the seasonal shift agrees with Hanus et al. (2021).
- **Annual runoff stays negative (-3 % at 1 K, -6 % at 2 K with CO2) where the literature quoted in the earlier entry has about +5 %
  (RCP4.5, with annual precipitation +4 to +9 %; not re-checked here).** The difference is explained by the drivers
  above, not by an error that remains: (i) annual precipitation +1.4 %/K of the raw CMIP6 ensemble (about +3 % at +2 K, +1.4
  % in the run because of the summer weighting) against +4 to +9 % in the EURO-CORDEX studies, i.e. summer drying
  (-3.8 %/K) that EURO-CORDEX does not show; (ii) the evaporative demand: Penman-Monteith with a fixed grass surface
  rises 3.5 % per local K at constant humidity, 14 % at +2 K in total including the CMIP6 brightening and drying
  of the air, while the hydrological studies of the region mostly use temperature-index PET with a smaller trend
  (not verified in this round); (iii) an equilibrium experiment on a 1951-2023 weather record, not a transient scenario.
  Replacing the seasonal precipitation by its annual mean gives -3.8 % (CO2 included) and runoff changes about 1.7 % per 1 % of
  annual precipitation (flat-precipitation run), so +5 % annual precipitation at +2 K would give runoff
  about 0 to +1 %: the literature value follows from its precipitation signal.
- Low flows: winter minima rise 9-11 % in all runs (literature: increasing winter low flows, confirmed qualitatively by
  the Hanus et al. abstract). MAM7 falls 9 % at +2 K (4.6 % at SSP2-4.5 2050, 2.8 % at +1 K) because the annual
  minimum moves to autumn and the autumn minima fall 18 %; with the EURO-CORDEX-like annual precipitation signal
  (flat, +1.4 %/K) it falls 3.7 %. A rising MAM7 as in the observed 1952-2023 record of the Ybbs (+3.6 % per
  decade) needs the observed combination of +14 % precipitation and +2.7 K that the pattern does not give.

### Open issues

- Raw CMIP6 are not bias-adjusted and have more summer drying than EURO-CORDEX; the regional-model test was done in the
  entry above (summer +0.9 %/K instead of -3.8 %/K, annual runoff -0.2 % instead of -5.9 % at +2 K with CO2). The
  ISIMIP3b queue was too slow.
- No leaf-area change, no vapour-pressure dependent stomata, no vegetation-specific ET demand: actual ET is the
  reference ET of grass in all runs; the soil never limits it in this catchment.
- The solar radiation change (+1.9 %/K) is that of raw models; it adds 17 mm of ET and is the least constrained driver.
- The model's winter increase and spring decrease exceed the observed trends (finding 1), so the seasonal shift is
  probably somewhat too strong.
- Precipitation closure uses one heavy-day threshold for the whole catchment and the share of the record: the game
  needs the share per unit and month stored with the pattern (region data), see `with_closure`.
- `pipeline/climate_experiments.py` (older table, which did not conserve the true precipitation or use CO2) and its
  report script were removed; `climresp_experiments.py` is the experiment chain. The game uses the same chain
  (`docs/modules/climate-game.md`).

## 2026-11-23: land cover, interception and CO2 (Ybbs at Greimpersdorf)

Eight land-cover tiles per unit (`docs/modules/landcover.md`), class shares per year from
WorldCover 2021, CORINE 1990-2018 and HILDA+ 1950-1990, observed CO2 from `co2_observed.csv`.
Same set-up as the baseline below (5 km units, aquifer, karst, Penman-Monteith, objective KGE +
KGE(log) + MAM7, calibration 1979-2000, validation 2001-2023); results in
`data/processed/ybbs-greimpersdorf/landcover/run/`, the baseline files are untouched.

| Set-up | Cal. KGE / NSE / NSE(log) | Val. KGE / NSE / NSE(log) | MAM7 cal. | MAM7 val. (obs 9.65) |
|---|---|---|---|---|
| Baseline (one column per unit), params-basin-karst.txt | 0.854 / 0.729 / 0.773 | 0.887 / 0.772 / 0.760 | 9.28 / 9.28 | 9.05 |
| Land cover, baseline parameters, levels at 1 | 0.838 / 0.714 / 0.776 | 0.877 / 0.758 / 0.775 | 9.47 | 9.51 |
| Land cover, calibrated (3000 DDS runs from the baseline, 1012 s) | 0.845 / 0.720 / 0.775 | 0.881 / 0.769 / 0.775 | 9.28 | 9.17 |

Discharge scores stay within 0.01 KGE of the baseline: the tiles add structure (class
pattern, interception, imperviousness) without a discharge signal that the gauge could reward,
and calibration finds no better optimum than the one-column model (it moves `lp_ratio` to
0.12 and field capacity to 582 mm, near their bounds, with `landcover_kc_scale` 1.06 and
`landcover_interception_scale` 0.31). NSE of log flow rises from 0.760 to 0.775 in validation;
the dry-year minima (MAM7 9.17 against 9.05) move towards the observed 9.65. A second run (4000 runs, seed 2, started from the first result) ends at the same scores
(0.845 / 0.881), so the plateau is not a search artefact. The purpose of the
layer is the response to land-use change, not a better fit of the present record.

Evapotranspiration against an independent product, 1991-2020, basin mean of 5 km box
(47.65 to 48.2 N, 14.6 to 15.3 E), ERA5-Land monthly `total_evaporation` (a land-surface model
with its own vegetation and forcing, Copernicus licence; `pipeline/landcover_era5land_et.py`):

| | Annual ET, mm | Monthly r | Monthly RMSE, mm |
|---|---|---|---|
| ERA5-Land | 612 | | |
| Baseline | 677 | 0.980 | 9.5 |
| Land cover, calibrated | 656 | 0.987 | 7.3 |

The winter months are the main difference (January ET 6 mm in ERA5-Land, 13 mm in the
baseline, 11 mm with land cover); the long-term water balance (P corrected 1609 mm, observed
discharge 896 mm per year at the gauge) leaves 713 mm for ET plus storage and model-area
differences, so both models lie between the two estimates. GLEAM (registration needed) and
MODIS MOD16 (Earthdata login) were not used; the USGS SSEBop monthly product is open but its
server delivered 120 MB per month too slowly for 20 years, so it was dropped.

CO2: with the observed series instead of a constant 300 ppm, ET 1991-2020 is 5 mm per year
lower (656 against 661), runoff 4 mm higher; KGE unchanged. Land-cover change alone (shares of
1950 against 2023 under the same weather) changes ET by +6 mm and runoff by -7 mm per year
(forest from 49 % to 64 % of the area, grass from 40 % to 24 %).

Land-use experiments (calibrated parameters, shares of 2023 held fixed, weather and CO2 of
1991-2020; baseline: P 1609, ET 655, runoff 965 mm per year, outlet 32.46 m3/s, MAM7 9.45 m3/s):

| Experiment | Land changed | dET | dRunoff | dQ | dMAM7 |
|---|---|---|---|---|---|
| Forest +20 % (from crop, grass, shrub) | 11.3 % | +9.6 mm | -9.6 mm | -0.99 % | -0.01 % |
| Forest -20 % (to crop, grass, shrub) | 12.7 % | -10.9 mm | +10.9 mm | +1.13 % | -0.10 % |
| City +5 points in the 5 most built-up units | 0.5 % | -2.1 mm | +2.1 mm | +0.22 % | +0.14 % |
| Farms to forest (+10 points of forest from crop) | 2.5 % | +0.4 mm | -0.4 mm | -0.05 % | +0.03 % |

Per hectare converted, forest evapotranspires about 85 mm per year more than the grass and
cropland it replaces (calibrated levels). Low flows hardly react because the karst and aquifer
stores smooth the response; a town releases its extra runoff quickly and raises mean flow,
the low-flow gain is the reduced ET.

Downwind precipitation (UTrack footprints, 1 degree, three cells hold the catchment, central
response 0.5, band 0 to 1): the +20 % forest case adds 4.9e6 m3 per year to the precipitation
tracked from the extra evapotranspiration; 3 % of it falls in the three cells that contain the
catchment (regional change +0.01 mm per year, band 0 to +0.01), 88 % in cells downwind, each
below 0.01 mm per year (largest: 47.5 N 16.5 E, 6.5e4 m3 per year). With the change applied to the
forcing, discharge changes by the same -0.99 % as without it. The feedback is far inside the
uncertainty of the precipitation record at this scale, as the research reports suggest. The
CORINE series itself contains a legend artefact: cropland rises from 5.8 % to 9.4 % of the area
between 1990 and 2000 (classes 211 and 242 exchange), so the crop and grass shares of 1950-2000
carry about 3 points of uncertainty.

## 2026-11-23: MODFLOW 6 valley aquifer against eHYD groundwater wells (Ybbs, Greimpersdorf)

Set-up: `upstream-cli modflow data/processed/ybbs-greimpersdorf validate` (docs/modules/modflow.md).
Basin model as calibrated for the 200-unit network (aquifer, karst, Penman-Monteith, 1950-2023); valley
grid 100 m, 7660 active cells (76.6 km2), 935 river cells, from the DEM alone; MODFLOW 6.8.2 run year by
year in monthly stress periods from the basin's recharge and river discharge. Wells: 14 of the 18 eHYD
wells within 3 km of the catchment fall inside the grid (Ybbs valley aquifer near Amstetten, Url valley);
monthly means from 1980. Calibration of 5 valley parameters (conductivity, specific yield, recharge
factor, edge-drain and riverbed conductance), 40 DDS evaluations in 685 s, objective (mean of anomaly
correlation, minus half |ln amplitude ratio|, minus 0.01 per m level bias) -0.398 to -0.031 on 1980-2000.
Skill = anomalies from the mean seasonal cycle, mean over the 14 wells:

| Source | r 1980-2000 | r 2001-2023 | mean abs ln(amplitude ratio) 1980-2000 / 2001-2023 | mean abs level bias, m |
|---|---|---|---|---|
| Fast unit aquifer (basin model) | 0.45 | 0.42 | 2.29 / 1.95 | 12.1 |
| MODFLOW 6 valley model | 0.45 | 0.41 | 0.82 / 1.08 | 8.2 / 8.0 |
| Fast aquifer after yearly MODFLOW correction | 0.28 | 0.23 | 1.86 / 1.09 | 12.2 |

Findings: the fast aquifer reproduces the timing of the head anomalies at some wells (r 0.5-0.8 near
the Schindau and Mauer wells) but its amplitude is about 10 times too small (a unit-wide mean head).
MODFLOW has realistic amplitudes (ratio near 1 at the best wells, e.g. Mauer Bl 364: r 0.67, ratio 0.30
to 0.38 of range) but no better anomaly correlation: r about 0.4 in validation, with large errors at the
wells with very damped observed heads (Kematen, Schoenbichl) where the model overshoots. Levels are
uncalibrated (bias 8 m is the mean absolute offset). The yearly correction improves the amplitude of the
fast aquifer but lowers its correlation (0.42 to 0.23): the corrections are applied as yearly steps and
transfer the valley model's anomaly only weighted by the valley share; this scheme needs rework before it
is used in the game. Gauge discharge KGE (1980-2023) is unchanged by the correction (0.876 both).

Reference checks (cargo test): Dupuit mound against the analytical solution, MODFLOW and fast aquifer
within 2 to 3 %; Theis drawdown within 3 % at 600 to 1600 m; budget closure and year chaining equal to one
long run to 1e-3 m; MODFLOW listing budget error below 0.01 % in all runs.

Runtimes (one core, 7660 cells): MODFLOW year by year with 2 steps per month, median 0.96 s per simulated
year (max 1.39 s, including writing and reading files), 47 years 46.5 s; the coupled pass adds the
basin run; basin run 0.1 s for 74 years; calibration evaluation about 17 s for 24 years. This fits the
background slot (a year of four seasons takes a player far longer).
## 2026-11-23: climate layer end to end, Ybbs at Greimpersdorf under warming

Pattern scaling coefficients (4 CMIP6 models, `docs/modules/climate-layer.md`), observed global
temperature as `T_hist`, and the calibrated Greimpersdorf model (units-200, `mam7/params.txt`,
KGE 0.854 calibration and 0.887 validation, reproduced by the baseline run) driven by the record
1950-2023 with every day warmed by `upstream-cli climate perturb`. Water balance 1951-2023 (the
degree-day routine of the land column; no glaciers; radiation, wind and land cover unchanged;
Penman-Monteith with the pattern's temperature and humidity). Reproduce:
`pipeline/climresp_experiments.py regions/austria/catchments/ybbs-greimpersdorf.toml --set table` (this first table was
made with the older `climate_experiments.py`, now removed; the table of the 2026-11-23 climate response entry replaces it).

Checks of the pieces:

| Check | Result | Reference |
|---|---|---|
| Pattern annual mean temperature sensitivity | 1.30 K per K (DJF 1.12, JJA 1.71) | ÖKS15: +1.3 K 2021-2050 and +2.3 K 2071-2100 (RCP4.5) for 1.0-1.7 K global warming |
| Precipitation closure: annual precipitation change at +1 K through `perturb` | +0.3 % | pattern annual mean of the monthly total sensitivities +0.3 to +0.5 %/K |
| Vapour pressure sensitivity | +6 to +9 % per K | Clausius-Clapeyron 6-7 % per K local, times 1.3 local warming |
| FaIR central run against HadCRUT5 | 2011-2020: 0.91 against 1.12 K; 1981-2010: 0.40 against 0.71 K | motivates the observed `T_hist` |
| Replay: record applied in its own year | `dT = 0` exactly (test) | |
| Game 2050 (SSP2-4.5 test extract) | `dT` 0.71 K (weather year 2023) to 1.55 K (1950s) | |

Changes against the baseline (means over 1951-2023; `+1K` etc. are constant global warming, `2050` is the SSP2-4.5
climate of 2050 applied to every year of the record):

| Quantity | baseline | +1 K | +2 K | +3 K | SSP2-4.5 2050 |
|---|---|---|---|---|---|
| Mean discharge (m3/s) | 30.5 | 29.4 (-3.6 %) | 28.4 (-6.9 %) | 27.4 (-10.0 %) | 29.1 (-4.7 %) |
| Winter (DJF) | 27.6 | +15.1 % | +24.5 % | +28.7 % | +19.1 % |
| Spring (MAM) | 40.4 | -13.7 % | -23.3 % | -28.9 % | -17.5 % |
| Summer (JJA) | 29.3 | -7.6 % | -14.3 % | -20.2 % | -9.8 % |
| Autumn (SON) | 24.7 | -2.7 % | -6.0 % | -9.6 % | -3.5 % |
| MAM7 drought flow (m3/s) | 8.65 | -2.3 % | -6.6 % | -11.8 % | -3.2 % |
| Q95 low flow (m3/s) | 9.14 | -5.3 % | -12.3 % | -19.5 % | -7.0 % |
| Mean annual maximum daily flow | 241 | +1.7 % | +4.3 % | +5.7 % | +2.8 % |
| Snow store, annual maximum (mm) | 163 | -31 % | -54 % | -68 % | -40 % |
| Snow store on 1 March (mm) | 124 | -43 % | -71 % | -85 % | -55 % |
| Days with snow store above 1 mm | 165 | -15 % | -35 % | -53 % | -21 % |
| Snowfall (mm per year) | 277 | -24 % | -44 % | -60 % | -31 % |
| Precipitation (mm per year) | 1557 | +0.3 % | +0.7 % | +1.3 % | +0.3 % |
| Evapotranspiration (mm per year) | 647 | +5.6 % | +11.3 % | +17.1 % | +7.3 % |

Comparison with published Austrian studies:

- Direction of the seasonal change agrees: winter discharge up, spring and summer down, snow store and snowfall
  strongly down. Hanus et al. (2021, Hydrology and Earth System Sciences 25, 3429-3453; six Eastern Alpine
  catchments, 14 EURO-CORDEX simulations, 2071-2100 against 1981-2010, +2-3 K under RCP4.5): winter runoff up in all
  catchments, summer monthly runoff -10 to -20 % (RCP4.5), annual melt -10 to -30 % (RCP4.5). Our summer -14 % at +2 K
  and snowfall -44 % are in this range, the winter increase has the same sign.
- Annual runoff: Hanus et al. find about +5 % (RCP4.5) with annual precipitation +4 to +9 %; the pattern has +0.5 %
  annual precipitation per K and ET rises 11 % at +2 K, so we get -7 %. The difference is the precipitation signal
  (4 raw CMIP6 models against 14 regional models; ÖKS15 has +10 to +23 % in winter) and the potential evapotranspiration
  response without a plant or CO2 effect (Penman-Monteith rises with the humidity deficit): treat the annual runoff
  sign as uncertain, the seasonal shift as robust.
- Low flows: Hanus et al. find annual minimum 7-day flows increasing (+12 to +50 % at high, up to +20 % at low
  elevation under RCP4.5) because winter minima move to wetter, warmer winters; here MAM7 falls 3-12 %. The
  catchment has a late-summer and autumn minimum controlled by the karst and aquifer stores and by the summer deficit, and
  the pattern's summer drying is strong; this is a sign difference with the literature and listed as an open issue.
  ÖKS15 (Chimani et al. 2016) shows no significant change of summer precipitation (RCP4.5: +0.5 % in 2021-2050, +3.5 % in
  2071-2100), the pattern's -2.7 %/K for summer is the main cause.
- Heavy flows: the mean annual maximum daily flow rises 2-6 %; Hanus et al. report +2 to +18 % (RCP4.5).

Limits: single resolution of the 4-model pattern, interannual variability of the models not separated, no glacier and no
change of the seasonality of radiation; the experiments are equilibrium-style (the same record at a warmer climate), not
transient scenario runs with a weather generator.
## 2026-11-23: water-quality chain (Ybbs at Opponitz and Greimpersdorf)

`upstream-cli quality` (docs/modules/quality.md section 11) on the calibrated 5 km networks
(23 and 38 units), 2000-2023 scored after a three-year spin-up, hydrology parameters
`params-basin-karst.txt` unchanged. Inputs: HydroWASTE plants (4 inside the Opponitz network, 7
inside Greimpersdorf), WorldCover land use (Opponitz: 85 % forest, 14 % grassland, 0.1 % cropland;
Greimpersdorf 83 % and 16 %, 0.1 %), Eurostat national nutrient balance, deposition 12 kg N/ha/yr,
road salt from a built-up-area proxy (the OSM table could not be built: the disk was full), all
coefficients estimated (`regions/*/quality.toml`).

**River temperature** against the eHYD monthly means (`WT-Monatsmittel`), months with at least
25 simulated days. Two parameters were fitted on the Opponitz-catchment gauges (seasonal damping
of the local inflow temperature 0.35 and equilibrium-temperature offset 3 K, scanned over 0 to 5);
Ybbsitz and Greimpersdorf were not used for the fit.

| Gauge (river) | Months | Obs mean C | Sim mean C | Bias K | Monthly RMSE K | r |
|---|---|---|---|---|---|---|
| Lunz am See (Ois), fitted | 280 | 7.43 | 7.78 | 0.35 | 0.96 | 0.967 |
| Opponitz (Ybbs), fitted | 277 | 8.53 | 8.33 | -0.20 | 0.95 | 0.979 |
| Ybbsitz (Kleine Ybbs), independent | 212 | 8.90 | 9.17 | 0.27 | 1.20 | 0.962 |
| Greimpersdorf (Ybbs), independent | 288 | 10.36 | 9.12 | -1.24 | 2.49 | 0.976 |

Without the damping (local inflow at a constant temperature) the seasonal amplitude was too small
(Opponitz January 6.0 C against 3.5 C observed, July 10.7 against 13.9 C; monthly RMSE 2.2 K). The
lowland gauge Greimpersdorf is 1.2 K too cold: its reach and the lowland heating are not
represented (a single mixed box per 5 km unit, no shading or urban inflow). Karst spring
temperature: the local inflow of the unit holding the springs is 8.0 and 8.3 C against 7.1 and 7.4 C
observed at Reithbachquelle and Steinbachquelle (recharge area higher than the unit mean).

**Nitrate and other constituents.** No open station time series was found (EEA Waterbase
discodata returned gateway errors on 2026-11-23; the Austrian GZUEV chemistry is published in
reports). Comparison with published values:

| Quantity | Simulated | Published | Note |
|---|---|---|---|
| Greimpersdorf outlet, total N, mean 2015-2019 | 3.2 mg NO3/L (0.73 mg N/L) | Ybbs at Amstetten 8.28 mg NO3/L (winter 9.02, max 21.7), BML Nitratbericht 2024 | station 20 km below the outlet, in the intensively farmed Mostviertel, where WorldCover shows more cropland than in the catchment above; factor 2.6 low, as expected for the upstream point |
| Opponitz outlet, mean 2000-2023 | 1.8 mg NO3/L | no station value retrieved | Alpine karst rivers typically 1 to 3 mg/L (magnitude only) |
| Karst store nitrate, area weighted | 1.0 to 1.4 mg NO3/L | southern Flysch zone groundwater body 0.8 mg/L; karst springs typically 1 to 4 mg/L | magnitude |
| Aquifer cells (Greimpersdorf, area weighted over non-karst area) | 6.6 mg NO3/L | Ybbstal / Ybbser Scheibe 26.9 mg/L (valley fill below the catchment) | magnitude, lower than a lowland aquifer as there is almost no cropland |
| Dissolved solids at the outlet | 194 mg/L (Opponitz) | spring conductivity 292 uS/cm times 0.65 = 190 mg/L | recharge TDS is derived from the same springs, so this is not independent; road salt adds 130 to 230 t per year |
| Domestic load share of N at the outlet (Opponitz) | 7 % (14 to 19 t N/yr of 250), groundwater (leaching) 83 %, surface delivery 10 % | none | assumption-dependent |

Annual budget, Opponitz network 2015: domestic N 15.4 t, domestic P 1.7 t, diffuse surface N 23 t,
groundwater N 182 t (deposition leaching dominates, 12 kg N/ha/yr), outlet N 216 t, outlet P 3.8 t.
Faecal coliforms at the outlet 72 (Opponitz) and 400 (Greimpersdorf) per 100 mL on average, TP 9.5 and
17 ug/L (no observations compared).

**Drinking-water chain** (Greimpersdorf, demand year 2023, 38 nodes, last season 2023 SON): 6119
cases, treatment cost 13.5 thousand USD, worst tap nitrate 31.8 mg NO3/L (below 50), no day failing
the microbial guideline after UV or chlorination of spring and river water; Opponitz: 630 cases,
worst nitrate 4.6 mg/L. These are model outputs without a reference (the baseline incidence is a
placeholder), shown to demonstrate the chain.

Tests: conservation (lake budgets for BOD, FC, TDS, N, P; groundwater N budget closing leaching,
river mass, denitrification and storage change; TDS through the basin with a lake), analytical
(lake retention equals 1 / (1 + 1/sqrt(tau)) of Vollenweider; conservative lake steady state;
spun-up store in steady state), behaviour (road salt only below the threshold, treatment level
lowers loads, bypass raises FC, nitrate delay of 2 years then fall after 80, heavy rain degrades
spring water and raises cases, high nitrate fails the guideline, mixing by allocation share).

## 2026-11-23: Oetztaler Ache at Tumpen, glacier physics (outlines, firn, WGMS) and the final parameters

Task: close the validation gap of the glacier fix (balance 35 to 55 % short) with published physics, then make the
pipeline reproduce the final parameters. Order of evidence: first what the comparison measured, then the physics.

### What the gap was

1. **The comparison, not only the model.** The modelled balance was the area-weighted mean of all 176 glaciers
   of the catchment, the observed series are two single glaciers. The two lie close together in unit 22 but the
   model gives them very different balances (own elevation range, own tongue): with the old final parameters and
   the outlines of the measured glaciers, Vernagtferner (VF, outline 2133 of GI 1) is +252 mm w.e. per year in
   the calibration years and Hintereisferner (HEF, 2125) -593, against -149 and -380 observed, while the basin mean is
   -99 / -143. The glacier layer now closes every outline on its own (`Glacier::end_of_year`, delta-h function and
   size class per outline, `Retreat::DeltaHBySize`) and reports the balance per outline; `--balance-outlines
   vernagtferner-balance=2133,hintereisferner-balance=2125` compares each series with its own glacier. The
   identifiers were checked against the inventory (GI 1: 2125 Hintereis Ferner, 2133 Vernagt Ferner, areas 9.6 km2 each).
2. **The validation series ended early.** The PANGAEA series stop in 2014 (VF) and 2011 (HEF), so the "validation"
   mean (-671 / -980) covered 22 and 19 years, while discharge is validated to 2023. WGMS Fluctuations of Glaciers
   (doi:10.5904/wgms-fog-2026-02-10, "Open access under the requirement of correct citation", wgms.ch 2026-11,
   `pipeline/wgms_balance.py`) is the same record to 2025: over the common years the mean difference to PANGAEA is 0
   (VF) and 13 mm w.e. (HEF), the calibration means are identical (-149, -380). Over the 31 validation years the
   observed means are -875 (VF) and -1137 (HEF): the old "gap" was partly a shorter, less negative observation window.
3. **At-bound parameters.** `glacier_precip_gradient` at its upper bound 0.001 and `degree_day_factor` at 5 were
   compensation for point 1 (and for the missing precipitation of the earlier fix): with outline comparison the
   gradient is 0.0003 and the land factor 3.1, inside their ranges. In the final fit none of the glacier parameters is at a bound
   (ice factor 6.8, snow factor 3.7, gradient 0.0003). Left at the bound of the land column: `snow_correction` 1.49 of
   [0.9, 1.5], see open issues.

### Physics tested (glacier-only fits, no discharge)

Objective `balance-var` alone (balance, correlation and variability of both series over 1963-1992), 1000 to 1200
DDS runs, seed 1, forcing package with Hargreaves PET (`--pet hargreaves --from-year 1961`; identical to the SPARTACUS
run of the glacier fix, checked), start geometry GI 1, outline comparison. Observed: VF -149 / -875, HEF -380 / -1137
(calibration 1963-1992 / validation 1993-2023, WGMS). Modelled, mm w.e. per year:

| Glacier model | Ice factor (mm K-1 day-1; radiation: temperature factor + shortwave factor) | VF cal. / val. | HEF cal. / val. | Val. error VF / HEF (loss against observed loss) |
| --- | --- | --- | --- | --- |
| Old fit (`params-c2`, basin-mean calibration), evaluated per outline | 7.2 | +252 / -452 | -593 / -791 | -48 % / -30 % |
| A temperature index, no firn | 4.9 | -150 / -695 | -519 / -783 | -21 % / -31 % |
| B radiation model (Pellicciotti 2005 eq. 3 with ERA5-Land shortwave, fixed ice albedo) | 2.9 + 3.2 SRF | -155 / -899 | -659 / -923 | +3 % / -19 % |
| C temperature index with firn surface type | 8.4 | -146 / -900 | -680 / -951 | +3 % / -16 % |
| D radiation model with firn surface type and firn albedo | 2.3 + 3.3 SRF | -157 / -910 | -658 / -946 | +4 % / -17 % |

Fixed-parameter ablations (parameters of C, only the named setting changed; val. VF / HEF):
firn off -913 / -952, firn on -900 / -951 (parameters of A: -695 / -783 off, -693 / -783 on): the surface type
feedback moves the balance by at most 20 mm w.e. per year. Glacier snowpack liquid holding 0 / 0.05 / 0.10 and
refreezing factor 0 / 0.05 / 0.20 (the temperature-index refreezing of the snow layer): calibration VF -191 / -146 / -128 and
-85, validation VF -930 / -900 / -893 and -868, i.e. 30 to 60 mm per year, and the effect shrinks under warming only slightly
(calibration +61, validation +32 mm for the largest factor). Refreezing is a small term here, as in GloGEM (3.6 % of the global budget,
Huss and Hock 2015).

Reading. (i) The physics variants differ less than the fits of one variant differ: A and C have the same structure
(firn changes 20 mm) but ice factors of 4.9 and 8.4, and the validation balance differs by 200 mm. The calibration-period
balance does not identify the ice factor (ridge between ice factor, snow factor and `snow_correction`); the sensitivity to
the later warming follows from it. An ice factor in the published range (5 to 10, Hock 2003; here 6.8 to 8.4) reproduces
the stronger loss after 1993 without further physics. (ii) The radiation model gets the same validation balance
as the temperature index with an ice factor of 8; the shortwave brightening in ERA5-Land adds no skill that a
sufficiently high ice factor does not already give, so the temperature-index model (also the one the game
runs, `use_weather = false`) is kept. (iii) Decadal VF balance, observed / modelled in the final run: 1963-72
+119 / -80, 1973-82 -8 / +19, 1983-92 -504 / -361, 1993-2002 -469 / -360, 2003-11 -928 / -986: the trend is reproduced
(model change -906, observed -1047). HEF: -188 / -866, -193 / -465, -759 / -754, -708 / -571, -1269 / -1092:
the early HEF decades are 300 to 700 mm too negative (a tongue that is too strong in the 1960s and 1970s; the observed
HEF and VF differ by 230 mm, the model by 400 to 800), the trend is too weak (-226 modelled, -1081 observed).

Not implemented: ice albedo decay with exposure or darkening (Brock et al. 2000, J. Glaciol. 46(155), 675-688; Oerlemans et
al. 2009; Naegeli and Huss 2017, Ann. Glaciol. 58(75pt2), 119-129) because no albedo series is in the repo and the
parameterisations are site fits (the equations could not be checked against the papers in this session);
heat-conduction refreezing (Huss and Hock 2015, eqs. 4 and 5) because the refreezing the layer has is a small term
(above). Added from published equations: Huss and Hock 2015 section 3.1.4 (surface type, firn factor = mean of snow and ice
factors, eq. 3), Oerlemans and Knap 1998 albedos (firn 0.53, ice 0.34), delta-h size classes per outline (Huss et al. 2010).
Details in `docs/modules/snow-glacier.md`.

### Final calibration (pipeline)

`regions/austria/catchments/oetztaler-ache-tumpen.toml`: forcing package rebuilt without NaN (`forcing.json` carries
`"aggregation": "skip-missing-cells"`, older packages are rebuilt by the pipeline), `pet = "hargreaves"`, `start_year = 1961`,
`glacier_model = "degree-day"`, `glacier_firn = true`, start geometry GI 1, WGMS series with their outlines,
objective `kge-logkge-mam7-balance-var`, 1500 DDS runs, calibration 1963-1992, validation 1993-2023. The results below are
evaluations of the stored parameter file (`units-200/params-basin-karst-glacier.txt`, four decimals).

| Run | Cal. KGE | Val. KGE | Val. NSE | Val. NSE(log) | Jul-Sep val. KGE | MAM7 val. (obs 3.78) | VF cal. / val. | HEF cal. / val. | Area 1998 / 2006 / 2015, km2 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Glacier fix (final), old forcing set-up, basin-mean balance | 0.942 | 0.874 | 0.864 | 0.916 | 0.828 | 2.87 | -149 / -425 | -190 / -443 | 117 / 109 / 98 |
| Seed 1 (in-run values) | 0.892 | 0.898 | 0.835 | 0.895 | 0.729 | 4.68 | -149 / -784 | -666 / -914 | n/a |
| **Seed 2 (final)** | 0.922 | 0.927 | 0.868 | 0.932 | 0.822 | 4.24 | -145 / -843 | -695 / -940 | 97 / 86 / 74 |
| Observed | | | | | | 3.78 | -149 / -875 | -380 / -1137 | 114 / 102 / 82 |

Balances in mm w.e. per year against the WGMS series (the first row against the shorter PANGAEA series, observed
-671 / -980; with the new comparison its parameters give -452 / -791).

Goal check. Validation balance within 20 % of the observed: VF -4 %, HEF -17 % (yes). Validation KGE 0.927 (at least 0.85, yes;
NSE(log) 0.932). MAM7 4.24 against 3.78 m3/s: +12 % (before 2.87, -24 %); the seed-1 optimum has +24 %. Not reached:
the HEF balance in the calibration years (-695 against -380) and the modelled area, which now retreats too fast before 1998 (97
against 114 km2, loss 1969-1998 30 against 20 km2; the run starts in 1961 on the 1969 outline) and too slowly after
2006 (-12 against -20 km2 between 2006 and 2015). Seeds 1 and 2 reach different optima (cal. objective: KGE 0.892 against 0.922,
val. MAM7 4.68 against 4.24; both ice factors 5.1 and 6.8); the seed with the better calibration-period fit is kept, the
spread between seeds is a measure of the uncertainty of the discharge-related parameters.

Parameters at a bound (final): `snow_correction` 1.49 of [0.9, 1.5], `field_capacity` 55.9 of [50, 600], `beta` 19.99 of [0, 20],
`upper_threshold` 98.2 of [1, 100], `conduit_fraction` 0.008 of [0, 1], `matrix_k_days` 26.4 of [10, 1000]. None of the glacier
parameters. `snow_correction` at the bound has the same cause in every fit of this catchment: snowfall at glacier elevation is
under-recorded by the forcing (SPARTACUS, and the 1.5 bound of `land::PARAM_BOUNDS`, which is shared by all catchments and was not
changed). The precipitation gradient of the glacier layer cannot replace it for the land above the mean unit elevation.

Outputs: `units-200/params-basin-karst-glacier.txt` (final parameters, reproduced exactly by `build_region.py ... --steps calibrate`, seed 2, 1500 runs), `units-200/simulated-glacier.csv`,
`units-200/forcing` and `units-40/forcing` (NaN-free), `glaciers/inventory-<year>/`, `glaciers/validation/*-balance.csv` (WGMS; the PANGAEA copies are `*-balance-pangaea.csv`).

Open issues. (1) HEF in the early decades and the contrast between VF and HEF (a single unit-mean climate for both; a
glacier-specific accumulation or the measured area history are not modelled). (2) Area history (retreat too fast before 1998, too slow
afterwards): the thickness of the tongue comes from volume-area scaling, Farinotti et al. (2019) thickness is non-commercial and
only usable offline. (3) The valley-scale snow undercatch above the glaciers (bound of `snow_correction`). (4) The two DDS seeds differ
in discharge skill: one calibration is not a distribution. (5) `frontend/check.sh`: build, import and parse pass; the smoke
steps fail because `data/export/ybbs-opponitz/climate/scenario.csv` is missing in the shared data folder (stale export of
another work stream), not because of the glacier code.

## 2026-11-23: Oetztaler Ache at Tumpen, glacier fix (missing precipitation in border units)

Problem: the coupled model matched the Vernagtferner balance in calibration (-149 mm w.e. per year) but not in
validation (-182 against -671), validation MAM7 was 2.12 against 3.78 m3/s, and the ice degree-day factor and
`rain_correction` sat at their bounds. Hypotheses, tested in this order of evidence:

1. **Cause found: nine of 30 units had zero precipitation on every day** (`forcing::aggregate`, 65 of 134 km2 of the
   glacier area, mostly the high units along the border). SPARTACUS covers Austria only; 523 of its 2964 cells in the
   export are NaN in precipitation, and 1 to 21 % of the cells of those units lie on them. The weighted mean became
   NaN for the whole unit and every model reads NaN precipitation as 0 (`precipitation.max(0.0)`). Half of the ice
   therefore got no snowfall, and the calibration compensated: low ice melt factor, `rain_correction` and
   `snow_correction` at the bounds, glacier precipitation gradient at its bound. The forcing package built from the
   same data had NaN precipitation in the same units. Fix (Rust, test `aggregate_skips_missing_cells_and_renormalises`):
   missing forcing cells are skipped and the weights renormalised; a unit without any valid cell is now an error in
   `basin` and `forcing` instead of silent zero precipitation. With the old parameters and the fix the glaciers gain
   mass (+425 mm w.e. per year) and discharge is 23 % too high: the old fit hid the bug.
2. Start geometry (contributing). The run starts in 1961 but the RGI 7.0 outlines are from about 2000: 98.6 km2 against
   133.9 km2 in the 1969 inventory (GI 1), 113.7 (GI 2, 1998), 101.6 (GI 3, 2006), 81.5 (GI 4, 2015), all inside the
   catchment. Starting from GI 1 (`[calibration] glacier_start_inventory`) removes the early too-small ice. Modelled
   area in 1998/2006/2015 (km2): RGI start 85/79/72; GI 1 start 117/109/98 (inventories 114/102/82, so the retreat after
   2006 is still too slow, in line with the missing mass loss).
3. Calibration objective (contributing). The balance term (bias plus correlation) lets a model with half of the
   observed climate sensitivity score as well as a right one. The objective `...-balance-var` adds the variability
   ratio of the KGE and takes several series (`--glacier-balance A.csv,B.csv`, mean of the terms), here Vernagtferner
   and Hintereisferner. `--balance-years` can set other years for the term. In a balance-only fit (no discharge)
   before the fix, ice factor 7.1 and snow factor 5.8 appeared with the precipitation gradient, `snow_correction` and
   `t_rain` at their bounds: still a precipitation shortage, the symptom of cause 1.
4. Forcing temperature trend: rejected. Glacier-weighted unit mean temperature, 1961-1990 to 1991-2023: SPARTACUS
   +1.38 K (July-September +1.4, June-August +1.8), ERA5-Land +1.24 (+1.7 June-August). The warming at glacier
   elevations is reproduced; absolute levels differ by 1.3 K (grid elevation), not used.
5. Radiation melt (not adopted): the Pellicciotti model with the Penman-Monteith package needs the corrected package
   and a recalibration; the degree-day model is sufficient once cause 1 is removed. The temperature-index sensitivity
   after the fix is about right (ice factor 4.4 to 7.2, in the published 5 to 10 range when both glaciers are used).
   Not tested: albedo feedback, darkening, separate snow and ice refreezing.

Results, 1500 DDS runs each (seed 1), objective base `kge-logkge-mam7`, calibration 1963-1992, validation 1993-2023,
Vernagtferner (VF) and Hintereisferner (HEF) balance in mm w.e. per year (observed: VF -149 / -671, HEF -382 / -980):

| Set-up | Cal. KGE | Val. KGE | Val. NSE | Val. NSE(log) | Jul-Sep cal. KGE | Jul-Sep val. KGE | Jul-Sep val. NSE | MAM7 val. (obs 3.78) | VF cal./val. | HEF cal./val. | Ice DDF |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Before (missing precipitation, RGI start, VF) | 0.942 | 0.928 | 0.864 | 0.870 | 0.849 | 0.788 | 0.571 | 2.12 | -149 / -182 | -170 / -193 | 3.0 (bound) |
| Precipitation fix, RGI start, VF | 0.920 | 0.875 | 0.850 | 0.928 | 0.811 | 0.811 | 0.640 | 3.18 | -149 / -468 | -186 / -480 | 6.3 |
| + GI 1 (1969) start | 0.926 | 0.844 | 0.831 | 0.934 | 0.815 | 0.789 | 0.571 | 3.65 | -151 / -441 | -175 / -447 | 4.4 |
| + VF and HEF, variability term (final) | 0.942 | 0.874 | 0.864 | 0.916 | 0.871 | 0.828 | 0.655 | 2.87 | -149 / -425 | -190 / -443 | 7.2 |
| Final set-up with Penman-Monteith package | 0.887 | 0.852 | 0.764 | 0.908 | 0.732 | 0.732 | 0.442 | 3.42 | -150 / -475 | -191 / -488 | 6.6 |

Findings.
- The fix lifts validation MAM7 from 2.12 to 2.9-3.7 m3/s (observed 3.78), the validation balance from -182 to
  -425/-475 (observed -671) and removes the bounds on `rain_correction` (1.20 to 1.22 now, was 1.30). The decadal trend
  of the balance is now present (final run, Vernagtferner decade means: 1990s -323, 2000s -611, 2010s -672; observed -641, -749, -672).
- Discharge skill drops slightly in validation KGE (0.93 to 0.85-0.88: alpha 1.10, summer discharge about 10 % too
  high) and rises in NSE(log) (0.87 to 0.92-0.93). The earlier values were obtained with a forcing that was wrong in
  nine units and are not comparable; the new ones are the honest baseline.
- Penman-Monteith with ERA5-Land radiation is worse here than Hargreaves on SPARTACUS (Jul-Sep validation NSE 0.44 against
  0.66), with several parameters at bounds (`velocity_ms`, `conduit_k_days`, `field_capacity`); not investigated further.
- Open: the validation balance is still 35 to 55 % short of the observed loss (VF -425 against -671, HEF -443
  against -980); the modelled area after 2006 retreats too slowly (98 against 82 km2 in 2015). The basin mean over
  all glaciers is compared with two single glaciers, HEF loses more than the Ötztal average. Candidates: albedo and
  darkening feedback, separate refreezing, delta-h class per unit. `glacier_precip_gradient` and `degree_day_factor` sit
  at bounds in the final run (0.001, 5).
- Outputs: `data/processed/oetztaler-ache-tumpen/glacierfix/` (parameter files `params-c0..c3.txt`, logs, series).

## 2026-11-23: Oetztaler Ache at Tumpen with glaciers and a glacier balance objective (superseded: forcing bug, see above)

Catchment 893 km2 (30 units of 200 m grid, SPARTACUS forcing 1961-2023, aquifer with karst), RGI 7.0
glaciers (degree-day glacier model, `--glacier-model degree-day`), Vernagtferner annual balance 1965-2014
as the balance series, 3000 DDS runs (seed 1), calibration 1963-1992, validation 1993-2023. Objective
base `kge-logkge-mam7` in all rows; the suffix `-balance` adds the glacier term (docs/modules/snow-glacier.md,
"Calibration with glaciers"). Runs on one seed: differences of a few hundredths are within the
spread between seeds and are not claimed.

| Set-up | Cal. KGE | Val. KGE | Val. NSE | Val. NSE(log) | Jul-Sep cal. KGE | Jul-Sep val. KGE | Jul-Sep val. NSE | MAM7 cal. | MAM7 val. | Balance cal. | Balance val. |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| No glaciers | 0.906 | 0.881 | 0.772 | 0.819 | 0.749 | 0.628 | 0.180 | 3.35 | 1.74 | n/a | n/a |
| Glaciers, no balance term | 0.949 | 0.888 | 0.878 | 0.829 | 0.863 | 0.789 | 0.592 | 3.35 | 1.61 | -868 | -894 |
| Glaciers, balance term (final) | 0.942 | 0.928 | 0.864 | 0.870 | 0.849 | 0.788 | 0.571 | 3.35 | 2.12 | -149 | -182 |
| Glaciers, balance term, snow factor of the land column | 0.876 | 0.875 | 0.752 | 0.899 | 0.731 | 0.619 | 0.197 | 3.35 | 3.52 | -149 | -74 |

MAM7 in m3/s (observed 3.35 in calibration, 3.78 in validation); balance in mm w.e. per year (observed
-149 in calibration, -671 in validation).

Findings.
- Glaciers lift the summer discharge most: July-September validation KGE 0.63 to 0.79 and NSE 0.18 to
  0.57. The all-year KGE gain is small. The comparison is influenced by parameters of the no-glacier
  run that sit at bounds (snow and rain correction), which compensate for the missing glacier water.
- Without the balance term the fit to discharge hides a wrong glacier: -868 mm w.e. per year against
  -149 observed. With it the calibration-period balance is matched and the discharge skill is the same.
- The snow degree-day factor of its own (commit 9181a21) is justified: with the land column's factor
  the July-September validation KGE falls from 0.79 to 0.62 and the validation NSE from 0.86 to 0.75.
- Limits. Validation balance is -182 against -671 mm w.e.: the model does not reproduce the stronger
  mass loss after 1993. Validation MAM7 is still 44 % low (2.12 against 3.78 m3/s) while the
  calibration value is matched. Parameters at a bound in the final run: `ice_degree_day_factor` at its
  lower bound 3.0 (equal to the snow factor 3.09, physically ice should melt faster: published
  ice factors are 5 to 10, Hock 2003), `rain_correction` at its upper bound 1.3, `lp_ratio` at 1,
  `k0` at 2, `field_capacity` and `percolation` at lower bounds. So the discharge and balance are
  fitted partly through compensation by the precipitation correction; the ice melt factor is not
  identified by these data. Without the balance term `glacier_snow_degree_day_factor` (5.98 of 6) and
  `glacier_precip_gradient` (0.001 of 0.001) sit at their upper bounds, the previous 1500-run
  result (snow factor 5.84, gradient 0.0010) was the same.
## 2026-11-23: GLHYMPS 2.0 as aquifer source (Ybbs at Greimpersdorf)

Same set-up as the drought fix below, but the spatial aquifer pattern comes from GLHYMPS 2.0
(permeability converted to conductivity per cell, porosity as specific-yield pattern;
`--aquifer-raster`) instead of the Austrian lithology table; 3000 DDS runs:

| Aquifer source | Cal. KGE | Val. KGE | Val. NSE | Val. NSE(log) | MAM7 val. sim/obs |
|---|---|---|---|---|---|
| Lithology table (Austria) | 0.854 | 0.887 | 0.77 | 0.76 | 9.05 / 9.65 |
| GLHYMPS 2.0 (global) | 0.853 | 0.887 | 0.77 | 0.76 | 8.89 / 9.65 |

The global dataset is as good as the regional table here, so regions without a national
geology table can start from GLHYMPS (`aquifer = "glhymps"` in the country file).

## 2026-11-23: Ybbs at Opponitz with the drought objective and the aquifer table

Rebuilt and recalibrated with `pipeline/build_region.py --steps calibrate,display` (5 km
units, aquifer with lithology pattern, karst, Penman-Monteith from 1950, degree-day snow,
objective KGE + KGE(log) + MAM7, 3000 DDS runs):

| Period | KGE | NSE | NSE(log) | MAM7 sim/obs |
|---|---|---|---|---|
| Calibration 1963-1992 | 0.823 | 0.70 | 0.71 | 5.60 / 5.60 |
| Validation 1993-2023 | 0.852 | 0.73 | 0.70 | 6.09 / 6.03 |

Best validation so far for this gauge (before 0.839); drought low flows within 1 %.
Springs 0.69 and 0.67. The game package in data/export/ybbs-opponitz uses these
parameters.

## 2026-11-23: drought low flows fixed (Ybbs at Greimpersdorf)

Two changes against the too-low drought flows:

1. Geology: polygons without lithology (a third of the catchment: Quaternary alluvium,
   Molasse, Flysch) now keep their legend class, and `regions/austria/lithology_aquifer.csv`
   gives every class a conductivity and specific yield (textbook midpoints, estimated);
   `build_aquifer_spatial` keeps that pattern and calibrates one level.
2. Objective `kge-logkge-mam7`: mean of KGE, KGE(log) and 1 - |MAM7 sim/obs - 1|.

| Set-up | Val. KGE | Val. NSE | Val. NSE(log) | MAM7 cal. sim/obs | MAM7 val. sim/obs |
|---|---|---|---|---|---|
| Uniform aquifer, KGE + KGE(log) | 0.890 | 0.78 | 0.75 | 7.84 / 9.28 | 7.35 / 9.65 |
| Spatial aquifer, KGE + KGE(log) | 0.892 | 0.78 | 0.76 | 7.88 / 9.28 | 7.41 / 9.65 |
| Spatial aquifer, KGE + KGE(log) + MAM7 | 0.887 | 0.77 | 0.76 | 9.28 / 9.28 | 9.05 / 9.65 |

The spatial aquifer alone does not raise the drought flows; the objective does, at a cost
of 0.005 KGE: the calibration moves to a slow karst matrix (660 days instead of 92) and a
longer aquifer drain time (111 days). Validation MAM7 is now 6 % low instead of 24 %.
Springs: 0.68 and 0.68. The catchment configurations now use this objective and the
aquifer table.

## 2026-11-23: why the snow layer scored below the degree-day routine (Ybbs at Opponitz)

Question: with calibrated melt factors the snow layer (Pellicciotti, KGE 0.775 calibration,
0.804 validation) stayed clearly below the degree-day routine (0.834 / 0.839) although it has
more free parameters. Same set-up as below (units-200, aquifer, karst, objective KGE +
KGE(log), 5000 DDS runs, runs in `data/processed/ybbs-opponitz/snowdiag/`).

Findings, ranked by effect:

1. **Bug: the calibrated melt factors were never used.** `simulate_basin` built the snow layer
   from the undecoded base parameters; `decode_snow` was called only for the spring series.
   All earlier `--snow` calibrations therefore simulated the published hourly constants
   converted to daily units (Pellicciotti TF 1.2, SRF 2.6, TT 1 C) while DDS moved only the
   land parameters; the "calibrated" melt factors in `params-basin-karst-snow.txt` were
   random-walk values that influenced only the spring comparison. Fixed (test:
   `snow_melt_parameters_in_the_vector_reach_the_simulation`). This explains the whole gap
   to the degree-day run and also the earlier statement that the radiation models "need
   calibrated melt factors": they were calibrated only on paper.
2. **Bug: precipitation correction before the partition.** The layer multiplied precipitation by
   a rain-fraction-weighted correction and then split the result into rain and snow again,
   so the rain fraction entered twice inside the transition band (-3 to 1.9 C). `SnowParams`
   now has `rain_correction` and `snow_correction`, applied after the partition (as in the
   land routine); `Basin::with_snow` copies them with the thresholds. Effect on its own is
   small; it is needed for the equivalence below.
3. **Liquid holding and refreezing are not neutral.** The layer defaults to holding 5 % of the
   solid water and refreeze factor 0.05, uncalibrated. Degree-day melt in the layer
   (`--snow degree-day-layer`, factor and threshold from the land vector) with holding and
   refreezing zero reproduces the land routine exactly (calibration KGE 0.834, validation
   0.838, identical to the land path; basin test
   `degree_day_snow_layer_reproduces_the_land_routine`). With the defaults, the same
   parameters score 0.826 / 0.827 and, recalibrated, 0.828 / 0.836: holding costs about 0.007
   calibration KGE and 0.025 NSE(log). A daily lumped model with a soil store does not
   benefit from a pack holding water.
4. **The data do not support a radiation term here.** After the fix and with holding and
   refreezing off, the calibrated Pellicciotti shortwave factor is 0.002 to 0.005 mm per MJ
   (published daily conversion 2.6, bound 0 to 4), the Hock radiation factor 0.0002 (bound
   0 to 0.05), threshold 0.01 to 0.03 C: the optimum is temperature-index melt with
   TF 1.7 mm per K and day (land degree-day factor 1.87, threshold 0.35). Parameters are
   interior, not at bounds; more DDS evaluations do not change this (15,000 runs: degree-day
   0.836 / 0.832, Pellicciotti 0.837 / 0.829 calibration / validation KGE). Plausible
   reasons: units are 20 to 30 km2 at one mean elevation with ERA5-Land radiation (9 km, no
   slope, aspect, shading or forest canopy; terrain factor 1), and daily discharge of a
   karst catchment smooths melt timing.
5. **Energy balance has too much melt and sublimation.** Uncalibrated, it melts early (March
   melt 133 mm versus 99 mm for degree-day, May 18 versus 45 mm; discharge bias May -26 %,
   January -11 %), sublimates about 34 mm per year (ET 635 versus 601 mm) and scored 0.798 /
   0.832 (calibration / validation KGE). With roughness length and fresh and aged albedo
   calibrated (`snow_roughness_m`, `snow_albedo_fresh`, `snow_albedo_aged`; new) it reaches
   0.828 / 0.839; the optimum wants an almost constant albedo of 0.82 to 0.85 (aged albedo at
   the upper bound 0.85), roughness 3.8 mm: it suppresses shortwave and turbulent melt, i.e.
   the same message as 4.
6. **No error in forcing or units.** ERA5-Land radiation is in MJ m-2 day-1 (mean 11.9, April to
   August 16.5 to 19.4), vapour pressure kPa, wind 1.3 m s-1, pressure from elevation, day
   of year and latitude per unit correct; temperature is the mean of tmin and tmax on both
   paths. Calibration setup: the land degree-day factor and threshold stay in the DDS vector
   on the snow path and are searched without effect (two wasted dimensions of 22 to 25).

Results, calibration 1963-1992 / validation 1993-2023 (KGE / NSE / NSE(log)); springs are the
normalised KGE of Reithbachquelle / Steinbachquelle:

| Snow model | Calibration | Validation | Springs |
|---|---|---|---|
| Degree-day, land routine | 0.835 / 0.70 / 0.73 | 0.836 / 0.72 / 0.71 | 0.71 / 0.67 |
| Degree-day layer, holding 0.05, refreezing 0.05 | 0.828 / 0.69 / 0.71 | 0.836 / 0.71 / 0.70 | 0.67 / 0.67 |
| Pellicciotti, holding 0.05, refreezing 0.05 | 0.827 / 0.69 / 0.70 | 0.833 / 0.71 / 0.69 | 0.71 / 0.66 |
| Pellicciotti, no holding or refreezing | 0.838 / 0.69 / 0.73 | 0.818 / 0.70 / 0.70 | 0.65 / 0.69 |
| Pellicciotti, no holding, 15,000 runs | 0.837 / 0.70 / 0.73 | 0.829 / 0.71 / 0.71 | 0.68 / 0.68 |
| Hock, no holding or refreezing | 0.837 / 0.69 / 0.72 | 0.829 / 0.71 / 0.71 | 0.66 / 0.69 |
| Energy balance, uncalibrated, holding 0.05 | 0.798 / 0.61 / 0.61 | 0.832 / 0.69 / 0.63 | 0.69 / 0.62 |
| Energy balance, calibrated albedo and roughness, no holding | 0.828 / 0.66 / 0.68 | 0.839 / 0.71 / 0.67 | 0.70 / 0.63 |

Seasonal bias of mean discharge, 1963-2023 (degree-day / Pellicciotti without holding):
March +10.8 / +8.8 %, April +5.7 / +3.6 %, May -12.6 / -13.0 %, September to November
+17 to +25 / +16 to +23 %: the May deficit and the autumn excess are common to every melt
model and come from the groundwater and soil side, not from snow.

Conclusion: with the bugs fixed, the radiation-aware snow layer matches the degree-day
routine in calibration and is about 0.01 below it in validation for Pellicciotti and Hock
(0.818 to 0.829 versus 0.836; the extra radiation term fits noise), and the calibrated energy
balance equals it in KGE (0.839) with lower NSE(log). Nothing in this catchment favours the
radiation models, so the land degree-day routine stays the default. Use the snow layer when a
process the degree-day routine lacks is needed (sublimation, albedo, climate-change
response to radiation) and then with `--snow-holding 0 --snow-refreeze 0` until those two are
calibrated or justified. Radiation melt needs slope, aspect and canopy corrections of the
forcing before it can pay off. New CLI options: `--snow degree-day-layer`, `--snow-holding`,
`--snow-refreeze`, `--water-series FILE` (basin-mean snow, rain, snowfall, melt, ET and runoff
per day).

## 2026-11-23: water use and drought low flows (Ybbs at Greimpersdorf)

Population 2023 (71,174 people, GHS-POP scaled to Statistik Austria municipal totals) and
the Austrian water-use parameters (`regions/austria/water_use.toml`) give a demand of
12,875 m3/day at the points of use and 14,833 m3/day of withdrawals including network
losses, supplied from springs, then wells, then rivers, without shortage. Effect at the
outlet, 1979-2023: mean 31.36 m3/s instead of 31.40, lowest 7-day mean 3.90 instead of
3.92 m3/s.

Open issue: drought low flows are too low. Lowest 7-day means, observed versus simulated:
2003 6.7 / 4.6, 2015 7.4 / 4.7, 2018 6.5 / 4.4 m3/s; over 1979-2023 6.3 / 3.9 m3/s. The
5 % exceedance flow is close (9.3 / 8.5 m3/s). The slow groundwater of the valley gravels
is the likely missing store; spatial aquifer properties (GLHYMPS) are the next step.

## 2026-11-23: second catchment (Ybbs at Greimpersdorf) and snow models

Ybbs at Greimpersdorf (eHYD 207688, 1117 km2), built from
`regions/austria/catchments/ybbs-greimpersdorf.toml` with `pipeline/build_region.py`:
5 km units, aquifer, karst (65.6 % carbonate by area), Penman-Monteith forcing package from
1950, objective KGE + KGE(log), 3000 DDS runs (200 s). The record starts in 1977.

| Period | KGE | NSE | NSE(log) | KGE(log) |
|---|---|---|---|---|
| Calibration 1979-2000 | 0.86 | 0.75 | 0.78 | 0.89 |
| Validation 2001-2023 | 0.89 | 0.78 | 0.76 | 0.87 |

Springs (independent): Reithbachquelle 0.65, Steinbachquelle 0.69 (normalised KGE). The
set-up carries over from the karst headwater to the larger mixed catchment without changes
to the code.

Snow layer on Opponitz, published Pellicciotti et al. (2005) constants (hourly values
converted to daily, snow parameters not calibrated), land and karst parameters
recalibrated: validation KGE 0.82, NSE 0.68, NSE(log) 0.65; worse than the calibrated
degree-day snow (0.84 / 0.72 / 0.71). The radiation-aware models need their melt factors
calibrated for daily steps before they can replace the degree-day routine.

## 2026-11-23: combined objective for low flows

Same set-up as below (5 km, aquifer, karst, Penman-Monteith from 1950), calibrated on the
mean of KGE(Q) and KGE(log Q) instead of KGE(Q):

| Objective | Val. KGE | Val. NSE | Val. NSE(log) | Springs KGE |
|---|---|---|---|---|
| KGE | 0.836 | 0.72 | 0.52 | 0.65 / 0.71 |
| KGE + KGE(log) | 0.839 | 0.72 | 0.71 | 0.71 / 0.67 |

Low flows improve strongly without losing the flood fit. Use `--objective kge-logkge`.

## 2026-11-23: forcing package in Rust, Penman-Monteith per unit

`upstream-cli forcing` builds the daily forcing per unit in Rust: SPARTACUS precipitation
and temperature from 1961, ERA5-Land scaled per unit and month (overlap 1961-1990) before,
ERA5-Land vapour pressure, radiation and wind throughout. Independent check 1991-2020,
catchment mean: precipitation bias -3.7 %, daily r 0.76, 30-day r 0.92, t_max bias 0.00 C
(same as the earlier Python merge per band).

5 km units with aquifer and karst, 3000 DDS runs (227 s), simulation from 1950-01-02:

| PET and forcing | Cal. KGE / NSE / NSE(log) | Val. KGE / NSE / NSE(log) | Springs KGE |
|---|---|---|---|
| Hargreaves, SPARTACUS from 1961 | 0.85 / 0.70 / 0.59 | 0.78 / 0.68 / 0.60 | 0.67 / 0.71 |
| Penman-Monteith per unit, package from 1950 | 0.85 / 0.70 / 0.45 | 0.81 / 0.71 / 0.50 | 0.65 / 0.72 |

Penman-Monteith improves the validation KGE (0.81 versus 0.78) and keeps the springs, but
low flows get worse (NSE of log flow 0.50 versus 0.60): the calibration moved to a fast
matrix (50 days instead of 931) and a large field capacity (542 mm). Calibrating on KGE
alone underweights low flows; a combined objective (KGE plus KGE of log flow) is the next
check. Rain and snow correction 1.13 and 1.29.

## 2026-11-23: karst and springs

5 km units with aquifer and karst. Karst share per unit from the GeoSphere Austria
geological base map 1:500,000 and `regions/austria/lithology_karst.csv`: the upper Ybbs is
98.9 % carbonate rock. Calibration on river discharge only (3000 DDS runs, 166 s); the two
karst springs inside the catchment (eHYD Reithbachquelle 395590, 1996-2022, and
Steinbachquelle 395608, 1999-2022) are an independent check. Spring series are compared
after dividing by their means, because the springs' catchment areas are unknown.

| Karst input | River cal. KGE | River val. KGE | Reithbach KGE (r) | Steinbach KGE (r) |
|---|---|---|---|---|
| Percolation only | 0.84 | 0.80 | 0.07 (0.42) | -0.08 (0.31) |
| All soil outflow (fast runoff, interflow, percolation) | 0.85 | 0.78 | 0.67 (0.75) | 0.71 (0.77) |

With percolation capped at a few mm per day the simulated springs were far too smooth
(variability ratio 0.17 to 0.27). Routing everything that leaves the soil into the karst,
as karst has hardly any surface runoff, fixes the spring dynamics without using spring
data in the calibration. Calibrated karst: conduit fraction 0.78, conduit time constant
1.0 day, matrix time constant 931 days (near the upper bound of 1000). Implied spring
catchments: 6 km2 (Reithbach) and 13 km2 (Steinbach).

## 2026-11-23: rain correction factor

Elevation bands, 3000 DDS runs, new parameter `rain_correction` (bounds 1.0 to 1.3):

| PET | Calibration KGE / NSE | Validation KGE / NSE | Rain / snow correction | Field capacity |
|---|---|---|---|---|
| Penman-Monteith | 0.82 / 0.64 | 0.79 / 0.61 | 1.12 / 1.35 | 262 mm |
| Hargreaves | 0.82 / 0.64 | 0.76 / 0.59 | 1.20 / 1.37 | 163 mm |

The parameters leave their bounds and become physically plausible (snow correction below
its maximum, field capacity 262 mm instead of the 50 mm minimum). The fit barely changes:
calibration KGE rises by 0.01, validation falls by 0.02 because simulated variability is
too high in 1993-2023 (alpha 1.13). Hargreaves needs a 20 % rain correction to offset its
higher PET; Penman-Monteith with 12 % is the more consistent pair. Long-term
Penman-Monteith run: P 1590 mm (uncorrected), ET 610 mm, Q sim 1240 mm, Q obs 1233 mm.

## 2026-11-23: Penman-Monteith, 1950 start, groundwater coupling

| Model | PET | Calibration KGE / NSE | Validation KGE / NSE |
|---|---|---|---|
| Elevation bands | Hargreaves | 0.81 / 0.62 | 0.80 / 0.62 |
| Elevation bands | Penman-Monteith | 0.81 / 0.63 | 0.80 / 0.62 |
| 5 km units, lower zone | Hargreaves | 0.84 / 0.68 | 0.82 / 0.71 |
| 5 km units, aquifer | Hargreaves | 0.84 / 0.68 | 0.82 / 0.70 |
| 1 km units, lower zone | Hargreaves | 0.85 / 0.70 | 0.83 / 0.72 |
| 1 km units, band parameters, not recalibrated | Hargreaves | 0.82 / 0.68 | 0.87 / 0.74 |

Findings:

- Penman-Monteith gives a long-term PET of 611 mm and actual evapotranspiration of 520 mm a
  year, plausible for the Austrian pre-Alps, but the fit does not improve over Hargreaves.
  The observed balance leaves only P - Q = 357 mm for evapotranspiration, so the
  calibration raises the snow correction to its upper bound (1.49) to add water. The more
  likely cause is gauge undercatch in SPARTACUS precipitation, which is not corrected.
  Next step: a rain correction factor alongside the snow correction.
- Field capacity and the baseflow storage coefficient sit at their bounds in all runs. The
  uniform aquifer does not change this; spatial aquifer properties (karst versus valley
  fill) are the next step.
- 1953-1960, forced by ERA5-Land scaled to SPARTACUS per band and month (Penman-Monteith
  parameters): KGE 0.68, NSE 0.57, runoff 13 % low (beta 0.87). 1961-1970 with SPARTACUS:
  KGE 0.81. The early campaign years are usable but less accurate.
- ERA5-Land scaled to SPARTACUS, independent check 1991-2020: precipitation bias -1 to
  -6 % per band, monthly correlation 0.93, daily 0.75; temperature bias below 0.3 K,
  daily correlation 0.98.

## 2026-11-23: lake outflow, Traun at Steeg (Seeausfluss) below the Hallstaetter See

Catchment `traun-steeg` (eHYD HZB 205146, 615.2 km2, daily discharge 1951-2023, DEM catchment
615.2 km2, 25 units of 5 km). Water bodies (`waterbodies` step, HydroLAKES + GDW + GLOBathy), four
placed on the network: Hallstaetter See (unit 9 = outlet unit, source catchment 588 km2, snapped
593.3 km2, snapped 71 m), Grundlsee, Altausseer See and the Gosausee reservoir (1911, hydropower
rule curve; 25.5 Mm3). Wolfgangsee and two small lakes lie outside the catchment. Calibration
1963-1992, validation 1993-2023, 3000 DDS evaluations, objective KGE + log-KGE + MAM7, aquifer and
karst, Penman-Monteith:

| Run | Cal. KGE | Val. KGE | Val. NSE | MAM7 sim/obs (val.) | velocity | log10 K (m/s) |
|---|---|---|---|---|---|---|
| With water bodies, calibrated | 0.905 | 0.885 | 0.781 | 6.72/7.22 | 2.93 m/s | -5.37 |
| Without water bodies, same parameters | 0.794 | 0.734 | 0.520 | 5.49/7.22 | | |
| Without water bodies, recalibrated | 0.903 | 0.883 | 0.775 | 6.54/7.22 | 0.46 m/s | -2.49 |

Outflow dynamics 1963-2023 (same parameters, with and without the lakes; observed in the first
row): mean annual maximum 202 m3/s (observed), 185 (with), 249 (without); day-to-day
autocorrelation 0.917, 0.962, 0.891; coefficient of variation 0.93, 0.91, 1.07. The lakes cut the
mean annual flood peak by 26 % and bring the variability back to the observed value; the water
body is the only change between the two runs, and without it the KGE drops by 0.11 to 0.15.
Findings:

- A recalibration without the lake reaches the same KGE, but only by moving two river and aquifer
  parameters to implausible values: the flow velocity falls from 2.9 to 0.46 m/s and the
  hydraulic conductivity of the aquifer rises by three orders of magnitude, so the calibration
  imitates the lake's damping with the river and the aquifer. With the lake the parameters stay
  where the Ybbs catchments put them (karst conduit and matrix constants of the same order).
- Lake level (eHYD water level at the Seeausfluss gauge, 1977-2016 with 14,426 days; compared as
  levels above the lowest point against the gauge in cm, no level was calibrated): correlation of
  daily levels 0.91; standard deviation 0.41 m simulated against 0.35 m observed; 5-95 % range
  1.26 against 1.06 m (regression slope 0.76); monthly mean anomalies follow the observed seasonal
  cycle to within 0.07 m (lowest in winter -0.35 against -0.28 m, highest in May +0.43 against
  +0.45 m). The weir is derived from the HydroLAKES mean outflow and a 0.5 m design head, with no
  data of the real outlet.
- HydroLAKES volume of the Hallstaetter See (263 Mm3, mean depth 34 m) is much lower than lake
  surveys give; the flattest allowed storage-area shape is used because GLOBathy's maximum depth
  is below that mean depth. The level amplitude depends on the area (7.8 km2), not the volume.
- Reservoir path: the Gosausee follows its rule curve (hydropower: full in autumn, drawn down in
  winter) and the dams of other regions use the same code (tests for balance, placement in the
  construction year, run-of-river detection). The Ybbs catchments hold no dam of the data sets
  (only the Danube dam at the mouth).

## 2026-11-23: boundary inflow, Ybbs between Opponitz and Greimpersdorf

Catchment `ybbs-greimpersdorf-below-opponitz`: the Greimpersdorf network cut at the Opponitz gauge
(HZB 207654, snapped to 506.8 km2 against 506.9 published; 554.2 km2 remain, 19 units, the full
model snaps Greimpersdorf to 1061.0 km2 against 1116.6 published), parameters of the full
Greimpersdorf model taken unchanged (`params-basin-karst.txt`, no recalibration). The Opponitz
flow enters the unit below the gauge. Opponitz has 364 gap days (1950-2023), filled with the
day-of-year mean. Scores at Greimpersdorf:

| Model | Cal. KGE 1979-2000 | Val. KGE 2001-2023 | Val. NSE | MAM7 sim/obs (val.) |
|---|---|---|---|---|
| Full model (Greimpersdorf, 3000 DDS) | 0.862 | 0.893 | 0.784 | |
| Cut at Opponitz, observed gauge as boundary inflow | 0.886 | 0.893 | 0.909 | 9.11/9.65 |
| Cut at Opponitz, boundary = simulated Opponitz run (`ybbs-opponitz`) | 0.842 | 0.882 | 0.785 | 8.99/9.65 |
| Cut, constant 8.5 m3/s scenario | 0.264 | 0.258 | 0.356 | 11.0/9.65 |
| Cut, observed inflow times border factor 0.5 | 0.497 | 0.489 | 0.680 | 5.90/9.65 |
| Cut, no inflow | 0.088 | 0.075 | 0.138 | 2.50/9.65 |

Findings: the observed gauge as boundary inflow reproduces the Greimpersdorf record as well as
the full model (validation KGE 0.893 both, NSE 0.909 against 0.784 because the Opponitz flood
peaks are given, not simulated). With the simulated neighbour outflow the cut model equals the full
model: the series 1979-2023 correlate at r = 0.996 (NSE of the cut model against the full model
0.990, means 30.9 and 31.3 m3/s), the remaining difference comes from the groundwater links that
the cut removes and from the snapped area. The observed inflow lowers the mean outflow by 4 %
against the observation (29.7 against 30.95 m3/s): the DEM catchment is 5 % too small. Halving
the border flow (the society module's `border_flow_factor`) lowers the mean outflow by the
corresponding share of the inflow. Lock-step coupling of two basins gives the combined basin's
outflow exactly (unit test). Boundary water is part of the balance (test `boundary_water_enters_the_balance`).
## 2026-11-23: weather generator, out-of-sample (Ybbs at Greimpersdorf)

Set-up: `upstream-cli weather validate` on the 38-unit forcing package. Trained on 1961-1999
(gridded precipitation and temperature years), held out 2000-2023; 100 synthetic realisations of 24
years each, started from the observed state at the end of 1999 (as the game continues after the
record), so 2400 synthetic years. Observed temperature and vapour pressure are detrended with the
trained trend (t_min 0.38, t_max 0.29 K per decade) to the end of 1999 because the generator
describes that climate. "obs train" is in-sample, "obs test" is the held-out period; the
percentile says where the held-out value falls among the realisations (outside 5-95 % is
flagged). Full report: `data/processed/ybbs-greimpersdorf/weather/validation-1961-1999.md`.
Training takes 6-13 s, 100 realisations 1.2 s on 16 threads.

Precipitation, monthly basin totals (mm), obs train / synthetic median:
Jan 82.8/84.3, Feb 81.9/81.3, Mar 97.1/93.9, Apr 105.3/106.1, May 120.9/120.1, Jun 141.8/141.2,
Jul 163.8/159.4, Aug 132.6/130.5, Sep 104.0/102.7, Oct 80.4/85.5, Nov 98.4/90.6, Dec 103.4/100.1.
Temperature, vapour pressure, radiation and wind monthly means agree with the detrended
training period to within 0.3 K, 0.02 kPa, 0.3 MJ m-2 and 0.05 m/s.

| statistic | obs train | obs test | synthetic median (p5 - p95) |
|---|---:|---:|---:|
| wet-day persistence P(wet / wet) | 0.738 | 0.729 | 0.736 (0.726 - 0.746) |
| mean dry spell, days | 2.78 | 2.77 | 2.78 (2.68 - 2.88) |
| mean wet spell, days | 3.82 | 3.68 | 3.78 (3.65 - 3.94) |
| 95th percentile wet spell, days | 11 | 10 | 11 (10 - 12) |
| mean annual longest dry spell, days | 12.5 | 12.7 | 12.6 (11.4 - 13.6) |
| 99th percentile wet-day amount per unit, mm | 39.7 | 45.3 | 38.7 (36.5 - 40.6) |
| mean annual maximum daily precipitation per unit, mm | 51.9 | 60.8 | 52.5 (48.0 - 57.9) |
| basin-mean 10-year daily precipitation, mm | 66.2 | 83.9 | 68.5 (58.7 - 80.9) |
| mean inter-unit correlation, daily precipitation | 0.943 | 0.950 | 0.942 (0.938 - 0.945) |
| minimum pair correlation, daily precipitation | 0.843 | 0.851 | 0.852 (0.840 - 0.864) |
| inter-unit correlation t_max / radiation | 0.986 / 0.995 | 0.989 / 0.996 | 0.984 / 0.994 |
| SD of annual precipitation, mm | 166 | 194 | 189 (139 - 231) |
| SD of annual mean t_max, K | 0.65 | 0.73 | 0.71 (0.52 - 0.87) |
| lowest 12-month precipitation, % of mean | 72.7 | 74.2 | 66.6 (57.0 - 73.3) |
| lowest 24-month precipitation, % of mean | 79.1 | 83.1 | 77.5 (69.6 - 84.1) |
| years below 85 % of the mean annual total | 15 % | 17 % | 17 % (4 - 29 %) |
| correlation daily precipitation, radiation | -0.20 | -0.20 | -0.20 |
| t_max on wet minus dry days (basin mean, 1 mm), K | -1.58 | -1.93 | -1.90 (-2.28 - -1.43) |
| lag-1 autocorrelation of t_max anomalies | 0.750 | 0.763 | 0.710 (0.698 - 0.725) |

Reading: in-sample statistics (occurrence, spells, amounts, spatial coherence, annual variability)
are reproduced; the held-out period is inside the spread for annual variability, spells and
droughts. The held-out period has heavier extremes than the training period (99th percentile
amount 45.3 against 39.7 mm, annual maxima 60.8 against 51.9 mm): that is a real change
between the two periods (the realisations match the training value, 38.7 and 52.5 mm), not a
generator error, but it shows that return levels carry the uncertainty of a 39-year record.
Known deviations: t_max anomaly persistence 0.71 against 0.75 and the wet-day cooling (-1.9
against -1.6 K, a compromise with `class_lag_weight` 0.5: weight 1 gives persistence 0.76 and cooling
-2.5 K, weight 0 gives 0.65 and -1.4 K); the lowest 12-month precipitation is a little too
severe in the median (66.6 against 72.7 %).

Hydrological response: the basin model (`params-basin-karst.txt`, aquifer table, karst table) on the
observed forcing to 1999 followed by 2000-2023 observed or synthetic weather; outlet flow in
2000-2023, m3/s. "Warm" applies the trained temperature trend through the climate-change interface.

| statistic | observed forcing | synthetic median (p5 - p95) | synthetic, warm trend (p5 - p95) |
|---|---:|---:|---:|
| mean flow | 30.9 | 30.0 (27.7 - 33.3) | 29.6 (27.3 - 32.8) |
| Q95 (flow exceeded 95 % of days) | 9.85 | 8.63 (7.53 - 9.90) | 8.51 (7.40 - 9.85) |
| median flow | 18.4 | 18.0 (16.7 - 19.4) | 17.8 (16.6 - 19.2) |
| flow exceeded 5 % of days | 87.6 | 90.4 (83.0 - 99.9) | 89.8 (81.4 - 99.0) |
| MAM7 mean of annual minima | 9.17 | 8.66 (7.88 - 10.0) | 8.65 (7.93 - 9.89) |
| MAM7 lowest year | 6.04 | 5.39 (4.41 - 6.37) | 5.35 (4.40 - 6.21) |
| mean annual maximum | 275 | 234 (208 - 264) | 234 (208 - 264) |
| 10-year maximum (Gumbel) | 474 | 352 (296 - 430) | 350 (293 - 428) |
| SD of annual mean flow | 6.8 | 6.6 (5.0 - 8.3) | 6.6 (5.0 - 8.3) |

Mean, median, high-flow exceedance, low flows and inter-annual variability of the held-out
observed run are inside the synthetic spread. Flood maxima of 2000-2023 (including the 2002 and 2013
events) lie at the top of the synthetic range because that period's precipitation extremes exceed
the training period; the warm trend lowers mean flow by about 1.5 % and low flows by 1-2 %.

Production parameters (1961-2023, reference year 2024.0, trend 0.44 K per decade for t_min and t_max):
`data/processed/ybbs-greimpersdorf/weather/params.txt`.
## 2026-11-23: irrigation demand and river-aware prior appropriation

### Irrigation demand, Marchfeld magnitude check

Setup: one irrigation district. Forcing: SPARTACUS v2 daily precipitation and temperature at
48.33 N, 16.72 E (`pipeline/spartacus_point.py`, 1961-2023, used 1991-2020), Hargreaves ET0.
Areas: INVEKOS Schlaege 2024 (collection 2024_2), bounding box 48.2-48.4 N, 16.4-17.0 E, 35,805
parcels, 60,031 ha, class areas by `pipeline/invekos_class_areas.py`; 49,307 ha fall in classes
of `regions/austria/irrigation.toml`. Crop model: FAO-56 dual coefficient, loam, sprinkler 75 %,
`upstream-cli irrigation point ... --from 1991 --to 2020`. The class shares were set so that about
18,000 ha are irrigated (17,072 ha result), against about 20,000 ha reported; the depth per
hectare is not tuned except through the season cap below.

| Case | Mean annual gross irrigation | Per irrigated ha (gross) | Highest / lowest year |
|---|---|---|---|
| Agronomic requirement (no cap), refill at RAW | 69.7 Mm3 | 408 mm (net about 300 mm) | 91.8 / 47.5 Mm3 |
| With `season_limit_mm = 100` (shipped) | 22.6 Mm3 | 132 mm (net 100 mm) | 22.7 / 19.2 Mm3 |
| Reported | about 25 Mm3 (Deissenberger 2021, 20,000 ha); 26 Mm3 (Neudorfer 2018, 1992-2005, 65,000 ha at 40 mm); Austria 69 Mm3/year (BMLRT 2021b) | about 125 mm gross on irrigated land; 100-120 mm per irrigated field, 200 mm in dry years for field vegetables | 15 to 69 mm over the area (Neudorfer 2018) |

Findings.
- The unconstrained crop model asks for about three times the reported use: farmers irrigate
  below the agronomic requirement (deficit irrigation, pump and quota limits). The cap of 100 mm
  net per season is taken from the reported 100-120 mm and gives 22.6 Mm3, 10 % below the
  reported 25 Mm3. It is a practice parameter, not a validated model result; open issue 8 in
  `docs/modules/water-use.md`.
- With the cap the use is nearly constant between years (19.2 to 22.7 Mm3) because the cap
  binds almost every year; the reported range is 15 to 69 mm over the area, a factor 4.6. Only the
  uncapped run follows the weather (factor 1.9), and still less than the data. A behavioural rule
  is needed for realistic year-to-year variation.
- Yield response: rainfed relative yields in the model are low (winter wheat 0.78, maize 0.63,
  potatoes 0.50) and irrigated at the cap 0.57 to 0.93 (field vegetables 0.58). Hargreaves ET0
  (probably high for the Marchfeld), one loam soil and a 130 mm/m available-water capacity favour
  stress; the yield loss is not validated against Austrian yield statistics and should be read as
  a relative indicator.
- Supplying 50 % of the demand changes nothing with the cap in place (the cap binds first).
- Outputs: `data/processed/marchfeld/irrigation/` (`irrigation-daily.csv`, `irrigation-seasons.csv`,
  summaries).

### Irrigation on the Ybbs units

`upstream-cli irrigation units` on `ybbs-greimpersdorf` (38 units of 5 km, forcing package with
Penman-Monteith ET0, 1991-2020), INVEKOS Schlaege 2024_2 for the bounding box (104,882 parcels,
rasterised on the 25 m grid by `rasterize_crops.py`: 141 classes, 68.9 % of cells without parcel,
mostly forest). 30,984 ha fall in classes of the table (22,200 ha grassland, 4,250 ha maize, 3,560 ha
winter cereals, 590 ha soybeans); 104 raster classes have no table entry.

| Quantity | Value |
|---|---|
| Irrigated area (national `default_unit_scale` 0.07) | 172 ha |
| Mean annual gross irrigation | 0.155 Mm3 (90 mm per irrigated ha), 0.023 to 0.230 Mm3 between years |
| Rainfed relative yield: grassland / winter wheat / maize / soybean | 0.95 / 0.96 / 0.91 / 0.90 |

Findings.
- Irrigation is negligible, as expected for the humid pre-Alps; the demand varies by a factor of 10
  between years (the 100 mm cap rarely binds here, unlike the Marchfeld), so this catchment shows
  the weather sensitivity that the Marchfeld run hides.
- Rainfed yields are plausible here (0.90-0.96), unlike the Marchfeld values: the stress there
  comes from the dry climate, not from a systematic bias of the model alone. Still not validated
  against yield statistics.
- Outputs: `data/processed/ybbs-greimpersdorf/irrigation/` (`irrigation-daily.csv`,
  `irrigation-units.csv`, `irrigation-seasons.csv`, `summary.txt`).

### River-aware prior appropriation demo (Ybbs at Greimpersdorf)

`upstream-cli irrigation call-demo data/processed/ybbs-greimpersdorf/units-200 .../units-200/forcing
.../discharge.csv 47.9 --params .../units-200/params-basin-karst.txt --out .../irrigation/call-demo.csv`.
Basin of 38 units without groundwater coupling (the land parameters and velocity of the calibrated
karst run, lower-zone mode: a stylised model, not the calibrated one). Senior right (rank 1850)
at the outlet unit 2, junior right (1950) at unit 30 upstream; demands are 90 % of the flow
available above the environmental minimum (2 % of the previous year's mean flow) at the 25th
percentile of the baseline flows of the dry window. Drought: precipitation times 0.4 from
2003-04-01 for 120 days (after two years of warm-up).

| Law | Senior delivered | Junior delivered | Call days | Days below env. minimum caused by withdrawals | Lowest flow at senior intake |
|---|---|---|---|---|---|
| Proportional sharing | 81 % | 85 % | 0 | 17 | 0.000 m3/s |
| Seniority, independent stocks (before) | 81 % | 85 % | 0 | 17 | 0.000 m3/s |
| Seniority, river-aware (call) | 98 % | 83 % | 27 | 28 | 0.709 m3/s |

Findings.
- With independent stocks each user sees its own reach's flow, so the senior downstream right is
  not protected: the river runs dry at its intake (0 m3/s) and it receives 81 %. River-aware, the
  junior upstream user is curtailed on 27 days (called by the senior at the outlet reach) and the
  senior receives 98 %. Taken together the river-aware run delivers more (about 165,000 against 146,000 m3/day on average):
  in the independent run a source sees yesterday's outflow, which is already reduced by its own
  diversion, so it under-uses the river and oscillates; the natural-flow reconstruction removes that.
- Proportional and independent seniority coincide here because no single reach is short when
  looked at alone.
- The environmental minimum is breached on 28 days in the river-aware run (17 in the independent
  run, which has other days at zero flow): the allocation of a day uses the previous day's natural
  flow, and on the falling limb of the drought hydrograph the flow is lower than assumed. Counted
  are days on which the flow at the senior intake fell below the minimum or below the baseline flow.
  A forecast or a safety margin on the slack would remove it (open issue 1).
- Conservation: the basin water balance closes with and without the sweep
  (`basin::tests::river_aware_seniority_conserves_water_and_reduces_undelivered_water`).

## 2026-11-23: wetland store (module `wetlands`), Traun at Steeg and Ybbs at Greimpersdorf

Setup: `upstream-cli basin ... --wetlands TABLE` (SWAT wetland store, `docs/modules/wetlands.md`; parameters of
`regions/common/wetlands.toml`, none calibrated), the calibration vector unchanged, DDS 1500 evaluations,
seed 1, objective KGE + log-KGE + MAM7, aquifer and karst, Penman-Monteith, same command as the `calibrate`
step with the water bodies (Traun) or the springs (Ybbs). Years: Traun 1963-1992 calibration, 1993-2023
validation as asked; **Ybbs 1979-2000 and 2001-2023 (its configured years)**, because the Greimpersdorf record
starts in 1977 and has no 1963-1992. Wetland tables: `corine` = CORINE 1990 classes 411 and 412 (remaining
mapped extent: 0.17 % of the Traun catchment, 0.03 % of the Ybbs), `glwd2` = GLWD v2 wetland classes (potential
extent: 3.4 % and 1.3 %); WorldCover class 90 has no cell in either catchment. Outputs are in
`data/processed/<catchment>/wetlands/runs/` (logs, parameters, simulated series).

Recalibrated (every variant calibrated separately), validation period; flood peak = mean annual maximum daily
flow, simulated against observed:

| Catchment | Variant | Cal. KGE | Val. KGE | Val. NSE | Val. NSE(log) | MAM7 sim/obs (val.) | Flood-peak bias (val.) |
|---|---|---|---|---|---|---|---|
| traun-steeg | off | 0.904 | 0.882 | 0.786 | 0.806 | 6.45/7.22 | -12.0 % |
| traun-steeg | CORINE 1990 | 0.903 | 0.880 | 0.770 | 0.794 | 6.49/7.22 | -11.2 % |
| traun-steeg | GLWD v2 | 0.901 | 0.878 | 0.767 | 0.815 | 6.65/7.22 | -8.5 % |
| ybbs-greimpersdorf | off | 0.854 | 0.875 | 0.762 | 0.714 | 9.14/9.65 | -11.3 % |
| ybbs-greimpersdorf | CORINE 1990 | 0.852 | 0.875 | 0.763 | 0.718 | 9.09/9.65 | -12.1 % |
| ybbs-greimpersdorf | GLWD v2 | 0.844 | 0.880 | 0.771 | 0.648 | 8.05/9.65 | -18.2 % |

Same parameters, no recalibration (the parameters of the run without wetlands; the effect of the store alone),
validation period: Traun CORINE identical to off to three digits; Traun GLWD v2: KGE 0.873 (off 0.882), NSE
0.784 (0.786), NSE(log) 0.815 (0.806), MAM7 6.47 (6.45), flood-peak bias -12.1 % (-12.0 %); Ybbs CORINE identical
to off; Ybbs GLWD v2: KGE 0.877 (0.875), NSE 0.762 (0.762), NSE(log) 0.709 (0.714), MAM7 8.99 (9.14), flood-peak
bias -11.6 % (-11.3 %).

Findings:

- The effect of the store on discharge is small. The mapped wetlands (CORINE, 0.03 to 0.17 % of the area)
  change nothing measurable; with the potential extent of GLWD v2 (1.3 to 3.4 %) the same parameters move the
  score by at most 0.01 in KGE, and the flood peak and the low flow hardly at all, because only the share
  `fr_imp = 10 x share` of the runoff passes the wetland (13 to 34 %) and the store holds at most 600 mm over
  3 % of the area. Both catchments are karst-dominated and, for the Traun, lake-dominated, so the lake and the
  karst stores already carry the damping.
- Recalibrated, the differences are the size of the calibration noise at 1500 evaluations (the parameters move
  by several percent), but they do not improve consistently: the Traun gains in NSE(log), MAM7 and flood-peak
  bias with GLWD and loses 0.019 in NSE and 0.004 in KGE; the Ybbs gains 0.005 in KGE and 0.009 in NSE and
  loses 0.066 in NSE(log) and 1.1 m3/s in MAM7 (the wetland evaporation, 1.05 x ET0 over 1.3 % of the area,
  takes water from the low flows, which no parameter of the calibration can give back).
- Decision (rule: enable by default only where validation does not worsen): **wetlands stay off by default** in
  both catchments. CORINE is neutral (no gain, so nothing to enable), GLWD worsens the validation NSE(log),
  MAM7 and flood peak of the Ybbs and the NSE of the Traun. `[wetlands] enabled = true` in a catchment TOML
  switches the optional `wetlands` step and the game package component on; the store is meant for the game
  lever (drain, restore), where the stored depth and the extent are scenarios, not for the discharge fit.
- Caveats: the extents are not validated against a wetland inventory (GLWD includes modelled floodplain and
  forested peatland that may be drained or forest in fact; the GLWD lacustrine classes 08 and 09 border the
  Hallstaetter See and the Gosausee, which are modelled as lakes), the depths and the draining ratio are
  estimates, and no sensitivity run over them was made (both followed up in the entry "wetland layer in the game
  packages" below). The comparison cannot support or reject a wetland
  effect on floods in a catchment with several percent of wetland, which none of the available catchments is.

Game test package: `data/export/ybbs-opponitz-wetlands` (copy of `ybbs-opponitz` with the landscape component
`wetlands` from GLWD v2, 2.0 % of the catchment, written by `export_landscape --wetlands`). Superseded by the default layer of the
next entry (present extent CORINE, GLWD as restoration potential).

## 2026-11-23: wetland layer in the game packages (present extent, potential without lakes, sensitivity)

Runs: `upstream-cli basin` with the calibration command of the catchment and fixed parameters (`--params`:
`wetlands/runs/params-off.txt` of the entry above for the Traun and Greimpersdorf, the package parameters
`units-200/params-basin-karst.txt` for the upper Ybbs at Opponitz), outputs in
`data/processed/<catchment>/wetlands/wetgame/runs/`; extent tables in `wetlands/wetgame/units-200/` (the
pipeline step writes the same tables as `wetlands/units-<n>/present.csv` and `potential.csv`). Validation
period, flood peak = mean annual maximum daily flow.

**Present extent (CORINE 1990, classes 411 and 412) at fixed parameters:**

| Catchment | Extent | KGE | NSE | NSE(log) | MAM7 sim (m3/s) | Flood peak (m3/s, bias) |
|---|---|---|---|---|---|---|
| traun-steeg | off | 0.882 | 0.786 | 0.806 | 6.45 | 174.2 (-12.0 %) |
| traun-steeg | CORINE, 1.04 km2 (0.17 %) | 0.882 | 0.786 | 0.807 | 6.45 | 174.2 (-12.0 %) |
| ybbs-greimpersdorf | off | 0.875 | 0.762 | 0.714 | 9.14 | 303.8 (-11.3 %) |
| ybbs-greimpersdorf | CORINE, 0.31 km2 (0.03 %) | 0.875 | 0.762 | 0.714 | 9.14 | 303.8 (-11.3 %) |
| ybbs-opponitz | off | 0.851 | 0.745 | 0.710 | 6.18 | 149.2 (-24.2 %) |
| ybbs-opponitz | CORINE, 0.31 km2 (0.06 %) | 0.851 | 0.745 | 0.709 | 6.18 | 149.2 (-24.2 %) |

In the game (landcover, water bodies, quality, water use and the campaign; test
`real_wetland_layer_keeps_the_discharge_of_the_package`, packages `data/export/ybbs-opponitz-wetgame` against
`ybbs-opponitz`, same seed, 120 seasons from spring 1950): outlet volume -0.022 %, largest season difference 0.17 %,
largest daily difference 0.20 m3/s at a mean of 18.9 m3/s, sum of the yearly maxima +0.025 %. The CORINE layer
changes the discharge by less than the calibration noise, so **the store is active in the game by default** (not only
as storage for restoration). Restoring towards the potential is a player choice and changes the hydrology as below.

**GLWD v2 without modelled lakes (restoration potential).** The GLWD cells of the four modelled lakes of the Traun
(Hallstaetter See, Grundlsee, Altausseer See, Gosausee: 4 of 17 GLWD water bodies in the window) and the Lunzer See
(upper Ybbs) are removed: Traun 21.0 to 17.2 km2 (3.42 to 2.79 %), upper Ybbs 10.3 to 9.9 km2 (2.03 to 1.95 %);
Greimpersdorf has no water-body table and keeps 13.6 km2. Traun at fixed parameters: KGE 0.875 without the lake cells
against 0.873 with them (off 0.882), NSE 0.784 (0.784), NSE(log) 0.814 (0.815), MAM7 6.47 (6.47), flood-peak bias
-12.1 % (-12.1 %). Recalibrated (DDS 1500, seed 1, `log-recal-glwd2-nolakes.txt`): calibration KGE 0.891, validation
KGE 0.873, NSE 0.753, NSE(log) 0.800, MAM7 7.00/7.22, flood-peak bias -2.9 % (with the lake cells: 0.878, 0.767,
0.815, 6.65, -8.5 %; off: 0.882, 0.786, 0.806, 6.45, -12.0 %). Low flows and flood peaks improve, KGE and NSE get
worse: the rule "on only where validation does not worsen" keeps GLWD out of the calibrated hydrology.

**Extents against the open mire inventories of the Umweltbundesamt** (CC BY 4.0, `docs/verification.md` 8.1; the
Moorinventar 2025 itself is not open). Rasterised on the 25 m grid (`wetland_rasters.py mires`):

| Catchment | CORINE 1990 | GLWD v2 without lakes | of which peatland classes 24/25 | Mire cadastre 1911 | Moorschutzkatalog 1992 (points) |
|---|---|---|---|---|---|
| traun-steeg | 1.04 km2 | 17.2 km2 | 13.0 km2 | 1.93 km2 | 123 |
| ybbs-opponitz | 0.31 km2 | 9.9 km2 | 4.9 km2 | 0 | 10 |
| ybbs-greimpersdorf | 0.31 km2 | 13.6 km2 | 5.4 km2 | 0 | 10 |

- Area: GLWD gives 9 times the mapped mires of 1911 in the Traun and 17 to 44 times CORINE. GLWD is a diffuse field
  (wetland percentages above zero on 57 % of the Traun, 34 % of the upper Ybbs): as a restoration potential it is
  an upper bound, not a map of drained mires. The 1911 cadastre lists no mire in the Ybbs catchments.
- Position: 116 of the 123 points of 1992 in the Traun lie within 500 m of a GLWD wetland cell, but 85 % of the
  catchment does (no skill beyond chance); 25 of 123 lie within 500 m of CORINE wetland, which covers 1.1 % of the
  catchment (about 18 times chance). In the upper Ybbs 8 of the 10 points lie within 500 m of CORINE (0.4 % of the
  area). Of the 1911 mire area in the Traun 0.21 km2 is CORINE wetland today and 1.29 km2 lies in cells where GLWD has
  some wetland, but GLWD puts only 0.05 km2 of wetland area on those cells.
- Conclusion: CORINE is the spatially specific but incomplete present extent (most of the 123 small mires of the
  catalogue are below its 25 ha minimum mapping unit); GLWD is an area-generous potential. Both uses stand as
  documented assumptions; a better potential would be the 1911 cadastre where it has mires (Traun) plus peat soils.

**Sensitivity of the store parameters** (one at a time, -50 % / +50 %; `wetlands/wetgame/sens/*.toml`), fixed
parameters, validation period. With the CORINE extent nothing moves in either catchment (largest change: Traun with
the contributing ratio 5, MAM7 +0.2 %, flood peak -0.1 %). With the potential extent (GLWD without lakes), change
against off:

| Variant | Traun KGE | Traun MAM7 | Traun peak | Greimpersdorf KGE | Greimpersdorf MAM7 | Greimpersdorf peak |
|---|---|---|---|---|---|---|
| base (200/600 mm, ratio 10, 10 days) | -0.007 | +0.3 % | -0.1 % | +0.002 | -1.6 % | -0.4 % |
| normal depth 100 / 300 mm | -0.007 / -0.007 | +0.3 / +0.3 % | -0.1 / -0.1 % | +0.003 / +0.001 | -1.5 / -1.8 % | -0.6 / -0.1 % |
| maximum depth 300 / 900 mm | -0.007 / -0.007 | +0.3 / +0.3 % | -0.1 / -0.1 % | -0.001 / +0.004 | -2.2 / -1.0 % | +0.3 / -1.1 % |
| both depths -50 / +50 % | -0.007 / -0.007 | +0.3 / +0.3 % | -0.1 / -0.1 % | +0.000 / +0.004 | -1.9 / -1.1 % | +0.1 / -0.9 % |
| contributing ratio 5 / 15 | -0.010 / -0.007 | +1.2 / +0.3 % | -1.3 / -0.1 % | +0.007 / +0.002 | +1.6 / -1.9 % | -1.6 / -0.3 % |
| release time constant 5 / 15 days | -0.007 / -0.007 | +0.3 / +0.3 % | -0.1 / -0.1 % | +0.002 / +0.002 | -1.9 / -1.6 % | -0.5 / -0.3 % |

- The outlet scores are insensitive to the depths and the release constant: against the base values, +-50 % moves
  KGE by at most 0.003, MAM7 by 0.6 percentage points and the flood peak by 0.7 points. The Traun does not react to them at all at three digits (daily flows
  differ by up to 8 m3/s, but the Hallstaetter See at the outlet smooths the difference). The contributing ratio
  matters most, because with ratio 10 many units already route all their runoff through the wetland (`fr_imp` = 1);
  ratio 5 halves that share.
- Direction of the effect: more wetland lowers the flood peak a little (0.1 to 1.6 %); its effect on the low flows
  depends on the balance of slow release and open-water evaporation (1.05 ET0): the Traun gains (+0.3 to +1.2 %),
  the Ybbs mostly loses (-1 to -2 %). Draining therefore sharpens floods, but does not lower the low flows in the
  model where the wetland evaporates more than it releases; the game's effect texts say so.
- Literature: no SWAT application in an Alpine or Central European catchment with stated wetland depths or `WET_FR`
  was found (`docs/verification.md` 8.1). The values stay design estimates; the uncertainty above (at most 0.01 in
  KGE, 2 % in MAM7, 2 % in the flood peak at the potential extent) is smaller than the calibration noise.

## 2026-11-23: frozen ground (CFGI), optional, off by default

Formulation, constants and sources: `docs/modules/soil-frost.md`. 1500 DDS runs, seed 1, with and without the routine
on the Ybbs at Opponitz and Greimpersdorf and the Traun at Steeg: validation KGE 0.849 / 0.849, 0.875 / 0.872 and
0.882 / 0.882 (off / on), winter flood maxima unchanged within DDS noise (still 20-40 % low), frozen ground on only
1-6 % of the days. No open soil frost or soil temperature record exists for Austria that could validate the index
(GeoSphere ground-state codes are too sparse, TAWES soil temperature starts in 2026). The routine stays off in all
catchment configurations.

### Frozen ground against soil temperature (2026-11-23)

Details, method and tables: `docs/modules/soil-frost.md`, section "Validation against soil temperature". Data: ERA5-Land
soil temperature layers 1-4 and snow depth for the 64 nodes of the catchments, 1950-2023 (CC-BY), and DWD CDC daily soil
temperature at 5, 10 and 20 cm with air temperature and snow depth for 13 Bavarian stations (CC BY 4.0); the licences are
in `docs/verification.md`, section 9. Scored on November to March days, model = CFGI of `upstream-cli basin --soil-frost 1
--frost-units` with the existing calibrations (`frost/off/params.txt`), frozen above 69.5 degrees C days.

| Source | Depth | Hit rate | False alarm rate | HSS | Frozen days per winter obs / model |
|---|---|---|---|---|---|
| DWD, 12 stations | 5 / 10 / 20 cm | 0.18 / 0.24 / 0.33 | 0.006 / 0.007 / 0.014 | 0.25 / 0.33 / 0.41 | 7.9-46 / 0.5-10 (5 cm) |
| ERA5-Land ybbs-opponitz | 0-7 cm | 0.06 | 0.003 | 0.09 | 29.6 / 1.9 |
| ERA5-Land ybbs-greimpersdorf | 0-7 cm | 0.10 | 0.007 | 0.14 | 33.3 / 3.2 |
| ERA5-Land traun-steeg | 0-7 cm | 0.01 | 0.000 | 0.02 | 50.8 / 0.8 |

The literature constants detect little frozen ground. A cut-off at 30 degrees C days (frozen band 16.5 / 43.5 instead of
56 / 83) raises the HSS to 0.48 / 0.49 / 0.37 (DWD 5 / 10 / 20 cm) and 0.32 / 0.39 / 0.08 (ERA5-Land Opponitz /
Greimpersdorf / Traun), with frozen days per winter 27.0 / 35.4 / 9.4 against 29.6 / 33.3 / 50.8 in the three
catchments; leave-one-station-out on DWD 0.43 against 0.31. The snow density 250 kg/m3 and the decay 0.97 are not
contradicted by the data. With the parameters of the off calibration and the proposed band the discharge scores change by
-0.01 (Opponitz NSE(log) 0.691 to 0.690), -0.03 (Greimpersdorf NSE(log) 0.711 to 0.677, mean annual flood maximum
-11.3 % to -8.8 %) and 0 (Traun) in validation. The routine stays off by default and the band stays 56 / 83 until the
calibrations are rerun with the proposal. The Soil frost map view shows the diagnostic index (literature constants).

### Recalibration with the frozen band 16.5 / 43.5 (2026-11-23)

Question: does soil frost with the new band (`band30`: cut-off 30, band 16.5 / 43.5 degrees C days) improve a catchment
enough to become its default? Setting: each catchment's configured objective (`kge-logkge-mam7`), periods (Greimpersdorf
1979-2000 / 2001-2023) and 1500 DDS runs, written to `data/processed/<catchment>/frost/{band30,band30-s2,off-s2}/`
(`build_region.py <toml> --steps calibrate --variant band30 --soil-frost 1 --frost-band 16.5,43.5 --evaluations 1500 [--seed 2]`).
Rows "off" are the existing `frost/off` calibration (seed 1) and a new seed 2; "default" is the catchment's current parameter
file `units-200/params-basin-karst.txt` (3000 runs, seed 1, no frost). Frozen days, correlation, onset, thaw and HSS come from
`upstream-cli frost validate era5` against ERA5-Land layer 1 (0-7 cm); for the off and default rows the index is the diagnostic one
with the literature band (cut-off 69.5), for the band30 rows it is the band of the calibration (cut-off 30). DJF max bias: mean annual
maximum (December to February winter years) of simulated over observed daily flow, minus 1.

ybbs-opponitz

| Run | Cal KGE | Val KGE | Val NSE | Val NSE(log) | Val MAM7 sim/obs | DJF max bias cal / val (%) | Frozen days per winter model / ERA5 | Winter-count correlation | Onset / thaw error (d) | HSS layer 1 |
|---|---|---|---|---|---|---|---|---|---|---|
| default (3000 runs, seed 1) | 0.792 | 0.851 | 0.745 | 0.710 | 6.18/6.03 | -37.9 / -27.8 | 1.8 / 29.6 | 0.310 | +29.2 / -25.0 | 0.087 |
| off, seed 1 | 0.820 | 0.849 | 0.720 | 0.691 | 5.98/6.03 | -30.6 / -21.3 | 1.9 / 29.6 | 0.329 | +30.0 / -30.7 | 0.090 |
| off, seed 2 | 0.812 | 0.802 | 0.698 | 0.672 | 6.24/6.03 | -30.5 / -19.7 | 2.1 / 29.6 | 0.339 | +32.0 / -38.6 | 0.098 |
| band30, seed 1 | 0.815 | 0.813 | 0.691 | 0.664 | 6.36/6.03 | -29.8 / -19.8 | 32.0 / 29.6 | 0.523 | +4.8 / -5.3 | 0.341 |
| band30, seed 2 | 0.809 | 0.830 | 0.712 | 0.663 | 6.30/6.03 | -33.2 / -23.4 | 33.0 / 29.6 | 0.530 | +5.0 / -8.5 | 0.327 |
| off, 3000 runs, seed 2 | 0.831 | 0.793 | 0.665 | 0.685 | 6.08/6.03 | -29.0 / -17.7 | 2.3 / 29.6 | 0.388 | +30.6 / -37.1 | 0.113 |
| band30, 3000 runs, seed 1 | 0.813 | 0.778 | 0.658 | 0.660 | 6.58/6.03 | -29.7 / -18.6 | 35.6 / 29.6 | 0.509 | +4.8 / -5.1 | 0.338 |
| band30, 3000 runs, seed 2 | 0.817 | 0.801 | 0.673 | 0.660 | 6.57/6.03 | -33.6 / -20.8 | 31.2 / 29.6 | 0.522 | +7.5 / -8.3 | 0.330 |

ybbs-greimpersdorf

| Run | Cal KGE | Val KGE | Val NSE | Val NSE(log) | Val MAM7 sim/obs | DJF max bias cal / val (%) | Frozen days per winter model / ERA5 | Winter-count correlation | Onset / thaw error (d) | HSS layer 1 |
|---|---|---|---|---|---|---|---|---|---|---|
| default (3000 runs, seed 1) | 0.853 | 0.886 | 0.772 | 0.759 | 9.10/9.65 | -21.9 / -23.7 | 2.8 / 33.3 | 0.288 | +35.7 / -19.6 | 0.126 |
| off, seed 1 | 0.854 | 0.875 | 0.762 | 0.714 | 9.14/9.65 | -17.5 / -22.1 | 3.2 / 33.3 | 0.322 | +35.9 / -23.2 | 0.136 |
| off, seed 2 | 0.852 | 0.886 | 0.773 | 0.741 | 8.87/9.65 | -19.2 / -23.6 | 3.0 / 33.3 | 0.308 | +36.3 / -23.9 | 0.127 |
| band30, seed 1 | 0.827 | 0.864 | 0.748 | 0.725 | 8.44/9.65 | -15.7 / -23.5 | 28.8 / 33.3 | 0.631 | +9.4 / -7.4 | 0.389 |
| band30, seed 2 | 0.828 | 0.842 | 0.716 | 0.707 | 9.55/9.65 | -12.7 / -20.6 | 39.3 / 33.3 | 0.646 | +7.2 / +2.1 | 0.376 |

traun-steeg

| Run | Cal KGE | Val KGE | Val NSE | Val NSE(log) | Val MAM7 sim/obs | DJF max bias cal / val (%) | Frozen days per winter model / ERA5 | Winter-count correlation | Onset / thaw error (d) | HSS layer 1 |
|---|---|---|---|---|---|---|---|---|---|---|
| default (3000 runs, seed 1) | 0.905 | 0.885 | 0.781 | 0.804 | 6.72/7.22 | -39.0 / -24.7 | 0.8 / 50.8 | 0.225 | +26.0 / -74.0 | 0.018 |
| off, seed 1 | 0.904 | 0.882 | 0.786 | 0.806 | 6.45/7.22 | -42.0 / -25.0 | 0.8 / 50.8 | 0.225 | +26.0 / -75.0 | 0.018 |
| off, seed 2 | 0.858 | 0.833 | 0.722 | 0.771 | 7.91/7.22 | -25.1 / -9.2 | 1.0 / 50.8 | 0.263 | +34.0 / -86.5 | 0.021 |
| band30, seed 1 | 0.865 | 0.841 | 0.758 | 0.754 | 6.74/7.22 | -46.6 / -38.4 | 12.0 / 50.8 | 0.448 | +6.4 / -84.4 | 0.097 |
| band30, seed 2 | 0.856 | 0.853 | 0.775 | 0.776 | 6.84/7.22 | -30.0 / -18.6 | 13.7 / 50.8 | 0.450 | +7.0 / -76.9 | 0.104 |

Opponitz has three more rows: its band30 NSE(log) stayed below every off run, so the comparison was repeated with 3000 runs (the
configured number; band30 seeds 1 and 2, off seed 2; off seed 1 is the default row).

Findings.
- Seed noise is large. Two DDS seeds of the same configuration differ by up to 0.05 in validation KGE (Opponitz off 0.849 and
  0.802; Traun off 0.882 and 0.833) and 0.03 in NSE(log). Single-seed differences below that say nothing.
- Frost timing improves clearly in all three catchments. Frozen days per winter go from 2 to 32-33 at Opponitz (ERA5-Land
  29.6), from 3 to 29-39 at Greimpersdorf (33.3) and from 1 to 12-14 at Traun (50.8); the layer 1 HSS from 0.09-0.11 to 0.33-0.34,
  0.13-0.14 to 0.38-0.39 and 0.02 to 0.10; the onset error from +30 to +5 days (Opponitz) and from +36 to +8 days (Greimpersdorf).
  The recalibrated parameters keep what the off parameters with the band already gave (HSS 0.32 / 0.39 / 0.08).
- Discharge does not follow. Opponitz: validation KGE 0.813 / 0.830 against 0.849 / 0.802 (equal within noise, means 0.822 and
  0.826), but NSE(log) 0.664 / 0.663 against 0.691 / 0.672 and, at 3000 runs, 0.660 / 0.660 against 0.710 / 0.685: lower in all
  four pairs (-0.01 to -0.05), the low flows pay for the winter water. Greimpersdorf: KGE 0.864 / 0.842 against 0.875 / 0.886
  (both seeds worse, mean -0.028), NSE(log) 0.725 / 0.707 against 0.714 / 0.741. Traun: KGE 0.841 / 0.853 against 0.882 / 0.833
  (mean -0.01), NSE(log) 0.754 / 0.776 against 0.806 / 0.771 (mean -0.02); its frost match stays poor (HSS 0.10, 12-14 of 51 days).
- The winter flood bias does not improve consistently. Validation DJF max bias, band30 against off (seed 1 / seed 2): Opponitz
  -19.8 / -23.4 % against -21.3 / -19.7 %, Greimpersdorf -23.5 / -20.6 % against -22.1 / -23.6 %, Traun -38.4 / -18.6 % against
  -25.0 / -9.2 %. Winter flood maxima stay 20-30 % too low even when the frozen days match ERA5-Land, so frozen ground is not what
  the model's winter floods are missing.

Decision: frozen soil is not adopted in any catchment. The rule was validation KGE and NSE(log) not worse within the seed noise, and a
better winter flood bias or frost timing. The frost timing is better everywhere, but Opponitz loses NSE(log) in every pair, Greimpersdorf
loses KGE in both seeds, and Traun loses on both scores in the mean and has no usable frost match. All catchment configurations and
parameter files are unchanged (`soil_frost` and `soil_frost_band` unset). The band stays available, `[calibration] soil_frost = true` with
`soil_frost_band = [16.5, 43.5]`, for experiments and the diagnostic.
