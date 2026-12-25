# 2026-12-25: Transport links act on the economy: closures, loss, run time, saves, campaigns to 2100

Commands: `cargo run --release -p upstream-game --example economy2_transport -- closures PACKAGE PACKAGE/transport PACKAGE`; `cargo run --release -p upstream-godot --example modes_run -- PACKAGE campaign:2100 passive|steady 1` with `UPSTREAM_RUNS_ECONOMY`; `save_check compare`. Package: Austria with `economy/` and `transport/`. Method and limits: `docs/research/transport.md`, section 13.

**Question.** Do closed roads, railways and river sections cost the economy a plausible amount, within the time budget of a season (0 ms without closures, about 10 ms in a usual season, 35 ms at worst with the loss solver), without a change of anything when the links are off?

**Set-up.** Cause 8 "transport interrupted": detours lower the value added of the buyers, goods without a way do not arrive. New from records: the Danube closes for 0.6 to 9.5 days from a flood of three years on. No parameter was fitted to the results below.

**Results, weather 1961 to 2023** (five seeds, 1,260 seasons, economy of 2022).

| Quantity | Value | Budget or record |
|---|---|---|
| Lost by closed lines, million EUR a season: mean, 95 %, 99 %, largest | 1.0, 3.7, 16, 49 | no record |
| Goods with a detour, without a way, thousand t a season | 197, 20 | no record |
| Step of the economic model without closures, ms | 0.2 | |
| More without a closed line, median, longest | 0.04, 2.2 | 0 |
| More with closed lines (closures, routes, effect, loss solver): median, 95 %, longest, ms | 2.3, 12.1, 21.8 | about 10, 35 at worst |
| Railways hit by debris flows, 2012 to 2021 without June 2013 | 8.5 expected | 5 found in reports and press |
| The rule was met at the five places on the day or the two before | 0 of 5 | **failed**: place and day of a single hit are chance |

**Campaigns of Austria 1950 to 2100, seed 1**, 291 seasons from 2028 on in which the losses act; the same campaign without the links in brackets.

| Quantity | Passive | Steady strategy |
|---|---|---|
| Seasons with a closed line | 157 (54 %) | 151 (52 %) |
| Lost, million EUR a season: mean, 95 %, 99 %, largest | 1.8, 8.0, 26, 80 | 2.0, 7.6, 29, 81 |
| Lost, million EUR a year: 2050s (highest), 2060s (lowest) | 17.3, 2.7 | 17.8, 2.7 |
| Closures a year: 2030s, 2090s | 21.6, 11.2 | 20.8, 10.3 |
| Points at the end | 48.5 (48.5) | 58.9 (58.9) |
| Lost elections | the same 5 | the same 8 |
| Wall time, s, two campaigns side by side | 1,542 (1,538) | 2,812 (2,806) |

Closures halve over the century in this run, all of it in autumn (13 a year in the 2030s, 2 in the 2090s); those in winter rise from 3 to 5. The run does not record the causes and is one draw of the weather, so this is no statement about the climate. The costliest season is autumn 2055: 75 closures, EUR 80 M.

**Defect found outside the links.** In the passive runs the output differs by 0.7 % from autumn 2087 to 2089. The floods are the same. The run with the links has an irrigation demand of 1.6e-13 m3 in this season, a rounding residue, of which nothing is delivered; `SeasonSummary::shortage_frac` counts it as a complete
shortage of farming, and the lasting loss of `links.rs` rises from 0.5 to 1.2 % of the output, with 4 points of approval. Any small change of a campaign can set this off. Corrected afterwards, entry 2026-12-25-55; the figures of this entry are from before.

**Gates.** Economic model refused: saves byte-identical to main 7d0571d (Greimpersdorf 560 + 30 seasons, Austria 12 + 4). Model on, links off: byte-identical to main's default. Links on: the resumed campaign is identical to the uninterrupted one, also with a closure across the save. Saves with six and eight causes are read.

**Reading.** Closed lines are a small cost for the country and a large one in single seasons. The cost is nearly all detours; missing goods hardly count, because few pairs of states lose every way for longer than the stocks last. Real closures cost travellers and local firms more than this, which the model leaves out.

**Decision.** On by default inside the economic model. The texts say that the simulation draws the closures; no tonnes of small passes are shown.
