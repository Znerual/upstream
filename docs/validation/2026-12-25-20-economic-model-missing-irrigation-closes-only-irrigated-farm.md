# 2026-12-25: Economic model: missing irrigation closes only irrigated farming

The model is in `docs/modules/economy.md`, section 5 (table `irrigated_farming` of `regions/austria/economy2.toml`). With the economic model off nothing changes.

**Fault.** The water of the sector agriculture is irrigation, but its unserved share closed the whole farming of a state, rain-fed fields and pastures included.

**Shares.** The published share for the country is 2.3 % of the agricultural land (65,338 ha in 2009, BML study of INVEKOS data). It is spread over the states like the irrigated fields of the country package: the area of every crop class by unit (`landscape/irrigation/class_areas.csv`)
times the irrigated share of the class and the scale 0.07 of `irrigation.toml`, each unit in the state with most of its workplaces, over all farmland of the state with alpine pastures. That gives 18,577 of 3,147,000 ha, 0.59 %; a factor of 3.9 brings it to 2.3 %.

| State | Farmland, ha | Irrigated in the package, ha | Share used, % |
|---|---:|---:|---:|
| Burgenland | 182,528 | 2,271 | 4.85 |
| Kärnten | 296,388 | 861 | 1.13 |
| Niederösterreich | 839,388 | 8,221 | 3.82 |
| Oberösterreich | 517,280 | 3,882 | 2.92 |
| Salzburg | 260,608 | 41 | 0.06 |
| Steiermark | 441,068 | 2,330 | 2.06 |
| Tirol | 483,092 | 119 | 0.10 |
| Vorarlberg | 88,752 | 26 | 0.11 |
| Wien | 37,624 | 824 | 8.53 |

**Effect.** Austria from 2012 to summer 2074 without decisions, seed 1, model on, the same program with all shares at 1 (before) and with the table (after). Means in million EUR a year at the size of the economy of the year.

| Years | Loss of farming before | after | Loss of all industries before | after |
|---|---:|---:|---:|---:|
| 2012 to 2027 | 435 | 15 | 612 | 212 |
| 2028 to 2050 | 606 | 20 | 884 | 252 |
| 2051 to 2074 | 792 | 26 | 1,157 | 397 |

In summer 2074 the loss of farming falls from 635 to 19 million EUR and that of the country from 985 to 350. From 2028 on GDP is on average 0.1 % higher. The output gap is the same in both runs, because the losses do not enter the business cycle.

**Limits.** The spread over the states follows the crops, not a count of irrigated fields: the real irrigation is more concentrated in the east of Niederösterreich. A share of area is not a share of value; irrigated vegetables and potatoes earn more per hectare than grassland.
The reference campaigns with the model on were not measured again.

Test: `missing_irrigation_closes_only_irrigated_farming`.
