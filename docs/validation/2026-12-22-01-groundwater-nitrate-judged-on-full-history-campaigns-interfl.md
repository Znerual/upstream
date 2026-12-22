# 2026-12-22: Groundwater nitrate judged on full-history campaigns; interflow slope ramp 2 to 10 %; audit fixes

Question: the nitrate rounds of 2026-12-21 (entries 02 to 06) found no change that helped. Were the variants judged on
the state the player sees?

## The scoring run started too late

The rounds ran `river_quality PACKAGE 2013 2015 2019`: the groundwater starts in 2013 at the steady state of one spin-up
year and is scored two years later. A campaign that starts in 1961 gives other nitrate for the same years 2015-2019,
although the leaching of those years is the same. The scores are the mean absolute log(model/observed) of the GZUEV
bodies with cover of at least 0.25 (38 / 36 bodies in halves 0 / 1) and of the resolved rivers (55 / 40).

| Start | Groundwater half 0 / 1 | Median ratio, all bodies | Rivers half 0 / 1 |
|---|---|---|---|
| 2013 (rounds of 2026-12-21) | 0.49 / 0.50 | 0.95 | 0.34 / 0.29 |
| 2010 | 0.47 / 0.50 | 0.99 | - |
| 2003 | 0.53 / 0.56 | 1.40 | - |
| 1990 | 0.54 / 0.54 | 1.31 | - |
| 1961 | 0.587 / 0.565 | 1.47 | 0.340 / 0.353 |
| 1961, the surplus of 2015-2019 in every year | 0.54 / 0.53 | 1.24 | - |

In a campaign the groundwater was thus about 45 % too high, not 5 % too low. About half of the excess is the surplus
history, the rest the start from one year's recharge. Nitrate variants are judged on starts in 1961 from now on.

## Changes

1. **Nitrogen surplus 1985 to 1999.** Eurostat `aei_pr_gnb` has the Austrian N balance from 1985, but
   `loads_surplus_eurostat.py` dropped the years without a P balance (before 2000), so the model held the high value of
   2000 (51.1 kg/ha) back to the start. The years are now kept. Before 1985 the value of 1985 (49.4) holds; no earlier
   series is used. Groundwater 0.587 / 0.565 to 0.564 / 0.548.
2. **Interflow slope ramp 2 to 10 %** (was 8 to 30 %), chosen on groundwater half 0 among five ramps:

| Ramp, % | Groundwater half 0 / 1 | Rivers half 0 / 1 |
|---|---|---|
| 8 to 30 | 0.564 / 0.548 | 0.338 / 0.354 |
| 0 to 20 | 0.501 / 0.512 | 0.330 / 0.341 |
| 3 to 8 | 0.505 / 0.507 | 0.322 / 0.329 |
| 0 to 10 | 0.504 / 0.504 | 0.322 / 0.331 |
| **2 to 10** | **0.499 / 0.503** | **0.325 / 0.332** |

Every ramp improves all four scores. Entry 2026-12-21-06 rejected the same ramps because they lowered a median that was
at 0.95 only in the short run. The rebuilt Austria package reproduces the row (rivers within a factor 2: 0.93, was 0.91;
median river ratio 1.00).

**Independent check.** `measure_tap_water_nitrate_on_the_packages` (Ybbs at Greimpersdorf, not used for the choice)
failed before and passes now: Molasse 24.9 mg NO3/L (27.0 measured; 29.2 before), Flysch 7.4 (8.1; 10.0 before),
Quaternary 28.1 (26.9), limestone 2.3 (4.5, still low).

**Scaling the sources does not help.** The box is linear in its sources, so three runs (all, no cropland surplus, no
grassland surplus) give every mix of crop, grass and deposition nitrogen. The best mix on half 0 reaches 0.449 but 0.527
on half 1, and the rivers go to 0.57 / 0.56. The groundwater wanted less nitrogen and the rivers did not: the error was
the path of the nitrogen, not its amount.

## What remains

- Arable east too low: Suedliches Wiener Becken-Ostrand [DUJ] 0.31, Wulkatal 0.33, Parndorfer Platte 0.34. The
  inflow is below the measurement (about 7 to 13 against 14 to 21 mg N/L) and the cells renew in 60 to 110 years, so both
  the source and the storage matter (corrected in entry 2026-12-22-02).
- South-eastern hills still too high: Huegelland Raab West 4.2 (5.1 with the old ramp), zwischen Mur und Raab 2.8 (3.4).
- The median groundwater ratio is 1.19. The reduced shares of Molasse and Flysch were not tuned again.
- The 5 km map was rebuilt but not scored. The reference campaigns and scenario targets were not measured again.

## Audit of the code of 2026-12-21

| Fault | Effect | Fix |
|---|---|---|
| Economy without a GDP series: the last potential was divided by the new population and capital factors, then multiplied by them | the two links did nothing in such a region; Austria has a series and was not affected | `EconomyState::applied_factor` keeps the product contained in the last potential |
| Intake factor of the protection zones applied at once | the taps improved in the season of the law, against the travel time that `zoning.md` states | the factor follows with the travel time of the unsaturated zone plus the residence time of the cell |
| Glacier share to the aquifer (off): a depth over the unit was weighted with the glacier area | wrong basin totals of runoff and recharge, routed water correct | weighted with the unit area |
| Synthetic reservoirs of `move_water` (off): area of 1 m2 per million m3 | lakes thousands of kilometres deep in the record, no evaporation | mean depth 20 m as for the own stores; entry 2026-12-21-10 was measured with the old shape |

With the lag, strict protection zones from 1990 lower the tap nitrate of the Ybbs at Greimpersdorf by 3.2 % in 2000,
10.0 % in 2020 and 17.2 % in 2060 (entry 2026-12-21-07: 23 to 25 % within a few years), and of Austria by 0.9 % in 2000
and 1.6 % in 2010 (5.7 % in 2000 before).

Known limit, not fixed: the karst spring share (off) moves water but not its nitrate into the aquifer.

Logs and scripts: `data/logs/audit-1222/` (`decomp.py`, `fit.py`, `start*.csv`, `ramp*.csv`, `final*.csv`, `zone-*.csv`).
