# 2026-11-24: country model with the returning rivers (extended domain)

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
