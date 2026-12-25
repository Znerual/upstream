# 2026-12-25: Preview with and without a work: whole seasons on copies, times and identical saves

The method is in `docs/modules/actions.md`, "With and without the work". Four seasons of the whole game, twice per course of the weather, the first course alone, then two more. No rule, score or save changed.

**The copy plays what the game plays.** Austria, economic model on, seed 1, after three seasons. A copy with the days that really come against the campaign itself:

| Season | Delivered, campaign and copy, % | Flood damage, campaign / copy, million EUR | Sum of all flows, relative difference |
|---|---:|---:|---:|
| Winter 1950/51 | 100.0000 | 0 / 0 | 2.0e-5 |
| Spring 1951 | 99.6453 | 0.00036 / 0.00036 | 1.0e-5 |
| Summer 1951 | 53.5308 | 0.49234 / 0.49233 | 4.5e-6 |
| Autumn 1951 | 100.0000 | 0 / 0 | 3.8e-7 |

The copy without the quality chain gives the same figures as the complete copy. On the synthetic basin copy and game are equal bit for bit; the remaining 2e-5 on the climate package are explained and removed in entry 2026-12-25-25.

**Time.** Austria (1,216 units), economic model on, two threads per course, machine shared with other work (load 8 to 10 on 16 threads), `trial_bench`.

| Work at unit 200 | Copies, s | First result, s | Three courses, s |
|---|---:|---:|---:|
| Wells | 0.10 | 2.6 | 5.5 |
| Reservoir | 0.09 | 2.6 | 5.5 |
| Levees | 0.09 | 3.1 | 6.3 |
| Treatment plant (with the quality chain) | 0.09 | 3.2 | 7.9 |
| Fish passes (with quality and natural reference) | 0.11 | 4.0 | 10.8 |

In summer 2022, after 289 seasons and with the tables of the economy in force, on a machine with more to do than it has threads (load 21 to 25): first result 4.3 s for wells and reservoir, 3.5 s for levees, 7.3 s for the plant, 8.5 s for fish passes; three courses 7 to 9 s, 16 s and 19 s. The machine was never free, so the times of an idle one are not known.

The budget was 3 s. The first course keeps it for works on the water, and misses it by up to 1 s for river works. Three quarters of a season is the basin step, which gains nothing from more threads here. The ensemble it replaces took 9.1 to 9.4 s on the main thread.
The main thread is busy for the copies only, about 0.1 s; after that the longest frame on Austria was 16 ms (headless). With the map drawn in software on the overloaded machine (load 28) the longest frame was 0.8 s without a preview and 0.9 to 1.4 s with one; the first result then took 8 to 10 s. Peak memory of the process rises from 2.4 to 4.0 GB while three courses are played.

**Results** at unit 200 (1,255 people, Niederösterreich) from winter 1950/51, three courses:

| Quantity | Without | With |
|---|---|---|
| Wells, 5,000 m3 a day: water delivered here, % | 63.3, 73.6, 70.8 | 93.6, 100, 100 |
| Levees: damage of the 100-year flood here, million EUR; people | 1.39; 133 | 0; 0 |
| Levees: flood damage here in the four seasons | 0, 0, 0 | 0, 0, 0 |
| Treatment plant: days with tap water within the guidelines here, % | 100, 100, 100 | 99.7, 99.7, 100 |

The same wells in summer 2022, difference with minus without in the three courses: water delivered here +9.5, +11.1, +9.7 points; lost output of Niederösterreich -0.03, -0.16, -0.13 of 120 to 128 million EUR; output of Niederösterreich +0.7, +0.4, +1.2 of 62,000 to 63,000 million EUR a year. One small work does not move a state, and the table says so.

The levees show why the design flood stands beside the seasons: none of the three courses holds a flood there. The plant brings nothing in a place whose water already meets the guidelines; it loses one day.

**Nothing changes in the campaign.** Saves before and after a preview are the same byte for byte, and four seasons played afterwards equal those of a campaign without one (`trial_tests.rs`); in the running game the same on Ybbs, with and without the economic model, and on Austria (`preview_checks.gd`).

**Limits.** Three courses give a range, not a probability. The delay of the construction is not played, only named. Both runs share their chance at the start of each season; within a season the draws can part once the work has changed events.
