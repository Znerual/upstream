# 2026-12-26: Bavarian zone calibrated again on the corrected weather

**Rule, fixed on 2026-12-27 while the calibration ran and before any of its results existed.**

Since the sets are chosen by the gauges (`regions/austria/params/regional/sets-austria.csv`), no unit takes the set `bavarian-molasse`, in the units folder or in the exported package: 0 of 1,216. A new set of the zone therefore changes neither the country runs nor the game until the step `sets` is run again, and the step `seeds` finds no gauge that the set serves. So the seeds are compared with the 182 units of the zone put back on the zone's set, all others as they are, without precipitation factors (they were fitted to the chosen sets).

1. **Seed.** Highest `0.5 * (calibration objective + median KGE 1963-1992 of the gauges on the zone's units with 3,650 days or more)`: the rule of the step `seeds` (`docs/modules/country.md`, 1.3).
2. **Set in use.** The set of 2026-12-15 is scored in the same way: same program, weather and objective (with flood peaks).
3. **Adoption.** Only if the score of the chosen seed is higher than that of the set in use.
4. **1993-2023** is reported for every seed and decides nothing.
5. **Use.** Whether a unit would take the new set is counted with the choice by the gauges, 1963-1992 only. The table of chosen sets is not changed here.

**Result: seed 3 is adopted as the set of the zone. No unit uses it yet.** 1,200 evaluations per seed, batch 4, 2.4 to 2.5 hours each. Median KGE over the 10 gauges on the zone's units:

| Set | Objective 1963-1992 | Median KGE | **Score** | Objective 1993-2023 | Median KGE |
|---|---:|---:|---:|---:|---:|
| In use (seed 1 of 2026-12-15) | 0.8630 | 0.834 | **0.8483** | 0.8207 | 0.764 |
| Old seed 2 | 0.8662 | 0.838 | 0.8519 | 0.8288 | 0.781 |
| Old seed 3 | 0.8605 | 0.835 | 0.8477 | 0.8182 | 0.768 |
| New seed 1 | 0.9473 | 0.899 | 0.9231 | 0.9289 | 0.869 |
| New seed 2 | 0.9528 | 0.895 | 0.9241 | 0.9489 | 0.886 |
| **New seed 3** | 0.9518 | 0.903 | **0.9275** | 0.9453 | 0.891 |

The old seeds were searched for another objective, without flood peaks, and on a model without today's routing. The gain is that of a calibration on the present model; the share of the weather was not separated.

- Held out, set in use to seed 3: Hofkirchen 0.76 to 0.92, Isar at Plattling 0.68 to 0.88, at Munich 0.58 to 0.76, Wertach 0.53 to 0.71. On the sets that the gauges chose the Isar at Munich (0.80) and the Wertach (0.78) are better than on seed 3.
- **At a bound:** seed 3 has the snow threshold at -2.99 °C (bound -3) and the melt threshold at -1.99 °C (bound -2). All three seeds go to the first bound.
- Seed 3 has a specific yield of 0.14 and an aquifer of 110 m, more storage than the choice of 2026-12-20 allowed. Its effect on the groundwater nitrate was not measured.

**Would units take it?** The choice by the gauges was repeated on the corrected weather, every set on all units (53 sets with the new seeds, 54 with the old). With the old seeds no unit takes a Bavarian set, with the new ones 40 do (37 the new seed 1, 3 the new seed 3), 39 of them in the zone. Country runs without precipitation factors, median KGE 1963-1992 / 1993-2023:

| Table of sets | Country (187 / 235 gauges) | Zone (10 gauges) |
|---|---:|---:|
| In use | 0.746 / 0.740 | 0.842 / 0.863 |
| Chosen again, old Bavarian seeds | 0.751 / 0.751 | 0.826 / 0.841 |
| Chosen again, new Bavarian seeds | 0.752 / 0.747 | 0.844 / 0.877 |

The zone gains from the new seeds, the country's held-out median loses 0.004. The choice repeated with the old seeds already differs from the table in use in 247 units. The table is not changed here: that needs new precipitation factors and the check of the groundwater nitrate, and is a decision of its own.
