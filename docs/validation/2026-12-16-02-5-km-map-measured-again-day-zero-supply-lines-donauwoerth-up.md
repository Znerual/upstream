# 2026-12-16: 5 km map measured again: Day Zero, supply lines, Donauwoerth, upper Mur, nitrate, groundwater bodies

Question: the 5 km map (entry of 2026-11-25) had four weak points: Day Zero seasons in the 1990s, a lower KGE at Donauwoerth, a
dry upper Mur, and reach nitrate 2 to 4 times the 10 km map; the groundwater bodies were never compared. What is left after the
work of three weeks, and what comes from the resolution? No parameter was calibrated at 5 km and none has a value for one map.

**Discharge.** `country run`, same code and parameter sets, medians of KGE in 1963-1992 / 1993-2023:

| Gauges | 10 km | 5 km |
|---|---|---|
| All scored on the map | 0.665 (170) / 0.619 (219) | 0.667 (240) / 0.646 (296) |
| Scored on both maps | 0.666 / 0.622 | 0.702 / 0.661 |
| On both, outlet within 5 % of the gauge's area (94 / 123) | 0.682 / 0.672 | 0.721 / 0.714 |

**Day Zero.** Passive campaign (`real_campaign_report_of_a_passive_player`, seed 1, `UPSTREAM_DEV_KEEP_OFFICE=1`, CPU path) to 2025,
304 seasons, on the packages of 2026-12-15: no Day Zero season on either map, no season in which the capital lacks water, 99.7 %
of the public demand served in the 1990s (98.5 % in the run of 2026-11-25). The 11 seasons of the earlier run cannot be
reproduced; the code and the parameter sets have changed since, and which change removed them was not traced.

The cause suspected then was real, though, and is now removed: the supply lines. A spring line drew on the unit under its source
point. The three points of the I. Hochquellenleitung lie on 201 km2 of 10 km units and 67 km2 of 5 km units, the
Klaefferquelle of the II. on 160 and 59 km2. What both lines can deliver (monthly mean spring flow of the units in 1950-2023, at most
the capacity), 1,000 m3 per day:

| | Published capacity | 10 km, January / year | 5 km, January / year |
|---|---|---|---|
| Units under the points | 437 | 339 / 364 | 170 / 254 |
| Spring catchments (new) | 437 | 434 / 433 | 430 / 430 |

The capital got its full demand all the same, so other sources (its wells, the river, the groundwater works) covered what the
springs did not: a supply that depends on the map, with less margin on the finer one. A line now names
the area of its spring catchments (Vienna: 675 km2 of protected areas, shared by capacity; docs/modules/country.md, 6.2), the
same rule on both maps. Passive campaign with it:

| Passive campaign 1950-2025 | 10 km before | 10 km after | 5 km before | 5 km after |
|---|---|---|---|---|
| Day Zero seasons | 0 | 0 | 0 | 0 |
| Seasons with a shortage in the capital | 0 | 0 | 0 | 0 |
| Public demand served, 1990s / 2020s, % | 99.7 / 99.6 | 99.7 / 99.6 | 99.7 / 99.6 | 99.7 / 99.6 |
| Debt at the end of the record, MEUR | 4,235 | 4,235 | 4,524 | 4,533 |

("After" includes the corrected industry table and the lake report below.) The campaign scores do not move: the change corrects
where the capital's water comes from, not how much it gets. It is not the fix of the Day Zero seasons.

**Donauwoerth is no weakness of the 5 km map.** On the 10 km network the gauge (12,017 km2) is scored above the mouth of the
Woernitz (10,294 km2). With the Woernitz added the 10 km map has KGE 0.743 / 0.775 and volume ratios 1.21 / 1.19, the 5 km
map (12,021 km2) 0.744 / 0.774 and 1.20 / 1.19. Both carry about 19 % too much water. The Bavarian zone was calibrated against this
gauge on the 10 km units, so without the water of the Woernitz; that is an open point of the zone, on both maps.

**The upper Mur is equally dry on both maps.** Zeltweg (2,958 km2) is scored at 3,348 km2 on the 10 km network and at 2,758 km2
on the 5 km network: volume ratios 0.87 and 0.72, per area 0.77 on both. With the flow scaled to the gauge's area KGE is
0.63 / 0.52 at 10 km and 0.66 / 0.56 at 5 km. The other gauges of the valley are better on the 5 km map (Kendlbruck, Gestuethof,
St. Georgen, St. Michael, Moertelsdorf, Bruck: +0.01 to +0.10). The deficit (ratios 0.62 to 0.81 above Zeltweg) is one of the precipitation or the
donors and open on both maps. `compare_country_validation.py --max-area-error` keeps such pairs out of a comparison.

**Reach nitrate: two errors, and one limit.** The two reaches behind nearly all maxima from 1960 on were wrong on their own account:

- Unit 1793 (Wuerm, Munich; up to 110 mg/L nitrate-N) and its 10 km parent 444 (212 mg/L in 1955): the unit has a lake of
  0.4 hm3, empty at the end of most seasons on the 10 km map, and the report gave the lake's mass over its last cubic metres. The mass
  balance was right. Reported now is the water that leaves (9 mg/L in the season of the 212).
- Unit 2067 (30 km2 near Wels; up to 188 mg/L): the register's old record of the Chemiepark Linz lies there, 37 km from the works,
  with up to 518 t of nitrogen a year. The same works loads the Danube under its newer id. Records with one national id are
  joined now.

Highest season mean of any reach, mg/L nitrate-N:

| | 1950s | 1960s | 1970s | 1980s | 1990s | 2000s | 2010s | 2020s |
|---|---|---|---|---|---|---|---|---|
| 10 km before | 212 | 45 | 26 | 14 | 14 | 12 | 12 | 12 |
| 10 km after | 119 | 45 | 26 | 14 | 14 | 12 | 12 | 12 |
| 5 km before | 188 | 110 | 107 | 72 | 57 | 52 | 51 | 51 |
| 5 km after | 126 | 66 | 40 | 31 | 39 | 23 | 26 | 26 |

The maximum of the 5 km map is still 1.5 to 2.7 times that of the 10 km map from the 1960s on. From 1970 it is one reach, unit 303: a
stream of 30 km2 and 0.07 m3/s on average at Jaromerice nad Rokytnou, which takes the waste water of 9,900 people. On the
10 km map the same plant discharges into unit 81 (575 km2 at its outlet). Whether the stream reaches 26 mg/L was not compared with
measurements. The maxima of the 1950s and 1960s lie in streams of about 1 l/s.

**Headwaters that fall dry.** Share of the area whose reach is dry (below 0.1 l/s/km2) on more than a tenth of the
days, 1950-2023: Bavarian molasse 10 % at 10 km and 24 % at 5 km, Kamp 24 and 30 %, Lafnitz 5 and 12 %, Gurk 6 and 12 %, Oetztal
27 and 51 %, Grosse Rodl 1 and 6 %, Traun 1 and 8 %. The likely reason: the groundwater of a small headwater unit flows to its
neighbours below the stream, while a 10 km unit holds the spring as well as the stream that it feeds; high units are also
frozen for months. The few litres per second that remain carry the
concentration of the soil water. This comes from the resolution and the calibrated transmissivity and is a limit of the map: a single
headwater of 5 km units is not to be read as a gauge.

**Groundwater nitrate against the GZUEV bodies** (2015-2019, mg/L nitrate-N; units of the 10 km bodies, at 5 km their children,
weighted by area; score: mean absolute logarithm of model over observation), packages of 2026-12-15 (the scores are the same
after the corrections):

| Body | Observed | 10 km | 5 km (range of the units) |
|---|---|---|---|
| Marchfeld | 11.0 | 14.1 | 14.5 (13.3-16.1) |
| Weinviertel March | 11.3 | 10.8 | 11.7 (7.5-17.6) |
| Wulkatal | 14.3 | 13.2 | 13.3 (7.5-16.5) |
| Suedl. Wiener Becken | 5.9 | 12.6 | 10.5 (0.7-16.0) |
| Traun-Enns-Platte | 8.5 | 4.9 | 4.7 (1.6-5.7) |
| Leibnitzer Feld | 7.5 | 2.7 | 2.8 (1.8-3.7) |
| Inntal | 2.2 | 1.5 | 2.0 (0.2-2.9) |
| Zentralzone Tirol | 0.7 | 2.4 | 2.7 (2.3-3.5) |
| Parndorfer Platte | 20.6 | 9.2 | 10.5 (6.8-17.5) |
| Weinviertel Danube | 7.1 | 15.8 | 15.8 (15.8-15.8) |
| Seewinkel | 7.5 | 13.1 | 15.6 (9.0-24.9) |
| Tullnerfeld | 4.9 | 14.6 | 14.2 (13.5-14.7) |
| Grazer Feld | 6.2 | 3.4 | 3.1 (1.1-6.1) |
| Klagenfurter Becken | 3.3 | 5.4 | 5.4 (2.5-7.0) |
| Rheintal | 1.1 | 2.0 | 2.0 (1.5-2.8) |
| Score, choosing half (first eight) | | 0.54 | 0.50 |
| Score, reporting half | | 0.71 | 0.72 |

Equal on both maps within the scatter: too much in the Vienna basin, the Seewinkel and the Tullnerfeld, too little in the
gravel bodies of the south-east.

**Run time and memory** (`real_campaign_season_time`, the first 8 seasons, CPU path, 3 threads, machine shared with other runs; in
brackets 2026-11-25, 6 threads):

| | 10 km | 5 km |
|---|---|---|
| Season, mean, s | 0.94 (1.0) | 4.4 (4.5) |
| Load without flood-record cache, s | 86 | 486 (412) |
| Preview of a reservoir, s | 13 (17) | 60 (67) |
| Peak memory with the preview, GB | 3.6 (3.5) | 11.6 (11.5) |
| Peak memory of the passive campaign, GB | 2.0 | 5.9 |

The 11.5 GB are the ensemble of a preview; playing seasons alone takes half. The passive campaign to 2025 with the debug output took
39 and 49 minutes at 5 km.
