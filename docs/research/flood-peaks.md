# Flood peaks of the country model: evidence, protocol and results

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
