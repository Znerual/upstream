# 2026-12-26: Line times from the timetable of 2024 and a smaller load constant

Protocol before the runs: `docs/research/mobility-model.md`, section 11; every figure in 11.1. 51 of 55 railway lines at home take the mean time of the trains of 2024, the rest keeps an estimate (column `time` of `links.csv`). `rail_delay` 0.02 to 0.002: the Austrian train runs refute the larger value, the sign is open.

| Figure | Record | Before | After |
|---|---|---|---|
| Klimaticket, railway 2019 to 2023, settled | +9.0 % | +21.2 % | +21.4 %, still **failed** |
| Railway 2008 to 2015 / 2015 to 2019 / 2019 to 2024 | +18.0 / +11.6 / +12.8 % | +14.8 / +8.9 / +18.3 % | +13.8 / +8.9 / +18.8 %, the last still **failed** |
| Car 2017 to 2024 | -2.1 % | +3.4 % | +3.4 %, still **failed** |
| Koralm railway, first season / settled | 7,000 / 10,000 | 7,030 / 11,224 | 5,876 / 9,567 |
| New western line, added passengers in 2014 | 9,600 | 10,245 | 9,270, passed |

**Decision.** Both kept: a record replaces a guess. No failed check was repaired. The other failures stay as documented (long-distance punctuality 25.0 against 17.7 %; 16 of 48 estimated line times within 10 %).

**Check with the timetables of all operators** (section 13 of the research page, protocol before the evaluation, offline only): times of 2026 within 10 % on 40 of 48 lines (passed), trains by line within 25 % on 15 of 49 (**failed**), bus and tram between nodes 41 km/h in the west (passed) and 27 in the east (**failed**, 35 in use), inside a node 29 in the west and 36 in the east (**failed**, 20 in use) and 19 in Vienna (passed). Nothing was changed by it; no value of these files is in the game.

The texts of the views that quote the growth now say 19 % (before 18 %) from 2019 to 2024; 21 % for the ticket stays. The hours lost on roads without a count do not fall by this round: it changes the loss of trains only.
