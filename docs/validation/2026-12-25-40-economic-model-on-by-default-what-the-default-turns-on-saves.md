# 2026-12-25: Economic model on by default: what the default turns on, saves, packages, campaigns and run time

`docs/modules/economy.md`, section 1, says when a run has the model. The default is `enabled = true` in `regions/austria/economy2.toml`: all eleven couplings, that is the configuration "economy" of the entries 2026-12-23-19 and 2026-12-25-01 with the
irrigated farming of entry 2026-12-25-20. The hourly power balance, outages, share market, news, firm network and foreign closures stay off.

**Off is what it was.** `save_check` of this version with the model refused against the program of 5a99520 with its default, state of the game after every run (`UPSTREAM_SAVE_DUMP`):

| Map | Seasons | Off = old program | Off, resumed = old program, resumed | Save of the old program resumed here = old program without a break | New default: resumed = uninterrupted |
|---|---|---|---|---|---|
| Greimpersdorf, package with tables | 560 and 30 more | identical | identical | identical | identical |
| Austria, package with tables | 324 (to spring 2031) and 8 more | identical | identical | identical | identical |

A package without tables plays without the model and says so. Tables that cannot be read do the same in a new run; a save with the model stops with the error.

**Campaigns.** Austria from 1950 to 2100, seed 1, one run each; the scripted player builds and passes laws. The model acts from 2028 on.

| Player | Model | Points to 2050 | to 2100 | Debt 2099, million EUR | Mandatory costs without floods 2028-50 / 51-75 / 76-99, million EUR a year | Break-even levy, % of GDP |
|---|---|---:|---:|---:|---|---:|
| none | off | 48.6 | 48.5 | -10,911 | 352 / 328 / 329 | 0.009 |
| none | on | 48.6 | 48.5 | -7,037 | 361 / 382 / 445 | 0.019 |
| scripted | off | 57.3 | 58.2 (good) | -690 | 375 / 349 / 355 | 0.118 |
| scripted | on | 57.5 | 58.9 (excellent) | -2,637 | 384 / 409 / 477 | 0.135 |

The scripted player passes from good to excellent and loses 8 instead of 10 elections. One seed does not separate this from chance: three seeds gave 57.4 and 58.7 points before (entry 2026-12-25-01).

**Scenarios.** Every scenario of `regions/austria/scenarios.toml` with a passive and a scripted player, seed 1, on against off. The scripted player meets every target with both. In the five scenarios that end before 2028 all output is identical. Only "The last ice" (1970 to 2100) moves:

| Player | Model | Points | Summers with enough water (target 0.93) | Standing (target 45) |
|---|---|---:|---:|---:|
| none | off | 49.2 | 0.870 | 37.9 |
| none | on | 49.2 | 0.868 | 37.9 |
| scripted | off | 58.6 | 0.974 | 49.1 |
| scripted | on | 58.8 | 0.986 | 49.7 |

**Run time** (laptop, 2 threads, `nice`, with other jobs running, so the last digit is noise):

| | off | on |
|---|---:|---:|
| Season in the game from the click on, spring 2031 to winter 2032/33, median of 8 seasons in three alternating runs, s | 1.35, 1.37, 1.35 | 1.61, 1.44, 1.34 |
| Redrawing the interface after it, s | 0.28 to 0.29 | 0.27 to 0.29 |
| Campaign to 2100 without a player, 603 seasons, min | 15.6 | 14.4 |
| Campaign to 2100 with the scripted player, min | 28.3 | 29.9 |

The model costs at most 0.3 s a season here and is not separable from the noise in the third run. A campaign of 603 seasons takes 15 to 30 minutes of computing with it as without it.

**Years without data.** With the default on, the Economy window showed 4.7 million jobs, states, industries and real firms in 1950: the table of 2022 scaled to the output of the year. The window now opens with the quarterly accounts (1995), and what rests on the table follows in 2022
(`structure_year`). The model still computes those years as a shadow; nothing of it acts before 2028.

**Imports.** The step `economy` of `build_country.py` now also writes the tables of the imports by product, which the tab Trade needs. Eight seasons from spring 2031 with and without them are identical.

**Limits.** One seed. The references and scenario targets were measured without the model and were not changed. The campaigns ran before the merge of the tab Trade; that merge and `structure_year` change displays only, and the Greimpersdorf runs were repeated with the final program.
