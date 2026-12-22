# 2026-12-22: Vienna's mains serve the units where the Viennese live: reference campaigns of Austria measured again

Follow-up of entry 2026-12-22-05, which left the unit of eastern Vienna and the Marchfeld (392) on local groundwater although most
of its residents live in Vienna. The four supply lines of Vienna (`regions/austria/supply.toml`) chose their town units by the
area within 12 km of the Stephansplatz; the large unit 392 has too little of its area there. They now name the municipalities
(`to = { zones = ["9"], min_people_share = 0.5 }`, `pipeline/supply_transfers.py`): every unit where at least half of the residents
live in Vienna receives the lines. On the 10 km map these are 389, 392, 430, 431 and 432, so 392 is the only new one. It holds 263,000
Viennese, 77 % of its residents; the other 23 % are served too, which is a simplification. The capacities of the lines are unchanged.
The list of the 5 km map changes too; no campaign was played on it. Both packages and their flood caches were rebuilt.

Measurement: campaigns to 2100 and every scenario of Austria, passive and scripted, seeds 1 to 3, elections held (42 runs).
"Without the law" is the reference of 2026-12-20.

| To | Passive: without the law | with the law (05) | now | Scripted: without the law | with the law (05) | now |
|---|---:|---:|---:|---:|---:|---:|
| 2000 | 46.3 | 42.3 | 47.7 | 51.0 | 46.2 | 51.7 |
| 2050 | 48.9 | 41.1 | 49.5 | 58.5 | 48.8 | 57.3 |
| 2100 | 49.3 | 38.8 | 49.0 | 60.6 | 48.1 | 58.6 |

The seeds spread by up to 2.1 points (passive) and 1.0 (scripted). Seed 1 to 2100, against the control of entry 05 with the same binary:

| | Without the law, 392 on wells | Law, 392 on wells | Law, 392 on the mains |
|---|---:|---:|---:|
| Passive, points (mean safe share) | 52.3 (0.966) | 38.2 (0.926) | 48.4 (0.955) |
| Scripted, points (mean safe share) | 62.0 (0.973) | 48.4 (0.934) | 58.7 (0.963) |

The mean ecology index is the same with 392 on wells and on the mains (0.526 passive, 0.577 scripted), so the change acts through the safe
water. A run without the law and with 392 on the mains was not made, so the table does not separate the remaining cost of the law
from the gain of the mains.

**Every scenario target holds**: with each seed the scripted run meets all of them and the passive run misses at least one, so none was
changed. One margin is thin: "The rivers come back", scripted, seed 2 reaches an ecology index of 0.54808 against the target 0.548 (seeds 1
and 3: 0.569 and 0.565). Any further change of the rivers or of the elections may break it.

Logs: `data/logs/audit-1222/meas2/`.
