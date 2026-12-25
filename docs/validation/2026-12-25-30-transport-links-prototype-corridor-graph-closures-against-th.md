# 2026-12-25: Transport links: prototype corridor graph, closures against the record

Command: Python prototype in the working copy (`data/logs/transport/scripts/`: `graph.py`, `hazard.py`, `flows.py`, `post.py`; not versioned, no code of the game changed). Parameters, sources and design: `docs/research/transport.md`.

**Question.** Does a corridor graph of roads, railways and the Danube, loaded with the trade of the economic model, foreign trade and transit, reproduce the freight on the Alpine passes and the effect of known closures? Do the hazard triggers of the game close the right links?

**Set-up.** 164 links (87 in Austria) from the GIP (CC BY 4.0), tonnes of 2022 from Eurostat, 200 fixed draws of the route costs. The parameters were committed before the comparison (eb66b6f), the predictions before the held-out sources were opened: the Felbertauern study, the Tyrolean study of 2005 and the pass tonnes of 1999 and 2000. The rail quarters of 2005 and 2024 had been seen before.

**Results.**

| Test | Model | Record | Outcome |
|---|---|---|---|
| Road tonnes 2024 on Brenner, Tauern, Schoberpass, Semmering, Wechsel (transit fitted to them) | 30.7, 25.1, 23.1, 16.4, 9.8 million t | 38.3, 15.8, 19.5, 6.4, 21.3 | poor |
| Road freight between the states | 29.8 billion tkm; 15.3 after a limit per goods group | at most 12.3 | trade table too heavy; the limit was added after the first run |
| Tauern 1999, main detour | Brenner 68 %, Schoberpass 15 % | Schoberpass +1.3, Brenner -0.2 million t against 2000 | failed |
| Felbertauern 2013, extra cost for goods | EUR 0.4 million | EUR 0.76 to 1.41 million | too low by a factor of 2 to 3 |
| Western Lines 2024 | -0.26 billion tkm by rail in 25 days | no fall in the quarterly tonnes | too pessimistic |
| Snow rule (57 mm in three days, units above 1,200 m), Arlberg | February 1999 and 6 to 8, 13 to 16 January 2019 | closed in both winters, 13 to 18 January 2019 | hits, but 8.8 days a year there and 5.1 on the Tauern motorway |
| Debris flow rule, June 2013 | 5 of 10 reported closures that could be placed | | half; Arlberg 2005 and Felbertauern 2013 missed |
| Flood maps with protection | Northern Railway 2006: 12.0 km | about 10 km | hit; 2005 missed, 2013 on one link only |
| Routing, one core | 0.17 ms corridor graph, all pairs; 182 ms main network, 60 origins | | |

**Reading.** The cost per diverted tonne is plausible in size and small; the choice of detours, the split between states and the triggers are not good enough yet. Three causes are visible: one node per state, no tolls in the route costs, and a flood protection taken from settlements. The core has to improve on these figures before the hazards are coupled.

**Decision.** Corridor graph as cost and capacity on the flows of the economic model, with more nodes in the large states and protection classes per link. Nothing is switched on by this entry.
