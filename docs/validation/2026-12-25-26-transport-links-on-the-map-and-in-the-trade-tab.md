# 2026-12-25: Transport links on the map and in the tab Trade

The layer "Transport", the section "Transport this season" and the links from the page Why and the season report (`docs/modules/views.md`, "Transport links"; `docs/modules/economy.md`, section 5d). No rule, score or default changed. The model itself is in the entries 2026-12-25-30 to -33.

**Places.** The accessor turns longitude and latitude into ETRS89-LAEA (EPSG:3035). The example of the EPSG guidance note 7-2 and the centre of the projection agree within 0.1 m. On the map of Austria the places lie on their towns.

**Detours.** The tonnes that a link carries more come from the routes of the model with the closed links less those without. `Routes::shift` walks only the routes that meet a closed link; it agrees with the difference of two full computations within 1e-9 thousand t (test in `routes.rs`). Links with less than 5 thousand t more in the season are not marked: with a limit of 0.5 thousand t most links of the graph were marked in a season with 17 closed lines.

**Seasons played for the views.** Austria, start 2022, seed 1, the first 27 seasons to autumn 2028: 13 had a closed line, one to ten at a time. The loss was EUR 0 to 1.1 M a season.

| Season | Closed lines | Still closed at the end | Detours, thousand t | No way left, thousand t | Lost, million EUR |
|---|---:|---:|---:|---:|---:|
| Summer 2023 (year of the record) | 6 | 1 | 284 | 132 | 0.7 |
| Autumn 2028 (simulated) | 10 | 0 | 229 | 7 | 0.9 |

**Run time**, Austria, 219 links, measured on a machine with other work:

| | ms |
|---|---:|
| `economy_transport` | 0.6 to 0.7 |
| `economy_transport_detours`, 6 to 17 closed lines | 28 to 40 |
| Layer switched on, with its panel | 43 to 54 |
| Lines projected again after the view moved | 1.0 to 1.4 |

Both accessors are called once a season, and the detours only while the layer is on. The time of a frame with and without the layer could not be told apart with the map drawn in software (210 to 260 ms at 1440x810 either way); on a graphics card it was not measured.

**Checks.** `transport_window_checks.gd` runs with the economy fixture in English and German, with and without the share market: layer as played, all lines open, closures of all four causes, a year of the record, and a year before the tables. It looks at the notes on what is not known, the missing tonnes of small links, the list, the link under the mouse, the way from the tab Trade and from a target of the page Why to the map, and the design rules of `theme_checks.gd`. The campaign is bit for bit the same after all views were opened.

**Damage of a flood.** The message on a flood gave "Damage 0 million EUR" for a small damage. Below EUR 1 M it now gives thousand EUR, and it says when no damage arose. The numbers are the same. The log of a campaign keeps the sentence, so saves differ from those of main in this text (compared with 34291e6): 52 entries in the campaign of the save identity on the Ybbs package and 3 on the Austria package. A comparison field by field finds no other difference, and a resumed run equals the uninterrupted one. Saves made before keep their old sentences.

**Limits.** The lines join places and are not the course of a road. The costliest line that the tab Trade names beside an industry is that of the season, not of the industry. The news have no item on a closed line.
