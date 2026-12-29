# Power stations at warm rivers: output that the discharge limits cost (protocol of 2026-12-28)

Sections 1 to 4 were written and committed before the fit and before any value of the test season was read. The question comes from section 2.4 of
`water-demand-round-2.md`, which had left the link out without a test. The owner has since asked for an attempt with a protocol and a test of its own.
Program: `pipeline/cooling_limits_test.py` (`fetch`, `fit`, `power`, `test --open-the-seal`).

## 1. The law

A station may warm the river only by a permitted number of degrees, and the mixed water below it may not exceed a permitted temperature. When the river is warm or low, the station lowers its output.

- Warming of the mixed river at full output: `w = 2 P / (4.186 Q)`, `P` in MW, `Q` in m3/s. A station gives twice its electricity to the cooling water (efficiency 33 %); one with cooling towers sends 5 % of that to the river.
- Room: `r = min(T_max - m - T, W_max)`, with `T` the river above the station, `T_max` and `W_max` the limits of the permit, and `m` a margin for the hours of the day and for the caution of the operator.
- Share of the output that is lost: `1 - r / w`, between 0 and 1. In a station with both kinds of cooling the reactors without towers go down first.

`m` is the only constant fitted to losses. River temperature is not published for the season of the test, so the test also needs a law for it: linear in the smoothed air temperature (5 and 30 days), the logarithm of the flow and the season,
fitted for each station. The game does not need this second law, because it simulates the river temperature itself.

## 2. Data

| Part | Source | Use |
|---|---|---|
| Yearly losses for environmental limits, France, 2000 to 2022 | EDF, note on the summer of 2022, chart read by eye | fit of `m` (sum of the 23 years) |
| River temperature 2008 to 2017 at Saint-Sorlin, Saint-Vallier, Pierrelatte, Lamagistere | Hub'Eau, Licence Ouverte 2.0 | fit of the river law, error on years left out |
| Daily flow, daily air temperature | Hub'Eau; Meteo-France (data.gouv.fr), Licence Ouverte 2.0 | both; 2026 sealed |
| Messages of unavailability of EDF by reactor, summer 2026 | opendata.edf.fr, Licence Ouverte 2.0 | **unseen test** |
| Limits of Bugey, Saint-Alban, Tricastin, Golfech, first level, summer | ASNR, technical note of July 2025 | input |

No table is shipped. Known before the test: headlines of search results said that some French reactors reduced their output in the heat of 2026. No amount, day or station of the four was read
from the messages; their distinct texts were read with the digits masked, to write the parser.

Limits of the data, known now: the yearly record holds all river stations, the law only the four with a published limit of the temperature; the easier second level of the permits and the exceptions of 2003, 2006 and 2022 are left out; for Tricastin
the limits hold for the canal, the flow is that of the whole river.

## 3. Test

Season 1 June to 30 September 2026, the four stations, by day. Record: MW not available with the cause "Causes externes liees a l'environnement", last version of each message, less what is out of service for other causes at the same hour.
Law: mean loss over the error of the river temperature, times the share of the station that is in service.

| | Criterion | Limit |
|---|---|---|
| L0 | station days with a loss | at least 10, otherwise the season cannot decide and nothing is concluded |
| L1 | sum of the law over sum of the record | 0.4 to 2.5 |
| L2 | chance that a station day with a loss has a higher value of the law than one without (area under the curve) | from the rule below |
| L3 | that area, less the area of the mean loss of the law for the same station and day of the calendar in the years before | from the rule below |

L3 asks whether the weather of the year matters beyond "summer at this station". Rule for the limits of L2 and L3, applied to the weather of the summers 2015 to 2025 before the test: the first pair, in the order L3 0.10, 0.05, 0.02 and within each L2 0.90, 0.85, 0.80, 0.75, that a true
law passes together with L1 in at least 80 % of the readable seasons. The test does not run if no pair does, or if a law with a quarter or four times the loss passes all three in more than 35 %.

## 4. Decision

- **L1, L2 and L3 hold**: the link is built and on by default. The loss of a station lowers the thermal generation of its season in the electricity mix; other sources and imports close the gap. The game takes the form and `m` from here, `T_max` 28 degrees from `outage.toml`,
  and `W_max` 3 K, the limit of Saint-Alban. Austrian permits by station are not published as a table; both numbers are marked as estimates.
- **One of them fails, or the test does not run**: the link stays off, the default run stays as it is, and the missing data are named.
- **L0 fails**: as before, off; the next summer can be read with the same constants.

One test, no change of a constant or a criterion afterwards. Expected effect in Austria: small. The river is at most 24.8 degrees up to 2023 and 27.2 by 2100, so mainly the low flow of the Mur at Mellach can matter.

## 5. Fit and freeze (development data only)

Constants: `regions/austria/cooling_limits.json`. Margin 0.6 K (17.3 TWh for 17.2). Error of the river temperature on years left out: Bugey 1.33 K, Saint-Alban 2.69, Tricastin 1.02, Golfech 0.91.

Weak points, written down before the test and left as they are, because the protocol names no rule for them:

- The single years fit badly: correlation 0.68, 0.40 without 2003. The law gives 2.4 TWh for the 5.4 of 2003 and 2.4 for the 0.5 of 2022, when the exceptions of the authority were in force.
- The gauge below Saint-Alban (06104000) is probably faulty from August to October 2013: October has 9.9 degrees, the other years 15 to 19. The period was not taken out, and it explains most of the error of 2.69 K. The law therefore
  smears the losses of this station over too many days.

| Law, on the weather of the summers 2015 to 2025 (40 draws each) | L1 | L2 | L3 | all |
|---|---|---|---|---|
| true | 0.98 | 0.92 | 0.90 | **0.86** |
| river 2 K colder than the law thinks | 0.76 | 0.85 | 0.52 | 0.45 |
| river 2 K warmer | 0.05 | 0.08 | 0.60 | 0.01 |
| a quarter of the loss | 0.12 | 0.91 | 0.89 | 0.07 |
| four times the loss | 0.28 | 0.90 | 0.86 | 0.23 |

The rule of section 3 gives the limits **0.90 for L2 and 0.05 for L3**, and the test may run. The power assumes that the form of the law and the published limits are right.

The first start of the test stopped in the reader of the messages before it computed or printed anything: rows of the type "Chronique" (schedules of the least power and of the reserve) have no capacity. They are not
unavailabilities and are now skipped. Law, constants, limits and the definition of the record are unchanged.

## 6. Result: missed, and the record did not hold the summer

| | Result | Limit | |
|---|---|---|---|
| L0 | 14 station days with a loss, all at Saint-Alban from 17 to 30 September | 10 | readable by the rule |
| L1 | law 8.5 TWh, record 0.46 TWh, ratio 18.6 | 0.4 to 2.5 | **missed** |
| L2 | area 0.76 | 0.90 | **missed** |
| L3 | 0.24 below the calendar | 0.05 above | **missed** |

**Decision by section 4: the link is off and not built.** The test was run once and is not repeated.

What it is worth: little, in either direction. After the test the messages were counted by the month of their end. **The published file keeps only messages that ended in the last three months**: the earliest end is September 2026, so a reduction that began and ended
in June, July or August is not in it. The record of zero at Bugey, Tricastin and Golfech in these months is a gap and not a measurement, and L0 did not catch this. A count of the months of the end, which reveals no loss, would have shown it before
the freeze. This is an error in the preparation of the test. The question of the heat losses is therefore open and not refuted; the test has no power for it, whatever section 5 says.

What the record does show, for September and October only: the losses then came with low flow and not with heat. Chooz on the Meuse lost 5.1 TWh in the season (83 station days), Saint-Alban 0.46, Cattenom 0.15, Bugey 0.10
(there after the last day with a published flow, so outside the 112 days of the test). The law has no rule for a least flow. A next attempt needs one.

Two more limits: Bugey has 112 of the 122 days, and the limits of the law hold for four stations only.

## 7. What a next attempt needs

1. A complete archive of the messages by reactor for the summers 2015 to 2026: RTE data portal, ENTSO-E Transparency Platform or EEX (all with registration). Or a monthly copy of EDF's file from May 2027 on, which needs no registration.
2. The least flow in the permits, as a second rule beside temperature and warming.
3. For Austria: the permits by station (limits of temperature, warming and flow) and any recorded reduction. The river at Austrian stations stays below 28 degrees to 2100, and the stations get at least 99.7 % of their water, so the effect in the game would be small.

`regions/austria/cooling_limits.json` serves the program only; the game does not read it.
