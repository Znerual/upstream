# 2026-11-25: Plausibility round on the country package: fund balance, GEV flood frequency, Vienna supply, nitrate transport

Branch `sim/country-calibration`, package `data/export/austria` (1,216 units, re-exported by the display step after
the weather refit with the tapered residual field, rank 800: fit 638 s, generator 512 s, 19 min wall clock at 6
threads, 9.3 GB peak, `generator.bin` 340 MB). Passive campaign 1950-2025 (`real_campaign_report_of_a_passive_player`,
seed 1, `UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_CAMPAIGN_YEARS=76 UPSTREAM_CAMPAIGN_DEBUG=1`), 304 seasons in 327 s.

## Decade table, before and after

Before (merged package 2cec7bc, before this round):

| Period | Revenue | Cost | Debt | Day Zero seasons | Max nitrate N mg/L (unit) | Worst flood T (years) |
|---|---:|---:|---:|---:|---|---:|
| 1950s | 99 | 109 | 105 | 0 | 81.3 (444) | 369 |
| 1960s | 152 | 214 | 731 | 0 | 49.7 (523) | 219,585 |
| 1970s | 215 | 308 | 1,661 | 0 | 50.6 (1036) | 1,329 |
| 1980s | 276 | 387 | 2,772 | 0 | 49.7 (523) | 4,206 |
| 1990s | 330 | 532 | 4,799 | 0 | 49.8 (523) | 7,756 |
| 2000s | 361 | 633 | 7,519 | 0 | 49.7 (523) | 14,748,569 |
| 2010s | 388 | 671 | 10,352 | 0 | 49.7 (523) | 2,393 |
| 2020s | 407 | 749 | 12,491 | 1 (2 days) | 49.7 (523) | 954 |

After (MEUR a year at 2020 prices; debt at the end of the decade; T as the game shows it):

| Period | Revenue | Cost | Debt | Day Zero seasons | Max nitrate N mg/L (unit) | Worst flood T | Flood damage MEUR/yr |
|---|---:|---:|---:|---:|---|---:|---:|
| 1950s | 99 | 102 | 36 | 0 | 127.9 (73) | 169 | 90 |
| 1960s | 165 | 197 | 357 | 0 | 58.2 (73) | >300 | 260 |
| 1970s | 247 | 284 | 723 | 0 | 42.6 (165) | >300 | 199 |
| 1980s | 286 | 348 | 1,336 | 0 | 37.9 (605) | >300 | 34 |
| 1990s | 400 | 467 | 2,010 | 0 | 39.4 (605) | >300 | 452 |
| 2000s | 446 | 504 | 2,583 | 0 | 36.0 (605) | >300 | 544 |
| 2010s | 420 | 474 | 3,123 | 0 | 34.8 (605) | >300 | 194 |
| 2020s | 423 | 508 | 3,651 | 0 | 35.5 (605) | >300 | 84 |

Served share, health, ecology and energy columns are unchanged (for example 2020s: served 89.3 %, public delivery
99.6 %, deaths 1.89 per 100,000, hydropower 43,452 GWh a year).

## 1. Fund balance

Budget lines per decade after the change (MEUR a year; "other" = projects, enforcement, programmes, hazards):

| Period | Levy | Tariff | Disaster fund | Network | Works | Grants | Admin | Flood repair | Other | Interest | Debt |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1950s | 24 | 75 | 0 | 70 | 2 | 6 | 7 | 14 | 3 | 1 | 36 |
| 1960s | 39 | 113 | 13 | 101 | 7 | 33 | 7 | 39 | 4 | 5 | 357 |
| 1970s | 62 | 153 | 32 | 139 | 14 | 76 | 8 | 30 | 2 | 15 | 723 |
| 1980s | 79 | 197 | 10 | 168 | 19 | 112 | 8 | 5 | 5 | 30 | 1,336 |
| 1990s | 102 | 227 | 70 | 190 | 23 | 126 | 8 | 68 | 2 | 50 | 2,010 |
| 2000s | 128 | 233 | 85 | 197 | 24 | 121 | 8 | 82 | 3 | 69 | 2,583 |
| 2010s | 147 | 241 | 32 | 207 | 24 | 117 | 9 | 29 | 3 | 85 | 3,123 |
| 2020s | 160 | 249 | 15 | 232 | 27 | 124 | 9 | 13 | 2 | 101 | 3,651 |

Comparison with Austrian figures (nominal values converted with the consumer price index to 2020 prices, factor
about 1.27 for 2006 and 1.24 for 2007, recalled):

- Water account (tariff against network and works): 2000s 233 against 221. Real: water fees 461.6 MEUR in 2006
  (about 590 at 2020 prices) against water supply costs of 443.6 MEUR, cost coverage 99.77 % (wastewater 954.4
  against 1,040.6, 89.65 %); operating cost 2007 water 390, capital cost 180 MEUR (research summary of the round).
  Both lines of the model are about 0.4 of the real ones (the tariff is the 1950 price of 0.45 EUR/m3, the network
  line was calibrated to 60 MEUR in 1950), but they balance as the real ones do. The model leaves the municipal
  capital cost and the wastewater account (fees and operation) out on both sides, which is consistent. Not changed.
- Grants: 112 to 126 MEUR a year from 1980 at the statutory 11 %. Real federal funding 1993-2018: 5.204 bn EUR present
  value of grants committed (about 200 MEUR a year nominal, 86 % sewerage), 2018 payouts 323 MEUR against 86 MEUR of
  new commitments (Rechnungshof Bund 2020/46, read by the research agent). Below the real federal budget, as the
  earlier entry (historic GDP and grant rates) says.
- Flood repair: the fund paid 15 % of the flood damage, 2.9 bn EUR over 1950-2025 and the largest deficit line in the
  flood decades (68 and 82 MEUR a year in the 1990s and 2000s). In Austria flood damage is not paid by the water
  management fund but by the Katastrophenfonds, which has its own share of the income and corporate tax (1.07 %,
  596 MEUR in 2022; 2025 spending: prevention 233.7, municipalities 91.7, private 81.1, Laender 26.3 MEUR, BMF).
  **Structural fix:** the revenue line "Disaster fund" pays the flood and hazard repair that the water fund books
  from 1966 (`disaster_fund_year`, `regions/austria/society.toml`).
- Interest: 3 % real on the debt; most of the earlier 12.5 bn was compound interest on the flood deficits.

Passive debt path (end of decade, bn EUR): before 0.11 / 0.73 / 1.66 / 2.77 / 4.80 / 7.52 / 10.35 / 12.49; after
0.04 / 0.36 / 0.72 / 1.34 / 2.01 / 2.58 / 3.12 / 3.65 (1950s to 2020s). (The intermediate run with the GEV and the
Vienna lines but without the disaster fund ended at 10.16 bn.)

Remaining deficit: levy against grants, 1970s to 1990s (62 against 76, 79 against 112, 102 against 126). Its
structural cause is known but not modelled: until 1993 the Wasserwirtschaftsfonds gave low-interest loans (1 to 3 %,
up to 30 years for supply and 40 for sewers, WBFG as amended 1985, Regierungsvorlage 733 d.B. XVI. GP, read), whose
repayments and interest were fund revenue (section 23); the fund drew 1.20225 % of the income and corporate tax and
10.5 % of the Wohnbaufoerderungsbeitrag; from 1993 annuity grants, from 2001 financing grants paid over 28 years;
the outstanding loans were sold and the proceeds stayed in the fund (equity 1,636 MEUR at the end of 2018,
Rechnungshof Bund 2020/46). The game's grants are non-repayable over 25 years at a statutory 5 % and 11 % (balance
values). A loan period with repayments needs the share of the investment the loans covered, which was not found.

## 2. Flood frequency

GEV by regional L-moments (shape from the mean L-skewness of the size class: up to 300 km2 k = -0.172, 300 to
3,000 km2 -0.161, larger -0.107), return periods shown up to 300 years. Fitted quantiles of the model against the
eHYD records of twelve gauges whose unit area matches the gauge within 10 %. Observed: GEV by L-moments on the
annual maxima of the daily means (`Q-Tagesmittel`) and of the instantaneous monthly peaks (`Q-Monatsmaxima`), years
with at least 360 days or 12 months (a short script with the L-moment formulas of `summary.rs`, not kept). The model's statistics are
daily means (hourly step in the small catchments).

| Gauge (HZB, unit) | km2 | Years | HQ100 model | HQ100 daily obs | HQ100 peak obs | Published HQ100 |
|---|---:|---:|---:|---:|---:|---|
| Weitersfelden, Aist (206680, 290) | 104 | 39 | 60 | 55 | 81 | |
| Uttenhofen, Leoganger Ache (203489, 851) | 112 | 63 | 34 | 57 | 76 | |
| Au, Bregenzerach (200253, 880) | 147 | 73 | 100 | 122 | 233 | |
| Opponitz, Ybbs (207654, 590) | 507 | 73 | 378 | 478 | 710 | |
| Huben, Oetztaler Ache (201392, 1069) | 517 | 48 | 270 | 211 | 364 | |
| Kennelbach, Bregenzerach (200329, 787) | 824 | 73 | 512 | 780 | 1,293 | |
| Fischerau, Ager (205450, 504) | 1,256 | 48 | 397 | 389 | 533 | |
| Prutz, Inn (201194, 1067) | 2,462 | 73 | 536 | 589 | 726 | |
| Salzburg, Salzach (204297, 668) | 4,426 | 48 / 73 | 1,562 | 2,001 | 2,710 | 2,300 (HQ30 1,900; Land Salzburg design values, search summary) |
| Innsbruck, Inn (201525, 938) | 5,772 | 73 | 1,247 | 1,113 | 1,432 | |
| Graz, Mur (211326, 966) | 6,993 | 58 | 875 | 1,083 | 1,109 | 1,320 at Puntigam, 7,063 km2 (Umweltbundesamt flood risk map, search summary) |
| Kienstock, Danube (207357, 336) | 95,970 | 46 | 12,371 | 11,858 | 11,927 | 11,170 (HQ30 10,000; 2010 table, search summary) |

Model against the daily observations: median ratio 0.85, range 0.60 (Uttenhofen) to 1.28 (Huben); against the
instantaneous peaks 0.45 to 1.04, as expected for daily means. The observed L-skewness of small catchments varies
more than the pooled shape (Weitersfelden k = -0.33 on daily means, Au -0.05).

Campaign: 48 floods above 1,000 years in 76 years (37 of them in August 2002 in the Kamp, Aist and Waldviertel units,
the region of the real 2002 flood that exceeded its earlier record by far; 4 in 1965, 2 each in 1991, 2006, 2009).
The game names them "a flood beyond the record (more than 300 years)". Two causes of these values: (1) the record
run that the statistics come from simulates the hydrology alone (no water use, no irrigation), so the campaign's
peaks can exceed it (unit 561: 1955 campaign 19.9 against record 6.2 m3/s, 1965 70.0 against 44.7); (2) a single
outlier in a record of small values gets a very long return period under the pooled shape (unit 198: loc 1.10, scale
0.79, a 28.3 m3/s peak). Before the round the same events had 1e4 to 1.5e7 years.

## 3. Vienna

Cause of the Day Zero season of the 2020s and the shortages from the 1980s on: Kaiserbrunn's unit (54 km2) was the
only source of the I. Hochquellenleitung and gave about 26,000 m3/day in winter against the line's 220,000; the
capital's own aquifer was pumped from 2.9 hm3 (1950) to about 15,000 m3 (1985). Fixes: the I. line takes three spring
areas (Kaiserbrunn, Stixenstein, Wasseralm), the groundwater works Lobau (1966, 80,000 m3/day) and Moosbrunn (2006,
62,000 m3/day) are supply lines from aquifers (Wikipedia, "Water supply in Vienna"), and the capital's reserve counts
the aquifers feeding it. Result: 0 seasons with a water shortage of the capital unit in 304 seasons (before: shortages
of 1,000 to 3,300 m3/day from the 1980s and one Day Zero season); reserve 2.9 hm3 in the 1950s, 27 hm3 after
1966, falling slowly to 13.8 hm3 by 2025. Real record: no shortage (two spring mains, about 400,000 m3/day).

## 4. Nitrate

The 50 mg/L transport bound is removed. Three physical rules replace it: leaching moves with the seepage water
(at most the unit's mean seepage concentration a day, the rest waits in the unsaturated zone); the groundwater mass of
water that a wetland holds back or evaporates stays in the wetland; local loads in a reach go with the local water
at the reach's mean concentration of load in inflow (running means over a year), the rest waits for later water.
Without the last two the first run gave 1,887 mg/L in unit 524 (Seewinkel, a wetland evaporating 8,400 m3/day of
groundwater drain in summer, 150 m3 reaching the river) and 697 mg/L in unit 993 (2,600 m, frozen in winter, no
flow). Now: 128 mg/L in the 1950s (unit 73, 0.8 l/s, while the running means settle), 58 in the 1960s, 35 to 43 from
1970.

Groundwater bodies of the nitrate report 2024 (EU Nitrates Directive, Zusatzband, table 4, mean 2015-2019, mg/L
nitrate converted to nitrate-N with 14/62) against the model's aquifer cell of the unit at the body's centre (mean of
the seasons 2015-2019):

| Body | Unit | Observed N mg/L | Model N mg/L | Model recharge mm/yr | Model leaching kg/ha/yr |
|---|---:|---:|---:|---:|---:|
| Marchfeld (GK100020) | 390 | 11.0 | 48.6 | 31 | 17.8 |
| Parndorfer Platte (GK100021) | 561 | 20.6 | 43.7 | 33 | 14.8 |
| Weinviertel, March (GK100095) | 260 | 11.3 | 30.5 | 27 | 13.3 |
| Weinviertel, Danube (GK100035) | 300 | 7.1 | 45.4 | 29 | 16.5 |
| Wulkatal (GK100081) | 601 | 14.3 | 27.9 | 38 | 15.5 |
| Seewinkel (GK100134) | 649 | 7.5 | 39.3 | 35 | 15.8 |
| Suedliches Wiener Becken (GK100024) | 478 | 5.9 | 16.8 | 36 | 13.4 |
| Tullnerfeld (GK100026) | 386 | 4.9 | 42.4 | 30 | 17.8 |
| Traun-Enns-Platte (GK100057) | 506 | 8.5 | 9.3 | 53 | 15.2 |
| Grazer Feld (GK100097) | 1056 | 6.2 | 4.9 | 149 | 12.3 |
| Leibnitzer Feld (GK100098) | 1133 | 7.5 | 2.2 | 191 | 10.0 |
| Klagenfurter Becken (GK100063) | 1184 | 3.3 | 3.5 | 237 | 11.1 |
| Inntal, Tirol (GK100002) | 891 | 2.2 | 1.0 | 642 | 6.1 |
| Rheintal (GK100149) | 878 | 1.1 | 2.4 | 250 | 5.6 |
| Zentralzone, Tirol (GK100010) | 1070 | 0.7 | 1.7 | 252 | 7.9 |

The wetter south and west and the Traun-Enns-Platte agree within a factor of about 2; the dry east (recharge 27 to 38
mm a year in the model) is 2 to 9 times too high. Cause: the leached share of the N surplus is a constant 0.30
(`nutrients.n_leaching`, the IPCC 2006 default FracLEACH for wet conditions) and does not fall where little water
percolates (IPCC sets it to 0 in dry climates), and the model's recharge in the Pannonian lowland may be low; bank
filtration from the Danube and March (Tullnerfeld, Marchfeld) also dilutes the real groundwater. Open: a leaching
share that depends on the percolation (design decision), and a check of the eastern recharge.

## Weather generator and Oetztal

The country generator was refitted on main's tapered residual field (rank 800); the country weather validation was not
rerun in this round. The Oetztal homogenisation against Obergurgl is not applied to the country forcing; since the
country forcing is the same SPARTACUS grid from 1961, its Oetztal units carry the same break at the closure of Vent
(1977), inside the calibration period 1963-1992. The country donor set `oetztaler-ache-tumpen` was calibrated on it.
