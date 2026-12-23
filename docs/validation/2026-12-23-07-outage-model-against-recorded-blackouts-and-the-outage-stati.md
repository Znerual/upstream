# 2026-12-23: Outage model against recorded blackouts and the outage statistics

Prototype of `docs/modules/outage.md`, off and not wired into the turn, so no campaign changes. `examples/outage_check.rs`, 200 seeds per case.

**Italy, 28 September 2003.** Given from the UCTE report: load, import ramp, missing black start in Sicily, 200 MW cable. Assumed: course of the Sunday load, split between four areas, ties, plants that follow.
Share of the load back:

| Hour | Recorded | Model |
|---:|---:|---:|
| 6.5 | 50 % | 45 % |
| 10 | 70 % | 73 % |
| 15 | 99 % | 97 % |
| Not supplied | 177 GWh | 200 GWh |

The pick-up rate (11 points of the load per hour) was set before the scan; the scan excludes values below about 0.10 (root mean square error 0.048 at 0.10, 0.100 at 0.08) and is flat above
(0.036 at 0.11, 0.024 from 0.15 on). The event does not identify the rate from above.

**Spain and Portugal, 28 April 2025**, used for no choice of a parameter. Assumed: load without the event, 2,000 MW from France, plants that follow. Load served, MW:

| Hour | Spain recorded | Model | Ratio | Hour | Portugal recorded | Model | Ratio |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 2.95 | 1,952 | 1,951 | 1.0 | 6.05 | 120 | 2,473 | 21 |
| 4.35 | 3,303 | 5,686 | 1.7 | 7.47 | 376 | 3,250 | 8.6 |
| 5.72 | 6,809 | 9,654 | 1.4 | 8.4 | 715 | 3,637 | 5.1 |
| 7.42 | 9,566 | 13,471 | 1.4 | 9.03 | 1,244 | 3,867 | 3.1 |
| 10 | 14,760 | 17,389 | 1.2 | 11.82 | 4,237 | 4,727 | 1.1 |

Spain meets the target of a factor of two at all nine recorded hours; **Portugal misses it at five of six**. The model restores too fast, most of all where an area depends on a few plants of its own.

**Frequency**, 20,000 years without stress. Weather outages: 3.6 events and 8.5 customer minutes a year, statistics about 9 (187 min in 2005 to 2025, years not read counted as 0); the table was *set* to this order, so this is a
consistency check. Collapses: one in 76 years, 75 % nationwide, 4.7 customer minutes a year. The assumed rate is one in 100 years, the rest are weather outages that grew. Austria has published no such case, 0.8 would be expected in
65 years. Chance per season: 0.25 % without stress, 0.8 % with 100 h at the import limit, 3.0 % with 500 h, 5.7 % with 50 h of shortage besides. These stress factors have no record to check against.

**Nationwide blackout of Austria**, winter, load 8.3 GW on average:

| Case | 25 / 50 / 99 % of the load after | Not supplied | Cost |
|---|---|---:|---:|
| Neighbours live, reservoirs half full | 4.0 / 6.0 / 11.0 h | 53 GWh | 384 million EUR |
| Neighbours dark, half full | 4.2 / 6.8 / 11.4 h | 57 GWh | 401 million EUR |
| the same with the 8 rule plants | 4.4 / 6.8 / 11.5 h | 58 GWh | 402 million EUR |
| Neighbours dark, reservoirs at 1 % | 4.2 / 6.8 / 11.4 h | 57 GWh | 402 million EUR |
| Neighbours dark, reservoirs empty | 4.9 / 7.4 / 16.3 h | 70 GWh | 451 million EUR |

APG states 10 h to at most 24 h, a thesis citing a grid operator 20 to 30 h. **The level of the reservoirs decides only when they are empty**, and the unnamed plants change nothing: the pick-up rate holds the load back. With a rate of 0.08
the second case takes 15.0 h, with 0.15 9.1 h; with 3.5 h instead of 1 h per tie 14.1 h.
Published cost of 48 h in the whole country: 1,690 million EUR for 424 GWh; the sector table gives this within 30 % for the same energy (test).

**Cost** (release build): season without an event 0.003 ms, with drawn weather 0.065 ms, nationwide blackout 0.06 ms. Targets were 5 and 50 ms.
