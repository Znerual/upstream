# 2026-12-18: Debris flows: multi-day rain threshold fitted to the torrent event cadastre

Question: does the debris-flow trigger of the game (50 mm of rain in a day from May to October on units whose reach gradient is at
least 8 %) fire where and when debris flows happen, and do the hourly hours of the rain cascade help?

Record: the event cadastre of the Austrian torrent and avalanche control service (BFW/WLV "Ereignisse", INSPIRE GeoPackage, read on
2026-12-18; licence not confirmed, so it is used for the fit and this check only and nothing of it is distributed). 5,781 events of
the type "Wasser: Murgang"; 2,034 of 1961-2023 carry a real date (not 1 January), on 888 days. Every event was placed on the unit
of the country maps under its point (EPSG:3035, 200 m label grid). A trigger on day t counts for an event on day t or t+1 (an
evening storm on the 07:00 to 07:00 rain day). Rain: the forcing of the maps; hours: the cascade of the game with its seed.

The old rule caught none of the 856 events of 1961-1992 on the 10 km map: the filter kept 1.6 % of the units with events, because
the reach gradient of a 10 km unit is that of its main river. The units with events have a median mean elevation of 1,560 m; 96 %
of the events lie on units of at least 700 m.

Rules fitted on 1961-1992 to the recorded number of unit days with events (1,039 on the 10 km map), checked on 1993-2023:

| Rule (10 km map, April-November, units of at least 700 m) | Events caught 1961-1992 | 1993-2023 | Yearly counts, r 1961-1992 | 1993-2023 |
|---|---:|---:|---:|---:|
| Rain of the day, 86 mm | - | 3.6 % | - | 0.38 |
| Hourly windows 1 to 72 h of the cascade, `I = a D^-0.8` | - | 2.6 % | - | 0.34 |
| Hourly windows 24 to 72 h of the cascade, `a D^-0.5` | 3.7 % | 3.6 % | 0.59 | 0.40 |
| Daily sums of 1, 2 and 3 days, `a D^-0.5` (one `a`) | 3.6 % | 3.9 % | 0.52 | 0.39 |
| Daily sums of 1, 2 and 3 days, `a D^-0.5`, `a` by unit area (adopted) | 3.8 % | 4.4 % | 0.56 | 0.34 |

Exponents of 0.3 to 0.7 caught 3.1 to 3.9 % in 1961-1992; 0.5 was kept for its balance of hits and yearly agreement. The global
threshold of Guzzetti et al. (2008, Landslides 5, 3-17) has 0.44. At twice the recorded count the hit rates rise to 4.6 to 5.3 %
and the yearly agreement falls (r 0.33 to 0.46).

The adopted rule: `a` = 20.7 mm/h for a unit of 107.6 km2 (the mean 10 km unit), times `(A / 107.6)^-0.155`; the area exponent
makes the 5 km map (27.4 km2 a unit) trigger as often as the events recorded on its units. 5 km map: 33 and 52 triggers a year in
1961-1992 and 1993-2023, 1.8 % and 2.8 % of the events caught, yearly counts r 0.61 and 0.40. 10 km map: 29.6 and 38.3 triggers a
year (the old rule about 43).

Reading: the trigger now fires in the right number, season, region and years; it cannot pick the torrent, because a unit holds
many and the cadastre records only damaging events. The hours of the cascade add no skill: it draws the hours of a day at random
for the day's total, so the short windows carry noise. The multi-day windows carry the information (soaked ground after steady
rain). `docs/modules/hazards.md`, section 2.
