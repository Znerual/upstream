# 2026-12-23: Economic model: price channel, estimates and the years 2021 to 2023 held out

Command: `cargo run --release -p upstream-game --example economy2_prices -- regions/austria regions/common data/processed/austria/economy/inputs`. Data: Eurostat producer, import and consumer prices and the labour cost index, input-output table of 2015. Errors are robust to correlation between products and over four quarters (Driscoll and Kraay 1998); every series has a mean per season.

**Producer prices.** The price change on the change of the unit cost at lags 0 to 2, 42 quarters of 2010 to 2020 (the wage index begins in 2009): food 0.99, 0.25, 0.27 (sum 1.51, error 0.18), materials 0.52, 0.50, 0.09 (1.11, 0.10), finished goods 0.28, 0.03, 0.06 (0.36, 0.11). Simulated from the import prices, wages, services and energy prices that really came, the error of the price level (18 products):

| Years held out | Estimated | Full pass-through | Mean of the past | Autoregression |
|---|---:|---:|---:|---:|
| 2021 to 2023 | 7.6 % | 8.5 % | 16.0 % | 15.9 % |
| 2024 to 2026 | 2.2 % | 1.8 % | 2.5 % | 2.6 % |

The test is conditional: it uses the outcomes of the costs. It shows that costs explain about half of the error of a forecast without them, not that prices can be forecast.

**Consumer prices, wages (from 2010), interest, confidence** (error a quarter in 2021 to 2023, model against the mean of the past): food 0.87 / 1.79; energy 4.26 / 6.11; services 0.49 / 0.83; wages 0.70 / 0.92; goods 1.06 / 1.18. Inflation in the equation of the interest rate improves it (0.58 against 0.75). In the equation of the confidence of the households it is significant before 2021 (-0.54, error 0.18) and makes the forecast worse (0.88 against 0.62).

**Not adopted**: goods on import prices; confidence on inflation; consumption on the real wage, inflation or the relative energy price (tried with lags 0 to 2 on 2000 to 2019 and to 2026 in a prototype: no coefficient with the expected sign is distinguishable from zero at 5 %).

**The model of the game** with the import and electricity prices from 2021 on (consumer prices above their trend, percent, record and model): end of 2021 2.0 and 2.7, end of 2022 10.7 and 6.1, end of 2023 13.8 and 5.3, end of 2025 16.0 and 3.6. The effect of electricity in it was estimated with these years. The lasting part of the inflation is missing.

**In campaigns** (20 seeds to 2100, `economy2_check`): inflation 0.0 points against normal (5 to 95 %: -1.3 to 1.0); insolvencies 1.46 % a year with the prices and 1.45 % without; a price of electricity twice as high in 2040 and 2041 raises them to 1.66 % in 2040 to 2042 (1.46 % without the rise). GDP and the water fund change by less than 0.1 %.
