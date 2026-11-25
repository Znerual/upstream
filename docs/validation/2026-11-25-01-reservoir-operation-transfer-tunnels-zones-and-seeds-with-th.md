# 2026-11-25: Reservoir operation, transfer tunnels, zones and seeds with the water bodies (country model, round 6)


Round 6 of the country calibration (coordinator, 2026-11-24): (1) operating rules of single reservoirs where the purpose
curve is wrong, from published sources, as a plain table the hydropower branch can attach to; (2) the transfer tunnels
that feed the Alpine storage reservoirs; (3) the two zone calibrations and the seed choice again with the water bodies in
the runs. Every choice used 1963-1992 only. Methods: `docs/modules/lakes.md` ("Operation of single reservoirs and
transfer tunnels"), `docs/modules/country.md` (1.3, round 6). Runs in `data/processed/austria/`: `validation-r5-final`
(round 5), `validation-r6-ops` (operation and tunnels, round-5 zones and seeds), `validation-r6-final` (all); zone runs
in `zone-calibration/`, those of round 4 in `zone-calibration-r4/`; seed runs in `seed-selection/`.

### 1. Reservoir operation

`regions/austria/reservoir_operation.csv` (sources in the table; S stated, D derived):

| Reservoir | Before (purpose curve) | Now | Minimum release, m3/s |
|---|---|---|---|
| Ottenstein (Kamp) | Alpine hydropower, 0.25 in March-April | 0.85 all year: held near full for energy, pre-lowering only before floods (OGH 2005) | default |
| Dobra (Kamp) | irrigation | 0.9 all year | default |
| Vranov (Thaya) | flood control, 0.4-0.55 | 0.82: storage zone full, dispatch graph without seasonal curve (Povodi Moravy) | 2.4 (S) |
| Nove Mlyny (Thaya) | flood control | 0.8: storage zone full | 8.0 (S) |
| Dalesice (Jihlava) | Alpine hydropower | 0.9: daily pumped storage | default |
| Brno (Svratka) | flood control | 0.85: storage zone full | 1.266 (S) |
| Vir I (Svratka) | supply 0.9 | unchanged | 0.63 (S) |
| Sylvenstein (Isar) | flood control | 0.3: normal level 752 m (750 m in summer), flood zone free (WWA Weilheim) | default |
| Forggensee (Lech) | Alpine hydropower | 0.15 January-March, 0.4 April, 0.9 May, 1.0 June-September, 0.9 October, 0.5 November, 0.2 December (operating rule 2021: full 1 June-15 October) | default |

No published rule was found for Opatovice, Letovice, Mostiste, the Gosausee and the Bavarian run-of-river chains; they
keep their purpose curves.

### 2. Transfer tunnels

| Tunnel | Into | Intake unit share | Capacity, m3/s | From | Source |
|---|---|---|---|---|---|
| Taschachbach (Pitztal) | Gepatsch | 60.6 of 225.8 km2 | 12.1 | 1964 | Tyrol report "Wirksamkeit alpiner Speicher" |
| Moell transfer from the Margaritze | Mooserboden (with the Wasserfallboden, 166 hm3) | 45.2 of 138.0 km2 | 20 | 1955 | Salzburgwiki, Kraftwerksgruppe Kaprun |
| Goessbach (Malta) | Koelnbrein | 58.2 of 233.6 km2 | 70 (pumps of the Galgenbichl) | 1977 | Maltakraftwerke |

Not modelled for lack of a published capacity or intake catchment: the Pitzbach, Radurschl and Kaunertal-East intakes
(secondary sources only), the Zemmbach tunnel into the Schlegeis, the Salzach headwaters into the Durlassboden and the
other Malta intakes. The Moell transfer moves water from the Drau basin into the Salzach.

### 3. Zones and seeds with the water bodies

| Zone | Objective seeds 1 / 2 / 3, round 6 | Round 4 (without water bodies) | Kept |
|---|---|---|---|
| bavarian-molasse | 0.817 / 0.818 / 0.817 | 0.786 / 0.783 / 0.784 | 3 (served median 0.832) |
| north-east | 0.816 / 0.814 / 0.827 | 0.780 / 0.746 / 0.772 | 2 (served median 0.865 on its one gauge) |

The Bavarian zone takes a rain correction of 0.61 (lower bound 0.6) and a thick, slow aquifer (200 m, drain time 995
days). Seeds that changed against round 4 (score `0.5 * (objective + served median 1963-1992)`): ybbs-opponitz 2 -> 3,
traun-steeg 1 -> 3, kainach-voitsberg 2 -> 3, goellersbach-obermallebarn 3 -> 1; the Kamp keeps seed 1.

### 4. Country model

| Run | Median 1963-1992 / 1993-2023 | Share above 0.5 | Austrian / Bavarian Danube mean r 1993-2023 |
|---|---|---|---|
| round 5 | 0.662 / 0.609 | 69 / 71 % | 0.88 / 0.90 |
| operation and tunnels | 0.666 / 0.617 | 70 / 72 % | 0.88 / 0.90 |
| **round 6 (with zones and seeds)** | **0.662 / 0.624** | 70 / 69 % | 0.89 / 0.91 |

The spin-up converges in 3 cycles; the steady start stops at 400 steps with a storage error of 35 mm (0.2 mm in round
5), from the Bavarian zone's thick aquifer.

Main gauges, round 5 -> round 6:

| Gauge | 1963-1992 KGE | r | alpha | 1993-2023 KGE | r | alpha |
|---|---|---|---|---|---|---|
| Danube at Donauwoerth (12017 km2) | 0.82 -> 0.84 | 0.91 -> 0.92 | 1.02 -> 1.04 | 0.83 -> 0.86 | 0.91 -> 0.92 | 0.99 -> 1.01 |
| Danube at Schwabelweis (32825 km2) | 0.90 -> 0.92 | 0.93 -> 0.93 | 0.98 -> 1.00 | 0.87 -> 0.91 | 0.92 -> 0.93 | 0.95 -> 0.96 |
| Danube at Hofkirchen (45132 km2) | 0.85 -> 0.86 | 0.88 -> 0.88 | 1.06 -> 1.07 | 0.87 -> 0.89 | 0.88 -> 0.89 | 0.98 -> 0.99 |
| Danube at Achleiten (76653 km2) | - | - | - | 0.73 -> 0.74 | 0.89 -> 0.89 | 1.23 -> 1.23 |
| Danube at Aschach (78190 km2) | 0.60 -> 0.61 | 0.89 -> 0.90 | 1.37 -> 1.37 | 0.71 -> 0.72 | 0.88 -> 0.89 | 1.25 -> 1.25 |
| Danube at Kienstock (95970 km2) | 0.76 -> 0.76 | 0.90 -> 0.90 | 1.21 -> 1.21 | 0.80 -> 0.81 | 0.89 -> 0.89 | 1.15 -> 1.15 |
| Danube at Hainburg (104727 km2) | 0.76 -> 0.76 | 0.89 -> 0.89 | 1.20 -> 1.21 | 0.78 -> 0.79 | 0.87 -> 0.88 | 1.16 -> 1.16 |
| Inn at Innsbruck (5772 km2) | 0.84 -> 0.84 | 0.95 -> 0.95 | 1.14 -> 1.14 | 0.88 -> 0.88 | 0.92 -> 0.92 | 1.08 -> 1.08 |
| Inn at Kirchbichl (9310 km2) | 0.76 -> 0.76 | 0.93 -> 0.94 | 1.23 -> 1.22 | 0.83 -> 0.83 | 0.89 -> 0.89 | 1.13 -> 1.12 |
| Inn at Schaerding (25520 km2) | 0.56 -> 0.58 | 0.89 -> 0.89 | 1.40 -> 1.39 | 0.70 -> 0.71 | 0.86 -> 0.86 | 1.26 -> 1.24 |
| Salzach at Golling (3556 km2) | 0.70 -> 0.71 | 0.89 -> 0.89 | 1.28 -> 1.26 | 0.80 -> 0.81 | 0.83 -> 0.82 | 1.09 -> 1.07 |
| Salzach at Oberndorf (6120 km2) | 0.75 -> 0.76 | 0.91 -> 0.91 | 1.23 -> 1.22 | 0.83 -> 0.84 | 0.85 -> 0.85 | 1.06 -> 1.05 |
| Traun at Steeg (615 km2) | 0.84 -> 0.86 | 0.88 -> 0.88 | 1.06 -> 1.04 | 0.80 -> 0.81 | 0.83 -> 0.83 | 1.06 -> 1.03 |
| Traun at Ebensee (1223 km2) | 0.69 -> 0.70 | 0.89 -> 0.89 | 1.27 -> 1.26 | 0.70 -> 0.71 | 0.87 -> 0.86 | 1.25 -> 1.24 |
| Drau at Amlach (4785 km2) | 0.66 -> 0.71 | 0.89 -> 0.89 | 1.32 -> 1.27 | 0.69 -> 0.73 | 0.88 -> 0.87 | 1.28 -> 1.23 |
| Drau at Lavamuend (11043 km2) | - | - | - | 0.64 -> 0.66 | 0.88 -> 0.88 | 1.33 -> 1.31 |
| Kamp at Stiefern (1493 km2) | 0.56 -> 0.61 | 0.66 -> 0.72 | 0.75 -> 0.77 | 0.73 -> 0.79 | 0.76 -> 0.81 | 0.90 -> 0.95 |
| Thaya at Hardegg (2382 km2) | 0.49 -> 0.58 | 0.68 -> 0.75 | 0.65 -> 0.74 | 0.49 -> 0.71 | 0.62 -> 0.77 | 0.69 -> 0.87 |
| Thaya at Raabs (1406 km2) | 0.54 -> 0.57 | 0.72 -> 0.74 | 0.69 -> 0.71 | 0.59 -> 0.65 | 0.78 -> 0.79 | 0.69 -> 0.75 |
| Ischl at Bad Ischl (252 km2) | 0.67 -> 0.62 | 0.79 -> 0.78 | 0.75 -> 0.72 | 0.76 -> 0.71 | 0.84 -> 0.83 | 0.82 -> 0.79 |
| Krems at Imbach (306 km2) | 0.25 -> 0.21 | 0.60 -> 0.60 | 0.66 -> 0.66 | 0.29 -> 0.25 | 0.74 -> 0.74 | 0.65 -> 0.65 |
| Isar at Munich (3220 km2) | -0.36 -> -0.34 | 0.77 -> 0.77 | 2.06 -> 2.06 | -0.08 -> -0.03 | 0.77 -> 0.77 | 1.77 -> 1.75 |

Regions (eHYD office, same gauges), round 5 -> round 6, 1993-2023: Carinthia 0.61 -> 0.63, Bavaria (GKD) 0.84 -> 0.87,
Burgenland 0.50 -> 0.47, Salzburg 0.61 -> 0.59, Lower Austria 0.53 -> 0.52, the others within 0.01; 1963-1992 within
0.02 everywhere.

### 5. Assessment

- The operation table repairs what round 5 broke on the Kamp and the Thaya: Ottenstein and Vranov no longer empty their
  storage every winter (Thaya at Hardegg r 0.68 -> 0.75 in 1963-1992, Kamp at Stiefern 0.66 -> 0.72).
- The tunnels act where they are: the Moell transfer takes summer water out of the Drau (Amlach alpha 1.32 -> 1.27,
  KGE 0.66 -> 0.71). The Taschachbach and Goessbach water stays in the Inn and the Drau and only shifts in time;
  the Danube does not change (Hainburg 0.76 in 1963-1992 and 30-day alpha unchanged). The seasonal excess of the Danube,
  the Inn and the Drau is therefore not a matter of the three published tunnels; the unpublished collector systems
  (Zillertal, Malta) and the reservoirs' real operation are what is left, together with the snowmelt volume of the
  donors.
- The zones gain from calibrating with the water bodies (objectives 0.786 -> 0.818 and 0.780 -> 0.827), the Bavarian
  Danube rises to 0.86-0.92 in 1963-1992. The 1963-1992 median stays at 0.662: the new seeds lose a little on gauges the
  operation table had raised (operation and tunnels alone: 0.666). The 1993-2023 median rises to 0.624.
- The Isar at Munich keeps its volume error (beta 1.67); the Bavarian zone's rain correction at its bound points to the
  forcing or the regionalisation there, not to storage.
