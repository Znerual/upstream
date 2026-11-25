# 2026-11-25: Tap-water nitrate, peat emissions in the climate and managed aquifer recharge

Branch `sim/aquifer-recharge`. Three parts: the bug of the tap-water nitrate of the lowland units of the Ybbs at
Greimpersdorf, the player's peat emissions in the climate layer, and roadmap item 20 (managed aquifer recharge,
`docs/modules/managed-recharge.md`). Both Ybbs packages were re-exported in this branch.

### 1. Tap-water nitrate (bug)

**Symptom.** Greimpersdorf, autumn 1951: tap water at Haag (unit 3) 157.9 mg NO3/L beside a river of 19.8 mg NO3/L; the
nitrate legend stopped at 12 mg/L.

**Cause.** Not a unit mix-up (the supply chain converts mg N/L to mg NO3/L once, `aquifer::nitrate_n_to_no3`) and not a
display conversion: the aquifer quality boxes lost mass only through the drain and the wells, while the aquifer model
moves much of the recharge laterally between cells. Upland cells without a drain (heads 9 to 110 m below their drain level)
kept all their leaching and concentrated it in the small well outflow: before the fix, after 8 seasons, tap water of units
0, 3, 5, 6 was 126, 145, 244, 221 mg NO3/L, and dry cells held up to 1.6e9 mg/L; the valley cells that received the
water got it clean (unit 2: 3.5 mg/L).

**Fix.** The aquifer step reports the flow of every link (`StepBalance::link_flow`); the cell outflow includes the
lateral outflow, which hands its mass to the receiving cells (`GroundwaterQuality::receive_lateral`, mass conserved), and
the spin-up includes the lateral flows (cells by falling head). Test `coupling::lateral_aquifer_flow_carries_nitrate_
downhill` (steady state, mass budget, the well no longer at leaching / pumping, which fails without the fix).

**Check against the groundwater monitoring** (GZUEV means 2015-2019 of the groundwater bodies, BML Nitratbericht 2024,
Zusatzband Auswertungen, groundwater body table; mean and highest annual mean, mg NO3/L), `actions::tap_water_tests::
measure_tap_water_nitrate_on_the_packages` (both packages played to 2019, tap water of 2015-2019):

| Units | Simulated tap water | Groundwater body | GZUEV 2015-2019 |
|---|---|---|---|
| Greimpersdorf 0 to 7 (Molasse foreland, Haag, Seitenstetten, Amstetten) | 26.5 to 54.7 (unit 3, Haag, 53.3) | NOe Alpenvorland [DUJ]; Ybbstal / Ybbser Scheibe [DUJ] | 27.0 (31.1); 26.9 (35.5) |
| Greimpersdorf 8 to 11 (Flysch, karst share below 0.4) | 6.2 to 9.6 | Flyschzone [DUJ] | 8.1 (9.9) |
| Greimpersdorf 12 to 37 (limestone, karst share 0.7 to 1) | 1.6 to 5.1 | Noerdliche Kalkalpen [DUJ] | 4.5 (5.9) |
| Opponitz, all 23 units | 1.2 to 2.9 | Noerdliche Kalkalpen [DUJ] | 4.5 (5.9) |
| Greimpersdorf aquifer cells outside karst, area mean | 41.0 | | |
| Greimpersdorf outlet river | 6.2 | Ybbs at Amstetten, 20 km below | 8.28 |

The Flysch units fit, most limestone units are low by a factor of about 2, the foreland units high by about 1.5 (two of
eight above 50 mg/L). The foreland excess comes from conservative nitrate in the saturated zone, the estimated leaching
share 0.30 and about 100 mm a year of simulated recharge in the lowland cells; it is recorded in `docs/modules/
quality.md` (Known limits) and not tuned. Opponitz before and after the fix: below 3 mg/L.

**Legend.** Views with `range_follows_data` (nitrate, water quality, river temperature) raise the top of their colour range
to the next round value above the highest unit value shown (1951: 0 to 20 mg/L); test
`legend_range_follows_data_above_the_table_range`. Screenshot `screenshots/recharge/greimpersdorf-nitrate-haag.png` (Haag
1951: tap water 62.6 mg/L measured, river 19.8 mg/L, legend 0 to 20).

**Effect on the land-lever measurement** (entry of the same day, rerun): the outlet nitrate-N of Greimpersdorf (1950s) rises
from 1.263 to 2.051 mg/L, as the groundwater nitrate now reaches the valley drains; buffer strips lower it by 3.0 % (was
4.8 %), no field drains by 0.3 %, rewetted peat by 0.3 %. Opponitz is unchanged.

### 2. Peat emissions in the climate layer

`ClimateGame::set_land_change_mt` adds the change of the peat emissions by the player's wetland orders (against the land of
the start; `Campaign::peat_change_t`) to the country's ledger index (`(m bau + L) / bau`). Test
`land_change_of_peat_soils_enters_the_country_emissions`: rewetting 1,000 ha of drained grassland peat (-18,700 t CO2e a
year) lowers the country's emissions by exactly that, world CO2 below the baseline and a non-positive temperature effect;
draining raises them. On the packages all drained peat rewetted lowers the emissions by 1,841 t CO2e a year (Greimpersdorf)
and 1,346 (Opponitz), about 0.002 % of Austria's 79 Mt; at the game weight of 25 its temperature effect is not visible.

### 3. Managed aquifer recharge

Unit tests: Bouwer's cycle (14 days of flooding at the reference sediment halve the infiltration, 14 days of drying, 0.356
of the clean capacity over the cycle against Bouwer's 0.37), muddier water clogs faster, a settling pond restores the
cycle; injection wells at 0.5 after 180 days and full after redevelopment; bank filtrate share 0.6, 0.3 after a year of
colmation, scoured by a flood; basin water balance closed to 1e-6 mm with the take in transit, head and cell nitrate rise.
Game tests: prices (basins 0.1 MEUR per 1,000 m3/day, bank wells 0.28 MEUR), refusals, balance error below 1e-3 mm a
season with works, rows and history.

Package measurement (`actions::recharge_tests::measure_managed_recharge_on_the_packages`, works ordered at the start of
1990, measured 1991-2019, Ybbs at Greimpersdorf, units 2, 10, 0, 7, 4, 1):

| Scenario | Recharged Mm3/yr | Head of the cells m | Outlet low flow m3/s | Shortage thousand m3/yr | Drought summers and autumns 2003, 2015, 2018 |
|---|---:|---:|---:|---:|---:|
| baseline | 0 | 271.92 | 8.167 | 444.6 | 2,244 |
| basins, 5 % of the mean flow (6.8 m3/s) | 25.73 | 274.64 | 8.774 | 444.6 | 2,244 |
| bank wells, half the baseline wells | 0.49 | 271.95 | 8.164 | 362.7 | 1,859 |
| both | 26.21 | 274.67 | 8.770 | 362.7 | 1,859 |

Karst spring discharge 26.46 m3/s in all four (the works fill the porous cells). The basins take 12 % of their clean
capacity over the years (surplus on part of the days, clogging by flood sediment); levelised cost about 0.56 EUR/m3 against
0.19 USD/m3 of the schemes of Ross and Hasnain 2018. The Ybbs above Opponitz has no unit outside the karst: the tools refuse.

Screenshots: `screenshots/recharge/greimpersdorf-groundwater-recharge.png` (Amstetten after 14 seasons with basins of
100,000 m3/day and bank wells of 1,000 m3/day: rows and the chart "Managed recharge"),
`screenshots/recharge/greimpersdorf-basin-tool.png` (the quote of the Recharge basin tool).
