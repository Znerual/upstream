# 2026-12-26: Closed, blocked and slow lines are three things in the views

Since entry 2026-12-25-64 snow slows most lines in a winter, blocks one for some hours now and then, and closes none for days. The views still knew closed lines only: a line that snow blocked for hours was counted as closed and stood as "closed 1 day" in red, and a slow line had no mark. Branch `game/transport-views-2`.

- **Transport layer**: a slow line has a violet wash by its days, with days and speed at the three costliest; a blocked one has its hours and no red. Panel, list and hover text give speed and capacity.
- **Trade tab**: a table of the costliest slow lines, also in a season without a closed one.
- **Season report and newspaper** neither tell nor count blocked lines. The cost and the threshold of the newspaper are unchanged.
- **Page Why** lists the rules that acted with their kind of evidence: measured, from the literature, estimated, set for the game, and "provisional" for the speed of trains.
- **Avalanche danger**: the note that the level closes no line follows the switch `release`.

Austria, 27 seasons from spring 2022 to autumn 2028, no decisions, one seed:

| Seasons | Number |
|---|---|
| With slow lines (23 to 135 lines) | 20 |
| With lines blocked for hours (1 to 4 lines) | 6 |
| With blocked lines and no closed one, until now told as closures | 3 |

In autumn 2028 8 lines were closed, 4 blocked and 88 slow, at 77 to 100 % of the usual speed. `economy_transport` takes at most 1.9 ms, once a season.

**Tests:** a blocked line in the newspaper and on the page Why, the kinds of evidence, the state "slow" of layer and Trade tab, both states of the avalanche note, in English and German. The note for `release` was checked with a stand-in for the switch, not in a campaign with it.

**Limits:** the kind of evidence is that of the value in the table, not a test of the closures against a record. The lower capacity costs nothing in the model. Saves from before 2026-12-26 keep closures by snow that last days, and show them as closed.
