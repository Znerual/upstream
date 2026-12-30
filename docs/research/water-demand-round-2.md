# Water of industry and power stations, food price spikes, air conditioning: second round (protocol of 2026-12-28)

Sections 1 to 5 were written and committed before the constants were frozen and before any unseen value was read. The first round is in
`industrial-water.md` and `food-spikes-heat-pumps.md`; its data are spent and serve here as development data.
Program: `pipeline/water_demand_test.py` (`fetch` splits the tables and prints counts only, `fit` writes the constants, `test --open-the-seal` runs once).

## 1. Why the first round failed

| Part | Structure | Input and record | Power of the criterion |
|---|---|---|---|
| Industrial water follows output (M4, M5) | The elasticity came from one steel works. All branches had one factor, which acted on all places alike. | The Austrian total has 14 yearly values and only 12 yearly changes. In a panel of 11 countries the change of a single country in a single year scatters by 9 % around any law. | M4 rests on one year: the miss of 8.6 points is about one standard deviation of such a change, so M4 could not tell a true law from a wrong one. M5 (better than a constant): in the panel the output explains a real part of the yearly changes, yet it lowers the error of a five-year forecast by only 3 % when it is added to a trend. One country cannot decide that. |
| Place by state (P1) | Output shares cannot give the place: half of the water of the country is one works and its neighbour in Linz. | The places of the works are known. | P1 asked the wrong question. The place is an input from the record (on since round 1); only the *change* may follow the output of the branch. |
| Cooling by year (E1) | Volume proportional to generation. In the panel the elasticity is about 0.4: many stations keep their pumps running at part load. | Seven years. From 1999 to 2002 the volume per MWh rose; after 2019 a plant with about 350 million m3 a year is missing from the survey. That gap stays open: the level after 2019 is a lower bound, and no model fills it. | The limit of 15 % in every single year is as large as the scatter between two years in the panel (10 to 13 %). |
| Food price spikes | see section 2.2 | six events in 64 years | A driver that doubles the odds for each standard deviation passes in 14 % of the cases, one that raises them eightfold in 59 %. |
| Air conditioning | A yearly series of the households for space cooling is an assumption of the reporting offices, not a measurement. | The load of the whole country is measured every quarter of an hour and holds all air conditioning, that of offices and shops included. | Yearly values cannot show a response of a few summer days; daily ones can. |

## 2. Structure, on development data

### 2.1 Water of industry (A) and of power stations (B)

Panel: Eurostat `env_wat_abs`, manufacturing (ABS_IND) and cooling of power stations (ABS_ELC_CL), fresh water, the 13 countries of entry 2026-12-23-14, whose branch water was used before. Driver: production index of manufacturing (`sts_inpr_a`);
generation by fuel (`nrg_bal_peh`), a MWh from gas counted as 0.44 and one from a reactor as 1.3 of a MWh from coal. Countries whose series is a straight line between surveys (Germany, Sweden) are left out by a rule, not by name.

- Slope of the yearly changes of the water on those of the driver, each country with its own mean: **0.33 (0.08) for manufacturing, 0.36 (0.17) for cooling**. By branch (`env_wat_ind`) 0.36 food, 0.61 paper, 0.35 chemicals and refining, 0.40 metals, errors 0.09 to 0.25: not distinguishable, so one value serves all branches.
- 2009 and 2020: output -16 and -5 %, water -7 and -4 % in the mean, fewer in 19 of 25 cases. Austria rose in 2020 as 2 of 13 countries did. Water and output did not part ways in general; one year of one country shows little.
- Trend at constant output -2.5 % a year in the panel, but -0.8 % in Austria (1996 to 2024 at the elasticity 0.33). With these two values every Austrian year from 1996 to 2024 is met within 6.1 %. Austria is spent and proves nothing; it is a condition the law has to meet.

**In the game.** The volume of the last year of the record times `(output of the branch / start)^e`, by works: a steel works follows metals, a paper mill paper, small users the rest of industry, with the Austrian trend. Stations: the volume times `(steam generation of the last four seasons / last year of the record)^e`. The states change
only through their works.

### 2.2 Food price spikes: no mechanism

Drivers looked at on the spent years 1961 to 2024 against the import unit value of the game (deviation from the centred five-year mean, real): world grain price r = 0.33 (a price itself, not a cause), energy -0.17, fertiliser 0.10, harvest of 13 European countries 0.09, harvest of Austria 0.26 with the wrong sign (good
harvests go with high prices). The harvest is the only one that the game simulates, and it is the one without effect. World stocks, export bans, exchange rates, gas and fertiliser prices have no path in the game, so each would have to be drawn at random itself: that moves the dice and adds no cause.
All years of the record are spent, other countries share the same world price and are no independent evidence, and the power is as in section 1. **No test is run; the constant chance stays.** A world food crisis fits the game as a scenario or a dated event with a stated cause, not as a law.

### 2.3 Air conditioning (C)

Daily load of Austria (energy-charts.info), 15 May to 15 September 2015 to 2019, against the temperature of seven cities weighted by people, with year, weekday, holiday, season and cold days accounted for: **+0.59 % (0.17) of a day's load for each cooling degree day** (mean of the day minus 21 °C from 24 °C on). On the game's own weather
the value for 2016 to 2019 is 1.05 % (0.20), because its cells are cooler than the cities. The table of today (`cooling_share` 0.001) implies 1.10 %: **the size for today's climate is right**, though its sources were estimates. What it lacks is the growth of the stock.

20 countries, monthly consumption May to September 2008 to 2020 (`nrg_cb_em`) against cooling degree days (`nrg_chdd_m`): the response per degree day rises with the climate, from about 1.8 % at 20 to 30 degree days a year to 3.5 to 4.8 % in Italy, Croatia and Greece: `r = 0.0165 + 0.000074 C`, with `C` the mean yearly degree days, at most
320 (saturation: Malta and Cyprus are not above that). So a warmer country owns more devices. In the game `C` is the mean of the last ten summers of its own weather; Eurostat's degree days are 0.605 of the game's (r 0.99, 2005 to 2023).

### 2.4 Stations short of cooling water (D)

Later the same day the owner asked for an attempt with its own protocol and test: `cooling-limits.md` (missed; the public record turned out not to hold the summer).

The missing link: a station short of cooling water should generate less. Checked before building it (one campaign without decisions, 1998 to 2100, `works_run`):

- **Quantity.** The stations get at least 99.7 % of their water in every season, because the large ones stand on the Danube.
- **Heat.** The highest river temperature at any station is 24.8 °C up to 2023 (24.3 °C on the Danube in 2003 and 2015) and 27.2 °C by 2100. The usual limit of the permits, 28 °C (`outage.toml`), is **not reached in any season**. Only at Mellach on the Mur, where a full
  block warms the low flow of 30 m3/s by 4 to 5 K, would a rule on the mixed river bind, on hot days late in the century, when the station rarely runs.
- **Record.** No Austrian curtailment for cooling water was found, by year or by plant. In France the losses for river temperature were about 0.2 % of the nuclear generation in the mean of 2000 to 2022 and 1.3 % in 2003 (read from the chart in EDF's note on the summer of 2022). The same shares of Austria's
  thermal generation are 15 and 100 GWh a year, 0.02 and 0.15 % of the consumption. The German indicator (UBA, EW-I-3) refuses programs.

**Decision: not built, and no test is spent on it.** A rule with the limit of the permits would do nothing in the game, and a rule that does something would contradict the record. The outage model keeps its own rule for hot, low rivers. The unavailability messages of EDF by plant for 2026 (open data, Licence Ouverte 2.0) were
downloaded, split off unread and stay unseen for a later test, for example for a region with stations on small rivers.

## 3. Unseen data

| Part | Unseen | Seen of it before |
|---|---|---|
| A, B | `env_wat_abs` of the countries outside the panel. By the rules of the program (yearly record, at least 20 or 100 million m3, at least 8 changes): Bosnia and Herzegovina, Estonia, France, Hungary, Latvia, Lithuania, North Macedonia, Romania, Slovakia for A; Estonia, France, Hungary, Lithuania, Romania, Ukraine, United Kingdom for B | the years that have a value; no value |
| C | load of Austria 2021 to 2026; monthly consumption of 20 countries 2021 to 2025 | that values exist |

Germany's Länder were considered for A: the Destatis survey runs every three years, so it holds no yearly changes, and the archive of its older reports refuses programs.

## 4. Criteria and power

`se` is the larger of two standard errors (independent years; clusters by country). "Wrong" laws are those that a player would notice: no response, a response more than twice as large, full proportionality.

| No. | Criterion | True law passes | Wrong law passes |
|---|---|---|---|
| A1 | slope over the unseen countries: above 0 by 1.64 se, and between 0.4 and 2 times the frozen elasticity | 0.91 | none 0.07; 2.2 times 0.37; proportional 0.00 |
| A2 | water five years ahead with elasticity and trend (-2.5 % a year): mean error below that of a constant | 1.00 | proportional 0.00; wrong sign of the trend 0.00; trend without response 0.98 |
| B1 | as A1 for the cooling water | 0.97 (0.64 if the countries differ as in the panel) | none 0.04; 2.2 times 0.29; proportional 0.01 |
| B2 | as A2 without a trend | 0.95 | proportional 0.37; no response 0.00 |
| C1 | Austria 2021 to 2026: response above 0 by 1.64 se, and between 0.5 and 1.75 times that of 2015 to 2019 | 0.95 | none 0.04; twice 0.19; 2.5 times 0.00 |
| C2 | 20 countries 2021 to 2025: the law of the climate has a smaller weighted error than one response for all | 0.84 | one response for all 0.15; half 0.27 |
| C3 | mean size in the 20 countries between 0.65 and 1.5 times the law | 1.00 | twice 0.00; half 0.14; none 0.00 |

The powers come from 2,000 to 4,000 draws of the development countries and their residuals; they are optimistic, because the forms were chosen on the same data. A2 does not test the response (a trend alone passes); A1 does.

## 5. Decisions, fixed here

1. **A on** (`couplings.works_water`, industry) if A1 and A2 hold. **B on** (stations) if B1 and B2 hold. Each has its own switch.
2. **C on** (response of the electricity demand grows with the climate) if C1, C2 and C3 hold. If C1 holds and C2 or C3 fails, `cooling_share` stays as it is, now with a measured size.
3. What fails stays off, and the default game is then the same as main.
4. The test runs once. No constant, rule or limit changes after the freeze, and this text gets no amendment after its commit.

What the tests do not show: the place of the water by state (an input), the trend of Austria after 2024 (fitted on spent years), and the level of the cooling water after 2019 (a gap in the survey).

## 6. Licences

Eurostat, energy-charts.info (Fraunhofer ISE) and GeoSphere Austria: CC BY 4.0. EDF open data: Licence Ouverte 2.0; the note of EDF on the summer of 2022 is cited for single figures. No table of these sources is committed, only constants.

## 7. Result (freeze `977aaac5`, one run)

| No. | Result | Limit | |
|---|---|---|---|
| A1 | slope 0.06 (error 0.11) over 9 countries, law 0.33; by country -1.66 to 0.46, near 0.33 only in Bosnia, Latvia and Lithuania | above 0 by 1.64 se, 0.13 to 0.66 | **missed** |
| A2 | error five years ahead 0.365, constant 0.370; trend alone 0.359 | below the constant | met |
| B1 | slope 0.59 (error 0.12) over 7 countries, law 0.36; every country between 0.34 and 0.98 | above 0 by 1.64 se, 0.14 to 0.72 | met |
| B2 | error five years ahead 0.360, constant 0.460 | below the constant | met |
| C1 | Austria 2021 to 2026: +0.75 % (0.10) of a day's load per degree day of the cities, law 0.59 % | above 0 by 1.64 se, 0.29 to 1.03 % | met |
| C2 | 20 countries: weighted error 45.9, one response for all 62.1 | smaller | met |
| C3 | mean size 1.36 times the law | 0.65 to 1.5 | met |

**Decisions by section 5.** A stays off: the water of industry keeps the volume of the record, and the link stays a shadow. B and C go on by default.

**Reading.**
- *Industry.* The response found in the 13 countries of the panel (0.33, four standard errors from zero) does not exist in nine others. So it was no general law but a property of the panel. Two rounds with different records now say the same: the yearly water of a country's works is not predictable from its output,
  and the response, if there is one, is too small to matter next to the scatter. A third round on national totals would not help; see section 8.
- *Stations.* The response is there in every unseen country, and rather stronger (0.59) than the frozen 0.36. The constant stays 0.36, as frozen, so the game shows too small a change rather than too large a one.
- *Air conditioning.* All unseen responses lie above the law in the mean (1.36), Austria's by 1.28: the stock of devices grew faster after 2020 than the climate alone explains. The frozen law is therefore low. Greece (0.084 against 0.040) carries much of C3.

**An error of the implementation, found after the test and corrected.** Section 2.3 converts the degree days of the game into those of Eurostat with 0.605. That factor belongs to the units of Austria. The first version in the game took the weather links' own mean, which weights every unit of the map by its household
demand; 44 % of that weight lies abroad, and the normal is 25 instead of 33 degree days. The response came out about a quarter too small. The rule now reads the units of the country alone. No constant, criterion or test value changed: the test ran on the data of Eurostat, energy-charts and GeoSphere, not on the game's weather. The old rule keeps its mean over all units.

## 8. Data that a further round needs

1. **Industry**: yearly water and output of single works, not of countries. Austria: the survey of Statistik Austria (Gütereinsatzstatistik, about 2,700 plants) by branch and state for the years 2008 to 2022, on request. Germany: the older reports of the survey of non-public water supply by branch and state (the archive refuses programs; a
   person can download them).
2. **Cooling water**: the name of the plant that left the Austrian survey after 2019 and its volume, on request from Statistik Austria.
3. **Curtailments**: the yearly values behind the indicator EW-I-3 of the German Umweltbundesamt (download by hand), and the unavailability messages of APG or the EEX platform for Austrian stations (registration).
4. **Food prices**: a path of world stocks or harvests that the game would have to simulate first; more years of the record do not help within a decade.
