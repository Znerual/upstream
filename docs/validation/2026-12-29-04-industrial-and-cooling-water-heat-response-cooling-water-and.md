# 2026-12-29: Industrial and cooling water, heat response: cooling water and heat response passed, industry and discharge limits missed

Protocol `b2986f27`, constants frozen in `977aaac5`, one test (`pipeline/water_demand_test.py test --open-the-seal`), result `9fdc8486`. Diagnosis, structure, data and limits: `docs/research/water-demand-round-2.md`. Branch `game/water-demand-links-2`. The first round is entry 2026-12-28-09.

**Test on data of countries and years that no fit had used**

| No. | What | Result | Limit | A true law passes | |
|---|---|---|---|---|---|
| A1 | Water of industry on output, yearly changes, nine countries | slope 0.06 (error 0.11), law 0.33 | above 0 by 1.64 errors, 0.13 to 0.66 | 91 % | **missed** |
| A2 | The same five years ahead | error 0.365, constant 0.370 | below the constant | 100 % | met |
| B1 | Cooling water on steam generation, seven countries | slope 0.59 (0.12), law 0.36 | above 0 by 1.64 errors, 0.14 to 0.72 | 97 % | met |
| B2 | The same five years ahead | error 0.360, constant 0.460 | below the constant | 95 % | met |
| C1 | Load of Austria per cooling degree day, 2021 to 2026 | +0.75 % (0.10), law 0.59 % | above 0 by 1.64 errors, 0.29 to 1.03 % | 95 % | met |
| C2 | Response that grows with the climate, 20 countries, 2021 to 2026 | weighted error 45.9, one response 62.1 | smaller | 84 % | met |
| C3 | Size over the law | 1.36 | 0.65 to 1.5 | 100 % | met |

A law without any effect passes A1, B1 and C1 in 4 to 7 % of the cases. Trend alone passes A2 in 98 %, so A2 says little about output.

**On by default.** The cooling water of the power stations follows the steam generation of the last four seasons to the power 0.36 (`couplings.works_cooling`). The electricity demand answers a cooling degree day with a share that grows with the mean of the last ten years (`[weather.cooling_growth]`).
**Off, a shadow.** The water of industry by output (`couplings.works_water`), failed for the second time. **No test.** Food price spikes: a driver that doubles the odds for each standard deviation would pass in 14 % of the cases, and no driver that the game simulates explains the record; the spikes are now a labelled scenario card (class C, the next entry).
**Not built.** Less thermal generation when a discharge limit binds. It had a protocol (`d4703722`), a freeze (`f1a12551`) and one test of its own on the summer of 2026 (`docs/research/cooling-limits.md`):

| No. | What | Result | Limit | A true law passes | |
|---|---|---|---|---|---|
| L1 | Loss of the law over the recorded loss, four French stations | 18.6 (8.5 against 0.46 TWh) | 0.4 to 2.5 | 98 % | **missed** |
| L2 | Station days with a loss ranked above those without | 0.76 | 0.90 | 92 % | **missed** |
| L3 | The same, less the calendar of the station | -0.24 | 0.05 | 90 % | **missed** |

The test decides nothing about heat: the published file keeps the messages of the last three months only, so June to August are missing from the record. This was found after the test. In Austria the effect would be small: the stations get at least 99.7 % of their water in every season to 2100, and no river at a station reaches the usual limit of 28 °C (highest 27.2 °C).

**One error found after the test and corrected** (section 7 of the note): the first version in the game read the degree days of all units of the map, 44 % of whose weight lies abroad, while the conversion of the law holds for the units of Austria. No constant and no test value changed. All runs below were played after the correction.

**Effect** (Austria, seeds 1 to 3 to 2100, against main 4aa0f96c, food card included). Runs without decisions keep every score (49 / 51 / 50 to 2000 / 2050 / 2100). With the script the means are 52.1 / 56.5 / 57.7 against 52.1 / 56.5 / 57.8; the single seeds differ by +0.4, -0.1 and -0.6, because small changes of the approval move elections and laws. GDP changes by less than 0.03 % over any period.

| Without decisions | 2028 to 2050 | 2051 to 2075 | 2076 to 2100 | single season |
|---|---|---|---|---|
| Electricity demand, Austria | +0.004 % | +0.005 % | +0.016 % | -0.26 to +0.18 % |
| Thermal generation, Austria | +0.005 % | +0.016 % | +0.037 % | -2.7 to +19.4 % |
| Electricity demand, Ybbs at Greimpersdorf | -0.07 % | -0.10 % | -0.16 % | -1.4 to +0.1 % |
| Electricity demand, Ybbs at Opponitz | -0.5 % | -1.1 % | -2.2 % | -19.0 to +0.4 % |

At Opponitz the old rule divided by a normal of cooling degree days near zero, so a cold catchment got a large response; the new rule does not. The cooling water of the stations moves by a factor of 0.84 to 1.18 from 2028 on (mean 1.01). The 26 scenario runs of seed 1 keep the outcome of every objective and the points; the only differences are in the ninth digit, in "last ice". The reference table of the campaigns stays as it is.

**Against main of 2026-12-30** (cdb239d1, merged into the branch; seed 1, to 2100, food card included). Without decisions the points of all three packages equal main to 0.1 in every period. Austria: electricity demand +0.004 / +0.005 / +0.016 % (2028 to 2050, 2051 to 2075, 2076 to 2100), thermal generation +0.005 / +0.016 / +0.037 %, GDP within 0.001 %, as in the table above; Ybbs as in the table. Mean approval is 0.1 to 0.2 points lower. With the steady strategy the points are 52.5 / 56.8 / 58.4 against 52.5 / 56.7 / 58.0 in Austria and equal in the Ybbs packages. The Austrian difference is one of paths: small changes of the approval change coalitions and laws. In main a tariff law stays in force, on the branch it does not, so the branch has a household demand 9 % higher in 2076 to 2100. It is no direct effect of the new rules.

**Old saves.** A campaign saved by main before this branch (Austria, spring 2029, CPU path) loads in the build of the merged branch and plays six seasons with outflow, score and facts equal bit by bit to main's own continuation. The hashes of the country and of the whole state differ, as the branch adds to the state. Play time was not measured against main: main has since received a faster hydrology, and the machine was shared.
