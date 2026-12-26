# 2026-12-26: Danger layer inside the official outlines of the regions

The layer "Avalanche danger" coloured units, each with the level of the region that holds most of its release terrain, so 9 of 140 regions had no area and the borders were those of catchments. It now fills the official outlines of the package (`avalanche/region_lines.json`). Branch `game/danger-views-2`.

| Austria, 608 x 403 display cells | Units | Outlines |
|---|---|---|
| Regions with an area on the map | 131 of 140 | 140 of 140 |
| Precision of a border | the unit | a quarter of a display cell |

The number of every region lies inside its region (all 140 checked). Filling the raster takes 6 to 12 ms and opening the layer the first time 33 to 43 ms, once a game; another day takes 0.4 ms.

**Texts.** The danger panel and both variants of the page Why say "about 56 % of days" (entry 2026-12-25-58: 55.9 %), before 57 %. The details of the panel add that level 4 is still shown too often, with the figures of that entry.

**Tests:** filling of bent regions and the point inside them; colours, lines, clicks and a package without outlines, in English and German; the page Why with the switch `release` off and on.

**Limits:** outlines are simplified to a quarter of a cell. The bulletins combine regions by the day; the layer always shows the single ones. No level, season or save changes.
