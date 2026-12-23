# Economic model: review, prototype and recommended architecture

Research date: 2026-12-23. Branch `game/economy-2`. Nothing here is wired into the game. The data are listed in
[economy-data.md](economy-data.md). Every number is marked **measured** (computed from published statistics), **published**
(taken from a paper that was read), **estimated** (a regression of this study), or **design** (chosen, no evidence).
"Abstract" after a paper means that only the abstract was read.

## 1. Result in short

- The input-output core of Austria is solid. It reproduces the published multipliers to 0.5 %.
- Confidence helps to explain investment. For consumption the effect has the expected sign but is not significant.
- The small quarterly model forecasts Austrian GDP about as well as an autoregression, not better. The published
  agent-based model for Austria has the same result. The simulated future is therefore a fan of plausible paths, not a forecast.
- Over 80 years the simulated economy neither explodes nor dies out, and its cycle has about the size of 1996 to 2019.
- Insolvency from simulated balance sheets reacts to the cycle in the right direction and order of size without tuning on it.
- The regional split explains almost nothing of the growth differences between states in normal years. States need shocks of their own.

## 2. Recommended architecture

**Core.** 64 products (CPA, the published resolution) in 9 federal states, 576 cells, one step per season. Each cell has output, capacity,
stocks of storable inputs, employment and a population of firms.

1. *Foreign cycle.* Euro-area GDP growth and industrial confidence as a two-equation process with seeded shocks drawn from the residuals of the
   record (estimated).
2. *Confidence.* Industry and consumers, each with memory; they react to euro-area and domestic growth (estimated).
3. *Final demand.* Exports follow the euro area; investment follows industrial confidence and past growth (accelerator); consumption follows
   its own past and, weakly, consumer confidence; public consumption has its own process (estimated). A correction of 4 % of the output gap per
   quarter ties demand to potential output (design, see 5.3).
4. *Potential output.* Growth of the 2027 Ageing Report (published), times the population, water-capital and loss factors that the game already has.
5. *Cells.* Demand is spread with the inverse of the 576 x 576 matrix (measured nationally, estimated between states). In a season without
   shortage this is one matrix product with four fixed vectors.
6. *Shock solver.* Only in seasons with a loss of capacity, water or electricity: 13 weekly steps with stocks, bottlenecks and rationing
   (section 3.1).
7. *Firms.* A cell holds named firms with their share of the cell, and a synthetic remainder. Each has equity, cash, debt and margin.
   A firm fails when cash falls below -10 % or equity below -30 % of its balance sheet (published, SIMA). Entry follows demand growth
   (estimated) and the profit of the cell (design).
8. *World.* Global companies are attached to a country-sector cell of the world table. Their revenue follows the demand of that cell and a share
   of their own. They touch Austria through exports, imports, prices and their Austrian subsidiaries. They do not drive the world cycle.

**What each part rests on**

| Part | Status |
|---|---|
| National input-output table, regional value added, employment by industry and state | measured |
| Trade between the states | estimated by location quotients, error known only from other countries |
| Response of demand and confidence | estimated, 1996 to 2015, weak for consumption |
| Balance-sheet quartiles, normal insolvency rates, insolvency thresholds | published |
| Days of stock, spare capacity, replacement by imports, change of supplier | design |
| Shares of named firms in their cell | measured where revenue is open, else estimated from size class |
| Futures of single real firms | simulated; no claim about the real firm |

**Cost per season.** Prototype in Python: 0.004 ms for the cells, about 8 ms for 13 weekly shock steps (33 ms for 52 weeks). Firm balance sheets were
not timed separately; they are vector operations. The limit of 50 ms per season looks safe, but this has to be measured in Rust.

**Couplings.** "In" means that the economy reads the value, "out" that it writes it.

| Quantity | Direction | Interface today | Change |
|---|---|---|---|
| GDP after the record | out | `gdp.rs` `GdpSeries::at`, `trend_growth`; `economy.rs` `potential_at_season` | the simulated path replaces the fixed 1.24 % trend from the projection year on; the record and the official forecast stay |
| Output gap of shortages | in | `economy.rs` `output_gap` (sector share x sensitivity x unserved share) | replaced by the shock solver for the cells of the units that are short |
| Flood, capital loss, scars | in | `links.rs` `step_capital`, `potential_factor` | loss of capacity by unit and industry instead of one national factor |
| Water demand of industry | out | `water_use/demand.rs` `Industry`; held at 2023 values after the record | multiplied by the output of the cell; water intensity stays an assumption |
| Electricity demand by sector | out | `energy.rs` `weather_demand_gwh` (yearly GWh); hourly balance on `energy/integration` | yearly or seasonal demand by sector from output; an electricity shortage returns as a loss of capacity |
| Water fund revenue | out | `economy.rs` `step_economy`, `close_budget` (levy = tax level x GDP / 4, tariffs) | no new code: it follows GDP and the delivered volume |
| Migration | out | `population_path.rs` `MigrationSettings::factor(growth_dev, debt_years)` | input becomes simulated growth, later the state's employment |
| Population | in | `economy.rs` `step_population_link` | unchanged; must not be counted a second time in potential growth |
| Food trade and prices | both | `food.rs` `price_index`, `food_year` | harvest sets the output of A01; income moves demand; the world price stays in `food.rs` |
| Historic world events | in | `world_events.toml` | used only up to the end of the record; afterwards the stochastic cycle replaces them |
| Employment | out | none | new: by state and industry, for display and migration |

Two double counts have to be avoided: the Ageing Report already contains a fall in labour input, and the historic GDP already contains its floods and crises.

**Order of building.** (1) GDP path with the seeded cycle and the 576 cells; (2) water, electricity and employment; (3) shock solver;
(4) firms with entry and exit; (5) global companies. Each step is useful alone and has its own test.

## 3. Review of the behaviour rules

### 3.1 Shocks in supply chains

- Hallegatte 2008 (abstract): ARIO model, Louisiana after Katrina. Direct losses of 107 billion USD become total costs of 149 billion; the ratio
  grows with the size of the disaster.
- Hallegatte 2014 (abstract): the version with stocks separates inputs that cannot be stored and stop everything (electricity, water), storable
  essential inputs (steel, chemicals), and inessential ones. The first class is exactly what this game produces.
- Pichler et al. 2022 (read, arXiv 2102.09608): orders (eq. 2), capacity (5), input bottlenecks (6 to 11: Leontief 7, by criticality 8 to 10, linear 11), realised output (12),
  rationing (13 to 15), stocks (16), hiring (17, 18). Production functions between Leontief and linear fit the United Kingdom best.
  The criticality survey behind them is by IHS Markit; its licence is not clear, so it is not used.
- Diem et al. 2022 (read, eq. 1): 32 Hungarian firms (0.035 %) each put about 23 % of national output at risk. The risk sits in firm links that sector tables do
  not show. A sector model without these links understates single-firm failures.
- Acemoglu et al. 2012 (abstract): single shocks move the aggregate only if sectors differ strongly in their role as suppliers.

*Rule recommended:* linear use of inessential inputs, Leontief for goods and energy above 0.1 % of cost, no storage for electricity, water and services.

### 3.2 Macroeconomic agent-based model of Austria

Poledna, Miess, Hommes and Rabitsch 2023 (read) model Austria with all firms at scale. Against an AR(1), the error of the GDP forecast changes by
+1.7, -1.8, -5.5, -3.4 and -2.7 % at 1, 2, 4, 8 and 12 quarters; none of these is significant (their tables 3 and 4). It competes with standard models but does not beat
them. Their code is CC BY-NC-ND 4.0 and must not be copied; the paper is CC BY 4.0.

### 3.3 Expectations and confidence

- Hommes 2011 (summary only): people switch between simple forecasting rules by past success. No Austrian
  estimate was found. A switching rule would be design, so it is not in the first version.
- Carroll 1997 (abstract): impatient households with uncertain income hold a small buffer of savings, and consumption growth follows income growth.
- Carroll, Fuhrer and Wilcox 1994 (first page): confidence and spending move together, but this may only reflect the same bad prospects.
  Section 4.3 finds the same weakness in Austria.

### 3.4 Entry and exit of firms

- Hopenhayn 1992 (abstract): entry and exit follow from the value of a firm in its industry.
- Clementi and Palazzo 2016 (abstract): more firms enter after a good shock; entry and exit make aggregate shocks last longer.
- Delli Gatti et al. 2005 (preprint, partly read): a firm fails when its net worth becomes negative; its unpaid loans weaken the banks and then other firms.
- Puhr and Schneider 2021, SIMA, OeNB (slides and the section on thresholds read): turnover shock, simulated balance sheets, failure below -30 % equity or -10 % cash.
  The -30 % is supported by replicated history and by the literature; the authors call the liquidity threshold weaker.
  Built for Austria, by sector: the best template found.

*Rule recommended:* SIMA for exit, a small estimated response for entry. New firms get generated names and a flag "fictional". A failed real firm is
shown as a simulated event of this game world.

### 3.5 Global companies

Axtell 2001 (preprint read): firm sizes in the United States follow a Zipf law, exponent close to 1 (slopes of -0.96 to -1.04 in the preprint). A cell can therefore be filled
with named firms plus a Pareto tail that adds up to the published total. Identifiable: name, country, industry, revenue of listed firms. Not identifiable from open data:
who supplies whom, output by country of a multinational, and most private firms in Asia. Coverage is in section 4.5.

## 4. Prototype

Scripts (git-ignored) are in `data/logs/economy/`: `io_core.py`, `regional.py`, `qdata.py`, `sentiment.py`, `demography.py`, `sim.py`, `longrun.py`, `shock.py`, `firms.py`, `joined.py`,
`austria_firms.py`, `companies.py`. Run: `uv run --project pipeline --with openpyxl python -I <script>`.

### 4.1 National table (measured)

Rows and columns balance to 0.08 million EUR for 2018, 2022 and 2023. Against the multipliers published by Statistik Austria for 2018 (50 matching products):

| Multiplier | Mean difference | Largest |
|---|---|---|
| Domestic output | 0.48 % | 0.024 (G47) |
| Imports | 0.45 % | 0.006 |
| Domestic and imports | 1.13 % | 0.348 (C19) |

### 4.2 Nine states (estimated)

State output comes from employment by industry and regional value added (2022); six of the 64 products (A01, A02, A03, O, S94, T) have no state data and use the share of their section.
Trade between states: location quotients (FLQ, delta 0.3) for self-supply, distance for the rest, then balanced to the national table (largest gap 0.05 million EUR).

- The value added of the states differs from the accounts by -3 to +5 % (Vienna is 5 % too high).
- States cover 41 % (Burgenland) to 70 % (Vienna) of their use themselves, 60 % on average.
- The output multiplier inside a state is 1.31 on average, against 1.68 for Austria. With delta 0.2 it is 1.38, with 0.4 it is 1.25. This is the main uncertainty.
- Published error of the method: 3.15 % for multipliers in Korea (Flegg et al. 2021); single trade flows are much worse. No Austrian table by states was found to test it.
- Below the states, NUTS 3 value added exists for about ten groups of industries. Municipalities have workplaces and employees but no industry. A split to game units
  needs the industry of firms by postcode (Firmenbuch and GLEIF) and is not tested.

*Check of the split.* The national growth of the demand components, passed through the table, was compared with the growth of the states relative to Austria. The correlation is 0.22 over all years,
0.79 in 2009 and -0.04 in 2020. The spread is 0.24 points in the model and 1.77 in the accounts. **The split shows where an export slump hits, and not much more.**

### 4.3 Confidence and demand (estimated)

One quarter ahead, 1996 to 2015, Newey-West standard errors in brackets; confidence in standard deviations, growth in % per quarter. Two stars: 1 %, one star: 5 %.

| Growth of | Regressors | R2 | Error 2016-24 without 2020-21, model / AR(1) |
|---|---|---|---|
| Consumption | own lag -0.20 (0.10)*, consumer confidence 0.11 (0.08) | 0.06 | 0.72 / 0.73 |
| Investment | own lag -0.30 (0.09)**, industrial confidence 0.66 (0.25)** | 0.14 | 1.68 / 1.83 |
| Investment | own lag -0.37 (0.09)**, confidence 0.59 (0.28)*, GDP growth 0.88 (0.38)*, interest rate -0.30 (0.82), energy price -0.03 (0.08) | 0.23 | 1.72 / 1.83 |
| Equipment | own lag -0.46 (0.08)**, industrial confidence 1.37 (0.44)** | 0.23 | 4.56 / 4.40 |

- With all regressors, consumption reacts to none of unemployment, real income, interest rate or energy price in the next quarter. In the same quarter it follows real income: 0.17 (0.04)**.
- Interest rates and energy prices are not significant in any spending equation. If the game needs these effects, they are design.
- Including 2020 and 2021, larger models forecast much worse than the AR(1) (investment 4.2 against 2.5).

The reverse:

| Confidence of | Regressors | R2 |
|---|---|---|
| Industry | own lag 0.78 (0.04)**, euro-area growth 0.54 (0.06)** | 0.88 |
| Consumers | own lag 0.78 (0.08)**, GDP growth 0.26 (0.11)*, unemployment -0.01 (0.25), inflation -0.08 (0.15), energy price -0.05 (0.03) | 0.73 |

So good times raise confidence, and confidence raises investment. The loop exists, but it is weak, and most of the Austrian cycle comes from abroad.

*Firm births and failures.*

| Measure | Data | Result |
|---|---|---|
| Birth rate | 9 sections, 2007 to 2020 | +0.05 (0.02) points per point of GDP growth; not significant without 2020 (0.06, error 0.10, on the output gap) |
| Rate of all closures | same | no clear response |
| Bankruptcies | 8 groups, 2022-Q3 to 2026-Q3 | +6.2 (1.0) % per point of the interest rate two quarters before; -12 (4) % per 10 points of the economic sentiment indicator, each alone |

The bankruptcy series starts in 2019 and has 17 usable quarters after the pandemic, all with rising rates and falling confidence. With all regressors together the output gap has the wrong sign. These are associations.

### 4.4 Simulation

**Backtest.** Root mean square error of cumulated GDP growth in percentage points, coefficients estimated again at each origin, revised data. "Mean" is the past average growth.

| Origins | Quarters ahead | Model | AR(1) | Mean | Zero growth |
|---|---|---|---|---|---|
| 2006-2017 (48) | 1 / 4 / 8 | 0.73 / 2.61 / 5.81 | 0.71 / 2.18 / 3.53 | 0.75 / 2.22 / 3.50 | 0.78 / 2.38 / 3.67 |
| 2010-2017 (32) | 1 / 4 / 8 | 0.42 / 0.88 / 1.74 | 0.43 / 1.16 / 2.03 | 0.43 / 1.20 / 2.03 | 0.59 / 1.91 / 3.42 |
| 2022-2024 (11) | 1 / 4 / 8 | 0.84 / 1.96 / 3.11 | 0.86 / 2.29 / 3.68 | 0.92 / 2.34 / 3.69 | 0.86 / 1.26 / 1.35 |
| All (75) | 1 / 4 / 8 | 2.78 / 4.70 / 7.07 | 2.62 / 3.87 / 5.17 | 2.29 / 3.62 / 4.79 | 2.30 / 3.64 / 4.73 |

- No difference from the AR(1) is significant (Diebold-Mariano, largest value 1.87 with 11 origins).
- The model is better in calm years and clearly worse through 2008-09 at eight quarters. After 2022 "no growth" beats every model, because Austria stagnated.
- The 80 % band contains the outcome in 79 to 85 % of the cases for 2006 to 2017 and in 55 to 82 % after 2022. It is too narrow for times like these.
- A variant with a correction to the trend lowers the error at eight quarters from 5.81 to 4.79 and stays behind the AR(1).

**80 years, 200 seeds**, growth of potential output from the Ageing Report (0.7 to 1.1 % a year), correction 4 % per quarter:

| Yearly growth | Record 1961-2024 | Record 1996-2019 | Simulation, median (5 to 95 %) |
|---|---|---|---|
| Mean, % | 2.51 | 1.82 | 0.94 (0.80 to 1.05) |
| Standard deviation | 2.27 | 1.50 | 1.71 (1.44 to 2.03) |
| Autocorrelation | 0.20 | 0.27 | 0.33 |
| Worst year, % | -6.5 | -3.7 | -3.6 (-5.8 to -2.4) |
| Cycle, standard deviation (HP filter) | 1.25 | 0.99 | 1.08 (0.88 to 1.32) |
| Years between peaks | 4.1 | 6.0 | 4.0 (3.5 to 4.6) |
| Share of years with falling GDP | 0.12 | 0.08 | 0.28 |

The fan uses the same equations estimated on all quarters to 2026-Q3 without 2020 and 2021. Nothing explodes: after 80 years GDP is within 0.91 to 1.11 times the trend (5 to 95 %). With the estimated correction the band is wider (0.90 to 1.25, 20 seeds), because the estimate has the wrong
sign for investment. Recessions become more frequent than in the record because the trend is only half as high. The pandemic is not among the shocks, so a slump like 2020 is missing.

**Flood closing 20 % of manufacturing in one state for a season**, loss over one year relative to the direct loss:

| Variant | Upper Austria | Burgenland | Vienna |
|---|---|---|---|
| Direct loss, million EUR (share of Austrian value added of the season) | 852 (0.85 %) | 48 (0.05 %) | 307 (0.30 %) |
| Standard (30 days of stock, 5 % spare capacity, 25 % imports) | 0.96 | 0.86 | 0.92 |
| No spare capacity | 1.33 | 1.69 | 1.43 |
| Every input critical (Leontief), 5 days of stock | 1.45 | 1.57 | 2.08 |

In the standard case other states gain about a third of the loss in Upper Austria. Stocks of 15 to 60 days give the same result, because a national shortage of a few percent never empties them.
The picture changes with size: if all manufacturing of Upper Austria stops, the factor is 1.6 with 30 days of stock, 6 with 10 days, and 16 with 10 days and no imports. The last values are model behaviour without
any evidence behind them, and the game must cap them.

**Firms.** 20,000 synthetic firms per section with the OeNB quartiles. The share of missing capital that owners and banks refill is set so that the normal insolvency rate is met. The reaction is a result:

| Test | Simulated change of insolvencies | Observed |
|---|---|---|
| Interest rate +1 point | +13 % on average, median section +9 % | +6 % (1) |
| Demand 3 % below trend for two years | +30 % | not identified |

In the joined run the yearly rate of construction moves between 0.8 and 3.3 % (normal 2.1 %), manufacturing between 0.3 and 1.4 % (0.8 %). Real estate reacts too strongly to interest rates (+52 %).
Construction and transport reach only 1.8 % of their 2.1 %. Demand 3 % lower hits the margin with an assumed labour adjustment of 35 % of sales (design), and margins persist with 0.7 a year (design).
Entry is estimated but was not fed back into output. The feedback from failed firms to banks and suppliers is not modelled.

### 4.5 Companies

Table `data/processed/austria/economy/companies.csv`: 7,289 companies with revenue above 0.1 billion USD, from Wikidata and the SEC, latest value since 2015, converted at the yearly average rate of the ECB. ESEF values are
kept out of it (offline source); where both exist (33 firms), the quartiles of the ratio are 1.00.

| Revenue above | All | Without doubtful values | Of these, groups | Of these, value from 2022 on |
|---|---|---|---|---|
| 1 billion USD | 3,789 | 3,756 | 3,477 | 2,621 |
| 5 billion | 1,527 | 1,513 | 1,412 | 1,124 |
| 10 billion | 968 | 960 | 897 | 689 |
| 50 billion | 247 | 242 | 232 | 157 |

*What is missing.* The counts are what the open sources contain. No open list tells how many such firms exist, so completeness cannot be given in percent. The country mix shows the gaps: of 3,477 groups above
1 billion, 1,950 are in the United States, about 130 in China and 41 in Japan. Many Chinese values date from 2018. Private groups are missing at random. 2,184 groups lack employees and 338 an industry.
Industry comes from the SEC code or from words in the Wikidata industry; the second is rough (Schwarz, a retailer, is placed under food).

*Against world output* (FIGARO 2022, offline; 201 trillion USD). Revenue is not output: trade counts the full sales value, groups work in many industries, and years differ. The ratio is a rough upper guide.

| Industry | Groups | Revenue / world output |
|---|---|---|
| Retail (G47) | 195 | 79 % |
| Mining, oil and gas (B) | 168 | 78 % |
| Cars (C29) | 113 | 74 % |
| Aircraft, ships, trains (C30) | 80 | 70 % |
| Electronics (C26) | 174 | 69 % |
| Pharmaceuticals (C21) | 92 | 64 % |
| Electricity and gas (D) | 181 | 49 % |
| Food (C10-12) | 118 | 21 % |
| Chemicals (C20) | 97 | 21 % |
| Metals (C24) | 53 | 11 % |
| Construction (F) | 69 | 7 % |
| Water supply (E36) | 1 | 1 % |

Insurance (K65) reaches 174 %, because premiums are not output. All groups together have a revenue of 49 trillion USD. The tail exponent is 1.1 for the largest 500, near the Zipf value; it falls to 0.9 for 1,000, a sign of missing firms.

*Austria.* 37 companies above 1 billion USD, 12 above 5 billion, 4 above 10 billion, none above 50 billion (OMV 27, Strabag 21, voestalpine 17, Vienna Insurance Group 10, the last from 2016). No revenue was found for Raiffeisen Bank International, Spar,
XXXLutz or Porsche Holding. The register side is much better: `entities_austria.csv` has 35,809 registered companies with LEI, address and mostly the five-digit industry. An ultimate parent is recorded for only 1,510 active Austrian entities, 653 of them
with a foreign parent (Germany 222, Italy 148, United States and Switzerland 52 each). The Firmenbuch key would close the revenue gap.

## 5. Open design decisions

1. **How is the future shown?** Recommended: one seeded path per campaign, with the fan of 200 paths as information for the player. A single line called "forecast" would be wrong.
2. **Trend after the record.** Recommended: the 2027 Ageing Report (CC BY 4.0) instead of 1.24 % a year. This lowers GDP in 2100 and with it the water fund. The balance of the game must be checked again.
3. **Correction towards the trend.** The data do not identify it. Recommended: 4 % of the gap per quarter, marked as design.
4. **Rare crises.** The record since 1995 has two. Recommended: a separate, seeded crisis event about every 15 years with the size of 2009, switchable, instead of fatter tails in every quarter.
5. **Effects of interest rates and energy prices on demand.** Not significant in Austria. Recommended: act only through firm costs and insolvency, where a mechanism exists.
6. **Shocks of the states.** Recommended: a random state component with the measured spread (1.8 points a year, nominal), because the table does not produce it.
7. **Limits of shock spreading.** Recommended: standard variant, electricity and water not storable, and a cap of three times the direct loss.
8. **Real firms that fail.** Recommended: allowed, as decided, but always labelled "simulated", with no reasons invented beyond the balance sheet, and with a switch to generated names. A legal check of names and trademarks before release is advisable.
9. **Balance sheets of Austrian firms.** Recommended: request the free access key for the Firmenbuch service. Without it, real firms use the quartiles of their industry.
10. **Links between firms.** Recommended: the agreed design (64 products x 9 states). The awards of Austrian public buyers can name the builders and suppliers of the player's own projects; the other open links are for display only.
11. **Water intensity of industry.** Recommended: constant per unit of output with a slow, documented decline; needs its own source work.

## 6. What is uncertain

- Trade between the states has no Austrian benchmark.
- Revised data were used in the backtest. Real forecasters had worse data.
- Consumption hardly reacts to confidence in the estimates, so a strong mood effect in the game would be design.
- Bankruptcy responses rest on 17 quarters.
- The shock solver was tested for a flood in manufacturing only, not for a shortage of electricity or water. Those inputs cannot be stored, so their losses will be larger.
- Papers marked "abstract" must be read before their equations are used in code.
