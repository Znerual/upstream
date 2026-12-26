# 2026-12-26: Sediment of the water that tunnels and canals take

Question: river reach 599 has 47,563 mg/l in its highest season mean, without a lake in the package. Why?

**Cause.** In the campaign the player builds a reservoir there (41,474 m3 at the time looked at). An old canal takes the whole outflow of the reach, up to 3.5 m3/s. The sediment layer knew only the outflow of the river and the intakes, not the water of tunnels and canals (`RiverNetwork::diversions`). For it the reservoir let out nothing. Its residence time is a fraction of an hour, so the trap curve let nothing settle either, and the load of months stayed in 41,474 m3 of water.

**The three lakes of entry 2026-12-26-08 were the same fault.** The water of units 1026, 797 and 991 leaves by tunnels of power plants. They were taken for lakes without outflow there. The two repairs of that entry hold for lakes that evaporate their inflow, but they hid this cause. The entry was also wrong to say that reach 599 has no water body: the package has none, the campaign has.

**Repair.** The water of a tunnel or canal takes its share of the sediment and brings it a day later to the reach or lake it leads to. The test `a_canal_takes_the_sediment_of_its_water` (balance closed, three cases) fails without the repair with 162,054 mg/l.

**Campaign 1950 to 2100**, Austria, seed 1, reference strategy, main 12e29f6f against the repair:

| | Before | After |
|---|---:|---:|
| Units with a season mean above 10,000 mg/l | 1 (599; 66 of 603 seasons) | 0 |
| above 5,000 mg/l | 2 (599; 479 with 7,592) | 0 |
| above 2,000 mg/l | 3 (also 644 with 4,616) | 0 |
| Highest season mean of any unit, mg/l | 47,563 | 1,915 (unit 1066) |
| Mean of all 1,216 units, mg/l | 46.3 | 41.8 |
| Units 599, 479, 644 (sources of canals), mean, mg/l | 3,448; 222; 222 | 74; 61; 45 |
| Units 1026, 797, 991 (lakes with tunnels), mg/l | 50; 2.8; 61 | 18; 1.3; 45 |
| Units 990, 1120 (where tunnels end), mg/l | 4.2; 0.9 | 56; 54 |
| Units that change by more than 1 %; 10 % | | 98; 40 |
| Messages on turbid drinking water | 51,569 | 51,557 |
| Days with turbid drinking water, sum over the units | 3,225,955 | 3,179,353 (-1.4 %) |
| Score | 59.0 | 59.3 |

Before the entry 2026-12-26-08 (main 7ec6b8af) unit 1026 stood above 10,000 mg/l as well (66,991 at most, 521 of 603 seasons).

**Gauges** (30, 2008 to 2023, `country run`): mean absolute logarithm 0.5612 before, 0.5526 after; 21 within a factor of 2 in both. Better: Hart im Zillertal 0.81 to 0.91, Amlach 1.47 to 1.39, Lavamuend 1.29 to 1.23, Gisingen 0.44 to 0.47. Worse: Innsbruck 0.99 to 0.96. Nothing was fitted.

**Bound.** `no_unit_turns_to_mud_in_a_campaign` (slow tier, about 2 minutes) plays the country from 1950 over four seasons with a small reservoir at every river from which a canal starts, and allows no unit a season mean of 10,000 mg/l or a negative one. Without the repair it stops in the first season with 18,539 mg/l in unit 599. The bound is an estimate: five times the highest season mean of the campaign now. The test does not see a slow growth over decades, as in unit 1026; the long campaign (`UPSTREAM_RUNS_SEDIMENT` of `modes_run`) stays the check for that.
