# 2026-12-30: Electricity grid, fourth round: capacities of the borders met, line outages are not the largest cause of redispatch

Branch `game/power-grid-4`. Rules, chances and result: `docs/modules/power.md`, section 8. Protocol 80114605, freeze f8e72827, one run on January 2022 to November 2026. Data: ENTSO-E Transparency Platform (inventory in `docs/research/power-grid-data.md`), flow of the Danube at Korneuburg (eHYD).

| Rule | Limit | Result |
|---|---|---|
| K1 forced loss of thermal power at low flow of the Danube, less that on other summer days (2022, 2023) | upper bound below 0.15 | 0.039, met |
| V1 available share of the thermal fleet by season, mean error | 0.15 | 0.075, met |
| V2 against "all of it is available" | below half of 0.224 | 0.075, met |
| L1 redispatch towards TenneT on days with a line near St. Peter out of service, ratio to other days of the month | 1.1, chance at most 0.05 | 1.32, 0.025, met |
| L2 share of all hours that comes on top on these days | at least 0.10 | 0.066, **failed** |
| I1 highest net import, export against the capacity | at most 8,177, 8,226 MW | 5,402, 5,227 MW, met |
| I2 offered over frozen capacity, import, export | within 20 % | 1.19, 1.01, met |
| I3 five borders nearer to the frozen mean than to the old estimate of 2,500 MW | 3,294, 3,340 MW | 3,585, 3,725 MW, met |

**What the test does not show.** The heat rule of the outage model never reached its own limits in these years, so it stays untested and off. I1 is an easy rule. The offered capacity of Slovenia, Hungary and the Czech Republic ends on 8 June 2022, that of Germany in March 2020.

**Changed.** `import_capacity_mw` 7,400 to 8,194 and `export_capacity_mw` 7,400 to 8,240 in the opt-in hourly balance, the first also in the opt-in outage model. Both are off by default: no campaign, reference or save changes. With the balance on (`power_balance_check years`, 2015 to 2019) net imports rise by 0.1 to
0.2 TWh a year and thermal generation falls by up to 0.1; the correlation with the record stays (net imports 0.94, thermal -0.50 after -0.51). The highest import of the balance rises to the new limit in 2017 (8,194 MW), above the 5,402 MW of the record: an open fault of the balance.

**Withdrawn.** The statement of rounds 2 and 3 that line outages are the likely largest cause of redispatch. **Closed on this source:** the internal lines, because the record names no element.

**Not built.** Availability of the thermal fleet by season: it passed, but outages of plants (items 14 to 16 of the platform) are not free for re-use, so the test is a check and no constant ships.
