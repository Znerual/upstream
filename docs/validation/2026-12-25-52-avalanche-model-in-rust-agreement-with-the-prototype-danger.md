# 2026-12-25: Avalanche model in Rust: agreement with the prototype, danger level, cost and saves

Commands: `avalanche_hindcast <package> <tables> [--wind --features --records --dump]` (example of `upstream-godot`), `save_check compare <package> 12 4 campaign:2100` (Austria) and `560 30` (Ybbs at Greimpersdorf). Tables: `upstream-cli avalanche build`. Module: `docs/modules/avalanche.md`; more results: `docs/research/avalanche.md`, section 13.

**Set-up.** 1,317 cells with 5,268 slopes, six layers, two steps a day, weather 1950 to 2023. The snow is not fitted. The law of the danger level is fitted on 13 winters of the Tyrolean bulletin (1993/94 to 2010/11 without 1998/99 and the four winters without files). The development winters were seen in earlier rounds; no unseen winters are left for this test.

| Test | Required | Result | Outcome |
|---|---|---|---|
| Rust against the prototype, last 20 years, the prototype's own tables and wind: correlation of ten cell features | none set | 0.980 to 1.000; snow depth 0.9998 | agrees; refrozen water now fills the pores, which probably explains most of the rest (not tested apart) |
| Same danger level, Tyrol, development winters, 22,340 region days | that of the prototype, 57.4 % | 57.7 % with its inputs and law, 57.4 % as shipped | reproduced |
| The same, other services, 15,467 region days, never fitted | 54.7 % | 54.8 %, 55.3 % | reproduced |
| Level 4 or 5, hit rate and false alarms, Tyrol | 0.58, 0.56 | 0.58, 0.55 | reproduced |
| Shipped regions (140 EAWS micro regions) against the older, larger ones, Tyrol | none set | 57.0 % | the law holds on smaller regions |
| Cost of a winter season (90 days), Austria | 0.2 s | 0.43 s of one core; 0.19 to 0.33 s on three threads and 0.14 s on sixteen (the setting of the game), machine overloaded (load above 20 on 16 cores) | kept with the setting of the game; on three threads **only in one of three runs**. Computed for three free cores: 0.15 s |
| Whole campaign of 12 seasons, model on against off | none set | 31.2 s against 35.3 s | below the scatter between runs |
| Saves with the switch off against main (9d1ac55), Ybbs and Austria, uninterrupted and resumed | identical bytes | identical | passed |
| Resumed campaign with the switch on, Ybbs and Austria | identical bytes | identical | passed |
| Size of a save in winter, Austria, on against off | none set | 21.4 MB against 20.1 MB | |

**Reading.** The Rust model does what the prototype did, with the daily wind of the game and a drawn wind direction. It inherits the weakness found in entry 2026-12-25-51: on unseen bulletins the layers did not agree more often than plain snowfall.

**Decision.** Stays switched off. Before it goes on by default: the release law must pass the test of the great winters (phase 2), and the cost on three threads must be measured on a free machine.
