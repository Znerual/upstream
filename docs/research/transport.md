# Transport links and closures: data, literature, design

Phase 0 of the transport model (owner request of 2026-12-25: logistics by rail and road in the economic model, with
floods and debris flows that interrupt the paths). Nothing of it is in the game yet. The prototype is a set of Python
scripts in the working copy (`data/logs/transport/`, not versioned); this page holds every parameter and result.

## Summary

- Open data are enough for a corridor graph that may ship: roads and railways from the GIP (CC BY 4.0), freight from
  Eurostat (CC BY 4.0). OpenStreetMap is not needed.
- The graph has 164 links (87 in Austria, 83 of them with a path in the GIP and 4 on the Danube) and meets the pass
  tonnes only roughly: by road -20 % on the Brenner, +59 % on the Tauern, -54 % on the Wechsel and 2.6 times the record on the
  Semmering, although the transit was fitted to these same figures.
- Closures of a single link cost money and rarely stop goods: EUR 3 to 20 per tonne. In the model, 102 days without the
  Arlberg railway cost EUR 13 million.
- The proposed snow rule fires in both historic winters on the Arlberg, but far too often on motorways and in the Inn
  valley. The flood maps with their protection level miss the floods of 2005 and nearly all closures of 2013. The debris
  flow rule finds half of the closures of June 2013 that could be placed on a link.
- Routing the corridor graph takes 0.17 ms for all pairs of nodes; the main network of the GIP takes 182 ms for 60 origins.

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
railways, indirect effects larger), Koks et al. 2019, Colon et al. 2021; the publisher refused the download.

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

**(d) Code.** New cause `TRANSPORT = 8` in `shock.rs` (`CAUSES` 8 to 9, old saves filled with zero as in the step from 6 to 8), a field
`transport` in `Disturbance`. The trade table stays; its tonnes are limited per goods group as in section 5.

**(e) Views and works (later).** Map layer with load and closures, "Trade" tab with detours, page Why with the cause; galleries, raised lines and
second routes as works of the player.

**(f) Save and determinism.** The save holds the closures with their end dates; routes are computed again. All draws come from a stream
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

**Graph.** 38 Austrian nodes with freight for the 35 NUTS 3 regions (Tyrol 5 regions, Carinthia 3, Lower Austria 7, Upper Austria 5),
junctions and border points; about 135 domestic links from the GIP.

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
