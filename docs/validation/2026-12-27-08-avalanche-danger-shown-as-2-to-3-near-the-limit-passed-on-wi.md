# 2026-12-27: Avalanche danger shown as 2 to 3 near the limit: passed on winter 2025/26; law with less weight on small snowfalls given up

Command: `uv run --project pipeline python -I pipeline/avalanche_band.py fit`, `download`, `test`. Protocol (commit 6c3c5472, before any fit), freeze (e88cd3c2, before the ratings were downloaded) and all tables: `docs/research/avalanche.md`, section 27. **The levels do not change. New: the display "2 to 3".**

**Is the excess of level 3 an error of the snowfall?** No. At 49 stations of GeoSphere Austria the false days with 5 to 20 mm of model snowfall in three days have 0.98 of the model's snowfall, the right days at level 3 or 4 1.01. The rank correlation of the excess is 0.17 with the bias of the snowfall and 0.07 with the distance to the nearest station (0.5 would have stopped the step).

**Step A, a law in which small snowfalls count less and dry days have terms of their own: given up without a test.** Tyrol, winters 2021/22 to 2024/25 left out in turn, 21,600 region days:

| | Same level | Missed days below 5 mm | False days at 5 to 20 mm |
|---|---|---|---|
| Present law | 55.26 % | 1,762 | 2,346 |
| Best of four variants | 54.46 % | 1,768 | 2,090 |
| Asked for | 56.26 % | at most 1,410 | at most 1,877 |

**Step D, levels 2 and 3 within 0.495516 of the limit between them are shown as "2 to 3": passed.** Winter 2025/26, all services, used once: 18,890 region days, 4,721 at level 3 or 4 on 90 days, 529 at level 4 on 20 days.

| | Result | Asked for | |
|---|---|---|---|
| D1 Region days marked | 16.3 % | 5 to 25 % | met |
| D2 False days among the marked | 43.1 % (705 of 1,636) | at least a third | met |
| D3 Bulletin 2 or 3 on the marked days | 86.2 % (2,653 of 3,078) | at least 80 % | met |
| D4 Bulletin inside the shown range; single level the same | 64.4; 58.2 % (4.9 points more in 90 % of the samples) | 4 points more; 3 in the samples | met |
| D5 Single level right: marked; other days | 48.3; 60.1 % | 5 points less | met |
| D6 Bulletin 2; 3 on the marked days | 53.9; 32.3 % | 10 % each | met |

**The present law on that winter:** the same level on 58.2 %, level 3 or 4 on 23.7 against 25.0 % (no excess in this winter), level 4 on 1.5 against 2.8 %, 158 of 529 days at level 4 found with 45 % false alarms.

**Limits.** The thresholds were set with the winters to 2024/25 known. More than half of the errors between 2 and 3 are not marked. The mark is weaker in Upper and Lower Austria (69 and 52 % at 2 or 3, on 137 marked days). It is not kept in a save.

**In the game.** The marks of the Rust model equal those of the frozen script (checked on the weather of 1993 to 2026). Saves and campaigns equal those of main byte by byte (merge gate).
