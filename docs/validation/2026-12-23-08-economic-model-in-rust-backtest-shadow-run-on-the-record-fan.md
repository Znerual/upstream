# 2026-12-23: Economic model in Rust: backtest, shadow run on the record, fan, flood case and saves

Branch `game/economy-2`, model of `docs/modules/economy.md`, tables of 2022. Command: `cargo run --release -p upstream-game --example economy2_check -- regions/austria regions/common data/processed/austria/economy/inputs <package>`.

**The model does not beat an autoregression.** Root mean square error of cumulated GDP growth, percentage points; coefficients estimated again at each origin, revised data, nothing tuned on these periods. In brackets the prototype (entry 2026-12-23-07).

| Origins | Quarters | Model | AR(1) | Past mean | Zero growth | Diebold-Mariano, model against AR(1) | Inside the 80 % band |
|---|---|---|---|---|---|---|---|
| 2006-2017 (48) | 1 | 0.72 (0.73) | 0.71 | 0.75 | 0.78 | 0.15 | 79 % |
| | 4 | 2.52 (2.61) | 2.18 | 2.22 | 2.38 | 0.63 | 81 % |
| | 8 | 5.47 (5.81) | 3.53 | 3.50 | 3.67 | 0.93 | 71 % |
| 2010-2017 (32) | 1 | 0.41 (0.42) | 0.43 | 0.43 | 0.59 | -0.36 | 91 % |
| | 4 | 0.91 (0.88) | 1.16 | 1.20 | 1.91 | -1.48 | 94 % |
| | 8 | 1.81 (1.74) | 2.03 | 2.03 | 3.42 | -1.03 | 88 % |
| 2022-2024 (11) | 1 | 0.84 (0.84) | 0.86 | 0.92 | 0.86 | -0.80 | 45 % |
| | 4 | 2.01 (1.96) | 2.29 | 2.34 | 1.26 | -1.55 | 64 % |
| | 8 | 3.19 (3.11) | 3.68 | 3.69 | 1.35 | -1.10 | 82 % |
| all, with the pandemic (75) | 8 | 6.84 (7.07) | 5.17 | 4.79 | 4.73 | 1.42 | 63 % |

No difference is significant. The model is worse through 2008-09 and after 2022 the assumption of no growth is best. The band is too narrow after 2022. Small differences from the prototype come from the sample of each equation (every
equation now uses all quarters it has) and from the euro-area confidence of 2026, which continues with the series of the EU.

**Shadow on the record**, 1996Q1 to 2026Q3 without 2020 and 2021, euro-area growth and confidence given, no shocks: quarterly growth correlates 0.58 with the accounts (standard deviation 0.55 against 0.66), sums of four quarters
0.83 (1.66 against 1.71). This tests the domestic equations in the sample; it is not a forecast.

**Fan, 200 seeds, 80 years**, trend growth of the Ageing Report, median (5 to 95 %):

| Measure | Rust | Prototype | Record 1996-2019 |
|---|---|---|---|
| Mean growth, % | 0.92 (0.81 to 1.04) | 0.94 (0.80 to 1.05) | 1.82 |
| Standard deviation | 1.55 (1.30 to 1.75) | 1.71 (1.44 to 2.03) | 1.50 |
| Autocorrelation | 0.32 (0.17 to 0.44) | 0.33 | 0.27 |
| Worst year, % | -3.2 (-4.5 to -2.2) | -3.6 (-5.8 to -2.4) | -3.7 |
| Falling years | 0.25 (0.19 to 0.30) | 0.28 | 0.08 |
| Level over the trend at the end | 1.00 (0.92 to 1.09) | 0.91 to 1.11 | |

**Flood: 20 % of the manufacturing of a state closed for 13 weeks**, loss over four seasons over the direct loss:

| State | Direct, million EUR | Rules of the game | Prototype settings (electricity and water storable) | Same without spare capacity |
|---|---|---|---|---|
| Upper Austria | 852 | 0.93 | 0.96 (prototype 0.96) | 1.33 (1.33) |
| Burgenland | 48 | 0.81 | 0.84 (0.86) | 1.70 (1.69) |
| Vienna | 307 | 0.89 | 0.92 (0.92) | 1.43 (1.43) |

An error found on the way: inputs that cannot be stored had no margin at first, so the rounding of the tables grew through the electricity that power stations use themselves and the factors rose to 1.3 to 1.8.
Users now save as much as a producer can do more (5 %).

**Without a cap on losses** (the first version limited the total to three times the direct loss): with 50 % of the manufacturing of a state closed for 13 weeks the factor is 0.85 to 0.95, with 100 % it is 0.89 (Burgenland) to 1.64 (Vorarlberg).

**Trend of the Ageing Report against 1.24 % a year.** 20 seeds, calm seasons, no measures of the player, population of the Ageing Report in all rows; median (5 to 95 %):

| Run | GDP 2050, million EUR | GDP 2099 | Water fund 2050, million EUR a year | Water fund 2099 |
|---|---|---|---|---|
| Model off | 508,517 | 705,184 | 535 | 613 |
| Model on, 1.24 % | 509,296 (484,257 to 540,310) | 695,983 (649,183 to 747,423) | 535 (525 to 547) | 610 (591 to 630) |
| Model on, Ageing Report (default) | 507,056 (482,127 to 537,934) | 706,405 (658,904 to 758,615) | 534 (524 to 546) | 614 (595 to 635) |

The change of the trend moves the medians by less than 2 %, less than the spread between seeds. The reason: the population link of the GDP
(`economy.rs`) already lowers growth when the population falls, and with the trend of the report this fall is not counted twice. The population model of the game was not part of this run.

**Firms.** Simulated insolvency rates in calm times against the normal ones: C 0.84 (0.8), F 1.79 (2.1), G 0.95 (0.9), H 1.74 (2.1), I 1.79 (1.8), J 0.70 (0.7), L 0.32 (0.3), M 0.47 (0.5), N 1.42 (1.6) % a year. Demand 3 % lower for two years raises them
by 3 to 29 % (prototype +30 % on average; here measured over five years, so the effect is diluted), one point of interest by 2 to 17 % (real estate +61 %), electricity twice as dear by 1 to 27 %.

**Projection to 2100, 20 seeds:** the cycle moves GDP by -6.7 to +9.1 % (5 to 95 %) against the trend, failures and entry by -0.3 to +0.3 %. Industrial water in 2099 is 1.17 (0.99 to 1.35) times that of 2028. 55 (36 to 83) places of the 378 named firms
change hands per campaign; this number rests on the design value `named_sound_start` (about 260 without it).

**Off means unchanged.** `save_check compare` with three threads on the CPU, development lever that keeps the office: Ybbs at Greimpersdorf 590 seasons from 1950 to 2097 and Austria 16 seasons. The saved states (MessagePack) before and after the change are identical byte for byte, and so are
outflow, score, state and facts. The printed hash of the country state differs because it covers the debug text of the structure, which has a new empty field.

Repeated after the merge with main (af33f77): the same two campaigns, played by the code of main and by the merged code with the switch off, give identical saved states, and loaded saves with the model on still continue byte for byte.

**Saves with the model on:** the state of the uninterrupted run and of the run loaded from the save are identical byte for byte (Ybbs, saved in 2090, 30 seasons; Austria, 4 seasons in the record). The state grows by 1.0 MB before compression.

**Cost:** 0.16 ms a season on average, 0.6 ms at most (goal: below 50 ms).

**Not tested:** trade between the states, sizes of foreign subsidiaries, behaviour of single firms; no data exist to compare with. The score of a full reference campaign of Austria with the model on was not measured.
