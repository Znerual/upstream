# 2026-12-23: Outage model: pick-up rate, islands, outages from the simulated weather

Follows the outage entry 2026-12-23-07 ("Outage model against recorded blackouts and the outage statistics"; the economy prototype entry carries the same date number). The model of `docs/modules/outage.md` is off by default; with the switch off a campaign writes the same saves as before (below).

## Restoration

Changed: the pick-up rate of the load 0.08 in place of 0.11 per hour; in an island without the interconnected system the load may grow by at most 20 % of the running generation per hour (steps of 5 %, every
15 min as in Portugal's two islands); a neighbour that is dark too gives voltage after 6 h. No value was fitted to the three events. 200 seeds.

| Event | Hour | Recorded | Before | 0.08 only | 0.08 and islands |
|---|---:|---:|---:|---:|---:|
| Italy 2003, share of the load | 6.5 | 50 % | 45 % | 35 % | 30 % |
| | 10 | 70 % | 73 % | 62 % | 57 % |
| | 15 | 99 % | 97 % | 97 % | 95 % |
| Italy, not supplied, GWh | | 177 | 200 | not run | 247 |
| Spain 2025, MW | 2.95 | 1,952 | 1,951 | 1,617 | 997 |
| | 4.35 | 3,303 | 5,686 | 4,330 | 3,603 |
| | 5.72 | 6,809 | 9,654 | 7,290 | 6,536 |
| | 7.42 | 9,566 | 13,471 | 11,310 | 10,515 |
| | 10 | 14,760 | 17,389 | 16,764 | 15,973 |
| Portugal 2025, MW | 6.05 | 120 | 2,473 | 1,872 | 1,644 |
| | 7.47 | 376 | 3,250 | 2,623 | 2,387 |
| | 8.4 | 715 | 3,637 | 3,139 | 2,899 |
| | 9.03 | 1,244 | 3,867 | 3,431 | 3,191 |
| | 11.82 | 4,237 | 4,727 | 4,207 | 3,998 |

Spain is now within 10 % after the first recorded hour, Italy is too slow: one rate does not serve both. **Portugal fails as before**, in five of six hours.

**Why Portugal fails.** The last column has Spain's voltage at the recorded 6.05 h as a boundary condition. With the recorded start hours of its two black-start plants as well (3.7 and 4.9 h, after trips, failed
restarts and a blocked breaker) the model gives 766, 1,481, 1,974, 2,272 and 3,193 MW. If besides no other plant runs before the connection to Spain: 172, 691, 1,169, 1,471 and 2,492 MW. So about half of the gap is the late start of the two
plants, and half is that other plants stayed off in the islands. The first is bad luck that the model draws too rarely (its failures are independent and end after an hour); the second is an operating decision without a
source to generalise from. Afterwards the record grows faster than 8 % per hour. Neither was added as a rule.

**Austria**, nationwide in winter: 25 / 50 / 99 % of the load after 5.0 / 8.0 / 14.2 h with live neighbours (67 GWh, 443 million EUR), 5.3 / 8.5 / 15.1 h with dark ones (73 GWh, 463 million EUR); before 11.0 and
11.4 h. Reservoirs at 1 %: 15.1 h; empty: 15.9 h, 80 GWh, 489 million EUR. The 8 plants without a named source stay off (`use_rule_plants`); with them 15.3 h.

## Outages from the weather

`upstream-godot/examples/outage_weather_fit.rs`: daily weather of 839 units, hourly wind shapes, people of 2011, against the customer minutes that exceptional events added (E-Control; 2005 to 2022 read from the
chart, about +-1 min; 2023 from the text). Two free numbers, the lost share per index of storm and of wet snow.

| Fitted on | Storm | Wet snow | Fitted years: r, minutes | Other years: r, minutes |
|---|---:|---:|---|---|
| odd years 2005-2023 (used) | 0.492 | 0.0113 | 0.93, 12.6 against 11.4 | 0.77, 10.3 against 10.0 |
| even years 2006-2022 | 0.621 | 0 | 0.85, 10.9 against 10.0 | 0.89, 13.3 against 11.4 |

With the limits and the seeded spread of the game (200 seeds) the model gives 10.8 minutes a year in the odd years (r 0.92) and 8.7 in the even ones (r 0.77), about 21 mostly small events a year.
Best years: 2007 (Kyrill) 27 against 32, 2017 (Herwart) 23 against 22. Worst: 2008 18 against 34, 2023 17 against 29, 2022 8 against 16 (thunderstorms of August, not in daily weather), 2020 21 against 12.

- The wet snow rests on few years: the even ones ask for none. Its share is hardly known.
- **By cause no fit is possible**: E-Control publishes minutes with and without exceptional events, and causes only as shares of the number of interruptions (2023 to 2025).
- The weather of the package ends in 2023, so 2024 and 2025 are not tested; their snow and flood events are.
- Floods and heat are not calibrated.
- The form of the storm index (Klawa and Ulbrich 2003) was taken from citations; the paper was not read.

## In the game

Austrian package, both switches on, from 2015 to autumn 2021 without decisions (`upstream-godot/examples/outage_seasons.rs`). The hourly balance begins in 2015, and so do the outages.

- 27 seasons, 4 of them without an outage; up to 23 weather outages in a season, up to 2.7 GWh and 18 million EUR (spring 2017). One nationwide blackout by an external cause (summer 2021): 53 GWh,
  348 million EUR, all supplied after about 16 h. The balance itself never gave a collapse by stress in these years.
- Water: four seasons with a forced collapse each, 2016 to 2017. In the last one the households lose 26,534 m3 for want of electricity, with emergency power in every town 2,542 m3 (ignored test `real_blackout`).
- Economic model: tested on its small country with a closed share handed in through the season summary; no run of the Austrian economy with outages yet.
- Time of the outage part of a season with the hourly balance it needs: 4.5 to 9.9 ms in the four seasons without an event, up to 13 ms with 23 events, on a busy machine. The target of 5 ms without an event is **missed** in three of the four; that of 50 ms with one is met. The model alone takes 0.002 to
  0.07 ms, so the time goes into the balance and the weather of the units.

Saves (`save_check compare`, MessagePack, SHA-256): against a build of main (c61141c) identical files in two cases, 1950 with all switches off and 2015 with the hourly balance on and the outages off. With outages on, a
campaign continued from a save for five seasons is identical to the uninterrupted one.
