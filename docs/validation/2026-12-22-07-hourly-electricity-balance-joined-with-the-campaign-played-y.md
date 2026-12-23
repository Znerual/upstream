# 2026-12-22: Hourly electricity balance joined with the campaign: played years 2015 to 2023 against the record

The hourly wind and solar generation (`upstream_sim::power`), the daily hydropower of the campaign (`hydro.rs`) and the hourly balance
(`upstream_game::power_balance`) now work together in the energy step (`power_balance/season.rs`, `upstream-godot/src/power.rs`). The
balance is **off** (`enabled = false` in `regions/austria/power_balance.toml`); this entry switches it on in a copy of the regions.

Measurement: the Austria package played without decisions from 2014, seed 1 (`examples/power_seasons.rs`), TWh a year, record
(Statistik Austria energy balances) in brackets, r over the years.

| Run | Years | Hydropower | Wind and solar | Thermal | Net imports |
|---|---|---:|---:|---:|---:|
| hourly, package as it is | 2015-2019 | 45.6 (38.8) r 0.90 | 7.3 (7.3) r 0.99 | 11.4 (12.5) r -0.44 | 1.3 (7.2) r 0.77 |
| hourly, storage inflow corrected | 2015-2019 | 38.7 (38.8) r 0.93 | 7.3 (7.3) r 0.99 | 13.0 (12.5) r -0.30 | 6.5 (7.2) r 0.82 |
| hourly, storage inflow corrected | 2015-2023 | 38.7 (38.9) r 0.96 | 8.7 (8.9) r 0.99 | 11.3 (11.7) r 0.76 | 6.6 (6.0) r 0.84 |
| seasonal, storage inflow corrected | 2015-2019 | 38.7 (38.8) r 0.93 | 7.3 (7.3) | 12.5 (12.5) | 9.1 (7.2) |

The seasonal balance takes consumption, wind, solar and the thermal share from the record, so its agreement there is by construction. The
hourly balance takes only consumption, biomass, the unnamed generation and the capacities from tables. No hour is without supply and
nothing is curtailed. The hourly balance misses the changes of the thermal generation between 2015 and 2019 (r -0.30): fuel
and carbon prices are constant in it. A season takes 1.00 s instead of 0.93 s.

**Finding: the campaign generates 17 % too much hydropower, with either balance.** Storage plants without a published catchment take
the share `q_mean / unit_mean` of the outflow of their unit (`Plant::resolve`). The campaign gives the mean outflow that is area-scaled
from the outlet record (`climatological_outflow`), which is far too low in the wet Alpine units: Malta 1.29 against 5.71 m3/s
simulated (2010-2019), Mayrhofen 13.97 against 33.77, Kaprun 31.20 against 68.64. The storage plants therefore generate 14.4 instead of
7.3 TWh a year. With the simulated means every plant driven by published hours returns to them (Malta 629 of 637 GWh,
Mayrhofen 702 of 700, Kaprun 558 of 552). The offline validation of the hydropower used simulated means and is not affected. "Corrected"
above scales the full-load hours of 58 plants in a copy of the package; the code is unchanged, because a fix moves the results of the
Austrian campaigns.

Since 2026-12-23 the fix lives in the sizing of the plants (entry 2026-12-23-01), so the copy of the package is no longer needed; the
runs above were not repeated with it.

With the balance off, the scenario drought-2003 (scripted, seed 1) gives the same summary and objective values as the binary before the join.
Not tested: saving and loading with the balance on, years after the record, and the player's levers in a played campaign (unit
tests only).

Logs: `data/logs/energy/join/`.
