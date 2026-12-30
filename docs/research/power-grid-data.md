# Open data for the electricity grid: borders, congestion, lines (read 2026-12-27)

Sources for `docs/modules/power.md`, sections 6 to 8. The licences of the first table were read at the source on 2026-12-27, those of the third round (last sections) on 2026-12-28.

| Source | Content | Licence, attribution | Use |
|---|---|---|---|
| Fraunhofer ISE, energy-charts API (`api.energy-charts.info`: `cbpf`, `cbet`, `public_power`) | physical flow and scheduled exchange of Austria with each neighbour, generation by type and load, quarter hours, 2015 to today | CC BY 4.0, "energy-charts.info" (API description and the `license` field of the v2 answers). Prices of some zones are for private use only: not taken | may enter a table of the game with attribution |
| SMARD, Bundesnetzagentur | the same flows from the German side | CC BY 4.0, "Bundesnetzagentur, SMARD.de" (page Datennutzung); texts of the site CC BY-ND | possible second source, not needed |
| Open Power System Data, time series | load, wind, sun, prices to 2020; no border flows | mixed by column | not used |
| PyPSA-Eur prebuilt network v0.7 (OpenStreetMap), Zenodo 18619025 | 220 and 380 kV lines and transformers with length, voltage, circuits, rating | ODbL 1.0, OpenStreetMap contributors: a derived table stays a file of its own | reactances and ratings of the DC network |
| JAO Publication Tool, Core flow-based domain | limiting network elements and shadow prices since June 2022 | **not usable**: the terms of use allow internal and research use, forbid automated collection, and ask for a licence for commercial use | none. One request was sent before the terms were read (empty answer); nothing was taken |
| netztransparenz.de, redispatch of the German operators | measures with requesting operator, plant, MW, MWh since 2013 | **not usable**: reproduction needs the written consent of the operators (imprint); the API needs registration | none |
| APG, markt.apg.at and transparency.apg.at, redispatching | measures with start, end, border (`AT>AT`, `AT>DE Tennet`, ...), 2014 to today. From 2023 through the export of the public visualisation, no login | terms of apg.at: personal, non-commercial, non-public use | check only, as before: nothing of it is shipped, the files stay outside the repository |
| APG, system analysis Q4 2022 to Q3 2024; report EPA26 (13 August 2026); project page Kaprun - Weissenbach | names of the limiting lines, dated works | quoted facts | St. Peter - Altheim, Simbach, Pleinting; Tauern - Weissenbach (conductors replaced March to July 2021, 125 km, about 18.5 million EUR); Danube line; transformers in West Tyrol; Inn valley |
| ENTSO-E grid map and static grid model | - | registration or own terms | not used |
| ENTSO-E Transparency Platform | outages of single lines (10.1.A/B), redispatch by element (13.1.A) with MW, countertrade, cost | read with a token on 2026-12-30, see "Fourth round" | the element of a measure is not in it; line outages are not the largest cause (`docs/modules/power.md`, section 8.4) |

## Two findings about these data

1. **The difference between the scheduled and the physical net exchange of Austria is the cross-border redispatch itself.** In the hours with a measure `AT>DE Tennet` it is 0.66 GW, in the others 0.07 GW
   (2019 to 2022). Actual generation less load less schedules separates the hours with a measure almost perfectly (area under the curve 0.88 to 0.96) because the raised output of the plants is in it. So realised thermal and storage
   generation and physical flows must never be a predictor of congestion. The same difference is, on the other hand, an open (CC BY) estimate of the *power* of the cross-border measures.
2. **The fall of the internal hours (1,241 in 2019, 54 in 2022) has a dated cause**: the replaced conductors of Tauern - Weissenbach. Up to February 2021 there were on average about 90 hours a month, from August 2021
   to December 2022 there were 51 in 17 months. The first test (`docs/modules/power.md`, section 5) kept the grid constant over that date.

## Third round (2026-12-28): balances by state and flows by season

| Source | Content | Licence, attribution | Use |
|---|---|---|---|
| Eurostat, `nrg_ti_eh` and `nrg_te_eh` (imports and exports of electricity by partner) | Austria with each neighbour by year, 1990 to 2024; 2025 comes as zeros and is not published | Commission reuse policy, CC BY 4.0; copyright notice and robots.txt read | `regions/austria/power_borders.csv`; response of each border to the net import |
| Fraunhofer ISE, energy-charts API | physical flows, files of round 2 | CC BY 4.0, attribution "energy-charts.info" (section "Data License" of the API description, read again) | pattern of the seasons in `regions/austria/power_regions.toml` |
| Statistik Austria, Energiebilanzen der Bundeslaender 1988 to 2025 | consumption and generation by source, state and year; sources by state from 2005 | general terms: use with the source named and edits marked | `regions/austria/power_states.csv` |
| E-Control | monthly operating statistics | no licence stated, only the request to name the source | not used |

Not opened in this round: OPSD, Ember, JRC-IDEES, Global Energy Monitor, the network development plans and the operators of the state grids. The first four carry no flow by line or balance by state and season as far as their published descriptions
are known here; that was not checked at the source.

## Fourth round (2026-12-30): what the ENTSO-E Transparency Platform holds for Austria

Fetched with the owner's token by `pipeline/entsoe_download.py` (at most one request a second), read by `pipeline/entsoe_records.py inventory`. Source line: "Source: ENTSO-E Transparency Platform (transparency.entsoe.eu), CC BY 4.0; modified".

**Terms.** Free re-use under CC BY 4.0 holds for the items on the platform's list: 10.1.A/B, 11.1, 12.1.F/G, 13.1.A/B/C. Generation and outages of plants (14 to 16) are not on it: a check only, nothing derived from them ships. The current page of the terms answered a program with
HTTP 403 and was not opened; the list is known at second hand and should be read in a browser by the owner before a release.

Development years (the years from 2022 on were sealed until the test of `docs/modules/power.md`, section 8, and follow below):

| Item | Series | 2015 | 2016 | 2017 | 2018 | 2019 | 2020 | 2021 |
|---|---|---|---|---|---|---|---|---|
| 13.1.A measures inside Austria | number | 0 | 2 | 0 | 57 | 275 | 171 | 70 |
| | GWh | - | 0 | - | 2.9 | 25.9 | 0.5 | 0.2 |
| 13.1.A towards TenneT | number | 367 | 428 | 712 | 693 | 629 | 508 | 545 |
| | GWh | 43.8 | 0 | 0 | 1,801 | 1,620 | 1,301 | 2,478 |
| 13.1.A from TenneT | number | 3 | 3 | 25 | 47 | 57 | 42 | 32 |
| 13.1.C cost | million EUR | 22.4 | 28.8 | 90.3 | 116.6 | 148.5 | 133.7 | 99.8 |
| 10.1.A/B lines, zone border with Germany (each way) | outages | not asked | not asked | not asked | 10 and 9 | 148 and 149 | 174 | 0 |
| 10.1.A/B lines, control area of TenneT (each way) | outages | not asked | not asked | not asked | 5 | 132 | 199 | 45 (5 forced) |
| 15.1.A/B outages of units | forced | 50 | 54 | 83 | 101 | 188 | 341 | 457 |
| | planned | 51 | 107 | 176 | 249 | 148 | 113 | 128 |

Later years, 2026 to November:

| Item | Series | 2022 | 2023 | 2024 | 2025 | 2026 |
|---|---|---|---|---|---|---|
| 13.1.A measures inside Austria | number (GWh) | 12 (0) | 85 (0.1) | 72 (0) | 24 (0.2) | 56 (1.4) |
| 13.1.A towards TenneT | number | 480 | 327 | 339 | 584 | 553 |
| | GWh | 1,812 | 678 | 478 | 808 | 870 |
| 13.1.A from TenneT | number | 14 | 144 | 163 | 76 | 36 |
| 13.1.C cost | million EUR | 94.1 | 138.9 | 84.6 | 88.9 | 70.8 |
| 10.1.A/B lines, control area of TenneT, from Austria | outages (forced) | 175 (0) | 452 (2) | 371 (4) | 349 (5) | 656 (4) |
| 15.1.A/B outages of units | forced | 441 | 479 | 384 | 276 | 271 |
| | planned | 223 | 158 | 240 | 151 | 174 |

Outages of lines at the other borders (10.1.A/B), from Austria / towards Austria, by year of the start, 2026 to November:

| Border | 2018 | 2019 | 2020 | 2021 | 2022 | 2023 | 2024 | 2025 | 2026 |
|---|---|---|---|---|---|---|---|---|---|
| Switzerland | 312 / 164 | 19 / 14 | 21 / 14 | 48 / 34 | 135 / 20 | 213 / 71 | 88 / 62 | 71 / 43 | 104 / 77 |
| Italy (north) | 65 / 6 | 180 / 18 | 67 / 18 | 130 / 46 | 99 / 75 | 374 / 371 | 423 / 388 | 57 / 56 | 492 / 482 |
| Slovenia | 183 / 60 | 50 / 8 | 55 / 10 | 72 / 6 | 33 / 3 | 99 / 100 | 109 / 132 | 77 / 100 | 96 / 108 |
| Hungary | 221 / 130 | 29 / 8 | 34 / 9 | 49 / 10 | 19 / 6 | 1 / 1 | 22 / 33 | 15 / 27 | 13 / 17 |
| Czech Republic | 195 / 219 | 29 / 25 | 20 / 26 | 35 / 26 | 29 / 27 | 20 / 20 | 25 / 38 | 24 / 34 | 26 / 30 |

Forced outages are at most 9 a year for each border. The same outage may stand under both directions, and up to 2020 under the bidding zone and the control area; the numbers may not be added up.

Generation by unit (16.1.A), a sample of the 15th of each month from January 2015 to November 2026 (143 days, all with data; check only):

| | 2015 to 2023 | 2024 | 2025 and 2026 |
|---|---|---|---|
| Units | 35 to 38 | 45 | 26 |
| of these gas; hard coal; pumped storage; run-of-river; reservoir | 11 to 15; 1 to 5; 6 or 7; 9 or 10; 4 | 13; 0; 17; 10; 5 | 13; 0; 12; 0; 1 |

The set of units is not constant: run-of-river plants are no longer reported in the sample of 2025 and 2026, and pumped storage rises from 7 to 17 units in 2024. A series over that change is not comparable.

No countertrade (13.1.B) is on record with TenneT, TransnetBW or the German zone; towards Switzerland there are 2,263 entries, all of 2025 and all with 0 MWh. The countertrade from Switzerland (many small entries from 2015 on) and with Italy, Slovenia, Hungary and the Czech Republic was not fetched in full: no test needs it. Measures with Switzerland, Italy, Slovenia, Hungary, the Czech Republic and TransnetBW: at most 60 a year for each border and direction (the answer for the Czech Republic towards Austria in 2015 fails inside the platform). A named element stands in 5 of the 2,283 measures towards TenneT from 2022 on and in none inside Austria.

- **Gaps.** The energy of the measures is missing (0 MWh) in every year before July 2018 and in 561 of the 573 internal measures of 2018 to 2021. The element is a placeholder ("Virtual Tieline APG-TENNETDE", "Virtual Internal Line APG"), "-" or missing in 97 % of the measures of 2018 to 2021 towards TenneT and in all internal ones.
  From 2015 to 2017 118 of 1,542 entries towards TenneT name St. Peter - Altheim, - Pleinting, - Simbach or Hausruck.
- **Lines** are listed only where they cut an exchange between zones; there is no list of outages of lines inside Austria (request by control area: empty).
- **Offered capacity** (11.1.A): from 2015 to 2021 for Switzerland, Slovenia, Hungary and the Czech Republic (at most 70 hours a year missing), from October 2018 for Italy; for Germany only October 2018 to March 2020. **Physical flows** (12.1.G): every hour from 2015 (Germany and Italy from October 2018, the start of the bidding zone); at most 71 hours a year missing (Hungary 2020). From 2022 the flows are complete but for 18 hours (Italy 2024). The capacities of Slovenia, Hungary and the Czech Republic end on 8 June 2022, when the Core region began flow-based coupling; Switzerland and Italy go on.
- The rows of measures count after identical ones are joined. The outages count the latest revision, without withdrawn ones.

## What only the owner can obtain

| Data | From | What it would make possible |
|---|---|---|
| Permission to use items 14 to 16 of the ENTSO-E Transparency Platform (outages and generation of plants), or a look at its current terms in a browser | ENTSO-E, or each owner of the data | availability of the thermal plants by season as constants of the hourly balance; the test passed (`docs/modules/power.md`, section 8.4) |
| Monthly or quarterly generation and consumption by state with a licence for publication | E-Control or Statistik Austria | a test of the balance of a state by season |
| Permission to derive and publish constants from the redispatching record | APG | the border to Germany of round 2 (hours of redispatch); the game would still lack trade schedules |
| Licence for commercial use | JAO | limiting elements and shadow prices since 2022 |
| Written consent for reproduction | operators behind netztransparenz.de | redispatch by plant since 2013 |
