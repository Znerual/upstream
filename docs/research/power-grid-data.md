# Open data for the electricity grid: borders, congestion, lines (read 2026-12-27)

Sources for `docs/modules/power.md`, sections 6 and 7. The licences of the first table were read at the source on 2026-12-27, those of the third round (last sections) on 2026-12-28.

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
| ENTSO-E Transparency Platform | outages of single lines (10.1.A/B), redispatch by element (13.1.A) with MW, countertrade, cost | token needed, not there yet | **what it would add**: the element and the power of each measure, and line outages, the largest cause this model cannot see |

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

## What only the owner can obtain

| Data | From | What it would make possible |
|---|---|---|
| API token of the ENTSO-E Transparency Platform (registration, then a request by e-mail): redispatch by element (13.1.A), unavailability of lines (10.1.A/B), generation by unit (16.1.A) | ENTSO-E | a target for internal lines with element and MW, and line outages, their likely largest cause. Each data item has its own reuse terms; read them before the first request |
| Monthly or quarterly generation and consumption by state with a licence for publication | E-Control or Statistik Austria | a test of the balance of a state by season |
| Permission to derive and publish constants from the redispatching record | APG | the border to Germany of round 2 (hours of redispatch); the game would still lack trade schedules |
| Licence for commercial use | JAO | limiting elements and shadow prices since 2022 |
| Written consent for reproduction | operators behind netztransparenz.de | redispatch by plant since 2013 |
