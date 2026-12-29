# 2026-12-29: Voter model, seventh round: the corrected K8 fails, the rules for early elections and coalitions pass, nothing is built and the switch stays off

Page: `docs/modules/politics-voters.md`, section 25. Protocol of commit 0ea938ff, before any fit. **Every change of the round (pairing of K8, moving level of the families, band of K9 by the length of the term, changed coalition rule) arose after the results of round six had been seen**; those results stand. Development data only, no unseen election used. The game is unchanged and the elections stay off by default.

**Model.** The level to which a family is pulled follows recent elections in the other countries and stands still after the record. 18 candidates, chosen by the CRPS with each country left out: half-life 10 years, elections at which the camp stood, pull 0.10 (2.1789 points; the constant level of round six 2.1774).

| Criterion | Limit | Result |
|---|---|---|
| K7, Austria 2025 to 2100, 300 seeds | 5 to 95 percent range of the countries since 2000 | passed |
| K8 with the same countries at each horizon, mean change of five groups by size | 2.39 | 0.1, 0.0, 1.3, **4.5**, 0.8: **failed** |
| The same, deviation | 3.18 | 2.7, 0.7, 2.2, 2.1, 2.1: passed |
| K8 of round six, reported only | 2.39 and 3.18 | failed in both |
| K6, reported only | band of the record | nat 12.4 and eco 5.9 percent above it |
| K9 (a), early elections, terms of 4 and 5 years | 25.0 to 40.6 and 30.2 to 64.6 percent | 34.7 and 46.4: passed |
| K9 (b), Austria in the engine | 32.9 to 61.9 percent | 44.0: passed |
| K10 (a), changed rule G4: two largest camps, one camp alone, number of camps | 18.8 to 32.6 and 29.0 to 50.2 percent, 1.71 to 2.15 | 30.7, 36.3, 1.88: passed |
| K10 (b), Austria since 1945 | record 56.5 percent in the range of the runs | 13 to 61: passed |

- **Failure:** the model keeps camps of 15 to 30 percent where they are; in the record they lose 5 points in 50 years and 7 in 75.
- **Doubt about the yardstick, found afterwards:** applied to the party systems of today, the changes of the record would take 8.4 points in 75 years from the six camps together, because there are fewer very large camps and fewer empty places than in 1950.
- **Weak passes:** the outcome of K9 (b) was foreseeable from round six (43.5 and 44.0 percent), and G4 was made after its predecessor had missed the limit by 0.6 points.
- Nothing is built, because no model is frozen. The rules are ready for a later round.

**Parked.** More forms on the same data are not expected to help. Next step if wanted: 181 elections of 17 countries before 1945 in the same release, not used so far, as a second stretch of history for K8. The test on 20 unseen elections can be run after about 30 November 2028 and needs a frozen model.
