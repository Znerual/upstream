# Transport links and closures: data, literature, design

Phase 0 of the transport model (owner request of 2026-12-25: logistics by rail and road in the economic model, with
floods and debris flows that interrupt the paths). Nothing of it is in the game yet. The prototype is a set of Python
scripts in the working copy (`data/logs/transport/`, not versioned); this page holds every parameter and result.

## Parameters fixed before the comparison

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

What was not blind: the quarterly rail tonnes of 2005 and 2024, the recovery shares and the loss that Rail Cargo Group
gave for autumn 2024, the statements that lorries on the Brenner rose by 14 % in 1999 and that Tauern volumes grew by
83 % from 1999 to 2024, and the Rastatt totals. Not read before the comparison: the Felbertauern study of 2018, the
report on the Tyrolean losses of 2005 (Pfurtscheller 2014) and the pass volumes of 1999 and 2000.

## Predictions written before the held-out sources were opened

Second run of the prototype (after the first, two changes that no closure record motivated: interstate tonnes limited to
the national tonnes carried over more than 50 km, and no through lorries on the Felbertauern, Pass Thurn, Reschen and
Fernpass roads).

- Tauern motorway closed (29 May to end of August 1999, volumes of 2024): 68 % of its tonnes move to the Brenner, 15 % to the
  Schoberpass, 16 % to the Felbertauern; +75 km, +1.1 h and EUR 7.6 per tonne.
- Felbertauern road closed (77 days of 2013): 83 % of the goods move to the Tauern motorway, 12 % to the Brenner; no extra
  distance on average for goods, EUR 0.4 million.
- Arlberg railway closed (102 days of 2005): 1.07 million t affected, +86 km by rail; 0.64 million t move to the road (420
  loaded lorries a day), EUR 13.3 million, 0.35 billion tkm less by rail.
