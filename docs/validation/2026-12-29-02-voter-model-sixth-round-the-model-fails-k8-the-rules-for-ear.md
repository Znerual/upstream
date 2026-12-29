# 2026-12-29: Voter model, sixth round: the model fails K8, the rules for early elections and coalitions fail K9 and K10, the switch stays off

Page: `docs/modules/politics-voters.md`, section 24. Protocol of commit 6690890b, before any fit; the idea of K8 arose after the results of K6 had been seen. **Development data only, no unseen election used.** Nothing is frozen, no rule is built, the game is unchanged and the elections stay off by default.

**Model.** Twelve candidates (chance, entries by family, pull to the usual level of the family), chosen by the CRPS with each country left out. The choice (2.1774 points against 2.2223 for the form of the fourth model): lognormal chance with its mean kept, constants by family, pull 0.10.

| Criterion | Limit | Result |
|---|---|---|
| K7, Austria 2025 to 2100, 300 seeds | 5 to 95 percent range of the countries since 2000 | passed |
| K8, mean change over 25, 50 and 75 years, five groups by size | 2.39 | 0.2, 0.1, 1.3, **5.4**, 0.0: failed |
| K8, deviation of the changes | 3.18 | **4.8**, 1.7, **4.0**, **3.4**, **5.0**: failed |
| K6, reported only | band of the record | nat 9.6 and eco 5.3 percent above it |
| K9 (a), share of early elections, 37 countries | 29.0 to 41.6 percent | 37.0: passed |
| K9 (b), the same for Austria in the engine | 29.0 to 41.6 percent | **43.5**: failed |
| K10 (a), two largest camps govern together, 37 countries | 18.8 to 32.6 percent | **33.2**: failed |
| K10 (b), soc and chr together in Austria since 1945 | the recorded 56.5 percent in the range of the runs | 22 to 61: passed |

- **Power on the record:** the change process of the panel passes K8 in 90.8 percent of the samples; a group with a doubled mean change fails in 86 to 100 percent.
- **Cause of K8:** the level to which a family is pulled is its mean since 1945. The model therefore lifts today's shrunken soc and chr parties by 5 to 7 points in 75 years, while such camps lost votes in the record.
- **Fault of K8, found afterwards:** 100 years are not covered by any country, 50 and 75 years only by 23 and 21 old democracies, but the runs hold all 37 countries. With the same countries the deviation is within the limit; the mean change fails all the same.
- **K9 (b)** is measured against the mean of countries that mostly have terms of 4 years. Austria has 5, and its record is 45 percent.

**Limits.** Legal terms of the countries are recalled, not read. K10 (b) is weak: a rule with half the frequency of the record would pass. The test on unseen elections needs 20, of which seven have been held, so it cannot be judged before about 2028.
