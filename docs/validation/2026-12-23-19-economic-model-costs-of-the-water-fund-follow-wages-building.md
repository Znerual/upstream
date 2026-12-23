# 2026-12-23: Economic model: costs of the water fund follow wages, building prices and the age of the networks


The model is in `docs/modules/economy.md`, section 5b. The decision of the project owner of 2026-12-23 is "costs should scale realistically".

## Why the mandatory costs fell before

Models off, passive player, seed 1, million EUR a year at prices of 2020 (`UPSTREAM_RUNS_ECONOMY` of `modes_run` now writes the single lines):

| | 2028-2050 | 2051-2075 | 2076-2099 |
|---|---:|---:|---:|
| all mandatory costs | 462 | 406 | 366 |
| flood repair, paid back by the disaster fund | 111 | 82 | 48 |
| grants | 104 | 79 | 76 |
| network | 209 | 207 | 204 |
| waterworks, administration | 38 | 38 | 38 |

- Two thirds of the fall is flood repair: one flood of 1.5 bn EUR in 2043 on the single weather path. The trend of 2028 to 2099 is not significant (t = -1.0). The water fund does not pay it.
- The rest is mostly grants: the payments over 25 years for the connections of the last decades end, and the renewal remains. This follows from the design, as do unit costs that are constant in real terms.
- Two errors, left unchanged with the model off: the mains shrink when the connected people become fewer, and people who return are paid for as new connections.

## Test of the drivers on the record

Estimates on 1996 to 2010, test on 2011 to 2025 (`examples/economy2_water_costs.rs`), error of the level in percent: price of water supply in the national accounts 4.0 (constant real price 1.0, growth of GDP 12.5), consumer price of water 8.6 (11.4, 3.8),
of sewage 5.5 (2.5, 14.1), both consumer prices 3.2 (5.6, 7.1). **Mixed result**: better than GDP on three of four and better than a constant price on two of four. The record does not prove that the unit costs rise in real terms.
The efficiency (0.19 % a year) was chosen after the test errors with 1.01 % had been seen, so the test is not blind for it.

## Campaigns

Austria from 1950 to 2100, passive and scripted player, seeds 1 to 3; "economy" is the economic model with the new costs, "all" adds the hourly balance and outages. Program of commit 0f5b270, **before stage 3 of the outage model** (entry 2026-12-23-18); not
repeated after it. Means of three seeds; a negative debt is a reserve; levy in percent of GDP; "break-even" is the constant levy that balances the fund over 2028 to 2099 without interest, with everything else as played.

| Player | Models | Score 2050 | Score 2100 | Mandatory without floods 2028-50 / 51-75 / 76-99 | Debt 2027 | Debt 2099 | Levy 2028-50 / 51-75 / 76-99 | Break-even levy |
|---|---|---:|---:|---|---:|---:|---|---:|
| passive | off | 49.5 | 49.1 | 360 / 336 / 344 | -664 | -20,884 | 0.063 / 0.065 / 0.065 | 0.015 |
| passive | economy | 49.5 | 49.1 | 365 / 382 / 446 | -664 | -14,232 | 0.063 / 0.057 / 0.052 | 0.023 |
| passive | all | 49.5 | 49.1 | 365 / 382 / 446 | -664 | -14,221 | 0.063 / 0.057 / 0.052 | 0.023 |
| scripted | off | 57.4 | 58.5 | 376 / 349 / 341 | 457 | 524 | 0.168 / 0.136 / 0.086 | 0.122 |
| scripted | economy | 57.4 | 58.7 | 381 / 402 / 469 | 457 | -355 | 0.170 / 0.145 / 0.112 | 0.135 |
| scripted | all | 57.5 | 58.7 | 369 / 391 / 470 | 433 | -2,415 | 0.172 / 0.148 / 0.120 | 0.134 |

- With the costs of the model the mandatory costs rise by about 0.4 % a year instead of falling. In 2076 to 2099 they are about 30 % (passive, 102 million EUR a year) and 38 % (scripted, 128 million) above the run with the models off.
- The scripted player needs a break-even levy higher by 0.013 points of GDP (0.135 against 0.122 %). The scores do not change beyond the spread of the seeds.
- The passive fund still gains, about 6.7 bn EUR less than with the models off. Part of the difference comes from other paths of GDP and of the levy: governments cut it to 0.04 % in seed 2. The levy of 0.04 to 0.08 % of GDP is above the 0.02 to 0.03 % that a player who builds nothing needs.
- The balance and the outages change almost nothing for the passive player. The difference of the scripted player is inside the spread of the seeds.

## Proposals, not applied

1. Leave the default levy, the scenario targets and the reference values. A passive surplus is the money that a player who builds needs: the scripted player spends about 600 million EUR a year on works, their operation and maintenance.
2. Let the prices of the player's own works follow the same drivers, as a separate step with campaigns of its own.
3. Correct the two errors of the network with the models off together with the next measurement of the reference campaigns.

`scenarios.toml` and the reference values are untouched.
