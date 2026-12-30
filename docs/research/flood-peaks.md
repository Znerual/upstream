# Flood peaks of the country model: evidence, protocol and results

Round 1 (sections 1 to 8) and round 2 (sections 9 to 14) both missed their test. Round 3 (sections 15 to 20) passed: the game runs with its frozen form, number 94. Round 4 (sections 22 onwards) looks at floods of the model that did not happen: causes found, no correction passed, the game is unchanged.

Branch `game/flood-peaks-1` from main e4f93f00 (2026-12-28). Sections 1 to 5 are the evidence note and the protocol. They were
committed before any change to the model and before any peak skill of a gauge was computed in this round.

## 1. The record

- **Discharge**: eHYD (Hydrographischer Dienst, Federal Ministry), daily means and monthly maxima of the instantaneous flow, CC BY 4.0
  (`CREDITS.md`, table row 1; flag 10 there says that this licence has no statement of the provider in the repository). No
  record is committed, only counts and scores.
- **Gauges**: the 180 eHYD gauges of the country validation with at least 25 years of 90 % complete days in 1961 to 2023, without
  the gauges that `[regionalisation] exclude` of `regions/austria/country.toml` lists because water passes beside them. Bavarian
  gauges have no eHYD record and take no part.
- **Years**: 1961 to 2023. Before 1961 the forcing is scaled ERA5-Land; 1954 and 1959 are great floods of the
  record (Bloeschl et al. 2013: Danube at Vienna 9,600 m3/s in 1954, 10,300 in 2002, about 11,000 in 2013) but are not scored. September 2024
  lies after the forcing.
- **Statistics**: annual maxima of the daily means, a GEV by L-moments with location and scale per gauge and one shape for all (mean
  L-skewness; -0.141 for the record in the sign convention of Hosking and Wallis, a heavy upper tail). The simulated series gets its own
  fit on the same years. HQ10, HQ30 and HQ100 below are those fits, not the official design values.

Events with 12 or more gauges above their HQ10 (1,123 single exceedances in all, 468 at the development gauges and 655 at the held-out
ones). Counts are gauges above HQ10 / HQ30 / HQ100.

| Days | Gauges with a record | Development | Held out |
|---|---|---|---|
| 1965-06-23 to 06-28 | 84 | 9 / 1 / 0 | 5 / 0 / 0 |
| 1965-08-01 to 08-02 | 84 | 7 / 4 / 1 | 5 / 3 / 1 |
| 1965-09-02 to 09-04 | 84 | 3 / 1 / 0 | 11 / 9 / 4 |
| 1966-08-18 to 08-23 | 93 | 9 / 5 / 2 | 20 / 15 / 3 |
| 1966-11-05 to 11-06 | 93 | 0 / 0 / 0 | 12 / 4 / 1 |
| 1970-08-09 to 08-12 | 99 | 12 / 5 / 0 | 9 / 0 / 0 |
| 1975-06-30 to 07-06 | 112 | 13 / 4 / 0 | 22 / 5 / 0 |
| 1977-08-01 to 08-01 | 141 | 3 / 0 / 0 | 9 / 3 / 0 |
| 1981-07-18 to 07-22 | 149 | 3 / 0 / 0 | 18 / 1 / 0 |
| 1985-08-06 to 08-07 | 153 | 11 / 1 / 1 | 7 / 0 / 0 |
| 1989-07-04 to 07-05 | 164 | 3 / 0 / 0 | 11 / 1 / 0 |
| 1991-06-17 to 06-18 | 169 | 4 / 1 / 0 | 12 / 7 / 1 |
| 1991-07-28 to 08-05 | 169 | 6 / 1 / 0 | 30 / 7 / 2 |
| 1993-10-24 to 10-24 | 174 | 5 / 0 / 0 | 9 / 1 / 0 |
| 1997-07-06 to 07-08 | 178 | 8 / 6 / 3 | 12 / 6 / 2 |
| 1999-05-21 to 05-22 | 180 | 9 / 3 / 1 | 3 / 2 / 0 |
| 2002-08-08 to 08-15 | 180 | 27 / 19 / 9 | 54 / 19 / 1 |
| 2005-07-11 to 07-12 | 180 | 13 / 3 / 0 | 5 / 1 / 0 |
| 2005-08-21 to 08-24 | 180 | 21 / 12 / 4 | 8 / 2 / 1 |
| 2006-03-29 to 04-05 | 180 | 13 / 5 / 3 | 1 / 0 / 0 |
| 2006-08-07 to 08-08 | 180 | 4 / 0 / 0 | 13 / 2 / 0 |
| 2007-09-07 to 09-07 | 180 | 6 / 0 / 0 | 12 / 0 / 0 |
| 2009-06-23 to 06-30 | 180 | 9 / 2 / 0 | 26 / 5 / 1 |
| 2012-07-21 to 07-22 | 180 | 3 / 1 / 0 | 13 / 5 / 1 |
| 2013-06-02 to 06-11 | 180 | 17 / 6 / 1 | 36 / 30 / 7 |
| 2014-05-12 to 05-16 | 180 | 9 / 5 / 1 | 15 / 3 / 2 |
| 2018-10-28 to 10-30 | 180 | 1 / 0 / 0 | 11 / 6 / 0 |
| 2019-06-12 to 06-12 | 180 | 11 / 6 / 0 | 7 / 1 / 0 |
| 2021-07-18 to 07-18 | 179 | 12 / 7 / 1 | 5 / 2 / 0 |
| 2023-08-04 to 08-06 | 179 | 12 / 2 / 0 | 4 / 0 / 0 |
| 2023-08-28 to 08-28 | 179 | 12 / 1 / 0 | 3 / 1 / 0 |

## 2. Split

Rule (`data/logs/flood-peaks-1/split.py`, not versioned): a gauge with 5,000 km2 or more upstream belongs to its main river, any other to the
tributary system it drains through. A system is never cut; only the main rivers carry water of both sides. The systems
are ranked by size within four strata (main rivers; mean height of the catchments from 1,200 m, 600 to 1,200 m, below 600 m)
and dealt out in the order HDDH or DHHD.

| | Gauges | Systems | up to 150 / 1,000 / 10,000 / more km2 | below 600 m / to 1,200 m / above |
|---|---|---|---|---|
| Development | 77 | 31 | 5 / 48 / 21 / 3 | 20 / 28 / 29 |
| Held out | 103 | 31 | 10 / 61 / 26 / 6 | 11 / 38 / 54 |

- Development rivers: Antiesen, Brixentaler, Deutsche, Enns, Feistritz, Fuscher, Gasteiner, Gerlosbach, Große, Görtschitz, Güns, Ill, Inn, Isar, Kainach, Kamp, Lafnitz, Lainsitz, Lammer, Lavant, Lech, March, Mährische, Pram, Raab, Rauriser, Rhein, Ruetz, Safen, Saggaubach, Salzach, Schwechat, Strem, Thaya, Thörlbach, Traisen, Trattnach, Triesting, Tuxbach, Wald-(Schwarze), Waldaist, Zaya, Ziller, Zwettl, Zöbernbach.
- Held-out rivers: Ager, Alm, Brandenberger, Bregenzerach, Donau, Drau, Enns, Gail, Gailitz, Griesler, Großache, Große, Grundlseer-Traun, Gulling, Gurk, Göllersbach, Ingeringbach, Ischl, Isel, Kitzbüheler, Krems, Leoganger, Lieser, Liesing, Melk, Metnitz, Mur, Möll, Mühlheimer, Mürz, Perschling, Pielach, Pinka, Pitten, Pölsfluß, Rabnitz, Salza, Salzach, Schwarza, Schwarzach, Seeache, Steyr, Taurach, Teichl, Traun, Urslau, Vellach, Wien, Wulka, Ybbs, Ötztaler.
- Held-out gauges (HZB): 200253 200329 201392 201434 201822 201913 202382 202523 203471 203489 203539 203752 203786 203794 203976 205104 205146 205153 205187 205203 205294 205369 205427 205450 205500 205641 205757 205831 205864 205914 206185 206409 206508 206748 207035 207134 207241 207274 207357 207373 207654 207688 207837 207852 207878 208009 208058 208082 208686 208710 208843 208850 210054 210096 210229 210260 210419 210500 210526 210641 210773 210799 210823 210864 210898 211086 211102 211128 211136 211169 211227 211243 211292 211466 211490 211573 211763 211870 211920 212092 212100 212167 212316 212324 212357 212373 212399 212530 212647 212670 212753 212761 212787 212852 212860 212878 212894 213215 213306 213397 215038 230342 231092.

**Events.** The floods named in the task (May 1999, August 2002, August 2005, June 2013, 2016, July 2021) are the ones the diagnosis looks
at, on the development gauges only. All others count as held-out events; the score of held-out gauges in held-out events is reported beside the main
one and decides nothing.

**What has been seen before.** The held-out gauges are held out from this round only.

- Every gauge took part in the choice of parameter sets and precipitation factors (1963 to 1992), half of whose score is not the KGE but the
  logarithms and the height of the annual maxima. The gauges of eight of the twelve donor catchments are held out, two are
  development gauges. A donor calibrated again would see its own gauge, so its gauge would leave the test.
- Earlier rounds compared annual maxima with the record by size class (validation entries 2026-12-15-02, 2026-12-16-03, 2026-12-20-01): simulated
  peaks of 150 to 1,000 km2 were 10 to 20 % low.
- `docs/modules/flood-maps.md`, section 8, gives simulated and observed counts above HQ30 at 190 gauges by event, all gauges together: 1965 13 / 5,
  1975 7 / 23, 1997 14 / 3, 1999 9 / 13, 2002 36 / 33, 2005 18 / 7, 2006 3 / 10, 2009 6 / 18, 2013 36 / 30, 2021 9 / 0, 2023 4 / 11 (observed / simulated).
- Not seen: any hit rate, any score per held-out gauge and event. The base run of this round was made before this note (its log shows the median KGE of all
  gauges, 0.775 and 0.754); its peaks were not evaluated.

## 3. What comparable models reach

| Study | Setting | Result |
|---|---|---|
| Nearing et al. 2024 (Nature 627, 559; read as arXiv 2307.16104) | recall and precision per gauge, own return-period threshold for the simulated and the observed series, within two days; about 3,000 gauges, 1984 to 2021 | 10-year events, read off figure 2: GloFAS v4 median recall 0.15 and precision 0.17, upper quartiles 0.33 and 0.40; the LSTM 0.25 and 0.25, upper quartiles 0.50 and 0.50. 5-year events in Europe: mean F1 of GloFAS 0.32 |
| Bartholmes et al. 2009 (HESS 13, 141) | EFAS against its own simulation with observed weather, high alert level (a flood of every one to two years) | probability of detection at one day 0.42 deterministic, 0.49 ensemble (figure 9) |
| Brunner et al. 2021 (HESS 25, 105) | SAC, HBV, VIC and mHM calibrated on the KGE, 488 catchments, events above the lower quartile of the annual maxima | magnitude low in all regimes; medians by regime about -8 to -60 %, for mHM -8 to -25 %, with quartiles 15 to 25 points apart (figure 3) |
| Mizukami et al. 2019 (HESS 23, 2601) | VIC and mHM, 492 basins | annual peaks more than 20 % low when calibrated on the NSE, 5 to 10 points better on the KGE |
| Bloeschl et al. 2013 (HESS 17, 5197) | the flood of June 2013 | return period about 100 years on the Saalach, the lower Salzach, the Inn at Schaerding and the Danube; 2002 about 100 years on the Danube |

No published hit rate for the ten-year flood was found for a daily model of Austria with observed weather (COSERO, LARSIM, the HBV type model of TU Wien). The limits therefore
rest on the first four rows. They lie at the upper end, because this model runs on dense observed weather and was calibrated in the region, while the
studies are global, are forecasts, or have no calibration on the gauges.

## 4. Criteria (held-out gauges, 1961 to 2023, one test)

An event is a peak of the daily flow above the ten-year flood; peaks less than eight days apart are one. All events of all held-out gauges are pooled.

| No. | Criterion | Limit |
|---|---|---|
| 1 | hit rate: recorded events above HQ10 that the model puts above its own HQ10 within three days | at least 0.50 |
| 2 | false alarm ratio: simulated events above the model's HQ10 without a recorded one within three days | at most 0.50 |
| 3a | ratio of the mean annual maximum, simulated over observed: median of the gauges | 0.90 to 1.10 |
| 3b | the same, lower and upper quartile of the gauges | 0.75 to 1.25 |
| 4 | August 2002, August 2005, June 2013, each: median over the held-out gauges above their HQ10 of the factor between simulated and observed return period (both within 1 and 1,000 years) | at most 3 in each event |
| 5a | median daily KGE, 1963-1992 and 1993-2023 | not more than 0.01 below main, each |
| 5b | median KGE of the logarithms, both periods | not more than 0.02 below main, each |
| 5c | median error of the low flow, absolute logarithm of simulated over observed Q95 | not more than 0.02 above main |
| 6 | hit rate and false alarm ratio | both not worse than main, one better |

All must hold. A factor of 3 in the return period is about 20 to 25 % in the flow at this shape. If one fails, the game stays as it is.

## 5. Rules of the round

- The diagnosis and every choice use the development gauges only. The evaluation script prints the held-out gauges only when called for the test, once.
- No factor per event or per gauge. A refit of parameters or of the choice of sets uses the development gauges only; the held-out gauges then lose the
  help they gave to main, which counts against the new model.
- Every form tried is listed in section 7 with its development scores. A change of this protocol is an amendment committed before the test.

## 6. Diagnosis (development gauges)

468 recorded floods above the ten-year flood at 77 gauges, model of main. A flood counts as melt when more than 35 % of the water of its six days
is snowmelt, as short storm when more than 62 % of the rain fell on one day, else as long rain. A missed flood is *near* when the model puts it at 7
to 10 years; else the first stage that is not rare (return period below 5 years) gets it: rain and melt of 1, 2 or 4 days, runoff of the units, flow at the
gauge.

| Floods | Number | Hit rate | Peak, sim/obs | Volume of 7 days | Missed: near / input / generation / routing |
|---|---|---|---|---|---|
| all | 468 | 0.43 | 0.66 | 0.89 | 40 / 139 / 87 / 2 |
| long rain | 352 | 0.47 | 0.66 | 0.89 | 29 / 96 / 62 / 0 |
| short storm | 51 | 0.25 | 0.56 | 0.86 | 3 / 12 / 21 / 2 |
| rain on snow, melt | 65 | 0.34 | 0.77 | 0.89 | 8 / 31 / 4 / 0 |
| below 200 km2 | 75 | 0.31 | 0.51 | 0.75 | 6 / 35 / 10 / 1 |
| 200 to 1,000 km2 | 258 | 0.40 | 0.61 | 0.84 | 19 / 73 / 61 / 1 |
| above 1,000 km2 | 135 | 0.54 | 0.80 | 0.99 | 15 / 31 / 16 / 0 |

By event: May 1999 0.82, August 2002 0.78, August 2005 0.52, June 2013 0.67, 2016 0.25 (4 floods), July 2021 0.00 (12 floods; median recorded return period
48 years, simulated 2).

**Forcing: the first cause.** The gridded rain correlates with the 873 daily rain gauges of eHYD at 0.89 (median). A regression on the
forcing (gradient boosting, river systems left out in five folds) reaches a hit rate of 0.41 and 0.55 false alarms with the old rain, no better than the model;
with the rain corrected by the gauges (below) 0.51 and 0.44. No runoff model can find on the old rain what is not in it. In July 2021 the
volume rises from 0.73 to 0.90 of the record with the corrected rain (form 8). The sums are not too small for the water that came down (recorded runoff exceeds 0.9 of the input in 1 % of
the floods): the rain falls on the wrong catchment or day, not in too small a total.

**Runoff generation: the second.** The recorded floods carry 0.34 of rain and melt away, the simulated ones 0.24 (July 2021 0.35 and 0.14). Two days after the peak
the river still has 0.38 of it in the record and 0.71 in the model. Three causes in the parameters: 21 of the 38 sets have
an upper zone that must hold more than 30 mm before its fast outlet opens (10 of them near 100 mm, the bound of the search); sets from
catchments with little karst carry conduits of 15 to 30 days, which their calibration could not see, into karst units (the karst donors have 0.5 to 1.2 days); the
percolation is low. The calibration on daily flow does not see any of the three.

**Routing: damps, but does not miss.** Local stores of constant velocity hold the water of a unit 1 to 1.6 days at any flow. This lowers
the maxima (median 0.90, with the velocity law 0.96) and does not change which year is large (hit rate 0.427 and 0.421). Main channels: 2 of 268 misses.

**Size of the units** cannot be told apart from the rain here: small catchments miss more in both the input and the generation.

**Statistics.** 40 misses are near ones and 92 of 260 false alarms meet a recorded flood of 5 to 10 years. The resampling error of the hit rate over river systems is 0.035.

## 7. Repairs, forms tried, frozen form

1. **Rain from the gauges** (`oi25`). Station sums of eHYD (07 to 07 h, the day of the grid), each divided by its monthly mean; residual against the grid cell of
   the station; optimal interpolation (Gandin 1965; exponential correlation 25 km, error share 0.15) to the units with at least half their area in the grid; times the unit's monthly
   mean. The mean of every unit and month stays, so the water balance and the precipitation factors stay. Stations left out in ten folds: correlation 0.882
   without and 0.929 with the correction, 39 % of the residual variance explained; the 21 pairs of the two constants lie between 31 and 40 %. Station years whose correlation with the grid is
   below 0.4 or higher a day earlier or later are dropped (35). The moves of rain to the next day and the homogenised valleys stay as they were. Nothing from discharge is used.
2. **Velocity of the local stores follows the flow**, `v ~ Q^0.34` (Leopold and Maddock 1953), equal to the old one at the mean flow.
3. **One rule for all parameter sets**: upper threshold at most 20 mm, conduits at most 1 day, k0 x 2, percolation x 1.6, degree-day factor x 0.9. These are bounds and factors
   for the whole country, chosen on the development gauges; none is per gauge or event.

Tried and left out: contributing area in steps of 5 mm (no gain over the noise, and a change on the graphics card), a higher share of saturation runoff, a lower infiltration capacity, faster set
velocities. Not tried: a new calibration of the donors (its gauges are held out), a new choice of sets (without the held-out gauges it would lose their skill), a celerity that rises with the flow (2 misses in
question).

All forms, development gauges (rain old or corrected; limits in section 4):

| No. | Rain | Exponent | Parameters | Hit | False | Maxima median (quartiles) | 2002 / 2005 / 2013 | KGE | KGE log | Q95 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0 | old | 0 | main | 0.427 | 0.574 | 0.90 (0.78, 1.00) | 2.1 / 3.0 / 2.2 | 0.735 / 0.738 | 0.758 / 0.754 | 0.20 / 0.23 |
| 1 | old | 0.34 | - | 0.421 | 0.576 | 0.96 (0.85, 1.02) | 2.3 / 3.0 / 2.1 | 0.743 / 0.746 | 0.758 / 0.756 | 0.20 / 0.23 |
| 2 | old | 0 | wet 5 | 0.421 | 0.575 | 0.91 (0.78, 1.01) | 2.6 / 3.2 / 2.1 | 0.737 / 0.739 | 0.757 / 0.752 | 0.20 / 0.23 |
| 3 | old | 0.34 | wet 5 | 0.423 | 0.570 | 0.97 (0.85, 1.04) | 2.5 / 3.4 / 2.0 | 0.736 / 0.740 | 0.757 / 0.750 | 0.20 / 0.22 |
| 4 | old | 0.34 | wet 5 satshare=0.3 | 0.412 | 0.566 | 1.03 (0.94, 1.26) | 2.3 / 3.1 / 2.0 | 0.718 / 0.708 | 0.745 / 0.727 | 0.24 / 0.23 |
| 5 | old | 0.34 | wet 5 satshare=0.45 | 0.421 | 0.548 | 1.14 (0.98, 1.36) | 2.6 / 2.8 / 1.6 | 0.679 / 0.651 | 0.680 / 0.681 | 0.28 / 0.25 |
| 6 | new | 0 | - | 0.462 | 0.519 | 0.92 (0.80, 1.00) | 1.7 / 3.3 / 1.7 | 0.759 / 0.745 | 0.774 / 0.756 | 0.21 / 0.20 |
| 7 | new | 0.34 | - | 0.453 | 0.523 | 0.97 (0.87, 1.05) | 2.1 / 3.5 / 1.8 | 0.763 / 0.754 | 0.775 / 0.757 | 0.21 / 0.20 |
| 8 | new | 0.34 | wet 5 | 0.462 | 0.513 | 0.98 (0.88, 1.06) | 1.8 / 3.3 / 1.8 | 0.762 / 0.753 | 0.774 / 0.757 | 0.19 / 0.21 |
| 9 | new | 0.34 | wet 5 UZL x 0.5 | 0.485 | 0.479 | 1.09 (0.97, 1.32) | 1.6 / 2.8 / 1.6 | 0.715 / 0.711 | 0.765 / 0.762 | 0.20 / 0.21 |
| 10 | new | 0.34 | wet 5 infcap x 0.5 | 0.468 | 0.510 | 1.02 (0.95, 1.21) | 2.2 / 2.2 / 1.9 | 0.746 / 0.735 | 0.771 / 0.753 | 0.19 / 0.22 |
| 11 | new | 0.34 | wet 5 satshare=0.25 | 0.472 | 0.501 | 1.02 (0.94, 1.24) | 2.0 / 3.2 / 2.0 | 0.744 / 0.740 | 0.763 / 0.747 | 0.21 / 0.21 |
| 12 | new | 0.34 | wet 5 conduit=1 | 0.474 | 0.495 | 0.99 (0.92, 1.14) | 1.8 / 3.2 / 1.8 | 0.755 / 0.753 | 0.771 / 0.756 | 0.21 / 0.23 |
| 13 | new | 0.34 | wet 5 ddf x 0.8 | 0.476 | 0.515 | 0.97 (0.88, 1.08) | 2.6 / 3.1 / 1.8 | 0.763 / 0.762 | 0.761 / 0.758 | 0.20 / 0.23 |
| 14 | new | 0.34 | wet 5 k1 x 0.6 | 0.476 | 0.493 | 1.00 (0.92, 1.19) | 1.9 / 3.2 / 1.8 | 0.741 / 0.715 | 0.741 / 0.715 | 0.21 / 0.24 |
| 15 | new | 0.5 | wet 5 | 0.468 | 0.507 | 0.99 (0.90, 1.10) | 1.9 / 3.1 / 1.8 | 0.755 / 0.755 | 0.774 / 0.759 | 0.19 / 0.21 |
| 16 | new | 0.34 | wet 5 velocity x 2 | 0.468 | 0.506 | 0.99 (0.90, 1.10) | 1.9 / 3.1 / 1.8 | 0.756 / 0.755 | 0.773 / 0.760 | 0.19 / 0.21 |
| 17 | new | 0.34 | wet 5 perc x 0.6 | 0.459 | 0.512 | 1.02 (0.94, 1.10) | 1.9 / 3.2 / 1.8 | 0.727 / 0.726 | 0.703 / 0.702 | 0.29 / 0.28 |
| 18 | new | 0.34 | wet 5 UZL x 0.7 conduit=1 | 0.468 | 0.480 | 1.05 (0.95, 1.24) | 1.6 / 3.0 / 1.6 | 0.720 / 0.722 | 0.764 / 0.756 | 0.21 / 0.23 |
| 19 | new | 0.34 | wet 5 UZL x 0.7 conduit=1 ddf x 0.9 | 0.470 | 0.475 | 1.05 (0.96, 1.25) | 1.7 / 2.9 / 1.6 | 0.725 / 0.724 | 0.764 / 0.759 | 0.22 / 0.23 |
| 20 | new | 0.34 | wet 5 UZL x 0.7 conduit=1 infcap x 0.7 | 0.485 | 0.483 | 1.07 (0.98, 1.25) | 1.7 / 2.3 / 1.6 | 0.717 / 0.706 | 0.764 / 0.754 | 0.21 / 0.23 |
| 21 | new | 0.34 | wet 5 UZL x 0.5 conduit=1 | 0.489 | 0.473 | 1.11 (1.01, 1.32) | 1.6 / 2.7 / 1.6 | 0.696 / 0.676 | 0.758 / 0.752 | 0.21 / 0.23 |
| 22 | new | 0.34 | wet 5 UZL x 0.5 k0 x 2 | 0.472 | 0.496 | 1.02 (0.90, 1.17) | 2.0 / 2.8 / 1.5 | 0.738 / 0.720 | 0.767 / 0.763 | 0.20 / 0.21 |
| 23 | new | 0.34 | wet 5 UZL x 0.6 conduit=1 k1 x 1.3 | 0.476 | 0.477 | 1.08 (0.99, 1.28) | 1.6 / 2.8 / 1.5 | 0.718 / 0.703 | 0.772 / 0.774 | 0.20 / 0.23 |
| 24 | new | 0.34 | wet 5 UZL <= 40 conduit <= 1 | 0.494 | 0.453 | 1.08 (0.96, 1.29) | 1.8 / 2.5 / 1.6 | 0.723 / 0.696 | 0.766 / 0.746 | 0.21 / 0.23 |
| 25 | new | 0.34 | wet 5 UZL <= 30 conduit <= 1 | 0.496 | 0.457 | 1.13 (0.98, 1.35) | 1.7 / 2.7 / 1.6 | 0.712 / 0.671 | 0.764 / 0.731 | 0.21 / 0.23 |
| 26 | new | 0.34 | wet 5 UZL <= 20 conduit <= 1 | 0.509 | 0.447 | 1.19 (0.99, 1.40) | 1.8 / 2.6 / 1.6 | 0.703 / 0.622 | 0.753 / 0.723 | 0.21 / 0.24 |
| 27 | new | 0.34 | wet 5 UZL <= 30 conduit <= 1 k0 <= 1 | 0.500 | 0.454 | 1.23 (1.03, 1.53) | 1.8 / 2.7 / 1.6 | 0.683 / 0.635 | 0.762 / 0.733 | 0.21 / 0.23 |
| 28 | new | 0.34 | UZL <= 30 conduit <= 1 | 0.489 | 0.460 | 1.10 (0.98, 1.33) | 1.7 / 2.6 / 1.6 | 0.710 / 0.682 | 0.762 / 0.733 | 0.22 / 0.23 |
| 29 | new | 0.34 | wet 5 UZL <= 30 conduit <= 1 ddf x 0.9 | 0.498 | 0.456 | 1.11 (0.98, 1.35) | 1.7 / 2.6 / 1.6 | 0.713 / 0.662 | 0.761 / 0.733 | 0.22 / 0.23 |
| 30 | new | 0.34 | UZL <= 20 conduit <= 1 k0 x 2 | 0.500 | 0.462 | 1.04 (0.92, 1.22) | 1.6 / 2.4 / 1.7 | 0.729 / 0.694 | 0.758 / 0.722 | 0.21 / 0.23 |
| 31 | new | 0 | UZL <= 20 conduit <= 1 k0 x 2 | 0.489 | 0.468 | 1.01 (0.84, 1.16) | 1.7 / 2.3 / 1.7 | 0.709 / 0.701 | 0.758 / 0.725 | 0.21 / 0.23 |
| 32 | new | 0.34 | UZL <= 20 conduit <= 1 k0 x 4 | 0.489 | 0.490 | 0.98 (0.81, 1.09) | 1.9 / 2.3 / 1.6 | 0.724 / 0.718 | 0.767 / 0.726 | 0.21 / 0.23 |
| 33 | new | 0.34 | UZL <= 20 conduit <= 1 k0 x 2 k1 x 1.4 | 0.500 | 0.468 | 1.03 (0.90, 1.20) | 1.6 / 2.4 / 1.7 | 0.730 / 0.698 | 0.764 / 0.734 | 0.20 / 0.22 |
| 34 | new | 0.34 | UZL <= 20 conduit <= 1 k0 x 2 satshare=0.05 | 0.494 | 0.459 | 1.01 (0.88, 1.21) | 1.6 / 2.2 / 1.7 | 0.721 / 0.704 | 0.763 / 0.714 | 0.19 / 0.22 |
| 35 | new | 0.34 | UZL <= 30 conduit <= 1 k0 x 2 | 0.494 | 0.466 | 1.02 (0.90, 1.21) | 1.7 / 2.3 / 1.6 | 0.729 / 0.713 | 0.765 / 0.735 | 0.21 / 0.23 |
| 36 | new | 0 | UZL <= 40 k0 x 2 | 0.487 | 0.491 | 0.94 (0.76, 1.10) | 1.7 / 2.7 / 1.6 | 0.729 / 0.734 | 0.771 / 0.743 | 0.20 / 0.21 |
| 37 | new | 0 | UZL <= 20 conduit <= 1 k0 x 3 | 0.489 | 0.485 | 0.96 (0.78, 1.12) | 1.8 / 2.5 / 1.6 | 0.709 / 0.728 | 0.763 / 0.718 | 0.21 / 0.23 |
| 38 | new | 0.34 | UZL <= 20 k0 x 2 perc x 1.3 conduit <= 1 | 0.502 | 0.461 | 1.03 (0.88, 1.21) | 1.6 / 2.5 / 1.7 | 0.727 / 0.717 | 0.775 / 0.762 | 0.17 / 0.18 |
| 39 | new | 0.34 | UZL <= 20 k0 x 3 perc x 1.6 conduit <= 1 | 0.494 | 0.483 | 0.98 (0.82, 1.11) | 1.8 / 2.3 / 1.6 | 0.747 / 0.743 | 0.786 / 0.771 | 0.16 / 0.17 |
| 40 | new | 0.34 | UZL <= 20 k0 x 3 perc x 2 conduit <= 1 | 0.483 | 0.508 | 0.95 (0.81, 1.07) | 1.8 / 3.8 / 1.7 | 0.734 / 0.734 | 0.772 / 0.768 | 0.14 / 0.15 |
| 41 | new | 0.34 | UZL <= 20 k0 x 3 perc x 1.6 | 0.489 | 0.499 | 0.96 (0.77, 1.09) | 2.2 / 2.5 / 1.6 | 0.748 / 0.737 | 0.793 / 0.773 | 0.15 / 0.15 |
| 42 | new | 0.34 | UZL <= 20 k0 x 3 perc x 1.6 conduit <= 1 infcap x 0.7 | 0.489 | 0.473 | 1.00 (0.82, 1.14) | 1.8 / 2.0 / 1.7 | 0.745 / 0.740 | 0.785 / 0.773 | 0.17 / 0.17 |
| 43 | new | 0.34 | UZL <= 20 k0 x 3 perc x 1.6 conduit <= 1 ddf x 0.9 | 0.502 | 0.480 | 0.97 (0.82, 1.09) | 1.7 / 2.3 / 1.6 | 0.743 / 0.744 | 0.786 / 0.771 | 0.17 / 0.17 |
| 44 | new | 0.34 | UZL <= 20 k0 x 3 perc x 1.6 conduit <= 1 k1 x 0.7 | 0.491 | 0.481 | 1.00 (0.84, 1.16) | 1.8 / 2.3 / 1.6 | 0.747 / 0.734 | 0.783 / 0.763 | 0.18 / 0.17 |
| 45 | new | 0.34 | UZL <= 20 k0 x 3 perc x 1.6 conduit <= 1 wet 5 | 0.500 | 0.476 | 0.99 (0.82, 1.13) | 1.9 / 2.3 / 1.7 | 0.752 / 0.739 | 0.791 / 0.783 | 0.17 / 0.17 |
| 46 | new | 0.34 | UZL <= 12 k0 x 4 perc x 1.6 conduit <= 1 | 0.489 | 0.485 | 0.98 (0.81, 1.10) | 1.9 / 2.4 / 1.6 | 0.740 / 0.737 | 0.782 / 0.768 | 0.17 / 0.18 |
| 47 | new | 0.34 | perc x 1.6 conduit <= 1 | 0.464 | 0.508 | 0.96 (0.85, 1.04) | 1.7 / 3.4 / 2.0 | 0.765 / 0.766 | 0.790 / 0.788 | 0.15 / 0.16 |
| 48 | new | 0.34 | UZL <= 20 k0 x 3 perc x 1.6 conduit <= 1 wet 5 ddf x 0.9 | 0.500 | 0.477 | 0.98 (0.82, 1.11) | 1.9 / 2.3 / 1.6 | 0.751 / 0.739 | 0.790 / 0.790 | 0.17 / 0.18 |
| 49 | new | 0.34 | UZL <= 20 k0 x 3 perc x 1.6 conduit <= 1 wet 5 ddf x 0.9 infcap x 0.8 | 0.496 | 0.479 | 0.99 (0.83, 1.12) | 2.0 / 2.1 / 1.7 | 0.750 / 0.734 | 0.790 / 0.792 | 0.18 / 0.18 |
| 50 | new | 0.34 | UZL <= 20 k0 x 2 perc x 1.6 conduit <= 1 wet 5 ddf x 0.9 | 0.502 | 0.460 | 1.02 (0.87, 1.19) | 1.7 / 2.5 / 1.8 | 0.752 / 0.734 | 0.790 / 0.795 | 0.17 / 0.18 |
| 51 | new | 0.34 | UZL <= 20 k0 x 2 perc x 1.4 conduit <= 1 wet 5 ddf x 0.8 | 0.504 | 0.467 | 1.02 (0.88, 1.20) | 1.7 / 2.5 / 1.8 | 0.726 / 0.724 | 0.780 / 0.778 | 0.18 / 0.18 |
| 52 | new | 0.34 | UZL <= 15 k0 x 3 perc x 1.4 conduit <= 1 wet 5 ddf x 0.9 | 0.500 | 0.475 | 1.01 (0.86, 1.14) | 1.9 / 2.3 / 1.7 | 0.730 / 0.729 | 0.782 / 0.767 | 0.18 / 0.17 |
| 53 | new | 0.5 | UZL <= 20 k0 x 3 perc x 1.6 conduit <= 1 wet 5 ddf x 0.9 | 0.504 | 0.476 | 0.98 (0.85, 1.12) | 1.9 / 2.3 / 1.7 | 0.752 / 0.735 | 0.791 / 0.791 | 0.17 / 0.17 |
| 54 | new | 0.34 | UZL <= 20 k0 x 2 perc x 1.6 conduit <= 1 ddf x 0.9 | 0.500 | 0.459 | 1.01 (0.87, 1.18) | 1.5 / 2.4 / 1.7 | 0.749 / 0.739 | 0.785 / 0.778 | 0.17 / 0.17 |
| 55 | new | 0.34 | UZL <= 20 k0 x 2 perc x 1.6 conduit <= 1 | 0.496 | 0.464 | 1.02 (0.87, 1.19) | 1.6 / 2.5 / 1.7 | 0.746 / 0.734 | 0.784 / 0.778 | 0.16 / 0.17 |
| 56 | new | 0.34 | UZL <= 20 k0 x 2 perc x 1.6 conduit <= 1 wet 5 | 0.500 | 0.458 | 1.02 (0.87, 1.20) | 1.8 / 2.6 / 1.7 | 0.750 / 0.730 | 0.791 / 0.789 | 0.17 / 0.17 |

57 rows, main included: 56 forms. Rows from about 0.49 on differ by less than their error.

**Frozen for the test: number 54** (`b7_a`): corrected rain, exponent 0.34, upper threshold at most 20 mm, k0 x 2, percolation x 1.6, conduits at most 1 day, degree-day factor x 0.9. Of the forms
that meet every limit on the development gauges it has the fewest false alarms among those that leave the soil routine as it is. Its hit rate there is
0.500, the limit itself, after a choice among 56: resampling gives about an even chance of passing criterion 1, less if the choice has fitted noise.

## 8. Test on the held-out gauges (once, 103 gauges, 655 floods)

| No. | Criterion | Limit | Main | Form 54 | Result |
|---|---|---|---|---|---|
| 1 | hit rate | >= 0.50 | 0.431 | 0.533 | holds |
| 2 | false alarm ratio | <= 0.50 | 0.546 | 0.441 | holds |
| 3a | mean annual maximum, sim/obs, median | 0.90 to 1.10 | 0.92 | 1.03 | holds |
| 3b | quartiles | 0.75 to 1.25 | 0.80, 1.08 | 0.88, 1.16 | holds |
| 4 | factor of the return period, 2002 / 2005 / 2013 | <= 3 each | 2.0 / 1.2 / 2.1 | 1.5 / 1.1 / 1.7 | holds |
| 5a | median KGE, 1963-1992 | >= main - 0.01 | 0.8033 | 0.7917 (-0.0115) | **fails** by 0.0015 |
| 5a | median KGE, 1993-2023 | >= main - 0.01 | 0.7733 | 0.7717 (-0.0016) | holds |
| 5b | median KGE of the logarithms, both periods | >= main - 0.02 | 0.824 / 0.805 | 0.838 / 0.835 | holds |
| 5c | median error of Q95, both periods | <= main + 0.02 | 0.151 / 0.164 | 0.150 / 0.163 | holds |
| 6 | 1 and 2 not worse than main, one better | | | both better | holds |

**The form fails the test.** All criteria had to hold; the game stays as it is. The limit is not moved and no second form was scored on these gauges, which
are spent for this question.

What follows was computed after the test, describes it and decides nothing.

- Years without a flood named in the task: hit rate 0.373 to 0.490, false alarms 0.585 to 0.456 (520 floods).
- By year, hit rate of main and form 54: 1999 0.50 and 0.38 (8 floods), 2002 0.67 and 0.73, 2005 0.35 and 0.35 (20), 2013 0.89 and 0.95, 2021 0.00 and 0.20 (5
  floods). **2005 and 2021 stay largely missed.**
- KGE of 1963 to 1992, 86 gauges: better at 56 % of them, median of the changes +0.005, mean -0.004; correlation 0.851 to 0.853, standard deviation 1.04 to 1.06 of the
  record. Below 1,200 m the median rises (0.58 to 0.66 at 7 gauges, 0.76 to 0.78 at 34), above it falls (0.833 to 0.827 at 45). The resampling error of the change of the median is
  0.011, as large as the limit: the criterion could not tell a loss of 0.01 from none.
- A likely reason, not tested: the sets and precipitation factors of main were fitted to these gauges in just these years, on the old rain.

**What would decide.** (1) A new test on gauges without a part in this round: eHYD gauges with fewer than 25 years, Bavarian gauges, or the years after
2023 once the forcing reaches them, with a limit on the KGE wider than its resampling error, written down before. (2) A new
choice of the sets and precipitation factors on the corrected rain (step `sets`, 53 country runs and the rounds, 1 to 2 hours on three threads), which needs (1) as
well, because it sees every gauge. (3) The owner can decide to adopt form 54 in spite of the miss; that is a decision, not a passed test.

**What is in the repository.** `pipeline/rain_from_gauges.py` (no step calls it), `country run --local-store-exponent` (default 0: a run equals main's bit for
bit) and `country run --unit-days-out`. An adoption would still need the exponent in the game package, the rule for the parameter sets in the
pipeline, a new fit of the weather generator, the effects on low flows, hydropower, sediment, the water fund and the campaigns, and a rule for old saves. None of
these was measured, because the test failed before.

# Round 2

Branch `game/flood-peaks-2` from main 41dd2d90 (2026-12-28). Sections 9 to 11 were committed before any fit of this round and before any model
output at the new gauges was read. The 103 held-out gauges of round 1 are spent: all 180 gauges of round 1 are now development gauges.

## 9. New unseen test set

**Where it comes from.** The country validation places a gauge on the outlet of a unit and drops it when the two areas differ by more than 20 %. 151 gauges of
eHYD with 100 km2 or more were dropped for that reason, most of them with 40 to 63 years of record, and gauges below 100 km2 were never read. No calibration, choice of
sets, factor or test has used them. The flow inside a unit follows from the outflows of the units: the units that drain through the gauge, plus the
gauge's share (by area) of what its own unit adds. At 172 of the 180 development gauges this gives the scores of the unit outlets (hit rate 0.427 against
0.429, ratio of the maxima 0.91 and 0.91, median KGE 0.785 / 0.763 against 0.767 / 0.758).

**Rules**, set from static data, the record and the rain of main. In the set are gauges with 100 km2 or more and 25 complete years in 1961 to 2023 (as in
round 1) whose river lies on the grid with their area within 10 %. Out are: gauges that `country.toml` excludes or skips (15), gauges of donor
catchments (2), gauges that share more than 80 % of their catchment with a spent gauge (2) or with a longer record of the set, headwater gauges with less than a quarter
of their unit, and gauges whose recorded runoff differs by more than a factor of 1.6 from a regression on rain and height fitted to the spent gauges
(water passes beside them or is led in; 9 with 100 km2 or more).

| Set | Gauges | River systems | Floods above HQ10 | Used for |
|---|---|---|---|---|
| **Test set**, 100 km2 or more | 93 (4,951 gauge-years) | 51, of which 21 have no spent gauge | 591 in 180 storms; 159 above HQ30, 38 above HQ100 | criteria 1 to 4, 5b, 5c, 6 |
| **Small gauges**, 50 to 100 km2, same rules | 87 | 48 (73 with the test set) | not counted in | criterion 5a only, with the test set |

Test set by size: 40 gauges below 150 km2, 50 to 1,000 km2, 3 above; by mean height 31 below 600 m, 29 to 1,200 m, 33 above. 41 share less than a tenth of their catchment
with a spent gauge, 34 up to half, 18 up to 80 %. Recorded floods 1999 15, 2002 51, 2005 21, 2013 31, 2021 8.

- **What is not independent.** The storms are those of round 1, seen at other gauges, and part of the gauges lie on rivers with a spent gauge. The test asks
  whether the model finds floods at unmeasured places, not in unseen years.
- **It is harder than the test of round 1.** Half of its gauges are smaller than 200 km2, where the hit rate of main was 0.31 on the development gauges of round
  1 (0.43 over all). Criteria 1 and 2 keep their limits all the same.
- **Not used.** Bavarian gauges (GKD): the licence is CC BY 4.0, but `https://www.gkd.bayern.de/robots.txt` (April 2026) disallows `/de/downloadcenter/enqueue_download` and
  `/de/downloadcenter/download`, the only way to the full records (read 2026-12-28). The Bavarian records already on disk came through that path, so they stay out of the test as
  well. Years after 2023: the forcing ends in 2023, and the gain would be one great storm (September 2024). They are left for a later round, with the gauges below 50 km2.
- Source of all records: eHYD, bundle `owf` (`https://ehyd.gv.at/services/AreaSelection/download?cat=owf&reg=10`), CC BY 4.0, as in round 1; no `robots.txt` (404). Nothing of it is committed.

Test set (HZB): 200048 200212 200261 201251 201335 201558 201566 201574 201624 201848 201921 201939 202036 203224 203265 203364 203455 203463 203554 203711 203760 203828 204057 204610 204719 204875 204925 205013 205054 205179 205393 205419 205518 205658 205740 205799 205823 205898 206169 206326 206383 206573 206581 207613 207696 207738 207795 207803 207811 208017 208579 208702 209338 209551 209734 209759 210039 210062 210237 210252 210328 210815 210856 211193 211268 211276 211441 211458 211474 211508 211649 211698 211706 211730 211797 211854 212027 212043 212183 212431 212522 212613 212928 213025 213116 213124 213181 213199 213256 213405 213454 213538 215640.

Small gauges (HZB): 200105 200204 200311 200378 200451 200501 200592 201053 201152 201582 201640 201657 201665 201897 202101 202218 202226 203034 203083 203133 203315 203547 203810 203851 203919 204008 204545 204586 204701 204735 204784 204834 204974 205377 205401 205534 205732 205815 205856 205948 205997 206656 206763 206805 206813 206854 207746 207860 207951 207977 208108 208272 208694 208736 208819 209197 209247 209445 209478 209486 209510 209536 209569 210203 210245 210484 210625 210880 210955 210963 211383 211391 211631 211664 211813 211862 211888 211896 211953 212076 212217 212381 212704 213207 213314 213330 230300.

## 10. Criteria of round 2

Criteria 1 to 4, 5b, 5c and 6 are those of section 4, word for word, on the test set. "Main" is the model of main 41dd2d90.

**5a, new margin.** In both periods the median KGE of the test set and the small gauges together (147 gauges in 1963 to 1992, 180 in 1993 to 2023, each with 3,650 days or more) must be
at least that of main **- 0.019**.

The margin comes from a dry run on the development gauges below 2,000 km2 (141 gauges, 55 systems): 6,000 sets of the planned size, drawn by river system, for forms of
round 1 against main. "Equal" shifts the changes so that their mean is zero, "worse" lowers one of the two periods by 0.03.

| Form of round 1 | Resampling error, 1963-92 / 1993-2023 | Equal form passes both periods | Form worse by 0.03 fails, first / second period |
|---|---|---|---|
| 54 (`b7_a`) | 0.009 / 0.013 | 0.91 | 0.91 / 0.83 |
| 47 (`b5_e`) | 0.008 / 0.011 | 0.96 | 0.92 / 0.87 |
| 50 (`b6_b`) | 0.008 / 0.012 | 0.94 | 0.92 / 0.84 |
| 40 (`b4_c`) | 0.012 / 0.013 | 0.89 | 0.82 / 0.83 |
| 7 (`oi_nl`) | 0.008 / 0.014 | 0.93 | 0.93 / 0.72 |
| 27 (`b3_b`) | 0.015 / 0.020 | 0.74 | 0.81 / 0.73 |

- With the test set alone (93 gauges) no margin reaches both 90 % and 80 % (form 54: a margin of 0.0265 for the first, which leaves 0.54 for the second). This is why the small gauges
  join for this criterion. With them the aim is met for forms near number 54, not for every form: a form that changes single gauges as much as number 27 has less power.
- The dry run has no gauges below 100 km2. If the small gauges scatter more, the power is lower than stated.
- A paired statistic (median of the changes per gauge) would have more power, but it asks something else than criterion 5a, so it is reported and does not
  decide. The limit of round 1 (main - 0.01, on the 93 gauges) is reported too and does not decide.

## 11. Rules of round 2

- Choices use the 180 development gauges. A form with sets or factors fitted again is compared by its scores at gauges left out of the fit (five folds by
  river system), because a fit sees its own gauges.
- The rule is countrywide. The step `sets` gives each unit a set and a factor from the gauges around it in 1963 to 1992, as in main; nothing else
  is set per gauge, and nothing per event. It sees none of the gauges of section 9.
- One form is frozen by a commit. The test runs once after it: one call prints main and the frozen form at the new gauges. **The protocol does not change after the
  freeze**, and no second form is scored on these gauges.
- All criteria must hold. If one fails, the game stays as it is.

## 12. Diagnosis of round 2 (all 180 gauges of round 1)

Of 1,123 recorded floods above HQ10 form 54 finds 52 %. The misses by their largest cause:

| Cause | Misses | Meaning |
|---|---|---|
| Rain and melt of the units | 250 | the input of the days before the flood has a return period far below that of the flow |
| Generation of runoff | 168 | the input is as rare as the flood, the runoff is not |
| Near the limit | 114 | the simulated peak lies just below the model's HQ10 |
| Routing | 8 | the runoff is rare enough, the flow is not |

- **2005.** August 2005 is found (hit rate 0.83, 29 floods). The low rate of the year comes from July 2005 (18 floods, hit rate 0.06): showers on wet ground. The flood took 32 % of the water in
  the record and 19 % in the model.
- **2021** (20 floods, hit rate 0.15 to 0.35): most lie in the Hohe Tauern, Zillertal, Salzach and Isel catchments above 1,500 m. The volume is right (ratio 1.02), the peak is not (0.70). The
  rain has a median return period of 9 years, the recorded flow of 32 years, so rain and generation both fall short.
- **Short storms** (121 floods, hit rate 0.29): of 86 misses 42 come from generation, 26 from the input, 15 lie near the limit and 3 come from routing. The day has only 70 % of the rain of the storm on its
  wettest date, and the peak is 59 % of the record. **Hours inside the day are not the limit**: other draws of the hourly pattern (three seeds) move the hit rate by 0.007 at most. What
  is missing is the areal rain of a shower between the stations, and quick runoff from a part of the unit.
- **High catchments.** One mean temperature per unit makes a unit of 10 km all rain or all snow within a narrow range, although its relief spans 1,000 m and more. A wider change from snow to
  rain (section 13) raises the hit rate at the high gauges.
- **Room that is left.** A regression (gradient boosting, river systems left out) on the rain, melt, runoff and flow of the model reaches a hit rate of 0.56 and a false alarm ratio of 0.40, on rain and
  melt alone 0.53 and 0.43. With this rain no form can be expected far above 0.56 over all gauges.

## 13. Forms of round 2 and the frozen form

**Refit.** For each rule the 53 parameter sets ran over the country with the corrected rain; the step `sets` then chose a set per unit and the step for the precipitation factors fitted a
factor per unit, both as in main, on 1963 to 1992. Column "left out" scores every gauge by a fit that did not see its river system (five folds); column "fit" by the fit on all gauges.
KGE is the median in 1963-1992 / 1993-2023.

| No. | Rule for all sets | Hit / false, left out | KGE, left out | Hit / false, fit | KGE, fit |
|---|---|---|---|---|---|
| 0 | main (old rain) | 0.406 / 0.577 | 0.719 / 0.684 | 0.424 / 0.557 | 0.768 / 0.755 |
| 54 | round 1, sets and factors of main's rain | 0.515 / 0.460 | 0.726 / 0.716 | 0.519 / 0.448 | 0.775 / 0.765 |
| 57 | A: number 54, fitted again | 0.517 / 0.457 | 0.747 / 0.731 | 0.520 / 0.455 | 0.783 / 0.781 |
| 58 | A, floods in the choice (weight 1.5) | 0.524 / 0.462 | 0.740 / 0.722 | - | - |
| 59 | B: perc x 1.6, conduit <= 1 | 0.492 / 0.479 | 0.735 / 0.734 | 0.474 / 0.500 | 0.790 / 0.770 |
| 60 | A and B, both offered to every unit | 0.503 / 0.470 | 0.739 / 0.732 | - | - |
| 61 | C: A, t_snow - 2.5, t_rain + 2.5 | 0.539 / 0.438 | 0.741 / 0.719 | 0.536 / 0.443 | 0.787 / 0.785 |
| 62 | D: C, UZL <= 10, ddf x 0.75 | 0.544 / 0.453 | 0.757 / 0.737 | 0.545 / 0.441 | 0.793 / 0.776 |
| **63** | **E: D, k0 x 2.6, t_snow - 3, t_rain + 3, satshare 0.25** | **0.551 / 0.443** | **0.757 / 0.729** | **0.551 / 0.426** | **0.795 / 0.776** |
| 64 | E, floods in the choice (weight 1.5) | 0.549 / 0.443 | 0.762 / 0.745 | 0.573 / 0.417 | 0.794 / 0.773 |
| 65 | C's rule on A's fit, rain interpolated with 15 km and 0.05 | - | - | 0.535 / 0.454 | - |

(Factors in ddf refer to the calibrated sets.) The refit brings the KGE back that round 1 lost, also at gauges it did not see. Rule E was put together from the single changes below; number 64 gains only
at the gauges of its fit, so it was not taken.

Single changes without a new choice of sets, on the fit of number 57 (hit 0.520, false 0.455, below 250 km2 0.458 / 0.504):

| No. | Change | Hit | False | Below 250 km2, hit / false | Maxima median (quartiles) | 2002 / 2005 / 2013 | KGE | KGE log | Q95 |
|---|---|---|---|---|---|---|---|---|---|
| 66 | t_snow -1.5 t_rain +1.5 | 0.528 | 0.455 | 0.481 / 0.502 | 1.00 (0.87, 1.13) | 1.5 / 1.9 / 1.7 | 0.788 / 0.791 | 0.823 / 0.816 | 0.14 / 0.17 |
| 67 | infcap x 0.6 | 0.513 | 0.473 | 0.462 / 0.526 | 1.04 (0.91, 1.20) | 1.5 / 1.5 / 1.7 | 0.781 / 0.766 | 0.818 / 0.818 | 0.15 / 0.16 |
| 68 | beta x 0.7 | 0.518 | 0.466 | 0.462 / 0.516 | 1.00 (0.86, 1.13) | 1.6 / 3.0 / 1.8 | 0.786 / 0.777 | 0.827 / 0.822 | 0.14 / 0.16 |
| 69 | beta x 1.4 | 0.519 | 0.457 | 0.458 / 0.510 | 1.03 (0.90, 1.16) | 1.5 / 2.2 / 1.7 | 0.788 / 0.768 | 0.811 / 0.804 | 0.18 / 0.17 |
| 70 | fc x 0.8 | 0.526 | 0.454 | 0.481 / 0.504 | 1.05 (0.92, 1.20) | 1.4 / 3.1 / 1.7 | 0.785 / 0.762 | 0.818 / 0.819 | 0.14 / 0.14 |
| 71 | fc x 1.25 | 0.516 | 0.461 | 0.447 / 0.527 | 0.96 (0.84, 1.09) | 1.6 / 2.0 / 1.7 | 0.784 / 0.782 | 0.823 / 0.819 | 0.15 / 0.18 |
| 72 | k0 x 0.75 | 0.519 | 0.458 | 0.455 / 0.504 | 1.05 (0.92, 1.21) | 1.4 / 1.8 / 1.7 | 0.776 / 0.773 | 0.819 / 0.818 | 0.15 / 0.16 |
| 73 | k0 x 1.5 | 0.516 | 0.458 | 0.458 / 0.510 | 0.96 (0.83, 1.06) | 1.6 / 2.2 / 1.7 | 0.791 / 0.787 | 0.821 / 0.817 | 0.14 / 0.16 |
| 74 | UZL <= 10 | 0.517 | 0.455 | 0.477 / 0.485 | 1.05 (0.92, 1.19) | 1.5 / 1.9 / 1.7 | 0.783 / 0.753 | 0.817 / 0.813 | 0.14 / 0.16 |
| 75 | k1 x 0.7 | 0.516 | 0.459 | 0.462 / 0.508 | 1.03 (0.90, 1.17) | 1.5 / 1.9 / 1.7 | 0.783 / 0.772 | 0.821 / 0.819 | 0.14 / 0.16 |
| 76 | k1 x 1.4 | 0.519 | 0.455 | 0.455 / 0.510 | 0.99 (0.86, 1.13) | 1.5 / 2.1 / 1.7 | 0.786 / 0.785 | 0.818 / 0.817 | 0.14 / 0.17 |
| 77 | perc x 0.8 | 0.516 | 0.461 | 0.451 / 0.508 | 1.04 (0.90, 1.18) | 1.5 / 2.0 / 1.7 | 0.785 / 0.763 | 0.814 / 0.805 | 0.15 / 0.16 |
| 78 | perc x 1.3 | 0.518 | 0.461 | 0.458 / 0.514 | 0.98 (0.86, 1.10) | 1.5 / 2.0 / 1.7 | 0.789 / 0.786 | 0.806 / 0.812 | 0.14 / 0.18 |
| 79 | exponent 0.5 | 0.521 | 0.456 | 0.455 / 0.504 | 1.02 (0.90, 1.17) | 1.5 / 2.0 / 1.6 | 0.787 / 0.778 | 0.819 / 0.819 | 0.14 / 0.16 |
| 80 | conduit share x 0.7 | 0.521 | 0.456 | 0.462 / 0.506 | 0.98 (0.82, 1.12) | 1.5 / 2.1 / 1.7 | 0.770 / 0.777 | 0.803 / 0.789 | 0.15 / 0.19 |
| 81 | conduit share x 1.3 | 0.518 | 0.454 | 0.462 / 0.502 | 1.06 (0.92, 1.17) | 1.5 / 1.9 / 1.7 | 0.759 / 0.754 | 0.788 / 0.772 | 0.19 / 0.20 |
| 82 | ddf x 0.85 | 0.523 | 0.458 | 0.470 / 0.500 | 1.00 (0.88, 1.14) | 1.5 / 1.9 / 1.7 | 0.785 / 0.783 | 0.820 / 0.824 | 0.14 / 0.16 |
| 83 | t_melt +0.7 | 0.515 | 0.462 | 0.458 / 0.508 | 1.01 (0.89, 1.16) | 1.5 / 2.0 / 1.7 | 0.782 / 0.775 | 0.812 / 0.820 | 0.15 / 0.15 |
| 84 | t_snow -2.5 t_rain +2.5 | 0.532 | 0.455 | 0.485 / 0.504 | 0.99 (0.85, 1.11) | 1.5 / 1.9 / 1.6 | 0.794 / 0.792 | 0.818 / 0.813 | 0.14 / 0.17 |
| 85 | t_snow -3.5 t_rain +3.5 | 0.537 | 0.449 | 0.473 / 0.504 | 0.98 (0.85, 1.10) | 1.6 / 1.9 / 1.6 | 0.793 / 0.790 | 0.817 / 0.811 | 0.14 / 0.18 |
| 86 | t_snow -3.0 t_rain +2.0 | 0.536 | 0.450 | 0.489 / 0.490 | 0.98 (0.85, 1.11) | 1.5 / 1.9 / 1.7 | 0.789 / 0.785 | 0.818 / 0.803 | 0.14 / 0.19 |
| 87 | t_snow -2.0 t_rain +3.0 | 0.534 | 0.456 | 0.466 / 0.525 | 0.99 (0.86, 1.11) | 1.6 / 1.9 / 1.6 | 0.788 / 0.790 | 0.824 / 0.821 | 0.14 / 0.16 |
| 88 | t_snow -2.5 t_rain +2.5 fc x 0.8 k0 x 1.5 | 0.532 | 0.463 | 0.477 / 0.516 | 0.98 (0.83, 1.08) | 1.5 / 3.3 / 1.7 | 0.791 / 0.781 | 0.820 / 0.810 | 0.13 / 0.15 |
| 89 | t_snow -2.5 t_rain +2.5 UZL <= 12 k0 x 1.5 | 0.531 | 0.450 | 0.481 / 0.498 | 0.96 (0.83, 1.07) | 1.5 / 2.0 / 1.7 | 0.790 / 0.787 | 0.822 / 0.815 | 0.14 / 0.16 |
| 90 | t_snow -2.5 t_rain +2.5 k0 x 1.5 | 0.525 | 0.462 | 0.462 / 0.518 | 0.94 (0.80, 1.03) | 1.6 / 2.1 / 1.7 | 0.794 / 0.793 | 0.819 / 0.812 | 0.14 / 0.17 |
| 91 | t_snow -2.5 t_rain +2.5 topsoil x 0.7 | 0.533 | 0.455 | 0.481 / 0.508 | 0.99 (0.85, 1.11) | 1.5 / 2.1 / 1.7 | 0.794 / 0.789 | 0.820 / 0.812 | 0.15 / 0.17 |
| 92 | t_snow -2.5 t_rain +2.5 topsoil x 1.4 | 0.535 | 0.454 | 0.489 / 0.504 | 0.98 (0.86, 1.11) | 1.5 / 2.8 / 1.8 | 0.793 / 0.788 | 0.819 / 0.815 | 0.14 / 0.17 |
| 93 | t_snow -2.5 t_rain +2.5 UZL <= 10 ddf x 0.9 | 0.534 | 0.445 | 0.500 / 0.463 | 1.02 (0.90, 1.16) | 1.4 / 1.8 / 1.7 | 0.793 / 0.774 | 0.824 / 0.819 | 0.14 / 0.16 |
| 94 | t_snow -2.5 t_rain +2.5 infcap x 1.5 | 0.535 | 0.456 | 0.477 / 0.514 | 0.97 (0.85, 1.10) | 1.6 / 2.5 / 1.7 | 0.793 / 0.790 | 0.818 / 0.813 | 0.14 / 0.17 |
| 95 | t_snow -2.5 t_rain +2.5 velocity x 1.6 | 0.534 | 0.453 | 0.473 / 0.510 | 0.99 (0.87, 1.13) | 1.5 / 1.9 / 1.7 | 0.792 / 0.791 | 0.819 / 0.813 | 0.14 / 0.17 |
| 96 | t_snow -2.5 t_rain +2.5 UZL <= 5 k0 x 1.3 | 0.533 | 0.453 | 0.496 / 0.488 | 1.01 (0.87, 1.15) | 1.5 / 1.9 / 1.6 | 0.791 / 0.767 | 0.818 / 0.810 | 0.15 / 0.16 |
| 97 | t_snow -2.5 t_rain +2.5 ddf x 0.8 | 0.538 | 0.450 | 0.496 / 0.482 | 0.97 (0.85, 1.10) | 1.5 / 1.8 / 1.7 | 0.791 / 0.795 | 0.820 / 0.821 | 0.14 / 0.16 |
| 98 | t_snow -2.5 t_rain +2.5 uptake x 0.8 | 0.533 | 0.451 | 0.489 / 0.508 | 0.97 (0.84, 1.08) | 1.6 / 1.9 / 1.7 | 0.792 / 0.789 | 0.815 / 0.790 | 0.19 / 0.20 |
| 99 | t_snow -2.5 t_rain +2.5 | --hourly-seed 2 exponent 0.34 | 0.536 | 0.451 | 0.473 / 0.527 | 0.99 (0.86, 1.12) | 1.5 / 2.7 / 1.8 | 0.794 / 0.785 | 0.819 / 0.812 | 0.14 / 0.17 |
| 100 | t_snow -2.5 t_rain +2.5 | --hourly-seed 3 exponent 0.34 | 0.539 | 0.447 | 0.496 / 0.502 | 0.99 (0.86, 1.11) | 1.5 / 2.4 / 1.7 | 0.794 / 0.788 | 0.819 / 0.813 | 0.14 / 0.17 |
| 101 | t_snow -2.5 t_rain +2.5 | --hourly-seed 4 exponent 0.34 | 0.532 | 0.459 | 0.473 / 0.514 | 0.98 (0.85, 1.12) | 1.5 / 2.5 / 1.8 | 0.792 / 0.790 | 0.819 / 0.813 | 0.14 / 0.17 |
| 102 | t_snow -2.5 t_rain +2.5 UZL <= 10 ddf x 0.83 | 0.540 | 0.445 | 0.508 / 0.476 | 1.02 (0.90, 1.16) | 1.4 / 1.8 / 1.7 | 0.792 / 0.777 | 0.821 / 0.820 | 0.14 / 0.16 |
| 103 | t_snow -3.5 t_rain +3.5 UZL <= 10 ddf x 0.83 | 0.544 | 0.442 | 0.492 / 0.478 | 1.01 (0.89, 1.15) | 1.4 / 1.7 / 1.7 | 0.792 / 0.782 | 0.822 / 0.820 | 0.14 / 0.17 |
| 104 | t_snow -2.5 t_rain +2.5 UZL <= 10 ddf x 0.83 k0 x 1.3 perc x 1.2 | 0.539 | 0.452 | 0.500 / 0.484 | 0.96 (0.84, 1.08) | 1.5 / 1.8 / 1.7 | 0.792 / 0.789 | 0.813 / 0.808 | 0.14 / 0.18 |

On the fit of number 62 (0.545, 0.441, 0.492 / 0.467):

| No. | Change | Hit | False | Below 250 km2, hit / false | Maxima median (quartiles) | 2002 / 2005 / 2013 | KGE | KGE log | Q95 |
|---|---|---|---|---|---|---|---|---|---|
| 105 | satshare 0.25 | 0.555 | 0.437 | 0.500 / 0.486 | 1.07 (0.93, 1.23) | 1.4 / 2.2 / 1.7 | 0.787 / 0.759 | 0.816 / 0.819 | 0.16 / 0.15 |
| 106 | satshare 0.35 | 0.556 | 0.435 | 0.504 / 0.491 | 1.10 (0.96, 1.31) | 1.4 / 2.2 / 1.6 | 0.780 / 0.744 | 0.802 / 0.800 | 0.19 / 0.16 |
| 107 | satshare 0.25 k0 x 1.5 | 0.551 | 0.434 | 0.504 / 0.479 | 1.01 (0.87, 1.15) | 1.5 / 2.6 / 1.8 | 0.796 / 0.780 | 0.818 / 0.818 | 0.17 / 0.15 |
| 108 | satshare 0.3 k0 x 2 | 0.547 | 0.435 | 0.489 / 0.488 | 1.01 (0.86, 1.15) | 1.5 / 2.5 / 1.7 | 0.794 / 0.785 | 0.817 / 0.813 | 0.17 / 0.16 |
| 109 | UZL = 0 k0 x 1.6 | 0.536 | 0.440 | 0.481 / 0.484 | 0.99 (0.86, 1.10) | 1.4 / 2.6 / 1.7 | 0.794 / 0.767 | 0.805 / 0.811 | 0.15 / 0.13 |
| 110 | k1 x 0.6 | 0.542 | 0.443 | 0.504 / 0.470 | 1.05 (0.92, 1.20) | 1.4 / 2.2 / 1.6 | 0.786 / 0.767 | 0.820 / 0.816 | 0.15 / 0.14 |

On the fit of number 63 (0.551, 0.426, 0.515 / 0.451):

| No. | Change | Hit | False | Below 250 km2, hit / false | Maxima median (quartiles) | 2002 / 2005 / 2013 | KGE | KGE log | Q95 |
|---|---|---|---|---|---|---|---|---|---|
| 111 | UZL <= 6 | 0.552 | 0.425 | 0.515 / 0.447 | 1.03 (0.90, 1.17) | 1.4 / 2.2 / 1.6 | 0.792 / 0.767 | 0.816 / 0.804 | 0.16 / 0.15 |
| 112 | satshare 0.35 | 0.548 | 0.430 | 0.511 / 0.460 | 1.07 (0.93, 1.24) | 1.4 / 2.0 / 1.6 | 0.786 / 0.760 | 0.815 / 0.801 | 0.17 / 0.16 |
| 113 | t_snow -1 t_rain +1 | 0.555 | 0.425 | 0.500 / 0.463 | 1.01 (0.87, 1.13) | 1.5 / 2.1 / 1.8 | 0.794 / 0.778 | 0.823 / 0.801 | 0.16 / 0.16 |
| 114 | fc x 0.85 | 0.553 | 0.432 | 0.519 / 0.471 | 1.04 (0.93, 1.19) | 1.4 / 2.1 / 1.6 | 0.787 / 0.765 | 0.818 / 0.818 | 0.15 / 0.14 |
| 115 | k0 x 0.8 | 0.552 | 0.431 | 0.511 / 0.460 | 1.05 (0.92, 1.19) | 1.4 / 2.0 / 1.7 | 0.790 / 0.772 | 0.823 / 0.816 | 0.16 / 0.15 |
| 116 | velocity x 1.6 | 0.552 | 0.425 | 0.515 / 0.458 | 1.03 (0.90, 1.17) | 1.5 / 2.3 / 1.6 | 0.790 / 0.774 | 0.823 / 0.811 | 0.17 / 0.15 |

These are 60 forms in this round. Around number 63 every change stays within 0.005 of its hit rate: the parameters are on a plateau.

**Frozen for the test: number 63.** Corrected rain `oi25` and velocity exponent 0.34 as in round 1. For every parameter set of the country: upper threshold at most 10 mm, k0 x 2.6,
percolation x 1.6, conduits at most 1 day, degree-day factor x 0.75, `t_snow` 3 degrees lower, `t_rain` 3 degrees higher, share of saturation runoff 0.25. The set of the glacier layer (`oetztaler-ache-tumpen`) stays as
it is. Sets and precipitation factors are fitted again by the steps of main on 1963 to 1992. SHA-256 of the frozen files: choice of sets `c9abaf9a14a9ab61`, factors `aa98ed34b50b961b`,
parameter files in order of name `c430de75bf42392d`, forcing `b47148406b3d6611`, daily outflow of the units `723c022ea221ce74`; of the test script `582cc6af62bd4da7`, the test set `eb914857d27bbc06`, the
small gauges `3b7a376db7a80b18`.

On the development gauges number 63 meets every limit. **Expected at the test set:** weighted to the sizes and heights of the test gauges (known from the static table), its development hit rate is
0.49 to 0.50 and its false alarm ratio 0.46 to 0.48. The chance to pass criterion 1 is about 40 %, that of criterion 2 about 90 %.

## 14. Test on the unseen gauges (once, 93 gauges, 591 floods)

Freeze 937db859, then one call of the test script (2026-12-28). **Seven of nine criteria hold; the hit rate (1) and the low flow of 1993 to 2023 (5c) fail. The round fails, and the game stays as it is.**

| No. | Criterion | Limit | Main | Number 63 | Result |
|---|---|---|---|---|---|
| 1 | hit rate | >= 0.50 | 0.379 | 0.475 | **fails** (-0.025) |
| 2 | false alarm ratio | <= 0.50 | 0.611 | 0.483 | holds |
| 3a | ratio of the mean annual maximum, median | 0.90 to 1.10 | 0.897 | 0.944 | holds |
| 3b | the same, quartiles | 0.75 to 1.25 | 0.715, 1.037 | 0.780, 1.152 | holds |
| 4 | factor of the return period, 2002 / 2005 / 2013 | <= 3 each | 1.86 / 7.05 / 2.16 | 1.70 / 2.87 / 1.73 | holds |
| 5a | median KGE, 1963-1992 (147 gauges) | >= main - 0.019 | 0.6016 | 0.6323 | holds (+0.031) |
| 5a | median KGE, 1993-2023 (180 gauges) | >= main - 0.019 | 0.6084 | 0.6467 | holds (+0.038) |
| 5b | median KGE of the logarithms, 1963-1992 | >= main - 0.02 | 0.624 | 0.685 | holds |
| 5b | the same, 1993-2023 | >= main - 0.02 | 0.628 | 0.651 | holds |
| 5c | median error of Q95, 1963-1992 | <= main + 0.02 | 0.301 | 0.298 | holds |
| 5c | the same, 1993-2023 | <= main + 0.02 | 0.270 | 0.360 | **fails** (+0.090) |
| 6 | 1 and 2 not worse than main, one better | | | both better | holds |

Reported, decides nothing: the limit of round 1 on the KGE (main - 0.01) would hold too, on the 93 gauges (0.663 to 0.684, 0.644 to 0.681) and on all 180. The median of the paired changes is
+0.023 and +0.020. Resampling error by river system: hit rate 0.026, false alarm ratio 0.025, gain in the hit rate 0.024 (the gain of 0.096 is four times that).

| Group | Gauges | Floods | Hit rate, main to 63 | False alarms, main to 63 |
|---|---|---|---|---|
| below 200 km2 | 59 | 377 | 0.36 to 0.46 | 0.62 to 0.50 |
| 200 km2 and more | 34 | 214 | 0.41 to 0.51 | 0.60 to 0.45 |
| mean height below 600 m | 31 | 184 | 0.46 to 0.52 | 0.54 to 0.48 |
| 600 to 1,200 m | 29 | 182 | 0.42 to 0.54 | 0.55 to 0.42 |
| above 1,200 m | 33 | 225 | 0.28 to 0.39 | 0.72 to 0.54 |

By year: 1999 0.47 to 0.33 (15 floods), 2002 0.73 to 0.84 (51), 2005 0.24 to 0.38 (21), 2013 0.74 to 0.84 (31), 2021 0.00 to 0.38 (8).

**After the test** (the gauges are spent now; none of this changes the result):

- **The rain probably sets the ceiling of the hit rate here.** A regression trained on the 180 development gauges and applied to the test gauges reaches 0.479 / 0.499 (hit / false) from rain and melt alone and
  0.496 / 0.459 with the flows of the model added. At these gauges a limit of 0.50 is about what this method can draw from the corrected rain; another method might find a little more.
- 11 % of the floods have a simulated peak between 0.9 and 1.0 times the model's HQ10, a tenth one below half of it.
- **Criterion 5c had no power on this set.** The resampling error of the difference is 0.059 against a margin of 0.02. The bias of the low flow fell (median ratio 0.90 to 1.00 in 1993 to 2023, 0.87 to
  0.95 before), the scatter grew: the median of the paired changes of the error is +0.021 (+0.014 before). The growth sits below 600 m (0.56 to 0.63) and below 200 km2 (0.35 to 0.42);
  at 200 km2 and more the error stays (0.18 to 0.19). So a small loss at small lowland gauges is likely, one of 0.09 is not shown. The protocol took this limit over from round 1 without a dry run; the dry
  run covered 5a only. That was a gap of the protocol.
- The median KGE at these gauges is 0.60 to 0.65 against 0.76 to 0.80 at the development gauges, for main as well: main's scores at its own gauges do not carry over to small unmeasured catchments.

**What a third round needs.**

1. **Better rain between the stations**, first of all. Candidates: hourly radar and station analyses of GeoSphere Austria for the recent years (licence, start year and `robots.txt` to be checked), and
   the hourly station rain of eHYD. They must cover storms of the test years. Without them more fitting of the model gains little: the regression says so.
2. **Snow and rain by height inside a unit** (bands of the snow store) instead of the widened ramp, for the high catchments; and quick runoff of a wet part of a unit for showers. Both are changes of structure.
3. **Low flow of small lowland catchments**: percolation x 1.6 acts everywhere; its effect below 600 m needs its own look.
4. **A new test set.** Left are gauges below 50 km2, years after 2023 (the forcing ends in 2023), and records of neighbours whose terms and `robots.txt` allow the fetch. All 273 gauges of
   100 km2 or more used so far, and the 87 small ones, are development data now. Every criterion needs its power computed beforehand, 5c as well as 5a.
5. Or a decision of the owner: number 63 beats main at gauges neither has seen (hits 0.38 to 0.48, false alarms 0.61 to 0.48, KGE +0.03), and misses the absolute limit of 0.50. To adopt it all the same is a
   decision, not a passed test.

**What is in the repository.** Nothing new runs: no step, switch or table was added, and the default results are those of main. The rule, its parameter values and the checksums stand in section 13. Not measured,
because the test failed before: effects on low-flow rules, hydropower, sediment, the water fund, irrigation, campaigns, references, scenario targets, play time, saves and the weather
generator.

# Round 3

Branch `game/flood-peaks-3` from main bc81e05d (2026-12-28). Sections 15 to 17 were committed before any fit of this round and before any model output at the new
gauges was read. All 360 gauges of rounds 1 and 2 (180, 93 and 87) are development gauges now. **Decided before the round:** number 63 is not adopted. Low flow is the
centre of the game, so this round guards it in its own right.

## 15. What is left to test on

| Source | What it offers | Taken |
|---|---|---|
| eHYD, gauges never used | 79 gauges of 15 km2 or more with 15 complete years or more, on the grid with their area within 10 %, runoff within a factor of 1.6 of the regression of section 9, not nested above 80 % with a used gauge. **Only 19 have 50 km2 or more** (45 floods); 60 have 15 to 50 km2, less than a unit of the model | yes |
| CHMI (Czech Republic), gauges of the Thaya basin, which is in the model | 30 gauges without a reservoir above them, 24 of 50 km2 or more. Daily discharge at `https://opendata.chmi.cz/hydrology/historical/data/daily/`, no `robots.txt` (404), CC BY 4.0 (terms of use of chmi.cz, read 2026-12-28) | yes, for low flow and KGE |
| Years after 2023 | the eHYD bundle ends on 2023-12-31 (same size on the server today) | no |
| Bavaria (GKD) | no path that its `robots.txt` allows (`docs/modules/country.md`) | no |
| Switzerland, Slovenia, South Tyrol | the model holds 127, 78 and 336 km2 of them (the Inn is cut at Martina, the Rhine at Bangs): one gauge at most, so no request was made | no |

**Unseen set: 109 gauges, 61 river systems, 494 floods above HQ10 (327 at the eHYD gauges, 167 at the Czech ones); 47 gauges lie below 600 m.** Periods with ten years or more: 63 gauges in 1963
to 1992, 108 in 1993 to 2023. The Czech units have no rain gauges in the correction and keep the scaled reanalysis, so they test the parameters only.

**Too few remain for the absolute criteria.** The gauges are small: number 63 finds 0.45 of the floods at 50 to 100 km2, main 0.36, and a regression on the rain found 0.48 at the harder set of round 2. A
hit rate of 0.50 at catchments of 15 to 50 km2 would measure the size of the units and not the form. So the absolute limits are tested on the 273 known gauges of 100 km2 or more, each scored by a fit
that did not see its river system, with a safety margin; the unseen set tests what the form gains over main and what it loses. The first part is not blind: the form is chosen with the same gauges. In round 2 this
way of scoring gave 0.49 for the mix of the test set and the test gave 0.475.

eHYD (HZB): 200154 200246 200287 200360 200428 201996 202127 202135 202275 202549 202622 202630 203042 203067 203596 203661 203844 203992 204685 204693 205047 205096 205229 205476 205583 205690 205765 205872 206003 206268 206292 206540 206664 206771 207704 207712 207720 207787 208066 208520 208769 208793 208868 208892 209130 209403 209460 209502 209593 209627 209817 209882 210542 210740 211623 211722 211805 211995 212068 212118 212225 212233 212837 213173 213389 213447 213520 213611 213769 213819 214254 214445 214536 214775 215020 230755 230896 230912 230938.

CHMI (DBC): 427500 431000 432000 441000 441500 442000 444000 445100 447000 447300 448500 450500 452000 452500 455100 455200 456000 456510 456600 459000 461000 463000 465000 465100 468000 470000 472000 476000 480000 483100.

## 16. Criteria of round 3

Terms. *Change* of a gauge: value of the form less value of main, limited to -0.5 and +0.5, mean of the two periods 1963-1992 and 1993-2023 that have 3,650 days, then the mean over the gauges. *Q95 error*: absolute
logarithm of simulated over observed Q95 (0.02 l/s/km2 added to both). *Summer error*: the same for the Q95 of June to September. *Low flow*: mean of the two errors. A paired mean replaces the difference of
two medians of round 2, whose resampling error (0.059) was three times its margin.

**A. Known gauges of 100 km2 or more, left out by river system (273 gauges, 1,714 floods)**

| No. | Criterion | Limit | Resampling error | A form at 0.50 / 0.50 passes |
|---|---|---|---|---|
| A1 | hit rate | >= 0.530 | 0.023 | 10 % (0.55 passes 81 %) |
| A2 | false alarm ratio | <= 0.475 | 0.019 | 10 % |
| A3 | ratio of the mean annual maximum: median; quartiles | 0.90 to 1.10; 0.75 to 1.25 | 0.027; 0.026 and 0.041 | at the limit 50 % |
| A4 | factor of the return period 2002, 2005, 2013 | <= 3 each | - | at the limit 50 % |

The limits of A1 and A2 lie 1.28 resampling errors inside 0.50, so a pass says with 90 % that the form finds half of the floods. This is stricter than the plain limit and makes up for the choice on the same gauges.
Number 63 has about 0.525 / 0.447 here: it would miss A1 as well.

**B. Unseen set, one run**

| No. | Criterion | Gauges | Limit | Power |
|---|---|---|---|---|
| B1 | hit rate less that of main | 79 eHYD | >= +0.05 | no gain passes 3 %, a gain of 0.10 97 % |
| B2 | false alarm ratio of main less that of the form | 79 eHYD | >= +0.04 | no gain passes 9 %, a gain of 0.10 98 % |
| B3 | change of the KGE | 109 | >= -0.022 | equal passes 90 %, worse by 0.04 fails 85 % |
| B4 | change of the low flow | 109 | <= +0.030 | equal passes 90 %, worse by 0.05 fails 81 % |
| B5 | change of the Q95 error in 1993-2023 | 109 | <= +0.030 | equal passes 90 %, worse by 0.05 fails 80 % |
| B6 | change of the low flow below 600 m | 47 | <= +0.047 | equal passes 90 %, worse by 0.05 fails 54 %, by 0.08 80 % |

**G. Low-flow guard for the game's own use**: 195 known gauges on the rivers of the water works (units of the transfers and those that supply 60 % of the public demand; 135 gauges) and of the irrigation
regions (units with 80 % of the irrigated area; 133), and all 91 known gauges below 600 m; left out by river system, against main as it is.

| No. | Criterion | Limit | Power |
|---|---|---|---|
| G1 | change of the Q95 error, 195 gauges | <= +0.023 | equal passes 90 %, worse by 0.05 fails 94 % |
| G2 | the same, 1993-2023 | <= +0.024 | 90 %, 92 % |
| G3 | change of the summer error, 195 gauges | <= +0.030 | 90 %, 79 % |
| G4 | change of the Q95 error, 91 gauges below 600 m | <= +0.035 | 90 %; worse by 0.05 fails 70 %, by 0.08 94 % |

0.05 is five per cent of the low flow, about the accuracy to which a rule for residual flow can be kept. Number 63 fails G4 today (+0.058, seen by its own fit).

The power comes from 4,000 sets drawn by river system from the development gauges with the sizes and heights of the unseen set, with the changes of number 63; a form that changes single gauges more has less.
B6 has no good power, and there are no more lowland gauges. Each criterion alone passes an equal form in 90 % of cases; all of them together pass it less often, about 6 in 10.

**Adoption.** The form goes into the game only if **all** of A, B and G hold. Reported beside them, deciding nothing: every limit of rounds 1 and 2 on the unseen set and on the known gauges, the absolute hit
rate and false alarm ratio of the unseen set, the KGE of the logarithms, and the floods at the Czech gauges.

## 17. Rules of round 3

- No choice uses the unseen set. Rain gauges are not discharge: their number and the constants of the interpolation are chosen by leaving rain gauges out.
- The rule is countrywide; nothing is set per gauge or event. Sets and factors come from 1963 to 1992.
- One form is frozen by a commit with its checksums. Then one call prints parts A, B and G. The protocol is not amended after its commit: if it cannot be carried out as written, the round stops and says so.

## 18. Diagnosis of round 3 (360 known gauges)

**Why number 63 lost low flow in the lowland.** The change of the Q95 error (part B of section 16) was taken apart step by step, each run with everything before it:

| Step | Hit rate / false alarm ratio, 100 km2 or more | Q95 error, all, 1963-92 / 1993-2023 | Q95 error below 600 m | Summer error, all |
|---|---|---|---|---|
| corrected rain | 0.461 / 0.521 | +0.001 / +0.002 | -0.006 / -0.010 | +0.002 / +0.003 |
| and the exponent of the local store | 0.461 / 0.511 | +0.002 / +0.005 | -0.003 / -0.002 | +0.005 / +0.010 |
| and rule E on main's own choice of sets | 0.507 / 0.465 | -0.002 / +0.008 | +0.005 / +0.023 | +0.048 / +0.042 |
| rule E, sets chosen again, main's factors | 0.525 / 0.451 | -0.003 / +0.003 | **+0.083 / +0.058** | +0.015 / +0.004 |

Main has 0.411 / 0.577. The rain, its dry days, the percolation and the cap of the fast karst path are not the cause. **The loss came with the new choice of sets**: the score of the choice has no
term for low flow, and at 49 of 91 lowland gauges it took another set than main. Floods gained little from it (0.507 to 0.525). So a threshold of wetness for the fast flow would have repaired
nothing, and the repair is in the choice: a term for the Q95 of the year and of the summer, and the votes of all 360 known gauges instead of the 180 of the model's list.

**Rain between stations** (rain gauges left out in ten folds, relative daily rain):

| Interpolation | Period | Error (rmse) | The largest days found |
|---|---|---|---|
| SPARTACUS alone | 2012-2023 | 1.061 | 0.609 |
| eHYD residuals on SPARTACUS, with GeoSphere stations | 2012-2023 | 0.796 | 0.714 |
| INCA alone (hourly analysis, 1 km, with radar) | 2012-2023 | 0.796 | 0.710 |
| residuals on the mean of SPARTACUS and INCA | 2012-2023 | 0.692 | 0.742 |

On all years 780 stations of GeoSphere Austria raise the explained variance of the residual from 0.352 to 0.372; other lengths (20 to 50 km), error shares (0.08, 0.15) and a root of the rain change it by less
than 0.01. **None of it finds more floods**: with the sets of number 63 the rain with the added stations gives 0.520 / 0.459 and the one with INCA from 2012 on 0.519 / 0.461, against 0.525 / 0.447. The rain of round 1 stays.

**July showers and wet ground.** At 2,421 summer floods the ratio of modelled to recorded peak (each over its own mean flood) was explained by rain, area, height and season (0.11 of its variance, river systems left
out), with the wetness of the 30 days before 0.19, with the largest hour at the nearest 5-minute gauges 0.15, with both 0.21. The sign is the reverse of the assumption: the model answers too much to wet
ground (correlation +0.33) and too little to short rain on dry ground (-0.30 with the share of the largest hour). A flatter runoff curve (beta x 0.7) does not find more floods (section 19).

**Height bands.** Five bands of equal area per unit, 6 K/km (median spread between the lowest and the highest band 280 m, 1,110 m in a tenth of the units), rain and snow, melt and pack in each band. They
replace the wide range of the snow line of rule E, which stood for them: without both 0.506 / 0.472, with the bands 0.532 / 0.450, with the bands and half the range 0.534 / 0.443, with a KGE higher by 0.02.

## 19. Forms of round 3 and the frozen form

Numbers 66 to 80 use the sets and factors of number 63 (they saw their own gauges), to compare rules cheaply. All 360 gauges, hit rate / false alarm ratio at 100 km2 or more and at 50 to 100 km2, change of the KGE and of
the Q95 error against main (1963-92 / 1993-2023).

| No. | Form | 100 km2 or more | 50-100 km2 | KGE | Q95 error |
|---|---|---|---|---|---|
| 63 | as frozen in round 2 | 0.525 / 0.447 | 0.448 / 0.560 | +0.031 / +0.033 | -0.009 / +0.003 |
| 66 | rain with GeoSphere stations | 0.520 / 0.459 | 0.439 / 0.560 | +0.030 / +0.033 | -0.010 / +0.002 |
| 67 | and INCA from 2012 on | 0.519 / 0.461 | 0.446 / 0.551 | +0.030 / +0.036 | -0.011 / +0.003 |
| 68 | 63 without the range of the snow line | 0.506 / 0.472 | 0.429 / 0.579 | +0.018 / +0.019 | -0.002 / 0.000 |
| 69 | 68 with five bands, 6 K/km | 0.532 / 0.450 | 0.468 / 0.550 | +0.037 / +0.041 | +0.001 / +0.011 |
| 70 | 69, rain + 40 % per km | 0.527 / 0.443 | 0.459 / 0.540 | +0.030 / +0.037 | -0.004 / +0.006 |
| 71 | 69 with half the range | 0.534 / 0.443 | 0.476 / 0.545 | +0.038 / +0.043 | +0.006 / +0.015 |
| 72 | 71, rain + 20 % per km | 0.535 / 0.443 | 0.478 / 0.542 | +0.035 / +0.042 | +0.003 / +0.012 |
| 73, 74 | 71 with 5 and with 7 K/km | 0.532 / 0.449, 0.536 / 0.443 | 0.476 / 0.545, 0.476 / 0.535 | +0.043 / +0.045, +0.031 / +0.040 | 0.000 / +0.011, +0.011 / +0.018 |
| 75, 76 | 71, melt x 1.2 and x 0.87 | 0.537 / 0.443, 0.529 / 0.449 | 0.476 / 0.544, 0.472 / 0.541 | +0.045 / +0.046, +0.030 / +0.039 | +0.009 / +0.016, +0.003 / +0.012 |
| 77 | 71, beta x 0.7, satshare 0.35 | 0.528 / 0.460 | 0.465 / 0.545 | +0.027 / +0.026 | -0.006 / +0.004 |
| 78 | 71, satshare 0.35 | 0.535 / 0.450 | 0.472 / 0.545 | +0.028 / +0.024 | +0.011 / +0.020 |
| 79 | 71, k0 x 0.6 | 0.537 / 0.445 | 0.478 / 0.539 | +0.029 / +0.022 | +0.004 / +0.014 |
| 80 | 71, UZL <= 5; and exponent 0.42 | 0.532 / 0.445; 0.536 / 0.445 | 0.478 / 0.541; 0.485 / 0.540 | +0.032 / +0.031; +0.038 / +0.042 | +0.001 / +0.010; +0.006 / +0.016 |

Numbers 81 to 93 are fitted again (sets and factors from 1963 to 1992) and scored at gauges left out by river system. The pools: E as number 63; P = E without percolation x 1.6 and without the cap of the fast karst path;
BE and BP the same two with bands and half the range; BK faster and with more melt; BM main's response with bands. Weights of the choice: KGE, KGE of the logarithms, annual maximum, floods, low flow
(year and summer). G1 to G4 as in section 16.

| No. | Pools | Weights | Hit / false (A1 >= 0.530, A2 <= 0.475) | Quartiles of the maximum | G1, G2, G3, G4 (<= 0.023, 0.024, 0.030, 0.035) |
|---|---|---|---|---|---|
| 81 | E | 2,1,1,1,0, votes of 180 gauges | 0.508 / 0.466 | 0.79, 1.21 | +0.037, +0.046, +0.024, **+0.134** |
| 82 | E | 1,1,1,1,2 | 0.509 / 0.471 | 0.75, 1.20 | +0.001, +0.005, +0.003, +0.027 |
| 83 | P | 1,1,1,1,2 | 0.507 / 0.478 | 0.74, 1.18 | +0.011, +0.023, -0.009, +0.047 |
| 84 | E, P | 1,1,1,1,2 | 0.518 / 0.474 | 0.75, 1.16 | -0.005, +0.003, -0.019, +0.027 |
| 85 | BE, BP | 1,1,1,1,2 | 0.525 / 0.458 | 0.77, 1.18 | -0.002, +0.011, -0.006, +0.048 |
| 86 | BE, BP, factors from all gauges | 1,1,1,1,2 | 0.526 / 0.458 | 0.74, 1.17 | +0.011, +0.021, -0.001, +0.070 |
| 87 | BE, BP | 2,0,1,3,2 | 0.536 / 0.454 | 0.77, 1.22 | +0.006, +0.012, -0.002, +0.055 |
| 88 | BE, BP | 1,0,0,1,2 | 0.535 / 0.453 | 0.70, 1.18 | +0.007, +0.016, +0.017, +0.063 |
| 89 | BE, BP | 1,1,1,3,4 | 0.5298 / 0.456 | 0.77, 1.20 | -0.010, -0.004, -0.010, +0.028 |
| 90 | BE, BP | 1,0,1,3,4 | 0.5292 / 0.448 | 0.76, 1.24 | -0.004, -0.002, -0.007, +0.025 |
| 91, 92 | BE, BP, BK, BM | 1,1,1,3,4 and 1,0,1,3,4 | 0.514 / 0.456, 0.506 / 0.459 | 0.76, 1.18; 0.79, 1.22 | all hold |
| 93 | 89, then melt x 1.2, rain + 20 % per km | 1,1,1,3,4 | 0.5298 / 0.453 | 0.77, 1.19 | -0.010, -0.004, -0.009, +0.027 |
| **94** | **BE, BP, then melt x 1.2, rain + 20 % per km** | **2,0,1,3,4** | **0.532 / 0.450** | **0.752, 1.193** | **-0.010, -0.007, -0.012, +0.033** |

- The term for low flow and the votes of all gauges take the loss below 600 m from +0.134 to +0.027 without costing floods (81 to 82).
- Bands bring about 0.01 to 0.02 in the hit rate; they are the only change of structure that helped. More pools do not help.
- **Number 94 is the only one of fourteen fits that holds all of parts A and G, and it does so by three floods in 1,714 and by 0.002 at the lower quartile and at G4.** Fits 85 to 90, 93 and 94 differ by less than the resampling error (0.023).
  The best of many near a limit looks better than it is, so part A must not be read as proof of 0.53; the unseen set decides.

**Frozen form: number 94.** Rain `oi25` of round 1 (`rain_from_gauges.py`, 25 km, 0.15, eHYD only); exponent of the local store 0.34; `--height-bands` from `height_bands.py --gradient 0.2`; rule for all sets: UZL <= 10, k0 x 2.6,
ddf x 0.9 (0.75 x 1.2), t_snow - 1.5, t_rain + 1.5, satshare 0.25, and as a second version of every set also perc x 1.6 and conduit <= 1; choice by unit and factors on all known gauges in 1963 to 1992. The glacier donor stays.

Fit on all known gauges: 0.543 / 0.454, KGE +0.052 / +0.037, Q95 error -0.084 / -0.059 (these gauges were in the fit). Checksums (sha256, first 16 digits):

| File | Checksum |
|---|---|
| sets per unit (`unit_donors.csv`) | `3add6cf852a9ff5a` |
| factors | `15c3f491ef6e90d0` |
| parameter files of the sets, in the order of their names | `4ff855e113fe9069` |
| height bands | `5a0cf01453090ce8` |
| corrected forcing | `b47148406b3d6611` |
| flow of all units, frozen form | `7b40685ef62c848a` |
| flow of all units, main | `8129048e8308e09f` |
| flows at the known gauges, left out | `70640a3490e16f17` |
| test script (`final.py`) | `be58e4355176ebb0` |

## 20. Test of round 3 (once, 109 unseen gauges and the 273 known ones left out)

Freeze 1bc92822, then one call of the test script (2026-12-29). **All fourteen criteria hold. Number 94 goes into the game.**

| No. | Criterion | Limit | Number 94 |
|---|---|---|---|
| A1 | hit rate, 273 known gauges left out by river system (1,714 floods) | >= 0.530 | 0.532 |
| A2 | false alarm ratio | <= 0.475 | 0.450 |
| A3 | ratio of the mean annual maximum; quartiles | 0.90 to 1.10; 0.75 to 1.25 | 0.977; 0.752, 1.193 |
| A4 | factor of the return period 2002, 2005, 2013 | <= 3 | 1.51, 1.90, 1.87 |
| **B1** | **gain of the hit rate, 79 unseen gauges (327 floods)** | >= +0.05 | **+0.135 (0.367 to 0.502)** |
| B2 | fall of the false alarm ratio | >= +0.04 | +0.115 (0.635 to 0.520) |
| B3 | change of the KGE, 109 unseen gauges | >= -0.022 | +0.033 |
| B4 | change of the low flow | <= +0.030 | -0.013 |
| B5 | change of the Q95 error, 1993-2023 | <= +0.030 | -0.016 |
| B6 | change of the low flow below 600 m, 47 gauges | <= +0.047 | +0.039 |
| G1 | Q95 error at water works and irrigation, 195 known gauges left out | <= +0.023 | -0.010 |
| G2 | the same, 1993-2023 | <= +0.024 | -0.007 |
| G3 | summer error there | <= +0.030 | -0.012 |
| G4 | Q95 error below 600 m, 91 known gauges left out | <= +0.035 | +0.033 |

A minus is an improvement for errors, a plus for hit rate and KGE.

**How far this carries.** A1, A3, G4 and B6 hold by little. A1 to A4 and G1 to G4 are not blind (section 19); B1 to B6 are. The gain in floods is five resampling errors. The low flow of the lowland
is probably a little worse than in main (B6 +0.039, G4 +0.033, both inside the margin, and the margin of B6 has little power), better elsewhere.

**Limits of rounds 1 and 2 on the unseen set** (they decide nothing). These gauges are smaller than those of rounds 1 and 2: 60 of 79 lie below 50 km2, less than a unit.

| Limit of rounds 1 and 2 | Main | Number 94 | |
|---|---|---|---|
| hit rate >= 0.50 | 0.367 | 0.502 | holds |
| false alarm ratio <= 0.50 | 0.635 | 0.520 | missed |
| mean annual maximum 0.90 to 1.10; quartiles 0.75 to 1.25 | 0.75 | 0.84; 0.66, 1.03 | missed |
| return period 2002 / 2005 / 2013 <= 3 | 1.83 / 10.4 / 2.36 | 1.56 / 3.52 / 2.02 | 2005 missed |
| median KGE, 1963-92 / 1993-2023, 79 eHYD gauges | 0.543 / 0.541 | 0.613 / 0.610 | holds |
| median Q95 error, 1963-92 / 1993-2023, 79 eHYD gauges | 0.512 / 0.370 | 0.315 / 0.378 | holds (+0.02 allowed) |
| median KGE of the logarithms, both periods | 0.421 | 0.447 | holds |

At the 30 Czech gauges the KGE rises in the median (0.426 to 0.452, 0.491 to 0.514) and not in the mean (+0.002); floods there stay poor (0.23 to 0.28 hits, 0.83 to 0.79 false), because their rain
is the scaled reanalysis. At the 19 eHYD gauges of 50 km2 or more (45 floods) 0.42 to 0.60 hits and 0.64 to 0.50 false alarms. All gauges with records are known gauges now.

## 21. Effects in the game

**Record years (observed weather, main against number 94; the weather generator plays no part).** None of these numbers was used in the choice of the form.

| Quantity | Main | Number 94 |
|---|---|---|
| groundwater heads 2003-2019, yearly means, error (rmse, m) and correlation: Marchfeld, 131 wells | 0.246, 0.60 | 0.191, 0.80 |
| the same, Seewinkel, 75 wells | 0.210, 0.68 | 0.157, 0.83 |
| the same, Weinviertel, 41 wells | 0.336, 0.62 | 0.317, 0.77 |
| irrigation 2002-2023, mean; 2022 (million m3) | 56.0; 71.8 | 57.7; 71.5 |
| irrigation of the Marchfeld, mean; highest over lowest year (record 3.1 to 6.9) | 25.9; 1.89 | 26.2; 1.91, missed in both |
| Seewinkel, share of the irrigated area under a restriction, summer 2012; 2022 | 0.18; 0.76 | 0.73; 0.85 |
| hydropower 2005-2022, TWh a year | 37.46 | 37.77 |
| lowest 7-day flow of a unit, new over main: 10 %, 50 %, 90 % of the units | | 0.82, 1.03, 1.53 |
| campaign 1950-2023 without decisions, seed 1: points; safe water; flood repair (million EUR) | 48.0; 0.951; 2,757 | 50.8; 0.956; 2,656 |
| the same: freight stopped by closures (kt) | 5,035 | 6,362 |

The columns compare main of 2026-12-29 with and without the form. **On the final state** (main 3b5cab9f with the fourth round of the irrigation, and the form; "main" is that round without the form, `irrigation-record.md`, section 16):

| Quantity | Main with irrigation round 4 | Final state |
|---|---|---|
| groundwater heads 2003-2019, correlation: Marchfeld, Seewinkel, Weinviertel | 0.58, 0.68, 0.62 | 0.79, 0.83, 0.77 |
| irrigation 2002-2023, mean; 2010; 2022 (million m3) | 55.0; 28.4; 77.9 | 54.7; 29.2; 74.4 |
| Marchfeld, highest over lowest year (record 3.1 to 6.9) | 2.33 | 2.47 (37.1 over 15.0), missed in both |
| Seewinkel restricted in summer 2012, 2020, 2022 | 0.59, 0.15, 0.59 | 0.66, 0.03, 0.62 |
| Seewinkel restricted, fourth quarter of 2022 (record 0.15 to 0.58) | 0.67 | 0.62, missed in both |

The heads of the groundwater follow the wells better in all three regions. **The restrictions in the Seewinkel get worse**: the record of 2022 allows 11 to 44 % of the area on 1 September and 15 to 58 % in the
fourth quarter (criteria 19 and 30 of `irrigation-record.md`); main fails both (0.76 in summer, 0.82 in autumn), number 94 fails both by more (0.85, 0.85). The closure of 2012 contradicts the wells (below). These figures are those of main of 2026-12-29; the final state has 0.62 in summer and autumn. The campaign is one seed, and its
points also move with the draws of the elections (seven lost against six).

**Seewinkel 2012, against the wells** (diagnosis after the test, nothing changed). No statement of the authority on 2012 was found, but the eHYD wells of the region (16.72 E or more, 47.6 to 47.95 N) speak against the closure. In
summer 2012 one of 36 wells with 20 full years of 1970 to 1997 fell below its lowest month of those years, the measure of the model's own limit level; in 2020 it was 24 %, in 2022 60 %. The final state closes 66 % of the
area in 2012, 3 % in 2020 and 62 % in 2022, so 2022 agrees with this measure and 2012 does not. The summer level of 58 wells with a full record, against the mean of 2002 to 2023, was -0.17 m in 2012, -0.25 m in 2020 and -0.49 m in 2022; the final state has -0.61, -0.42 and
-0.61 m. The summer of 2012 is thus 0.4 m too low, and it was so before (main of 2026-12-29: -0.50 m). The form is not the cause: main with the fourth round of the irrigation closes 59 % in 2012. The jump from 18 to 73 % in the table
above came from sub-regions close to their limits, where 0.05 m decided.

**Marchfeld, spread between the years** (criterion 12; diagnosis, nothing changed). With the irrigation of main of 2026-12-29 the volume of the permits, 133 mm on the equipped area taken from the Seewinkel, capped the dry years: 22,434 ha times
133 mm is 29.8 million m3, reached in 2003, 2007, 2015 and 2017. The fourth round of the irrigation removed that ceiling in effect: the final state goes up to 37.1 million m3 (2012), against 44.9 in the record of 1992 to 2005. What remains is
mostly the wet end: 15.0 million m3 in 2010 and 19.8 in 2008, against 9.8 in the record. The largest year is 2012, as in main, which is again the summer that the model makes too dry.

**Weather generator.** Fitted again on the corrected rain (1961 to 2023, 1,216 units, rank 800; digest `b5de25099dd2c2cc`). 63 generated years of one seed over the years of the fit, median of the units:

| Rain of a unit | Old generator over the gridded rain | New generator over the corrected rain |
|---|---|---|
| annual sum; June to August | 1.004; 1.020 | 1.004; 1.019 |
| days of 1 mm or more | 1.006 | 1.004 |
| standard deviation of the annual sum | 1.15 | 1.13 |
| largest day of the year, mean; 95 % | 0.998; 1.027 | 1.031; 1.067 |
| largest three days, mean; 95 % | 1.025; 1.031 | 1.046; 1.060 |

Both generators make the years differ too much, and the largest days of the new one are about 3 to 6 % above its record, against 0 to 3 % for the old one. This is one seed, so a part of it may be chance.

**Campaigns to 2100** (elections held, means of seeds 1 to 3, against main 4aa0f96c of 2026-12-29). The seeds share one weather, so after 2023 the table compares one realisation of the old generator with
one of the new; differences of single periods are mostly the draw of the floods.

| Without decisions, million EUR | 1950-2023 | 2024-2050 | 2051-2075 | 2076-2100 |
|---|---|---|---|---|
| flood repair, main | 2,751 | 2,669 | 2,106 | 1,196 |
| flood repair, number 94 | 2,656 | 2,300 | 2,836 | 519 |
| freight stopped, kt, main | 6,127 | 2,440 | 1,639 | 2,619 |
| freight stopped, kt, number 94 | 6,939 | 2,198 | 3,502 | 2,675 |
| drought cost, main | 0.10 | 0.08 | 0.24 | 0.10 |
| drought cost, number 94 | 0.62 | 0.28 | 0.53 | 0.32 |

GDP, electricity demand and people with public supply change by less than 0.1 % in every period. Flood repair over 2024 to 2100 falls from 5,971 to 5,655. The fund ends with a smaller reserve without decisions, because other
governments set other levies in these runs (levy and tariff explain it in seeds 1 and 3), not because of the floods. These runs were played before the merges of 2026-12-30.

**Final state** (main 3b5cab9f and the form, seeds 1 to 3, no decisions; periods as above): flood repair 2,656, 2,301, 2,836 and 519 million EUR, freight stopped 6,875, 2,299, 3,913 and 2,720 kt, drought cost 44, 6.9, 9.2 and 11 million EUR.
The drought cost comes with the small supplies of the fourth round of the irrigation. Points without decisions 50.2, 52.8 and 51.9 to 2000, 2050 and 2100, scripted 53.4, 58.2 and 59.2; main's references were
48.3, 51.1, 50.2 and 51.5, 56.2, 57.5, measured before its ranges of class C. All 39 scripted scenario runs win and all 39 runs without decisions lose.

# Round 4: floods of the model that did not happen

Branch `game/flood-peaks-4` from main 7a238290 (2026-12-30). Sections 22 to 25 were committed before any fit of this round and before any model output at the
gauges of section 24 was compared with their floods. The scripts are in `docs/research/flood-peaks-4/` (they read the ignored folders of the earlier rounds).

## 22. Finding and causes

**The count.** The recount of the damage round (`docs/modules/flood-maps.md`, section 9.1) is reproduced: gauges above their 30-year flood, recorded / model, 1975 7 / 22, 2009 6 / 14, 2023 4 / 26. It reads the record on a fit to its own
years with one shape for all gauges, and the model on the fit of the game (1950 to 2023, a shape per unit). With one statistic for both (same years, same fit) and all 360 known gauges:

| Event | Recorded | Model | Model, read on the growth curve of the record | 1,800 m or more: recorded, model |
|---|---|---|---|---|
| 1975 | 15 | 25 | 15 | 0, 0 |
| 2009 | 21 | 19 | 17 | 0, 0 |
| 2023 | 16 | 34 | 29 | 6, 16 |

On the 190 gauges of the recount the same step gives 1975 10 / 18, 2009 7 / 7, 2023 4 / 20.

**1975 and 2009: the threshold, not the flood.** At the false floods of 1975 the simulated peak is 1.06 times the recorded one, in 2009 0.99 times (medians). What differs is the flood curve of the model: from 600 to 1,200 m its 30-year flood is 2.12 times the mean
flood, in the record 2.24 times. The model misses local storms (section 12), so its curve is too flat, and a long rain that it gets right looks rarer than it was. Read on the curve of the record the excess of
1975 disappears. In 2009 no excess is left with one statistic; the floods lie at other gauges (Upper Austria 1 recorded, 8 model; Lower Austria 11 and 7). More rain between the stations is what would mend the curve, and no source of it brought more floods in round 3.

**2023: the high catchments.** On 28 August the model has 15 gauges of Tyrol above the 30-year flood, the record 5. The simulated peaks are 1.4 times too high. Checks:

| Hypothesis | Check | Result |
|---|---|---|
| **Response of high units** | runoff over the flow before, divided by the rain, of all storms June to September at gauges above 1,800 m, 1961 to 2023 (30 to 50, 50 to 80, 80 mm and more in three days; 11,227 storms, no reservoir above) | recorded 0.06, 0.12, 0.21; model **0.23, 0.28, 0.38**; the rise of the peak is twice the recorded one. Main before round 3 had 0.13, 0.18, 0.25. From 600 to 1,200 m the model is right (0.14, 0.26, 0.44 against 0.11, 0.22, 0.41) |
| **Melt** | runoff by month, median of the gauges above 1,800 m | April to June 0.6 to 0.9 of the record, August 1.2 times. Of the ten-year floods above 1,800 m 31 % fall in May and June in the record, 7 % in the model |
| Snow line of the storm | hourly temperature while it rains at eleven mountain stations, 1993 to 2023, against the daily mean that the model reads | 1.0 to 1.3 K colder on days of 30 mm or more, so the model has some 0.1 too much rain at 2,300 to 2,900 m. On 28 August 2023 only 0.5 to 0.8 K, and it did rain up to about 2,900 m (Pitztaler Gletscher 2,864 m: 67 mm at 2.2 C). The excess grows with the temperature (0.09 recorded, 0.33 model at 10 to 13 C), so the snow line is not the cause |
| Rain of those days | three-day rain, gridded and corrected by the gauges | the same return period (23 and 20 years at the false floods); the correction is not the cause |
| Reservoirs, water led away | the same storms at gauges with and without a reservoir above | the same excess in both groups (0.06 to 0.23 and 0.03 to 0.19) |
| Glacier melt before the storm | flow of 24 to 26 August in the Ötztal | 13 to 15 mm a day against 7 to 9; belongs to the melt above: snow that should have gone by June lasts into August |

**Why the high units answer so fast.** The rule of rounds 1 to 3 caps the threshold of the upper zone at 10 mm in every set and raises the saturation runoff to 0.25. The sets that serve the high units (upper Enns, upper Mur) were calibrated with
53 to 100 mm there and with an exponent of the soil below 1, so that almost all rain passes the soil at once; the upper zone was their only store. The one donor that is itself a high catchment, the Ötztaler Ache at Tumpen (785 km2, mean height 2,430 m), has a threshold of
99.6 mm, a saturation share of 0.15 and a degree-day factor of 4.8 mm/K; the high units run with 10 mm, 0.25 and 1.5 to 2.1 mm/K.

**General bias.** False alarm ratio at the ten-year flood, 360 known gauges (0.466 over all):

| Group | False | Hit | Group | False | Hit |
|---|---|---|---|---|---|
| below 600 m | 0.51 | 0.52 | December to February | 0.65 | 0.25 |
| 600 to 1,200 m | 0.40 | 0.62 | March, April | 0.68 | 0.38 |
| 1,200 to 1,800 m | 0.47 | 0.53 | May, June | 0.30 | 0.44 |
| **1,800 m and more** | **0.54** | **0.38** | July, August | 0.46 | 0.64 |
| 50 to 100 km2 | 0.52 | 0.50 | September to November | 0.54 | 0.55 |
| 1,000 km2 and more | 0.38 | 0.61 | melt 10 to 35 % of the water | 0.59 | 0.30 |

By state Burgenland is worst (0.63), Salzburg and Tyrol follow (0.51, 0.49). 46 % of the false alarms meet a recorded flood of 5 to 10 years, 14 % one below 2 years; above 1,800 m 31 % and 32 %.

## 23. Correction to be tried

**A third version of every set for high units**: `high`, for units with a mean height of at least H. It gives the upper zone its store back and lets the snow melt as at the high donor. Nothing in the program changes; the version is a rule of `[peaks]`.

| Constant | Values that may be tried | Anchor |
|---|---|---|
| H, m | 1,600, 1,800, 2,000 | tree line and the height where the bias starts |
| threshold of the upper zone, mm | 10 (present), 20, 30, 50, 100 | Tumpen 99.6 |
| saturation share | 0.25 (present), 0.15, 0 | Tumpen 0.15 |
| k0, times the calibrated value | 2.6 (present), 1 | |
| degree-day factor, mm/K, the same for all sets of the version | present, 3, 4, 4.8 | Tumpen 4.8; upper bound of the calibration 5 |
| t_snow and t_rain, K | present, + 1.2 | measured: air while it rains against the daily mean |

At most 40 forms. The choice of the sets per unit and the precipitation factors stay as they are; for the final candidate the factors are fitted again on 1963 to 1992, and the better of the two (left out) is taken. No constant per gauge, state or event.

## 24. Unseen gauges

Rounds 1 to 3 used 469 gauges. eHYD has more: gauges with **water level only** (157), and discharge gauges left out for their water balance, their nesting or their length. A threshold by rank needs no discharge. Rules (static data and records): 40 km2 or more, 15 complete years or more, on the grid with
the area within 10 %, no lake, not sharing more than 80 % with a used gauge or a longer one of the set, not a headwater with less than 15 % of its unit. **70 gauges remain, 47 with discharge and 23 with water level.**

| Group | Gauges | Floods by rank | Of these in May and June |
|---|---|---|---|
| **H**: 1,800 m or more | 19 | 126 | 38 |
| M: 1,200 to 1,800 m | 12 | 60 | 24 |
| L: below 1,200 m | 39 | 195 | 55 |

H (HZB): 201350 201376 201210 212084 201715 202077 201699 212472 203026 202846 200022 201160 202069 230714 212498 203158 201038 231662 203745. M and L: `unseen.json` beside the scripts.

- **Not independent**: the storms are those of the known gauges; 2023 has few floods here. Some of the discharge gauges (such as 201160, 201699, 201715, 202846, 212472, 212498, 231662) stood in the validation table of the country with their KGE; no round looked at their floods. 201350 and 201376 lie inside the catchment of the donor Tumpen.
- **Statistic**: threshold between the k-th and the (k+1)-th largest yearly maximum, k a tenth of the years, for record and model alike; hit and false alarm within three days as before. Water levels are taken less the running five-year median of their yearly 10 % level (moving bed).

## 25. Criteria and rules

**H, unseen, one run, against the model of main 7a238290**

| No. | Criterion | Limit | Power |
|---|---|---|---|
| H1 | hit rate, 19 gauges | gain >= 0.04 | resampling error of the difference 0.034: no gain passes 12 %, a gain of 0.10 96 % |
| H2 | false alarm ratio | fall >= 0.04 | the same |
| H3 | share of May and June among the model's floods, less that of the record (0.30) | within 0.12 | error 0.03 |
| H4 | KGE, discharge gauges of H, mean change, both periods, limited to 0.5 | >= -0.02 | |
| H5 | Q95 error, the same gauges, mean change | <= +0.030 | |
| H6 | hit rate and false alarm ratio of M and L together | each not worse than 0.02 | |

**K, known gauges, left out by river system, not blind**

| No. | Criterion | Limit |
|---|---|---|
| K1 | **the fourteen criteria of round 3** (section 16; A and G on flows left out, B on its 109 gauges, now known), against main before round 3 as there | each at its limit |
| K2 | gauges above the 30-year flood (one statistic, 360 gauges, flows left out) in 1975, 2009 and 2023 together, model over record | nearer to 1 than now |
| K3 | the great floods: recorded floods above the ten-year flood that the model also has above its own, in 2002, 2005, 2013 and 2021, each | not more than 2 below now |
| K4 | runoff share of storms of 30 to 80 mm above 1,800 m, model less record | at most half of the present excess |

**Rules.** The choice uses the known gauges only. One form is frozen by a commit with checksums, then one call prints H and K. The form goes into the game only if all of H and K hold. No tuning after the test and no second form at the unseen gauges. If no form
meets K on the known gauges, the round stops, the unseen gauges stay closed, and the game stays as it is. Realism comes before scores: a form with fewer false floods that loses hits of K3 is not taken.

## 26. Result: no form meets the criteria, the unseen gauges stay closed

25 of the 40 allowed forms were run (`form.py`; list in `forms.txt`, scores in `forms-out.txt`), four of them and the present form with the five fits of round 3 that leave river systems out. The present form run this way gives the figures of section 20 again
(A1 0.532, A2 0.450, B1 +0.135, all others equal). Melt factor 4.8 mm/K, k0 as calibrated and saturation share 0 in all four:

| Left out by river system | Record | Present | H 1,800 m, 50 mm | H 1,600 m, 50 mm | H 1,600 m, 30 mm | H 1,800 m, 10 mm |
|---|---|---|---|---|---|---|
| Hit, 1,800 m or more | | 0.387 | 0.372 | 0.370 | 0.408 | 0.418 |
| False, 1,800 m or more | | 0.545 | 0.537 | 0.531 | 0.498 | 0.508 |
| Share of May and June in these floods | 0.31 | 0.07 | 0.31 | 0.34 | 0.29 | 0.24 |
| Runoff share, storms of 30 to 80 mm | 0.076 | 0.228 | 0.154 | 0.135 | 0.178 | 0.234 |
| Runoff April, May, June over the record | 1 | 0.78, 0.76, 0.89 | 0.97, 0.93, 0.97 | 1.01, 0.93, 0.96 | 1.06, 0.98, 0.97 | 1.06, 0.98, 0.97 |
| Above the 30-year flood 1975, 2009, 2023 | 15, 21, 16 | 25, 22, 33 | 24, 21, 24 | 24, 21, 24 | 23, 20, 27 | 24, 20, 26 |
| Gauges above the ten-year flood in record and model, 2002 | | 141 | 140 | 139 | 141 | 141 |
| 2013 | | 89 | 89 | 89 | 89 | 89 |
| 2021 | | 11 | 11 | 11 | 10 | 11 |
| **2005** | | **50** | **42** | **42** | **45** | **45** |

| No. | Limit | H 1,800 m, 50 mm | H 1,600 m, 50 mm | H 1,600 m, 30 mm |
|---|---|---|---|---|
| K1 | 14 criteria of round 3 | A3 missed (lower quartile 0.748) | A1 missed (0.528) | all hold |
| K2 | 1.54 (80 / 52) or less | 1.33, met | 1.33, met | 1.35, met |
| **K3** | 2005 at least 48 | **missed** | **missed** | **missed** |
| K4 | 0.152 or less | missed (0.154) | met | **missed** (0.178) |

The fourteen criteria for the form that holds them (H 1,600 m, 30 mm), present form in brackets: A1 0.536 (0.532), A2 0.438 (0.450), A3 1.000 with quartiles 0.752 and 1.214 (0.977; 0.752, 1.193), A4 1.52, 2.47, 1.83 (1.51, 1.90, 1.87), B1 +0.110 (+0.135), B2 +0.111 (+0.115),
B3 +0.040 (+0.033), B4 -0.016 (-0.013), B5 -0.006 (-0.016), B6 +0.040 (+0.039), G1 -0.010 (-0.010), G2 -0.007 (-0.007), G3 -0.020 (-0.012), G4 +0.034 (+0.033).

**The two conditions exclude each other.** The flood of August 2005 on the upper Inn (gauges of 3,800 to 9,300 km2, recorded 25 to 43 years) lives from the same quick answer of the high units that makes the false floods of 2023: with a store that is
large enough for the ordinary storms its peak falls by up to 18 % (21 to 5.5 years at one gauge). The earlier melt adds floods in May and June, as recorded, and raises the ten-year flood of the Inn by 1 to 11 %. The record does both: little runoff from 30 to 80 mm (0.06 to 0.12) and
much from a great storm. Neither the present sets nor the new version has this step. The full fits say the same: 2005 is kept (44, limit 43) only by forms whose runoff share stays at 0.22 or more.

By the rule of section 25 the round stops: **nothing was frozen, the 70 unseen gauges were not compared with the model, and the game keeps number 94.**

- Not tried: 15 forms of the allowed list, and the precipitation factors fitted again (foreseen for a final candidate only).
- The warm shift of the snow line alone makes 2023 worse (37 gauges for 34, full fit).

## 27. What the game can say, and what would help

- The flood record of 1975 and 2009 is right in size; its return periods are too high by the flat curve. The false floods of 2023 are too high by about 40 % (median).
- **Melt**: the high units melt too late (runoff April to June 0.8 of the record). The melt factor of the donor Tumpen mends that, lifts the hit rate above 1,800 m a little (0.387 to 0.418) and lowers the false alarms, but costs 5 gauges of 2005. It has a value of its own for reservoirs and spring water.
- **Response**: next would be a storage of the high units that spills late. The cap of round 3 went the wrong way for them, and one threshold with one rate does not make both kinds of storm. Physical candidates are the storage of talus and moraine, and a sealed share that grows with the rain. Both need a change in Rust.
- The 70 gauges of section 24 remain unseen and can serve that round.

# Round 5: a store of the high units that spills late

Branch `game/flood-peaks-5` from main 82d84f7d (2026-12-30). Sections 28 to 32 were committed before the runoff code was changed, before any fit of this round and before
any model output at the 70 gauges of section 24 was compared with their records. Scripts in `docs/research/flood-peaks-5/`.

## 28. Physical basis

- **Storage with a threshold in this very country.** Rogger et al. (2012) mapped the runoff types of two small catchments in Tyrol (Weerbach, Wattenbach; ten in a companion study) and ran a distributed model: ground with a large storage gives no
  runoff until its store is full, then saturation excess sets in, and the flood curve has a step (near 30 years in their Monte Carlo runs). The part of the ground that is saturated grows with the storm; a part never saturates. Read from abstracts and a thesis summary, not from the full paper.
- **Fill and spill.** At the Panola hillslope 147 storms gave little subsurface flow below 55 mm of rain and almost a hundred times more above; the flow rose fivefold when the wet hollows became connected
  (Tromp-van Meerveld and McDonnell 2006a, b; abstracts).
- **Storage of high ground.** The largest dynamic storage of 21 Swiss catchments was found in the high ones (Staudinger et al. 2017, abstract). In a Swiss glacier forefield Müller et al. (2022) find 1 to 4.5 mm in talus, which drains within
  about a day, 15 to 52 mm in steep moraine and about 40 mm in a store that no landform explains and that drains over 90 to 155 days. So **talus alone is not the store**: it passes the water quickly downwards, and the storage lies in moraine and weathered rock below.
  The relict rock glaciers of the Niedere Tauern hold water in dry periods and damp the floods of local storms (Schöneben, study of 1998, conference papers of the Graz group).
- **Share of filled ground.** The standard form for stores of unequal size is a distribution of capacities over the area (Moore 1985; the same curve in Zhao's Xinanjiang model): the share of the ground that is full is a power of the stored water.

**The records** (gauges above 1,800 m without a large reservoir, June to September, 1961 to 2023; `diag1.py`):

| Rain of three days, mm | 30-40 | 40-50 | 50-60 | 60-70 | 70-80 | 80-100 | 100-120 | 120-150 | 150 and more |
|---|---|---|---|---|---|---|---|---|---|
| storms | 3,705 | 2,588 | 1,820 | 1,103 | 684 | 672 | 180 | 101 | 60 |
| runoff share recorded | 0.045 | 0.070 | 0.102 | 0.118 | 0.140 | 0.183 | 0.242 | 0.266 | 0.332 |
| runoff share, present form | 0.218 | 0.241 | 0.266 | 0.278 | 0.314 | 0.361 | 0.408 | 0.435 | 0.418 |

The recorded share is close to a straight line in the rain: runoff grows with its square, as a share of filled ground that starts at zero would give. It is no sharp step. In August 2005 the Inn rose within a day (3 to 18 mm/d at 5,119 km2) and fell within two;
the model rose earlier (6 mm/d after the first 30 mm), less (14) and stayed longer.

**What the present code does** (`land::soil_and_response_with`, `soil::step`). The soil of the high sets passes nearly all water at once (exponent 0.3 to 0.9); 0.25 of the rain on the wet share runs off at the surface from the first millimetre; the rest goes to the upper zone, which
drains above 10 mm with k0 (5 days) and all of it with k1 (11 to 16 days), while only 1 to 2 mm a day may percolate. Three paths answer at once and none answers late. A higher threshold (round 4) removes the second path only.

## 29. The change

A share *s* of a unit is **late ground**. Parameters: capacity *U* (mm), shape *n*, drainage *k* (days). On the share *s*

- no surface runoff from a fixed saturated share: that water enters the upper zone with the rest;
- of the water that reaches the upper zone with store S, the part that falls on filled ground runs off the same day: the integral of (x/U)^n over the filling, x from S to S + inflow, and all of it above U;
- the threshold of k0 is U, and the interflow drains with k instead of k1.

The unit keeps one upper zone; every path is the mean of the present rule and the late rule with weights 1 - s and s. Without late ground, or with s = 0, each term is the present one, bit for bit (test). Water is conserved for any values.

**Mapped property**: s is the share of the unit's area above a height H in the terrain grid, where soil and forest end and debris, moraine and rock begin. No number per unit is fitted. Rock classes of the geological map (1:500,000) do not show debris, and the land cover class "bare" has no relation to the recorded share (correlation -0.14; share above 2,000 m -0.60, 2,200 m -0.64), so height is taken.

**Snowmelt is part of this round, with one value only.** The late store fills in spring, so the season of the melt decides how full it is in summer, and the season of the floods is a criterion. The degree-day factor of the late ground is either that of the set or 4.8 mm/K (the high donor Tumpen; round 4), blended with s. Nothing else of the snow is changed, and the rain is not changed.

**Files**: a table `late_ground.csv` per unit in the package, optional. A package without it and a save made before it keep the present behaviour.

## 30. Forms allowed

| Constant | Values | |
|---|---|---|
| H, m | 1,600, 1,800, 2,000, 2,200 | tree line and above |
| U, mm | 50, 100, 150, 200, 300, 500 | |
| n | 1, 2, 3 | |
| k, days | k1 of the set, 20, 30, 45, 60, 90 | moraine to rock, Müller et al. |
| degree-day factor | of the set, 4.8 | |

**At most 40 forms** in runs of the country. Up to 10 of them with the five fits that leave river systems out. The sets per unit and the precipitation factors stay as they are and are not fitted again: the change moves water in time and hardly changes its yearly sum. No constant per gauge, state or event.

## 31. Criteria

**One statistic.** Every count uses the same estimator for record and model: the same years of the gauge, yearly maxima of daily flow, GEV by L-moments with one shape for all gauges, each on its own values (`fstat.py`, `fitsof`). 360 known gauges, those with 25 valid years or more.
Values "now" are the present form, left out by river system (`present.py`).

**K, known gauges, left out by river system (not blind)**

| No. | Criterion | Now | Limit |
|---|---|---|---|
| K1 | the fourteen criteria of round 3 (section 16) against main before round 3 | all hold | all hold |
| K2a | gauges above the 30-year flood in 1975, 2009 and 2023 together, model over record (52) | 1.54 | 0.75 to 1.35 |
| K2b | the same, each event | 25/15, 22/21, 33/16 | 1975 and 2009 not above now; 2023 at most 24; none below 0.75 |
| K3 | **August 2005**: gauges whose highest day of 18 to 30 August 2005 lies above the ten-year flood in the record and in the model, each on its own curve | 50 | >= 48 |
| K3b | the same for 2002, 2013, 2021 | 141, 89, 11 | >= 139, 87, 9 |
| K4 | runoff share of storms of 30 to 80 mm in three days above 1,800 m (record 0.076) | 0.228 | <= 0.152 |
| K5a | the same, storms of 80 mm and more (record 0.210) | 0.348 | 0.168 to 0.294 (0.8 to 1.4 of the record) |
| K5b | late: share at 80 mm and more over share at 30 to 50 mm (record 3.8) | 1.7 | >= 2.5 |
| K6 | share of May and June in the model's ten-year floods above 1,800 m (record 0.31) | 0.07 | 0.19 to 0.43 |
| K7 | hit rate and false alarm ratio above 1,800 m | 0.387, 0.545 | hit not below, false not above now |
| K8 | mean KGE above 1,800 m, 1963 to 2023 | 0.681 | >= 0.671 |

**H, the 70 unseen gauges, one run, new form against the present form (number 94) on the same gauges.** Statistic by rank as in section 24.

| No. | Criterion | Limit |
|---|---|---|
| H1 | hit rate, 19 gauges of 1,800 m or more | higher by >= 0.04 |
| H2 | false alarm ratio, the same | lower by >= 0.04 |
| H3 | share of May and June among the model's floods, less that of the record | within 0.12 |
| H4 | KGE, the 13 discharge gauges of these, mean change over both periods, each limited to 0.5 | >= -0.02 |
| H5 | Q95 error, the same gauges, mean change | <= +0.030 |
| H6 | hit rate and false alarm ratio of the 51 gauges below 1,800 m | each not worse than 0.02 |
| H7 | runoff share of storms of 30 to 80 mm at the 13 discharge gauges, model less record | at most half of the present form's |

H1, H2 and H7 ask for an improvement, the others guard. Power of H1 and H2 as in section 25: resampling error 0.034, so no gain passes 12 %, a gain of 0.10 96 %. Half of a gain of 0.04 would pass about 3 times in 10; a miss is therefore no proof that the form is worse.

**P.** The season benchmark on Austria is at most 5 % slower.

## 32. Rules

The choice uses the known gauges only: of the forms that hold all of K, the one with the largest hit rate less false alarm ratio above 1,800 m. It is frozen by a commit with checksums; then one call prints H. The form becomes the default only if all of K, H and P hold. No second form at the unseen
gauges and no tuning after the test; after it the 70 gauges are spent. If no form holds K, the round stops, the gauges stay closed and the default does not change. The protocol is not amended after its commit.

## 33. Result: no form holds all of K, the unseen gauges stay closed

Protocol 62f14d2b, code 1f3c4bba. 27 of the 40 allowed forms were run (`forms.txt`, `forms-out.txt`), four of them with the fits that leave river systems out (of 10 allowed; `k5-out.txt`). Without late ground, and with a share of 0, the flow of all
1,216 units in 1961 to 2023 is that of the present form bit for bit. All four forms melt with 4.8 mm/K on the late ground.

| No. | Limit | Now | **a6**: 1,600 m, 100 mm, n 2, 20 days | d1: 1,600 m, 100 mm, n 1, k1 | c6: 1,600 m, 50 mm, n 3, k1 | c3: 1,800 m, 100 mm, n 3, 20 days |
|---|---|---|---|---|---|---|
| K1 | fourteen criteria | all | 13, **A3 missed** (0.743, limit 0.75) | 13, **A3** (0.748) | 13, **A3** (upper quartile 1.312, limit 1.25) | 13, **A3** (0.742) |
| K2a | 0.75 to 1.35 | 1.54 | 1.29 | 1.25 | 1.31 | **1.38** |
| K2b | 1975, 2009, 2023: 25, 22, 24 | 25, 22, 33 | 25, 20, 22 | 23, 19, 23 | 23, 19, **26** | **28**, 21, 23 |
| **K3** | 2005 >= 48 | 50 | **44** | **45** | **46** | **44** |
| K3b | 2002, 2013, 2021: 139, 87, 9 | 141, 89, 11 | 139, 90, 11 | 141, 90, 12 | 144, 91, 12 | **138**, 89, 12 |
| K4 | <= 0.152 | 0.228 | 0.134 | **0.161** | **0.179** | 0.138 |
| K5a | 0.168 to 0.294 | 0.348 | 0.294 | **0.321** | **0.370** | 0.287 |
| K5b | >= 2.5 | 1.7 | 2.70 | **2.36** | 2.52 | **2.50** (below the limit unrounded) |
| K6 | 0.19 to 0.43 | 0.07 | 0.29 | 0.25 | 0.20 | 0.31 |
| K7 | 0.387, 0.545 | | 0.397, 0.532 | 0.420, 0.503 | 0.435, 0.482 | **0.385, 0.555** |
| K8 | >= 0.671 | 0.681 | 0.735 | 0.713 | 0.673 | 0.738 |

The fourteen criteria of a6 (present form in brackets): A1 0.540 (0.532), A2 0.452 (0.450), A3 0.955 with quartiles **0.743** and 1.164 (0.977; 0.752, 1.193), A4 1.57, 2.41, 1.80 (1.51, 1.90, 1.87), B1 +0.131 (+0.135), B2 +0.124 (+0.115), B3 +0.044 (+0.033),
B4 -0.027 (-0.013), B5 -0.003 (-0.016), B6 +0.026 (+0.039), G1 -0.010 (-0.010), G2 -0.008 (-0.007), G3 -0.027 (-0.012), G4 +0.031 (+0.033).

By section 32 the round stops: **nothing was frozen, H and P were not run, the 70 unseen gauges are still unspent, and the default does not change.** 13 allowed forms were not run: with a capacity of 100 mm or more no form with the
melt of the donor kept more than 43 floods of 2005 in the full fit (now 45), and with 50 mm or the old melt none came near K4 and K6 together.

**What the late store does.** a6 holds nine of the eleven lines of K. It cuts the runoff of ordinary storms from three times the record to less than twice, lowers the gauges above the 30-year flood of 2023 from 33 to 22 (record 16), brings the high floods of May and June back
and raises the mean KGE above 1,800 m by 0.054, without a loss of low flow. It is better than every form of round 4 that kept the response (K4 0.135 there with 42 floods of 2005 and a hit rate of 0.370).

## 34. Why August 2005 does not come from a runoff store

`inn.py`, `lost5.py`, `ev05.py`. The loss is one flood at the five gauges of the upper Inn (3,842 to 9,310 km2), which lie one below the other; they count as five. The present form has them at 10.8 to 11.8 years, just above the line; the record at 25 to 41 years.

| Gauge, 23 August 2005 | Rain, mm | Runoff share: record, present, a6 | Rise of the peak, mm/d: record, present, a6 |
|---|---|---|---|
| 201319 | 109 | 0.24, 0.21, 0.21 | 14.8, 8.9, 9.4 |
| 201459 | 100 | 0.24, 0.19, 0.20 | 14.2, 7.9, 8.8 |
| 201681 | 96 | 0.28, 0.28, 0.25 | 11.9, 9.3, 9.4 |
| 201889 | 94 | 0.34, 0.31, 0.28 | 13.6, 9.8, 9.7 |

- **The volume was ordinary.** Section 28 gives 0.24 for storms of 100 to 120 mm; the late store gives 0.20 to 0.28 here, 0.8 to 0.9 of the record. The assumption of round 4, that 2005 needs much runoff from a great storm, does not hold.
- **The rise from the flow before grows with the late store at three of the four gauges**; what falls is the flow before the storm and, through the melt in June, the whole curve moves (the ten-year flood of the Inn rises by up to 8 %). The present form reaches ten years with a base flow that is too high.
- **The peak was sharp**: 17.7 mm on one day at 201459, of which 3 mm base flow, while the storm brought 24 mm of runoff in six days. At Galtür 62 % of the rain of three days fell in twelve hours (30 % in 2023, 49 % in 2020), at Pitztaler Gletscher and Obergurgl 41 and 48 %, which is not unusual. So short rain explains a part at most, and only four stations have hours.
- **The same gauges rise too much in other storms**: 1985 by 1.8 to 2.5 times the record in a6, 2020 by 1.5 to 1.7 times. Any stronger answer that lifts 2005 lifts these more, and they set the ten-year flood that 2005 is measured against.

A store cannot tell 2005 from 1985 and 2020: the rain of three days is of the same size (83 to 120 mm). What differs is where and in which hours it fell, that is the rain over western Tyrol and the routing within a day, not the storage.

**What would help next**, in this order; each needs a protocol of its own:

1. The count of K3 by flood and river system instead of by gauge (five nested gauges are one flood of one river), fixed before the next fit. That is a change of a limit after a miss, so it is for the coordinator to decide and not for this round. It would not by itself pass a6: A3 is missed by 0.007.
2. The precipitation factors fitted again with the late store: A3 is a matter of the level of the smaller maxima, and the factors were fitted to the old response. This round had excluded it.
3. The rain of 1985, 2005 and 2020 over the upper Inn against the rain gauges, day by day.

The 70 gauges of section 24 can serve that round. The code stays as an option of `country run` (`--late-ground`), off by default; packages, saves and the game do not know it.

## Sources

Gandin, L. S. (1965): Objective analysis of meteorological fields. Leopold, L. B., Maddock, T. (1953): The hydraulic geometry of stream channels, USGS Professional
Paper 252. Hosking, J. R. M., Wallis, J. R. (1997): Regional frequency analysis. The studies of section 3 are named there. Rogger, M., et al. (2012): Step changes in the flood frequency curve: process controls,
Water Resources Research 48, W05544. Tromp-van Meerveld, H. J., McDonnell, J. J. (2006a, b): Threshold relations in subsurface stormflow, Water Resources Research 42, W02410 and W02411. Staudinger, M., et al. (2017): Catchment water storage variation
with elevation, Hydrological Processes 31, 2000-2015. Müller, T., et al. (2022): Hydrology and Earth System Sciences 26, 6029-6054. Moore, R. J. (1985): The probability-distributed principle and runoff production at point and basin scales, Hydrological Sciences Journal 30, 273-297.
