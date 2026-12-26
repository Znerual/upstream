# 2026-12-26: Firm network on by default: campaigns on the rebuilt Austria package

**Work in progress: the steady campaigns and the merge gate of this entry were cut off by a shutdown and have to be rerun.**

Command: `modes_run <package> campaign:2100 passive|steady <seed>` with `UPSTREAM_RUNS_ECONOMY`, one thread, three runs at once (`data/logs/chains/camp7/chains-camp7.sh`). Branch `game/chains-6` on main 60a568ed; package: a copy of main's `data/export/austria` with the corrected weather forcing.

**Decision.** The owner decided that the firm network is on by default for Austria: `firm_network = true` (`chains.enabled`, `chains.share_by_link`, `chains.slow_links`, `chains.capacity_bound`) with `shocks.critical_by_rating` and `shocks.stock_by_materials`. Evidence and limits: entry 2026-12-25-09. This entry measures the same pairs again on the rebuilt package.

**Passive campaigns to 2100**, the default of main before the decision against the new default, 291 seasons of the economic model each:

| | passive 1 | passive 2 | passive 3 |
|---|---|---|---|
| Score 2050 and 2100, both configurations | 48.7, 48.6 | 50.7, 49.9 | 49.5, 49.1 |
| GDP over the old default, mean of the seasons | +0.010 % | +0.013 % | +0.006 % |
| Worst and best season | -0.01 %, +0.18 % | -0.37 %, +0.20 % | -0.11 %, +0.17 % |
| Failed firms closed as a whole | 13 | 30 | 31 |
| Seasons with deliveries lost to a failed firm | 0 | 3 | 2 |
| Most that a customer loses of a season | 0 | 22.0 % | 10.3 % |
| Season, mean, old and new default, ms (load of the machine about 22) | 2,457, 2,435 | 3,318, 2,437 | 3,299, 3,270 |

Against entry 2026-12-25-09 nothing moved but the scores, which are 0.1 to 0.2 points higher in both configurations with the new package: the means (+0.006 to +0.013 %), the worst season (-0.37 %, the firm of spring 2040 in seed 2), the closures and the missed deliveries are the same to the digits shown.

**Still to do.** Steady campaigns of seeds 1 to 3; the merge gate with `--changed-results` and the field comparison of the Austria campaign from 2023 with main.
