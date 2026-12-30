# Water of industry and power stations in Austria: the record, and the test of a link to output (2026-12-28)

The second round, with other data, is in `water-demand-round-2.md`: the cooling water of power stations and the response of the electricity demand to heat passed, the water of industry failed again.

Written before any change of code or tables and before any prediction of the model below was computed. Section 5 names what had been seen when the limits were set.
Sources marked *read* were read in the text itself. Figures are cited; no text of these sources goes into the game.

## 1. What the game has today

`regions/austria/water_use.toml` gives industry only as a ratio to the household water of the public supply (`commercial.industry_ratio` 0.159). The column
`industry_self_supplied_m3d` of the demand tables is **zero in every unit and year** ("no facility list has been compiled"), and nothing in the game asks for cooling water (`[cooling] plants = 0`; the sector energy has no claim).
The statement of entry 2026-12-23-14 that the tables hold the self-supplied industry of 2023 is wrong. The "table" that the link is to replace is therefore empty for about 70 % of the water withdrawn in Austria.
From 2028 the economic model multiplies the sector industry (services and small industry on the public network) by one national factor (`couplings.industrial_water`).

## 2. The record

### 2.1 National withdrawal, million m3 a year

| Year | Manufacturing, own supply | of it groundwater | Cooling of power stations, surface | Source |
|---|---:|---:|---:|---|
| 1980 | 1,560 | 491 | 1,134 | Eurostat `env_wat_abs` (update of 16 September 2026) |
| 1985 | 1,537 | 479 | 1,134 | the same |
| 1990 | 1,456 | 465 | 1,566 | the same |
| 1995 | 1,285 | 376 | 1,373 | the same |
| 2000 | 1,259 | 338 | 1,625 | the same |
| 2002 | 1,220 | 316 | 1,826 | the same; the yearly series ends here |
| 2008 | 1,657 (1,488 cooling) | 397 | | the same; one year from another survey |

Statistik Austria asks about 2,700 large plants every year (Gütereinsatzstatistik). STATjournal 2-2026, "Wasserverbrauch in der Industrie", *read*; totals of 2018 to 2022 and 2024 measured in the vector drawing of its chart 1 (check: 2023 gives 1,743 for the printed 1,741):

| | 2018 | 2019 | 2020 | 2021 | 2022 | 2023 | 2024 (prov.) |
|---|---:|---:|---:|---:|---:|---:|---:|
| All water | 2,243 | 2,195 | 1,901 | 1,827 | 1,800 | 1,741 | 1,802 |
| Own supply | 2,011 | 1,997 | 1,712 | 1,629 | 1,627 | 1,556 | 1,569 |
| Share of manufacturing, % | 67.6 | 67.1 | 80.3 | 82.2 | 83.6 | 84.4 | 84.1 |
| Share of energy supply, % | 31.8 | 32.3 | 19.0 | 17.0 | 15.6 | 14.9 | 15.0 |
| Manufacturing, own supply (own supply less the share of the other sections) | 1,284 | 1,275 | 1,337 | 1,304 | 1,332 | 1,284 | 1,282 |
| Energy supply | 713 | 709 | 361 | 311 | 281 | 259 | 270 |

The fall of the energy supply from 2019 to 2020 is no real one: one plant with very much water was classified into another branch and no longer reports its water (*read*, p. 55).
"Wasserschatz Österreichs" (BMLRT 2021, background document, *read*, pp. 131 to 214): 2,210 million m3 a year for industry with energy, 1,857 of it surface water, 330 wells (at least 58 of them bank filtrate), 23 springs; a further 40 million m3 are pumped and
returned on the spot; "in the years of the crisis from 2008 production fell, but the water did not fall in the same measure" (p. 309); the authors expect 2,237 in 2050 by judgement. The plants that take surface water are few (13 in 2019; 61 in 2023).

### 2.2 By branch and state, 2023 (STATjournal, *read*)

Metals 822 (Upper Austria 645, Styria 163), chemicals 347 (Upper Austria 302, Lower Austria 6.0 %, Carinthia 4.6 %), energy supply 259 (Vienna 188, Upper Austria 16.5 %, Styria 9.9 %), paper 157 (Upper Austria 34.2 %, Styria 27.3 %, Carinthia 19.5 %,
Salzburg 11.0 %), food 31, the rest about 125. All branches by state, %: Upper Austria 61.7, Styria 14.6, Vienna 11.3, Carinthia 3.9, Lower Austria 3.0, Tyrol 3.0, Salzburg 1.5, Vorarlberg 0.6, Burgenland 0.4.
Source of the own supply: surface 82.3 %, wells 15.1 %, springs 2.6 %; metals 93.1 % surface, chemicals of Upper Austria nearly 98 %, energy 96.8 %, paper 56.8 %. Use: once-through cooling 81.9 % (metals and energy above 95 %, chemicals 72, paper 42.4, food 25.2 %).
From 1980 to 2024 the yearly record gives no split by state other than 2023, and none by river basin for surface water.

**Wells by groundwater body**: result table of the Wasserschatz, sheet 5, 271 million m3 of industry over 128 bodies (data of 2012 to 2018, partly permits). It is used for a check only: the terms allow excerpts with the source, so the table is not in the repository.

### 2.3 Large plants

| Plant | Water | Source, *read* |
|---|---|---|
| voestalpine Linz, steel | 597 million m3 in 2023, 536 of them once-through cooling from the Danube; 570 in 2021; 585 from the Danube in 2017; 545 in 2003; 474 in 1999; 115 to 131 m3 per tonne of crude steel. Charts of the yearly discharge 1999 to 2023 | environmental statements 2018, 2022, 2024 (EMAS) |
| Pulp and paper, 23 mills | cooling 69, 83, 72, 81, 75; process 113, 108, 95, 102, 101 (2010, 2020, 2023, 2024, 2025) | Austropapier, Branchenbericht 2025 |
| Mellach, combined cycle, one line on the Mur | 24,480 t/h (6.8 m3/s); the older blocks of the site at most 9 m3/s | project description, state of Styria |
| EVN group | 105 million m3 in 2024/25, 63 surface water | company page |

### 2.4 Power stations

Fuels and generation by main activity producers and autoproducers from 1970 on are in the energy balances of Statistik Austria. The cooling of autoproducers (steel works, refinery, paper mills) is water of manufacturing. The works and their years are in
`regions/austria/industry_history.csv` (13 stations), the units of today in the OPSD list (CC BY 4.0). Heat to be removed: a steam unit of 40 % efficiency gives about 1.25 MWh to the condenser for every MWh of electricity,
a combined cycle of 58 % about 0.55; at a rise of 10 K one MWh of heat takes 86 m3. The physical expectation is thus about 107 and 47 m3 per MWh; the Bavarian environment agency gives 3.5 m3/s per 100 MW (126 m3 per MWh) for steam units, *read*.
The water returns at the same place, about 10 K warmer (permits limit the rise and the temperature); evaporation is 1 to 2 %.

### 2.5 Gaps

No yearly national figure from 2003 to 2017 except 2008; the reports to the PRTR give loads and no volumes; no survey splits the surface water by river; withdrawals of single plants other than those above were not found. The NGP 2021 names pressures by water body, not volumes.

## 3. The model under test

**Manufacturing.** `Q(y) = sum_b w_b (X_b(y) / X_b(2023))^e exp(t (y - 2023))` over the branches metals, chemicals, paper, food, others; `w_b` the own supply of 2023, `X_b` the production index of the division (Eurostat `sts_inpr`, volume, 1996 on). `e` and `t` are common to all branches, because no
branch but steel has a series.
- `e` from the works in Linz: least squares of the yearly change of log water on the change of log crude steel (water over water per tonne of the same charts), 1999 to 2023 **without 2008 to 2010**.
- `t` from the national series: 1996 to 1999, 2018, 2019 and the level of 2023.

**Power stations.** `Q(y) = k (S + 0.44 C)`: `S` generation of the main activity producers from fossil fuels in steam units, `C` in combined cycles. Coal and oil burn in steam units; gas goes first to the combined cycles in service, up to 4,500 hours a year. `k` from 1980, 1985 and 1989 to 1995.

**Place.** By branch to the works of the map (`industry_history.csv` and the reported sites) by size class within the state.

## 4. Criteria, fixed here

| No. | Criterion | Held out | Limit |
|---|---|---|---|
| M1 | Manufacturing, own supply, by year | 2000, 2001, 2002, 2020, 2021, 2022, 2024 | every year within 15 %, mean error at most 10 % |
| M2 | Trend | mean of 2000 to 2002 to mean of 2020 to 2022 | within 0.5 % a year of the record |
| M3 | Recession 2009 | works in Linz, 2008 to 2009 | same sign, within 8 points |
| M4 | Recession 2020 | manufacturing, 2019 to 2020 | same sign or a change below 2 % in both, and within 8 points |
| M5 | Better than no link | years of M1 | mean error at most 2 points above that of the mean of the fit years held constant |
| M6 | Paper mills | 2010, 2020, 2024, 2025 against 2023 | each within 15 % |
| P1 | Place, states | share of the states 2023 if water follows output by product and state alone | Upper Austria within 10 points; sum of the absolute errors at most 40 points |
| P2 | Place, wells | industrial wells by groundwater body | rank correlation at least 0.5 over the bodies above 0.5 million m3; total within 25 % of 271 |
| E1 | Cooling by year | 1996 to 2002 | every year within 15 %, mean at most 10 % |
| E2 | Cooling follows generation | changes 1995-96 to 2001-02 | sign right in at least 5 of 7 |
| E3 | Cooling after the change of plants | 2018, 2019 | within 30 % |

## 5. Decisions that follow, fixed here

1. **Level and place of the record** (part A). The volume of 2023 by branch and state and the course of the national record go into the game as a table, whatever the test of the response says; today's table is zero. Where P1 fails, the shares of the states are an input from the record, not a result.
2. **Response of manufacturing to output** (part B, the link proper) goes on only if M1, M2, M3, M4 and M5 all hold. Otherwise the water of manufacturing follows the table, and the link is computed and shown as a shadow. M6 is reported.
3. **Cooling** follows the generation if E1 and E2 hold. E3 decides about the years after the change to combined cycles: if it fails, the link stays on only up to 2002 and is a shadow afterwards.
4. The test is run once. No parameter is changed after it.

**Seen before the limits were set**: all figures of section 2, so also that manufacturing was nearly constant (1,220 to 1,340 million m3 from 1995 to 2024) and rose by 5 % from 2019 to 2020 while production fell; and that the cooling water of 1980 to 2002 was 87 to 106 m3 per MWh of *all* fossil generation.
M4 will therefore be hard to meet; the task names 2020 as a criterion and it stays. Not computed before: any value of `e`, `t`, `k`, any prediction, P1, P2, and the ratio to the generation of main activity producers by year.

## 6. Licences

Statistik Austria: reproduction, editing and distribution allowed with the source named and a note that the content was edited. Eurostat: CC BY 4.0. BMLRT: excerpts with the source. EMAS statements and the Branchenbericht: single figures cited. Copies of the documents stay outside the repository.

## 7. Result of the test (run once, 2026-12-28)

Fitted: `e` = 0.454 (21 yearly changes of the works in Linz), `t` = -1.08 % a year, `k` = 128 m3 per MWh of steam generation. No value was changed after the test.

| No. | Result on the held-out years | Limit | |
|---|---|---|---|
| M1 | errors by year +5.7, +8.2, +9.4 (2000 to 2002), -4.5, +0.6, -2.8, -3.5 % (2020, 2021, 2022, 2024); mean 4.9 % | 15 % each, mean 10 % | met |
| M2 | -0.16 % a year, record +0.33: difference 0.49 | 0.5 | met, just |
| M3 | -14.4 %, record -18.2 % (steel -27 %) | same sign, 8 points | met |
| M4 | -3.7 %, record **+4.9 %** | same sign, 8 points | **missed**: wrong sign, 8.6 points |
| M5 | mean error 4.94 %, a constant has 2.86 %: 2.08 points worse | 2 points | **missed**, just |
| M6 | +4.2, -7.8, -9.5, -8.1 % | 15 % | met |
| P1 | Upper Austria 34.0 % for 61.7 %; sum of the errors 67 points | 10; 40 | **missed** |
| P2 | rank correlation 0.55 over 45 bodies; 261 for 270 million m3 | 0.5; 25 % | met |
| E1 | -6.6, -6.6, -6.0, -13.2, -21.2, -19.4, -21.2 % (1996 to 2002); mean 13.5 % | 15 % each, mean 10 % | **missed** |
| E2 | sign right in 6 of 7 years | 5 | met |
| E3 | 2018 -7 %, 2019 +1 % | 30 % | met |

P2 was run on the placement of `regions/austria/works_water.toml` (states and shares of wells from the survey), so it tests the choice of the works only, not a link.

**Reading.** One works follows its output (elasticity 0.45: half of the water runs whatever is produced). The sum of all works does not show it: it stayed within 5 % for thirty years while output rose by a half to a factor of two, and it rose in the recession of 2020.
A constant is the better forecast. Cooling follows the generation in direction, but its volume per MWh rose from 1999 to 2002, and the model has no reason for it.

**Decisions by section 5.** (1) Level and place of the record go into the game as a table, the state shares as an input. (2) The water of manufacturing does **not** follow output; the link is a shadow. (3) Cooling does **not** follow the generation; the link is a shadow.

## 8. Amendment after the test (2026-12-28)

The first game runs with the table left one place short in every season: the steel works in Ternitz got two thirds of its water, 88 % of all water missing in the country. The table gave it 70 % river water, an estimate without a source,
and the Schwarza nearly dries up there in the model at low water (7 l/s). A works that ran for more than a century did not stand still for a third of it, so the estimate was wrong. It now takes its water from wells (`river` 0.7 to 0).
The volume did not change. P2, computed again for information and not as a second test, gives a rank correlation of 0.55 and 268 million m3 (before: 0.55 and 261). No other value was changed.
