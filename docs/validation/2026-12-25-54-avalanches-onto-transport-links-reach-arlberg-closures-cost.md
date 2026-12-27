# 2026-12-25: Avalanches onto transport links: reach, Arlberg closures, cost and saves

Commands: `upstream-cli avalanche build | links | extremes`; `avalanche_hindcast <package> <tables> --release FILE` (example of `upstream-godot`); `scripts/gate.sh merge`; `save_check compare <package> 12 4 campaign:2100` (Austria) and `560 30` (Ybbs at Greimpersdorf) with the switch on. Research: `docs/research/avalanche.md`, section 15; module: `docs/modules/avalanche.md`.

**Set-up.** 135 transport links with a point every 50 m in the open, 8,527 mapped avalanche paths, 63 winters (1960/61 to 2022/23), 20 seeds. The ratio of 4.5 closures for each avalanche is set on the Arlberg railway.

| Test | Required | Result | Outcome |
|---|---|---|---|
| Links that avalanches reach | none set | 23 of 135; most release terrain above the Felbertauern road, the Arlberg road and railway | plausible |
| Tracks (alpha-beta, Lied et al. 1995) against mapped paths | none set | rank correlation 0.75; 42 links and 277 km2 against 23 and 105 km2 | the fallback is **about 2.7 times too large** |
| Arlberg railway, closures a winter | about 0.7 | 0.73 | **set, not tested** |
| Arlberg railway, days a winter | about 2 | about 2.1, from 0.73 and the recorded mean of 2.9 days; not run in the transport model | follows from the setting |
| The eight dated closures, limit at the same frequency | better than the snow rule (4 of 8, 1 false alarm) | 4 of 8, 3 to 4 false alarms | **not better** |
| Snow rule and avalanches together | more closures found | none more, more false alarms | one cause: avalanches replace the snow rule while the model is on |
| Cost of a winter season with release, 8 threads (reference: a normal player machine) | 0.2 s | 0.11, 0.11, 0.13 s at load 13 to 19 on 16 cores; 0.17, 0.19, 0.27 s at load 19 to 31 | passed at the lower load |
| The same, 3 threads; 1 thread | none set | 0.16 s at load 12; 0.50 s at load 18 | |
| `scripts/gate.sh merge`, switch off: saves against main (5e896f9), Ybbs and Austria, uninterrupted and resumed | identical bytes | identical | passed |
| Resumed campaign with the switch on and the release tables, Ybbs and Austria | identical bytes | identical; the Ybbs has no link under avalanche paths | passed |
| Size of the save of these runs, Austria, on against off | none set | 73.8 MB against 71.6 MB, uncompressed | |

**Reading.** The model gives closures a cause and a place, on links under slopes and in clusters. It does not give better dates than 95 mm of snowfall in three days. With eight dated closures on one line, small differences mean nothing.

**Decision.** Stays switched off: the test of the great winters failed (entry 2026-12-25-53). The closures wait in `SeasonDanger::closures` until the transport model of game/transport-4 is on main.
