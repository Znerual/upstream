# 2026-12-25: News and share market prototype: held-out tests of news on confidence and of the simulated share index

Offline prototype of branch `game/market-1`; nothing is wired into the game. Method, all tables and limits: `docs/research/market-model.md`; data and licences: `docs/research/news-data.md`, `docs/research/market-data.md`.
Scripts (git-ignored): `data/logs/market/`, described in its `README.md`.

**News in the equations of the economic model.** Estimated 1996-Q1 to 2015-Q4, tested 2016-Q1 to 2026-Q3 without 2020 and 2021. Effect of one standard deviation of news; Newey-West errors.

| News, equation | Coefficient (error) | Held-out error without / with |
|---|---|---|
| Uncertainty in Germany, consumer confidence of the same quarter | -0.78 (0.29) points | 3.69 / 3.05 |
| the same without 2022 in the test | | 2.36 / 2.24 |
| the same, one quarter later | -0.13 (0.40) points | 3.69 / 3.60 |
| Uncertainty in Austria, consumption of the next quarter | -0.21 (0.07) % | 0.63 / 0.73 |
| Uncertainty in Germany, investment of the next quarter | +0.33 (0.13) %, against theory | 1.54 / 1.69 |

Of 66 primary tests 6 have p < 0.05 (3.3 expected by chance); **none survives the correction for their number (Holm)**, nor any of all 176. The best effect is worth 0.015 % of consumption. **News do not forecast the Austrian economy.**

**Attention.** 17 events, page views and GDELT: half of the peak after 2 days (daily values) or 5 days (seven-day means), one tenth after about three weeks.

**Share index.** Computed from Eurostat's financial accounts; correlation of quarterly changes with the indices of the World Bank and the OECD 0.87. Seven variants of four model families, 400 paths of 75 years, 21 facts with bands fixed before the runs: 14 to 17 facts met, recommended variant E 16.
**No variant reproduces the lead of shares over GDP of the next year** (record 0.31, E 0.08, best 0.18).

**Held-out fan**, parameters to 2012-Q4, origins to 2026-Q1, error of the distribution (CRPS, log points):

| Quarters ahead | E | D | Draws from past returns | E inside the 80 % band |
|---|---|---|---|---|
| 1 | 4.87 | 6.45 | 5.12 | 0.94 |
| 4 | 10.59 | 12.25 | 10.92 | 0.84 |
| 8 | 12.02 | 11.47 | 13.12 | 0.93 |
| 20 | 12.40 | 11.25 | 16.86 | 1.00 |

E was added after D had lost at one quarter, so the test is not blind for it. The gain at 20 quarters rests on two or three independent periods.

**Feedbacks, negative.** Consumption and investment do not react to share prices in Austria (+0.07 % and -0.06 % growth per 10 log points of the mean quarterly return of the last year, errors 0.10 and 0.29). Consumer confidence does slightly (+0.66 points, error 0.38; held-out error 3.38 to 3.20).
