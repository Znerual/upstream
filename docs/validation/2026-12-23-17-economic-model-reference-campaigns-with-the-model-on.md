# 2026-12-23: Economic model: reference campaigns with the model on

Austria, campaign from 1950 to 2100, passive and scripted player, seeds 1 to 3, 18 runs: both models off, economy on, economy and hourly electricity balance on. Outages off. The switches were changed only in copies of `regions/`; the package has `energy/` and `economy/`.
**Version**: the program and the package tables are of phase 2 before the prices, the state differences, the water trends, the partners and the correction of the suppliers (entries 2026-12-23-10 to -16). The runs were not repeated after them.

Means of three seeds; money in million EUR, GDP in billion EUR; a negative debt is a reserve.

| Player | Models | Score 2050 | Score 2100 | GDP 2050 | GDP 2099 | Debt 2099 | Largest debt from 2028 (mean of the seeds) | Named failures from 2028 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| passive | off | 49.5 | 49.1 | 513 | 789 | -20,884 | reserve or below 1,900 | none |
| passive | economy | 49.5 | 49.1 | 523 | 815 | -19,550 | reserve or below 1,913 | 86 |
| passive | both | 49.5 | 49.1 | 523 | 815 | -19,550 | reserve or below 1,913 | 86 |
| scripted | off | 57.4 | 58.5 | 525 | 807 | 524 | 1,953 | none |
| scripted | economy | 57.4 | 59.0 | 527 | 823 | -995 | 1,598 | 98 |
| scripted | both | 57.5 | 58.9 | 528 | 822 | -1,247 | 1,646 | 93 |

- With the models off the scores are those of the reference on main. The scores hardly react to the economy: passive no change, scripted +0.4 to +0.5 points in 2100. Three seeds do not tell this from chance.
- GDP follows the path of the seed: 502, 565 and 502 billion EUR in 2050 (off 513 in all), 782 to 839 in 2099.
- Entry of new firms 7.5 % and insolvencies 1.7 to 1.8 % of the firms a year, mean over the sections.
- The income and cost of the fund add up to the change of its debt in every run.

**Water fund.** The passive player gains 161 to 379 million EUR a year from 2028 to 2099 with the model, 178 to 333 without it. The surplus is not made by the model: the income follows GDP, while the mandatory costs fall from about 460 to 380 million EUR a year with population and works.
The levy differs between the seeds (0.04 % or 0.08 % of GDP) because governments change it. The scripted player ends near balance, since the script sets the levy by the debt.

Two ways to balance, computed afterwards from the logs, without interest and without reactions of player or voters:

| Change from 2028 | Passive, seeds 1 / 2 / 3 (million EUR a year) | Scripted |
|---|---|---|
| none | +161 / +246 / +379 | +6 to +40 |
| mandatory costs grow with real GDP | -3 / +20 / +210 | -129 to -196 |
| levy multiplied by 0.31 / 0.26 / 0.14 | 0 / 0 / 0 | not computed |

**Proposal, not applied**: let the mandatory costs of the projection grow with real GDP (wages and building cost rise with income). At the default levy the fund is then balanced; the scripted player needs a levy higher by about 0.02 to 0.03 % of GDP. Cutting the levy to a third would take the means from a player who builds and has no source: the default is the size of the real federal grants.
The change needs a source for the real growth of water costs and a run of its own before it is adopted. `scenarios.toml` and the reference values are untouched.
