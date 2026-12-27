# 2026-12-27: Economic model: water works act through avoided damage, irrigation loss of irrigated fields, minimum flow repaired

Evidence, sources, rules and pass criteria, written before the change: `docs/research/work-economy.md`, section 8 (commit 5df6cda6). Fresh copy of main's `data/export/austria` of 27 December (refitted glaciers), economic model and firm network on.

**Rules changed.**

| Rule | Before | After |
|---|---|---|
| Return of public water capital (`[water_capital] elasticity`) | 0.10: 2.4 EUR of output a year for one EUR built | 0: works act through the floods and shortages they avoid |
| Farming in the output gap of a shortage (`society.toml`) | 10 % of GDP, all of it | 0.9 % of GDP, of it the irrigated 2.3 % (`water_share`) |
| Mean flow of the river sources, of which the minimum-flow law keeps a share | 0, never set | mean outflow of the unit |

**Record check, run once** (`START=2002 AFTER=88 work_economy <package> 0`, passive). Loss of output by missing irrigation, % of GDP, against the loss of all crops in the agricultural accounts:

| Year | Accounts, all crops | Bound (with one scatter of 0.058) | Old rule | New rule |
|---|---:|---:|---:|---:|
| 2003 | 0.119 | 0.177 | 1.76 | 0.0036 |
| 2015 | 0.048 | 0.106 | 1.60 | 0.0033 |
| 2018 | none | 0.058 | 1.75 | 0.0036 |
| 2022 | none | 0.058 | 1.82 | 0.0038 |
| Mean (second criterion) | 0.042 | 0.042 | 1.73, fails | 0.0036, passes |

The check rejects the old rule. It cannot show that the new one is too small, because the irrigated part is below the scatter of the accounts. For the capital, the bound from the floods of 2002 and 2013 is 0.3 EUR a year for one EUR: 2.4 fails, 0 passes; that check does not separate 0 from small positive values.

**Examples** (preview, mean of four seasons, three courses, million EUR a year; one program with the tables before and after, minimum flow before from entry 2026-12-27-12):

| Work or law | Before | After |
|---|---|---|
| Levees, 27.5 million EUR, no flood | 65.1, 65.2, 66.7 | 0, 0, 0 |
| Wells of 20,000 m3 a day | 5.8, 8.2, 7.1 | 0.02, 0.07, 0.04 |
| Reservoir, 60.3 million EUR | 147, 148, 153 | 0.09, 0.12, 0.11 |
| Pumping quota 0.5 | -2,591, -4,769, -5,440 | -1,095, -1,515, -2,072 |
| Minimum flow 0.4 | 0, 0, 0 | -30, -20, -34 |

In the campaign the minimum flow acts from winter 2031, when it comes into force; every figure before is equal to the campaign without it.

**Six campaigns to 2100** (`modes_run <package> campaign:2100 passive|steady <seed>`, 603 seasons each):

| | passive 1 | passive 2 | passive 3 | steady 1 | steady 2 | steady 3 |
|---|---|---|---|---|---|---|
| Score to 2050 | 48.7, 50.2 | 50.7, 50.7 | 49.5, 50.2 | 58.2, 57.6 | 57.8, 57.7 | 58.3, 57.9 |
| Score to 2100 | 48.5, 49.6 | 49.9, 49.9 | 49.1, 49.5 | 59.9, 58.3 | 59.5, 58.5 | 59.3, 59.3 |
| GDP 2030, bn EUR | 414.4, 416.4 | 405.8, 408.4 | 411.2, 413.9 | 416.8, 416.9 | 408.4, 408.5 | 413.4, 413.9 |
| GDP 2050 | 557.4, 562.8 | 573.9, 580.5 | 509.4, 514.8 | 560.7, 563.4 | 580.2, 580.5 | 513.3, 514.8 |
| GDP 2100 | 802.1, 814.1 | 767.7, 780.5 | 795.1, 808.2 | 804.4, 815.2 | 771.6, 780.7 | 799.1, 808.3 |
| Lasting loss of shortages, mean from 2028, % | 0.62, 0.03 | 0.66, 0.00 | 0.62, 0.00 | 0.10, 0.00 | 0.09, 0.00 | 0.09, 0.00 |
| Losses of the solver, mean from 2028, million EUR a year | 76, 708 | 8, 8 | 39, 41 | 55, 80 | -18, -18 | 17, 18 |
| Replay against the observed GDP 1950 to 2024, mean, % | -2.7, -0.9 | -2.8, -0.8 | -2.7, -0.8 | -1.7, -0.8 | -1.7, -0.8 | -1.6, -0.8 |

- **The record is replayed better.** The false gap of missing irrigation also lowered the output of the record years, by up to 4.6 %. The mean absolute deviation from the observed series falls from 2.7 to 0.9 % (passive) and from 1.7 to 0.9 % (steady). This comparison was not named in advance.
- **Why GDP is higher.** Two parts: no lasting loss of irrigation, and no water capital that wears faster than it is renewed. Without the lasting losses, potential output of 2100 is 1.0 to 1.2 % higher than before, in passive and in steady campaigns. With an exponent of 0.10 this corresponds to a stock about a tenth below that of 2028. The stock itself was not written out.
- **Passive 1 loses 708 million a year in the solver.** The output of the record years moves approval, elections and with them the laws of other governments. In the new course a government passed "Agriculture first" in 1975 and it stays; in the old one the rule in force from 1983 is "Drinking water first". A preview of 2030 with the new rules gives the direction: "Agriculture first" raises the solver's losses by 161 to 259 million EUR a year, "Drinking water first" lowers them by 2 to 4. The law is therefore the likely cause; whether it explains the whole difference up to 2100 was not tested.
- **Scores** move by -1.6 to +1.1 points to 2100, mostly through approval and the debt; the services and the ecology stay within 0.01. Steady 1 falls from the grade excellent to good. Three seeds do not separate this from the chance of the elections. No target, grade or reference was changed; the references have to be measured again.

**Open.** The game leaves 49 to 70 % of the irrigation demand of every summer from 2002 to 2023 unserved. That is a question for the water side.

**Tests**: `missing_irrigation_is_no_loss_of_all_farming`, `the_minimum_flow_keeps_a_share_of_the_mean_flow_in_the_river`, and the tests of the capital, which give the rule an elasticity of 0.1 and check that the tables give none.

**Merge gate** (`scripts/gate.sh merge --changed-results`, commit 256fee5b on main b750207e): exit 0. All three campaigns differ from main, as intended, because the elasticity is a common rule: ybbs, austria and austria-2023. Resumed and uninterrupted runs are equal in each. A first run failed: the mean flow was set in `water.rs`, which the packages stamp as exporter code, so they counted as outdated. It is now set in `actions.rs`, with equal results for the law.
