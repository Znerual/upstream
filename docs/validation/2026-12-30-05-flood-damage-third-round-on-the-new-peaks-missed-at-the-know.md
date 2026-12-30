# 2026-12-30: Flood damage, third round on the new peaks: missed at the known floods, unseen data left closed

Branch `game/flood-damage-2` off main 29878e3c. Recount, data, protocol, all numbers and diagnosis: `docs/modules/flood-maps.md`, section 9. Protocol commit a0e40106, before any fit. **Negative result: the first gate of the
protocol, on the known floods, is missed. No form was frozen, no unseen test was run, and nothing changes in the game.** The power law stays (`[flood] map_damage = false`) with its mark "Failed its test".

### Do the new peaks hold the floods?

Gauges above the 30-year flood, observed / old peaks / new peaks: 2005 18 / 7 / 15, 2021 9 / 0 / 5, 1997 14 / 3 / 13. So the round went on. A clause written before the count, stricter than the task, is missed by one gauge in 2021 (Tyrol 4 of 9); this
is a deviation and is stated. Too many floods in 1975 (7 / 23 / 22), 2009 (6 / 18 / 14) and 2023 (4 / 11 / 26).

### Gate on the known floods (three fitted numbers, four forms, each event left out of its fit)

| No. | Criterion | Limit | Best form (F4) | Power law | |
|---|---|---|---|---|---|
| D1 | 15 larger events within a factor of 2 | 9, and more than the power law | 7 | 7 | **missed** |
| D2 | the same within a factor of 4 | 13, and more than the power law | 12 | 9 | **missed** |
| D3 | sum of 23 events over the record | 0.7 to 1.3 | 0.81 | 1.03 | met |
| D4 | mean 1950 to 2023, million EUR a year | 131 to 525 | 138 | not computed | met |
| U1 to U3 | September 2024; claims by state; Carinthia and Tyrol 2015 to 2023 | | not run | | unspent |

### What was learned

- With the return periods of the gauges in the place of the simulated ones (form F1) 8 of 15 events are within a factor of 2: the hydrology is no longer what stops the law.
- The share of protected rivers by unit (2011) carries no information in the fit. Where the flooded houses stand is missing; the official flood zones would say it (`docs/research/owner-data-list.md`).
- A cloudburst term from daily rain gives 2016 and 2021 (0.95 and 0.77 of the record), which the power law puts at 0 and 0.07.
- The power law itself gains from the new peaks: 4 of the ten events of the test of 2026-12-28 within a factor of 2 instead of 2. The events are known, so this is not a test.

No reference and no scenario was played again, because no rule and no package changed.

### Deviations

The clause of the recount above. Three values of the set U3 (2015 and 2016) and two general figures of U1 were seen before the protocol. The lower bound of the protection level (31 years) stood in the script and not in the protocol; with 5 years the counts are the same.
