# 2026-12-25: Avalanches: held-out great winters and bulletins, wind from terrain, checked constants

Command: Python scripts in the working copy (`data/logs/avalanche/scripts/`: `wind2.py`, `crest.py`, `snowpack.py`, `levels2.py`, `release2.py`, `greatwinters.py`; not versioned, no code of the game changed). Protocol and all results: `docs/research/avalanche.md`, sections 11 and 12. The protocol was committed before the comparisons (7132d73).

**Question.** Why are the great avalanche winters 3 to 5 times too low, does a wind factor from terrain hold at other stations, and does the danger level hold on bulletins never seen?

| Test | Required | Result | Outcome |
|---|---|---|---|
| Held-out great winters, median of the draws within a factor of 2 of the record | 5 of 7 | 3 of 7 | **failed** |
| Held-out winters, record in the 90 % spread of the draws | 10 of 12 | 8 of 12 | **failed** |
| Wind factor from terrain at held-out stations, rms of the logarithm of the 90 % quantile | below 0.483 (height alone) | 0.434 | passed |
| Gain of drift with that wind, same danger level in Tyrol, development winters | above 0 | 1.6 points (0.5 to 2.6) | passed |
| The same wind against the old factor by height | none set | -0.7 points (-1.7 to 0.6) | no gain |
| Held-out bulletins 2006/07 to 2009/10, 569 days, highest level of Tyrol: same level | above snowfall at the bands, 0.592 | 0.580 | **no gain** |
| The same, rank correlation | above 0.502 | 0.549 | better |
| Level 4, station snowfall as an extra input | none set | hit rate 0.59 for 0.58 | no gain |
| Level 4, memory of the model's own danger | gain in Tyrol and elsewhere | +1.4 points in Tyrol, -2.3 at the other services | rejected |

**Causes.** The snowfall of the game is not too low (1.36 times the gauges in the median) and the law is not too flat (best exponent 1). Recorded avalanches cluster by winter, storm and region, which independent draws cannot give; with shared factors 1998/99 lies in the spread, 2018/19 still does not. The level 4 is limited by the target: the bulletin of the day before finds only 53 % of the days at level 4.

**Constants.** Every constant was looked up in its paper or marked as an estimate. The transport rate of phase 0 (Tabler) was not found in a source and is replaced by Pomeroy 1991.

**Decision.** No blocker for the layers, the drift and the danger level (phase 1), switched off. The release law stays open for phase 2; the twelve held-out winters are now seen and cannot test it again.
