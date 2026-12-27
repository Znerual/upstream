# 2026-12-26: Avalanche danger level: blind test on January to April 2024 prepared, cost and save size measured again

Command: `uv run --project pipeline python -I pipeline/avalanche_blind.py weather`, then `test` (not run yet, the weather is missing). Request, protocol and criteria: `docs/research/avalanche.md`, section 24. No change of the game.

**Blind test.** Frozen before any weather of 2024: the law in the region table, the law before it, one candidate correction for Upper and Lower Austria, the levels of November and December 2023, and the hash of the 121 rating files. The files of 2024 have been hashed, not read. The candidate is likely to fail: in the services of 2011/12 to 2014/15 it takes 30 % off the excess of level 4 at the rim, a third is asked for.

| Rehearsal with January to May 2023 | Result |
|---|---|
| Unit weather against the package, 446 units, 180 days | no difference |
| Frozen law against the model, 25,340 region days | no difference |
| Levels against those from the full package | 67 region days differ (0.3 %), nearly all in three regions with much terrain in units abroad |

| Cost and size, Austria | Result |
|---|---|
| End of a winter season in the game, 3 threads, load 10 to 12, six runs of two winters | 0.15 to 0.24 s, mean 0.19 s; budget 0.2 s |
| Model alone, ten winters | 0.19 s with 3 threads, 0.47 s with one |
| Save after the winter 2023/24, with and without the model | 21.6 and 20.2 MB |

**Canton of Bern.** The server did not answer (no connection after 133 s); the frozen test of 2026-12-25-57 stays open.
