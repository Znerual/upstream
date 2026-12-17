# 2026-12-17: Glacier balance by elevation: snow melt at high elevation and factors from several observations

Question: the glaciers keep several times as much ice in 2100 as Hartl et al. (2025), all of it above 3,000 m. Is the balance of the
high ice right today, and if not, which process is wrong?

**Plan, written before the first run of a candidate.**

- *Diagnosis (no parameter changed):* balance per elevation band of the WGMS (`mass_balance_band`) against the model, annual for all
  glaciers with a series, winter and summer apart where both are measured. This look used every glacier, also the held-out ones, so
  the choice of the candidates is not blind to them; the choice of values is.
- *Decide:* the winter and summer balances per band of the Hintereisferner, Vernagtferner and Goldbergkees (the Stubacher Sonnblickkees has no
  winter balance), the annual balances of these four calibration glaciers (score J as before), and for the factor per
  glacier the outlines of 1998 and 2006 and the geodetic balances from 2000 to 2014.
- *Held out:* the band balances and annual balances of all other glaciers, the inventories of 2015 and later, the geodetic balance of 2015
  to 2019. Hartl et al. (2025) is compared at the end and decides nothing.
- *Candidates:* (1) melt of the snow on the glacier: a melt threshold of its own instead of that of the forested land column,
  with or without the variation of the temperature within the day; (2) the precipitation factor of each glacier
  from several observations with a prior instead of one outline; (3) accumulation by relative elevation, only if the
  winter balances ask for it.
- *Rule:* a change is adopted when it improves the deciding data and does not make the held-out data worse.

Error model of candidate 2, fixed before its first run: outline area 5 % of the surveyed area plus one cell (0.04 km2); geodetic balance
2000 to 2014 (the three five-year periods of Hugonnet et al.) with its published uncertainty and 200 mm w.e. per year for the model, added in
quadrature; prior of the logarithm of the factor with a standard deviation of 0.18, the scatter between glaciers of the measured winter
snow over the gridded winter precipitation, around the median of the fits without a prior.

Model runs: `country glaciers --variants`, 10 km map, factors fitted again to the area of 1998 for every variant. "J" is the score of the
entry of 2026-12-16 (mean absolute annual error plus the mean absolute errors of the change after 1998 and 2010 and of the sensitivity
to the summer temperature, lower is better); calibration glaciers as there, held out the seven others with at least 15 years. Baseline and
futures of that entry are reproduced (J 408; 16.8, 9.1 and 5.1 %).

**Finding 1: the high ice gains too much, on 9 of 11 glaciers.** Annual balance per band, model minus measured, 1970 to 2023, mean over the glaciers:

| mm w.e. per year | Top 30 % of the elevation range | from 2004 on | Below | rms per band and year |
|---|---|---|---|---|
| Calibration (3 glaciers with bands) | +493 | +395 | +195 | 869 |
| Held out (8) | +382 | +299 | +46 | 905 |

The exceptions are the Hallstaetter Gletscher (-535 at the top) and the Goldbergkees (-63).
The Hintereisferner above 3,400 m lost 295 mm w.e. a year from 2016 to 2023, the model gained 757. The glacier mean hides it, because the model is too
negative in the middle. The glacier of 2100 consists of the top alone.

**Finding 2: it is not too much winter snow.** Where winter and summer are measured apart (12 glaciers), from the top to the terminus in fifths:

| mm w.e. | Top | 0.2 | 0.4 | 0.6 | 0.8 | Terminus |
|---|---|---|---|---|---|---|
| Winter, measured | 1310 | 1368 | 1419 | 1309 | 1171 | 1009 |
| Winter, model | 1162 | 1102 | 1066 | 1061 | 1022 | 989 |
| Summer, measured | -1389 | -1536 | -1967 | -2535 | -3337 | -4284 |
| Summer, model | -845 | -1184 | -1774 | -2458 | -3127 | -3587 |

The turnover is too small: too little snow in winter, too little loss in summer, most of all at the top. The measured winter snow of a glacier is 1.8 to 2.9 times the gridded precipitation of October to April (Hintereisferner 2.7, Vernagtferner 2.0, Goldbergkees 1.8), while the
totalisers of the Rofental near 2,900 m have about 1.0 to 1.1 times the grid in both seasons (single gauges 0.84 to 1.38). A likely reason is snow that drifts
and slides onto the glaciers and that gauges miss in winter; it was not tested apart. The temperature is right (model minus station in June to September: Vernagtbach, 2,640 m, -0.4 to -0.8 K; Hintereis, 3,026 m,
-0.5 to +0.1 K), and its variation within the day (1.7 K) adds little melt.

**Candidates.**

| Variant | J, calibration | J, held out | Area 2015 / 2022 (obs. 310 / 278) |
|---|---|---|---|
| Before | 408 | 648 | 337 / 284 |
| 1. Melt threshold of the glacier snow 0 degrees C (1.1), snow factor 2.5 / 3.2 / 4 / 5 (5.2) | 510 / 444 / 425 / 431 | 687 / 669 / 680 / 744 | |
| 1. The same, -1 degrees C | 481 / 452 / 444 / 475 | 699 / 713 / 783 / 910 | |
| 1. The same, -2 degrees C | 487 / 471 / 501 / 804 | 738 / 811 / 938 / 1002 | |
| 1. Precipitation factor from October to April only (0.8 to 3.0) | 442 | 698 | 339 / 288 |
| 1. Both, 0 degrees C, snow factor 2.5 / 3.2 / 4 / 5 | 529 / 475 / 472 / 476 | 702 / 702 / 728 / 774 | |
| 1. Winter snow as measured (factor 1.55 / 1.68 / 1.9), melt factor per glacier fitted | 551 / 559 / 610 | 764 / 801 / 868 | 335 / 282 to 333 / 280 |
| 2. Factor from outlines 1998 and 2006, balance 2000 to 2014, prior | 426 | 640 | 341 / 287 |
| 3. Accumulation by relative elevation | 430 | 623 | 337 / 283 |
| 2 and 3 | 447 | 621 | 341 / 287 |
| 3 and the winter factor | 429 | 680 | 339 / 288 |
| 3 and even thinning 0.2 | 456 | 582 | 334 / 278 |

Thresholds of -3 degrees C are worse still. The winter-only factor and the melt factor per glacier were not in the plan; they follow from finding 2.

- *Melt and season.* Everything that melts more snow on cold days brings the top closer to the measurements and costs response to warming: the
  sensitivity of the held-out glaciers falls from -419 to between -393 and -302 (measured -446). The winter-only factor improves the seasonal balances of the
  held-out glaciers (rms of winter 376 to 332, of summer 531 to 502) and not the annual series. The melt factor per glacier makes both scores worse.
- *Several observations.* The published uncertainty of the geodetic balance of a glacier is large (median 431 mm w.e. per year over 15 years), so it
  moves little. Over the glaciers of at least 1 km2 the error of the held-out area of 2015 grows (rms 0.252 to 0.269 km2) and that of the held-out
  balance of 2015 to 2019 falls (528 to 512). The share of the ice on glaciers with a balance above -300 mm w.e. per year in 2004 to 2023 stays at
  7 %: **too high a factor from a single outline is not why they persist.** Not adopted.

**Accumulation by relative elevation: not adopted.** The profile is measured over modelled winter snow of the three calibration glaciers with
winter balances per band, without a fitted value: 0.83 at the top, 1.09 in the middle, 0.78 at the terminus. The nine other glaciers give 0.91,
1.00 and 0.83, with a wide spread between single glaciers (0.48 to 1.21 at the top).

| Deciding and held-out data of the plan | Calibration: before | Profile | Held out: before | Profile |
|---|---|---|---|---|
| Winter balance per band, rms (3 and 9 glaciers) | 409 | **418** | 403 | **428** |
| Summer balance per band, rms | 924 | 904 | 635 | 610 |
| Annual balance per band, rms, years with a winter balance | 860 | 806 | 690 | 665 |
| Score J of the annual balances | 408 | **430** | 648 | 623 |
| Top 30 %, winter, mean absolute bias | 272 | 258 | 302 | **397** |
| Top 30 %, summer, mean absolute bias | 791 | 777 | 419 | 318 |
| Top 30 %, annual, mean absolute bias | 519 | 518 | 417 | 249 |

| Other measures | Before | Profile |
|---|---|---|
| Top 30 %, mean bias, all years, calibration / held out | +493 / +382 | +223 / +146 |
| Below the top, mean bias, calibration / held out | +195 / +46 | +176 / +77 |
| Annual error, calibration / held out | 326 / 346 | 328 / 340 |
| Sensitivity, calibration (measured -511) / held out (-446) | -513 / -419 | -523 / -426 |
| Bias from 2016, calibration / held out | +57 / +301 | +11 / +267 |
| of it 2022 / the other years, held out | +994 / +202 | +959 / +168 |
| All glaciers 2015 to 2019 (measured -898) | -1076 | -1086 |
| Hintereisferner 1963 to 1992 (measured -380) / 1993 to 2023 (-1137) | -239 / -906 | -242 / -895 |

The rule of the plan is not met. Of the deciding data the winter balances per band and J get worse (bold), and so do the held-out winter balances. The mean bias at the top
looks far better than it is: on the Goldbergkees it goes from -63 to -467 and on the Hallstaetter Gletscher from -535 to -815, and this cancels
the surplus of the others; the mean absolute bias of the calibration glaciers does not change. The gain in the annual balance is an error that
compensates another: the top has too little winter snow already, the profile takes more of it away, and the missing loss in summer is hidden.
The profile was first wired into the pipeline on the annual balances alone (commit `b5b4a71`) and taken back when the seasonal balances
of the plan were scored. The differences of J are small: choosing the variant on ten of the eleven glaciers and scoring the eleventh gains
nothing (562.6 against 547.2 for the present model, better on 5 of 11).

**Futures**, a comparison that decided nothing (method of 2026-12-16). Oetztal and Stubai Alps, share of the ice of 2017 left in 2050 / 2100:

| | 1.5 K | 2 K | 3 K |
|---|---|---|---|
| Hartl et al. 2025 | 20.7 / 2.7 % | 14.9 / 0.4 % | 11.2 / below 1 % |
| Before | 43.7 / 16.8 % | 40.0 / 9.1 % | 40.1 / 5.1 % |
| Accumulation profile | 42.0 / 13.7 % | 38.3 / 7.0 % | 38.3 / 3.8 % |
| Factor from several observations | 44.2 / 17.0 % | 40.5 / 9.2 % | 40.5 / 5.2 % |
| All glaciers of the country in 2100, before / profile | 28.7 / 25.3 % | 19.0 / 16.4 % | 13.5 / 11.5 % |

None of the variants comes near Hartl et al.: with the profile the model still keeps 5 times as much ice at 1.5 K. The difference is there by 2050 already (four fifths
of the ice lost at 1.5 K, the model below three fifths), and a better top of the glaciers hardly changes it. That the profile moves the future towards the
study is no argument for it.

**Result: no change of the model.** The futures of the entry of 2026-12-16 stand (16.8, 9.1 and 5.1 %), and so do the three known errors.

**What remains.** In summer the top loses too little and so do the tongues, and no variant of the temperature index gave the measured loss at the top
together with the measured response to warming. Radiation on fresh snow at the top, sublimation and drifting summer snow are candidates; none was tested here. The bias of 2022 is
not explained. The Hintereisferner of the country model is too positive before 1993 (-239 against -380); the -596 of the earlier entries belongs to the
Oetztal package, which was not changed. Outlines below 1 km2 keep 88 of 63 km2 in 2015; they share one factor per mountain group.

Discharge, checked with the profile on both maps (`country run`, 1963 to 1992 and 1993 to 2023): the median KGE does not change (10 km 0.677 and
0.652, 5 km 0.685 and 0.665), and Tumpen, Huben, Brunau, Magerbach, Innsbruck and Mittersill move by at most 0.001. Discharge cannot
decide about the snow distribution on the glaciers.

Reproduce: the variants run at commit `e04a56e` (`factor-season`, `fit-melt`, `prior-spread` of `country glaciers --variants`,
`glacier_geodetic.py --periods`); `snowmelt` and `accumulation-profile` stay as keys of `--variants`. Country model with the profile: set `[glaciers]
accumulation_profile`, then `build_country.py --steps glacier_balance,validate,display --force`.
