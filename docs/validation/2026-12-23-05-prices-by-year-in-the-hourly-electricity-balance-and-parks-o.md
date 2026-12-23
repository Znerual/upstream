# 2026-12-23: Prices by year in the hourly electricity balance, and parks of the player

Follows entry 2026-12-22-07. The balance stays **off** (`enabled = false`); all runs use a copy of the regions with it on and a copy of the Austria
package with `energy/` and the storage inflow corrected as in that entry (the code of the hydropower is unchanged).
The correction now lives in the sizing of the plants (entry 2026-12-23-01); these runs were made before that and with the copy only.

## Prices of each year: no gain, off by default

Entry 07 named constant fuel and carbon prices as the cause of the missed year-to-year changes of the thermal generation. Test: gas, coal, oil and the
German day-ahead price of each year (`regions/austria/energy_prices.csv`: World Bank, Eurostat, Ember) and the carbon price of the German
auctions (DEHSt annual reports). The efficiencies come from the constants already in `power_balance.toml`; nothing was fitted. Passive campaign from
2014, seed 1, TWh a year, record in brackets, r over the years:

| Run | Years | Thermal | Net imports | Mt CO2 |
|---|---|---:|---:|---:|
| constant prices | 2015-2019 | 13.0 (12.5) r -0.30 | 6.5 (7.2) r 0.82 | 6.70 |
| prices of the year | 2015-2019 | 10.5 (12.5) r -0.64 | 9.1 (7.2) r 0.74 | 5.32 |
| constant prices | 2015-2023 | 11.3 (11.7) r 0.76 | 6.6 (6.0) r 0.84 | 5.43 |
| prices of the year | 2015-2023 | 9.3 (11.7) r 0.63 | 8.7 (6.0) r 0.83 | 4.43 |

**The explanation of entry 07 is refuted.** With the prices of the year the mean price follows the market (259 EUR/MWh in 2022, 31 in 2020; Germany
234 and 30), but the thermal generation is lower and follows the record less well. In 2022 the model gives 7.1 TWh, the record 11.6: plants
ran although imports were cheaper in the model. Possible causes, not tested: heat and industrial plants that do not follow the price, and
plants that run to relieve the grid. The switch `prices_by_year` therefore stays `false`; it is a choice of the default on the years it was
measured on, so the numbers of the constant prices are not an independent validation either.

## After the record

The capacity now stays at that of 2024 (before: it grew with the projection of the seasonal balance). A passive campaign from 2015 to 2060
runs through. After 2023: consumption 71 to 108 TWh a year, wind and solar 15 to 19 TWh by the weather, net imports from -1 to 32 TWh (2058), no
hour without supply. From 2049 on every year has hours that use the import capacity in full.

## Parks of the player

`actions/parks.rs`, test `real_parks_generate_what_the_quote_promises` (ignored, needs the package). Expected full-load hours by unit (5, 50 and
95 % of the units): wind 43, 260 and 2,345 h, solar 1,031, 1,064 and 1,194 h. A wind and a solar park of 100 MW at the best sites
(2,594 and 1,234 h):

| | Quote, GWh a year | First four seasons, GWh |
|---|---:|---:|
| Wind park, 133 MEUR | 259 | 264 |
| Solar park, 67 MEUR | 123 | 117 |

They lower the emissions of the power plants by 0.005 to 0.011 Mt a season and bring the fund 9.1 MEUR of sales in four seasons.
The wind is that of the 0.1 degree reanalysis, whose Alpine valleys are far too calm: the hours of mountain units say that no
typical site there is good, not that a pass or a ridge is bad. The full-load hours of single sites were not checked against real parks.

## Saving

`save_check compare` with the balance on: a campaign from 2015 with orders, laws and research, saved in autumn 2020 and played to winter
2025 by the running and by a new process, across the end of the record and with 158 MW of parks at the end: all 18 seasons and
the static data identical. With the balance off (2021 to 2024) identical as well. The first runs reported `DIFFERENT` although every season
agreed: the cached coefficient `upper_k` of the hourly quick flow counted as static data; it is now listed as a cache
(`quickflow.rs`), which changes no result.

With the balance off the game is unchanged: 16 seasons with orders from 1951 give the same outflow, country state, score and saved
state as commit f67907d, and a passive campaign 2014 to 2026 the same energy mix, both on a package that has `energy/`.

Logs: `data/logs/energy/join/` (`p-*.csv`, `later.csv`, `parks.log`, `save-*.log`, `off-*`).
