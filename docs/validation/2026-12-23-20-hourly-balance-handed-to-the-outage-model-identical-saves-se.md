# 2026-12-23: Hourly balance handed to the outage model: identical saves, season time

The outage model runs the hourly balance ahead of the turn and hands it over (`docs/modules/power.md`, section 0). Reference: main 420ecb9. No result changes.

## Identical results

`save_check compare` with orders, laws and research: 8 seasons, save, 4 seasons more, and the loaded save again; with the economy 28 seasons before the save, because that model acts from 2028. Both builds, so four final saves in each line; all four must have one hash. Austria with `energy/` and `economy/` in the package, Ybbs-Opponitz without them:
a catchment has no hourly balance and so no outages, whatever the switches say.

| Switches on | Ybbs, 2015 | Austria | Final save of Austria, bytes, main / new |
|---|---|---|---|
| none | identical | identical, from 2015 | 70,020,404 / 70,020,404 |
| balance | identical | identical, from 2015 | 70,110,343 / 70,110,343 |
| balance, outages | identical | identical, from 2015 | 70,167,714 / 70,167,714 |
| balance, outages, economy | identical | identical, from 2022 | 74,738,091 / 74,738,091 |

In 52 seasons of these campaigns (outages; outages and economy) a build with a counter never had to compute the balance again. So the refusal of a run whose input the turn changed is covered by the unit tests only.

Unit tests: a run handed over gives the same digits as a new one with and without parks, and is refused for another input; a turn with it equals the turn without it, also when the run belongs to another state.

## Season time

Method of entry 2026-12-23-18: `outage_seasons` with time stamps in a copy of the source, 24 passive seasons 2015 to 2020, package of Austria, CPU, 3 threads, 16 logical cores, other jobs running (load average 3.0 to 6.8 at the start of the runs). Two rounds.
Added time = balance ahead + outages + energy step, less the energy step of the same season with the outages off. Unlike entry 18 it holds the water correction.

| ms, median (range) | Main, round 1 / 2 | New, round 1 / 2 |
|---|---|---|
| Season without an event (4) | 5.00 (3.86-7.61) / 4.85 (4.20-5.43) | 2.31 (2.20-2.47) / 2.45 (2.34-3.15) |
| Season with events (20) | 8.27 (6.23-16.45) / 7.88 (5.80-9.84) | 4.62 (3.61-29.45) / 4.85 (4.10-7.32) |

The targets, 5 ms without and 50 ms with an event, are met in all 24 seasons of both rounds. The 29 ms of one season did not come back in the second round, where the maximum is 7.3 ms.

Parts, new build: wind and snow of the units 1.4 to 1.5 ms, floods 1.0, model 0.4, water that was not used 1.6 to 1.7 (seasons with events), input 0.04. The balance with the levers takes 2.7 to 2.8 ms ahead of the turn, and the energy step falls from 5.5 to 5.6 ms to 2.7 to 2.8.

## Limits

Only four seasons have no event. The timed seasons are passive, so no law could change the input in them; a turn that does change it costs the run again, about 2.7 ms.
