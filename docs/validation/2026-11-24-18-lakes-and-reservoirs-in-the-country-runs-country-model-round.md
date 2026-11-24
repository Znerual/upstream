# 2026-11-24: Lakes and reservoirs in the country runs (country model, round 5)


Round 5 of the country calibration (coordinator, 2026-11-24): the seasonal storage that round 4 found missing on the
Danube, added to the country runs as the lakes and reservoirs of the game package, with the same simulation code. No
parameter was fitted; every check that steered a change used 1963-1992. Methods: `docs/modules/country.md` (1.3, "Lakes
and reservoirs in the country runs"), `docs/modules/lakes.md` ("Share"). Runs in `data/processed/austria/`:
`validation-r4-final` (round 4), `validation-r5-final` (with the water bodies); the table in `waterbodies/`.

### 1. What changed

- **Water body table of the extended domain.** The game package's 78 lakes and 29 reservoirs came from the 909-unit
  network of the layers merge. The `waterbodies` step (HydroLAKES, CC BY 4.0; GDW, CC BY 4.0; GLOBathy, CC BY 4.0;
  national volumes of five Upper Austrian lakes) now runs on the 1,216 units: 540 candidates in the box, 288 on the
  network, 189 kept (one per unit), 120 lakes and 69 reservoirs, 26 of them built after 1950. The Bavarian lakes of the
  domain are in it (Chiemsee, Tegernsee, Walchensee, Waginger See; the Forggensee and Sylvenstein reservoirs); the
  Ammersee and Starnberger See lie above the Amper cut at Inkofen and come with its observed inflow. The step now runs
  before the country runs.
- **Country runs place them as the game does** (`country run --waterbodies`, `WaterbodySchedule`): the bodies of the
  first forcing year before the spin-up, later dams empty in their construction year; the calendar follows the dates.
- **Operation**: by purpose, from the existing rule curves (`regions/common/waterbodies.toml`); the hydropower storage
  curve fills with the melt (25 % of the live storage in March and April, full in August and September) and draws down
  in winter. The hydropower branch has not landed; its operation can replace the curve.
- **Side-stream share** (found on the first run, below): a body receives `min(1, snapped / outlet area)` of its reach's
  water, the rest bypasses it (`RiverNetwork::set_waterbody_share`, set at placement; the game too).

### 2. The side-stream share

The first run routed every reach through its body. On the Bavarian Danube the r of 1963-1992 fell from 0.91 to 0.71 at
Donauwoerth and from 0.87 to 0.69 at Hofkirchen; a run with the lakes only reproduced it, one with the reservoirs only
did not. Unit 220, the Danube at Donauwoerth (12,004 km2 at its outlet), holds a 0.4 km2 lake on a 137 km2 side stream
whose weir (2 m wide) was sized for that stream: the Danube had to pass it, and the lake became a seasonal store of
the Danube. The same placement held the Alpine storage reservoirs, which sit on side streams of their 50 km2 units
(Gepatsch 104 of 178 km2, Mooserboden 19 of 1,511 km2, Finstertal 5 of 882 km2), so dropping such bodies was no option.
With the share, the Bavarian Danube is back (Donauwoerth r 0.91) and the gains elsewhere stay, smaller than with the
false store (Hainburg 0.76 instead of 0.83 in 1963-1992).

### 3. Country model

| Run | Median 1963-1992 / 1993-2023 | Share above 0.5 | Austrian / Bavarian Danube mean r 1993-2023 |
|---|---|---|---|
| round 4 | 0.645 / 0.602 | 69 / 68 % | 0.88 / 0.89 |
| **round 5** | **0.662 / 0.609** | 69 / 71 % | 0.88 / 0.90 |

Main gauges, round 4 -> round 5:

| Gauge | 1963-1992 KGE | r | alpha | 1993-2023 KGE | r | alpha |
|---|---|---|---|---|---|---|
| Danube at Donauwoerth (12017 km2) | 0.82 -> 0.82 | 0.91 -> 0.91 | 1.04 -> 1.02 | 0.83 -> 0.83 | 0.91 -> 0.91 | 1.02 -> 0.99 |
| Danube at Schwabelweis (32825 km2) | 0.90 -> 0.90 | 0.92 -> 0.93 | 1.03 -> 0.98 | 0.87 -> 0.87 | 0.91 -> 0.92 | 1.00 -> 0.95 |
| Danube at Hofkirchen (45132 km2) | 0.81 -> 0.85 | 0.87 -> 0.88 | 1.14 -> 1.06 | 0.85 -> 0.87 | 0.87 -> 0.88 | 1.06 -> 0.98 |
| Danube at Achleiten (76653 km2) | - | - | - | 0.65 -> 0.73 | 0.88 -> 0.89 | 1.32 -> 1.23 |
| Danube at Aschach (78190 km2) | 0.52 -> 0.60 | 0.88 -> 0.89 | 1.45 -> 1.37 | 0.63 -> 0.71 | 0.87 -> 0.88 | 1.33 -> 1.25 |
| Danube at Kienstock (95970 km2) | 0.69 -> 0.76 | 0.89 -> 0.90 | 1.29 -> 1.21 | 0.73 -> 0.80 | 0.88 -> 0.89 | 1.23 -> 1.15 |
| Danube at Hainburg (104727 km2) | 0.69 -> 0.76 | 0.88 -> 0.89 | 1.28 -> 1.20 | 0.72 -> 0.78 | 0.86 -> 0.87 | 1.23 -> 1.16 |
| Inn at Innsbruck (5772 km2) | 0.79 -> 0.84 | 0.95 -> 0.95 | 1.19 -> 1.14 | 0.84 -> 0.88 | 0.92 -> 0.92 | 1.13 -> 1.08 |
| Inn at Kirchbichl (9310 km2) | 0.70 -> 0.76 | 0.94 -> 0.93 | 1.29 -> 1.23 | 0.77 -> 0.83 | 0.90 -> 0.89 | 1.21 -> 1.13 |
| Inn at Schaerding (25520 km2) | 0.47 -> 0.56 | 0.89 -> 0.89 | 1.50 -> 1.40 | 0.61 -> 0.70 | 0.86 -> 0.86 | 1.35 -> 1.26 |
| Salzach at Golling (3556 km2) | 0.68 -> 0.70 | 0.89 -> 0.89 | 1.30 -> 1.28 | 0.79 -> 0.80 | 0.83 -> 0.83 | 1.11 -> 1.09 |
| Salzach at Oberndorf (6120 km2) | 0.72 -> 0.75 | 0.91 -> 0.91 | 1.26 -> 1.23 | 0.82 -> 0.83 | 0.85 -> 0.85 | 1.10 -> 1.06 |
| Traun at Steeg (615 km2) | 0.74 -> 0.84 | 0.85 -> 0.88 | 1.20 -> 1.06 | 0.65 -> 0.80 | 0.78 -> 0.83 | 1.26 -> 1.06 |
| Traun at Ebensee (1223 km2) | 0.53 -> 0.69 | 0.89 -> 0.89 | 1.44 -> 1.27 | 0.50 -> 0.70 | 0.86 -> 0.87 | 1.47 -> 1.25 |
| Drau at Amlach (4785 km2) | 0.63 -> 0.66 | 0.89 -> 0.89 | 1.36 -> 1.32 | 0.65 -> 0.69 | 0.88 -> 0.88 | 1.33 -> 1.28 |
| Drau at Lavamuend (11043 km2) | - | - | - | 0.58 -> 0.64 | 0.87 -> 0.88 | 1.39 -> 1.33 |
| Isar at Munich (3220 km2) | -0.49 -> -0.36 | 0.77 -> 0.77 | 2.23 -> 2.06 | -0.19 -> -0.08 | 0.77 -> 0.77 | 1.92 -> 1.77 |

Median per region (eHYD office; same gauges), round 4 -> round 5: Carinthia 0.64 -> 0.66 / 0.59 -> 0.61, Upper Austria
0.63 -> 0.65 / 0.57 -> 0.61, the Danube (viadonau) 0.69 -> 0.76 / 0.73 -> 0.79, Bavaria (GKD) 0.79 -> 0.82 / 0.82 -> 0.84,
Lower Austria 0.53 -> 0.50 / 0.55 -> 0.53; the others unchanged within 0.01. Largest losses in 1963-1992: the Kamp at
Stiefern 0.67 -> 0.56 and the Thaya at Hardegg 0.59 -> 0.49 (Ottenstein on the Kamp with the Alpine hydropower curve,
Vranov on the Thaya with the flood-control curve: neither curve fits these plants), the Ischl at Bad Ischl 0.76 -> 0.67
(Wolfgangsee outflow damped below the observed alpha).

Decomposition (1963-1992, as in round 4): Danube at Hainburg alpha 1.20 (30-day means 1.23, rest 1.12; round 4 1.27
and 1.28), annual maxima 1.09 of the observed (1.17), Richards-Baker index 0.055 against 0.075; Inn at Schaerding 1.40
(1.38 / 1.38); Drau at Amlach 1.32 (1.35 / 1.06).

### 4. Assessment

- The lakes carry the country median (1963-1992: lakes alone 0.666, reservoirs alone 0.645, both 0.662), the Traun
  above all (Ebensee alpha 1.44 to 1.29 with the lakes alone, 1.27 with both; Steeg 1.20 to 1.06). On the Danube both
  add up: Hainburg 0.69 to 0.73 with the lakes, 0.72 with the reservoirs, 0.76 with both; the storage reservoirs make
  the gains of the Inn at Innsbruck (0.79 to 0.84) and the Drau (0.63 to 0.66). No gauge of the Danube or the Inn loses r.
- The seasonal excess is smaller but not gone (Hainburg 30-day alpha 1.23, Schaerding 1.38, Amlach 1.35). The storage
  reservoirs see only the share of their own catchment: the transfer tunnels that feed Gepatsch, Mooserboden,
  Koelnbrein and the Zillertal reservoirs from neighbouring valleys are not in the model, and one body per unit drops
  the Wasserfallboden. The hydropower agent's operation and the transfers are the next step for the Inn and the Drau.
- The Isar at Munich improves through the Sylvenstein and Walchensee but keeps its volume error (beta 1.81): that is the
  forcing or the zone, not storage.
- Lower Austria loses a little through the generic rule curves of Ottenstein and Vranov.
