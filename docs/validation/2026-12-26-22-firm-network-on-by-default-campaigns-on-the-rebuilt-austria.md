# 2026-12-26: Firm network on by default: campaigns on the rebuilt Austria package

Command: `modes_run <package> campaign:2100 passive|steady <seed>` with `UPSTREAM_RUNS_ECONOMY`, one thread, three runs at once (`data/logs/chains/camp7/chains-camp7.sh`). Branch `game/chains-6`. The package is a copy of main's `data/export/austria` with the corrected weather forcing.

**Decision.** The owner decided that the firm network is on by default for Austria: `firm_network = true` (`chains.enabled`, `chains.share_by_link`, `chains.slow_links`, `chains.capacity_bound`) with `shocks.critical_by_rating` and `shocks.stock_by_materials`. Evidence and limits: entry 2026-12-25-09. This entry measures the same pairs again on the rebuilt package.

**Which code and package each run used.** The passive campaigns ran on main 60a568ed with the flip. The steady campaigns ran on the merge of main aaa673ea, with the package copied again from main (it had gained the tables of the passenger travel, which is off by default). Passive seed 2 was run again in that state, in both configurations: every column of the season record except the run time equals the earlier run, so passive seeds 1 and 3 were not repeated. Main moved on to 2b6a896e and 4b4a9ef0 during the runs; see "Later merges" below.

**Six pairs of campaigns to 2100**, the default of main before the decision against the new default, 291 seasons of the economic model each:

| | passive 1 | passive 2 | passive 3 | steady 1 | steady 2 | steady 3 |
|---|---|---|---|---|---|---|
| Score 2050 and 2100, both configurations | 48.7, 48.6 | 50.7, 49.9 | 49.5, 49.1 | 58.2, 59.7 | 57.8, 59.2 | 58.3, 59.5 |
| GDP over the old default, mean of the seasons | +0.010 % | +0.013 % | +0.006 % | +0.011 % | +0.013 % | +0.007 % |
| Worst and best season | -0.01 %, +0.18 % | -0.37 %, +0.20 % | -0.11 %, +0.17 % | -0.01 %, +0.18 % | -0.37 %, +0.20 % | -0.10 %, +0.17 % |
| Named firms failed, old and new default | 65, 65 | 96, 95 | 84, 83 | 67, 67 | 96, 95 | 84, 84 |
| Of them closed as a whole (rises of the closed share) | 13 | 30 | 31 | 14 | 30 | 32 |
| Most closed output of followed firms over that of the country | 0.008 % | 0.73 % | 0.13 % | 0.008 % | 0.73 % | 0.13 % |
| Seasons with deliveries lost to a failed firm | 0 | 3 | 2 | 0 | 3 | 2 |
| Most that a customer loses of a season | 0 | 22.0 % | 10.3 % | 0 | 22.0 % | 10.3 % |
| Sum of these losses over the run, share of one season of the country | 0 | 0.0045 % | 0.0016 % | 0 | 0.0045 % | 0.0016 % |
| Season, mean, old and new default, ms | 2,457, 2,435 | 3,318, 2,437 | 3,299, 3,270 | 2,400, 2,403 | 2,397, 2,013 | 1,971, 1,963 |

The times are whole seasons on a loaded machine; their differences are the load and not the network.

**Against entry 2026-12-25-09.** The flip moves what that entry measured, by the same amounts. Mean GDP (+0.006 to +0.013 %), the worst season (-0.37 %, the firm of spring 2040 in seed 2), the missed deliveries and the most that a customer loses are the same to the digits shown, but for the mean of steady 2 (+0.013 against +0.011 %). On the new package the scores are higher in both configurations (passive by 0.1 to 0.2 points, steady by 0.5 to 0.9), and the steady runs of seeds 2 take a slightly different course (96 and 95 named failures against 93 and 93, 30 firms closed as a whole against 29). Within each pair the scores are equal to the first decimal. No scenario target, grade or score reference was changed.

**Later merges.** Main 2b6a896e changes the rules and tables of the passenger travel, which is off, and 4b4a9ef0 changes no simulation code. A binary of the merged branch played passive seed 2 again to 2060 in both configurations (131 seasons of the economic model): every column of the season record except the run time equals the campaigns above.

**Merge gate** (`scripts/gate.sh merge --changed-results --economy off --with` the three switches off), `game/chains-6` 667722de on main 4b4a9ef0: exit 0. Format, clippy, tests, slow tier, frontend and identity pass, and every resumed run equals the uninterrupted one. With the economic model refused, and on the Ybbs, the branch equals main.

**Switched off.** The Austria campaign from 2023 with `firm_network`, `shocks.critical_by_rating` and `shocks.stock_by_materials` set to false resumes identically, and its save is byte-identical to that of main 4b4a9ef0.

**Switched on, against main**, the same campaign at its last season (28 seasons from 2023): GDP 413,860 to 413,954 million EUR a year (+0.023 %), potential output equal, mean approval 48.74 to 48.77, debt -2,107.08 to -2,107.12 million EUR. The other differing fields of the save follow from the changed demand for water. The save holds no score.
