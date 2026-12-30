# Two tables of the society module: world food price spikes, heat pumps and air conditioning (2026-12-28)

The second round, with other data, is in `water-demand-round-2.md`: the cooling water of power stations and the response of the electricity demand to heat passed, the water of industry failed again.

Written before the series below were opened or any model was fitted. Seen before: the spike years named in
`docs/modules/food-trade.md` (1973-74, 2008, 2011, 2022), and from search results the heat pump stock of all types in 2023 and 2024
(about 491,000 and 537,000) and the sales of 2022 and 2024. The heat pump test is therefore not fully blind for its last end point.

## 1. The chance of a world food price spike

Today a year after the record is a spike with the frequency of the record (`food.rs`), whatever happens in the world. A record year is a spike
when the Austrian import unit value exceeds its centred five-year mean by more than 8 % (`FoodConfig::price_record`).

Models: one logistic regression each, chance of a spike in year y, fitted on 1962 to 1992, tested on 1993 to the last record year.

- F1: world stocks-to-use ratio of wheat, maize and rice at the end of the marketing year before (USDA PSD, public domain).
- F2: El Nino index, mean ONI of October to March that ends in y (NOAA CPC, public domain).
- F3: change of the real price of crude oil from y-1 to y (the oil price record that the game already holds).

A driver passes when, on the held-out years, (a) the Brier score is at least 10 % better than that of the constant chance fitted on the same
training years, (b) the area under the ROC curve is at least 0.70, and (c) the sign is the expected one (F1 negative, F3 positive; F2 either,
but the same in both parts). The limit in (a) is above zero because three drivers are tried on few events. Export bans are not tested: they answer
the price and are no cause known beforehand.

Going on also needs a value of the driver after the record. The game simulates no world harvest, no stocks and no El Nino; it holds a path of the oil price only.
A driver without a path would have to be drawn itself, and then only the clustering of spikes changes. F1 or F2 would in that case stay a finding.

## 2. Heat pumps

Record: yearly domestic sales of heating heat pumps since 1975 and the stock with a life of 20 years (Biermayr et al., Innovative Energietechnologien in
Oesterreich, Marktentwicklung 2024, BMIMI 2025, *read*; no open licence, so the table is not committed, only fitted parameters and single figures).

Model: sales follow a Bass diffusion, `S = (p + q N / M)(M - N)`, with the stock `N` of the year before and `M` = 2.1 million residential buildings (register count
2021). Least squares on the logarithm of the sales of the 15 years up to the origin. Scrapping after 20 years, as in the source.

Test from three origins, 2009, 2014 and 2019, each five years ahead (stock of 2014, 2019 and 2024):

- H1: error of the stock at most 20 % at each end point.
- H2: smaller error than constant sales (mean of the last three years) at two of three end points at least.

If both hold, the heating share of the electricity consumption (`energy.toml`, `heating_share`) grows after the record with the electricity of the stock.
The growth of the total consumption (`demand_growth`, 1.2 % a year, "electrification") already holds heat pumps and is not raised, else they count twice.

## 3. Air conditioning

Record looked for: households with air conditioning, or electricity for space cooling. The household survey of Statistik Austria (Energieverwendung 2025-2026, *read*)
names no air conditioning. Eurostat holds the electricity of households for space cooling by year (`nrg_d_hhq`, CC BY 4.0), and cooling degree days (`nrg_chdd_a`).

Model: `E = CDD exp(a + b y)`, fitted on the years to 2017, tested on 2018 to the last year.

- A1: mean absolute error at most 25 %.
- A2: smaller error than the mean of the last three training years without a trend.
- A3: the series is a measurement. If it does not move with the cooling degree days at all (correlation of the yearly changes below 0.3), it is an assumption of the
  reporting office and tests nothing; then the table stays, whatever A1 and A2 say.

## 4. Decision

What passes goes on by default after the record. What fails, or has no driver in the game, stays as it is. Each test is run once.

## 5. Results (each run once, 2026-12-28)

| No. | Result on the held-out years | Limit | |
|---|---|---|---|
| F1 | not tested: the server of the USDA did not answer (two tries) | | open |
| F2 | Brier score 0.2 % worse than the constant; area 0.48; sign changes | 10 % better; 0.70; same sign | **missed** |
| F3 | Brier score 1.5 % worse than the constant; area 0.67; sign right | 10 % better; 0.70; positive | **missed** |
| H1 | stock five years ahead -12.8 % (2014), +8.0 % (2019), -14.9 % (2024) | 20 % each | met |
| H2 | constant sales give -6.7, -9.8, -22.4 %: the model is better at 2 of 3 | 2 of 3 | met |
| A1 | mean error 72 % | 25 % | **missed** |
| A2 | constant 59 % | better than the constant | **missed** |
| A3 | correlation of the yearly changes with the cooling degree days -0.18 | 0.3 | **missed** |

**Food prices.** By the measure of the game the record 1961 to 2024 has six spikes, three in the fitted and three in the held-out years: 1973, 1974, 1980, 1995, 2004 and 2008. (2011 and 2022 stay below 8 %; earlier texts named them.)
Six events carry no model; a driver would need a far stronger signal than any found. The constant chance stays. Even a passed F1 would not have gone on: the game holds no world stocks.

**Heat pumps.** The model goes on. Fitted on 2010 to 2024 it gives 367,000 heating heat pumps in 2023, 661,000 in 2030, 1.17 million in 2040 and about 1.35 million from 2050, where worn-out devices balance the sales.
Two of the three errors are negative: the model tends to be low, most of all when subsidies and gas prices jump as in 2022. The electricity of an added device, 5 MWh a year, is an estimate; the stock of 2024 used 7 MWh each for room heating (2,853 GWh, same report).

**Air conditioning.** The series stands near 25 TJ from 2010 to 2019, then steps to 71 (2020) and 226 TJ (2022), and it does not follow hot summers. These are steps of the survey or its method, no growth that a model could be tested on. The table (`cooling_share`) stays.
