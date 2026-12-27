# News and the share market: review, prototype and recommended architecture

Research date: 2026-12-25. Branch `game/market-1`, phase 0. Built since then, off by default: `docs/modules/market.md`, `docs/modules/news.md`. Data and licences: [news-data.md](news-data.md), [market-data.md](market-data.md); the economy they build on: [economy-model.md](economy-model.md), `docs/modules/economy.md`.
Every number is marked as in the economic note: **measured** (computed from published statistics), **published** (paper read), **estimated** (a regression of this study), **design** (chosen, no evidence). "Abstract" or "summary" after a paper means that only that was seen.

## 1. Result in short

- **News do not forecast the Austrian economy.** No measure of the quarter before improves confidence, consumption or investment reliably out of sample, and no result survives the correction for the number of tests.
- **News move with the mood of the same quarter.** German policy uncertainty one standard deviation higher goes with a consumer confidence 0.8 points lower (error 0.3) in 1996 to 2015. In the held-out years it lowers the error from 3.7 to 3.1 points, but nearly all of that is the year 2022; without it the gain is 2.36 to 2.24. After correction for the number of tests it is not significant.
- Passed through the existing equations this is worth 0.015 % of consumption. **A strong effect of news on the economy would be design, not measurement.**
- Attention to an event is short: half of the peak after about 2 to 5 days, one tenth after about three weeks. A season hides nearly all of it.
- **The share market can be tied to the simulated economy with plausible swings.** Volatility, fat tails, depth and length of crashes and the range of the price-dividend ratio come out in the range of the record. The lead of shares over GDP of the next year does not.
- Austrian share prices react to surprises in the euro area and are otherwise close to unpredictable. The simulated path is therefore one of many, as for GDP, and not a forecast.
- **No feedback from shares to spending was found.** Consumption and investment do not react to share prices in Austria; confidence does, slightly.

## 2. Recommended architecture

**News** (`news.rs`, design with measured decay)

1. *Items.* Each event of the game (flood, drought, shortage, outage, firm failure, crisis, election, law, record of the share index) creates an item with topic, place, cause and size. The item is the thing the player reads, and it links to the page Why.
2. *Attention.* The volume of an item falls as two exponentials with the measured half-lives. Items compete: the volume of a week is shared out, so that a flood pushes other topics aside (design).
3. *Tone and uncertainty.* One index for the country by season: its own past, the surprises of the cycle (which it reports), the items of the season, and a rest drawn from the same quarter of the record as the shocks of the cycle.
4. *Effect.* None on spending by default. The part of the index that the fundamentals do not explain may move the confidence of households in the same season with the estimated coefficient, as a switch (`couplings.news`).

**Share market** (`market.rs`, one step per season)

5. *Price = fundamental value x valuation.* The value follows the profits of the cells and named firms, the valuation returns slowly to its mean. The valuation moves with the surprises in euro-area GDP and industry confidence, and with an unexplained part drawn from the same quarter of the record; a second regime of stress more than doubles that part.
6. *Sectors and firms.* Non-financial and financial shares with measured loadings (0.9 and 1.2); a listed firm takes its sector, its own simulated profits and an own part (design). A firm that fails goes to zero.
7. *Feedbacks.* Reported, and switched off by default (section 6).

**Couplings**

| Quantity | Direction | Interface today | Change |
|---|---|---|---|
| Events of the season | in | reports of floods, shortages, outages, failures, laws | each writes an item |
| Surprises of the cycle, drawn quarter, crisis flag | in | `cycle.rs`, `residuals.csv` | two more columns in the residuals: share return, news |
| Profits | in | `firms.rs`, output of the cells | sum by sector and named firm |
| Interest rate | in | `cycle.rs` | shown, not a driver of returns (section 5.2) |
| Index, sectors, firms, dividends | out | none | new report and API; saved with the campaign |
| Household confidence | out, switch | `cycle.rs` | surcharge of the unexplained news |
| Consumption, investment, equity of firms | out, switch | `cycle.rs`, `firms.rs` | off, no evidence |

**Double counts to avoid.** The residuals of the confidence equations already contain the news of their quarter. A drawn news shock must therefore come from the same quarter and may not be added to a confidence residual that contains it; only the items that the game itself creates are new. Floods and outages already lower output through the shock solver; their news must not lower it again.

**Cost.** In numpy one path costs 0.03 microseconds per season in steps of a season and 2.9 with 63 daily steps of the agent model (400 paths at once). For a single campaign in Rust both should be far below a millisecond (inferred, not measured).

## 3. Review: news

### 3.1 What a news cycle is

Three measurable things, which must not be mixed: **volume** (how many reports on a topic), **tone** (good or bad) and **uncertainty** (how many reports speak of doubt about policy). A cycle is the rise of the volume after an event, its peak and its decay, and the replacement by the next topic.

- Candia et al. 2019 (summary): collective attention decays in two phases, a fast and a slow one. Measured for songs, papers and biographies over years. The same form is used here for days, and was tested against the alternatives (section 4.4).
- Baker, Bloom and Davis 2016 (abstract, summary of a draft): policy uncertainty comes before falls in investment, output and employment in the United States and in a panel of 12 countries. The order of the variables, not an experiment, identifies the effect.

### 3.2 News or the fundamentals behind them

- Barsky and Sims 2012 (summary): the link from confidence to later activity reflects almost only information about the future and not mood. Choi et al. 2024 (abstract) confirm this.
- Lagerborg, Pappa and Ravn 2023 (abstract): with an outside event as instrument (mass shootings in the United States), a fall of confidence does reduce production and consumption. So an own effect of mood exists, but it needs an instrument.
- For Austria no such instrument was found. Floods are outside events, but the record has four large ones since 1995 (2002, 2005, 2013, 2024), and they also destroy capital. **The own effect of news cannot be identified for Austria with free data.**
- What can be done: compare news with and without the part that the fundamentals of the same and the last quarter explain (section 4.2), and test out of sample.

| Channel | Evidence in this study | Use |
|---|---|---|
| News to consumer confidence, same quarter | weak, mostly 2022 | switch |
| News to consumer or industry confidence, next quarter | none | no |
| Uncertainty to investment | none with the expected sign; higher uncertainty goes with *more* investment | no |
| Confidence to consumption | known and small (`economy.md`) | as it is |
| Floods to confidence | not distinguishable from usual months (section 4.5) | display only |
| Drought, blackout, bank failure | no such event in the record since 1995 with quarterly effect that could be tested | display only |

## 4. Prototype: news (estimated)

Scripts: `data/logs/market/` (git-ignored, `README.md` there). Estimation 1996-Q1 to 2015-Q4, test 2016-Q1 to 2026-Q3 without 2020 and 2021. The split, the three primary measures and their transformation were fixed before any result was seen.

### 4.1 News in the equations of the model

Baseline: the equations of `economy.md`, section 3. Coefficient per standard deviation of news; confidence in balance points, spending in % growth. "Error" is the root mean square error of the test period without and with news. Newey-West errors in brackets.

| Equation | News | Quarter | Coefficient (error) | p | Held-out error without / with | Clark-West p |
|---|---|---|---|---|---|---|
| consumer confidence | uncertainty, Germany | same | -0.78 (0.29) | 0.01 | 3.69 / 3.05 | 0.03 |
| consumer confidence | uncertainty, Germany | before | -0.13 (0.40) | 0.75 | 3.69 / 3.60 | 0.06 |
| consumer confidence | tone, events in Austria | same | -0.12 (0.32) | 0.72 | 3.69 / 3.63 | 0.14 |
| consumer confidence | tone, events in Austria | before | -0.09 (0.30) | 0.77 | 3.69 / 3.66 | 0.15 |
| consumer confidence | uncertainty, Austria | same | +0.04 (0.23) | 0.85 | 3.69 / 3.72 | 0.98 |
| consumer confidence | uncertainty, Austria | before | +0.01 (0.26) | 0.96 | 3.69 / 3.70 | 0.98 |
| industry confidence | uncertainty, Germany | same | -0.70 (0.42) | 0.10 | 3.53 / 3.16 | 0.01 |
| industry confidence | uncertainty, Germany | before | -0.06 (0.42) | 0.89 | 3.53 / 3.49 | 0.02 |
| industry confidence | tone, events in Austria | same | +0.32 (0.34) | 0.35 | 3.53 / 3.80 | 0.91 |
| industry confidence | tone, events in Austria | before | +0.52 (0.28) | 0.06 | 3.53 / 3.99 | 0.91 |
| industry confidence | uncertainty, Austria | same | +0.52 (0.29) | 0.08 | 3.53 / 3.90 | 0.96 |
| industry confidence | uncertainty, Austria | before | +0.37 (0.27) | 0.17 | 3.53 / 3.71 | 0.92 |
| consumption | uncertainty, Germany | same | +0.03 (0.07) | 0.63 | 0.63 / 0.63 | 0.35 |
| consumption | uncertainty, Germany | before | -0.04 (0.07) | 0.55 | 0.63 / 0.63 | 0.65 |
| consumption | tone, events in Austria | same | -0.06 (0.06) | 0.35 | 0.63 / 0.62 | 0.22 |
| consumption | tone, events in Austria | before | -0.07 (0.07) | 0.36 | 0.63 / 0.61 | 0.11 |
| consumption | uncertainty, Austria | same | -0.11 (0.09) | 0.21 | 0.63 / 0.67 | 0.61 |
| consumption | uncertainty, Austria | before | -0.21 (0.07) | 0.00 | 0.63 / 0.73 | 0.28 |
| investment | uncertainty, Germany | same | +0.22 (0.22) | 0.32 | 1.54 / 1.61 | 0.65 |
| investment | uncertainty, Germany | before | +0.33 (0.13) | 0.01 | 1.54 / 1.69 | 0.71 |
| investment | tone, events in Austria | same | -0.06 (0.21) | 0.77 | 1.54 / 1.55 | 0.45 |
| investment | tone, events in Austria | before | +0.18 (0.19) | 0.33 | 1.54 / 1.61 | 0.56 |
| investment | uncertainty, Austria | same | +0.27 (0.20) | 0.18 | 1.54 / 1.64 | 0.46 |
| investment | uncertainty, Austria | before | +0.34 (0.22) | 0.12 | 1.54 / 1.76 | 0.84 |
| equipment investment | uncertainty, Germany | same | +0.52 (0.57) | 0.36 | 4.45 / 4.34 | 0.11 |
| equipment investment | uncertainty, Germany | before | +0.77 (0.38) | 0.04 | 4.45 / 4.38 | 0.17 |
| equipment investment | tone, events in Austria | same | -0.41 (0.52) | 0.44 | 4.45 / 4.63 | 0.69 |
| equipment investment | tone, events in Austria | before | +0.38 (0.47) | 0.42 | 4.45 / 4.47 | 0.32 |
| equipment investment | uncertainty, Austria | same | +0.42 (0.53) | 0.43 | 4.45 / 4.35 | 0.11 |
| equipment investment | uncertainty, Austria | before | +0.85 (0.64) | 0.18 | 4.45 / 4.64 | 0.28 |

**Count of the tests.** 66 primary tests (with the extended controls and the equation of the euro area): 6 have p < 0.05, 3.3 are expected by chance, 2 of the 6 also lower the held-out error, and none survives the correction for their number (Holm). All 176 tests: 14, 8.8 expected, 8 with a lower held-out error, none after the correction.
Two spending tests hold in both periods and are **not adopted**: equipment investment *rises* with German uncertainty of the quarter before (+0.77, error 0.38; held out 4.45 to 4.38), against theory; and consumption rises with the *number* of reports on Austria in the quarter before (+0.18, error 0.07; 0.63 to 0.60), a secondary measure without an explanation, one of 110.

- The one regular effect is German uncertainty on consumer confidence in the same quarter. With further controls (unemployment, inflation, energy prices, share returns) it falls to -0.5 (0.2).
- One quarter later it is gone (-0.1, error 0.4). News of today say nothing about the confidence of tomorrow that confidence itself does not say.
- German uncertainty of the quarter before goes with **more** investment (+0.33, error 0.13), against theory, and makes the held-out error 9 % larger. It is not used.
- The index for Austria (World Uncertainty Index) lowers consumption in the next quarter in 1996 to 2015 (-0.21, error 0.07) and makes the held-out error 16 % larger. **Not adopted.**

### 4.2 Report or cause?

Share of the variance of each measure that the fundamentals of the same and the last quarter explain (adjusted, 1999 to 2026 without the pandemic):

| Measure | Fundamentals | Its own past quarter | Both |
|---|---|---|---|
| Uncertainty, Germany | 0.51 | 0.43 | 0.58 |
| Uncertainty, Europe | 0.47 | 0.53 | 0.63 |
| Tone of events in Austria against the world | 0.33 | 0.41 | 0.54 |
| Geopolitical risk, world | 0.03 | 0.51 | 0.51 |
| Uncertainty, Austria | -0.03 | 0.21 | 0.15 |

The tone series is weaker than it looks: the scale of GDELT jumps in November 2012 and again in February and March 2015 (yearly mean of all events 5.4 in 2009, 2.5 in 2014, -2.1 in 2016). The difference to the world removes the jump of the level, not that of the spread, so the held-out test of the tone is unfair to it. This was seen after the test had been fixed.
A look at 2015-Q3 to 2026-Q3 alone (36 quarters, no held-out part possible) finds no link with confidence, and a *negative* one of better tone with investment (-0.70, error 0.24) and consumption (-0.23, error 0.09) in the next quarter, against theory.

Half of policy uncertainty is a report of the economy. The rest has no measurable effect on spending: a standard deviation of it changes consumption over the following year by -0.11 % (error 0.09) and investment by +0.11 % (0.39).

### 4.3 How stable is the one effect

| Consumer confidence on German uncertainty of the same quarter | Coefficient | Held-out error without / with news |
|---|---|---|
| Estimated 1996 to 2007 | -0.7 (0.3) | |
| 2008 to 2015 | -1.0 (0.5) | |
| 2016 to 2026 | -2.7 (0.8) | |
| All test quarters | | 3.69 / 3.05 |
| without 2022 | | 2.36 / 2.24 |
| Estimated again each quarter from 2006 | | 3.25 / 2.91 |

This is an association given the news of the same quarter, and not a forecast. In 2022 war, energy prices, uncertainty and the fall of confidence came together.

### 4.4 Decay of attention (measured)

Excess over the 60 days before, seven-day means, from the peak on.

| Event | Half, daily values | Half, seven-day means | One tenth | Left after 30 days |
|---|---|---|---|---|
| flood 2013, articles on places in Austria | 2 days | 9 days | 20 days | 2% |
| flood 2024, articles on places in Austria | 2 days | 5 days | 18 days | 0% |
| flood Jun 2016 | 2 days | 5 days | 19 days | 0% |
| flood Jul 2021 | 3 days | 5 days | 11 days | 1% |
| flood Sep 2024 | 2 days | 4 days | 11 days | 2% |
| drought summer 2018 | 2 days | 5 days | 23 days | 3% |
| drought summer 2022 | 1 days | 6 days | 56 days | more than the peak |
| short-time work, pandemic 2020 | 4 days | 10 days | 24 days | 9% |
| economic crisis, pandemic 2020 | 10 days | 16 days | 62 days | 20% |
| crash of shares 2020 | 1 days | 7 days | 24 days | 7% |
| blackout Jan 2021 grid split | 7 days | 19 days | 50 days | 42% |
| blackout Iberia Apr 2025 | 1 days | 4 days | 9 days | 0% |
| inflation 2022 | 1 days | 4 days | 9 days | 25% |
| electricity price 2022 | 3 days | 17 days | 54 days | 31% |
| insolvency of Signa 2023 | 2 days | 4 days | 8 days | 4% |
| election 2019 | 2 days | 4 days | 7 days | 0% |
| election 2024 | 2 days | 4 days | 5 days | 0% |

The first two rows count reports on floods that name a place in Austria (GDELT); the others are page views in the German Wikipedia.

- Median half-life 5 days on seven-day means (quartiles 4 to 9) and 2 days on daily values; smoothing lengthens it, so the truth lies between. Floods and elections fade in 4 to 5 days (reports on the flood of 2013: 9), slow economic topics in 10 to 17.
- Two exponentials fit better than one in most cases: a fast part of 2.2 days (weight 0.93) and a slow one of 17 days (medians). The slow part is badly determined, in several events it does not end within the window. A power law fits worse than two exponentials in every event.
- With these half-lives an event in the middle of a season leaves about 5 % of its attention to the next one. Uncertainty lasts longer than any single topic: the monthly German index has an autocorrelation of 0.63 after one month and 0.26 after a year, the quarterly one of 0.63.
- Not measurable: 2002 and 2008 (no free daily data).

### 4.5 Dated events and confidence

Monthly surveys of the European Commission, mean of the three months from the event on minus the three before, Austria minus euro area, balance points. In brackets the share of all months with a larger fall.

| Event | Consumers | Industry |
|---|---|---|
| Flood August 2002 | -0.3 (0.39) | +0.3 (0.56) |
| Flood June 2013 | -2.5 (0.09) | -1.8 (0.20) |
| Flood September 2024 | -3.1 (0.07) | +1.6 (0.79) |
| September 2008 | +0.9 (0.68) | +1.5 (0.78) |
| March 2020 | +0.3 (0.55) | +0.7 (0.64) |
| March 2022 | -0.9 (0.31) | +2.3 (0.87) |

After the floods of 2013 and 2024 Austrian households became gloomier than those of the euro area, after the largest one (2002) they did not. Three events prove nothing. The large crises hit Austria and the euro area alike.

## 5. Review and prototype: share market

### 5.1 Facts to be met (targets)

- Shiller 1981 and Campbell and Shiller 1988 (summary, abstract): prices swing far more than the value of later dividends; the valuation ratio varies too much, and it says something about returns over many years.
- Cont 2001 (summary): returns are hardly autocorrelated, volatility comes in clusters, tails are fat and become thinner over longer periods.
- The table in section 5.4 turns these into 21 numbers with a band. The bands come from the data alone: 90 % of a block bootstrap of the implicit Austrian index, and the 10th to 90th percentile of 16 countries, 1950 to 2020 (Jordà-Schularick-Taylor, offline).
- Returns of the next year from the dividend yield: median correlation of 0.22 over one year and 0.24 over five years in 16 countries, 1950 to 2020 (measured, offline). Predictability by valuation is weak.

### 5.2 What moves Austrian shares (estimated)

Real quarterly return of the implicit index in log points, estimation to 2012, test 2013 to 2026 without the pandemic and its neighbours.

| Regressors | R2 to 2012 | R2 out of sample | Coefficients, % |
|---|---|---|---|
| change of euro-area industry confidence (10 points), euro-area GDP | 0.31 | +0.14 | 20.9 (6.7), -3.7 (2.4) |
| the same and German uncertainty (change of the log) | 0.36 | +0.12 | uncertainty -8.2 (4.1) |
| German uncertainty alone | 0.13 | -0.06 | -12.8 (6.2) |
| the first and GDP of the **next** quarter | 0.46 | -0.05 | next GDP +10.4 (2.3) |
| the first and the change of the interest rate | 0.43 | -0.43 | rate -12.4 (5.7) |
| valuation, or confidence, or news of the quarter **before** | 0.00 to 0.06 | -0.08 to +0.01 | |

(The last two rows use the sample from 2002-Q4.) With 2020 and 2021 in the test all lines with the cycle have a negative R2: production fell and returned within two quarters, shares did not follow it.

- Shares and confidence move together; nothing known a quarter earlier helps. This is what an efficient market implies.
- News go with share prices in the same quarter, but add nothing out of sample beyond confidence.
- The interest rate is not a stable driver, so the "discount rate from the simulated interest rate" stays without measured support in Austria.
- Profits follow GDP: entrepreneurial income of corporations +0.6 % (0.3) in the same and +0.9 % (0.2) in the next quarter per % of GDP; held out, error 1.79 against 1.97 without. Dividends (`D42`) cannot be explained.

**Volatility.** One quarter ahead, fixed parameters, index of the World Bank, 1990 to 2012 against 2013 to 2026. Gain in the log score over a constant normal distribution (error in brackets):

| Model | Parameters | Gain, held out |
|---|---|---|
| Student t, constant | 3 | +0.11 (0.03) |
| GARCH, normal | 4 | +0.03 (0.06) |
| GARCH, Student t | 5 | +0.13 (0.04) |
| Two regimes | 6 | **+0.15 (0.05)** |

Fat tails matter, clustering hardly at the scale of a quarter. The regimes: calm with a deviation of 7.9 % a quarter, stress with 19.1 %; a stress lasts 3.6 quarters and begins every 10 calm quarters.

### 5.3 Model families

| Family | Needs | Reproduces | Fails | Cost | Verdict |
|---|---|---|---|---|---|
| **A** Present value with a changing discount rate (Campbell and Shiller), normal shocks | profits, persistence of the valuation | excess volatility, range of valuation, long swings | fat tails, link with GDP | smallest | the skeleton |
| **B** Factor model with GARCH | returns and factors | tails, link with the cycle of the same quarter | no anchor: price and profits drift apart over 75 years (ratio 13 to 63) | smallest | not alone |
| **C** Agents, fundamentalists and chartists (Brock and Hommes 1998, summary; Lux and Marchesi 1999, summary; Franke and Westerhoff 2011, read) | daily data for the estimation, none free for Austria | tails and clustering of **daily** returns from the behaviour of the traders | with the published parameters too calm (15.6 % a year), no link with GDP | 100 times A, still small | for a later view of days, if wanted |
| **D, E** Hybrid: present value with surprises of the cycle, drawn residuals and two regimes | A, and the record of `residuals.csv` | most of A and B | lead over GDP | smallest | **recommended: E** |

Regime models of the market with the business cycle go back to Hamilton and Lin 1996 (from memory, not looked up). For family C the published parameters were taken as they are; no attempt was made to fit them, so its failure is that of the parameters of another market and not of the idea.

### 5.4 Simulation against the record

Returns are log changes in log points (-43 is a fall of 35 %, -51 one of 40 %); falls below a peak are in percent. 400 seeded paths of 75 years on the cycle of `economy2`. Median of the paths; * = outside the band. First block quarterly, second block yearly.

| Real price return | Record | Band | A | B | C | D | D- | D+ | E |
|---|---|---|---|---|---|---|---|---|---|
| mean, % a year | 1.33 | -6.74 to 9.83 | 0.83 | 0.93 | 0.73 | 0.77 | 0.51 | 0.79 | 0.78 |
| deviation, % a year | 23.02 | 17.75 to 27.66 | 23.43 | 21.03 | 15.59* | 22.57 | 22.20 | 21.95 | 23.34 |
| excess kurtosis | 2.88 | 0.49 to 4.12 | -0.08* | 1.30 | 1.14 | 3.65 | 3.88 | 3.16 | 4.22* |
| worst quarter, log points | -43.37 | -43.37 to -28.86 | -32.80 | -37.98 | -26.15* | -46.60* | -45.83* | -43.97* | -51.10* |
| autocorrelation of returns, 1 quarter | 0.18 | 0.02 to 0.34 | -0.02* | 0.07 | -0.03* | 0.03 | 0.05 | 0.08 | -0.01* |
| of absolute returns, 1 quarter | 0.1 | -0.06 to 0.25 | -0.00 | 0.13 | 0.10 | 0.02 | 0.05 | 0.04 | 0.02 |
| of absolute returns, mean of 1 to 4 | 0.07 | -0.01 to 0.15 | -0.00 | 0.05 | 0.05 | 0.06 | 0.06 | 0.06 | 0.05 |
| correlation with GDP growth, same quarter | 0.17 | -0.17 to 0.39 | 0.05 | 0.27 | 0.01 | 0.25 | 0.26 | 0.26 | 0.22 |
| with GDP growth of the next quarter | 0.27 | -0.1 to 0.52 | 0.02 | 0.13 | 0.00 | 0.08 | 0.09 | 0.20 | 0.06 |
| **Yearly (16 countries, 1950 to 2020)** | | | | | | | | | |
| mean, % a year | 2.31 | -0.14 to 4.6 | 0.83 | 0.93 | 0.73 | 0.77 | 0.51 | 0.79 | 0.78 |
| deviation, % | 21.92 | 19.61 to 26.26 | 22.51 | 21.94 | 14.88* | 21.65 | 22.08 | 22.04 | 21.69 |
| autocorrelation, 1 year | 0.02 | -0.1 to 0.29 | -0.10* | -0.08 | -0.11* | -0.18* | -0.11* | -0.16* | -0.13* |
| excess kurtosis | 0.67 | 0.15 to 2.66 | -0.20* | 0.40 | 0.53 | 0.53 | 0.59 | 0.50 | 0.56 |
| deepest fall, % | -71.47 | -92.48 to -56.57 | -73.25 | -79.01 | -51.10* | -67.86 | -80.70 | -71.06 | -72.40 |
| longest time below a peak, years | 31.5 | 21 to 50 | 32.75 | 36.75 | 26.75 | 32.38 | 38.12 | 32.25 | 32.00 |
| falls of 40 % and more in 100 years | 2.82 | 1.41 to 4.93 | 5.33* | 4.00 | 2.67 | 4.00 | 4.00 | 4.00 | 4.00 |
| price-dividend ratio, 5th percentile | 16.44 | 13.68 to 23.87 | 17.54 | 13.26* | 22.58 | 18.53 | 12.41* | 18.00 | 17.66 |
| 95th percentile | 61.17 | 39.77 to 129.1 | 48.26 | 62.97 | 41.54 | 43.77 | 63.39 | 44.89 | 45.03 |
| its autocorrelation, 1 year | 0.7 | 0.53 to 0.87 | 0.72 | 0.89* | 0.72 | 0.65 | 0.89* | 0.68 | 0.71 |
| correlation with GDP growth, same year | 0.06 | -0.04 to 0.26 | 0.11 | 0.33* | 0.02 | 0.26* | 0.30* | 0.38* | 0.25 |
| with GDP growth of the next year | 0.31 | 0.2 to 0.53 | 0.00* | 0.10* | -0.01* | 0.09* | 0.11* | 0.18* | 0.08* |

D and E are the hybrid. **D** reacts to the whole change of confidence, **E** only to its surprise. D+ lets the market see the euro-area shock of the next season; D- has no return of the valuation.

- D, D+ and B meet 17 of 21 targets, E 16, A and D- 15, C 14. **The count alone does not choose between them.** B fails exactly where the length of the game matters: without an anchor the price-dividend ratio wanders.
- **Not met by any model:** the correlation of 0.31 between shares and GDP of the next year. In the data shares run ahead of the economy; in the model the economy has no news of the next year that the market could know. D+ comes nearest (0.18).
- The lower bound of the worst quarter is the worst quarter of the sample itself (-43), because a bootstrap cannot go beyond it. The index of the World Bank has -62 for the same quarter, so the -51 of E is no clear fault.
- Yearly returns of E swing back slightly (-0.13 against 0.02). With a more persistent valuation (0.97 instead of 0.94) this shrinks to -0.07. The persistence is known only between about 0.92 and 0.98.
- The real price rises by 0.8 % a year, because profits follow the potential output of the Ageing Report. The record of 16 countries has 2.3 % (1950 to 2020), Austria 1.3 % (1999 to 2026). **A century like the last one is not in the model, since its growth is not.**

### 5.5 Held-out fan

All parameters to 2012-Q4, origins to 2026-Q1, cumulated real return in log points. CRPS is the error of the whole distribution, lower is better; "coverage" is the share of outcomes in the 80 % band.

| | 1 quarter: CRPS, coverage | 4 quarters | 8 quarters | 20 quarters |
|---|---|---|---|---|
| Draws from the past returns | 5.12, 0.92 | 10.92, 0.90 | 13.12, 0.98 | 16.86, 1.00 |
| A | 5.18, 0.94 | 10.88, 0.90 | 12.44, 0.93 | 12.96, 1.00 |
| B | 6.29, 0.92 | 11.55, 0.86 | 11.72, 0.96 | 14.05, 1.00 |
| D | 6.45, 0.88 | 12.25, 0.84 | 11.47, 0.87 | 11.25, 1.00 |
| **E** | **4.87**, 0.94 | **10.59**, 0.84 | 12.02, 0.93 | 12.40, 1.00 |

- **E was added after D had been tested.** D lost at one quarter against simple draws, because the return to the mean of confidence gave it a predictable part that the market does not have. The change follows from theory (only surprises move prices), but the test is not blind for it. E is 5 % better than the draws at one quarter.
- The loading of E on the surprise of confidence is 23.5 (8.5) to 2012 and 9.7 (5.1) after; as an explanation of the same quarter it fails out of sample (R2 -0.08). It is a weak link, not a law.
- The gain at 20 quarters rests on two or three independent periods and on the calm years after 2012. It shows that the bands of the anchored models are not too narrow, and no more. All bands are too wide for these years.

**Fan of 75 years**, real price index of E, 2026-Q3 = 1: after 25 years 1.23 (5 to 95 %: 0.71 to 2.11), after 50 years 1.55 (0.80 to 2.39), after 75 years 1.79 (1.08 to 3.18). With reinvested dividends of about 3.3 % (design, near the median of the 16 countries) the real total return is about 4 % a year.

## 6. Feedbacks into the economy

| Feedback | Austrian evidence | Recommendation |
|---|---|---|
| Wealth to consumption | **Measured here: nothing.** Consumption on the mean quarterly return of the last four quarters +0.07 % growth per 10 log points (error 0.10), held-out error unchanged. *Published*: 5 cents per euro of financial wealth in household data (Albacete and Lindner 2017, abstract), 0.05 of total wealth with a long delay and a small effect on GDP (Fenz and Fessler 2008, read in part); euro area 4.5 cents of financial wealth, not significant in Germany (ECB working paper 2157, read in part) | off; as a switch 5 cents per euro |
| Size of it | households hold 63 bn EUR of listed shares, 23 % of a year's consumption; only 6.1 % of households own shares (OeNB 2021). A crash of 40 % costs 0.46 % of consumption, once and slowly | small in any case |
| Cost of equity to investment | **None.** Investment on the return of the last quarter -0.12 % (0.22) per 10 %, on the mean of the last four quarters -0.06 % (0.29); held-out error larger | off |
| New shares as finance | net issues of listed shares by non-financial firms are 2 % of investment on average (-2 to 15 %) | off; listed firms may raise equity as an event (design) |
| Shares to confidence | consumer confidence +0.7 points (0.4) and industry +0.3 (0.3) per 10 % return of the quarter before; held-out errors 0.338 to 0.320 and 0.366 to 0.354 (ratio of 10 points), p = 0.06 and 0.00 | the only link that helps out of sample; the coefficients to 2012 are not significant. Switch, off at first |

With 5 cents per euro the largest crash in the fan moves GDP by less than 0.2 % (0.46 % x weight of consumption 0.344). The share market is a mirror of the simulated economy, and a stage for its firms, but no motor.

## 7. Time step

**The season is enough for the economy; it is too coarse to look at.** A quarter has almost no clustering of volatility, and a crash is one number.

- Weekly points can be drawn as a bridge between the ends of two seasons with the volatility of the regime. They change no result, need no estimate and cost 13 numbers per index and firm.
- Daily steps make sense only with family C. It costs about 100 times more, still little, but its parameters could not be estimated for Austria because no free daily series exists.
- News need days inside the season only for the display: when an item appears and fades. The season sum is what counts for the model.

## 8. Design questions for the owner

1. **Should news move the economy?** Recommended: no by default; a switch with the measured coefficient for the news that the game's own events create. A strong effect would be design and must be labelled so.
2. **Where do the texts come from?** Recommended: templates written for the game, with names, numbers and causes from the simulation; no real newspaper, no real journalist, no quotation. A link leads from each item to the page Why.
3. **May the player influence the news?** Recommended: not in the first version. Later perhaps an information campaign as a measure, whose effect would be design.
4. **What is the index called?** Recommended: a name of its own, for example "Index der Wiener Aktien (simuliert)". "ATX" is a name of the exchange and was not cleared.
5. **What does the record before 2026 show?** Recommended: the implicit index of Eurostat from 1999 (CC BY 4.0), marked as computed; before that no index, unless the terms of the OECD series (from 1957) are settled.
6. **Real listed firms with simulated prices?** Recommended: only as an index of value (start = 100) without prices in euro and without a real past, always marked "simulated", with the existing switch to generated names; and only after the legal reading of flag 26.
7. **Can the player buy shares?** Recommended: no. The player leads the water supply; a depot would turn the game into another one and invite the reading as investment advice. Possible later: a reserve of the water fund that follows the market.
8. **Which feedbacks are on?** Recommended: none at first. Wealth effect with 5 cents per euro as a switch marked "published, not confirmed here".
9. **Should the market know the coming season?** The data show a lead of shares; D+ copies it by looking at the drawn shock of the next season. Recommended: no, because the player could read the future of the campaign from the index.
10. **Season or week?** Recommended: one step a season, with 13 weekly points for the display.
11. **How strong are crashes?** Recommended: as in the record (falls of 40 % and more: 4 a century in the model, 2.8 in the record; depth of the worst about 70 %), no cap.
12. **Uncertainty shown to the player?** Recommended: one seeded path and the fan of 200, as for GDP.
13. **Growth of shares.** Recommended: tied to the profits of the simulated economy, about 0.8 % a year above inflation plus dividends. The higher returns of the past would contradict the Ageing Report used for GDP.

### Decisions of 2026-12-25

Answers to the questions above, status **game design**, taken by the coordinator to whom the owner had delegated them.

1. News do not move the economy by default. The coupling is a switch, off.
2. Own templates; no real media texts and no names of media.
3. The player does not influence the news now.
4. The index has a name of its own, never "ATX" or another trademark.
5. Record before 2026: the index derived from Eurostat from 1999 on, labelled as computed from accounts, with its known shortfall stated.
6. Listed firms: index with base 100, marked "(simulated)", behind the existing switch to generated names, which covers everything. Real names stay subject to flag 26 of `CREDITS.md`, a legal check by the owner before a release.
7. The player cannot buy shares.
8. Feedbacks into the economy are off. The wealth effect is a switch with the size measured here, documented as not significant.
9. The market sees no future season.
10. One step is a season; weekly points are for the display only.
11. Crashes as strong as in the record, no cap.
12. One path and the fan.
13. Growth tied to the simulated profits, plus dividends.

Data marked "offline only" or "blocked" ship in no form, also not as fitted constants that reproduce a series. The parameters of the game are therefore fitted on Eurostat data alone; `docs/modules/market.md`, section 6, says what that costs.

## 9. What is uncertain

- The news measures are German, European or made by a program from world news. A true Austrian series could give another answer (`news-data.md`, section 5).
- The return equation rests on 55 quarters to 2012, with one crash that dominates it.
- The persistence of the valuation and the level of the dividend yield are not identified for Austria. No open dividend series of the listed firms exists.
- The own part of single firms has no open data. Only the split into financial and other shares is measured: loadings 1.26 and 0.88 to 2012, 1.17 and 0.92 after.
- The cycle in the prototype was estimated again in Python after the equations of `economy.md`; the Rust model was not run.
- All accounts are revised data. Real investors and newspapers knew the first releases.
- Several news measures were tried on six equations. The count of tests is given with the table; single stars mean little.
- Papers marked "summary" or "abstract" must be read before one of their equations is used in code.

## 10. Order of building (proposal)

(1) News items with attention for the display, no effect. (2) Index and two sectors with the fan, no feedback. (3) Listed named firms. (4) Weekly points. (5) Switches for the feedbacks. Each step is useful alone and has its own test: the table of section 5.4 as a check in Rust, and `shadow_changes_nothing` with all switches off.

## 11. Sources of the review

Albacete, N. and Lindner, P. (2017), Monetary Policy & the Economy Q2/17, OeNB. Baker, S., Bloom, N. and Davis, S. (2016), Quarterly Journal of Economics 131(4). Barsky, R. and Sims, E. (2012), American Economic Review 102(4). Brock, W. and Hommes, C. (1998), Journal of Economic Dynamics and Control 22.
Campbell, J. and Shiller, R. (1988), Journal of Finance 43(3). Candia, C. et al. (2019), Nature Human Behaviour 3. Choi, S., Jeong, J., Park, D. and Yoo, D. (2024), CAMA working paper 6/2024. Cont, R. (2001), Quantitative Finance 1(2). European Central Bank working paper 2157 (2018).
Fenz, G. and Fessler, P. (2008), Monetary Policy & the Economy Q4/08, OeNB. Franke, R. and Westerhoff, F. (2011), BERG working paper 78, Bamberg. Lagerborg, A., Pappa, E. and Ravn, M. (2023), Review of Economic Studies 90(3). Lux, T. and Marchesi, M. (1999), Nature 397.
