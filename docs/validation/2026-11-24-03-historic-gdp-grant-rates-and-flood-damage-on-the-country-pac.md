# 2026-11-24: historic GDP, grant rates and flood damage on the country package

Task: GDP follows a real Austrian series instead of 2 % a year; the grant rate is set to what the fund can
pay; the flood costs are checked on the whole-country package. Series and double-counting rule:
`docs/modules/society.md`, Historic GDP series (`regions/austria/gdp.csv`, `pipeline/gdp_series.py`).

### GDP series

| Year | Real GDP, million EUR at 2020 prices | Before (flat 2 % trend from 45,000) |
|---|---|---|
| 1950 | 46,613 (Maddison growth chained to AMECO) | 45,000 |
| 1960 | 83,326 (AMECO) | 54,855 |
| 1973 | 154,588 | 70,960 |
| 2000 | 303,485 | 121,121 |
| 2009 | 347,201 (-3.8 %) | 144,751 |
| 2020 | 380,318 (-6.3 %) | 174,000 |
| 2024 | 414,261 | 194,816 |
| 2100 | 1,040,359 (trend projection 1.24 % a year) | 877,482 |

Events: the output and potential effects of world events are off while the series observes the year (test
`events_do_not_cut_output_again_where_the_series_observes_it`); research, cost, approval and law effects stay.

### Passive player, Ybbs at Opponitz (seed 1, no decisions, grants 5 % from 1950, 11 % from 1959)

`UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_BUDGET_YEARS=74 cargo test --release -p upstream-godot real_campaign_budget
-- --include-ignored --nocapture`. Million EUR a year at 2020 prices; levy = 0.04 % of GDP, tariffs at the 1950 price.

| Year | Revenue (levy + tariffs) | Network | Grants | Administration | Flood repair | Interest | Balance | Debt at year end (negative: reserve) |
|---|---|---|---|---|---|---|---|---|
| 1951 | 78.9 (19.5 + 59.4) | 64.4 | 0.6 | 6.9 | 0.0 | 0.0 | +7.0 | -13.6 |
| 1957 | 107.1 (28.2 + 78.9) | 77.1 | 8.7 | 6.9 | 0.0 | 0.0 | +14.3 | -88.8 |
| 1970 | 173.1 (51.9 + 121.2) | 115.0 | 48.9 | 6.9 | 0.0 | 0.0 | +2.2 | -197.0 |
| 1980 | 218.7 (73.8 + 144.9) | 149.7 | 85.1 | 6.9 | 0.0 | 0.0 | -23.0 | -93.1 |
| 1990 | 250.2 (89.0 + 161.2) | 153.3 | 106.2 | 6.9 | 0.0 | 2.2 | -18.4 | +84.1 |
| 2000 | 279.9 (116.2 + 163.7) | 156.6 | 100.3 | 6.9 | 0.0 | 4.5 | +11.6 | +141.7 |
| 2007 | 299.4 (135.7 + 163.7) | 157.5 | 91.8 | 6.9 | 282.4 | 0.0 | -239.3 | +243.8 |
| 2010 | 300.3 (136.4 + 163.9) | 158.0 | 87.8 | 6.9 | 0.0 | 8.9 | +38.7 | +270.4 |
| 2020 | 315.6 (150.7 + 164.9) | 161.2 | 81.1 | 6.9 | 0.0 | 0.0 | +66.4 | -327.1 |

Grant rates tried (debt, negative = reserve, in MEUR, end of 1957 / 1970 / 2000 / 2020; flood parameters of the
earlier commit of the series): 2 % and 5 % (the earlier values): reserve 425 (1970), 1,629 (2000), 2,974 (2020) with the new GDP, so
the fund swims in money (3.3 bn by 2024); 10 % and 20 % (real federal share): -57 / +175 / +4,423 /
+9,628, bankrupt by 1980; 4 % and 10 %: -95 / -253 / -222 / -913, still a growing reserve;
5 % and 12 %: -89 / -177 / +510 / +540; chosen 5 % and 11 %: -89 / -197 / +142 / -327 (1957 / 1970 / 2000 / 2020).
With the real 20 % the grants alone would reach 190 MEUR a year in 1990 against a revenue of 250.

### Floods on the country package (`data/export/austria`, 909 units, k = 1)

Passive player 1950 to 2023 with `UPSTREAM_DEV_KEEP_OFFICE=1`, simulated total damage of all payers (million
EUR at 2020 prices; the fund pays 15 %). Two defects of the single-catchment tuning showed up: dry valleys with
annual maxima near 1e-3 m3/s made every rain event a flood of record (two units charged 70 MEUR in every season,
250 to 280 MEUR a year in years without a flood), and the damage per person was too high for a country with
unprotected 1950 conditions. Fixes: `[flood] min_flood_m3s = 1.0` in `regions/common/actions.toml` (units whose mean
annual maximum is below 1 m3/s have no flood statistics) and `value_eur_per_person` 80,000 to 60,000. Protection
HQ30, exposure table, fund share (15 %) and `record_years` (80, the whole record; the Gumbel fit does not need
more) stay.

| Event | Simulated (before the fixes) | Simulated (now) | Record |
|---|---|---|---|
| Mean annual damage 1950 to 2023 | 618 | 248 | 240 to 285 expected (Prettenthaler, in the Rechnungshof 2025/35 coverage, [orf.at](https://orf.at/stories/3407966/)) |
| August 2002 | 5,003 | 3,564 | about 3.0 to 3.2 bn (FloodRisk project, BMLFUW; BMLUK flood chronicle) |
| August 2005 | 608 | 267 | "several hundred million" (government bill, parlament.gv.at XXII/I/1065); no total found |
| June 2013 | 2,655 | 1,798 | 866 (Austrian EU Solidarity Fund application; Land Oberoesterreich) |
| 1965, 1966, 1975, 1997, 1999, 1981 | 5,560, 1,609, 3,136, 3,017, 1,110, 1,319 | 3,311, 945, 2,162, 2,078, 633, 800 | not compared (the weather of the record is the model's own, with its own peaks) |

Reading: the mean and the 2002 flood agree with the records within about 15 %. 2013 is 2 times too high because the
passive player has only HQ30 protection (about 2.2 bn EUR of protection works were built after 2002; the 2013
flood stayed below HQ100 at many places), and the older floods have no comparable figure in the record. Fund
repair in the country package: 37 MEUR a year on average. The single-catchment package: 2007 flood 1.9 bn EUR
region damage (282 MEUR for the fund, a 282-year peak), 2009 1.0 bn (145 MEUR), 2002 52 MEUR.

### Open: the country package passive budget is not balanced

Revenue 180 MEUR (2020) against network 107, grants 15, drought emergency supply 126 and interest 433: debt
14.7 bn EUR by 2020. Two causes outside this task: the billed volume is about a third of the Ybbs package scaled
to the country (tariff revenue 57 MEUR against 165), and the drought line charges 15 to 37 MEUR a year in the
1990s and up to 126 in 2020 for shortages ("intake capacity of the river used up" in unit 0, Vienna, and others,
reliability 0.4 to 0.6) of a passive player whose capacities do not grow with demand. Grant rates cannot fix it
(at 0 % the balance would still be -60 MEUR a year). The country demand and capacities belong to the country-domain work.
