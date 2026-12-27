# 2026-12-26: Bavarian zone calibrated again on the corrected weather

**Rule, fixed on 2026-12-27 while the calibration ran and before any of its results existed.**

Since the sets are chosen by the gauges (`regions/austria/params/regional/sets-austria.csv`), no unit takes the set `bavarian-molasse`, in the units folder or in the exported package: 0 of 1,216. A new set of the zone therefore changes neither the country runs nor the game until the step `sets` is run again, and the step `seeds` finds no gauge that the set serves. So the seeds are compared with the 182 units of the zone put back on the zone's set, all others as they are, without precipitation factors (they were fitted to the chosen sets).

1. **Seed.** Highest `0.5 * (calibration objective + median KGE 1963-1992 of the gauges on the zone's units with 3,650 days or more)`: the rule of the step `seeds` (`docs/modules/country.md`, 1.3).
2. **Set in use.** The set of 2026-12-15 is scored in the same way: same program, weather and objective (with flood peaks).
3. **Adoption.** Only if the score of the chosen seed is higher than that of the set in use.
4. **1993-2023** is reported for every seed and decides nothing.
5. **Use.** Whether a unit would take the new set is counted with the choice by the gauges, 1963-1992 only. The table of chosen sets is not changed here.
