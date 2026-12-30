# Transport links and closures: data, literature, design

Phase 0 of the transport model (owner request of 2026-12-25: logistics by rail and road in the economic model, with
floods and debris flows that interrupt the paths). Since section 13 it is part of the economic model. The prototype is a set of Python
scripts in the working copy (`data/logs/transport/`, not versioned); this page holds every parameter and result.

## Summary

Sections 1 to 8 are the first round (phase 0), sections 9 and 10 the second (phase 0b), section 11 the plan for the Rust core,
section 12 tables, graph, routes and closures in Rust with three corrections of section 10, section 13 the effect on the economy in the game. Works of the player against closures: sections 22 to 25, four tests failed, nothing is built. Renewal works on the lines in use, another question: section 26, 11 of 14 rows of the test passed, 3 failed, nothing is built. Sixth try, judged by part: section 27, motorways and railways each miss one rule of eight, nothing is built. Seventh try, the missing payer rule for motorways on older calls: section 28, 15 unseen families of 20 required, so the test was not run and nothing is built.

**Since 2026-12-29.** The motorway works of section 28 are shown in the game as class C and act on nothing (`docs/design/feature-classes.md`). The rate of debris flows, the lengths of closed roads and the rate of blocked roads and railways
in deep snow are no longer the single estimates of sections 12 to 20: `docs/research/closure-cases.md` has the cases, ranges and sources. The figures in the sections below are those of their time.

- Open data are enough for a corridor graph that may ship: roads and railways from the GIP (CC BY 4.0), freight from Eurostat
  (CC BY 4.0) and Statistik Austria. OpenStreetMap is not needed.
- The second model builds the tonnes from published statistics instead of the trade table. On the five main road passes it gives
  0.71 to 0.94 of the record; two of the five (Tauern, Wechsel) are held out. At 38 counting sections the median ratio is 1.02, and 76 % are
  within 30 %. Small passes are wrong by a factor of 2.5 to 4.
- Closures of a single link cost money and rarely stop goods: EUR 2.5 to 17 per diverted tonne.
- Detours: the Gleinalm closure of 2024 is reproduced; the Arlberg closure of 2024 on four of five sections; the Tauern closure of 1999 is right on
  the Schoberpass and still too high on the Brenner.
- The snow rule now has a realistic frequency on the Arlberg (0.7 closures a year), but missed all three closures of the
  held-out winter 2011/12. Floods and debris flows have a plausible frequency at best; single historic closures are not predicted.
- **Verdict:** good enough to build cost and capacity on corridors. Not good enough to show tonnes on small passes as facts or to claim
  that a given storm closes a given line.

## 1. Data and licences

| Source | Content | Licence | Verdict |
|---|---|---|---|
| GIP.at routing export (2026-07) | all roads and railways of Austria with class, speed, lorry access, length, tunnels (partly) | CC BY 4.0, "Datenquelle: gip.gv.at" | ships |
| Eurostat road, rail and waterway freight | tonnes and tkm by goods, distance class, partner country | CC BY 4.0 | ships |
| Eurostat Comext DS-045409 | foreign trade in tonnes by partner and chapter | CC BY 4.0 | ships |
| JRC river flood maps | depth for 10 to 500 years | as in `docs/modules/flood-maps.md` | derived table ships |
| OpenStreetMap | roads, railways | ODbL 1.0 | possible, not needed (below) |
| Observatory of transalpine freight, report 2024 | tonnes by pass 1999 to 2024 | reuse terms not found | comparison only |
| Torrent and avalanche event cadastre | dated debris flows | offline only, as decided for the hazards | offline only |
| ASFINAG lorry counts | counts by section and month | no open data set found | blocked |
| STATcube freight between states | origin and destination by state | no open access | blocked, manual export by the owner |
| ÖBB closure log | closures with cause and duration | none found | blocked, needs a request |
| TEN-T and GISCO networks, ÖBB open data | corridors, stations | not examined, the GIP covers the need | open |

**What the ODbL would mean.** A table of links derived from OpenStreetMap is a Derivative Database. If it ships, it must be under
the ODbL (section 4.4), and a machine-readable copy or the method must be offered (4.6). Aggregation does not avoid this: the
guideline of the foundation calls a result a Produced Work only if it is not intended for the extraction of the data,
with images and printed maps as examples, and a table that the game reads is a database. Its limit for an insubstantial
extract is about 100 features, not repeated. The rest of the package would not be affected (4.5 a, Collective Database), so an
ODbL table can ship as a file of its own, as `grid_ties.csv` does. This is a reading of the texts, not legal advice.

**Gaps of the GIP.** It ends at the border, so detours abroad are great circles times the detour factor of the Austrian links
(1.40 road, 1.21 rail). Tunnel flags are incomplete. It shows the network of 2026: openings since the event years
must be handled by a year of opening per link.

## 2. Literature and events

Read in the parts used: van Ginkel et al. 2021 (flood damage of roads), Kellermann et al. 2015 (railway damage from the March flood of 2006: EUR 11,700, 135,550 and
702,200 per 100 m of double track in three damage classes), Pregnolato et al. 2017, de Jong et al. 2014, the elasticity
review of Significance and CE Delft, the LowCarb-RFC paper, Schweizer et al. 2008, Pfurtscheller 2014, Pfurtscheller and
Genovese 2018, the observatory report 2024, the parliamentary answer 2168/AB-BR/2005. Searched for closure times without
a usable figure: Schlögl et al. 2019, Koks et al. 2022. **Not read, only summaries:** Bachner 2017 (weather costs of EUR 47 million a year on roads and 18 on
railways, indirect effects larger), Colon et al. 2021; the publisher refused the download (state after the second round: section 10).

| Event | Record | Source |
|---|---|---|
| Tauern tunnel fire 1999 | closed 29 May to end of August | observatory, Tyrol traffic report 2000 |
| Winter 1999 | Paznaun road closed repeatedly from 6 February, at the end for a week; Arlberg axis closed for a time, dates not found | press, Alpine Convention |
| Arlberg railway 2005 | flood of 22 and 23 August, open again on 3 December | parliamentary answer |
| Northern Railway 2006 | about 10 km flooded, more than EUR 41.4 million | Kellermann et al. |
| Felbertauern road 2013 | rockslide on 14 May, bypass open on 27 July | Pfurtscheller and Genovese |
| Flood of June 2013 | many links; corridor Kufstein to Salzburg planned open on 12 June; ÖBB damage EUR 75 million | press of 4 to 7 June |
| Arlberg railway January 2019 | closed for avalanche danger from Sunday 13 January (from a search summary) to Friday 18 January, 18:00 | vol.at |
| Danube June 2024 | sections closed for 2 to 4.5 days | DORIS list |
| New Western Line 2024 | closed 15 September to 15 December; freight at 75 % or more from October | Rail Cargo Group |

## 3. Parameters fixed before the comparison

The values below were taken from their sources and written here before the prototype was compared with any record.
What had already been seen by then is listed under "What was not blind".

| Quantity | Value | Source |
|---|---|---|
| Lorry, per km and per hour | EUR 0.87 and EUR 35.40 (2015) | LowCarb-RFC working paper 15-2018 (Fraunhofer ISI), table 16, read |
| Load of a loaded lorry | 15.0 t | Eurostat `road_go_ta_tott`, Austria 2022: 26,830 million tkm on 1,790 million loaded vehicle-km |
| Freight train, per km and per hour | EUR 8.00 and EUR 316.20 (2015) | same table 16, general cargo |
| Load of a train, speed | 500 t, 51 km/h | same paper, network mean and Flemish example |
| Loading and unloading, rail and ship | EUR 9.38 per t | same table 16 |
| Ship, per km; load | EUR 22.60; 1,000 t | table 16; the load is an estimate |
| Value of time of the goods | EUR 1.0 (road) and 0.24 (rail) per t and hour | de Jong et al. 2014, read: about EUR 5 and 1.2 per t and hour in total, 20 % of it for the cargo |
| Spread of route costs between shippers | 15 % (log-normal, 200 fixed draws) | estimate |
| Freight that a closed railway keeps on detours by rail | at most 40 % | Rastatt 2017: less than 40 % of the theoretical detour capacity was usable and 33 % of the trains ran (railfreight.com, read) |
| Price elasticity of road tkm | -1.0, of which mode choice -0.4 and demand -0.6 | de Jong et al., price sensitivity of road freight (Significance and CE Delft), read |
| Water depth that closes a road | 0.3 m | Pregnolato et al. 2017, read; used for railways too (estimate) |
| New snow that closes a pass | 57 mm water equivalent in three days on units of at least 1,200 m, and the day after | Schweizer et al. 2008 (57 cm at Weissfluhjoch for avalanches that reach the Davos road, read), at 100 kg/m3 |
| Days closed by a flood | road 4, railway 10, Danube 3 | reports of June 2013 (roads still closed on 4 and 7 June, corridor line Kufstein to Salzburg back on 12 June) and the DORIS closure list of June 2024 (2 to 4.5 days) |
| Days closed by a debris flow | 1 | estimate |
| Tunnels | nodes more than 30 m above a line of 6 % (road) or 3.5 % (rail) grade from the rest of the path, and links flagged below ground | estimate |

The elasticity was not used in the end: the prototype moves the part that the railway cannot keep to the road and lets no
demand disappear.

What was not blind: the quarterly rail tonnes of 2005 and 2024, the recovery shares and the loss that Rail Cargo Group
gave for autumn 2024, the statements that lorries on the Brenner rose by 14 % in 1999 and that Tauern volumes grew by
83 % from 1999 to 2024, and the Rastatt totals. Not read before the comparison: the Felbertauern study of 2018, the
report on the Tyrolean losses of 2005 (Pfurtscheller 2014) and the pass volumes of 1999 and 2000.

## 4. Predictions written before the held-out sources were opened

Second run of the prototype (after the first, two changes that no closure record motivated: interstate tonnes limited to
the national tonnes carried over more than 50 km, and no through lorries on the Felbertauern, Pass Thurn, Reschen and
Fernpass roads).

- Tauern motorway closed (29 May to end of August 1999, volumes of 2024): 68 % of its tonnes move to the Brenner, 15 % to the
  Schoberpass, 16 % to the Felbertauern; +75 km, +1.1 h and EUR 7.6 per tonne.
- Felbertauern road closed (77 days of 2013): 83 % of the goods move to the Tauern motorway, 12 % to the Brenner; no extra
  distance on average for goods, EUR 0.4 million.
- Arlberg railway closed (102 days of 2005): 1.07 million t affected, +86 km by rail; 0.64 million t move to the road (420
  loaded lorries a day), EUR 13.3 million, 0.35 billion tkm less by rail.

## 5. Prototype

**Graph.** 9 state nodes, 28 junctions and borders, 15 nodes abroad. Each Austrian link is the fastest (road) or shortest (rail) path in the
GIP between its nodes, with its km per model unit, km outside tunnels and km in the flood maps.

**Flows.** Tonnes of 2022. Between the states: values of the trade table of the economic model, converted by goods group
with the national tonnes. Foreign: Comext tonnes without crude oil, gas and electricity, shared over the states by
exports and use; rail share by partner country. Transit: trade between other countries, with one factor per pair of country groups fitted to
the pass tonnes of 2024.

| Million t | Reschen | Brenner | Felbertauern | Tauern | Schoberpass | Semmering | Wechsel |
|---|---|---|---|---|---|---|---|
| Road, record 2024 | 0.6 | 38.3 | 0.8 | 15.8 | 19.5 | 6.4 | 21.3 |
| Road, model | 0.5 | 30.7 | 1.1 | 25.1 | 23.1 | 16.4 | 9.8 |
| of it Austrian flows (not fitted) | 0.5 | 8.0 | 1.1 | 6.7 | 22.4 | 14.4 | 7.6 |
| Rail, record 2024 | | 13.9 | | 6.9 | 5.8 | 9.3 | |
| Rail, model | | 11.8 | | 9.7 | 7.4 | 9.5 | |

**The trade table carries too many heavy goods between states.** Its values give 151.7 million t by road between the states and 29.8 billion tkm;
the national road total is 16.9, of which at most 12.3 over more than 50 km. Stone and gravel make most of it (64.8 against 14.2 million t).
The second run therefore limits each goods group to the national tonnes carried over 50 km. That gives 77.6 million t and
15.3 billion tkm, still about a quarter too much. This is a change after the first look at the result.

### Closures against the record

| Case | Model | Record | Verdict |
|---|---|---|---|
| Tauern 1999, where the lorries went | Brenner 68 %, Schoberpass 15 %, Felbertauern 16 % | 1999 against 2000: Tauern -3.4 million t, Schoberpass +1.3, Felbertauern +0.2, Brenner -0.2 | **wrong**: too much to the Brenner, too little to the Schoberpass. The Brenner also rose by 14 % against 1998, so part of the gain may be hidden in its trend |
| Felbertauern 2013, extra cost for goods | EUR 0.4 million, no extra km on average | EUR 0.76 to 1.41 million for three months, about 97 extra km per heavy lorry (mean of three routes); 100 heavy lorries a day against about 200 in the model | **too low** by a factor of 2 to 3; one node per state hides the local traffic of East Tyrol |
| Arlberg railway 2005, rail tkm | -0.35 billion in 102 days | -0.22 in the third and -0.18 in the fourth quarter against 2004 | same size, **not evidence**: the first quarter, before the flood, was 0.49 lower and the second level |
| Both Western Lines 2024 | -0.26 billion tkm in 25 days | rail tonnes of the quarters 3 and 4 were 2 % and 1 % above 2023 | **too pessimistic**: the 40 % kept on detours comes from Rastatt; the operator reports 75 % or more from October |

The Tyrolean study of 2005 (Pfurtscheller 2014) gives no closure cost to compare with: it names disrupted transport as the main cause
of lost revenue, and a small positive net effect on the regional product through repair work.

### Triggers against the record, 1961 to 2023

| Trigger | Hits | Misses and false alarms |
|---|---|---|
| Snow, 57 mm in three days (new) | Arlberg February 1999 (7 to 10 and 18 to 26 February); Arlberg January 2019 (6 to 8 and 13 to 16 January, record 13 to 18) | February 2012 missed (27 mm at most). 8.8 closed days a year on the Arlberg, 5.1 on the Tauern motorway, 4.4 in the Inn valley: a motorway and a broad valley need protection classes |
| Debris flow (rule of the game) | June 2013: 5 of 10 reported closures that could be placed on a link | August 2005 on the Arlberg, May 2013 on the Felbertauern (snow melt, not rain); 9 more links triggered in June 2013 without a report found |
| Flood maps with protection | Northern Railway 2006: 12.0 km against about 10 km | August 2005; June 2013 on one link only; August 2002 only 1.2 km on the line to Passau |

With the protection level ignored and a 30-year limit, 2002, 2013 and 2006 appear on the Danube, Salzach and March, but not the Arlberg in 2005, at 0.05
closures per link and year. This was tried after the comparison and is a suggestion only. A higher snow limit (100 mm) would keep
1999, 2018 (108 mm) and lose 2019 (96 mm) at 0.5 events a year on the Arlberg.

Durations cannot be predicted from the triggers. The long ones (74 to 102 days) follow destroyed structures; most
closures last hours to days. No open series of closure durations was found.

## 6. Design options and recommendation

**(a) Network.** One node per state with distances only; corridor graph; real network. Recommended and decided: corridor graph, with two
additions that the prototype asks for: two or three nodes in Tyrol, Carinthia, Lower and Upper Austria, and a year of
opening per link. The real network is on the roadmap (`docs/design.md`, section 9, item 28).

**(b) Economy.** Cost and capacity on flows, on by default with the economic model.

- Cost: extra EUR per tonne of the best remaining routes, converted by the tonnes per EUR of the product, added to the buyer's
  price; the money goes to H49 as revenue and cost.
- Capacity: a share per (product, from, to, week) that multiplies `fill` in step 3 of `shock.rs`, and shares on imports and
  exports by border. It falls below 1 only where rail cannot keep its goods, where no route is left, or in the days before
  the traffic is rearranged. Iceberg costs were rejected: they destroy goods and distort the accounts.
- Mode by product from the Eurostat tables. Bulk goods (ore, coal, oil products, steel) hang on rail and the Danube. Services do not use the graph.

**(c) What closes a link.** Units crossed outside tunnels, with a protection class per link (motorway, main railway, pass road, Danube).

| Cause | Trigger | Duration | Repair |
|---|---|---|---|
| Flood | flood maps, with the protection of the link and not of the settlement (to be set on 2002 and 2005, tested on 2006 and 2013) | 4 days road, 10 days rail, 3 days Danube | railway EUR 11,700 to 702,200 per 100 m; roads by van Ginkel et al. |
| Debris flow | existing trigger, times a chance per open km from the event cadastre | drawn: mostly 1 day, rarely weeks to months | per event |
| Avalanche, snow | **new**: 57 mm water equivalent in three days on units above 1,200 m, only on pass roads and unprotected railways | while the rule holds and one more day | none, or clearing |

Federal roads and railways are paid by the federal budget, state roads by the state. The player pays only for works that the player builds.

**(d) Code.** New cause `TRANSPORT = 8` in `shock.rs` (`CAUSES` 8 to 9, the reader for old saves is step 5 of section 11), a field
`transport` in `Disturbance`. The trade table stays; its tonnes are limited per goods group as in section 5.

**(e) Views and works (later).** Map layer with load and closures, "Trade" tab with detours, page Why with the cause; galleries, raised lines and
second routes as works of the player.

**(f) Save and determinism.** (Corrected in section 11, step 5: a ninth cause is not filled with zero by itself.) The save holds the closures with their end dates; routes are computed again. All draws come from a stream
of their own. Models off, or a package without the tables, stays byte-identical, and the page of the economy says that transport is not modelled.

**(g) Run time.** Measured on one core: 0.17 ms for all pairs of the corridor graph (107 mode nodes, 328 arcs). With 16 cost draws that is
about 3 ms for each new set of closed links; a season without closures costs nothing.

| | Budget per season |
|---|---|
| No closure | 0 ms |
| Usual season with closures (1 to 3 sets) | 10 ms |
| Worst case (6 sets and the weekly solver) | 35 ms, to be tested |
| Real network, one draw per set | 182 ms measured for 60 origins on 115,885 nodes; with 16 draws about 3 s, so it needs contraction to junctions and precomputed routes |

## 7. Build plan

1. **Core.** Python writes the tables (links, units, tonnes per EUR, modes, transit); Rust holds graph, routes, cost and capacity in `shock.rs`, cause 8,
   save, switch (on). Gates: byte-identical with models off; season cost inside the budget; passes closer to the record than in section 5; 1999 and 2013
   run again; campaigns to 2100 over several seeds with closures per decade, cost and output; effect on the reference scores and
   scenario targets reported, not tuned.
2. **Hazards.** Protection classes, flood rule for links, snow rule, durations, repair cost. Fit before 2006, test on 2006, 2013 and 2019. With warming the
   snow closures should fall, which is a check on the campaigns.
3. **Views and works.** Map layer, Trade tab, page Why, German entries, then works.

Size: phase 1 is the largest (a new module, table writer, save step, campaign runs); phase 2 is small in code and limited by missing closure records;
phase 3 is interface work.

## 8. Limits

One year of tonnes (2022) against passes of 2024. Region weights of the partner countries, the split of overseas trade over the north and the
Adriatic, and the ship load are estimates. Tolls, night bans and driving times are not in the costs. No congestion. The through-lorry
bans on four roads were set from recollection and the pass record, not from the regulations. The September 2024 flood lies outside the
weather record of the package, so its trigger could not be tested. Tunnel lengths come out too short on some passes.

## 9. Second round (phase 0b): what is fitted, what is held out

This section was written and committed before any traffic on a pass or at a counting station was compared with the second model.
The records had been seen in the first round, so the hold-out is a rule about fitting, not blindness.

**New sources.**

| Source | Use | Licence |
|---|---|---|
| Statistik Austria, road freight on Austrian roads 2023 to 2025 by type of traffic and by state of loading and unloading (ODS), traffic statistics 2023 (PDF): partners of the cross-border freight, country pairs of the transit, distance classes. All lorries, foreign ones included | input | reproduction, change and distribution allowed with source |
| Eurostat road_go_na_rl3g, road_go_na_ru3g (national road freight by NUTS 3 region of loading and unloading, 2024), road_go_na_dctg (distance classes by group of goods) | input | CC BY 4.0 |
| Eurostat rail_go_trsorde (rail transit by country pair, 2024), rail_go_intcmgn, rail_go_intgong | input | CC BY 4.0 |
| ASFINAG lorry tolls of the special sections 2023 (times 1.074 for 2024), tariff 2024 of EUR 0.473 per km for four axles and more | input | facts of a tariff |
| ASFINAG monthly counts of lorries over 3.5 t, about 270 stations, 2022 to 2025 | test only | licence not stated on the page; not shipped |
| Köll, MONITRAF: route split Germany to Italy, 1994, 1999, 2004 | test only | not shipped |

**Graph.** 40 Austrian nodes with freight for the 35 NUTS 3 regions (Tyrol 5 regions, Carinthia 3, Lower Austria 7, Upper Austria 5),
junctions and border points; 80 road and 55 rail links in Austria from the GIP, 78 links abroad, 6 on the Danube (counts corrected after the first run).

**Road tonnes.**
- National: tonnes loaded and unloaded per region, spread over pairs with a deterrence exp(-km / b) per group of goods; b is fitted
  to the share of the tonnes above 50 km and above 150 km. The trade table of the model is not used, only compared.
- Cross-border: partner country by state, from the margins; one distance parameter fitted to the tonne-kilometres inside Austria.
- Transit: Comext country pairs, scaled to the published pairs and totals of the consolidated road statistics.

**Fitted to traffic on passes:** the spread of the route choice (0.05 to 0.3) and one weight of the tolls (0.5 to 1.5), on the road tonnes
of the **Brenner and the Schoberpass** only. The version without any such fit (0.15, 1.0) is reported too.

**Held out:** road tonnes on the Tauern, Semmering, Wechsel, Reschen and Felbertauern; all rail passes; all counting stations;
transit tonne-kilometres; the route split Germany to Italy in 2004; the closures of the Tauern motorway tunnel 1999,
the Arlberg road tunnel 2024, the Gleinalm tunnel in June 2024 and the Felbertauern road 2013.

**Route cost.** Values of section 3, plus tolls per link (Austria by section; abroad per km: Germany 0.348, Italy 0.20, Switzerland 0.95,
Czechia 0.20, Slovakia 0.22, Hungary 0.35, Slovenia 0.43; the last five are approximate and not from a tariff table), plus the fuel for the
climb, EUR 0.020 per metre and lorry (40 t, 42 % efficiency, 40 % of the energy not recovered downhill) and EUR 0.4 per metre and train. Through lorries are
kept off the Felbertauern, Pass Thurn, Reschen, Fernpass, Lofer, Ennstal and Klagenfurt to Judenburg roads (bans; the last three not checked against the regulation).

**Pass mark.** The five main road passes within 30 % of the record, the held-out ones named separately; the counts with a median deviation below 30 %.

**Snow trigger.** The threshold is fitted to the closures of the Arlberg railway dated by the press in the winters 2017/18 to 2020/21
and tested on 2011/12 and 1998/99, for the days closed and for the number of events.

## 10. Results of the second round

### Changes made after the first look

The first run of the second model gave 17.1 million t on the Brenner (record 38.3) and 19.9 on the Tauern (15.8). These changes followed. The
values come from outside evidence and were not tuned, but **the held-out records had been seen when they were made**:

1. Weights of the regions abroad from the regional GDP of 2022 instead of guesses.
2. 55 km/h for lorries off the motorways, also on seven foreign links without a motorway.
3. Motorway A1 west of Vienna closed to through lorries. This was inferred from a counting station, which therefore is no longer held out.
4. Polish transit split over Brno and Prague by GDP.
5. An error in the graph: paths began up to 4 km from the node, so links were too short. The missing ends were added.
6. **The Semmering is now fitted.** It stood at 1.9 times the record. One extra cost of EUR 3 per tonne on the S6, chosen from six values,
   brings it to 0.94. Its cause is not known.

The fit on Brenner and Schoberpass chose the values set before any fit (spread 0.15, tolls 1.0), so both versions are the same model.

### Road and rail tonnes, 2024, million t

| Road | Reschen | Brenner | Felbertauern | Tauern | Schoberpass | Semmering | Wechsel |
|---|---|---|---|---|---|---|---|
| Record | 0.6 | 38.3 | 0.8 | 15.8 | 19.5 | 6.4 | 21.3 |
| Before (phase 0, transit fitted to all passes) | 0.5 | 30.7 | 1.1 | 25.1 | 23.1 | 16.4 | 9.8 |
| Ratio before | 0.8 | 0.80 | 1.3 | 1.59 | 1.18 | 2.55 | 0.46 |
| After, without the Semmering cost | 2.4 | 29.5 | 2.2 | 11.2 | 17.5 | 12.2 | 13.7 |
| **After** | 2.4 | 29.4 | 2.2 | 11.2 | 16.3 | 6.0 | 17.7 |
| **Ratio after** | 3.86 | 0.77 | 2.56 | 0.71 | 0.84 | 0.94 | 0.83 |
| Role | held out | fitted | held out | held out | fitted | fitted | held out |

| Rail (nothing fitted to a pass) | Brenner | Tauern | Schoberpass | Semmering |
|---|---|---|---|---|
| Record | 13.9 | 6.9 | 5.8 | 9.3 |
| Before | 11.8 | 9.7 | 7.4 | 9.5 |
| After | 12.1 | 4.4 | 6.7 | 8.0 |
| Ratio after | 0.87 | 0.64 | 1.15 | 0.87 |

| Other records (road) | Model | Record |
|---|---|---|
| Counting sections (38): median ratio; median factor of deviation; within 30 %; within a factor of 2 | 1.02; 1.22; 76 %; 95 % | |
| Transit, billion tkm (before the Semmering cost) | 17.7 | 18.1 |
| Germany to Italy, share of Brenner, Tauern, Swiss passes, % | 60, 5, 34 | 71, 8, 16 (2004) |

The pass mark (five passes within 30 %, median deviation of the counts below 30 %) is met, with the Tauern at the edge, and only after one
more parameter than announced. All main passes are too low: the Swiss passes take twice their share of the traffic between Germany and Italy. The worst
sections are Eisenstadt to Wiener Neustadt (3.8 times the count) and Villach to the Karawanken tunnel (0.4). Rail stays too low in total: 16.5 of 21.0 billion tkm.
The six Danube links were not compared again.

### Trade between the states: table or conversion?

The same national tonnes (326 million t in 13 groups) were split once by the value shares of the trade table and once by the distance model.

| Million t between states | Stone, gravel | Glass, cement | Other 11 groups | Sum |
|---|---|---|---|---|
| Shares of the trade table | 54.8 | 25.1 | 55.8 | 135.7 |
| Distance model (fitted to the distance classes) | 14.0 | 13.4 | 47.2 | 74.6 |

- **The fault lies in the trade table read as tonnes, and mainly in two groups:** 53 of the 61 million t too much are stone, gravel, glass and cement. The table
  sends 45 % of the stone to another state, the distance model 11 %. For the other groups table and distances agree within about 20 % in sum.
- The conversion with one density per group is not the main cause, because the split is wrong with the same tonnes. Its part cannot be excluded for stone: the
  product also holds dear minerals that do travel far.
- The comparison of phase 0 was also unfair: it set all trade between states against trips above 50 km, but trips between Vienna and Lower Austria are shorter.
- The distance model is no measurement. It puts only 1 % of the stone above 50 km, against 10 % in the statistics, so the truth lies between the two.
- As decided, the trade table stays. The transport tonnes use the distance model. (Since section 14 the tonnes are the prior of the trade in these two groups.)

### Closures

| Closure | Model | Record | Verdict |
|---|---|---|---|
| Tauern motorway 1999, no toll per km | Schoberpass 32 % of the diverted tonnes, Brenner 38 %, Felbertauern 26 % | against 2000: Tauern -3.4 million t, Schoberpass +1.3 (38 %), Felbertauern +0.2 (6 %), Brenner -0.2 | **half**: Schoberpass right (15 % in phase 0), Brenner and Felbertauern too high. Yearly totals hide part of the change |
| Gleinalm tunnel, June 2024 | 93 % over Bruck | A9 -1,714 lorries a day, S35 +1,690, S6 +1,746 against June 2023 | **right** |
| Arlberg road tunnel 2024 (May to October against 2022) | lorries a day: Bludenz -648, west of Landeck -754, Kufstein +429, Pfänder +508 | -726, -869, +346, **-769** | **four of five** (with the tunnel itself); at the Pfänder the sign is wrong. The tunnel was closed in the summer of 2023 as well: open years to compare with are 2022 and 2025, not 2023. Much of the Arlberg traffic goes on to Germany and stays there during the closure |
| Felbertauern road 2013 | EUR 4.8 million in 77 days; 494 lorries a day | EUR 0.76 to 1.41 million; 185 a day | **too high**, mainly by the traffic. With the recorded lorries the model cost is about EUR 1.8 million |

The closure of the Arlberg railway in 2005 was not run again; it was no evidence in phase 0. One week without the Brenner motorway costs EUR 9.3 million in the
model (no congestion, no record).

### Snow

Eight closures of the Arlberg railway could be dated from press reports. The search was not complete, so counts are lower bounds.

| Closure | Days | Largest snowfall in three days, mm water |
|---|---|---|
| 20 February 1999 | about 4 to 5 | 134 |
| 6 January 2012 | about 4 to 5 | 70 |
| 21 January 2012 | 1.1 | 60 |
| 15 February 2012 | 2.0 | 27 |
| 18 January 2018 | under 1 | 40 |
| 21 January 2018 | 3.2 | 108 |
| 13 January 2019 | about 5 | 96 |
| 14 January 2021 | 2.5 | 101 |

- **Fitted** on the winters 2017/18 to 2020/21: 95 mm in three days, and the day after. 3 of 4 closures found, no false alarm, 8 days against 14.
- **Test:** February 1999 found (6 days against 5). **Winter 2011/12 failed:** 0 of 3 found and one false alarm.
- **Frequency** 1961 to 2023: 0.67 closures and 1.9 days a year on the Arlberg (phase 0: 8.8 days). The winters with records hold about 0.7 closures and 2 days
  a year. The rule fits a frequency, not a date. Windows of one and five days did no better in 2011/12.
- **Avalanche danger as a trigger of its own:** not possible with the data of the game. It would need wind and the layers of the snow cover, which neither the weather nor the snow
  model has. The game already has an avalanche trigger (50 mm in three days, `regions/common/hazards.toml`); it uses the same information and
  fires far more often. The daily bulletins of Tyrol since 1960 are a record of the danger. They are licensed CC BY 4.0 (Avalanche Warning Service of the Province of Tyrol; `avalanche.md`, section 4). They were not used here.
- Other links get the same threshold unverified, for example 0.76 days a year on the Tauern motorway. Motorways should be exempt except for the open pass sections.

### Flood and debris flow

| Limit | Finding | Can it be improved? |
|---|---|---|
| Protection level of the line | taken from settlements in phase 0. With 100 years for motorways and main railways and 30 for other lines (a judgement, not a record): 0.020 closures per link and year; 2002 and 2013 now appear on 12 and 11 links, March 2006 on the Northern Railway with 18 km against about 10 | yes, done. No open list of design levels was found |
| Trigger | August 2005: the simulated peaks on the Arlberg line have return periods of 2 to 25 years, on the Inn above Innsbruck 2 to 4, although the line was destroyed | no: the daily weather and the unit size smooth the storm. **Documented miss** |
| Debris rule | August 2005 on the Arlberg reaches 0.96 of the threshold. At 0.95 the rule finds it, with 47 % more trigger days | possible, but seen after the event; not adopted |
| Resolution | the rule works on whole units (about 100 km2), a torrent on 1 to 10; it finds that a valley is hit, not which line | with a chance per open km, not with a better rule |
| Cause outside the weather | Felbertauern 2013 was a rockslide | no trigger; a small random rate |

### Durations

Snow: the eight closures above, mean 2.9 days, median about 2.9, largest about 5. This is a record, if a small one. Flood and debris flow: no series exists. Known are 74 days
(Felbertauern 2013) and 102 days (Arlberg 2005), both after destroyed structures, and days for most others. Their distribution is therefore an **estimate**: most closures 1 to 4 days, about one in
twenty for 60 to 110 days.

### Papers and data that were still open

- Koks et al. 2019: obtained through Europe PMC and read in part. Bachner 2017: stays unread. Colon et al. 2021: stays unread, but the World Bank study with the same
  model (Tanzania) is free and was read in part. There the loss of households grows far faster than the duration: 1, 5.3, 32 and 125 for one to four weeks. This supports
  weekly stocks instead of a cost per day.
- GISCO offers airports and ports only, no roads or railways. TENtec shows the trans-European network as a map service; no licence for its data and no traffic was found. The railway data of
  ÖBB-Infrastruktur are listed in the INSPIRE portal, by a search result under CC BY 4.0; they describe tracks, not tonnes. None adds to the GIP. No tonnes per rail corridor beyond the passes
  were found; the corridor study of 2020 gives classes of capacity use only.

## 11. Plan for phase 1, the Rust core

State of the code: main 7701091. `game/economy-default-1` (model on by default) is assumed to be merged first.

**Step 0. Tables (`pipeline/transport_tables.py`, new; `pipeline/build_region.py`).** The scripts of the working copy become one versioned step that writes `transport/` into the package, called
next to `install_economy` with a section of its own in the manifest. `flood_cache.rs` must leave the folder out of the key of the flood record, as it does with `economy/`.

| File | Content | Rows | Size |
|---|---|---|---|
| `links.csv` | mode, ends, km, hours, toll, climb, class of protection, year of opening | 219 | about 12 KB |
| `link_units.csv` | open km and flooded km by return period per unit | 800 | 47 KB |
| `flows.csv` | tonnes by mode, from, to; own traffic and transit | about 3,000 (estimate; 1,314 national road pairs above 1,000 t) | about 60 KB |
| `cells.csv` | node weights by goods group between the states, tonnes per EUR and mode by product | at most 8,400 | about 200 KB |

Sources to name in the package: GIP, Eurostat, Statistik Austria (edited), JRC. ASFINAG counts, the pass record and press reports stay out.

**Step 1. Graph and routes (`economy2/transport/graph.rs`, new).** `Graph::load`, `Routes::new(&Graph, closed: &[u16])`: Dijkstra by mode with fixed cost draws, gives cost and share per pair. A cache by set
of closed links lives in `Model`, like `chains::Cache`, and is not saved. Rules in a new table `[transport]` of `regions/common/economy2.toml` with status and source; parser in `rules.rs`.

**Step 2. Closures (`economy2/transport/closures.rs`, new).** Input is a new field `transport_events` of `SeasonSummary` (empty: not in the save), filled in `upstream-godot/src/actions.rs` beside `hazard_damage`:

- debris flow: the dated events of `SeasonReport::hazards`, on all units and not only on those of the player, times a chance per open km;
- snow: the existing avalanche event cannot be used, because its sum starts again after each event at 50 mm. `upstream-sim/src/hazards.rs` gets a second three-day sum with the threshold 95 mm;
- flood: peak and return period of `FloodSite` against the class of the link. The day of the peak is not in `FloodSite` and has to be added.

Durations are drawn from section 10 with a random stream of its own. A closure becomes a share of each of the 13 weeks and may last into later seasons.

**Step 3. Effect (`shock.rs`).** `Disturbance` gets `transport: Option<Carriage>`: a share by `(product, from, to, week)` that arrives, and an extra cost per cell.

- The share multiplies `fill` in the deliveries, in `missed` and in the change of suppliers. A second memory beside `missed` separates the cause, so that `TRANSPORT` (8) takes its part of `INPUT` and `links` still adds up to `INPUT`.
- Imports and exports use the border links through the shares of `foreign.rs`.
- `Expansion::disturb` in `chains.rs` maps the shares to the states of failed firms. The early return of `season` and the test for equal weeks need the new field.
- **Extra cost:** in the first version a loss of value added of the buyers, cause `TRANSPORT`. This is simpler than the price and the revenue of H49 of section 6 and does not count
  fuel and time as income. Prices follow later.

**Step 4. Wiring (`economy2/mod.rs`).** `Model` gets `transport: Option<Transport>`; `step` runs the closures after `closed_capacity`. A package without `transport/` runs as today and gives the player a note, like
`Missing` in `game/economy-default-1`. Coupling `transport` in `[couplings]`, on.

**Step 5. Save.** `State` gets `transport` with `#[serde(default)]`: closures as (link, cause, first day, last day) and the random stream, below 1 KB. **Correction of section 6:** `Losses` is
stored with a fixed array of eight causes, and a save with another number is refused today (`save_tests.rs`, `losses_with_the_six_causes_of_older_saves_are_refused`). With the model on by default this would make
every current save unreadable. The step needs a reader that accepts eight causes and fills the ninth with zero, with a test on a real save.

**Step 6. Figures that follow the causes.** `LOSS_FIGURES` in `explain/causes.rs`, `causes` in `economy2_view_api.rs`, `view.rs`, the scripts that draw them, German entries. No map layer yet.

**Cost per season.** Measured with SciPy on one core: 0.59 ms for all pairs of 147 mode nodes and 436 arcs, one draw. 16 draws cost about 9 ms per set of closed links. Three sets would break the 10 ms budget, so only the mode
with the closure is computed, which should halve it (not measured). The number of draws (100 in the prototype) is chosen by the error of the shares.

| Season | Budget |
|---|---|
| No closure | 0 ms, no solver run |
| 1 to 3 sets | 10 ms |
| Worst case, 6 sets and the solver | 35 ms |

**Tests and gates.**

1. Model off, or package without `transport/`: results and saves byte-identical.
2. Routes in Rust equal the prototype on all links within 1 %; passes and counts as in section 10.
3. The closures of section 10 run again; the misses stay listed.
4. Causes of a cell add up to its loss; a closure without a detour stops the goods, one with a detour does not.
5. Save and load in the middle of a closure gives the same campaign; a save with eight causes loads.
6. Campaigns to 2100 over at least five seeds: closures per decade and link against section 10, snow closures fall with warming, loss in million EUR a year. Effect on scores and scenario targets reported, not tuned.
7. Time per season against the budget, in `examples/economy2_transport.rs`.

**Other branches.** `game/economy-default-1` changes `attach` in `mod.rs`, `modes.rs`, `save.rs` and `build_region.py`: merge it before step 0. `game/chains-4` works in `chain_view.rs`, `tests.rs` and `modes_run.rs`; tests of transport go into a file of
their own, and only `Expansion::disturb` is touched. `game/trade-tab-1` adds `trade_view.rs`, which reads the undisturbed table and is not affected.

**Order.** Steps 0 and 1 with gate 2; then 3 with fixed closures and gate 4; then 2, 4 and 5; then 6 and the campaigns. Each can be merged with the coupling off.

## 12. Phase 1, parts 1 and 2: tables, graph, routes and closures in Rust

Built on `game/transport-3`. Nothing calls it in a season, and no package holds the tables: the game is unchanged.

| Part | File |
|---|---|
| Downloads (GIP by HTTP range, Eurostat, Comext) | `pipeline/transport_download.py` |
| Paths in the GIP, exposure by unit, statistics | `pipeline/transport_tables.py`, step `transport` of `build_country.py` (opt-in) |
| Rules with status and source | `regions/common/transport.toml`, `regions/austria/transport.toml` |
| Freight model | `economy2/transport/build.rs`, `upstream-cli transport build` |
| Graph and choice of routes; detours; closures | `graph.rs`, `routes.rs`, `closures.rs` in the same folder |
| All figures below | `examples/economy2_transport.rs` |

**Limits, which every text and view of the game has to keep.** Costs and capacities of corridors are usable. Tonnes on small passes are not (Reschen four times, Felbertauern twice the record) and are not shown as facts. The model does not
claim that a given storm closed a given line. There is no change of mode, no congestion and no closure of a single direction.

**Corrections of section 10.** The comparison with Rust showed three errors of the prototype and one difference in the data. They are corrected in the reference (`flows3.py`):

1. The road San Candido to Bressanone (Pustertal) had no cost and was left out. With it the Felbertauern has 1.68 Mt instead of 2.17 (record 0.85), and its closure in 2013 costs EUR 7.0 per t and EUR 2.5 M instead of EUR 10.5 and 4.8 M.
2. The distances of the freight model used the A1 between Pressbaum and Vienna, which is closed to lorries in the model.
3. Places without a railway got railway tonnes over the border.
4. The prototype took the goods groups of the railway from the newest year and merged small countries only in the transit. Now the year is 2024 and the countries are merged everywhere.

The Tauern road falls from 0.71 to 0.69 of the record by this, just outside the 30 % of section 10.

**Agreement.** With the random numbers of the prototype Rust gives the same tonnes on every link at home (largest deviation below 0.01 %) without closures and in the four closures below.
With its own numbers and 30 draws (what the game would use):

| Mt a year | Record | Prototype numbers, 100 draws | Own numbers, 30 draws |
|---|---|---|---|
| Reschen | 0.62 | 2.33 | 2.51 |
| Brenner | 38.32 | 30.49 | 30.11 |
| Felbertauern | 0.85 | 1.68 | 1.67 |
| Tauern | 15.77 | 10.94 | 10.83 |
| Schoberpass | 19.52 | 16.27 | 16.08 |
| Semmering | 6.43 | 6.06 | 5.69 |
| Wechsel | 21.33 | 17.69 | 19.09 |
| Railway Brenner | 13.90 | 12.22 | 12.17 |
| Railway Tauern | 6.85 | 4.42 | 4.53 |
| Railway Schoberpass | 5.82 | 6.77 | 6.45 |
| Railway Semmering | 9.27 | 8.24 | 8.25 |
| 38 counts: median ratio, within 30 % | | 1.02, 76 % | 0.95, 76 % |

| Closure | Mt a year on the link | EUR per t, prototype numbers | EUR per t, own numbers |
|---|---|---|---|
| Gleinalm, June 2024 | 12.3 | 2.5 | 2.9 |
| Arlberg road tunnel, 2024 | 7.3 | 17.1 | 17.0 |
| Tauern, 1999, without toll per km | 11.3 | 11.4 | 11.5 |
| Felbertauern, 2013 | 1.7 | 7.0 | 6.9 |

The Danube was not in the prototype. Its tonnes by direction are published, its tonne-kilometres were not used: the model gives 1,319 million at home, the record of 2023 is 1,187 million (11 % too many).

**Closures 1961 to 2023** (weather of the package, 20 seeds, 135 links by road and railway; the largest flood of a year is put on 1 July):

| Cause | A year and link | In the country a year | Mean days |
|---|---|---|---|
| Flood | 0.020 | 2.7 | 11.4 |
| Debris flow | 0.011 | 1.4 | 5.2 |
| Snow | 0.058 | 7.9 | 2.9 |

The Arlberg railway is closed by snow 0.67 times and 2.0 days a year. The chance of a hit by a debris flow comes from one event: in June 2013 the rule was met in 66 units with 282 km of road and railway in the open, and five
lines are known to have been hit. Hits without a report are missing, so the chance is a lower limit. The Danube sections close 2.1 times a year in all; the return period for this (two years) is from knowledge and has no source yet. Durations after floods
and debris flows are estimates.
The extra cost of a season is EUR 1.3 M in the mean, EUR 4 M or less in 95 % of the seasons and EUR 107 M in the worst. This counts detours only, without goods that do not arrive.

**Run time and number of draws.** One thread, processor shared with other work.

- Every mode is routed for itself. The statistics give the tonnes by mode, and no open data were found for the change of mode after a closure. A graph with all modes was not timed in Rust.
- The routes without closures are computed when the package is loaded (28 ms). A closure searches only the origins and draws whose routes used a closed link, and in these only the places that lost their route. This is exact (tested against a full search).
- The random numbers of a link are spread evenly over its distribution (Latin hypercube). Error against 4,000 draws, for the cost of closing one link (median and 90 % of the links):

| Draws | Independent numbers | Latin hypercube |
|---|---|---|
| 10 | 5.8 %, 23.0 % | 2.0 %, 10.5 % |
| 30 | 3.4 %, 14.3 % | 1.0 %, 5.4 % |
| 50 | 2.7 %, 11.8 % | 0.7 %, 4.4 % |
| 100 | 1.7 %, 8.7 % | 0.6 %, 3.3 % |

30 draws are taken: better than 100 independent ones at a third of the time. Tonnes on links from 1 Mt a year are within 13 % for 90 % of the links.

| Time in a season | Measured | Budget |
|---|---|---|
| No closure (44 % of the seasons) | no search | 0 ms |
| With closures, median | 2.1 ms | 10 ms |
| 95 % | 10.0 ms | |
| Longest of about 5,000 seasons, at most six sets of closed links | 16.0 ms | 35 ms with the solver of the losses |

The solver of the losses is not in these times. A set of closed links that was routed before costs nothing. Routes per closure set are not stored in the package: there are too many sets, and the search is fast enough.

## 13. Phase 1, part 3: the effect on the economy

Built on `game/transport-4`. The switch is `couplings.transport` in `regions/common/economy2.toml`, on. It acts only with the economic model and with the folder `transport/` of the package; a package without it plays as before and says so.

| Part | File |
|---|---|
| Deliveries that do not arrive, cause "transport interrupted" (8) | `economy2/shock.rs` (`Carriage`, `Loss::charge`), `chains.rs` |
| Tonnes by product and state, who pays for a detour | `economy2/transport/effect.rs` |
| Read-only views for a map layer and the window | `economy2/transport/view.rs`, `Model::transport_links(&Report)` |
| Detours by link for the map layer | `economy2/transport/detour_view.rs`, `Model::transport_detours(&Report)` |
| Map layer, section in the tab Trade | `upstream-godot/src/transport_api.rs`, `frontend/scripts/transport_map.gd`, `trade_transport.gd` |
| What the weather may close: floods with return period, debris flows, snowfall | `upstream-godot/src/actions/transport.rs`, `game.rs` (`SnowWatch`) |
| Page Why `transport`, line in the season report | `explain/causes/transport.rs`, `actions/transport.rs` |
| Causes in saves | `economy2/causes.rs` |

**What a closure does.**

1. Goods that have another way take it. The extra cost lowers the value added of those who buy the goods: industries by their use of the products, the retail trade for households. For exports the makers pay.
2. Goods without a way left on their mode do not arrive in these weeks. In the solver this is a delivery that is missing, with stocks, other suppliers and the slow change of suppliers as for any other. The part of the missing input that comes from the closure is the cause 8.
3. The detours of the transit are reported and act on nothing.

**Simplifications.** Freight within a state always arrives (no local roads in the graph). Exports wait and leave later, without a loss. Goods do not change from the railway or the ship to the lorry, so a long stop of these is too large. Tonnes of the railway and the border have no
product and are spread over the products like those of the road. A repair costs the state nothing yet; the decision for later is that the federal budget pays for federal roads and railways, the states for state roads, and the player only for own works.

**Time.** A season has 91 days in the closures, whatever the calendar says; a closure may last into later seasons. The three-day sum of the snowfall starts empty in every season, so a snowfall over the turn of a season can be missed.

**Room for avalanches.** `Triggers::links` closes a single link for a named cause with or without days, and `Cause::Avalanche` exists. An avalanche model can fill it without a new layout of the save.

**Snow rule and avalanche model.** By default the snow rule closes the links for avalanche danger, since section 20 only those below mapped paths. With the switch `release` of `avalanche.toml` on (default off, `docs/modules/avalanche.md`, section 4), the closures of the avalanche model replace it, also on links without avalanche paths. The rule of 95 mm is fitted on closures of the Arlberg
railway, a line below paths, all of them for avalanches or the danger of them. No dated closure by snow on a link without paths is in the record. Counted over 1960/61 to 2022/23 it closed 7.9 links a year, 3.0 of them on ten links
without mapped paths (Lienz to Spittal by road and rail 0.6 each); those are the part without support. What the model then leaves out is closures by fallen trees and drifts, which have no record here. Three conditions: links with
`avalanche = 0` (motorways except the open pass section) stay exempt, which `actions/transport.rs` checks because `Triggers::links` does not; five of the 23 links that the paths reach are such motorways. A package without the release tables
keeps the snow rule. A preview runs no layers of snow and has to keep the snow rule too, or it would show no winter closures.

**Saves.** A list of causes is written with at least eight values and up to the last one that is not zero; six and eight are read, more than nine are refused. A save made before the links goes on with them from its next season.

**Corrections of sections 11 and 12.** `transport.toml` was not in the list of tables that the key of the flood record leaves out, so parts 1 and 2 had changed the key of every shipped flood record: the game computed it again at the start. Corrected.

### Sources of the durations and chances

- **Danube.** The yearbooks of the Danube Commission list closures of more than a day by country. 2013: Austria from the border to km 2,201 closed from 2 to 11 June, 9.5 days. 2014 to 2019: none in Austria. DORIS, August 2020: 0.6 to 1.1 days by section; September 2024: 0.8 to 9.8 days.
  So `flood_days_water` is now 0.6 to 9.5 days (before 2.0 to 4.5), and `water_years` is 3 years instead of 2. The closures of the Danube sections fall from 2.1 to 1.5 a year in all. Closures by ice are not in the model: none is listed in Austria for 2013 to 2019.
- **Debris flows.** Dated hits on railways outside June 2013: Rottenmann to Trieben 17 June 2012 (train derailed), Wartberg 2 or 3 July 2016, Retznei 17 April 2018, Pettneu 1 August 2018 (about two days), Bad Hofgastein 3 July 2020 (2.7 days). The rule expects 8.5 hits on railways in 2012 to 2021 without June 2013.
  The five are what a search found, so the size agrees and nothing more. **Negative result:** at none of the five places was the rule met on the day or the two days before. Local storms are not in daily rain on units of this size. The events of the torrent
  service (617 in 2013, 272 in 2017) hold the damage to roads of every kind and cannot be compared with the main lines. June 2024: motorway A9 at Übelbach closed for several weeks.
- All remain marked as estimates.
- The figures of the transalpine observatory and the lorry counts of ASFINAG may be used since the decision on licences of 2026-12-25. They stay a check: fitting the tonnes to them would leave no independent record.

### Size and run time

Weather 1961 to 2023, played from 2030 on, five seeds, 1,260 seasons, economy of 2022 (`economy2_transport closures`):

| Million EUR a season | Mean | Median | 95 % | 99 % | Largest |
|---|---|---|---|---|---|
| Lost by closed lines | 1.0 | 0.0 | 3.7 | 16 | 49 |

Nearly all of it is the cost of detours: 197 thousand t a season take another way, 20 thousand t have none. The transit pays another EUR 0.3 M. Closed lines are a small cost for the country: about EUR 4 M a year against a value added of some EUR 400,000 M. The worst season costs EUR 49 M.

| ms, one thread, shared processor | Median | 95 % | 99 % | Longest | Budget |
|---|---|---|---|---|---|
| Season without a closed line | 0.04 | 2.1 | 2.2 | 2.2 | 0 |
| Season with closed lines: closures, routes, effect and loss solver | 2.3 | 12.1 | 16.1 | 21.8 | about 10 usual, 35 at worst |

A season without a closed line costs up to 2 ms when a loss of an earlier season still acts in the solver.

### Campaigns to 2100

Seed 1, passive and with the steady strategy: 52 to 54 % of the seasons have a closed line, the loss is EUR 1.8 to 2.0 M a season and EUR 81 M at most. Points and elections are the same as without the links, and the wall time differs by less than 0.3 %. Table: `docs/validation.md`, entry 2026-12-25-33.

## 14. Freight between the states as a constraint on the trade table

### Protocol, written before the held-out years were opened

Question: how much of the heavy, low-value goods do the states deliver to each other? The trade table of the economic model has a gravity prior without data;
the national road freight of Eurostat has tonnes by group of goods and distance class (`road_go_na_dctg`), by loading and unloading NUTS 3 region
(`road_go_na_rl3g`, `road_go_na_ru3g`) and the tonne-kilometres (`road_go_na_tgtt`).

- **Fitted:** one length per group and year, to the share of the tonnes above 50 km, with the tonnes of the regions as margins.
- **Form of the distance function:** four forms were compared on the years 2022 to 2025 by the share above 150 km and the mean haul, which the fit does not see:
  exponential, exponential of the square root of the distance, power, lognormal. Error of the share above 150 km 3.2, 2.2, 3.4 and 2.3 points, of the mean haul 8, 8, 22 and
  12 %. These years chose the form, so they are no test of it.
- **Held out:** the years 2016 to 2021, not opened for any of this. Form accepted if the square root beats the exponential in both numbers there as well.
- **Which products:** only goods that go from the producer to the user in one trip. The tonnes of food, machines or chemicals are lifted several times through warehouses, so a
  trip is not a sale. The rule is the value of the domestic supply per tonne lifted: below 150 EUR/t (stone and gravel 18, glass and cement 89; next comes waste
  with 270). The limit was set with these values in view; anything between 90 and 260 gives the same two products.
- **Accepted as default** if the share between states moves by less than 3 points between the years, if the tonnes from the trade table for the two groups come
  closer to the distance model, and if the errors against the two published trade references (PBL 2013, Rokicki et al. 2021) are reported, whatever they are. The references disagree with each
  other (self-supply 80 % against 62 to 64 %) and are models themselves, so they do not decide.
- **Lorry counts** at the passes stay a check only.

### Result

**The form of the distance function: not adopted.** In 2016 to 2021 the square root has the share above 150 km better (error 1.8 against 2.9 points), but not the mean haul (9.7 against 9.5 %). The protocol asked for both, so the freight model keeps
the exponential. For the two groups in question the choice does not matter: 12.4 % between states with either form for stone, 23 and 22 % for glass and cement.

**The tonnes between states are stable over ten years:**

| Share of the tonnes at home that goes to another state, % (exponential) | 2016 | 2017 | 2018 | 2019 | 2020 | 2021 | 2022 | 2023 | 2024 | 2025 |
|---|---|---|---|---|---|---|---|---|---|---|
| Stone, gravel | 12.8 | 11.8 | 12.6 | 11.8 | 12.9 | 12.8 | 12.3 | 11.3 | 11.7 | 11.4 |
| Glass, cement | 21.6 | 22.3 | 23.0 | 23.6 | 19.8 | 21.8 | 21.6 | 22.6 | 20.6 | 19.6 |

Stone meets the mark of 3 points between the years (1.6). **Glass and cement miss it** (4.0 points). They are adopted all the same, against the letter of the protocol: the mark was set without a look at the size of the change, and the
old table is 20 points away from every one of the ten years. Whoever wants the strict reading removes `C23` from `split.freight`.

**What changes in the trade table** (`split.freight` in `regions/common/economy2.toml`; the tonnes by road between the states replace the gravity prior, then the usual fit to supply and use):

| Sold to other states, % of the domestic supply | Gravity | Tonnes as prior | Tonnes alone | Least possible with the supply and use of the model |
|---|---|---|---|---|
| Stone, gravel, ores, oil and gas (B) | 45.1 | 37.2 | about 12 | 28 |
| Glass, cement (C23) | 42.0 | 36.2 | about 22 | 14 |

- **The rest of the gap does not lie in the prior.** The model places the supply of B by jobs and value added and its use by the industries that buy it. With these two margins at least 28 % must cross a border, whatever the prior. The
  product also holds oil, gas, salt and ores, which do travel far and hardly by lorry. In tonnes the table still gives about 66 million t for the two groups, against 80 before and 27 in the distance model: about a quarter of the excess is gone. So the
  transport tonnes keep coming from the distance model.
- **References.** Against the regional tables (Rokicki et al.) nothing moves: sales error 17.0 points before and after, inputs 6.8 and 6.8, by state 2.7 and 2.7 (3.5 to 3.4 for inputs). The two products are 1 % of the domestic sales.
- **Loss propagation** (entry 2026-12-25-02, total over direct loss): a flood that closes a fifth of a state 0.74 to 0.87, unchanged. Manufacturing of one state closed: unchanged within 0.01 in eight states, **Tyrol 1.16 to 1.49**. Its buyers of glass and
  cement now depend more on their own state, and a missing critical input stops them.
- **Other goods.** For food the distances say 49 to 53 % between states against 41 % in the table, for metals 28 to 32 against 27. They are not used: these goods are lifted several times, and a trip from a warehouse is no sale.


## 15. Place and day of debris flows on the lines

### Protocol, written before the test

The rule of the hazards module (rain of one to three days over a threshold, units of at least 700 m) gives a plausible number of hits, but none of the five dated hits on railways falls on
a day and unit where it was met. One sourced improvement of the place is tested: the **ruggedness of the slope above the line**, after Melton (1965), relief divided by the root
of the area, the usual first number to tell torrents with debris flows from others.

- **Number:** for every cell of the elevation model (200 m) the highest cell within 3 km minus the cell itself, over the root of the area of the circle (5.3 km).
- **Fitted:** density of the debris flows of the torrent cadastre 1961 to 1992 in ten classes of this number with equal areas. The cadastre is not shipped, a table of ten factors would be.
- **Held out 1:** the debris flows of the cadastre 1993 to 2023. Measure: share of the events in the fifth of the area with the highest density.
- **Held out 2, the places:** the five dated railway hits (Rottenmann to Trieben 2012, Wartberg 2016, Retznei 2018, Pettneu 2018, Bad Hofgastein 2020) and the sections reported closed or on one
  track by debris flows and floods in the mountains in June 2013 (railway: Hochfilzen to Saalfelden, Lend to Taxenbach, Golling to Werfen, Obertraun to Bad Aussee; road: B311 Taxenbach to St. Georgen, B159 Pass Lueg,
  B178 Erpfendorf to Lofer). Measure: factor at the place (mean of the line within 2 km) over the mean factor of all kilometres of that mode.
- **Adopted** if both groups have a mean ratio of at least 1.5, and random places on the lines reach the mean of all places in less than 5 % of 10,000 draws.
- **The day** is not tested again: hourly windows of the rain cascade were tested on 2026-12-18 and found fewer events than daily sums, because the cascade draws the hours at random.

### Result

| Test | Result | Mark |
|---|---|---|
| Events 1993 to 2023 in the steepest fifth of the area | 82 % (938 events, fit on 1,676) | reported |
| Mean factor at the five dated hits over the lines | 2.2 (Pettneu 4.1, Bad Hofgastein 4.1, Rottenmann 2.0, Wartberg 0.7, Retznei 0.0) | 1.5, met |
| Mean factor at the sections of June 2013 | 3.2 (six of seven; the line at Obertraun is not in the graph) | 1.5, met |
| Random places that reach the mean of the eleven | none of 10,000 draws | below 5 %, met |

**Adopted.** `debris_km` in `transport/link_units.csv` is the km in the open times the factor (`paths.ruggedness_factors`); a package without the column counts every km with the mean factor 3.5 (`paths.ruggedness_mean`). The rate is set again on June 2013: 5 hits on 981 weighted km,
0.005 per weighted km. It gives 0.0099 closures a year and link (0.011 before) and 9.7 hits on railways in 2012 to 2021 without June 2013, against five known ones.

**The gain is smaller than the table says.** The rule only acts on units of at least 700 m, and most of the difference between lowland and mountains is in that limit already. Among the lines on these units the ten places in them have 1.4 times the mean
factor, the six of June 2013 1.5 times. Retznei lies below 700 m and cannot be hit at all.

**The day stays chance.** At none of the five places was the rule met on the day of the hit or the two days before. What the hazards module would need:

1. **Rain by the hour from observations**, not from the cascade: the storms that release a torrent last one to three hours over a few km2. The analysis INCA of GeoSphere has such a resolution (from knowledge); its archive and licence were not checked. In the forecast part
   of a campaign no such rain exists, so there a rate per season (from days with strong convection) is the honest form, not a day.
2. **The catchments of the torrents** (1 to 10 km2) with their outlets on the lines instead of units of about 100 km2. The control service publishes catchments (those of avalanches are in use, CREDITS row 81); its torrent layer and the terms were not checked. A catchment from the 200 m elevation model
   is too coarse; the 10 m model of the states would do.
3. **Loose material by geology** in each catchment, and the works in it (check dams, basins), which decide whether an event reaches the line. The factor here has the slope only.

## 16. Small passes and the Tauern, one more look

The lorry counts and pass tonnes were used as a check only; nothing was fitted to them.

- **Reschen (4 times the record).** 2.0 of the 2.4 million t are trade between Verona and four places: Landeck 0.86, Bludenz 0.42, Dornbirn 0.41, Feldkirch 0.26. The border trade is known by state and by country, but not by pair. The model spreads
  it by distance, so the nearest places get the most. Landeck to Verona alone is more than the whole record of the pass. Only a table of loading and unloading by region and foreign region would settle it (the open tables of Eurostat have none for Austria).
- **Felbertauern (2 times).** Half of the tonnes start or end at the single node Lienz. The survey is thin there: the tonnes loaded in East Tyrol are 2.7 million t in 2023 and 4.1 in 2024. Not to be fixed with a route cost.
- **Tauern (0.69) and Brenner (0.79).** The Swiss passes carry 34 % of the road freight between Germany and Italy in the model, against 16 % (2004). Tested as a cause: Swiss tolls times 1.5 and 2.5.

| Swiss toll times | Swiss share, % | Brenner | Tauern | Reschen | Felbertauern |
|---|---|---|---|---|---|
| 1 | 34 | 0.79 | 0.69 | 3.78 | 1.98 |
| 1.5 | 29 | 0.85 | 0.69 | 3.87 | 1.99 |
| 2.5 | 18 | 0.97 | 0.68 | 4.23 | 1.99 |

A dearer Switzerland repairs the Brenner and leaves the Tauern as it is. The Tauern therefore lacks trade between Germany and the south-east, not a better route. The factor of 2.5 has no source and was not adopted. **The views keep hiding the tonnes of small passes.**

## 17. Plan for the real network (roadmap item 28), not built

**What it would improve.** Detours inside a corridor: today a closed link is closed for its whole length, although a parallel state road often passes the spot. Places of closures: a flood closes a road section between two junctions, not a
corridor. Costs of closures on small passes per lorry. **What it would not improve:** the tonnes on the Reschen, Felbertauern and Tauern (section 16), which fail for lack of pairs, not of roads. That was the first reason to want the network, and it does not hold.

**Data.** The network is here: GIP routing export, CC BY 4.0, functional classes 0 to 2 and railways (`data/raw/transport-gip`), 124,559 links. Missing: class 3 roads, which many real detours use (same source); limits of weight, height and hazardous goods (the GIP
export has access by vehicle class only); roads abroad (OpenStreetMap, ODbL, would put its share-alike on the tables; the great circles stay otherwise).

**Contraction, measured.** The part open to lorries has 74,696 nodes and 78,525 edges. Without dead ends and with chains joined, **5,491 junctions and 8,380 edges** remain, 14 times fewer nodes. Sixty origins then cost 29 ms per draw (SciPy, shared processor, direction and tolls left out)
against 182 ms before. Sixteen draws cost about 0.5 s: still ten times the budget of 35 ms.

**Precomputed routes.** All sets of closed links cannot be computed in advance; single closures can.

1. In the pipeline: the routes of all pairs and draws without a closure, and for each edge the pairs whose route uses it.
2. For each group of edges that the triggers can close together (a corridor in a unit, 809 in `link_units.csv`), the new routes of the affected pairs only, stored as the change of cost and tonnes by corridor. Computing: 809 times at most 0.5 s, some seven minutes on one core.
3. In the game: a season with one closed group reads its row. With several groups that share no pair the rows add up. When pairs are shared, a search runs for these pairs alone; its time is the open question and needs a prototype before the decision to build.

**Steps:** (1) contraction and tables in the pipeline, with the present corridor results as a test: same national tonne-kilometres within 5 %; (2) prototype of the search for shared pairs, stop if the worst season is above 35 ms; (3) closures by section from the flood maps, slopes and snow; (4) loads
back onto the corridors, so that views and saves keep their links; (5) counting stations as a held-out check.

**Recommendation: later, and only for the closures.** The step pays when works of the player on single sections (galleries, raised roads) come, because these need places. For the national economy it changes little: closures cost about EUR 1 M a season in the mean, and the
uncertain parts are the days and lengths of the closures. The better investment before it is the STATcube table of road freight by pair of states and the closure logs, both with the owner.

## 18. Closures by season of the year and by storm

Asked after a screenshot of autumn 2028: ten closed lines, seven of them by snow. Weather 1961 to 2023, 20 seeds, calendar seasons, lines closed in a season (`examples/economy2_transport.rs closures`):

| Mean, median, 95 %, most | Winter | Spring | Summer | Autumn |
|---|---|---|---|---|
| Snow, rule until now | 4.2, 2, 16, 20 | 1.5, 0, 7, 20 | 0.03, 0, 0, 2 | 1.5, 0, 7, 12 |
| **Snow, with snow on the ground** | 3.7, 2, 14, 19 | 1.3, 0, 7, 16 | 0 | 0.6, 0, 2, 12 |
| Debris flow | 0 | 0.1, 0, 0, 5 | 0.7, 0, 5, 11 | 0.5, 0, 3, 7 |
| Flood, Danube included (put on 1 July in this test) | | | 4.2, 1, 16, 44 | |

- **Seven snow closures are one storm.** 1.4 snowfalls a year close lines, 4.5 lines each (median 3, 95 % 14). A snowfall of the south or west covers many units at once, and road and railway of one valley count as two lines. The views now say it: one event, several lines.
- **The count in autumn was too high.** 20 % of the closures by snow fell into autumn. Of the dated avalanches of the control service's cadastre since 1961 (3,919) it is 2 %, and the eight dated closures of the Arlberg railway all lie in January and February. On bare ground the first snow holds to the rough slope.
- **Change:** a fall of 95 mm in three days closes a line only on at least 25 mm water of older snow (`closures.snow_base_mm`; in the game the snow model of the unit). Fitted on 1961 to 1992, as high as possible without losing one of the closures found in the winters 2017/18 to 2020/21.

| Share of the closures in autumn, % | 1961 to 1992 (fit) | 1993 to 2023 (held out) |
|---|---|---|
| Cadastre | 2 | 2 |
| Rule until now | 19 | 20 |
| With 25 mm | 8 | 13 |
| With 100 mm (loses January 2021) | 4 | 10 |

- **Still too many in autumn**, by a factor of four to seven in the share. Part of it is real: on 13 to 17 November 2019 the cadastre has more avalanches than on any other autumn days. The cadastre counts avalanches with damage, not closed roads, so it bounds the season, not the number.
- **The number of all lines has no record.** Known is the Arlberg railway: at least 0.7 closures a year in the winters with reports, 0.56 in the rule now (0.67 before). 6.2 lines a year in the country (7.9 before) are its extension to 27 exposed lines, not a finding.

## 19. Interface for further causes, reduced service and the condition of a line

For the work on passenger travel and maintenance. Since section 20 the snow on the lines uses the restrictions and the freight pays for them; heat, cold, wear and the condition are open.

- **Causes.** `Cause` has three new values: `Heat`, `Cold`, `Wear`. A save holds the name of a cause, so further ones change no layout.
- **Closures from another model:** `LinkTrigger { day, link, cause, days }` in `Triggers::links`, as before.
- **Reduced service:** `Restriction { link, cause, from, until, speed, capacity }` in `Triggers::restrictions`, days from the start of the season, `speed` and `capacity` as shares of the usual ones. A season keeps in `ClosureState::restrictions` only what lasts into the next one; what happened is in the report (`TransportReport::slowed`).
- **Reading a day:** `ClosureState::service(link, day)` gives `Service { speed, capacity }`: 1 and 1 without anything, 0 and 0 when closed, else the strongest restriction. Days count as `season * 91 + day of the season`.
- **Condition:** `ClosureState::condition(link)`, 1 good to 0 worn out, set by a maintenance model through the field `condition`. It does not act on speed, chance or duration by itself.
- **Saves:** both lists are absent when empty, so older saves read and saves without them are the same byte for byte.

**What a restriction does.** The freight keeps its way and pays the time part of the link cost times `1 / speed - 1` for the days. That is an upper limit: a lorry with a better way would take it. **A lower capacity costs nothing yet**: it is stored and reported, but the graph has no capacities, and lorries alone do not fill a road. It needs
the cars of the passenger model; the place for them is ready (section 21).

**Repairs, as booked today: nothing.** A closure costs the longer ways of the freight (paid by the buyers of the goods), the goods that do not arrive, and the output lost by both. No repair is booked for any cause, neither to the federal budget nor to a state or the player. One overlap has to be solved first: the flood damage of the game
(`regions/common/flood_damage.toml`) already holds a class "roads" for flooded road surface, and the disaster fund pays its share as `flood_repair` in the budget of the player. A repair cost per flooded link would count these roads twice. Railways, debris flows, snow, heat and cold are in no account. Section 21 says who owns which cost.

## 20. Snow is cleared: winter service, slow lines and avalanche danger

Correction by the owner: snow that is expected or lies for a while gets cleared; it slows a line and seldom blocks it. The rule until now closed a line for days whenever much snow fell, and called that "heavy snowfall". It stood in for avalanche danger, on which it was fitted. Now there are three things (`economy2/transport/winter.rs`, `closures.rs`):

| What | When | Effect |
|---|---|---|
| **Snow on the line** (`Restriction`, cause `Snow`) | from 1 cm of new snow a day at the height of the line | open, slower and with less capacity, until one round of the winter service after the snowfall (15 hours on main lines, 17 on others) |
| **Short obstruction** (closure, cause `Snow`) | chance per km with more than 20 cm in a day (railway: 30 cm) | closed for 2 to 12 hours (road) or 4 to 24 hours (railway); the freight waits, no detour |
| **Avalanche danger** (closure, cause `AvalancheDanger`) | 95 mm in three days on 25 mm of old snow, unit of 1,200 m or more, as fitted on the Arlberg railway | closed for 0.6 to 5 days, only on lines that a mapped avalanche path reaches |

`Avalanche` stays free for the avalanche model, which can take over the third row.

**Winter service.** The rounds are those of the Austrian guideline RVS 12.04.12: below 180 minutes on motorways, below 300 on regional roads. The snow that falls between two rounds decides:

- Treated road: speed 4 to 14 % and capacity 4 to 22 % lower by the rate of the snowfall (Agarwal et al. 2005, measured on motorways).
- Covered road: speed 35 % and capacity 30 % lower (FHWA). Reached above 1 cm in a round on other roads (more cannot be thawed below -3 °C, Hoffmann et al. 2014), above 5 cm on main roads.
- `winter.service` multiplies the rounds. It is 1 now and the place for a maintenance budget.
- Chains and bans for lorries on passes have no own rule: 35 % off 55 km/h is already slower than a lorry with chains.

**Railway: provisional values from a record of delays** (Swiss railways, 12 months of 2018 to 2021, every section against its usual day; study of passenger travel, `mobility.md`, section 5):

| New snow of a day | Record: delay a train, running time, more trains cancelled | Speed, capacity here |
|---|---|---|
| 5 to 15 cm | 0.9 min (0.4 to 1.3), +1.1 %, 1.1 points | 97 %, 99 % |
| 15 to 30 cm | 1.2 min (0.4 to 1.6), +1.0 %, 1.1 points | 96 %, 98 % |
| 30 to 50 cm | 2.9 min (1.7 to 3.1), +2.6 %, 3.4 points | 90 %, 95 % |

The first guess (10 % from 10 cm, 25 % from 20 cm) was far too strong. Even these values are rather high: the test years 2022 to 2024 show about 0.25 minutes at 5 to 30 cm, outside the interval of the fit. On the day of a snowfall no more sections than usual had three hours without a train, at any depth; only the day after more than 30 cm had 3.8 points more, from 104 days of
sections. The record has passenger trains only, and none in Austria. Section 21 has the final values, for all of this section.

**Height of the line.** The weather is that of the unit at its mean height. The new column `elevation_m` of `link_units.csv` moves the temperature to the line (6.5 °C per km), or valley roads would have the snow of the slopes. The column `path_km` holds the km below mapped avalanche paths (24 of 135 lines, five of them motorways that stay exempt). Packages without the columns use the height of the unit and count every exposed line.

**Before and after**, weather 1961 to 2023, 20 seeds, 135 lines by road and rail:

| A year, all lines | Snow rule of section 10 | Section 18 | Now |
|---|---|---|---|
| Closed for days by snow or avalanche danger | 7.9 lines, 2.9 days each | 6.2, 2.9 | **4.1**, 2.9 |
| Closed for hours by snow | | | 5.1 lines, 0.3 days |
| Flood | 2.7, 11.4 | the same | the same |
| Debris flow | 1.3, 5.3 | the same | the same |
| Slow by snow, days a line: road | | | 15.3 (on 23 days with snow) |
| railway | | | 5.4 (on 8.2 days with snow, median speed 98 %) |
| Arlberg railway, closed for danger | 0.67 (2.0 days) | 0.56 (1.6) | 0.56 (1.6) |

- Median speed on a slow road 94 % of the usual one, 69 % on the worst twentieth.
- Slow lines cost about EUR 7.9 M a year in the size of the table, EUR 0.1 M of it on railways. That is more than the detours of all closures (about EUR 4 M): snow is frequent and cheap by the day.
- **Time of a season** with the loss solver: 2.2 ms usual, 12 ms in 95 % of the seasons with closures, 23 ms at most; 0.1 ms with slow lines only.

**Not tested against a record:** the days with snow by line, the chance of the short obstructions (a judgement; about one in 27 years and line) and the railway values for freight trains. The whole time of a snowfall counts with the same speed, although the road improves after the last round, so the cost is rather too high.

**Campaigns to 2100**, Austria, seed 1, no decisions, the 74 simulated years from 2027 (section 18 with the slopes and the new trade table, against now):

| A year | Section 18 | Now |
|---|---|---|
| Closed lines: flood, debris flow | 6.8, 2.5 | the same |
| Closed for days by snow or avalanche danger | 4.9 | 3.4 |
| Closed for hours by snow | | 3.8 |
| Slow by snow, days over all lines | | 943 (7.0 a line) |
| Lost by transport, million EUR | 7.1 | **11.3**, of it 4.3 by slow lines |
| Seasons that lose EUR 5 M or more by closed lines | 23 | 20 |

| Lines closed for days in a season: mean, median, 95 %, most | Winter | Spring | Summer | Autumn |
|---|---|---|---|---|
| All causes, now | 3.1, 1, 11, 35 | 1.9, 0, 9, 27 | 2.5, 0, 8, 33 | 5.1, 1, 19, 68 |
| Avalanche danger | 2.0, 0, 9, 27 | 0.5, 0, 3, 11 | 0 | 0.9, 0, 6, 12 |

- The loss grows although fewer lines close: slow lines are a small cost on many days. GDP changes by at most 0.01 % in a season without decisions. In the campaign with decisions the loss goes from 7.7 to 11.9 million EUR a year; GDP drifts by up to 0.18 %, because small differences change what is decided later. The scores stay (48.5 and 58.9).
- **Autumn is the season with most closures**, by floods. It still has too much avalanche danger against the cadastre (section 18). One seed is one course of the weather: the largest seasons are single floods.

## 21. Values from the records of delays, heat and cold, and who owns what

### Snow by class of the day

Main roads and railways now take the values of whole days from `mobility.md`, sections 5.5 and 5.8, because the records are means of days. Each class stands in `transport.toml` with its own status and source.

| New snow of a day | Main road: speed, capacity | Evidence | Railway: speed, capacity | Evidence |
|---|---|---|---|---|
| from 1 cm | 100 %, 96 %, 24 h | lorries on Finnish main roads | 99 %, 100 %, 24 h | freight trains in Finland |
| from 5 cm | 99 %, 90 %, 48 h | the same | 98 %, 99 %, 48 h | the same |
| from 15 cm | 95 %, 78 %, 48 h | estimate (four station-days) | 97 %, 98 %, 48 h; blocked 0.003 per km | estimate from Swiss delays |
| from 20 cm (road), 30 cm (railway) | the same; blocked 0.003 per km | estimate, no count is open | 89 %, 95 %, 48 h; blocked 0.007 per km | estimate from Swiss delays |

- Other roads (state roads, passes) have no record. They keep the rounds of the winter service of section 20, with one kind of round of 300 minutes.
- A blocked line is closed for 2 to 12 hours (road, estimate) or 3 to 16 hours (railway, measured). **A snowfall of several days has one chance to block a line**, that of its heaviest day.
- 1 mm of precipitation is 1 cm of snow, as in the records.

### Heat and cold, railways only

The records use the highest and lowest temperature of the day (32 and 34 °C; -15, -20 and -25 °C). The model has the daily mean of the unit at its mean height, moved to the height of the line. `mobility.md` proposed limits 6.5 K below and 5.5 K above. Test with GeoSphere stations beside railways, days a year in the mean of the stations:

| Days a year | Record | Proposed limits | **Limits now** |
|---|---|---|---|
| From 32 °C, 1961 to 1992, 16 stations (fit) | 1.9 | 0.5 | 1.8 |
| From 32 °C, 1993 to 2023, 18 stations (held out) | 6.5 | 3.3 | **8.6** |
| From 34 °C, the same | 1.9 | 0.4 | 2.0 |
| To -15 °C, 1961 to 1992 (fit) | 4.4 | 3.1 | 4.3 |
| To -15 °C, 1993 to 2023 (held out) | 1.5 | 0.9 | 1.5 |
| To -20 °C, 1961 to 1992 | 0.9 | 0.3 | 0.5 |

- **Limits now:** daily mean of 24.1 and 26.1 °C; -8.6, -13.6 and -18.6 °C. They lie 7.9 K below and 6.4 K above those of the records, fitted on the first class only. Speeds and capacities are those of `mobility.md`: heat 98 and 97 % of the speed (estimate), cold 99, 99 and 98 % (measured; the last capacity did not repeat).
- **Weak places.** Heat days since 1993 are a third too many. By station the rule is off by 2.8 days a year from 32 °C. In narrow valleys the height correction over some 100 m overstates the heat: Bludenz to Feldkirch has 30 such days a year in the model, its two stations 8 and 4. Severe cold in basins is too rare, because cold air lies below the lapse rate.
- Heat on roads has no record of the speed, dry cold does not slow them. **Storm has no cause**, although storms block railways more often than snow (decision: it waits).

### Frequencies

Weather 1961 to 2023, 20 seeds, 80 roads and 55 railways:

| A year | Section 20 | Now |
|---|---|---|
| Lines blocked for hours by snow, whole country | 5.1 | **9.5** |
| Slow by snow, days a line: road; railway | 15.3; 5.4 | 26.4; 29.9 |
| Speed on these days, median; worst twentieth: road | 94 %; 69 % | 100 %; 69 % |
| the same: railway | 98 % | 99 %; 98 % |
| Cost of the slow lines by snow, EUR M: road; railway | 7.9; 0.1 | 4.6; 0.3 |
| Closed for days: flood, debris flow, avalanche danger | 2.7, 1.3, 4.1 | the same |

| Railways, days a year and line (by the share of the way) | 1961 to 1990 | 1991 to 2023 | 2014 to 2023 |
|---|---|---|---|
| Heat | 3.1 (1.9) | 12.2 (9.6) | 16.9 (13.8) |
| of these from 26.1 °C | 0.5 | 3.4 | 5.1 |
| Cold | 6.4 (4.5) | 2.7 (1.7) | 1.0 (0.6) |
| Cost of heat; cold, EUR M | 0.03; 0.04 | 0.15; 0.02 | 0.22; 0.01 |

Campaigns to 2100, Austria, seed 1, without decisions (with the reference strategy the same within 2 %):

| A year | 1961 to 1990 | 1991 to 2023 | 2024 to 2050 | 2051 to 2075 | 2076 to 2100 |
|---|---|---|---|---|---|
| Heat, days a railway | 3.1 | 12.2 | 16.3 | 31.6 | **35.9** |
| Cold, days a railway | 5.1 | 2.3 | 1.0 | 1.7 | 0.6 |
| Slow by snow, days over all 135 lines | 3,790 | 2,741 | 2,441 | 2,064 | 1,600 |
| Lines blocked for hours by snow | 12.2 | 7.5 | 8.6 | 5.7 | 4.3 |
| Lines closed for avalanche danger | 5.8 | 3.0 | 4.5 | 2.7 | 2.7 |

- The loss by transport from 2027 to 2100 is EUR 10.3 M a year without decisions and 10.9 M with them (11.3 and 11.9 M before), of it 3.3 and 3.4 M by slow lines. Seasons that lose EUR 5 M or more by closed lines: 20 and 21.
- GDP changes by at most 0.006 % without decisions, and by at most 0.18 % with them, where small differences change later decisions. The scores stay at 48.5 and 58.9.
- Heat triples from today to the end of the century, but the model has too many heat days since 1993 (above), and rail and rolling stock are taken as today's.

Time of a season with the loss solver: 2.1 ms in the middle, 12 ms in 95 % of the seasons with closures. The longest of two runs was 22 and 33 ms, on a machine with other work.

### Avalanche danger: the level of the avalanche model does not replace the 95 mm rule

Section 18 leaves too many closures for avalanche danger in autumn: 10 % of them (1961 to 1992) and 13 % (1993 to 2023) on the lines below mapped paths, against 2 % of the dated avalanches. The danger level of the avalanche model (law of entry 2026-12-25-58) was tested as a replacement. The rules for the test were written down before the first run. The mark is a lower share in the held-out years without fewer
closures found or more false alarms on the Arlberg railway.

| Rule | Closures a year, all lines; Arlberg | Autumn, 1961 to 1992; 1993 to 2023 | Winters 2017/18 to 2020/21: found, false | 1998/99 and 2011/12: found, false |
|---|---|---|---|---|
| **95 mm on 25 mm of old snow (kept)** | 4.1; 0.56 | 10 %; 13 % | 3 of 4, 0 | 1 of 4, 0 |
| The same and level 4 | 4.0; 0.56 | 10 %; 13 % | 3 of 4, 0 | 1 of 4, 0 |
| Level 4 alone | 85; 5.1 | 10 %; 9 % | 2 of 4, 20 | 4 of 4, 8 |
| Level 4 and 50 mm | 28; 2.7 | 13 %; 11 % | 3 of 4, 10 | 3 of 4, 4 |
| Level 4 and 90 mm | 5.7; 0.75 | 15 %; 14 % | 3 of 4, 1 | 1 of 4, 2 |
| First day of level 4 and 50 mm | 19; 1.7 | 18 %; 14 % | 2 of 4, 6 | 1 of 4, 4 |

- **Failed, not adopted.** As a second condition the level changes nothing: it is at 4 on nearly all days of the rule. In place of the snowfall it closes 1.4 to 21 times as many lines, with false alarms, and the share in autumn hardly falls. It is no replacement at any amount of snow.
- **What is left in autumn is few days.** 1993 to 2023: 8 closures on 3 days, 7 of them on 15 and 17 November 2019, when the cadastre has 17 avalanches in three days. 1961 to 1992: 19 closures on 10 days, half of these days with an avalanche in the cadastre, against 93 % of the other days of the rule.
- A chance that grows with the old snow (all of it from 300 mm on) would bring 4 and 7 %, but loses 40 % of all closures and 30 % of those on the Arlberg, which already has fewer than the reports. Seen after the test, not adopted.
- **A season condition does nothing either** (tested with the same marks, no value fitted). With 25 mm of old snow the rule already closes nothing from June to October; its autumn is November alone.

| Condition beside the rule | Closures a year; Arlberg | Autumn, 1961 to 1992; 1993 to 2023 | Arlberg closures found, of 8 |
|---|---|---|---|
| None (kept) | 4.1; 0.56 | 10 %; 13 % | 4 |
| November to April only | 4.0; 0.56 | 10 %; 13 % | 4 |
| Outside these months only with old snow at the height of the line | 4.0; 0.56 | 10 %; 13 % | 4 |
| Old snow at the height of the line in all months | 2.0; 0.37 | 2 %; 8 % | 3 |

  The last one meets the season best but loses a closure that was found and half of all closures; the snow that slides lies above the line, not on it. Not adopted. The gain that `avalanche.md` expects from a season condition (26 to 20 %) is that of the older rule without old snow.
- The rule needs no table of the avalanche model, so packages without these tables and the previews of works play the same.

### A season can gain

The loss of a season can be negative: stocks are filled up again, and suppliers that took over orders still have some. Two campaigns to 2100 without and with decisions, 291 seasons each:

- 50 and 45 seasons with a gain, nearly all in autumn, after the floods of the summer. The largest: EUR 15.9 M and 3.4 M, 0.008 and 0.002 % of the output of the season. All gains together are 3 and 1 % of all losses.
- Each of the largest follows a season with a larger loss, 3 to 47 times as high; the loss of the campaign stays positive. **The part of transport is never negative**: detours and delays only cost, and gains count as orders. A tight bound does not exist; `shocks.spare_capacity` limits a producer to 5 % above its normal output.
- **No cap**, because the parts must add up to the loss. The page Why says what happened (`loss.gain`) instead of "-4.6 million EUR were lost".

### Found on the way: the settling in lakes jumps when a lake stops flowing (not repaired)

The comparison of round 5 had up to 3 % more suspended sediment at some units for a GDP change of 0.0045 %. The flows there differ by less than 1e-6. The difference sits in three natural lakes whose level stands at the sill (units 393, 558 and 648) and drifts from spring 2028 on.

- **Cause.** `sediment/mod.rs` takes the settling rate from the mean outflow that the suspended mass meets, `mean_body_mass_flow / mean_body_mass_t`. On a day without outflow it adds a mass of 0 to the second mean instead of the mass in the lake. A lake that lets out a litre adds the full mass. A change of the water use far below a mm of lake level decides which of the two happens.
- **Size.** With no outflow on half of the days a test lake has 3.7 mg/l in the mean, with one litre on those days 7.2 mg/l. So the error is not only the jump: lakes and reservoirs that stand still for long settle too much.
- **Repair, for the owner of the sediment module:** take the mean mass over the day also without outflow, `s.decay / k`. It changes results, so it needs its own comparison with the record. No test guards it today.

### One owner for each quantity

| Quantity | Owner | Others |
|---|---|---|
| Closures, restrictions by weather, their days | freight, `closures.rs`, `winter.rs`, `transport.toml` | passengers read `ClosureState` |
| Longer ways, waiting and lost output of the freight | freight, `effect.rs`, cause 8 | |
| Longer ways and lost trips of persons | passengers | |
| Condition of a line, backlog, faults and wear; the factor of the condition on faults and on the length of repairs | passengers, `condition.rs` | freight only reads `ClosureState::condition`; the factor acts where the condition lives |
| Repair of railways after floods, and of all lines after debris flows | passengers, `condition.rs`, reported only | the freight books none |
| Repair of flooded roads | flood damage of the game, class `roads`, and the disaster fund | neither model books it; passengers book 0 for it |
| Quality of the winter service | freight, `winter.service`; the law sets it later | its cost: maintenance budget, passengers |
| Capacity of the lines, and time by load | passengers, `links.csv` and `load_factor` | freight gets a function, see below |
| Lorries and goods trains on a line | counts in the passenger table where a line has them (`counted`), else tonnes of the freight over the load of a vehicle | |

**Capacity.** `Effect::season` takes an optional `Crowding`: link and share of the capacity in, longer time out. The passenger model gives `load_factor(line, traffic, share) / load_factor(line, traffic, 1)` with the traffic of the season before, in which the lorries count as two cars and the goods trains as paths. The freight multiplies the time of its slow days by it. The value is then in the cost of the slow lines, and in nothing
else: the passengers count the time of persons, the freight that of goods. Without the coupling the freight gets `None`, and a lower capacity costs nothing, as until now. Not covered: a closed line sends its lorries to other lines, whose load the freight does not raise.

## 22. Works of the player on the lines (roadmap item 28, phase 3)

Question: can a gallery, a raised line or a second route be a building action whose effect on the closures is supported by a record? Written on 2026-12-27 before any code and before the simulated floods of the test line were looked at.

### Real projects

Prices as published, in the money of the building years unless noted. "Line" is the line of the model; press sites that exclude automated use (OTS, ORF, vol.at; `mobility.md`) are not used, so some projects have fewer facts than are known.

| Project | Line, hazard | Years | Length | Cost, million EUR | Closed before and after | Source |
|---|---|---|---|---|---|---|
| Dams of the March and Thaya | `rail:WIE-DRA`, flood | 2006 to 2013 | 80 km | 122 to 130 | before: July 1997 (from the 21st, end not known), April 2006 (about eight weeks to the first track, 12 km under water, repair above 40 million); after: none known | viadonau; Lower Austria, 2006-11-10; Austrian ministry of transport, 2016-04-02; Green party study of the floods of 1997 |
| Pass Lueg, new line Golling-Abtenau to Sulzau | `rail:SBG-BHF`, avalanche and flood | open 2037, now 2039 | about 5 km, 3 in tunnels | 516 (plan 2025 to 2030), 531 (plan 2027 to 2032) | not built | annex to III-173 d.B.; ÖBB-Infrastruktur, 2026-06-10 |
| Blisadona tunnel, Langen to Klösterle | `rail:LAN-BLU`, avalanche | 1998 to 2003 | 2.4 km | about 108 | no count; the line still closes, eight closures 1999 to 2021 (section 10) | Wikipedia (Arlbergbahn) |
| Avalanche roofs of the Arlberg west ramp | `rail:LAN-BLU`, avalanche | after 1954 | 0.5 km in five roofs, 0.6 km before | not found | no count | arlbergbahn.at |
| Snow bridges, walls and dam above Böckstein | `rail:BHF-SPI`, avalanche | to 2007 (plan) | 3.5 km of bridges | not found | closed three days in April 2001 although built up; BOKU report 128: other paths close the line all the same | Rachoy 2004; BOKU report 128 |
| Arlberg road tunnel | `road:LAN-BLU`, second route | 1974 to 1978 | 14.0 km | ATS 4,000 to 4,800 million | no count for the pass | Wikipedia; ÖAMTC |
| Kanzel gallery, B180 | `road:LAN-RES`, **rockfall** | 2024 to 2026 | 0.4 km | 35 | "repeated", no count | State of Tyrol |
| Schloss gallery, L76 | not a line, rockfall | 2020 to 2022 | 0.7 km | 38 | no count | State of Tyrol, 2022-10-15 |
| Moosergraben and Mellitzgraben galleries, L25 | not a line, avalanche | to 2023 | 0.35 km | 13.5 | "often", no count | State of Tyrol, 2023-07-28 |
| Haslach gallery, L26 | not a line, avalanche | 2025 to 2026 | 0.2 km | 9.8 | no count | State of Tyrol, 2026-08-21 |
| Untergrimming gallery, B145 | not a line, avalanche | 2007 to 2008 | 0.12 km added | 5.0 planned | closed 1999, 2005 (4 to 10 March), 2006; after: no count | Styrian court of audit, 2009 |
| Koralm line | second route of the Southern line | 2008 to 2025 | 130 km | about 6,000 | a new line of the passenger model already | `mobility-model.md`, 12.2 |

**One of twelve has closures before and after on a line and for a hazard of the model: the dams of the March.** For avalanches there is a calculation only (Gonda, Switzerland, ISSW 2014: 1.67 days a winter with blasting, 0 with a gallery). For debris flows and second routes there is nothing.

### What a work can mean on a corridor

- A line closes as a whole. A flood closes it when its units above the protection level have more than 0.2 km under water together, and avalanche danger when a mapped path reaches any part of it. The closure is a union over all places, so **a work removes a closure only if it covers nearly all exposed km of the line**. A rule "half of the length protected, half of the days" would be wrong: Böckstein and the Arlberg after 2003 show that the other places close the line.
- Exposure of the lines at home (`link_units.csv`, at the first map above their protection):

| | Lines | Exposed to flood | km under water: least, median, most | Exposed to avalanches | km below paths: least, median, most |
|---|---|---|---|---|---|
| Road | 80 | 59 | 0.2, 3.1, 36 | 11 | 0.1, 1.7, 14 |
| Railway | 55 | 48 | 0.3, 5.4, 35 | 8 | 0.4, 1.1, 14 |

- So a gallery of 0.2 to 0.7 km, the usual real size, changes nothing on most lines. What can be placed honestly is a **raised protection level of a whole line**, as the dams of the March did, and only where a real project covers the exposed km.
- **Pass Lueg**, the only project of the table that is not yet built and lies on a line and hazard of the model, covers 5 of 54 km. The line has another 20 km under water at 200 years in four other units and 0.7 km below paths south of it (first written as 7 to 12 km, corrected after the test; no rule used it). In the model it would remove no closure.
- Not to be said without the real network (section 17): which place closes a line, how many days a single gallery saves, and whether a parallel road passes the spot.
- Rockfall closes real lines and is no hazard of the model. The galleries built against it have no effect that can be shown.

### Can a work pay?

All closures of all lines cost about EUR 4 million a year (section 13), the worst season EUR 49 million. Thirty equal payments at 3 % are 5.1 % of the cost a year:

| Work | Cost, million EUR | A year for 30 years | Against all closures of the country |
|---|---|---|---|
| Haslach gallery | 9.8 | 0.5 | 13 % |
| Kanzel gallery | 35 | 1.8 | 45 % |
| Dams of the March | 125 | 6.4 | 160 % |
| Pass Lueg | 531 | 27 | 680 % |

**No work on one line can pay through the freight that the model counts**, not even if it removed every closure of its line, unless that line had a large part of all losses. Real works pay through lives, towns behind the dam, travel time and repair, none of which the closure model counts. The dams of the March protect 18,000 people. If works enter the game, the preview must say so.

### The test, fixed in advance

Line `rail:WIE-DRA`, cause flood, work: dams of the March. Floods as in the record tool (`economy2_transport closures`): simulated largest flow of the year by unit, its return period from the fit over the record, the rule of `closures.rs`; 1,000 seeds for the days.

- **Without the work** the protection is 30 years, the value of the model for lines without a design level. It is not fitted: no source gives the state of the old dams. **With the work** it is 100 years, the design flood; the 0.7 m above it are not counted.
- **Years:** before 1997 to 2012, after 2013 to 2023 (dams complete in 2013).
- **Known when this was written:** April 2006 is above 100 years in the simulation (section 10). It is therefore no independent hit, and with 100 years the model would still close the line in a second flood like it.

| Rule | Passed if |
|---|---|
| R1 closures before | 1997 and 2006 both close the line, and at most 2 of the other 14 years do |
| R2 days before | mean days closed a year between 1.75 and 7 (record at least 56 days in 16 years, 3.5 a year, within a factor of 2) |
| R3 after, with the work | no flood closure from 2013 to 2023 |
| R4 power | without the work at least one flood closure from 2013 to 2023; otherwise the quiet years prove nothing about the work |
| R5 no work | all closures of all lines as on main, draw by draw |

**The test fails if any rule fails.** It is run once; no value is changed afterwards. Then no work enters the build menu. If it passes, only works that raise the flood protection of a whole line may enter, and only for a real project. Avalanche, debris-flow and second-route works stay out in either case, because no record tests them.

### Data that only the owner can ask for (nothing sent)

- Closure log of the railway lines (ÖBB-Infrastruktur), and of the state roads (Tyrol, Vorarlberg, Salzburg; Felbertauernstraße AG), by place, cause and hours.
- Bösch 2010, "Die Lawinenbedrohung der Arlberg Westrampe", and Tiefenthaler 1973, "Natur und Verkehr auf der Arlberg-Westseite" (Vorarlberg state library; both are said to hold counts of interruptions).
- Design level of the dams of the March before 2006, and the end of the closure of July 1997 (viadonau, ÖBB).

### Result: failed, nothing is built

Run once on 2026-12-27 (`economy2_transport works`, commit after the protocol; validation 2026-12-27-13).

| Rule | Result | |
|---|---|---|
| R1 | closed in 2002, 2006 and 2010; **1997 is missed** | **failed** |
| R2 | 2.51 days a year (1.75 to 7) | passed |
| R3 | none with the work from 2013 to 2023 | passed |
| R4 | without the work closed in 2013 | passed, but on the wrong river, see below |
| R5 | no library code is changed; the record tool prints the same closures | passed |

After the test, to understand it (no second test):

- **1997.** The flow of the March on the line is the eighth or ninth largest of 74 years (594 to 597 m3/s; 2006: 1,042 to 1,049), about a flood of ten years. The line was closed all the same. The old dams were weaker than any protection level that the model gives a line, and how weak they were is in no source found.
- **The closure of 2013 is the Danube in Vienna**, not the March: unit 432, 13,282 m3/s, the largest of the record. So is that of 2002. The March was near its mean yearly flood in both years (rank 25 to 27). R4 passed by its wording, but **the quiet years after 2013 prove nothing about the dams**: no large flood of the March came. The rule should have named the river.
- **2006 would close the line in the model also with the finished dams** (113 years against 100).
- **One protection level for a line is wrong for this line**: it has the March and the Danube, with different protection. At 100 years 2002 and 2013 do not close it, as on main.

**Decision.** No building action for lines, no switch, no preview, no text. Transport works stay out of the build menu, and the closures are those of main. Besides the failed test, three facts of the note above stand against them: the only unbuilt project on a line of the model (Pass Lueg) would remove no closure, avalanche, debris-flow and second-route works have no record, and none can pay through the freight.

**What would change this.** (1) Closures by section instead of whole lines (section 17), with a protection level for each river that a line meets. (2) The closure log of the railway or of the state roads by place and cause. Without the second, the first has nothing to be tested against. New second routes are lines of the passenger model (`mobility-model.md`, section 12), not works against closures.

## 23. Closures by section and the effect of real works (second try, protocol)

Written on 2026-12-27, before any closure was joined to a work and before the map of closures in Vorarlberg was opened. Order of the owner: build what was missing in section 22, then test again.

### The records

| Record | Content | Licence | Use |
|---|---|---|---|
| Norwegian road data bank NVDB, Statens vegvesen (API v4, read without registration on 2026-12-27) | 73,920 slides on roads (type 445) with place, date, kind and closure, about 11,900 of them closed the road for all traffic since 1990, with the day of opening until 2019; 2,577 exposed sections below slide paths (type 824), 343 of them with a year of securing from 2008 to 2025, cost and detour of many | Norwegian Licence for Open Government Data (NLOD) 2.0, read at `data.norge.no/nlod/en/2.0`: any purpose, worldwide, with attribution: "Contains data under the Norwegian licence for Open Government data (NLOD) distributed by Statens vegvesen" | effect of a work on its section |
| Brucker 2013, master thesis, University of Innsbruck, figure 13 | closures of state roads in Vorarlberg for avalanches and snow by stretch, December 2005 to May 2013, in classes (1, 2, 3 to 5, 6 to 9, 12 to 16, 29), from the closure database of the state road department | a published figure; the counts are facts, the map is not shipped | closures by section in Austria |

**The log exists in Austria, but it is not open.** The same thesis (page 59) says that Vorarlberg keeps closures since 2005 with road, km, time and cause, and that it was the only one of the three states asked that did; Tyrol was about to start. No open portal, court of audit report or answer in a state parliament with counts was found.

### What had been seen when this was written

- Of NVDB: the number of slides and closures by year and by kind for all roads together, how often each field is filled, the years of securing in classes of five years, the measures in words, and twelve secured sections with their expert values. **Not** seen: any closure at any secured section, before or after.
- Of the map: its legend, read by machine from the page (classes, and that one stretch was closed 29 times). Not seen: which stretch has which class.
- The operator of the Gastein Alpine road says that its galleries lower the closed days from 45 to 9 a year (80 %); a calculation, not a record. The dams of the March are spent.

### The model

1. **A line is a chain of sections**, one for every place where a mapped avalanche path (without the fully built ones) or a torrent slope reaches it in the open. A trigger acts on the sections of its unit. **The line closes if at least one of its sections closes.**
2. **A work acts on one section**: it takes away each closure of that section with the chance `e`. A line therefore stays closed when another section is hit. Without a work the closures are those of today, draw by draw.
3. **`e` is one number for snow and slush avalanches, debris flows and slides of soil together**, the hazards of the model. Rockfall and ice are reported apart.
4. **State roads close earlier than the Arlberg railway**: the snowfall of three days that closes an exposed stretch is a value of its own, `T`. The rest of the rule (25 mm of old snow, units from 1,200 m) stays. Trigger days in a row are one closure.

Floods stay out: no new record tests them.

### Part A, effect of a work (Norway)

- **Section:** an object of type 824. A closure belongs to the nearest section within 100 m. Counted: "closed for all traffic", by the kinds under 3. Objects that ended are added from the states of 2013-06-01 and 2018-06-01, because slides on a road that was given up later leave the present state.
- **Work:** a year of securing `Y` from 2003 to 2022. Before: the ten years to `Y - 1`, not before 1997. After: `Y + 1` to at most ten years later, not after 2025. The year `Y` itself is left out.
- **Halves:** sections closer than 2 km to each other form a group, so that one project is never in both halves. Fit: the groups whose SHA-1 of the smallest id is even. Test: the others.
- **Expected without the work.** Works are built where much has just happened, so a plain comparison would overstate them. Closures of a section are Poisson with a rate drawn from a gamma distribution, times a factor of the year for all sections never secured. The gamma distribution is fitted on the never secured sections of the fit half. The rate of a section is its mean after the years before. For works at bad places this is rather too low, so `e` is rather too small.
- **Fitted:** the gamma distribution, the factors of the years, `e = 1 - closures after / expected`, and the mean days of a closure. All on the fit half; the factors of the years use the never secured sections of both halves.

| Rule, test half, once | Passed if |
|---|---|
| A1 power | at least 10 closures are expected after the works without them |
| A2 effect exists | the closures after the works are fewer than expected without them, one-sided 5 % |
| A3 size of the effect | the closures after the works lie in the 90 % range of the model with `e` |
| A4 no effect where nothing was built | never secured sections with a closure in the years before, with years `Y` drawn from those of the works: closures after over expected between 0.8 and 1.25 |
| A5 closures by section | the tenth of the never secured sections with the highest rate from 2004 to 2013 has 0.67 to 1.5 times the expected closures from 2014 to 2023 |
| A6 days by section and year | mean closed days a section and year of the never secured sections, 2004 to 2013, model over record between 0.5 and 2 |

### Part B, closures by section in Austria (Vorarlberg)

- The stretches of the map are written down with road, ends and class, a class counting as its middle (4, 7.5, 14). Exposed stretches without a colour count as 0. Then the snowfall of the package by unit from December 2005 to May 2013 gives the closures of each stretch.
- **Fitted:** `T`, on the total of the stretches of roads with an **odd** number. **Test:** those with an **even** number.

| Rule, even roads, once | Passed if |
|---|---|
| B1 total | model over record between 0.67 and 1.5 |
| B2 by section | rank correlation over the exposed stretches at least 0.5 |
| B3 false places | at most a third of the closures of the model on stretches without one in the record |
| B4 power | at least five even stretches with a closure in the record |
| B5 no work | all closures of all lines as on main, draw by draw |

**The test fails if any rule of A or B fails.** It is run once and nothing is changed afterwards. If it passes, works on sections enter the game behind a switch. If it fails, no game code is built.

**What stays untested in any case:** that `e` of Norwegian roads holds in Austria, and railways, which no part of the record covers.

### Part C, does a work pay? (a calculation, no rule)

For the sections with a published cost: avoided closures times closed days, traffic and detour time, with the freight and the repair, against 30 equal payments at 3 %; and the cost-benefit figures of real projects. If works do not pay, the game has to value what they are built for, the safety of travellers and places that are not cut off, with a source for the value.

### Freeze, before the test half and the even roads

**Changes after the protocol, all from the fit half; no limit of a rule was changed.**

1. **Works that do not shield the road are left out**, by words in the remarks: alarms by geophone or radar, and rock bolts, scaling and ice nets without a dam, fence, gallery or tunnel. On the fit half they are 18 works with 15 closures after them against 6 expected: an alarm saves people and closes the road all the same. Works without words count.
2. **A section does not keep its rate for ever.** With the model of the protocol, never secured sections of the fit half with a closure before had 0.77 of the expected closures later: rule A4 would have failed, and works would have looked better than they are. One more number, `stay`, is the chance that a section keeps its rate; else it draws a new one. Fitted on never secured sections of the fit half only.
3. An error of loading was repaired before any of these numbers: at first only 422 of 2,999 sections were read.

| Frozen | Value | From |
|---|---|---|
| Gamma distribution of the rates: shape, rate | 0.216, 4.96 | 2,553 never secured sections, those of the fit half |
| `stay` | 0.704 | the same |
| **`e`**, closures that a work takes away | **0.40** | 140 works of the fit half: 74 closures before, 41.4 expected after, 25 seen |
| Mean days of a closure | 2.79 | 1,293 dated closures |
| `T`, snowfall of three days that closes a state road | 80 mm | odd roads of Vorarlberg: 57 closures against 56 on 19 stretches |

The six rules of part A hold on the fit half (A2 with a chance of 0.03, A4 0.98, A5 1.10, A6 0.73). **Seen of part B:** the whole map, because one page shows odd and even roads together. All stretches of the L 197 lie in one unit and have classes from 1 to 14, which a rule by unit cannot tell apart; the
rules stay as they are. Stretches with a marker count as exposed. Even roads: L 28, L 88, L 90, L 94, L 188, L 192, L 198 and L 200, and twelve stretches of the L 188, L 190 and L 200 below mapped paths without a marker.

Checksums of the scripts and numbers (`data/logs/transport-works-2/`, first 16 digits): `effect.py` 2fdc368270b262b3, `test.py` b2a37bad72af7bf4, `partb.py` 3eb8c78600407945, `stretches.py` b9c6e90f7f55cf73, `lib.py` baf6b9037454e6be, `frozen.json` b62d0a068fb353a6.

### Result: failed, nothing is built in the game

Run once on 2026-12-27 after the freeze (commit 03f6b3df); validation 2026-12-27-21.

| Rule | Result, test half and even roads | |
|---|---|---|
| A1 power | 59.3 closures expected after 108 works without them | passed |
| A2 effect exists | **1** closure after the works (143 before); chance without an effect below 0.0001 | passed |
| A3 size | 35.9 expected with `e` = 0.40, range 18 to 53; 1 seen: the works are far better than the frozen number | **failed** |
| A4 nothing built | 1.08 | passed |
| A5 worst tenth of the sections | 139 closures, model 117, ratio 1.19 | passed |
| A6 days a section and year | model 2.93 times the record | **failed** |
| B1 total | 70 closures against 92, 0.76 | passed |
| B2 by section | rank correlation -0.01 | **failed** |
| B3 false places | 0.31, at the edge | passed |
| B4 power | 21 stretches | passed |
| B5 no work | no library code is changed | passed |

After the test, to understand it (no second test, nothing here is evidence for a rule):

- **Real works do remove closures, and the kind decides.** Both halves together, 248 works:

| Kind, by words in the record | Works | Closures expected without | Closures after | Taken away |
|---|---|---|---|---|
| Tunnel, gallery, new road | 47 | 23.1 | 1 | 96 % |
| Dam, fence, snow bridges, basin | 76 | 20.4 | 9 | 56 % |
| No words | 125 | 57.2 | 16 | 72 % |
| All | 248 | 100.7 | 26 | 74 % (90 % range 53 to 89) |
| Left out: alarms, rock bolts (fit half) | 18 | 6.2 | 15 | none |

- **Why A3 failed.** One `e` for all kinds was the wrong form. Most works of the fit half have no words, among them Juledagsneset, with 6 closures after and a remark that its start was moved on the road. One section of the test half, Algøya with 53 closures before, carries 19 of the 59 expected closures. For a section whose road went into a tunnel the old road may also have left the log; that is right
  for the traffic, but the new road can have hazards of its own, which are not counted here.
- **Why A6 failed.** The closed days hang on a few long closures: 3.6 days in the mean of the fit half and 1.4 in the test half. A mean from half of the sections is no measure of the other half.
- **Why B2 failed.** The rule sees the snowfall of a unit of about 100 km2, so every stretch in a unit closes together. On the L 200 one stretch has 6 to 9 closures and its neighbours 1; the L 28 had 29 and lies in a unit of 1,197 m, 3 m below the limit of the rule. What tells the stretches apart is the single path: how often it runs,
  how far, what is built above, and the habits of the local commission. In Montafon the rule finds none of about 20 closures.

**The sum of a region can be modelled, the place cannot.** A gallery is a decision about a place. A game that offers it on the section that the model names would sell a wrong place, however well the effect of the gallery is known.

### Does a work pay?

479 Norwegian sections with a published cost, traffic and detour, not secured yet; the work is taken as perfect, 30 payments at 3 %, 2.79 days a closure:

| What counts | Median gain over cost | Sections that pay | All sections together |
|---|---|---|---|
| Freight alone (a tenth of the traffic are lorries: assumption) | 0.01 | 2 % | 0.01 |
| Freight and the time of travellers | 0.03 | 9 % | 0.04 |
| and what travellers would pay to have no slides and closures on their road (TØI report 2088/2025, 2020 crowns) | 0.80 | 43 % | 0.20 |

- **Freight never carries a work, and time seldom does.** This is an upper bound: the work is perfect, and everybody takes the detour. Clearing and repair are missing, because the record has no cost of them.
- **Real projects are built at a loss in this sense.** E16 Hylland to Slæn (tunnel against slides, 2,020 million crowns): net benefit -1,935 million, still about -1,600 with the value of safety (external quality assurance KS2). There the road is closed 0.8 days a year.
- **Swiss practice** rates a gallery by the cost of a prevented death: 5 to 20 million francs is the range of its limits, 16.9 million the example of a 100 m gallery (guide of the Swiss environment agency BUWAL by C. Wilhelm). Austria demands a cost-benefit study for technical works of the control service (technical guideline 2025).
- **For a later game:** works against slides have to be valued by the safety of travellers and by places that are not cut off, with the values of TØI or the Swiss limits as source. A preview that shows only money of the economic model would advise against every one of them.

### What data would settle it

1. **The closure database of the state road department of Vorarlberg** (since 2005: road, km from and to, time, cause; Brucker 2013, page 59), and that of Tyrol, begun about 2013. Since 1 September 2025 the freedom of information act gives a right to ask. Only the owner can ask; nothing was sent. With it the rate of each stretch could be **taken from the record** instead of modelled, which rule A5 supports:
   the worst sections of ten years stay the worst in the next ten.
2. The same for railways (ÖBB-Infrastruktur). No part of this section covers a railway.
3. For another try on works: an effect for each kind, and Norwegian works that this test has not used. The works of 2003 to 2022 are spent; those secured from 2023 on have too few years after them.

**Searched without a usable record:** the open data portals (Vorarlberg publishes the closures of the moment, no archive), the national access point for traffic data (the moment only), the event cadastre of the control service (37,385 events with place and kind, many without a date, no field for roads or closures), report 2025/35 of the federal court of audit (no closures), two answers of the
government of Vorarlberg (29.01.606 of 2014, 29.01.501 of 2019: the winter closure Lech to Warth and the blasting plants, no counts). Not looked at one by one: ASFINAG yearly reports, network statements of ÖBB, reports of Schienen-Control, flood reports of the states.

## 24. Works by kind, the place from the terrain, and what works are built for (third try, protocol)

Written on 2026-12-27, before any fit and before any outcome named "unseen" below was joined to a place or to a work. Order of the owner: improve the model until it is good enough for the game. Section 23 failed on the size of the effect (one number for all kinds), on the closed days and on
the place (all stretches of a weather unit closed together).

### The records

| Record | Content | Licence, read at the source | Use |
|---|---|---|---|
| Protection structures of the Norwegian road data bank NVDB: snow and debris dams (type 234 with the use "Skredsikring"), braking mounds (846), basins (625), snow bridges and nets in the release area (850), galleries (66), tunnels (67), blasting (851), alarms (849), with year and place | about 770 dams, 263 snow bridges, 1,566 tunnels, 101 galleries | NLOD 2.0 (section 23) | effect by kind, **test** |
| Historical DriveBC Events, Ministry of Transportation of British Columbia | every message on the provincial highways 2006 to 2025 with cause, from and to, time, closed or not | Open Government Licence - British Columbia (named at `catalogue.data.gov.bc.ca/dataset/historical-drivebc-events`): any lawful purpose, attribution | place, total, length of closures, **fit and test** |
| Avalanches of South Tyrol since the winter 2007/08, outlines by event and year (Province of Bolzano, `data.civis.bz.it`), and its road network | 1,400 outlines | CC0 | place in the Alps, **test only** |
| Digital Road Atlas of British Columbia; Copernicus GLO-30; ESA WorldCover 2021; ERA5-Land | highways; elevation; forest; snowfall by day at 9 km | OGL-BC; Copernicus licences; CC BY 4.0 | inputs, the same for every region |
| Guideline for the economic assessment of works of the Austrian torrent and avalanche control (2005) with its form of 2016; Unfallkostenrechnung Straße 2022 (ministry of transport); BOKU WLS report 94, part 1 (120 real assessments) | value of a closed day by class of road, period, upkeep; value of a death avoided; how often real projects pay | official publications, numbers cited | value of a work |

No open record of closures by stretch exists for Austria besides the spent map of Vorarlberg (searched again: data.gv.at, the states, the control service). **So the place is tested in South Tyrol, the Alpine neighbour, and in British Columbia; the transfer of the place to Austria stays untested.** Searched and not used: opendata.swiss (event
registers of a few cantons without closures), Trentino (none), Bavaria (release areas without closures), France (register of the RTM service without a working download), Washington (paths without closures), Glacier National Park (one road).

### What had been seen when this was written

- **NVDB:** everything section 23 names, both halves: the 248 works of 2003 to 2022 on exposed sections (type 824) by kind, and the closures of all never secured sections in sum. Of the structures: how many there are by type and by five years. **Not** seen: any closure near a structure.
- **British Columbia:** the count of messages by cause and year for the province; about 20 messages of 2008 and 2011 from the fit half, to learn the format. Nothing of the test half.
- **South Tyrol:** the count of outlines by year, the names of the paths with most events, the kinds of works. Not seen: whether any outline touches a road.
- **Vorarlberg:** the whole map. It is spent and gives no rule here; the new model is reported against it.

### The model

1. **Closures of a section are the weather of its unit times its exposure.** A trigger is a run of days with at least `T` mm of snowfall in three days on at least 25 mm of older snow in the unit or the 9 km cell. A trigger closes the section with the chance `p = 1 - exp(-x)`, and `log x` is linear in terrain numbers of the section.
2. **Terrain numbers**, from elevation and forest alone: for every 100 m of open road the release area (28 to 55 degrees, forest and open apart) that can reach the road, that is, whose line of sight falls at least 25 degrees and is not cut by a ridge, by steps of that angle; and its height. An exposed **stretch** is a chain of such points with
   gaps below 1 km. The choice among these numbers and the coefficients come from the fit half.
3. **A work takes away a closure of its section with the chance `e` of its kind:** tunnel or road moved; gallery; dam, fence, basin or mounds; snow bridges or nets; alarm or blasting. `e` and its range are fitted on the 266 works that section 23 has used.
4. **Length of a closure by cause** (avalanche on the road, danger, control by blasting), from the fit half of British Columbia.
5. **Value of a work a year:** closed days avoided times the value of the guideline by class of road; deaths avoided times the value of the Unfallkostenrechnung (people on the road where the avalanche passes: traffic, width, speed, occupants, chance of death of the Swiss guide by Wilhelm); freight of the model. Cost: price, upkeep and period of the guideline.

Only avalanches are fitted and tested for the place. **Torrents, slides and rock get no work from this section.**

### Part A, effect of a work

- **Sites (Norway):** structures of one kind closer than 200 m and at most two years apart are one site; year of completion from 1999 to 2022. Sites within 2 km of a section that section 23 used as a work are left out. Closures: as in section 23 (closed for all traffic; snow, slush, debris, soil) within 300 m of a dam, mound, basin or gallery, 500 m of a tunnel,
  1,000 m of snow bridges. Only sites with a closure in the up to ten years before. Expected without the work as in section 23; the gamma distribution and `stay` are fitted for each distance on never secured sections more than 2 km from every site. Alarms and blasting are reported, they shield no road.

| Rule, once | Passed if |
|---|---|
| A1 power | at least 10 closures are expected after the works without them |
| A2 effect exists | fewer closures after the works than expected without them, one-sided 5 % |
| A3 size of the effect | the closures after the works lie in the 90 % range of the model with the fixed `e` of the kinds, for all together **and** for each kind with at least 5 expected |
| A4 nothing built | British Columbia, test half: pretended works of 2011 to 2020 on stretches with a closure before: closures after over expected between 0.8 and 1.25 |
| A5 closures by section | test half: the tenth of the stretches with the highest rate from 2006 to 2015 has 0.67 to 1.5 times the expected closures from 2016 to 2025 |
| A6 days by section and year | test half: mean closed days a stretch and year, model over record between 0.5 and 2 |

### Part B, the place

- **British Columbia:** a closure is an event with an avalanche cause and the word closed for all traffic, of at least two hours; events with less than a day between them are one. It counts for each stretch of the same highway between its ends (within 1 km of a point). Halves by cells of one degree and the parity of the SHA-1 of the cell. A closure at no exposed stretch
  makes a stretch of its own with 0 in the model.
- **South Tyrol:** state and provincial roads in the open. A stretch is hit by an event whose outlines come within 25 m of the road. A hit place outside every exposed stretch is a stretch of its own with 0 in the model. Nothing is fitted there.

| Rule, once | Passed if |
|---|---|
| B1 total | British Columbia, test half, 2006 to 2025: model over record between 0.67 and 1.5 |
| B2 by section | rank correlation of model and record over the stretches at least 0.5, in the test half **and** in South Tyrol |
| B3 false places | test half: at most a third of the closures of the model on stretches without one in the record |
| B4 power | at least five stretches with a closure, in the test half and in South Tyrol |
| B5 no work | all closures of all lines as on main, draw by draw |

### Part C, does a work pay about as often as real ones?

Of 29 real assessments of avalanche projects in Austria, 83 % showed a gain over the cost (report 94, table 13). The same rules are applied to the Norwegian sections with published cost, traffic and detour.

| Rule, once | Passed if |
|---|---|
| C1 | on the sections that were really secured, the work pays on 63 to 100 % (83 % and 20 points around it) |
| C2 | it pays more often there than on the sections not secured |

**The test fails if any rule of A, B or C fails.** No limit of section 23 is changed; A3, B2 and part C are stricter or new. The model is frozen by a commit, then each test runs once. If it passes, works against avalanches on road sections enter the game behind a switch that is off. If it fails, no game code is built.

### Freeze, before any unseen outcome

**Changes after the protocol, all from the fit half or from spent records; no limit of a rule was changed.**

1. **The older snow is 200 mm, not 25 mm, and `T` is 40 mm.** Tried on the fit half with every cell of one degree left out in turn: `T` 20 to 80, older snow 25, 100 and 200. Water equivalents of ERA5-Land.
2. **Five terrain numbers** of a stretch: release area in the open and in forest (summed over the road, logarithm), the largest drop to the road, the height of the release area and of the road. About 60 combinations were looked at; the choice is one of several with nearly the same result, so the figures of the fit half are a little too good.
3. A stretch is exposed from 3 ha of release area. A message of DriveBC up to 2018 is read by its words (closed, planned, reopened), from 2019 by the time a message held.
4. **Few works for two kinds.** Among the spent works are 46 tunnels or moved roads, 63 dams, 4 galleries and 7 sites of snow bridges. Each `e` is drawn to the mean of all works with the weight of five expected closures.
5. **Value.** The rate of closures of a section is its published expert value; clearing 1,200 m3; people on the road after Wilhelm (1.6 a car, 100 m width, 60 km/h, 18 % die). This formula alone would give 20.7 deaths on Norwegian roads from 2012 to 2022, the record has 3 (NGI), so it is multiplied with 0.145: few people drive when
   an avalanche comes. Period 80 years, 3.5 %, upkeep 0.2 %, factor for what has no price 1.1, 8 crowns a euro. Works that shield nothing in the model (rock bolts, alarms) are left out of C1 and C2. No ratio was computed before the freeze.

| Frozen | Value | From |
|---|---|---|
| `e` tunnel or moved road; dam, fence, basin; gallery; snow bridges | 0.91; 0.71; 0.21; 0.19 | 266 spent works: closures after against expected 1 of 22.0, 5 of 17.6, 5 of 3.3, 4 of 1.8 |
| Mean days of a closure: avalanche on the road, danger, control | 0.50, 0.91, 0.34 | British Columbia, fit half |
| Gamma distribution there: shape, rate; `stay` | 0.113, 0.425; 0.998 | 199 stretches |
| Place: standard coefficients of the five numbers | 0.04, 0.29, 0.20, 0.68, 2.18 | 1,068 closures on 70 of 199 stretches |

On the fit half with each cell left out: B1 1.07, B2 0.53, B3 0.31, all inside the limits by little. The height of the road has by far the largest weight, which stands for the passes. **Against the spent map of Vorarlberg** the terrain numbers alone have no relation to the closures (rank correlation of the release area 0.0, of the height of the road
0.44), nor has the number of avalanches in the event register of the control service (-0.2 within 300 m).

Checksums (`data/logs/transport-works-3/`, first 16 digits):
`norway.py` 83d81c5b40ca9c70, `bc.py` 17345fefd6ea4bcf, `closures.py` d14830d613ca43c7, `stretches.py` 5b31c264b8c1340e, `terrain.py` f96f82ad11635756, `weather.py` 52cb92ffef33c0ab, `place.py` 100a53ad2d5f65aa, `placefit.py` 9e4e155833727119, `bcrate.py` 520fb4367d0fdc43, `freeze.py` 3be76a7efa0bdf0b, `southtyrol.py` af2034438c775be2, `value.py` 3d13d4086f3bfb24, `test.py` 8d311d6a303bb0fc, `frozen.json` 2f2aa5a0850ee4ad.

### Result: failed, nothing is built in the game

Each part was run once on 2026-12-27 after the freeze (commit 8ce2de21). All records of the table are unseen ones, but for part C, whose sections were in section 23 (their value against their cost was not).

| Rule | Limit | Result | |
|---|---|---|---|
| A1 power (Norway, 51 new sites with a closure before) | at least 10 | 106.4 closures expected without the works | passed |
| A2 effect exists | 5 % | 14 closures after the works, 202 before; chance below 0.0001 | passed |
| A3 size, all kinds | in the 90 % range | 17.3 expected with the frozen `e`, range 10 to 26; 14 seen | passed |
| A3 tunnel or moved road, 27 sites | in the 90 % range | 8.2 expected, range 3 to 14; 3 seen (88.3 without the works) | passed |
| A3 dam or basin, 16 sites | in the 90 % range | 3.0 expected, range 0 to 6; 3 seen (10.4 without) | passed |
| A4 nothing built (British Columbia, test half) | 0.8 to 1.25 | 1.40 | **failed** |
| A5 worst tenth of the stretches | 0.67 to 1.5 | 634 closures, model 387, ratio 1.64 | **failed** |
| A6 closed days a stretch and year | 0.5 to 2 | 1.07 (record 0.152 days) | passed |
| B1 total, 1,658 closures in 20 years | 0.67 to 1.5 | 0.95 | passed |
| B2 by section, British Columbia, 332 stretches | at least 0.5 | 0.23 | **failed** |
| B2 by section, South Tyrol, 299 stretches | at least 0.5 | 0.20 | **failed** |
| B3 false places | at most 0.33 | 0.36 | **failed** |
| B4 power | at least 5 | 141 stretches; 55 in South Tyrol | passed |
| B5 no work | as on main | no library code is changed | passed |
| C1 a real work pays | 63 to 100 % | 12 % of 84 secured sections | **failed** |
| C2 more often than where nothing was built | more | 12 against 5 % (917 sections) | passed |

Below the power of A3, reported only: galleries (2 sites) 0 closures against 3.3 without them; snow bridges (6 sites) 8 against 4.4; blasting (1 site) 30 against 3.6, no shield, as assumed.

**What is better than in section 23.** The effect of a work by its kind (A3) and the closed days (A6), the two numbers that failed there, now hold on works and closures never seen: a tunnel or a moved road takes away about nine closures in ten, a dam or basin about seven. **What still fails** is the place, and now also the value.

After the test, to understand it (no second test, nothing here is evidence for a rule):

- **The place cannot be read from the terrain, but it can be read from the past.** Rank correlation over the stretches:

| | British Columbia, fit half | British Columbia, test half | South Tyrol |
|---|---|---|---|
| Frozen model | 0.58 | 0.29 (0.23 with the places outside) | 0.20 with the places outside |
| Number of triggers of snowfall alone | 0.41 | 0.29 | 0.36 |
| Best single terrain number | 0.34 | 0.34 | 0.51 |
| **Record of earlier years against later years** | **0.76** | **0.83** (2006 to 2015 against 2016 to 2025) | **0.75** (outlines until 2006/07 against hits since 2007/08) |

  In the test half 1 % of the later closures fell on stretches without one in the ten years before; in South Tyrol 94 % of the later hits fell on the 53 of 287 stretches with an older outline. Exposure is a lasting property of a stretch, and the release area from a 60 m elevation model does not hold it: what is missing was not tested; the shape of
  the path, the works above and the habits of the road service are candidates.
- **The height of the road had too much weight.** It had the largest coefficient on the fit half and a rank correlation of only 0.10 (fit half), 0.21 (test half) and 0.36 (South Tyrol) by itself. Leaving out cells of one degree did not warn of this.
- **The choice of the model was wider than the freeze says.** The freeze names about 60 combinations. Counted again from the scripts there were 174 fits with cells left out (30, 90 and 54), run while 9 to 18 of the 20 years of weather were there. So 0.53 on the fit half was more flattering than stated. The frozen numbers and the test are not affected.
- **A4 and A5** fail in the same direction: the bad stretches of the test half had more closures after 2015 than the years of the fit half say. Closures for control by blasting rose from 214 (2006 to 2015) to 629 (2016 to 2025) in the test half and from 171 to 318 in the fit half, those for danger fell in both. DriveBC changed the form of its messages in 2019, and
  a second reading rule was written for it, so **part of this rise may come from the record and not from the road**; the two were not separated.
- **Why C1 failed.** The median secured section has 0.2 closures a year, 825 vehicles a day and a work for 14.5 million crowns. All 84 together: gains of 3.2 million euros a year (closed days 1.4, clearing 1.3, deaths 0.5) against 99 million of yearly cost. The median work would need 17 closed days for each closure. The Austrian figure of 83 % is from projects
  that protect houses first: traffic routes are 23 % of the damage in the assessments of avalanche projects (report 94, table 5). **A work that protects a road alone seldom pays, by the rules of the Austrian guideline too.** That is a finding about real works, not only a fault of the model, and the rule C1 compared two different things.

### What would decide it

1. **A place from the record instead of the terrain.** The exposure of a stretch is its own history: closures or outlines of earlier years, drawn to the mean. It has to be fitted and tested anew, on a record not used here, because the numbers of the table above have now been seen. In Austria the register of the control service (37,385 events) has points but no outlines, and its avalanches have no relation to the
   closures of the Vorarlberg map (-0.2 within 300 m). So the open input for Austria is missing: **the closure database of the state road department of Vorarlberg (since 2005) or of Tyrol**, or outlines of avalanches from the avalanche commissions. Only the owner can ask.
2. **Value.** Works on roads belong to projects that protect a settlement as well. The game would need the houses below the same path (hazard zone plans of the control service), not only the road.
3. **Unseen evidence left:** closures of British Columbia by debris flows, washouts and rockfall by place (only their number by year is known); hydraulic events and protection works against rockfall in South Tyrol; Norwegian closures by rockfall and ice near structures; structures in Norway completed after 2022, from about 2030 on; the cantonal event registers of Switzerland.

**Decision.** No switch, no building action, no text, no table in the package. The closures of the game are those of main.

## 25. The place from the record, and works valued with the houses below (fourth try, protocol)

Written on 2026-12-28, before the test outcomes named below were read by stretch and before any ratio of part C was computed. Order of the owner: improve the model until it is good enough for the game. Section 24 failed on the place (terrain does not give it, the record of earlier years does), on two rules that may have suffered from a change of the message format in British Columbia, and on
the pay rule, which compared works that shield a road alone with projects that shield houses.

### The records

| Record | Content | Licence, read at the source | Use |
|---|---|---|---|
| Event cadastre of the Austrian torrent and avalanche control (WLV) | 37,385 events with date and point | INSPIRE "noConditionsApply" (`data.gv.at`) | exposure to the cut, outcome after it |
| Avalanche catchments and torrent catchments (`WLV_EZG_LA`, `WLV_EZG_WB`), state 2026-12-18 | outlines with the degree of building | the same | stretches |
| Hazard zone plans (`WLV_GZP`), red and yellow avalanche zones | 5,507 zones | the same | houses below a path, part C |
| Address register, buildings, 2026-04-01 (BEV) | 2.4 million buildings with an address | CC BY 4.0 | houses, part C |
| Register of hydraulic events of South Tyrol and its watercourses (`data.civis.bz.it`) | 5,313 events with deposits, blockages and damages | CC0 | torrents, second region |
| Slides on roads and exposed sections of the Norwegian road data bank | section 23 | NLOD 2.0 | avalanches, second region |
| Historical DriveBC Events | section 24 | OGL - British Columbia | A4 and A5 in messages of one form |
| Fact sheets of projects of the control service (`bmluk.gv.at`) | cost, houses and roads of 21 projects | no licence stated; single facts cited, the table is not shipped | part C |
| Guideline of 2005 with its form of 2016; report 94 (BOKU); construction cost index for housing (Statistik Austria) | values; how often real projects pay; prices | official publications, numbers cited | part C |

### What had been seen when this was written

- **Cadastre.** Used before without a stretch of a line: debris flows of 1993 to 2023 against ruggedness (section 15) and avalanches of all winters by unit and day (`avalanche.md`). Used with a stretch: only the 52 stretches of the spent map of Vorarlberg, as a rank correlation with the number of avalanche events of all years and to 2005. In this round events after 2004 were seen only as national counts by year, state and kind. The file was
  split at 2004 and all development used the earlier part (to 1979 against 1980 to 2004). 2,984 events without a date are not used.
- **Norway.** Closures for all traffic are spent for all years. Slides that did not close the road were read by place to 2012 only. Development: 1990 to 2004 against 2005 to 2012.
- **South Tyrol.** Avalanche outlines are spent. Hydraulic events were read by place to 2012 only. Development: to 2004 against 2005 to 2012.
- **British Columbia.** Avalanche closures 2006 to 2025 are spent in both halves, so A4 and A5 here are **a repeat on seen outcomes** with the fault of the record removed. The split inside one message form was computed on the fit half only. The winter of 2026 is unseen but cannot be used: the interface keeps only the last text of an event, and of the 38 closures of January to April 2025 it
  had lost the cause of 14 of 17 at places without an "avalanche gate" in their name and of none of the 21 with one. That loss depends on the place.
- **Projects.** Cost, houses and roads of the fact sheets, and houses counted in the zones against the published number (12 against 17, 20 against 22, 8 against 11; no zone below three others). No ratio was computed, but one was estimated in the head at about one half, so a failure of C1 is likely.

**Development says already:** in Norway the model fails B2 by far (rank correlation -0.45 to -0.22; 0.27 to 0.38 without the places outside), and torrents fail in both regions (Austria 0.35, South Tyrol 0.03 to 0.21). The tests are run all the same, because the order names them and the outcomes of the test years are unseen.

### The model

1. **A stretch** is a chain of open points of one line (50 m apart) that lie within 300 m of a mapped path or catchment, or are the nearest point to an event before the cut; gaps below 300 m are closed. 300 m is the distance at which an event counts for a line, so path and event are treated alike. A later event at no stretch makes a stretch of its own with 0 in the model.
2. **The exposure** of a stretch is a rate drawn from a gamma distribution with the same mean for every stretch below a path; its value is the mean after the events counted there since 1850. The prior is fitted on the counts to the cut. A prior by length was tried and is worse (0.51 against 0.57). Because the prior is equal, the order of the stretches is that of their record.
3. **Norway:** sections of 2013-06-01 with a snow avalanche hazard and places with an earlier slide, chained below 300 m, exposure 1990 to 2012; the prior follows the expert value of the closing frequency. **South Tyrol:** state and provincial roads within 100 m of a watercourse of order 2 or more, chained below 300 m; events are deposits, blockages and damages of debris flows and bedload floods within 75 m of the road.
4. **Effect of a work by its kind:** unchanged from section 24.
5. **Value.** By the guideline: houses in a red or yellow avalanche zone below the path times 104,600 EUR (its mean damage of a building at the design event), times 1.5 (large and medium events do damage), spread over 80 years; closed days, clearing and deaths on the line as in section 24, with 0.38 closures a year for a mean stretch (the map of Vorarlberg) times the relative exposure; all times 1.2 for what has
   no price. The published number of houses goes before the counted one. Cost at prices of 2012 by the construction cost index from 2015 on, 3.5 %, 80 years, upkeep 0.1 to 0.5 %. Vehicles a day by class of road are assumed (3,000, 1,500, 300).

### Rules

| Rule, once | Where | Passed if |
|---|---|---|
| B2 by section | avalanches: Austria 2005 to 2026 **and** Norway 2014 to 2026; torrents: Austria 2005 to 2026 **and** South Tyrol 2013 to 2025 | rank correlation at least 0.5, places outside counted |
| B3 false places | the same | at most a third of the events of the model on stretches without one |
| B4 power | the same | at least five stretches with an event |
| A4 nothing built | British Columbia, test half, 2006 to 2018 **and** 2019 to 2025 | closures after over expected between 0.8 and 1.25 |
| A5 worst tenth | the same, cut after 2012 and after 2022 | record over expected between 0.67 and 1.5 |
| C1 a real work pays | 11 avalanche projects of the fact sheets that are found in the map of the paths and are not mostly torrent works or forest | share within 64 to 94 % |
| C2 | mapped paths on the lines, with works against without | pays more often with works |
| B5 no work | the game | as on main, draw by draw |

The bounds of C1 are the 95 % range of 24 of 29 real avalanche assessments with a gain (report 94, table 13), not a free choice; that report still counted the gain in value of building land (13 % of the benefit), which the guideline of 2005 leaves out. The factors of the years in A4 and A5 come from the stretches of both halves, as section 23 writes; section 24 had taken the fit half alone.

**Avalanches and torrents get separate verdicts. A verdict passes only if every rule named for it passes in every region; works of the player need the verdict for avalanches, A4, A5, C1 and C2.** Each test runs once after the freeze. Two limits stand in any case: an event of the cadastre near a line is a hit, not a closure, and the only Austrian closure record known showed no relation to the cadastre; and the outlines of the paths are
those of 2026, so a path may have been mapped because of a later event.

**Combinations looked at before this text:** Austria 24 with fixed lengths, 20 with chains and radii, 72 with priors, start years and half-lives, 72 with the width of the path zone; Norway 22, then 8 and a bound with 16; South Tyrol 3, then 4; British Columbia 6 splits and 2 forms. The chosen Austrian form is not the best of them (0.62 at gaps of 1,000 m); it was taken because its stretches (median 0.85 km) have the
size of a work.

### Freeze, before any test outcome

No rule, limit or form of the model was changed after the protocol.

| Frozen | Value | From |
|---|---|---|
| Austria, avalanches: events a stretch since 1850, shape | 4.06, 0.114 | 568 events to 2004 on 48 of 140 stretches |
| Austria, torrents: the same | 0.58, 0.096 | 400 events to 2004 on 118 of 693 stretches |
| Norway: level, exponent of the expert value, shape (logarithms for the first and last) | 2.50, 0.66, 0.37 | 8,447 slides 1990 to 2012 on 2,705 sections |
| British Columbia 2006 to 2018: shape, rate, `stay` | 0.113, 0.403, 0.82 | fit half |
| British Columbia 2019 to 2025: the same | 0.098, 0.423, 1.0 | fit half; there A4 is 1.26, just outside its limit |

Checksums (`data/logs/transport-works-4/`, first 16 digits): `model.py` 823adaacc051691f, `austria.py` 289e8e67c73125ec, `dev3.py` e16d3d81f4b1aece, `dev5.py` da2b9243c7ddb474, `austria5.py` 77a2b7cd4ac18ca8, `norway4.py` 84086a011fb78606, `norway4chain.py` 88060ffe3961ea17, `norway5.py` 895257e05cd259db, `southtyrol4.py` 3d8645354aa3dbae,
`southtyrol5.py` 7e17f8bc1cb7f6f3, `bc5.py` de6705d09936e505, `houses.py` 5afc27ebed540287, `pay5.py` 6ca3d301bc03e156, `frozen_f.txt` a6b657a8a7cb4003, `frozen_projects.csv` 396ec980222a1235, `frozen.txt` 835b1c3b5ab9df3f.

### Result: failed, nothing is built in the game

Each test was run once on 2026-12-28 after the freeze (commit 6e0d2a0a); validation 2026-12-28-03.

| Rule | Limit | Outcome seen before? | Result | |
|---|---|---|---|---|
| B2 avalanches, Austria 2005 to 2026, 140 stretches and 3 places outside | at least 0.5 | unseen | 0.30 (0.42 without the places outside) | **failed** |
| B3 the same | at most 0.33 | unseen | 0.48 | **failed** |
| B4 the same | at least 5 | unseen | 24 places, 44 events | passed |
| B2 avalanches, Norway 2014 to 2026, 2,705 sections and 1,717 places outside | at least 0.5 | unseen | -0.34 (0.40 without the places outside) | **failed** |
| B3 the same | at most 0.33 | unseen | 0.39 | **failed** |
| B4 the same | at least 5 | unseen | 2,487 places | passed |
| B2 torrents, Austria 2005 to 2026, 693 stretches | at least 0.5 | unseen | 0.22 (0.37 without the places outside) | **failed** |
| B3 the same | at most 0.33 | unseen | 0.34 | **failed** |
| B4 the same | at least 5 | unseen | 179 places, 555 events | passed |
| B2 torrents, South Tyrol 2013 to 2025, 997 stretches | at least 0.5 | unseen | 0.12 (0.26) | **failed** |
| B3 the same | at most 0.33 | unseen | 0.59 | **failed** |
| B4 the same | at least 5 | unseen | 229 places | passed |
| A4 nothing built, British Columbia, messages 2006 to 2018; 2019 to 2025 | 0.8 to 1.25 | **seen** | 1.24; 0.89 | passed |
| A5 worst tenth, the same | 0.67 to 1.5 | **seen** | 1.49 (347 closures, model 233); 1.10 (167, 152) | passed |
| C1 a real work pays, 11 projects | 64 to 94 % | ratios unseen | 9 % (one of 11), median ratio of gain to cost 0.30 | **failed** |
| C2 more often with works than without | more | unseen | 81 % of 21 paths against 63 % of 30 | passed, but see below |
| B5 no work | as on main | | no code of the game is changed | passed |

South Tyrol had been run with two priors, an equal one and one by length; the table shows the equal one, and the other (0.18 and 0.57) fails too. In Norway the table shows the prior by the expert value, as fixed; the equal one gives -0.35 and 0.42.

**Verdicts: avalanches failed, torrents failed, value failed. A4 and A5 hold on the cleaned record**, both near their limit in the older messages, and on outcomes that were seen, so they are no new evidence. The fault of section 24 did come, at least in part, from mixing two message forms.

After the test, to understand it (nothing here is evidence for a rule):

- **The Austrian cadastre is not an even record of avalanches at a place.** 31 of the 44 later avalanche events fell on the 48 stretches with an earlier one, but on only 15 of these. The worst tenth held 82 % of the events before and 49 % after; the stretch with the most events (84) had none. Who reports changes: avalanche events in Vorarlberg fell from 830 (1980 to 2004) to 216
  (2005 to 2026), in Upper Austria they rose from 22 to 206, and single years hold 1 event or 410. The exposure from this register is partly the zeal of its reporters.
- **Little can be asked of 44 events.** Perfect knowledge of the rates would give a rank correlation of about 0.56 for avalanches, near the limit of 0.5; for torrents about 0.70, so there the failure is not for lack of events. Longer stretches (gaps to 1,000 m) give 0.31 and 0.27 and meet B3 (0.28 and 0.25), an event only within 100 m gives 0.01 and -0.03. The development figure of 0.57 did not carry over to the next
  period.
- **In Norway almost half of the later slides (2,375 of 5,158) fell outside every known section.** Where people list sections, small slides come elsewhere as well. Inside the known sections the correlation is 0.40, as in the development.
- **What the place needs is a log of closures kept by one office.** In British Columbia, where the road service writes down each closure, the same model reaches 0.71 (2006 to 2018) and 0.46 (2019 to 2025) in the test half, with false places of 0.28 and 0.32. The second is still below 0.5, and all these years were seen, so this is a hint and no proof that the method works on such a log. On event registers it does not.
- **C2 says nothing.** The paths pay only through the relative exposure of a few stretches with dozens of old events. With the same exposure everywhere no path pays in either group (0 of 21, 0 of 30).
- **C1 is not saved by the houses.** Only the Kaltenbachgraben avalanche pays (28 houses, 2.1 million EUR; ratio 1.46). The others protect 0 to 22 houses for 2.3 to 8.0 million EUR at prices of 2012. With the highest factors of the guideline (2.0 and 1.3) it is still one of 11. Three parts of the gap can be named and were not separated: the assessments behind the 83 % are from 1989 to 2003 and counted building land; hotels
  and lost overnight stays are a quarter of the benefit there and are only in the mean value of a building here; and the projects of the fact sheets may be larger than the average. No fact sheet publishes its ratio.

### What would decide it

1. **The closure log of a state road department** (Vorarlberg since 2005, Tyrol), with road, km, date and cause. Only the owner can ask. The test on it is ready: exposure from the first half of the years, B2, B3, A4 and A5 on the second.
2. **The benefit-cost sheets of about 20 projects of the control service**, with houses, hotels, cost and ratio, to see which entry carries the gain. Only the owner can ask.
3. **Unseen evidence left:** Norwegian closures by rock and ice; protection works in South Tyrol; British Columbia from the yearly file of 2026, once the ministry publishes it; Swiss cantonal registers. Now spent: the Austrian cadastre to 2026 near the lines, Norwegian slides of snow and debris without a closure, the hydraulic register of South Tyrol on roads.

**Decision.** No switch, no building action, no text, no table in the package. The closures of the game are those of main.

## 26. Renewal works on the lines in use (fifth try, another question, protocol)

Written on 2026-12-28, before any number of the model was fixed and before any record named "unseen" below was read. Order of the owner: work on every failed model until it is good enough for the game.

**This is another question than sections 22 to 25.** Those asked where galleries and dams stand, what they prevent and whether they pay. That question stays failed: what it needs is at the end of section 25. This section asks what a player sees of works on roads and railways in an ordinary year: *they appear in the right regions, in the right order of size and cost, and the right body pays.* Passing the rules below does not pass the older ones.

### Why the older rules failed: how often would a true law pass?

Dry run with 2,000 to 20,000 drawn records of the size of the real ones, each drawn from the law that is then tested.

| Old rule | a true law passes | verdict |
|---|---|---|
| B2, rank correlation 0.5, avalanches of Austria | 83 % (10 % when places outside the model are counted) | the rule was weak, and with places outside it could not be passed |
| B2, Norway | 100 % (0 % with the 1,717 places outside) | the same |
| B2, torrents of Austria and South Tyrol | 99 to 100 % | fair: the law of the place was wrong |
| B3, at most a third on empty places | 87 % (Austria, avalanches), 100 % (torrents); 37 % when the law comes from a record as thin as that of South Tyrol | mixed |
| A4, 0.8 to 1.25 | 73 % with 20 expected closures, 89 % with 50, 98 % with 100 | weak in section 23 only |
| A5, worst tenth | 100 % | fair |
| A6, days within a factor of 2 | about 77 % with 20 closures | weak |
| C1, 64 to 94 % of 11 projects | 77 % | fair: one of 11 has a chance of 2 in 10 million under the rule |
| C2, more often with works than without | 92 %; without any difference still 49 % | nearly no evidence |

So four causes: (1) *structure*: the pay rule valued the road alone, but the projects protect houses; (2) *target record*: event registers are kept unevenly, so an early half does not foretell a late half; (3) *criterion*: places outside the model made two rules impossible; (4) *question*: no open record says where works are done, so exposure to hazards had to stand in for it, and most money for works does not follow hazards but the length of lines in use. Such a record exists now.

### The records

| Record | Coverage | Licence | Use |
|---|---|---|---|
| Core data of procurement (law BVergG 2018) of ASFINAG and ÖBB, provia.at and einkauf.oebb.at, through data.gv.at | every contract from 50,000 EUR since March 2019: title with road or place, value, dates; an index of 21,127 and 40,372 records | CC BY 4.0 | contracts concluded 2019 to 2021 open, **2022 to 2026 unseen** |
| The same from the platform vemap | the road departments of Lower Austria | CC BY 4.0 | the same split |
| Parliamentary answer 3264/AB XXV. GP, annex 2 | 182 works of ASFINAG above 0.5 MEUR on roads in use, 2012 to 2014, with km, state and cost | official work, free (copyright act, section 7) | open |
| TED, award notices of Austria: tables 2006 to 2023 and the search interface from 2024 | works above the threshold of the EU by every buyer | reuse free, CC BY 4.0 | to 2015 open, **2016 to 2026 unseen** |
| GIP, routing export | length, number, class, state and maintainer of every road and railway | CC BY 4.0 | input |
| Construction cost index, road | 2016 to 2026 | CC BY 4.0, Statistics Austria | prices |

Of ASFINAG and the railway only a part of the records is fetched (half, and for the railway a quarter from 2020 on), chosen by the hash of the record number. The raw records name contact persons and are not in the repository.

Looked at and not used: Autobahn GmbH (present state only, no cost, no archive), SBB (no set on works; its interface is closed to robots), ÖBB framework plan (new lines, not works on lines in use), offenerhaushalt.at (terms for robots unclear), Tyrol's permits for road works (no cost). Refused: `ogd.ankoe.at`, which holds the core data of most states (robots.txt excludes this kind of client).

### What had been seen when this was written

The open records above, including first comparisons of laws for the place on them: a rate per km gives an overlap of 0.76 (list) and 0.72 (contracts) by motorway and 0.92 by state on the railway; traffic, climb and tunnels add nothing that holds in both open records. So the law of the place below is a choice made on open data. Also seen: maintenance spending of ASFINAG and all states (2024), and one TED notice of the railway of 2024. Of the unseen records only the number of rows and of filled fields is known.

### The model

1. **Who**: the body follows from the line. Motorway or expressway: ASFINAG. Railway: ÖBB-Infrastruktur. State road (B or L): the state in which it lies.
2. **Where and how many**: contracts for works on lines in use come at a constant rate per km of the body's lines (Poisson).
3. **How large**: a lognormal distribution above a least value, one for each body, in prices of 2024.
4. **How long**: days from the contract to its end, a lognormal distribution for motorways and railways.

A contract counts when it is for works (not services or goods), is no change of an older one, reaches 0.75 MEUR (state roads 0.075) in prices of 2024, and is no new line, building, power plant or yard by a fixed list of words. The motorways S7 and A26 and the S10 are left out of the place, because they were being built or extended.

### Rules

All on unseen records. "Overlap" is one minus half the sum of the absolute differences of the two sets of shares.

| Rule | limit | a true law passes | a false law passes |
|---|---|---|---|
| P1 motorway contracts by road (about 30 roads), record against km | overlap at least 0.65 | 100 %; as uneven as the open records: see the freeze | roads interchanged or all alike: below 5 % |
| P2 the same | km explains the record better (deviance) than all roads alike | 100 % | all alike: 0 % |
| P3 railway contracts by state (9) | overlap at least 0.80 | above 95 % | states interchanged or all alike: below 5 % |
| N1 contracts a year, 2022 to 2025, motorway and railway | model over record between 0.67 and 1.5 | above 95 % | three times or a third: 0 % |
| S1 size, each of the three bodies | 25, 50 and 75 % points each within a factor of 1.6, 90 % point within 2 | 90 to 99 % | three times dearer: 0 % |
| S2 order of size | median of the state roads below a quarter of the other two | 100 % | |
| S3 money a year, 2022 to 2025, motorway and railway | within a factor of 2 | above 95 % | |
| D1 days, motorway and railway | median within a factor of 1.6 | 100 % | |
| W1 who pays: TED, titles with a number of a road, or railway works that are no tram or underground | the buyer is the body of the model in at least 80 %, in all together and for each of motorway, state road and railway with 10 notices or more | 98 % with 50 notices and 93 % with 10 at a true share of 90 % | at a share of 60 %: below 1 % with 50 |
| W2 power | at least 50 notices in W1 | | |

Rules that cannot be made: the place within a state (the departments of Lower Austria publish very unevenly on the open platform), days on state roads (no field), the effect on traffic (no open record of speeds at works). The effect will be a rule of ASFINAG and is said to be untested.

**Pass:** all rules. Then the works are built into the game behind a switch, default on. **Fail:** nothing changes in the game.

**Freeze.** Numbers from the open records only; constants, scripts' checksums and the dry run of all rules go into a commit before an unseen record is read. The test runs once. No rule changes after this commit.

### Freeze, before any unseen record

Frozen on 2026-12-28 on 335 contracts of ASFINAG and ÖBB and 88 of the road departments of Lower Austria, concluded 2019 to 2021.

| Body | contracts a year | a year and km | size: exp of the mean of the logarithm, spread, least value | days, median |
|---|---|---|---|---|
| ASFINAG, 2,232 km without the three roads under construction | 131 | 0.0587 | 0.192 MEUR, 2.19, 0.75 MEUR | 269 |
| ÖBB-Infrastruktur, 4,627 km | 148 | 0.0320 | 0.029 MEUR, 2.34, 0.75 MEUR | 227 |
| state roads (Lower Austria) | not tested: published unevenly | | 0.021 MEUR, 1.75, 0.075 MEUR | no field |

The distributions are cut at their least value, so the medians of the contracts are 2.2, 1.7 and 0.17 MEUR. The fits are lognormal tails; the first number has no meaning of its own.

On the open years themselves the rules give: P1 0.75, P3 0.86, S1 within 0.8 to 1.5, S2 0.08 and 0.12.

Dry run of all rules together but W1, 600 drawn records each:

| Drawn from | passes all | rules that stop it |
|---|---|---|
| the law | 85 % | S1 for the state roads (10 %) |
| the law, roads as uneven as in the open record (gamma factor with shape 2.7) | 78 % | the same and P1 (5 %) |
| places interchanged; all places alike | 0 %; 0 % | P1, P2, P3 |
| three times dearer; a third or three times the contracts | 0 %; 0 %; 0 % | S1, S3; N1, S3 |

**W1 made exact on the open tables of TED (2006 to 2015).** These tables mostly have no title, so works of trams and undergrounds are told by the buyer: the city transport companies of Vienna, Linz, Graz and Innsbruck are left out, as the rule says. New lines are left out by the list of words of the model. On the open years 90 % of 174 notices have the right buyer (motorway 7 of 10, railway 91 %, state roads 7 of 7). The wrong ones: the city of Vienna at the A23, the railway company of Lower Austria, two regional railways. A regional railway counts as wrong.

Checksums (SHA-256, first 12 digits; scripts in the working copy, `data/logs/transport-works-5/frozen5/`): `net.py` daba6e8d2b8d, `kd.py` f51a53b7db4f, `place.py` 3ac269670e00, `records5.py` 11182fa6ac14, `law5.py` 22488d49996c, `fit5.py` 91a6354bc442, `payer5.py` 2d7117a65612, `test5.py` 1218937d5de5, `ted_api.py` 76cadc99794c, `frozen5.json` f0e426fe037a.

### Result: failed, nothing is built in the game

The test ran once on 2026-12-28 on the frozen scripts (checksums verified), on contracts concluded 2022 to 2026: 299 of ASFINAG, 185 of ÖBB, 319 of the road departments of Lower Austria, and on 653 TED notices of 2016 to 2026.

| Rule | limit | result | |
|---|---|---|---|
| P1 motorway contracts by road, 229 with a road | at least 0.65 | 0.75 | passed |
| P2 km against all roads alike, deviance | smaller | 96 against 276 | passed |
| P3 railway contracts by state, 139 with a place | at least 0.80 | 0.793 | **failed** |
| N1 contracts a year, model over record, ASFINAG; ÖBB | 0.67 to 1.5 | 1.08; 1.01 | passed |
| S1 ASFINAG, model over record at 25, 50, 75 and 90 % | within 1.6; 90 % within 2 | 1.03, 1.02, 0.81, 0.61 | passed |
| S1 ÖBB | the same | 1.07, 1.01, 0.88, 0.74 | passed |
| S1 state roads of Lower Austria | the same | 0.99, 1.07, 1.39, 1.71 | passed |
| S2 median of the state roads over ASFINAG; ÖBB | below 0.25 | 0.07; 0.09 | passed |
| S3 money a year, model over record, ASFINAG; ÖBB | within 2 | 0.72; 0.79 | passed |
| D1 median days, ASFINAG; ÖBB | within 1.6 | 0.77; 0.71 | passed |
| W1 right buyer, all 653 notices | at least 80 % | 79.2 % | **failed** |
| W1 motorway, 274 | at least 80 % | 98 % | passed |
| W1 railway, 348; state road, 31 | at least 80 % each | 66 %; 58 % | **failed** |
| W2 notices | at least 50 | 653 | passed |

**Verdict: failed.** The rule was "all rules". P3 misses by 0.007 and W1 by 0.8 points in the sum, and neither is rounded or argued away. No switch, no table, no text and no code of the game changes.

The game core and the windows had been drafted while the records were still loading, with the switch off. The draft was removed after the test. It stays in the history of the branch (commit f02a60f8) and was never played in a campaign.

### Why it failed (seen after the test; explains, judges nothing)

- **Railway works do not follow the km alone.** This is no bad luck: with 139 contracts a true law falls below 0.80 in 0.01 % of the draws. Lower Austria has 50 contracts where km give 38; Styria has 16 instead of 27 and Carinthia 4 instead of 17. The open years had 0.86 to 0.92. New lines were left out, but the network of the south was itself rebuilt in these years; that this is the reason is a guess.
- **The payer rule for railways counted lines that are not of ÖBB.** 117 of 348 notices have another buyer, nearly all of them regional or city railways (a few are trolleybus lines). 64 are of Salzburg AG, mostly repeated calls from one framework contract. With each titled procedure of a buyer counted once, 83 % of 270 are right. ÖBB pays for the main railways; the class "railway" of the test was wider than that. The open tables showed the regional railways too, and repeated calls should have been foreseen in the protocol.
- **The payer rule for state roads found few state roads.** Of 13 wrong notices of 31, five are a building named B15 at a technology park, seven are contracts let by ÖBB, mostly level crossings and underpasses and two of them together with the state, and one is a city bridge. The word search fails here; the test says little about who pays for a state road.
- **Large contracts are underestimated.** At the 90 % point the law gives 0.61 (ASFINAG) and 0.74 (ÖBB) of the record, and so 0.72 and 0.79 of the money. Within the limits, but on one side.

### What holds, and what would decide it

Number, size, order of size, days and the place of the motorway works held on unseen years. The effect on the traffic was never testable. **This does not reopen the older question:** galleries, dams and second routes against closures (sections 22 to 25) stay failed.

1. **Unread records, no action of the owner needed:** half of the core data of ASFINAG and three quarters of those of ÖBB for 2022 to 2026 were not fetched (the split is by a hash of the record). They are of the same years, so a sixth try on them is a second attempt on the same period and must say so. It needs a railway law with more than km. Traffic, climb and tunnels added nothing on the open years.
2. **A payer test by line instead of by words:** the class "railway" limited to lines of ÖBB by the GIP, calls from one framework counted once, state roads by the road register. The TED notices to 2026 are spent; new ones come from 2027.
3. **Core data of the road departments of the states** on ogd.ankoe.at, listed under CC BY 4.0 on data.gv.at. The robots file refuses automatic access, so the owner would have to download them by hand or ask for a copy. They give state roads outside Lower Austria: place, size and payer.
4. **Renewal programme of ÖBB-Infrastruktur by line and year**, and **speeds or lost time at motorway works** from ASFINAG. Only the owner can ask. Without the second the effect on the freight stays a judgement.

### Deviations from the protocol and the plan

- The sentence on medians in the freeze was wrong (1.8 and 1.2 MEUR) and was corrected to 2.2, 1.7 and 0.17 before the test. No constant and no rule changed.
- Laws of the place and trial fits of the size on open records were made before the protocol was committed, for its dry run of the power.
- The records of 2019, and of ÖBB in 2020, hold a few more rows than the hash split allows, because the first download was restarted. Counts use the split; place and size use all rows.

## 27. Renewal works by part (sixth try, protocol)

Written on 2026-12-28 after the result of section 26, before any fit and before any record named "unseen" below was opened. The question is that of section 26. New are the unseen records, a judgement by part, a payer test by line and family, and a railway law with more than km. The limits of section 26 are kept.

**This is a second attempt on the same years.** The unread records are other contracts of the period 2022 to 2026 whose first part is known. Two things are done about it: number, size and days are fitted on contracts concluded 2019 to 2021 only, so their test stays one forward in time; and the railway law must beat the law that failed (P4), because P3 alone would let that law pass as well (see the power). What a random half cannot show is whether the *place* law holds in years after 2026.

### Parts

Motorways, railways and state roads are judged separately. A part that meets **all** of its criteria goes into the game behind a switch, default on. A part that misses one stays out. No criterion is changed after the commit of this section.

**State roads are left out before the start.** The only open record without a manual download is that of Lower Austria on the platform vemap (no other state's road department publishes there), and all of it was read in section 26. The core data of the other states are on `ogd.ankoe.at`, which excludes robots; the owner would have to fetch them.

### The records and how they are divided

| Record | Development | Unseen |
|---|---|---|
| Core data of ASFINAG, index of 21,127 records | 2022 to 2026: the 7,595 read; 2019 to 2021: all, also the part not read yet | **7,407 records of 2022 to 2026** |
| Core data of ÖBB, index of 40,372 | 2022 to 2026: the 6,869 read; 2019 to 2021: all | **21,044 records of 2022 to 2026** |
| TED, calls for tender for Austrian road, rail and engineering works (types 4522, 45233 and 45234 of the vocabulary), 2023 to 2026 | award notices of the same query, read in section 26 | **the calls whose procedure has no award notice among those read: 309 procedures by number, 1,022 calls in all.** Calls were never opened; only their number and procedure number were asked for |

The split was made by the download script of section 26: a record was read when the SHA-1 of its record number divides by two (ASFINAG) or four (ÖBB). The number is a random identifier (UUID) given by the platform. A few records of 2019 and of ÖBB in 2020 were read outside this rule; none of 2022 or later was. On records read already, those with remainder 0 were compared with those with remainder 2:

| | ASFINAG, 851 and 857 works | ÖBB 2019, 139 and 113 |
|---|---|---|
| size (rank test) | p = 0.22 | 0.67 |
| days | 0.86 | 0.17 |
| year of the contract | 0.08 | 0.51 |
| road or state | 0.71 | 0.30 |

So the split does not depend on the outcome. A contract with records in both parts would leak: that is 0.2 % (ASFINAG) and 2.7 % (ÖBB) of the contracts. An unseen contract that shares value and date, reference number or title with a read record is dropped.

### The model

1. **Motorways, place:** a constant rate per km, unchanged.
2. **Railways, place:** one of these laws, all with inputs that are published and none with a number for a state. Their free numbers are fitted on the development places (all years). The one with the smallest deviance on years left out in turn is taken; of two within 2 units the simpler. If none beats km there, the railway part ends without a test.
   - R1: km, with a weight for lines of low rank and sidings against high rank (class in the GIP).
   - R2: km times the trains a year to a power (train traffic by segment 2020, Eurostat, CC BY 4.0); lines without a figure get the 10 % point of the segments.
   - R3: R2 with a weight of its own for the lines without a figure.
   - Not possible: age or last renewal (no open source found), bridges and tunnels of railways (the GIP marks 82 and 8 km only).
3. **Number, size, days, both parts:** as in section 26, fitted on contracts concluded 2019 to 2021 with all their records; the number from 2020 and 2021.
4. **Payer:** the owner of the line. Motorways and expressways: ASFINAG. Railways: ÖBB-Infrastruktur, but a regional railway its own company, by a fixed list of names of lines.

### Rules

| Rule | Part | limit | a true law passes | a false one |
|---|---|---|---|---|
| P1 contracts by road, record against law, overlap | motorway | at least 0.65 | 95 % (roads as uneven as before) | alike or interchanged: below 5 % |
| P2 law against all roads alike, deviance | motorway | smaller | 99 % | |
| P3 contracts by state, overlap | railway | at least 0.80 | 100 %; 96 % when single states are off by a factor of about 1.3 | alike 0 %, interchanged 3 %; **km alone 100 %** |
| P4 law against km alone, deviance (new) | railway | smaller | 99 %; 96 % as above | km: cannot pass |
| N1 contracts a year 2022 to 2025 | each | model over record 0.67 to 1.5, on the contracts not read: four times the number of the model less the read ones, over the unread ones | above 95 % | a third, three times: 0 % |
| S1 size | each | 25, 50, 75 % points within 1.6, 90 % within 2 | 95 %; 98 % | three times dearer: 0 % |
| S2 median of the state roads (Lower Austria, read) over that of the part | each | below 0.25 | 100 % | |
| S3 money a year | each | within a factor of 2 | 99 % | |
| D1 days, median | each | within a factor of 1.6 | 100 % | |
| W1 right payer, families | each | at least 80 %, with 20 families or more | 96 % with 20 and 99 % with 40 families at a true share of 90 % | at a true share of 60 %: 5 % and 1 % |

All powers from read records. With all rules of a part together a true law passes in about 85 to 90 %. P3 no longer tells the failed law from a better one on the larger record; P4 does.

**The payer rule** (script `payer6.py`, SHA-256 a270455aedf0, written on award notices already read):

- The line comes from title and description. The name of the buyer is not used for it.
- A family counts once: one procedure number, or the same buyer and title without digits.
- Notices whose title names a building, its equipment, or pipes and cables of others are left out by a fixed list of words.
- Motorway: road or engineering works with the number of an existing A or S road in the title. Railway: track works that are no tram, underground, cable car or trolleybus, and whose text names a line, a station or a municipality. A regional line named in the text belongs to its own company. Track works without any place are left out and counted.
- On the read award notices, which shaped the rule: motorway 77 of 77 families, railway 89 of 91.

**Freeze.** Laws, numbers and checksums go into a commit before an unseen record is opened. One test. The unseen records are downloaded into a sealed folder; until the freeze only their number is looked at.

### Freeze, before any unseen record

Frozen on 2026-12-28. The rest of the records of 2019 to 2021 was loaded after the protocol (3,071 of ASFINAG, 8,266 of ÖBB) and belongs to the development set.

**Railway law**, fitted on 469 development contracts with a place, 2019 to 2026:

| Law | free numbers | deviance, each year left out in turn | all years | overlap |
|---|---|---|---|---|
| km | | 134.6 | 45.0 | 0.881 |
| R1 class of the line | low rank and sidings weigh 0.02 (at the bound) | 112.4 | 22.9 | 0.930 |
| R2 trains a year | power 1.08 | 109.3 | 18.5 | 0.939 |
| **R3 trains, lines without a figure apart** | power 0.94, weight 0.02 of a line with 50,000 trains (at the bound) | **105.7** | 14.8 | 0.947 |

R3 is taken by the rule. In words: contracts from 0.75 MEUR come nearly in proportion to the train kilometres, and hardly any on branch lines without published traffic. Shares by state: Burgenland 2.4, Carinthia 7.1, Lower Austria 28.6, Upper Austria 14.4, Salzburg 7.6, Styria 16.2, Tyrol 12.1, Vorarlberg 3.2, Vienna 8.4 %. Traffic: 97 segments of 2020 with both directions, laid on the railway of the GIP by the shortest way between the stations.

**Numbers**, contracts concluded 2019 to 2021:

| Body | contracts | a year | mean and spread of the logarithm (EUR), least 0.75 MEUR | median of the law | days, median |
|---|---|---|---|---|---|
| ASFINAG | 354 | 122.5 | 12.435, 2.119 | 2.23 MEUR | 276 |
| ÖBB-Infrastruktur | 438 | 159.0 | 9.192, 2.513 | 1.62 MEUR | 231 |

Contracts of 2021 whose record was last changed in 2022 or later lie in the half or quarter that was read and count twice or four times. State roads for S2: median 0.161 MEUR. The large contracts of the read part of 2022 to 2026 are underestimated (90 % point 0.61 and 0.68 of the record), as in section 26; this is known and stays, because the numbers are fitted on 2019 to 2021 only.

The test script was tried on the parts read in section 26, whose results are known; it runs once on the unseen ones.

Checksums (SHA-256, first 12 digits; scripts in the working copy, `data/logs/transport-works-6/frozen6/`): `fit6.py` 32aaf5aa46f6, `test6.py` 439fcebbbec2, `payer6.py` a270455aedf0, `kd.py` 696dfdb2de49, `place.py` 3ac269670e00, `records5.py` 11182fa6ac14, `net.py` daba6e8d2b8d, `law5.py` 22488d49996c, `seg.py` 550bfff3fbff, `seg0.py` c634b518345c, `calls.py` 9c48f9d5befd, `families_lib.py` db29bb40fe56, `segments.csv` cf55fb9a908d, `awards_dev.jsonl` 7ced2372cce2, `frozen6.json` 568f8f468f9c.

### Result: both parts miss one rule, nothing is built in the game

The test ran once on 2026-12-28 on the frozen scripts (checksums verified): 7,407 records of ASFINAG and 21,043 of ÖBB (one could not be loaded), and 1,022 calls for tender.

| Rule | limit | motorways | railways |
|---|---|---|---|
| unseen contracts; with a place | | 292; 242 | 624; 498 |
| P1 or P3, overlap of the places | 0.65; 0.80 | 0.739, passed | 0.872, passed |
| P2 or P4, deviance of the law against the simpler one | smaller | 89 against 290, passed | 54 against 92, passed |
| N1 contracts a year, model over record | 0.67 to 1.5 | 0.96, passed | 0.89, passed |
| S1 size at 25, 50, 75 and 90 % | within 1.6; 90 % within 2 | 0.99, 0.93, 0.64, 0.60, passed | 1.04, 0.95, 0.83, 0.70, passed |
| S2 state roads over the part | below 0.25 | 0.067, passed | 0.094, passed |
| S3 money a year, model over record | 0.5 to 2 | 0.67, passed | 0.387, **failed** |
| D1 days, median | within 1.6 | 0.75, passed | 0.71, passed |
| W1 right payer | at least 80 % of at least 20 families | 14 of 14, but 14 families only: **failed** | 26 of 29 (90 %), passed |
| **Part** | all rules | **failed**, 7 of 8 | **failed**, 7 of 8 |

**Verdict: failed, both parts.** State roads had been left out before. No switch, no table, no text and no code of the game changes. The draft with a table for each kind of line was removed after the test; it stays in the history of the branch (commit 2ae4c0c7) and was never played.

### Why (seen after the test; explains, judges nothing)

- **Railways, money.** One contract decides it: a framework for digital interlockings (2026) with 2,414 MEUR, 40 % of the money of all 654 unread contracts. The law stops at 150 MEUR. With the record cut there as well the ratio would be about 0.63. The power stated for S3 (99 %) was wrong: it was drawn from read records, which hold no such contract. A sum with so heavy a tail needs a rule that says beforehand what a framework over many years counts for.
- **Railways, place.** The law by train kilometres holds: 0.872, and clearly better than km. On this larger record km alone would have reached 0.84, so the narrow failure of section 26 (0.793 on 139 contracts) was in part a matter of that sample. The largest misses: Vorarlberg 39 contracts where the law gives 16, Styria 55 for 81, Tyrol 38 for 60.
- **Motorways, payer.** All 14 families have the right buyer, but the rule asked for 20. Of the 1,022 calls 133 carry no title in the search interface, 132 of them from 2023, before the new form of notice. The number of usable families was therefore overestimated in the protocol.
- **Both, large contracts.** The 90 % point is again underestimated (0.60 and 0.70): fits on 2019 to 2021 miss the large tunnel and bridge works of later years.

### What would decide it

1. **Motorways: at least six more families of calls.** Everything else has now held on two unseen parts of the record. The titles of the 132 calls of 2023, and the 735 calls of 2017 to 2022, stand in the notices themselves on ted.europa.eu, not in the search interface. They are open and were not looked at. Only calls whose award notice was not read in section 26 are unseen, and how many of them that leaves is not known. A test of W1 alone on them needs a protocol of its own, written first. That would be a decision of the owner: whether a part may pass its rules in two steps.
2. **Railways: new records.** The core data to 2026 are now read in full, and no unseen part is left before 2027. A next protocol has to fix how frameworks over several years count in S3.
3. **State roads:** the core data of the states on ogd.ankoe.at, by hand (robots.txt excludes robots).
4. **Effect on traffic:** speeds or lost time at works, from ASFINAG and ÖBB. Not tested in any round.

## 28. Motorway works: the payer rule on older calls (seventh try, second step: too few families, not run)

Written on 2026-12-28, before any request for an older call and before the pages of ted.europa.eu were searched for them.

### What is tested, and what a pass means

**One rule only: W1 for motorways.** In section 27 the motorway part met seven of eight rules. The eighth, the payer, was missed on the number of cases (14 families of 20 required, all 14 with the right buyer), not on a wrong buyer. The coordinator of the project decided that the part may pass in two steps.

- The motorway law of section 27 (commit 97e10d70: `frozen6.json`, km law of the place) is unchanged. Nothing is fitted here.
- A pass here, together with the seven rules of section 27, puts motorway works into the game. A miss, or too few families, changes nothing.
- **The weakness of two steps.** The other seven rules are not tested again; their passes stand as they are. This rule gets a second chance because the first looked promising, and a part with two chances passes more often than one with one: a payer rule that is right in only 70 % of the cases would pass here with 16 to 24 %. The 14 families of section 27 are not added to the count; the new families must reach the limit alone. The older calls are of 2016 to 2023 and tell of the payer in those years.
- **The rule is also close to law.** ASFINAG keeps the motorways by statute. The test shows that notices naming a motorway are let by it, not that the money flows as in the model.

### The families

- **Population:** calls for tender of Austrian buyers with the vocabulary numbers of section 27 (4522, 45233, 45234), published from 1 January 2016 to 31 December 2023, in any form of call for competition. All of them are taken; no sample.
- **Title, description, vocabulary and buyer** come from the notice itself on ted.europa.eu, because the search interface has no title for older forms.
- **A family** is defined as in section 27: one procedure number, or the same buyer and the same title without digits. Older notices have no procedure number; there a call and the notices that refer to it by its number in the Official Journal are one family.
- **Judged** by the frozen script of section 27 (`payer6.py`, SHA-256 a270455aedf0), motorway branch: road or engineering works, the number of an existing A or S road in the title, no building, pipe or cable by the list of words. The buyer is not used to find the line.

### Unseen

A family is unseen when no notice of it was read in any round. It is dropped when one of these holds:

1. an award notice read in sections 26 and 27 (4,872 of 2006 to 2023 in the tables, 901 of 2023 to 2026 from the interface) refers to the call by its number in the Official Journal, or the call is named in the table of the Commission as the origin of such an award;
2. buyer and title without digits are those of a notice read;
3. the call was among the 1,022 of section 27 **and** had a title there. The calls of 2023 that came without a title were counted, but neither title nor buyer was seen; they may take part.

The order is fixed: first the calls are stored without being shown, then the families are made and the read ones dropped, then **only the number** of motorway families is printed, then the test runs or does not.

**One overlap cannot be removed.** The core data of ASFINAG from March 2019 on were read for size, number and place. A contract from a call of these years can stand there. Dropping such families would remove right buyers only, because those records come from the platform of ASFINAG itself, so it would distort the test. They are kept, and their number is reported. The buyers of these calls were not looked at.

### Rule and power

At least **20 families**, and the buyer is ASFINAG in at least **80 %**.

| Families | needed | passes when the true share is 95 % | 90 % | 85 % | 70 % | 60 % |
|---|---|---|---|---|---|---|
| 20 | 16 | 99.7 % | 96 % | 83 % | 24 % | 5 % |
| 30 | 24 | 99.9 % | 97 % | 85 % | 16 % | 2 % |
| 40 | 32 | 100 % | 99 % | 87 % | 11 % | 1 % |

**Expected number: about 25, between 10 and 45.** The interface counts about 870 calls of 2017 to 2023. In section 27 about half of the families had no award among those read, and 6 % of the unseen families with a title were motorway works. So it is possible that fewer than 20 exist. **Then the test is not run,** no share is computed, and the part waits for calls of 2027. The number is not lowered.

The test runs once.

### For a later round: how contracts over several years count on the railway

Railways and state roads are not tested now. The core data to 2026 are spent for the railway; a new round needs contracts of 2027. Its money rule (S3) shall read, fixed here on contracts already read:

1. A framework or other contract over several years is **one contract** in the year of its conclusion, for the number (N1) and the size (S1).
2. For the money a year its value is **spread evenly from conclusion to end**, and only the part inside the test years counts. A contract without an end gets the median of the days of its body. The law is treated in the same way.
3. A single contract counts with **150 MEUR at most** (prices of 2024), in the record as in the law, which has that limit already. What lies above is reported beside the rule, not hidden.
4. Contracts for the whole network without a place count for number and money, not for the place.

Why: the contract that decided section 27 (2,414 MEUR) runs for 28 years, which is 85 MEUR a year. Of 1,230 ÖBB contracts with an end 93 run for more than four years. Power for one year of 160 new contracts, drawn from the 1,277 read: without point 3 a true law passes the limit of a factor of 2 in 79 % only, and one three times too dear in 12 %; with it 100 % and 1.5 %. The spreading in point 2 is not in these numbers.

What the owner would have to obtain stays as in section 27: core data of the state road departments (ogd.ankoe.at, by hand), and speeds or lost time at works from ASFINAG and ÖBB. The records of 2027 of ASFINAG and ÖBB need no action.

### Frozen before the count

Written on 2026-12-28, after the notices were stored and before any call was opened or the families were counted. Terms read first: robots.txt of ted.europa.eu allows the pages of notices, and its legal notice allows procurement notices to be reused, also commercially.

- **Stored unseen:** 930 calls (2016 three, 2017 to 2023 the rest); none missing. Only number, form and procedure number were seen. The search interface holds hardly any call of 2016, so the population begins in practice with 2017.
- **Read notices for the comparison:** 3,313 award notices of 2016 to 2026 in full text, the tables of 2006 to 2023, the 889 calls of section 27 with a title, and the Commission's table of calls of 2017 to 2023 (CC BY 4.0) with the number of the later award.
- **The parser** of the notices was developed on the read award notices only. Buyer and vocabulary agree with the Commission's table for all of the 2,555 notices in both, except eight joint procurements where the order of the buyers differs. On these read notices the frozen script finds 226 motorway families, 98.7 % with the right buyer. That is no evidence for the rule, because these notices were read before.
- **A family of several calls** is judged by its first call.
- **Checksums (SHA-256, first 12 digits):** parser `f059fd417ce3`, count `3522da5416e2`, test `0eaf446efa01`, judge `a270455aedf0`, list of calls `acb7d111a312`, table of later awards `85de9c3037aa`.

### Result: 15 families, the test is not run

The count ran once, on 2026-12-28, after the freeze (commit 2f022c34): **15 unseen motorway families, 20 required.** By the protocol the test is not run, no share is computed, and nothing changes in the game. The number is not lowered. Neither title nor buyer of these 15 families was looked at.

| Families of the 930 calls | number |
|---|---|
| all | 892 |
| dropped, an award read refers to the call | 593 |
| dropped by buyer and title only | 39 |
| dropped as a call of section 27 with a title | 31 |
| unseen | 229 |
| **motorway works among the unseen** | **15** (2017 five, 2018 two, 2019 and 2020 one each, 2021 three, 2023 three) |
| motorway works among the dropped | 130 |

- **Why fewer than expected.** The estimate of 25 assumed that half of the calls have no award among those read. In fact three quarters of the families (663 of 892) had been read.
- **The overlap with the core data of ASFINAG is not reported,** although the protocol announced it. Every match would tell the buyer of a family, and the 15 are kept unread for the next test.
- **No pooling.** The 14 families of section 27 and these 15 would be 29. The protocol excludes adding them, because the result of the 14 is known.
- **What remains.** The motorway part stands at seven of eight rules. The payer test needs at least five more unseen motorway families, from calls of 2027. The 15 stay closed until then and may count, if the protocol of that round says so before they are opened. The law of section 27 (97e10d70) stays as it is.
- **Decision of 2026-12-28.** The motorway works will be shown as class C, labelled "Untested range" and acting on nothing (`docs/design/feature-classes.md`, section 14). The payer test above would move them to class A.
