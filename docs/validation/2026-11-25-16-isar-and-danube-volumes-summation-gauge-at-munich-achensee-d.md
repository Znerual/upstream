# 2026-11-25: Isar and Danube volumes: summation gauge at Munich, Achensee diversion, published reservoir catchments

Branch `sim/accuracy-eco-hydro`; models in `docs/modules/country.md` and `docs/modules/lakes.md`. Known gaps after round 8:
the Isar at Munich carried 1.67 times the observed volume (1993-2023), the Danube at Hainburg had a seasonal alpha of
1.15. Runs in `data/processed/austria/`: `acc2-baseline` (round 8 reproduced: median KGE 0.664 / 0.631), `acc2-isar-gauge`,
`acc2-isar`, `acc2-storage`, `acc2-final`; donor sensitivity runs `acc2-isar-<donor>`.

### 1. Isar at Munich

**The gauge.** The GKD gauge 16005701 München/Isar (MQ 63.6 m3/s, 1959-2021) measures the Isar channel only: the
Stadtbäche of the Englischer Garten take "max. 32 m3/s bzw. im Mittel rd. 27,3 m3/s" past it and return below at the
Eisbach and the Wehrbach (LfW, Restwasserstudie Isar/München, Materialien 92, 2000). The Isar-Werkkanal returns above
the gauge (Fkm 149.85) and is in it; the Mittlere-Isar-Kanal leaves below it (Oberföhring). GKD publishes the summation
gauge 16005703 "München (virtuell) / Isar mit Stadtbächen" (MQ 91.8 m3/s), which the model's one river per unit
corresponds to. The validation now uses it (`[[validation.gauge]]` with its own raw folder; record in
`data/raw/gkd-bayern-munich-virtual`, CC BY 4.0). No diversion line is added for the Stadtbäche: intake and return lie in
the same 10 km unit.

**The Achensee.** In the terrain model the Achensee drains north into the Isar (Seeache, Walchen, Sylvenstein). Since
1927 its outlet is closed and the lake, with the Ampelsbach and the Seeache springs (1928-29) and the Dürrach,
Kesselbach and Unteraubach (1948-51), feeds the Achenseekraftwerk at Jenbach on the Inn: "Einzugsgebiet 218 km2", about
275 Mio. m3 a year (TIWAG). New diversion line `achensee-jenbach` (supply.toml): from the Achensee unit (171.6 of its
199.7 km2, snapped to the published catchment) to the Inn at Jenbach, design flow 25 m3/s (secondary source; TIWAG
states none), from 1927. Diversions may now end at a river point (`to = {lat, lon}`). The Krün and Rißbach transfers
into the Walchensee stay in the basin (Kochelsee, Loisach, Isar above Munich) and need no line.

**HYRAS precipitation of the Alpine Isar units.** Area mean of the forcing over the 29 units above Munich (3,206 km2):
1,542 mm/yr (1,450 to 1,900 mm on the Alpine units, 1,180 to 1,580 mm in the foreland). The observed water at Munich
with the Stadtbäche and the Achensee water is about 101 m3/s, 1,000 mm on that area, leaving 540 mm of evaporation:
plausible for the Bavarian Alps. The forcing is not what makes the Isar wet. The precipitation corrections of the donor
are: the 13 Alpine Isar units (Karwendel, Wetterstein, Achensee) take the Traun set (snow correction 1.47, rain 1.23,
calibrated on the Dachstein karst, which gains water from outside its topographic catchment); the Isar at Scharnitz,
served by it alone, carries 1.48 of the observed volume with a melt peak of 2.4 times the observed in May.

Sensitivity (not adopted; the donor would be chosen on the gauge it is then judged on): the same 13 units with other
donor sets, 1963-1992 / 1993-2023 KGE:

| Alpine Isar units on | Munich (summation) | Scharnitz | Plattling | Country median |
|---|---|---|---|---|
| traun-steeg (regionalisation) | 0.06 / 0.33 | -1.78 / -1.18 | 0.50 / 0.60 | 0.664 / 0.631 |
| ybbs-opponitz | 0.65 / 0.75 | -0.56 / -0.23 | 0.80 / 0.79 | 0.670 / 0.635 |
| bregenzerach-au | 0.69 / 0.66 | -0.17 / 0.22 | 0.74 / 0.69 | 0.673 / 0.635 |
| oetztaler-ache-tumpen | 0.69 / 0.61 | 0.05 / 0.34 | 0.71 / 0.64 | 0.673 / 0.634 |

### 2. Danube seasonal volume

Monthly ratios simulated / observed, 1993-2023 (round 8): Hainburg 0.94 in January and February, 1.13 in April, 1.11 in
May, 1.14 in September; the Inn at Innsbruck 0.71 in winter and 1.18 in April, at Kirchbichl 0.73 and 1.26, the Salzach
at Oberndorf 0.80 and 1.17, the Enns at Steyr 0.60 in May. The April excess and the winter deficit appear upstream of
every storage plant and on rivers without them: the snowmelt of the Alpine donors starts early and fast, which their
calibration on single catchments does not constrain.

**Storage operation.** New output `country run --reservoir-storage` (mean storage per month from 1993): the hydropower
reservoirs of the model swing by 381 Mm3 between April and October, against about 1,000 Mm3 of published usable volume of
the storage reservoirs in the Danube basin (Koelnbrein 200, Gepatsch 138, Schlegeis 126.5, Mooserboden and
Wasserfallboden 166, Zillergruendl about 87, Finstertal 60, Durlassboden, Tauernmoos, the Malta and Reisseck basins).
Two reasons: the reservoirs receive only the share of their snapped catchment and the three published tunnels, while
their collectors reach far wider (the Finstertal swung by 5 Mm3: 5 km2 snapped against 139 km2 of intakes); and the
release limits, derived from the snapped catchment's mean flow, stop a store from releasing its winter drawdown.
Siltation is not the cause: without it (hydropower reservoirs only) Hainburg's alpha moves from 1.145 to 1.142.

**Change.** `reservoir_operation.csv` takes the published catchment with the collector intakes of the reservoir's unit
(Schlegeis 151 km2 Verbund, Finstertal 139 km2 TIWAG, Gepatsch 279 km2 TIWAG less the modelled Taschach transfer); it
sets the reservoir's share of its unit's water and scales the release limits. Swing of the three: Finstertal 5 -> 34 Mm3,
Schlegeis 64 -> 68, Gepatsch 69 -> 69 (already filled by its whole unit).

### 3. Country validation (`acc2-final`: all three changes)

KGE median 0.666 (1963-1992, 170 gauges) and 0.631 (1993-2023, 219 gauges); round 8 0.664 / 0.631.

| Gauge | KGE 1963-1992 | alpha | beta | KGE 1993-2023 | alpha | beta |
|---|---|---|---|---|---|---|
| Isar at Munich, channel gauge (round 8) | -0.33 | 2.06 | 1.78 | -0.03 | 1.75 | 1.67 |
| Isar at Munich with Stadtbäche (now) | 0.06 | 1.90 | 1.15 | 0.33 | 1.63 | 1.06 |
| Isar at Plattling | 0.41 -> 0.50 | 1.54 -> 1.44 | 0.99 -> 0.94 | 0.53 -> 0.60 | 1.42 -> 1.33 | 0.97 -> 0.92 |
| Danube at Hofkirchen | 0.86 -> 0.87 | 1.07 -> 1.05 | 1.01 -> 1.00 | 0.89 -> 0.89 | 0.99 -> 0.97 | 1.01 -> 0.99 |
| Inn at Innsbruck | 0.88 -> 0.90 | 1.11 -> 1.09 | 1.03 -> 1.03 | 0.94 -> 0.94 | 1.03 -> 1.01 | 1.01 -> 1.01 |
| Inn at Kirchbichl | 0.84 -> 0.82 | 1.16 -> 1.17 | 1.00 -> 1.03 | 0.91 -> 0.90 | 1.04 -> 1.04 | 0.99 -> 1.02 |
| Inn at Schärding | 0.62 -> 0.61 | 1.34 -> 1.35 | 1.12 -> 1.13 | 0.75 -> 0.74 | 1.21 -> 1.21 | 1.06 -> 1.07 |
| Danube at Achleiten | - | - | - | 0.77 -> 0.78 | 1.20 -> 1.19 | 1.05 -> 1.05 |
| Danube at Aschach | 0.64 -> 0.65 | 1.34 -> 1.33 | 1.08 -> 1.08 | 0.74 -> 0.75 | 1.22 -> 1.22 | 1.07 -> 1.07 |
| Danube at Kienstock | 0.78 -> 0.78 | 1.19 -> 1.19 | 1.04 -> 1.04 | 0.82 -> 0.82 | 1.14 -> 1.13 | 1.04 -> 1.04 |
| Danube at Hainburg | 0.78 -> 0.78 | 1.19 -> 1.18 | 1.04 -> 1.04 | 0.81 -> 0.81 | 1.15 -> 1.14 | 1.04 -> 1.04 |

### Reading

- The Isar's volume error was the gauge and the Achensee: against the water that flows at Munich the model carries 1.06
  of the observed volume (1993-2023), 1.15 in 1963-1992 (before, 1.67 and 1.78 against the channel). The Achensee water
  now reaches the Inn, where Kirchbichl rises from 0.99 to 1.02 of the observed volume (its observed record holds that
  water). Plattling, which had the right volume by compensation, falls to 0.92-0.94: the Isar's lower units are a little
  dry.
- The Isar's timing stays poor (alpha 1.6 to 1.9): winter flows 0.54 to 0.62 of the observed, May 1.83. The Traun
  donor's precipitation corrections on the Karwendel units are the main cause (sensitivity table); replacing them by any
  of three other sets raises Munich to 0.61-0.75 and the country median by 0.003 to 0.009. A change of the
  regionalisation (for example not transferring the corrections of a karst donor with external inflow, or a zone for the
  Bavarian and Tyrolean limestone Alps calibrated with the summation gauge) is for a calibration round, split by gauges.
- The Danube's seasonal excess is mostly snowmelt timing (April +13 % at Hainburg, +26 % at Kirchbichl). The storage
  that is published moves it a little (Hainburg alpha 1.146 -> 1.143, Innsbruck 1.032 -> 1.010); the full published
  storage (about 600 Mm3 more swing) would add about 58 m3/s in the winter months against a deficit of about 95 m3/s at
  Hainburg, but the collectors' catchments and capacities of Malta, Kaprun and the Zillertal are not published.
