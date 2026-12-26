# 2026-12-26: Settling in lakes that let out little or no water

A change of the GDP by 0.0045 % had moved the suspended sediment of three lakes by up to 3 %. Behind it stood two faults in the settling rate of water bodies (`sediment/mod.rs`, `docs/modules/sediment.md`, section 2, point 4). The rate is `TE / (1 - TE) Q_M / V`, with the mean outflow `Q_M` that the suspended mass meets.

1. **A day without outflow counted with a mass of 0** instead of the mass in the lake. The rate jumped when the level fell below the sill, and such a lake kept too much. Test lake that stands still on half of the days: 96.1 % of its load, the trap curve gives 92.8 %; now 92.8 %.
2. **The rate went to 0 with the outflow.** A lake that evaporates its inflow held its sediment for ever. The curve is of the residence time of the inflow, so `Q_M` is now at least the mean inflow. This concerns 12 of the 190 water bodies.

**The first repair alone was wrong.** It took away what had hidden the second fault: in the campaign to 2100 a lake without outflow (unit 797) rose from 37 to 2,766 mg/l in the mean, and went on rising. The unit test had passed; only the long campaign showed it. Both faults have a test that fails without the repair.

**Campaign 1950 to 2100**, Austria, seed 1, reference strategy, main 7ec6b8af against the branch:

| | Before | After |
|---|---|---|
| Suspended sediment, mean of all 1,216 units, mg/l | 74.7 | 46.3 |
| Unit 1026, a lake with nearly no outflow, mg/l | 34,234 | 50 |
| Unit 991, reservoir, mg/l | 159 | 61 |
| Unit 648, a shallow steppe lake of 140 km2, mg/l | 24.3 | 2.8 |
| Units that change by more than 1 %; 10 % | | 87; 32 |
| Messages on turbid drinking water | 52,271 | 51,569 (-1.3 %) |
| Days with turbid drinking water, sum over the units | 3,291,019 | 3,225,955 (-2.0 %) |
| Days on which the drinking water fails the microbial check | 656 | 647 |
| Cases of disease by drinking water, million | 961.060 | 961.056 |
| Capacity left in the reservoirs in 2100, mean of 181 | 94.98 % | 94.94 % |
| Score; mean share of safe water | 58.9; 0.9637 | 59.0; 0.9637 |

- Nearly all of the fall of the country mean is unit 1026. The water of the lakes hardly changes: GDP differs by at most 0.05 %.
- **Campaign 2023 to winter 2029/30:** sediment leaving the country -0.06 %, deposits in lakes +1.2 %, GDP 2e-7, transport the same.

**Not checked:** the loads at the 30 gauges were not run again. No record of the suspended sediment of these lakes was compared. Shallow steppe lakes are turbid because the wind stirs up their bed; the model has no such process, so 2.8 mg/l in unit 648 is too clear. The 24 mg/l before came from the fault, not from the wind. River reach 599 reaches 47,563 mg/l in its highest season mean, before and after; it has no lake, and the cause was not looked for.

Measured with `modes_run` and `UPSTREAM_RUNS_SEDIMENT`.

**Corrected by the entries 2026-12-26-09 and -10:** the gauges do not change. Units 1026, 797 and 991 are not lakes without outflow: their water leaves by tunnels, which the sediment layer did not know. Reach 599 has a reservoir in the campaign and the same cause.
