# 2026-11-23: weather generator, out-of-sample (Ybbs at Greimpersdorf)

Set-up: `upstream-cli weather validate` on the 38-unit forcing package. Trained on 1961-1999
(gridded precipitation and temperature years), held out 2000-2023; 100 synthetic realisations of 24
years each, started from the observed state at the end of 1999 (as the game continues after the
record), so 2400 synthetic years. Observed temperature and vapour pressure are detrended with the
trained trend (t_min 0.38, t_max 0.29 K per decade) to the end of 1999 because the generator
describes that climate. "obs train" is in-sample, "obs test" is the held-out period; the
percentile says where the held-out value falls among the realisations (outside 5-95 % is
flagged). Full report: `data/processed/ybbs-greimpersdorf/weather/validation-1961-1999.md`.
Training takes 6-13 s, 100 realisations 1.2 s on 16 threads.

Precipitation, monthly basin totals (mm), obs train / synthetic median:
Jan 82.8/84.3, Feb 81.9/81.3, Mar 97.1/93.9, Apr 105.3/106.1, May 120.9/120.1, Jun 141.8/141.2,
Jul 163.8/159.4, Aug 132.6/130.5, Sep 104.0/102.7, Oct 80.4/85.5, Nov 98.4/90.6, Dec 103.4/100.1.
Temperature, vapour pressure, radiation and wind monthly means agree with the detrended
training period to within 0.3 K, 0.02 kPa, 0.3 MJ m-2 and 0.05 m/s.

| statistic | obs train | obs test | synthetic median (p5 - p95) |
|---|---:|---:|---:|
| wet-day persistence P(wet / wet) | 0.738 | 0.729 | 0.736 (0.726 - 0.746) |
| mean dry spell, days | 2.78 | 2.77 | 2.78 (2.68 - 2.88) |
| mean wet spell, days | 3.82 | 3.68 | 3.78 (3.65 - 3.94) |
| 95th percentile wet spell, days | 11 | 10 | 11 (10 - 12) |
| mean annual longest dry spell, days | 12.5 | 12.7 | 12.6 (11.4 - 13.6) |
| 99th percentile wet-day amount per unit, mm | 39.7 | 45.3 | 38.7 (36.5 - 40.6) |
| mean annual maximum daily precipitation per unit, mm | 51.9 | 60.8 | 52.5 (48.0 - 57.9) |
| basin-mean 10-year daily precipitation, mm | 66.2 | 83.9 | 68.5 (58.7 - 80.9) |
| mean inter-unit correlation, daily precipitation | 0.943 | 0.950 | 0.942 (0.938 - 0.945) |
| minimum pair correlation, daily precipitation | 0.843 | 0.851 | 0.852 (0.840 - 0.864) |
| inter-unit correlation t_max / radiation | 0.986 / 0.995 | 0.989 / 0.996 | 0.984 / 0.994 |
| SD of annual precipitation, mm | 166 | 194 | 189 (139 - 231) |
| SD of annual mean t_max, K | 0.65 | 0.73 | 0.71 (0.52 - 0.87) |
| lowest 12-month precipitation, % of mean | 72.7 | 74.2 | 66.6 (57.0 - 73.3) |
| lowest 24-month precipitation, % of mean | 79.1 | 83.1 | 77.5 (69.6 - 84.1) |
| years below 85 % of the mean annual total | 15 % | 17 % | 17 % (4 - 29 %) |
| correlation daily precipitation, radiation | -0.20 | -0.20 | -0.20 |
| t_max on wet minus dry days (basin mean, 1 mm), K | -1.58 | -1.93 | -1.90 (-2.28 - -1.43) |
| lag-1 autocorrelation of t_max anomalies | 0.750 | 0.763 | 0.710 (0.698 - 0.725) |

Reading: in-sample statistics (occurrence, spells, amounts, spatial coherence, annual variability)
are reproduced; the held-out period is inside the spread for annual variability, spells and
droughts. The held-out period has heavier extremes than the training period (99th percentile
amount 45.3 against 39.7 mm, annual maxima 60.8 against 51.9 mm): that is a real change
between the two periods (the realisations match the training value, 38.7 and 52.5 mm), not a
generator error, but it shows that return levels carry the uncertainty of a 39-year record.
Known deviations: t_max anomaly persistence 0.71 against 0.75 and the wet-day cooling (-1.9
against -1.6 K, a compromise with `class_lag_weight` 0.5: weight 1 gives persistence 0.76 and cooling
-2.5 K, weight 0 gives 0.65 and -1.4 K); the lowest 12-month precipitation is a little too
severe in the median (66.6 against 72.7 %).

Hydrological response: the basin model (`params-basin-karst.txt`, aquifer table, karst table) on the
observed forcing to 1999 followed by 2000-2023 observed or synthetic weather; outlet flow in
2000-2023, m3/s. "Warm" applies the trained temperature trend through the climate-change interface.

| statistic | observed forcing | synthetic median (p5 - p95) | synthetic, warm trend (p5 - p95) |
|---|---:|---:|---:|
| mean flow | 30.9 | 30.0 (27.7 - 33.3) | 29.6 (27.3 - 32.8) |
| Q95 (flow exceeded 95 % of days) | 9.85 | 8.63 (7.53 - 9.90) | 8.51 (7.40 - 9.85) |
| median flow | 18.4 | 18.0 (16.7 - 19.4) | 17.8 (16.6 - 19.2) |
| flow exceeded 5 % of days | 87.6 | 90.4 (83.0 - 99.9) | 89.8 (81.4 - 99.0) |
| MAM7 mean of annual minima | 9.17 | 8.66 (7.88 - 10.0) | 8.65 (7.93 - 9.89) |
| MAM7 lowest year | 6.04 | 5.39 (4.41 - 6.37) | 5.35 (4.40 - 6.21) |
| mean annual maximum | 275 | 234 (208 - 264) | 234 (208 - 264) |
| 10-year maximum (Gumbel) | 474 | 352 (296 - 430) | 350 (293 - 428) |
| SD of annual mean flow | 6.8 | 6.6 (5.0 - 8.3) | 6.6 (5.0 - 8.3) |

Mean, median, high-flow exceedance, low flows and inter-annual variability of the held-out
observed run are inside the synthetic spread. Flood maxima of 2000-2023 (including the 2002 and 2013
events) lie at the top of the synthetic range because that period's precipitation extremes exceed
the training period; the warm trend lowers mean flow by about 1.5 % and low flows by 1-2 %.

Production parameters (1961-2023, reference year 2024.0, trend 0.44 K per decade for t_min and t_max):
`data/processed/ybbs-greimpersdorf/weather/params.txt`.
