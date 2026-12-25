# 2026-12-25: Debrief on the new preview, exact copies, memory, stations

Follow-up of entry 2026-12-25-24. The methods are in `docs/modules/actions.md`, "With and without the work", and `modes.md`, section 4. No rule or score changed.

**The copy is exact.** The 2e-5 in the river flow of a copy came from the climate, not from threads or the order of a sum. A copy warms borrowed days from the climate of their year to that of the game year. It took the calendar year for the source and the season year for the target. A December counts to the winter of the next year, so it was warmed by one year of climate change too many, also when it was the campaign's own December. The error was in every preview, far below its range. Source and target are now both calendar years.

| Austria, economic model on, a copy with the campaign's own days | Before | Now |
|---|---:|---:|
| Winter 1950/51, relative difference of the sum of all flows | 2.0e-5 | 0 |
| Spring, summer, autumn 1951 | 1.0e-5, 4.5e-6, 3.8e-7 | 0, 0, 0 |
| Daily flows of all units with other bits, four seasons | not counted | 0 |

`trial_tests.rs` compares the daily flows and the state of society, money and chance bit for bit, on the synthetic basin with and without a climate. The test with a climate fails without the correction.

**Debrief.** Wells of 1,000 m3 a day at unit 200 of Austria, previewed and ordered in summer 1950, in effect from winter 1950/51. Of the first year the debrief shows the season in which the most was expected:

| Quantity | Season | Expected, three courses | Expected without the wells | Came |
|---|---|---:|---:|---:|
| Water delivered here, % | spring 1951 | 92.8 to 95.5 | 77.3 | 95.5 |
| Missing water here, million m3 | summer 1951 | 0.0057 to 0.0059 | 0.0110 | 0.0022 |
| Missing water in the country, million m3 | summer 1951 | 35.0 to 48.4 | 39.4 | 48.2 |

Three courses span a narrow range, and the second row falls outside it.

**Memory.** Austria, economic model on. A copy of the game has 11 to 17 MB and one of the campaign 88 MB. Most of the rise comes from the seasons that run at once.

| Peak of the process, five works one after the other (`trial_bench`) | GB |
|---|---:|
| Before | 4.19 |
| Freed memory given back after each preview, courses at once | 3.87 |
| The same, courses one after the other | 3.04 |

After a preview the process holds 1.8 to 1.9 GB instead of 3.0 to 3.5. With the map drawn in software the game holds 3.2 GB, 5.1 GB at the peak of a preview with courses at once, and 3.1 GB after it.

Courses run one after the other when the machine has less than 4 GB left at the start. A machine with 8 GB is in that case: beside the game with 3.2 GB and a system with 2 GB it has less than 3 GB left. This was not tried on such a machine. Two limits without swap stand for it: the drawn game ran through under 6 GB, with courses at once. Under 3.2 GB `trial_bench` was ended by the system at the first preview with courses at once; with courses in turn it played wells, reservoir, levees and treatment plant and was ended at the fish passes.

**Time**, same runs, load about 20 on 16 threads, first result and all three courses in s:

| Work at unit 200 | At once | In turn |
|---|---:|---:|
| Wells | 3.6, 7.7 | 4.3, 13.4 |
| Reservoir | 3.5, 8.1 | 4.8, 12.3 |
| Levees | 4.6, 8.4 | 4.4, 12.7 |
| Treatment plant | 6.7, 15.4 | 9.3, 27.2 |
| Fish passes | 9.4, 24.1 | 15.8, 37.6 |

The first course is the same work in both columns; its differences show how much the load of the machine moves the times.

**Stations.** One standard deviation for the season that ended, Ybbs above Opponitz, unit 0, with the stations of the presets `gauges` and `weather`:

| Station | Today | With the station | Other places |
|---|---:|---:|---|
| Rain gauge | 12.0 % | 11.3 % | none clearly better |
| Spring gauge | not known | 10.6 % | first estimate at 22 |
| Simple stream gauge | 3.9 % | 22.4 % | none; the panel says that today's knowledge is more certain |
| Lake gauge | not known | cannot measure, no lake | none |

**Limits.** The debrief compares one real year with three possible ones, and what came contains every other decision and the growth of the towns. Outside the range is no proof of a wrong preview.
