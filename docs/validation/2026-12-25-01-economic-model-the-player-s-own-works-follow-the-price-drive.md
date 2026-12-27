# 2026-12-25: Economic model: the player's own works follow the price drivers, campaigns of Austria


The model is in `docs/modules/economy.md`, section 5c (coupling `work_costs`, table `[work_costs]` in `regions/common/economy2.toml`). It follows proposal 2 of the entry of 2026-12-23 on the costs of the water fund. With the economic model off nothing changes: saved states of
Ybbs at Greimpersdorf and of Austria are byte-identical to main 26b682e, and with the model on a resumed save continues identically.

## Prices

`examples/work_prices.rs`, Ybbs, seed 1, no decisions, cost of building in autumn against the prices of 2020: a dyke +2 % in 2030, +9 % in 2040, +33 % in 2060 and +96 % in 2099; a treatment plant 0, +3, +11 and +38 %; a wind park -1, -1, +1 and +10 %. Operation and
maintenance without electricity: +44 % in 2099. Nearly all of it is the growth of output per person, on which the wages rest. Six of the 20 shares of `[work_costs]` are published, the others are estimates by analogy.

## Campaigns

Austria from 1950 to 2100, passive and scripted player, seeds 1 to 3; "economy" is the economic model with all its couplings, "all" adds the hourly balance and the outages. Program of commit 81903e5 (it contains stage 3 of the outage model and the network fix of
entry 2026-12-24-01); the later commits change an example, the docs and one German wording. Means of three seeds, million EUR a year at prices of 2020; a negative debt is a reserve; levy in percent of GDP; "break-even" is the constant levy that balances the fund over
2028 to 2099 without interest, with everything else as played. "Own works" is construction, maintenance and operation of what the player builds. Script: `data/logs/economy2/wc2/eval.py`.

| Player | Models | Score 2050 | Score 2100 | Mandatory without floods 2028-50 / 51-75 / 76-99 | Own works 2028-50 / 51-75 / 76-99 | of it building | Debt 2027 | Debt 2099 | Levy 2028-50 / 51-75 / 76-99 | Break-even levy |
|---|---|---:|---:|---|---|---|---:|---:|---|---:|
| passive | off | 49.5 | 49.1 | 361 / 340 / 357 | 0 | 0 | -663 | -20,513 | 0.063 / 0.065 / 0.065 | 0.016 |
| passive | economy | 49.5 | 49.1 | 365 / 382 / 446 | 0 | 0 | -663 | -14,225 | 0.063 / 0.057 / 0.052 | 0.023 |
| passive | all | 49.5 | 49.1 | 365 / 382 / 446 | 0 | 0 | -663 | -14,214 | 0.063 / 0.057 / 0.052 | 0.023 |
| scripted | off | 57.4 | 58.4 | 376 / 353 / 354 | 601 / 672 / 533 | 212 / 207 / 93 | 458 | 147 | 0.168 / 0.138 / 0.091 | 0.124 |
| scripted | economy | 57.4 | 58.7 | 381 / 402 / 471 | 596 / 765 / 578 | 198 / 246 / 43 | 458 | -323 | 0.170 / 0.161 / 0.124 | 0.145 |
| scripted | all | 57.5 | 58.8 | 370 / 395 / 476 | 617 / 737 / 598 | 211 / 214 / 61 | 433 | -1,233 | 0.172 / 0.153 / 0.135 | 0.145 |

Scores to 2100 by seed, scripted: off 58.2, 58.5, 58.6; economy 58.8, 58.7, 58.6; all 59.1, 59.0, 58.4. Debt of 2099 by seed, scripted: off -690, 2,098, -967; economy -3,016, 1,066, 980; all -2,084, 229, -1,843.

- The passive player builds nothing, so the rows equal those of the entry of 2026-12-23 with the models on; the row "off" differs from it by the network fix.
- The scripted player pays 14 % more for the own works in 2051 to 2075 (765 against 672 million EUR a year) and 8 % more in 2076 to 2099, and the mandatory costs are a third higher at the end (471 against 354). The break-even levy rises from 0.124 to 0.145 % of GDP; with
  the costs of the fund alone, before this step, the difference was 0.013 points (0.135 against 0.122).
- The script meets the higher prices with a higher levy (0.161 against 0.138 % in 2051 to 2075) and ends with a debt inside the spread of the seeds. The scores do not change beyond that spread.

Works of the scripted player, mean of the seeds: number, and cost of a work in million EUR (the cost of a kind contains works of different size, so it is not a price index):

| Kind | Models | 2028-2050 | 2051-2075 | 2076-2100 |
|---|---|---|---|---|
| well | off | 1,792, 0.132 | 2,582, 0.132 | 2,766, 0.133 |
| well | economy | 1,882, 0.138 | 2,556, 0.157 | 2,458, 0.191 |
| treatment plant | off | 553, 0.96 | 812, 1.52 | 303, 0.99 |
| treatment plant | economy | 569, 0.94 | 818, 1.69 | 305, 1.28 |
| fish pass | off | 31.7, 127 | 13.0, 272 | 3.0, 445 |
| fish pass | economy | 28.7, 130 | 13.7, 293 | 0.7, 12 |
| reservoir | off | 7.0, 0.9 | 6.0, 2.6 | 53.3, 0.9 |
| reservoir | economy | 6.7, 1.0 | 8.3, 4.0 | 52.3, 1.5 |
| river restoration | off | 7.7, 13.2 | 6.3, 14.0 | 4.7, 7.1 |
| river restoration | economy | 7.7, 13.7 | 7.3, 15.1 | 3.3, 25.9 |

- A well costs 5, 19 and 44 % more in the three periods. The script builds about as many works of every kind as without the model; only the large fish passes of the last quarter of the century fall away (3.0 to 0.7 a campaign, 1,335 to 8 million EUR), with the
  ecology part of the score unchanged within the spread. Three seeds do not show whether this is the price or the other path of the politics.
- The script built no dyke after 2027 in any run, so the kind with the largest rise (+96 %) is not tested by these campaigns.

## Limits

- The learning of wind and solar plants is not in the model: both parks are too dear late in the century.
- Fourteen of the 20 shares are estimates; research, new laws and their enforcement keep the prices of 2020.
- The campaigns ran before the merge of main 26b682e into the branch, which changed no program code.

`scenarios.toml`, the default levy and the reference values are untouched (decision of the project owner of 2026-12-23).
