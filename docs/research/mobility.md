# Passenger travel, public transport, condition of the lines: data, design, prototype

**In short.** Snow up to 30 cm a day slows Swiss and Finnish railways by 1 to 3 %, German ones by up to 7 % (Swiss and German values converted from delays), and seldom blocks them (section 5, table for the freight model in 5.5). The passenger prototype gets the change by the new line of 2012 right and fails on long trips,
railway-km and commuters between states (section 4). Recommended: a base year from the record, changes from the model, a second purse for transport, twelve levers (section 8). Questions to the owner in section 12.

Phase 0 of the passenger model (owner request of 2026-12-25). It is a study with a Python prototype in the working copy
(`data/logs/mobility/`, not versioned). Nothing in the game uses it yet.

## 1. Protocol of the prototype

Written and committed before the first comparison of the model with a record. Changes after it are listed in section 7 with their reason.

**Model.** Trips of a mean day between the 2,114 municipalities (districts in Vienna), five purposes: work, business, education, private
(shopping, errands, bringing), leisure (with visits). Production: national trips per person and purpose of "Österreich unterwegs" 2013/14
(work by the employed at the residence, business by workplaces, the others by people). Destinations: work and business by workplaces, education and the
others by people plus twice the workplaces. Work is held to the workplaces at both ends. Deterrence `C^-a exp(-b C)` on the generalised
minutes of the best modes (logsum). Modes: walking, cycling, car, public transport (the better of local transport and railway, with access).
Car times: GIP main roads. Railway times: ÖBB GeoNetz 2024 with a speed class per line and waiting from the train counts of Eurostat. Money at the
time values of RVS 02.01.22 (2021): business 38, commuting 14, other 10 EUR per hour.

**Fixed before (estimates, not fitted):** 0.035 per minute as weight of the generalised time in the choice of mode; car 0.11 EUR/km fuel per
vehicle; public transport 0.09 EUR/km; walking 4.5 km/h and cycling 14 km/h.

**Fitted, on Austria as a whole and the city classes only:**

| Parameter | Record |
|---|---|
| `a`, `b` by purpose | trip lengths by purpose, eight classes, Austria |
| constant by purpose of walking, cycling, public transport | trips by mode and purpose, Austria |
| weight of the density of the place (parking, service of public transport) | public transport and car share of Vienna and of the other large cities |

**Held out, reported whatever they are:**

1. Kilometres per person and modal split of the eight states without Vienna; kilometres by mode nationally (the fit uses shares of trips and lengths
   by purpose, not lengths by mode).
2. Commuters between the states and between the municipalities (Statistik Austria 2024).
3. Light vehicles per day at the ASFINAG stations 2024, without any factor. The count has vans and foreign cars, the model has none, so
   a ratio below 1 is expected; stations within 20 km of the border are listed apart.
4. Railway: passengers of the country and kilometres (Eurostat), railway kilometres by state (ÖBB 2025), persons in public transport over the city
   limit of Vienna by corridor (Kordonerhebung 2022).
5. **Natural experiment:** new line Vienna to St. Pölten of December 2012. Record: persons in public transport over the city limit in the corridor St. Pölten,
   2008 to 2010 against 2014, with the corridors Klosterneuburg, Stockerau and Mistelbach as control.
6. Elasticities of the model (fuel price, fare, travel time, frequency) against the literature.

**Success** (stated before): states within 20 % in car kilometres and within 5 points in the share of public transport; correlation of the logarithms
of the commuter flows between states above 0.9; median ratio of the counts away from the border 0.7 to 1.0 and half of the stations within 30 %
of the median; new line: the right sign and between half and twice the measured change less the control.

**Heat and cold.** Triggers from the daily extremes of the game weather in the units along each line. Shapes from abroad, not fitted: odds of a broken rail
+13 % per K colder daily minimum, odds of a buckle +38 % per K warmer daily maximum (Czech Republic 2002 to 2022). One level each is fitted to the
Austrian count of the years 2016 to 2019 (ERA safety indicators); the years 2020 to 2023 are held out. Before 2016 the Austrian count of buckles is four times higher,
probably another definition, so it is not used. Then 2041 to 2060 and 2081 to 2100 with the monthly patterns of the
package and SSP2-4.5.

### Protocol of the delay record (owner request: snow is cleared, a line runs slower or is obstructed for a short time)

Written before the first look at delays together with weather. Records: Swiss actual data (every train and stop, 2018 to 2026), daily weather of
MeteoSwiss; German arrivals 2024 to 2026 (community archive of the DB interface) with weather of the DWD.

- **Unit:** a day and a section between two stops. Measures: delay at arrival, share of trains 3 and 5 minutes late (Swiss and Austrian definitions), running time on the
  section against the plan, cancelled share, hours in which trains were planned and none ran.
- **Obstruction:** at least three hours in a row with planned trains and none running, or a whole day with 90 % of the trains cancelled.
- **Weather:** nearest station within 25 km and 400 m of height: new snow (rise of snow depth), snow depth, daily extremes of temperature, gusts, precipitation.
- **Method:** each section against its own mean in the same month of the same year and kind of day (working day, Saturday, Sunday), so that lines, growth and timetables drop out. Effects by class of weather; uncertainty by
  resampling whole weeks. Duration by days 0 to 5 after the event.
- **Split:** Swiss days of 2018 to 2021 fit the effect by class, 2022 to 2026 test them. Germany is a second test: nothing is fitted there.
- **Classes:** new snow of a day 0, 1 to 5, 5 to 15, 15 to 30, 30 to 50, over 50 cm; daily minimum below -5, -10, -15 °C; daily maximum over 28, 30, 32, 34 °C; gusts over 75, 90, 110 km/h;
  rain over 30, 50, 80 mm a day. Lines are split at 700 m of height.
- **Success:** the effect of a class in the test years within the 90 % interval of the fit or within a factor of 1.5.

### Protocol of the Finnish record (added 2026-12-25, before its first look together with weather)

Found when searching again for road speeds: Fintraffic publishes every vehicle at its road stations with speed and class, and every train with planned and actual times,
freight trains and causes included (CC BY 4.0). Weather: daily stations of the Finnish Meteorological Institute (CC BY 4.0).

- **Road:** five stations on main roads in the south, the middle and the north, December to February 2019/20 to 2024/25. Measures by day: mean speed of cars and of lorries against the station's own mean in the same month and hour; lowest hour of the day;
  vehicles against the usual number for the kind of day. A **blocked hour** has under 10 % of the vehicles usual for the hour, where at least 30 are usual.
- **Railway:** all legs between two timetable points, same months; by day, cell of 1.5 degrees and kind of train (freight, long distance, local): actual over planned running time with stops, cancelled trains, delay at the end.
  The share of speed is planned over actual time, against the mean of the same cell and month.
- **Classes:** new snow (rise of the depth) 1 to 5, 5 to 15, over 15 cm; minimum of -10 to -15, -15 to -20, -20 to -25, below -25 °C.
- **Split:** winters 2019/20 to 2021/22 fit, 2022/23 to 2024/25 test. Uncertainty by resampling weeks. **Success** as for Switzerland.

## 2. Data and licences

Verdicts: **ships** = the terms allow a table in the package; **facts** = single numbers are used, terms not stated or unclear (open flag in `CREDITS.md`); **owner** = needs an
account, a signature or accepted terms; **test only** = comparison, nothing derived is shipped. Everything lies in `data/logs/mobility/raw/<source>/` with a `SOURCE.txt`.

| Source | Content | Licence | Verdict |
|---|---|---|---|
| Österreich unterwegs 2013/14, report and table appendix | Trips, purposes, modes, lengths, kilometres by state, season and day | Not stated for the tables | facts |
| The same, microdata | Single trips | Signed declaration, no passing on | **owner** |
| Statistik Austria, workplaces and people by municipality (`OGDEXT_AEST_GEMTAB_1`) | Production and destinations | CC BY 4.0 | ships |
| Statistik Austria, commuters 2024: matrix of the states, 2,112 sheets by municipality (flows from 20 persons) | Held-out flows | Site terms, source must be named | facts; test only |
| Eurostat: passenger-km, passengers by quarter, trains by line segment 2010, 2015, 2020, cars, nights by region and month | Totals, frequency, tourism | CC BY 4.0 | ships |
| ÖBB-Infrastruktur: GeoNetz 12-2024, list of lines | Railway graph, stations, tracks, electrification | CC BY 3.0 AT, "Datenquelle: ÖBB-Infrastruktur AG" | ships |
| ÖBB timetable (GTFS), observed runs ("Zuglaufdaten") | Times, frequency, **delays by train** | CC BY 4.0 (ÖBB-Personenverkehr AG) and CC BY 3.0 AT ("Datenquelle: ÖBB-Infrastruktur AG"); terms of the portal accepted on 2026-12-26 with the go of the owner, no account | checks only so far (`mobility-model.md`, 10.1); may ship |
| Mobilitätsverbünde Österreich, GTFS of all operators | Times, frequency | "Datenlizenz Mobilitätsverbünde Österreich", account needed | **owner** |
| GIP | Road times | CC BY 4.0 | ships |
| ASFINAG permanent counts 2022 to 2025 | Light and heavy vehicles by station | Not stated | facts; test only |
| Schienen-Control annual reports; ÖBB "Zahlen, Daten, Fakten" 2025; condition report of the network 2025 | Passengers, train-km, punctuality, slow orders, need of renewal | Not stated | facts |
| Rahmenplan 2025 to 2030 and 2027 to 2032, report on projects to parliament | Cost, start and opening by project | Official documents | facts |
| Court of Audit: Klimaticket, Vorarlberg transport; Budget Office: transport budget, roads | Expense, revenue, cost per bus-km | Official documents | facts |
| Kordonerhebung Vienna 2010, 2014, 2022 | Persons over the city limit by corridor and mode | Not stated | facts; test only |
| ERA common safety indicators 2006 to 2025 | Broken rails, buckles by country | Not checked | facts |
| ÖAMTC fuel prices 1970 to 2025; vignette | Prices | Not stated | facts |
| Swiss actual data, 2018 to 2026 | Every train and stop, planned and actual | Use, processing and publication allowed, source opentransportdata.swiss | facts (results only; published raw data would have to be kept up to date) |
| MeteoSwiss SMN and NIME | Daily weather, new snow by hand | CC BY | test only |
| German stops 2024 to 2026 (piebro/deutsche-bahn-data) | Delay and cancellation by stop | CC BY 4.0 on the data card | test only |
| Station places (trainline-eu/stations) | Join of the German stations | ODbL | test only, must not ship |
| DWD daily stations | Weather | GeoNutzV / CC BY 4.0 | test only |
| Fintraffic (digitraffic.fi): road stations by vehicle, all trains | Speed of cars and lorries; running time, delay, cancellation of freight and passenger trains | CC BY 4.0, "Source: Fintraffic / digitraffic.fi, license CC 4.0 BY" | fitted numbers ship |
| Finnish Meteorological Institute, daily stations | Weather | CC BY 4.0 (page not re-read) | test only |
| GeoSphere Austria `klima-v2-1d` | Austrian weather by day | CC BY 4.0 | ships |
| ÖBB punctuality by month; events of closed lines from reports and press | Section 5 | Not stated | facts |
| OTS, ORF, vol.at and other press sites | Reports of closures and damage | Automated use reserved or excluded | **not used**; copies fetched by mistake were deleted |

**Not found:** line speeds of the railway as a table (the network statement points to a register), passengers by line for the long-distance corridors (the ministry calls them business secrets),
cost per km of a second track or of electrification, budgets of the states for public transport, emission factors of the Umweltbundesamt (its site refused the files), a published passenger elasticity for Austria.

### Totals that the model is held against

| | 2013 | 2019 | 2022 | 2024 | 2025 |
|---|---|---|---|---|---|
| Railway, bn passenger-km (Eurostat) | 11.8 | 13.3 | 12.9 | 14.8 | 15.0 |
| Railway passengers, million (Eurostat) | 272 | 315 | | | 344 |
| Passenger trains, million train-km | 105 | 120 | 128 | | 139 |
| Cars, bn vehicle-km | 64.5 | | | 72.8 | |

## 3. Literature

Read in the document unless marked; the files lie in `raw/literature/` and `raw/condition/`.

- **Form of the model.** The Austrian forecast 2025+ (TRAFICO 2009, chapter 3 and appendix) uses a gravity model with `W^b exp(-a W)` on the resistance of all modes, a logit for daily trips and a Box-Cox form with exponent 0.5 on long ones, because a pure logit reacted
  too strongly there. Implied value of time in public transport 11 EUR per hour for leisure and 37 for business (own division of its weights).
- **Values of time.** RVS 02.01.22 in prices of 2021: business 38, commuting 14, other 10 EUR per hour (quoted in the accident cost report 2022). Swiss survey 2015: car 13.2, public transport 12.3 CHF.
- **Elasticities.** Fare of railways: -0.37 to -0.58 in the short run for suburban lines (Paulley et al. 2006), -0.25 in the Swiss long-distance set (Infras, Bahn 2000). Travel time by rail -0.4 to -0.9 (Paulley), -0.8 (Infras). Trains offered 0.40 (Infras). Fuel price on
  vehicle-km -0.1 in the short and -0.3 in the long run (EEA page). New roads: vehicle-km grow about in proportion to the lane-km (Duranton and Turner 2011); smaller with road pricing (García-López et al., abstract only).
- **New lines.** Vienna to St. Pölten 2012: rail passengers over the city limit +47 % (14,055 to 20,650 a day), cars -6 %. Gotthard base tunnel: +41 % rail, motorway -1 % (synthetic control, 2025). Bahn 2000: +13 % from the programme, two thirds new
  travel. So most of the new riders of a fast line are **new trips**, and cars lose little. Koralm line: about 7,000 a day in the first half year of 2026, 10,000 later (ÖBB, press).
- **Cheap tickets.** Klimaticket: 22 % of the trips of the holders would have been by car (stated, 2023); a synthetic control finds +3 to +7 points of demand at ÖBB, gone in 2022 (Wallimann 2024). Germany: 8 to 16 % of the trips with the ticket came from the car.
- **Capacity.** BPR parameters of the Swiss national model by class of road; UIC 406: 60 % of the paths over the day in mixed traffic, 75 % in the peak.
- **Wider effects.** Swiss wages to accessibility by public transport 0.002 to 0.04, mostly 0.01 to 0.02; transport capital to output 0.025 after correction for publication bias (DfT 2026). No Austrian estimate found.
- **Interruptions.** After three months of closure in Copenhagen frequent commuters travelled 12 % less; strikes cost 0.3 to 2.5 % for good.
- **Condition.** ÖBB 2025: grade 2.1 of 5, replacement value 69.2 bn EUR, need of renewal 1,068 MEUR a year against 923 paid in 2025, 88 slow orders. Superstructure lasts 30 to 42 years (TU Graz).
- **Heat and cold.** Czech network 2002 to 2022, 8,155 broken rails and 455 buckles: odds +13 % per K colder minimum and +38 % per K warmer maximum. Great Britain: first speed limits at 37 K above the stress-free temperature on good ballast, at 13 K on poor ballast (Dobney 2010). Not read, because the sites refused:
  Forzieri et al. 2018, Nemry and Demirel 2012, Bachner 2017, Ferranti et al. 2016.
- **Roads in snow.** Motorways of the Twin Cities, four years of detectors (Agarwal, Maze and Souleyrette 2005): capacity -3 to -5 % in traces of snow, -5 to -13 % in light and moderate, **-19 to -28 %** in heavy snowfall (over 13 mm of water an hour); speed -3 to -5, -7 to -10 and -11 to -15 %.
  Copenhagen: snow on the ground -7 to -8 % of the capacity. The Highway Capacity Manual 2000 has 30 to 40 % less speed in heavy snow. Rain over 6 mm an hour: capacity -10 to -17 %, speed -4 to -7 %.

## 4. Prototype of the passenger model against the record

Zones: 2,114 municipalities and Vienna districts, 9.19 million people, 4.46 million employed, 4.88 million workplaces (2024). Two variants were run, both fitted to the same records. **A:** time enters the choice in proportion. **B:** full weight up to
40 minutes, less beyond (Box-Cox, exponent 0.5, the form of the Austrian forecast 2025+). B was built after the national totals of A had been printed and before any other held-out number was seen (section 7).

**Fitted (not evidence):** share of public transport in Vienna and the large cities within 0.15 in the logarithm; trips by mode and purpose exact; lengths of the trips by class with an error of up to 12 points (too few trips below 500 m, too many of 20 to 50 km).

**Held out:**

| Test | Record | A | B | Criterion |
|---|---|---|---|---|
| Cars, bn vehicle-km | 64.5 (2013), 72.8 (2024) | 59.7 | 52.2 | none stated |
| Railway, bn passenger-km | 14.8 (2024) | 5.9 | 6.6 | none stated |
| Railway passengers, million | 315 (2019), 344 (2025) | 489 | 512 | none stated |
| Car km per person, eight states: within 20 % | | 2 of 8 | 3 of 8 | all: **failed** |
| Share of public transport, eight states: within 5 points | | 8 of 8 | 8 of 8 | **met** |
| Public transport km per person, eight states | 3.7 to 8.7 a day | 1.1 to 3.7 | 1.3 to 4.2 | **about a third of the record** |
| Commuters between states, correlation of logarithms | | 0.54 | 0.54 | above 0.9: **failed** |
| Commuters between municipalities, 14,076 pairs: within a factor of 2 | | 54 % | 58 % | none stated |
| ASFINAG light vehicles away from the border (141): median ratio | | 0.75 | 0.59 | 0.7 to 1.0: A met, B failed |
| the same, within 30 % of the median | | 47 % | 50 % | half: A just failed, B just met |
| the same within 20 km of the border (70): median ratio | | 0.48 | 0.40 | no foreign traffic in the model |
| Persons over the limit of Vienna, one direction | 141,317 public, 463,278 car (working day 2022) | 90,137 / 383,868 | 103,769 / 289,852 | mean day in the model |

**Where it fails, and why (inference).** Long trips are missing. Commuters from Styria to Vienna are 1,300 to 1,900 in the model and 15,000 in the record, from Upper Austria to Vienna 320 to 460 and 12,400. One deterrence by purpose
cannot hold daily trips and weekly commuters, business travel and holidays together. That also explains the railway: too many passengers, less than half of the kilometres. **Consequence:** the model needs two markets, daily trips (up to about 100 km) and long-distance trips with their own
rate and deterrence. Foreign and transit cars must come as given flows at the border (counts), as in the freight.

**Natural experiment, new line Vienna to St. Pölten 2012** (persons in public transport over the city limit):

| Corridor | Record 2009 to 2014 | A | B |
|---|---|---|---|
| West (St. Pölten) | 15,830 to 22,405, +42 % | +44 % | +35 % |
| Control: Klosterneuburg | +10 % | +11 % (north-west) | +8 % |
| Control: Stockerau, Mistelbach | +18 %, +1 % | -1 % | 0 % |
| West less the mean of the controls | **+32 points** | **+40** | **+31** |

Met by both (right sign, between half and twice the change). With the line alone, trains of 2020 before and after, the model has +74 % (A) and +55 % (B): the trains of 2010 on the old line matter. Three limits: the record is counted
by corridor, the model by the place in Lower and Upper Austria; the level of the model is a third to a half of the record; the record has one such line.

**Elasticities of the model (held out)**

| | A | B | Literature |
|---|---|---|---|
| Fuel price on car-km | -0.46 | -0.42 | -0.1 short, -0.3 long run |
| Fare on railway-km | -0.43 | -0.35 | -0.25 to -0.58: fits |
| Railway time with access on railway-km | -2.4 | -2.0 | -0.4 to -0.9 for the time in the train: **too strong** by a factor of 2 to 3 (the model counts access and waiting too) |

**Koralm line:** 3,600 (A) and 4,300 (B) persons a day in both directions, against about 7,000 in the first half year of 2026: the order of size, too low, as all long trips are.

**Verdict.** The form carries the change by a new line and by fares. The levels of long trips, the railway-km and the commuters between states fail. It is not ready to be on by default. The season should therefore start from the **recorded** base year and compute only changes, with the reactions held to the literature.

### Cost

| | Time |
|---|---|
| One evaluation on municipalities (numpy, 2 threads) | 3 to 4 s: build step only |
| One season on the 59 Austrian nodes of the freight graph, 5 purposes, 2 modes, 3 rounds of congestion (numpy) | **1.7 ms** |
| New routes for both modes (Python loops) | 22 ms; the freight model does the same search in Rust, and its seasons with closures have a median of 2.2 ms with the loss solver |

**Proposed budget:** 1 ms in a usual season (routes from the last season), 5 ms in a season with closures or a new line, 20 ms at most. Four seasons of preview then cost under 40 ms more. To be measured in Rust in phase 1. A closed Arlberg road moves about 750 trips a day
to the railway in the prototype, and about 500 are not made (4,100 cars a day on the link).


## 5. Delays and obstructions with weather

Protocols in section 1. Scripts, tables and full output: `data/logs/mobility/weather_delay/` (`swiss_daily.parquet`: day, section, weather, delay, cancellations, obstruction; `effects.csv`; `analyse.txt`; `german_eval.txt`; `fi_analyse.txt`; `austria_monthly.csv`).

### 5.1 Records found

| Record | Size | Verdict |
|---|---|---|
| Swiss trains, 31 months (January, February, July and December of 2018 to 2026; missing: January 2025, July 2023, December 2019, 2021) with MeteoSwiss | 1.83 million section-days | results may be published with the source |
| German trains, 10 months 2024 to 2026 with DWD | 726,000 stop-days | CC BY 4.0 |
| Finnish trains, **freight included**, 542 winter days 2019/20 to 2024/25 with FMI | 16.6 million legs | CC BY 4.0 |
| Finnish road stations, **speed of every car and lorry**, five main roads, the same winters | 2,654 station-days | CC BY 4.0 |
| ÖBB punctuality by month, 2010 to 2012, 2015, 2022 to 2026 (from reports, a parliamentary answer and charts), with GeoSphere stations | 101 months | facts, open flag |
| Closed Austrian lines from reports and press, 2005 to 2026 | 54 events, 40 with hours | facts, open flag; news favours big events |

**Austria by train or by hour on the road: not found openly** (request in 5.7).

### 5.2 Railway, snow

Change against the usual day of the same section, 90 % interval in brackets. A usual day: 1.1 minutes of delay, 1.5 % cancelled, 1.2 % of section-days blocked (works included).

| New snow in a day | Swiss 2018-21, fit: delay, min | Swiss 2022-26, test | Cancelled, points: fit / test | Germany (not fitted): delay; cancelled |
|---|---|---|---|---|
| 1 to 5 cm | 0.23 [0.12, 0.39] | 0.23, **met** | 0.4 / 0.2 | 0.28; 0.7 |
| 5 to 15 cm | 0.55 [0.20, 0.95] | 0.40, **met** | 0.7 / 0.4 | 0.87; 2.1 |
| 15 to 30 cm | 1.07 [0.52, 1.43] | 0.45, **not met** | 1.1 / 0.1 | 2.2; 5.2 |
| 30 to 50 cm | 2.83 [1.13, 3.05] | 3.12, **met** (200 section-days, 8 weeks) | 3.2 / 1.9 | 1.3; 29 [0, 37], 4 weeks only |

| Finland, freight trains | Fit | Test |
|---|---|---|
| Speed share, 1 to 5 cm | 0.994 [0.989, 0.998] | 0.993, **met** |
| Speed share, 5 to 15 cm | **0.980** [0.971, 0.989] | **0.980, met** |
| Delay, 5 to 15 cm, min | 3.2 [1.3, 4.9] | 2.9, **met** |
| Cancelled, 5 to 15 cm, points | 1.3 [-1.4, 4.0] | 1.7, no clear effect |
| over 15 cm | 5 cell-days | 6 cell-days: not usable |

- **Snow slows and seldom blocks.** On the day of the snowfall there is no excess of obstructions at any depth in the Swiss record. On the day after 15 to 30 cm it is +1.2 points [0.4, 2.0] of the section-days, after more than 30 cm +2.8 [-0.6, 7.5]. With 15 cm and more, 8.5 % of the section-days
  ran three minutes slower or more, and 1.0 % were blocked, as on any other day. Blocked rows with such snow lasted 3 to 16 hours (10 to 90 %), median 7; the definition starts at 3.
- **How long it lasts** (days without further snow, delay in minutes): after 5 to 15 cm 0.48, 0.32, 0.22, 0.19 on days 0 to 3; after 15 to 30 cm 0.70, 0.63, 0.52, 0.32; after more than 30 cm 3.0, **4.3**, 0.9, 1.1. The day after a big snowfall is the worst one (8.8 points cancelled [2.6, 16.6]). Finnish freight: 0.980, 0.985, 0.994.
- **Austria:** the monthly punctuality shows no clear effect of snow (-0.14 points per day with 5 cm [-0.54, 0.22]). In the test years the fit is worth little for all and local trains (error 0.86 against 0.89 for the mean of the year) and something for long distance (2.11 against 2.62, correlation 0.61). Heavy rain (-3.2 points [-6.1, -0.5]) and heat (-0.45 [-0.74, -0.20]) count for long
  distance in the fit; heat is -0.18 in the test years.
- **Austrian events:** the dated closures that lasted days are mostly avalanche danger, flood and storm. Median of 6 rail closures by snow: 54 hours, against 7 in the Swiss record: the press reports the large ones.

### 5.3 Road, snow

Finland, main roads, mean of the whole day. The daily archive of Austrian speeds does not exist openly.

| New snow in a day | Cars: fit / test | Lorries: fit / test |
|---|---|---|
| 1 to 5 cm | 0.989 / 0.991 | 0.997 / 0.996 |
| 5 to 15 cm | 0.974 [0.965, 0.983] / 0.969, **met** | **0.988** [0.981, 0.994] / **0.987, met** |
| over 15 cm, 4 station-days in all | 0.92 | 0.95 |

- The slowest hour of a day with 5 to 15 cm has 0.92 of the usual car speed (median), 0.78 in the worst twentieth. Mean of 1.4 hours below 0.9. **No hour below 0.7** in 171 station-days with 5 cm and more.
- The next day still has 0.977 (cars) and 0.986 (lorries), the second day 0.995 and 0.998.
- Hours with nearly no traffic: 0.1 % of the hours, as on usual days. No closed day in 171, which allows up to 1.8 % a station-day.
- Traffic does not fall (1.01 and 1.03 with 5 to 15 cm). Volume says nothing on the capacity: that stays literature (section 3).
- Finland has winter tyres by law, flat main roads and dry snow. Alpine passes are not in it.
- **Statistics looked for again:** Statistik Austria 2025: 694 of 37,825 accidents with injuries on wintry roads, 354 in snowfall; no exposure, so no risk per km. Closure hours of Austrian roads by cause: not found. Winter service: a round of 3 hours on motorways and 5 on state roads (RVS 12.04.12); 1.2 to 2.6 hours after the end of the snowfall
  until 95 % of the speed on motorways of Buffalo, NY (Thill and Sun 2009).

### 5.4 Heat, cold, wind, rain

**Railway, heat.** July of eight years in Switzerland, five summer months in Germany.

| Daily maximum | Swiss delay, min: fit / test | Germany: delay; cancelled, points |
|---|---|---|
| 28 to 30 °C | 0 / 0 | |
| 30 to 32 °C | 0.01 / 0.04 | 0.86 [0.34, 1.74]; 1.1 |
| 32 to 34 °C | 0.06 [-0.01, 0.12] / 0.08, met | 1.08 [0.42, 1.52]; 1.9 |
| over 34 °C | 0.14 [0, 0.21] / 0.06, met | 1.46 [0.94, 1.97]; 3.6 [1.3, 5.4] |

No obstruction by heat in either record. The two networks differ by a factor of ten and more: the condition and design of the track decide, not the temperature alone. Speed limits by rail temperature are literature (Great Britain, section 3): from 37 K above the stress-free temperature on good ballast, 13 K on poor ballast. **Above 37 °C no record
was tested.**

**Railway, cold.** Snow-free days.

| Daily minimum | Swiss delay, min: fit / test | Finnish freight, speed share: fit / test | Finnish freight, cancelled points: fit / test |
|---|---|---|---|
| -10 to -15 °C | 0.31 [0.24, 0.39] / 0.31, met | 1.002 / 0.996 | 0.6 / 0.5 |
| -15 to -20 °C | 0.33 [0.11, 0.55] / 0.37, met (all below -15) | 0.989 [0.983, 0.997] / 0.992, met | 2.4 [0.5, 4.3] / 2.3, met |
| -20 to -25 °C | | 0.989 [0.984, 0.994] / 0.994, met | 4.2 [1.3, 7.1] / 6.6, met |
| below -25 °C | | 0.978 [0.961, 1.002] / 0.988, met | 3.7 [-1.7, 8.7] / 12.1, not met |

Frozen points are inside these delays; no count of them was found. **Rail breaks** come on top as single events: about 60 a year in Austria (0.012 per km and year on 5,018 km), 73 % of them from November to March, odds +13 % per K colder (Czech record; not tested for Austria by day, and the single years are not predicted, section 6). **Buckles:** about 45 a year (0.009 per km and year), +38 % per K warmer.
The days a line is closed by a break or buckle were not found.

**Road, cold and heat.** Dry cold does not slow a road (0.996 to 1.013 down to below -25 °C). For heat no speed record was fitted; damage begins with ruts from about 32 °C and burst concrete slabs from about 30 °C (literature); three Austrian events lasted 12 hours in the median.

**Railway, wind and rain.**

| Class | Delay, min: fit / test | Cancelled, points | Blocked, points |
|---|---|---|---|
| Gusts 90 to 110 km/h | 0.42 [0.25, 0.55] / 0.12, not met | 0.5 / 0.8 | 0.2 / 0.8; above 700 m 0.8 / 3.4 [0.6 and more] |
| over 110 km/h | 0.74 [0.36, 1.15] / -0.09, not met | 0.9 [0.2, 1.7] / 1.6 [0.2, 5.4] | 0.4 [0, 0.9] / 1.5 [0, 5.2] |
| Rain 30 to 50 mm | 0.20 [0.12, 0.29] / 0.25, met | 0.3 / 0.6 | 0.4 [0, 0.8] / 0.3 |
| 50 to 80 mm | 0.30 [0.07, 0.41] / 0.25, met | -1.0 / 0.6 | none |

**Wind blocks railways more clearly than snow.** The freight model has no cause for it.

### 5.5 Table for the freight model

`speed` and `capacity` are shares of the usual ones, for the whole day. Kinds of evidence: **T** fitted and repeated in the test years; **F** fitted, not repeated or not testable; **C** converted by an assumption; **L** literature; **E** my estimate.
**The conversion:** the Swiss and German records give minutes of delay, not speed. I assume 30 minutes of running behind each measured delay: speed = 30 / (30 + delay). With 60 minutes the loss halves. Finnish values need no conversion.

| Cause | Class of line | Class of weather (day) | `speed` | `capacity` | Days | Evidence |
|---|---|---|---|---|---|---|
| Snow | railway | 1 to 5 cm | 0.99 [0.99, 1.00] | 1.00 [0.99, 1.00] | 1 | speed T (Finnish freight); capacity F |
| Snow | railway | 5 to 15 cm | **0.98** [0.97, 0.99] | 0.99 [0.96, 1.00] | 2 (second day 0.985) | speed T (Finnish freight); capacity F, interval holds zero |
| Snow | railway | 15 to 30 cm | **0.97** [0.93, 0.99] | 0.98 [0.95, 1.00] | 3 | C; Swiss size not repeated, Germany lower end |
| Snow | railway | over 30 cm | **0.91** [0.88, 0.96] | 0.95 [0.83, 0.99] | 2 | C; delay T; day after 0.87 [0.81, 0.94] |
| Snow, short obstruction | railway | day after 15 to 30 cm | closed | | 3 to 16 hours, median 7 | F: 0.003 per km [0.001, 0.005], from +1.2 points and sections of 4.2 km |
| Snow, short obstruction | railway | day after over 30 cm | closed | | the same | F: 0.007 per km [0, 0.018] |
| Snow | main road, lorries | 1 to 5 cm | 1.00 [0.99, 1.00] | 0.96 | 1 | speed T; capacity L (Agarwal et al. 2005) |
| Snow | main road, lorries | 5 to 15 cm | **0.99** [0.98, 0.99] | 0.89 to 0.91 | 2 | the same |
| Snow | main road, lorries | over 15 cm | 0.95 [0.90, 0.98] | 0.78 | 2 | speed **E**: 4 station-days |
| Snow | main road, cars | 5 to 15 cm | 0.97 [0.96, 0.98] | as above | 2 | speed T |
| Snow | state road, pass | all | your values | your values | | L only; no record found |
| Heat | railway | 32 to 34 °C | 0.98 [0.95, 1.00] | 0.99 [0.97, 1.00] | 1 | C; middle of Switzerland and Germany |
| Heat | railway | over 34 °C | 0.97 [0.94, 1.00] | 0.98 [0.95, 1.00] | 1 | C; the same; beyond 37 °C L |
| Heat | road | over 32 °C | 1.00 | 1.00 | | L: damage, no speed |
| Cold | railway | -15 to -20 °C | 0.99 [0.98, 1.00] | 0.98 [0.96, 1.00] | 1 | T |
| Cold | railway | -20 to -25 °C | 0.99 [0.98, 1.00] | 0.95 [0.90, 0.99] | 1 | T |
| Cold | railway | below -25 °C | 0.98 [0.96, 1.00] | 0.92 [0.77, 1.00] | 1 | speed T, capacity F |
| Cold | road | all | 1.00 | 1.00 | | T |
| Storm (new) | railway | gusts 90 to 110 km/h | 0.99 [0.98, 1.00] | 0.99 [0.98, 1.00] | 1 | C; speed not repeated |
| Storm (new) | railway | over 110 km/h | 0.98 [0.96, 1.00] | 0.99 [0.95, 1.00] | 1 | C; speed not repeated. Closed: +1 point of section-days, F |
| Rain without flood | railway | 30 to 80 mm | 0.99 [0.99, 1.00] | 1.00 | 1 | C; delay T |

**What this means for the values of commit 93f85a87:** `rail_speed` 0.9 and 0.75 are too strong; the record has 0.98 from 5 cm, 0.97 from 15 cm and 0.91 from 30 cm. `stuck_per_km` 0.003 agrees with the Swiss record for railways (from 15 cm, on the day after). `stuck_hours_rail` 4 to 24 hours is slightly long. `road_speed` holds for the hours of the snowfall; over the day the loss of lorries on main roads is
about 1 %. `covered` 0.65 did not occur on Finnish main roads up to 15 cm; for state roads and passes it is untested.

### 5.6 What could not be tested

Austrian lines by day; freight trains in the Alps; more than 15 cm of snow for freight trains and roads; more than 37 °C; roads on passes, bans and chains for lorries; heat on roads; the capacity of a railway in snow (cancelled trains stand in for it); frozen points on their own; the effect of the condition of the track. The interval of a class comes from the resampled weeks; snowfalls of
one winter are related, so the true intervals are wider.

### 5.7 What to ask ÖBB and Schienen-Control for

**Not used.** The owner decided on 2026-12-26 that no request will be sent. The text stays as a list of what is missing. Since then the open file of train runs has been read (`mobility-model.md`, section 10.1): it holds delays and cancellations by train for one year, but neither stops, causes, closures nor goods trains.

**To ÖBB-Infrastruktur AG** (first step: the published file "Zuglaufdaten" behind its terms; it may cover the first block already):

| Block | Fields | Years |
|---|---|---|
| Train runs, passenger and **freight** | date; train number or an anonymous key; kind of train (long distance, local, freight, empty); operating point; planned and actual arrival and departure; cancelled on the section (yes/no); replaced by bus (yes/no); direction | 2015 to 2026; at least the winters 2018/19, 2020/21, 2023/24 and the summers 2019, 2022, 2024, 2026 |
| Causes of delay | the same key; minutes; code of the cause (UIC 450-2), with the codes for weather, points, overhead line, track, vehicle | the same |
| Closures and restrictions | line and km from and to; begin and end with hour; closed, one track, or speed limit with km/h; cause (snow, avalanche danger, fallen tree, points, rail break, buckle, heat, flood, debris flow) | 2005 to 2026 |
| Faults of the track | date, line and km, kind (rail break, buckle, frozen or failed points), rail temperature if measured, last renewal of the section | 2005 to 2026 |

If single trains cannot be given: by day and line section the number of trains planned, run and cancelled, the sum of delay minutes and the running time against the plan, by kind of train.

**To Schienen-Control GmbH:** monthly punctuality by line and kind of train including cancellations, 2010 to 2026 (missing in the open record: December 2012, 2013, most of 2014, May to December 2015, 2016 to 2021); minutes of delay by cause and month; freight trains likewise; the list of notified full closures with begin, end and cause.

**To ASFINAG:** hourly mean speed and number of light and heavy vehicles by counting station, 2018 to 2026; the archive of traffic messages with section, begin, end and cause; bans and chain duties for lorries with begin and end.

**In every request:** may derived numbers (shares and days by class of weather) be published in a freely distributed game with the source named?

### 5.8 Use in the freight model

Answers to the points where the table of 5.5 does not fit a model with restrictions of some hours and no memory. Kinds of evidence as in 5.5.

**Values per affected hours.** The table gives means of a whole day. A restriction of `H` hours that loses the same time needs
`speed_H = 1 / (1 + (1 / speed - 1) x 24 / H)` and `capacity_H = 1 - (1 - capacity) x 24 / H`. This assumes traffic spread evenly over the day (**C**). For `H` = 16:

| Railway, new snow in a day | speed, day | speed, 16 h | capacity, day | capacity, 16 h |
|---|---|---|---|---|
| 1 to 5 cm | 0.99 | 0.985 | 1.00 | 1.00 |
| 5 to 15 cm | 0.98 | 0.970 | 0.99 | 0.985 |
| 15 to 30 cm | 0.97 | 0.956 | 0.98 | 0.970 |
| over 30 cm | 0.91 | 0.871 | 0.95 | 0.925 |

Lorries on main roads with 5 to 15 cm: 0.988 for the day, 0.982 for 16 hours. The road values of Agarwal et al. are values of the hours with snowfall already and must not be converted. Heat and cold are values of the day and hold for 24 hours.

**Second and third day, least rule.** One restriction from the day of the snowfall to the end of the next day, with one value for both days; more snow starts it anew.

| Railway | Day 0, day 1 in the record | One value for 48 hours | Third day |
|---|---|---|---|
| 5 to 15 cm | 0.980, 0.985 (freight, Finland) | 0.98 | 0.994: leave out |
| 15 to 30 cm | delay 0.70, 0.63 min | 0.97 | delay 0.52 min: leave out, or keep 0.98 |
| over 30 cm | 0.91, **0.87** | **0.89** | 0.97 |

So over 30 cm needs no curve: the mean of the two days holds the whole loss, and only its order within two days is lost, which a season does not show. A fade-out would be wrong, because the second day is the worse one. Main roads behave the same (lorries 0.988 and 0.986): 48 hours with 0.99. With 48 hours the conversion to `H` hours is not needed.

**Short obstructions, railway.** Chance per km in the open: 0.003 [0.001, 0.005] after 15 to 30 cm and 0.007 [0, 0.018] after more than 30 cm, once for a snowfall, 3 to 16 hours, log-uniform (its median is 6.9 hours, the record has 7). In the record they lie on the day after; without a memory they may be drawn on the day itself, one day early. **F**, and the interval of the upper class holds zero.
**Roads need a value of their own.** The record has no closed day in 171 Finnish station-days with 5 cm and more, nearly all below 15 cm. It says nothing on deep snow, so the present 0.003 for roads stays the freight model's estimate (**E**) and must not cite this record.

**Which snow.** The Swiss classes use the new snow of a day on a measuring board (`hns000d0`). The Finnish classes use the rise of the snow depth from one day to the next, which is smaller because snow settles. At the same stations, cm for a mm of precipitation (sums, days with at least 1 mm; script `base/cm.py`):

| | 1 to 5 cm | 5 to 15 cm | 15 to 30 cm | over 30 cm | all days with a maximum below 0 °C |
|---|---|---|---|---|---|
| Switzerland, new snow | 0.38 | 0.81 | 1.07 | 1.23 | **1.17** |
| Finland, rise in depth | 0.66 | 1.00 | 1.17 | 6 days only | **0.84** |
| Switzerland, rise in depth for a cm of new snow | 0.28 | 0.73 | 0.82 | 0.85 | |

The classes are chosen by their snow, so the columns by class are biased upwards at the top and hold rain at the bottom; the last column is the fair one. **1 cm for a mm lies between both measures and can stay.** Strictly, the Swiss limits of 15 and 30 cm are reached at about 13 and 26 mm, the Finnish limit of 5 cm at about 6 mm.

**Lorries with more than 15 cm: 0.95 is an estimate (E).** It rests on four station-days. The freight model should mark it `estimated`.

**Heat and cold: variable and limits.** The records use the daily maximum and the daily minimum of the air at 2 m, at stations at the height of the line. The game has the daily mean of a unit. The passenger model does this, and the freight model can take the same (`condition.rs`, `[weather]` in `passengers.toml`):

1. Bring the mean to the height of the line with 6.5 K for 1,000 m. The freight graph knows the height of each part, which is better than the fixed 300 m that the passenger model uses until then.
2. Maximum = mean + 6.5 K, minimum = mean - 5.5 K on extreme days (**E**).
3. Maximum from 32 °C: 0.98 and 0.99; from 34 °C: 0.97 and 0.98. Minimum up to -15 °C: 0.99 and 0.98; -20 °C: 0.99 and 0.95; -25 °C: 0.98 and 0.92. Railways only.

So the limits on the daily mean at the line are 25.5 and 27.5 °C, and -9.5, -14.5 and -19.5 °C.

**Storm should wait.** (1) The slower running with gusts did not repeat in the test years, in either class. (2) What remains is a chance of obstruction whose interval holds zero, except above 700 m. (3) The classes are gusts at stations; the game has a daily mean at 2 m, and the factor to the crest was made for drifting snow, not for gusts in a valley. No record links the two, so the class of a day in the game would be a guess.
Storm did close Austrian lines, so the cause is real; it becomes worth building with a gust per day (reanalysis or stations) for the record years and a rule for the generated years.

## 6. Heat and cold on the lines

Method in section 1. Game weather 1961 to 2023 in the units along each railway, then SSP2-4.5 (+2.0 K at mid-century, +2.7 K at its end).

| Days a year, weighted by km | 1961-90 | 1991-2020 | 2004-23 | 2041-60 | 2081-2100 |
|---|---|---|---|---|---|
| Maximum of 30 °C and more | 5.4 | 14.3 | 16.5 | 28.7 | 40.0 |
| 35 °C and more | 0.09 | 0.78 | 1.0 | 3.2 | 6.5 |
| 38 °C and more | 0 | 0.02 | 0.03 | 0.29 | 0.99 |
| Minimum of -15 °C and less | 2.8 | 0.9 | 0.64 | 0.34 | 0.19 |
| Days with frost and thaw, railway | 59 | 51 | 50 | 40 | 33 |
| Broken rails, relative | 1.26 | | 1 | 0.87 | 0.78 |
| Buckles, relative | 0.49 | | 1 | 1.68 | 2.49 |

**Held out, 2020 to 2023** (record: 58, 58, 57, 69 broken rails; 45, 42, 48, 44 buckles): the level is met within +23 % and -13 %. **The variation from year to year is not predicted:** correlation 0.06 and 0.31, and the absolute error for buckles (7.2) is larger than that of the plain mean (2.1). The share of broken rails from
November to March is 0.73, in the Czech record 0.78. So the climate signal rests on the Czech shape alone. Use: the number of faults follows the condition and the mean climate, not the weather of the single year.

## 7. Changes after the protocol

1. **Deterrence** `exp(-a L - b L^2)` with `L = ln(G/30)` in place of `C^-a exp(-b C)`: the fitted lengths missed all trips over 50 km. Seen in the fit only.
2. **Lower limit of 0.05 for `b`** and a weight on the longest class: the fit of education had two peaks without it. Seen in the fit only.
3. **Variant B** (section 4), after the national totals of variant A were printed (car and railway km), before the other tests. Both are reported in full. No variant was chosen by the held-out tests.
4. **New line without the trains of 2010** as an added run, after the experiment had been seen.
5. **Delay record:** the share of trains run was added as a measure. In the German run, sections without an arrival gave "not a number" in the delays; they are left out now. For thin sections a normal day needs three trains.
6. **Swiss months:** the order of download put winter first; 31 months were in when the analysis was closed. July 2019 has 17 days. The test years were seen once with 12 months. The classes and the method stayed as they were; after that view only the count of missing delays was corrected and the table of the days after a snowfall got intervals. The 12 months had said that the size at 5 to 15 cm does not repeat; with 31 months it does.
7. **Finland:** a first run on part of the winters checked the script; classes, stations and split stayed.
8. **Austrian months** were added when the monthly punctuality turned up; split stated in the script before its first run: fit 2010 to 2012, 2015, 2022, 2023; test 2024 to 2026.


## 8. Design

### 8.1 What the model holds

| Part | Recommendation | Alternative and why not |
|---|---|---|
| Demand | Trips by purpose (work, business, education, private, leisure, tourism) between the 59 Austrian nodes of the freight graph, with the traffic inside a node as a total by distance class. Production from people by age and jobs of the game (`population_path`, workplaces by state), income through a car-ownership curve; tables of a base year from a build step, as `flows.csv` for the freight. In a season only the **change** against the base year is computed (new cost against base cost) | All 2,114 municipalities in the season: seconds instead of milliseconds. A fixed table without a gravity model: a new line could not make new trips |
| Modes | Car, railway, regional public transport (bus, tram, underground). Walking and cycling only inside a node | |
| Supply | One state per link shared with the freight: road lanes, train paths a day, speed, frequency, condition | Two graphs: the shared capacity asked for by the owner is lost |
| Congestion, road | BPR with the Swiss parameters by class (`a` 0.23 to 0.31, `b` 2.2 to 2.7, above 1.2 of the capacity `b` 5 to 6); a lorry counts as 2 cars (estimate). Three rounds of assignment and choice | Full equilibrium: 20 rounds and more |
| Congestion, railway | Train paths: timetable capacity by class of line (single, double, new line) at 60 % use over the day (UIC 406, mixed traffic); above it delay grows and the freight loses paths first, unless the player sets the priority | Simulation of timetables |
| Tourism | Nights by region and season; arrival at the border nodes and trips at the place | |

### 8.2 Who the player is, and the money

Sections 8.2 to 8.4 are the first draft; the design with costs and views is in `mobility-model.md`, section 12.

The player leads the water administration and its fund (79 MEUR in 1951, 316 MEUR in 2020). The federal transport budget was 5,668 MEUR in 2025, of which railway 4,184. Paying
railway lines from the water fund would break its balance on the first day.

**Recommended: a second purse, "transport programme".** It starts on the recorded path as a share of GDP, and the player shifts it by law up or down. The difference is paid by a general levy
that households feel (approval), not by the water fund. Works on lines, frequency, tickets and maintenance draw on this purse only. The laws and works of the game carry it: a work gets the field
`purse = "transport"`, a law the same. Nothing changes for players who never open it: the programme then follows the record.

### 8.3 Levers of the player

| # | Lever | Form in the game | What it moves | Cost and time from the record |
|---|---|---|---|---|
| 1 | New railway line by corridor | Work, new kind `rail_line`; a list of real projects per country, free choice between two neighbouring nodes at the cost per km of its terrain | Time, train paths, second route | Koralm 130 km, about 6 bn EUR, 17 years; Semmering 27 km, 4.37 bn, 17 years; Brenner (Austrian share) 5.4 bn, 23 years; Unterinntal 40 km, 2.4 bn, 9 years |
| 2 | Upgrade: second or fourth track, speed | Work `rail_upgrade` per link | Paths, speed | Linz to Wels four tracks 1.45 bn, 12 years; Werndorf to Spielfeld second track 734 MEUR, 9 years |
| 3 | Electrification | Work `rail_electrify` | Emissions, running cost, some speed | Programme 1,309 MEUR; km not found |
| 4 | Stations and access | Work `rail_stations` per state | Access time, passengers | Step-free programme 829 MEUR |
| 5 | Trains and frequency | Law `rail_service`: train-km against the record, with rolling stock as part of the price per train-km | Waiting time, use of paths, reliability | 1.76 bn EUR for 122.2 million train-km = 14.4 EUR per train-km (2025) |
| 6 | Regional public transport | Law `regional_transit`: vehicle-km of buses | Access and waiting outside the main lines | 4.6 EUR per bus-km (Vorarlberg 2022) |
| 7 | Road capacity | Work `road_capacity` per link; also its reverse | Speed, new traffic (elasticity of the vehicle-km to lane-km up to 1) | A26 657 MEUR; S10 325 and 362 MEUR for its parts |
| 8 | Ticket price | Law `ticket_subsidy`: share of the fare paid by the state | Fare, revenue | Klimaticket 2024: 426 MEUR expense, 244 MEUR revenue |
| 9 | Road pricing | Law `road_pricing`, EUR per car-km, only motorways or all roads | Car cost, revenue to the purse | Vignette 655 MEUR in 2025 |
| 10 | Fuel | **No new law:** the carbon price (`carbon_price`) reaches the pump: 100 EUR/t are 0.23 EUR per litre of petrol and 0.26 of diesel | Car cost | |
| 11 | Maintenance | Law `line_maintenance`: share of the need that is paid, railway and road apart | Condition, slow orders, faults, length of closures | Railway need 1,068 MEUR a year of renewal plus 712 of upkeep; ASFINAG 874, states 320 MEUR (2024) |
| 12 | Winter service and heat | Law `winter_service` (level); part of 11 for ballast, switches heaters, white rails | Effect and length of restrictions | ASFINAG 47 to 56 MEUR a winter |

Laws keep their usual path: political capital, supporters and opponents, delay, compliance. Works keep build time, upkeep, condition, stall at the debt limit and removal. Proposed
sides: households and environmentalists for 5, 6 and 8, industry for 1, 2 and 7, rural people for 6 and 7 and against 9.

### 8.4 What the player sees before deciding

The preview of today plays four seasons twice, with the work counted as finished on the first day. A line takes 9 to 23 years, so that preview shows the cost only. For levers 1 to 4 and 7 a
second preview runs **the transport model alone** for the year of opening, ten and thirty years later: the people and jobs of the present path, the median climate, with and without the line. It needs no
weather or rivers, so it costs two evaluations a year shown (milliseconds). It shows the time between the ends, riders and where they come from (car, other trains, new trips), train paths for freight, the money until opening and per year after it, tonnes of CO2, and a
range (the error of the prototype on the new line of 2012). It says that the approval comes with the opening, while the cost starts now. The
four seasons stay for the laws, which act at once.

### 8.5 Feedbacks

| Feedback | Rule | Strength and source |
|---|---|---|
| Approval | Change of the generalised cost of the trips of a group's people against the last eight years; a new driver `travel` for households, rural people and industry | Weight is game design, no larger than half the driver of energy prices |
| Economy | Accessibility by state into productivity | Elasticity 0.01 (range 0 to 0.02): Swiss wages 0.014, two of the models not significant; UK appraisal 0.043 to density is not used because it is not net of sorting. At this size a line like the Koralm adds a fraction of a per mille to the output of its states |
| Freight | Shared train paths and road space | Follows from the supply |
| Emissions | Car-km times the emission of the fleet; difference to the usual path as `YearRecord::transport_mt`, like the land term | Transport 19.5 Mt in 2024, cars 67 % of the road part. No double count: the part of `nonpower_cut_max` that stands for cars must leave the carbon price rule when 10 acts here |
| Closures and restrictions | Hit passengers with the longer way or the other mode; trips not made are lost | Same link state as the freight (section 5) |
| Water and land | Sealed area of new roads and lines only as a number of the work | Small against the area of a unit; not in the runoff in the first version |

### 8.6 Save, determinism, defaults

- State per link: lanes, paths, condition, running restrictions; per law and work what the game keeps already. About 135 links by road and rail times five numbers.
- No random numbers in the demand. Restrictions draw from (seed, link, day, cause) like the closures of the freight.
- The step runs once a season after the closures are known, before the losses of the economy. Order of sums fixed by link and node index.
- On by default once phase 2 meets the criteria of section 1. A package without the passenger tables plays as today; the levers are then hidden, and their laws read as not available.

### 8.7 Condition of the lines

State `c` of a link and mode, 1 new to 0 worn out; the freight graph holds the place for it already (`ClosureState::condition`).

- **Decline.** With maintenance `m` as share of the need, `c` changes by `(m - 1) / L` a year, `L` 35 years for railways (life of the superstructure 30 to 42 years, TU Graz) and 25 for roads (estimate). At `m = 1` it holds. Example: 70 % of the need for ten years costs 0.09 of the condition on the railway.
- **Backlog** in money is `(1 - c)` times the value (ÖBB network: 69.2 bn EUR replacement value). Catching up costs more than doing it in time: +10 % after three years, +20 % after five, +100 % after eight (second-hand from a report on Tyrol; estimate).
- **Speed.** Share of km with a slow order grows as `c` falls. Anchor: ÖBB grade 2.1 of 5 (`c` = 0.73) with 88 slow orders on 1 January 2026.
- **Faults and weather.** The number of broken and buckled rails is multiplied by `((1 - c) / 0.27)^0.32` since 2026-12-26 (`mobility-model.md`, section 11.2); before it was `1 + 2 (0.73 - c)` without a source.
- **Start value:** 0.73 for the railway, 0.8 for motorways, 0.6 for state roads in 2023; before it the recorded programme holds the value.

### 8.8 Repair cost and who pays

| Damage | Cost | Payer in reality | In the game |
|---|---|---|---|
| Flood on railways | 2024: about 100 MEUR in Lower Austria (report of the state) | ÖBB, with 70 to 80 % from the federal budget | Transport purse |
| Debris flow on motorways | 2.3 MEUR a year in the mean, 8.5 in 2024 | ASFINAG (tolls) | Transport purse |
| State roads | 22 MEUR in 2015, 80 in 2024 | States; disaster fund up to 50 % | States outside the game; the share of the disaster fund as today |
| Rail break, buckle | No Austrian cost of one found; 2,500 EUR each, the mean of all faults of the ÖBB in 2025: about 0.15 MEUR a year in the game | ÖBB | Part of the maintenance |

**Double count to avoid.** The flood damage of the game has a class "roads" already. So the repair of flooded *roads* stays there, and only the railway and the debris flows on lines are new.

## 9. Interface to the freight model

Read: `economy2/transport` on `game/transport-5` up to commit 93f85a87. Proposal, nothing changed there:

1. **One list of restrictions.** Passenger travel reads `ClosureState::restrictions` and the closures as they are. Heat, cold and wear become `LinkTrigger` or `Restriction` with the causes that exist. Wind has no cause yet: `Storm` is needed, storms block railways more often than snow (section 5).
2. **Values by class of line** from section 5.4 replace the placeholders `rail_speed`, `rail_capacity`, `rail_cm_day`.
3. **Capacity.** The passenger tables bring `lanes` and `paths_day` as columns of `links.csv`. `ClosureState::service(link, day)` then gives capacity times share; passengers and freight fill it together. The freight pays the time of the loaded link.
4. **Condition.** Phase 2 writes `ClosureState::condition` from the maintenance budget; the freight reads it only.
5. **Order in a season:** triggers, closures and restrictions, passenger travel (three rounds with last season's lorries as given), freight with the loaded times, losses.
6. **`winter.service`** stays in the table of the freight; the law `winter_service` sets it.

## 10. Limits

- No observed Austrian delays by train: the ÖBB file is behind terms that the owner must accept. Swiss railways are the best maintained in Europe, German ones among the most delayed; Austria lies between.
- Freight trains and lorries in snow are known from Finland only, up to 15 cm a day.
- Railway speeds are classes by line, trains by segment those of 2020 (Eurostat).
- Trips by purpose are those of 2013/14, before home office and Klimaticket.
- No foreign or transit passengers, no air travel. Tourism has data (nights by region and month) but was not modelled.
- The effect of the condition on faults rests on a Swedish elasticity to tonnes (`mobility-model.md`, section 11.2).
- Cost per km of a second track, of electrification and of roads by class was not found; the works use real projects.

## 11. Phases

| Phase | Content | Done when | Text to write (own estimate) |
|---|---|---|---|
| 1 Demand and supply | `pipeline/passenger_tables.py` (base table of 59 nodes for two markets, lanes, train paths), `sim/upstream-game/src/economy2/passengers/` beside the freight, shared capacity, closures and restrictions act on passengers, one line in the season report. Off by default | Base year meets counts and railway-km within 30 %; new line within half and twice; reactions within the ranges of section 3; 1 ms and 5 ms kept; old saves load | about 80,000 tokens |
| 2 Levers and feedbacks | Transport purse, works 1 to 4 and 7, laws 5, 6, 8, 9, 11, 12, condition and backlog, heat, cold, storm, approval, accessibility, emissions, preview by year of opening; on by default | The recorded programme gives the recorded totals 1995 to 2024; no lever pays for itself without limit | about 120,000 tokens |
| 3 Views | Map layer (load, speed, condition), corridor panel, comparison before a decision, German entries, news | Screens reviewed by the owner | about 60,000 tokens |

At the writing speed of an agent the text is 10, 15 and 7 minutes; building, gates, calibration runs and reviews come on top and are not estimated here.

Roadmap items: (1) passenger tables and base year; (2) passenger step with shared capacity; (3) transport purse; (4) works and laws of travel; (5) condition, backlog and weather damage; (6) feedbacks; (7) preview of long works; (8) views.

## 12. Questions to the owner

1. **Money:** a second purse "transport programme" that starts on the recorded path? *Recommended: yes.* The water fund (316 MEUR in 2020) cannot carry a programme of 3 bn EUR a year.
2. **Role:** the player decides on transport beside water, as one government with two purses? *Recommended: yes, with one line in the introduction.*
3. **Start:** in the recorded years, do the real lines open by themselves and the player only adds, moves or cancels? *Recommended: yes.*
4. **Two markets** (daily and long-distance trips), after the failure of one? *Recommended: yes.*
5. **Base year from the record,** the model gives changes only? *Recommended: yes.*
6. **Accessibility into productivity:** elasticity 0.01? *Recommended: yes, shown to the player as uncertain.*
7. **Carbon price at the pump:** move the cars' part out of `nonpower_cut_max`? *Recommended: yes, in phase 2, with a check of the emission path.*
8. **ÖBB observed runs and timetable, MVO timetable, microdata of the travel survey:** will you accept the terms and place the files in `data/raw`? *Answered on 2026-12-26:* open sets are taken, no request is sent, and the owner registers where a data set needs it; list in section 13.
9. **Free new lines** between any two neighbouring nodes, beside the real projects? *Recommended: yes, at the cost per km of the terrain, marked as rough.*

## 13. Data behind a registration

Checked on 2026-12-26. Nothing was filled in or sent. In the order of their value for the model. **None of them settles the two failed tests since 2019** (Klimaticket, car travel 2017 to 2024): no set with trips by means of transport before and after 2021 was found that a private game may use.

| | Data set | What it would settle | Page | The form asks for | Terms | Size | Use after the files are here |
|---|---|---|---|---|---|---|---|
| 1 | Mobilitätsverbünde Österreich (MVO): timetable of all railways, and of the seven transport associations (GTFS) | trains by line of **all** operators and the times that miss in D4; time from door to door by bus and tram, now a rule | <https://data.mobilitaetsverbuende.at/de/registration> | not readable without a browser; an account with e-mail, protected by reCAPTCHA | "Datenlizenz Mobilitätsverbünde Österreich", close to CC BY 4.0; credit "Datenquelle: Mobilitätsverbünde Österreich OG"; to be accepted by data set. Its text could not be opened here and must be read before use | railway 185 MB (2027) or 268 MB (timetable of 2026), associations 419 MB together | replace the estimated times and trains by line, then repeat D4 and the tests of section 6 |
| 2 | Network Rail (Great Britain): historic delay attribution since 2015 | delay by cause (broken rail, points, weather), the unsourced waiting time and duration of a fault | <https://raildata.org.uk> | according to a user's report of 2024: name, phone, address, kind of organisation; private persons had difficulties | Open Government Licence 3 according to a community wiki; not confirmed at the source | not found | minutes and duration by cause; fit on the years to 2021, test on the later ones |
| 3 | "Mobilität in Deutschland" 2023, single trips | means of transport by distance; working from home. Germany, so only a comparison | via <https://www.bast.de/cs-verkehr> to the Mobilithek | not found | not found; must be read first | not found | check of the rule for trips by distance |
| 4 | ASFINAG traffic data interface | nothing at once: only present values, no archive. Months of recording would give speed by load | <https://contentportal.asfinag.at> | account; purpose and service in which the data are used | CC BY 4.0 with additional terms for non-commercial use; commercial use needs a contract | stream | not recommended |

**Not suited, whatever the form.**

- Statistik Austria, travel behaviour of residents 2012 to 2025 (single trips with means of transport): it would show the ticket in long trips. Its terms admit only members of a university or scientific institution, for one named project, with deletion afterwards. A private game does not meet them. The published yearly reports give the shares by means of transport and were used instead.
- "Österreich unterwegs" 2013/14, single trips: a signed declaration, not a registration. The survey of 2026/27 is to be published as an anonymous data set after its end.
- STATcube: the free account only adds saved tables; larger tables cost a subscription.
- Archives of older timetables (Mobility Database, Transitland): not needed, the provider itself still serves 2023 to 2027.
