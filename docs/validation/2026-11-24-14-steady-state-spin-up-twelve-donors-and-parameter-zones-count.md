# 2026-11-24: steady-state spin-up, twelve donors and parameter zones (country model, 1,216 units)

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
