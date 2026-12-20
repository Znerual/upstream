# 2026-12-19: Flood damage from flood maps against recorded Austrian losses

Task: replace the power law of the flood damage (`docs/modules/society.md`, Mandatory costs) by damage from flood maps per
unit and return period with asset values by land use (`docs/modules/flood-maps.md`), and compare both with the recorded
Austrian losses of 2002, 2005 and 2013. Branch `game/flood-damage-1` off main e66ef53. No parameter was fitted to these
years; the comparison was made once with the game's parameters and twice with protection values taken from FLOPROS.

### Method

`cargo run --release -p upstream-godot --example flood_record_damage -- <country package with flood/exposure.csv>
[record years] [regions]`: the 74 annual maxima of the flood record (1950-2023, `Game::simulated_annual_maxima`, the run
the flood statistics are fitted on) of every Austrian unit become the flood sites of a passive player (no levees) and are
valued with both models at the real GDP of the year (`mandatory::flood_damage`). One flood per unit and year; the game
counts every season. Package: `data/export/austria` of main (frozen 2026-12-19) with the table of the flood step
(909 units, 2,966 rows). Exposure check: people in the mapped HQ100 zone of the Austrian units 913,000 (Rechnungshof
2025/35: 957,000 in the HQ100 zone).

Recorded losses, converted to 2020 prices with the AMECO GDP deflator of Austria (2002: 72.13, 2005: 76.19, 2013: 87.95;
2020 = 100):

| Event | Nominal | 2020 prices | Source |
|---|---|---|---|
| August 2002 | about 2.9 bn EUR | about 4.0 bn | WIFO estimate (secondary); EUSF aid 134 MEUR at the 2.5 %/6 % rule consistent with about 3 bn |
| August 2005 (Vorarlberg, Tyrol, Styria) | 592 MEUR (derived) | 777 MEUR | EUSF aid 14.8 MEUR at 2.5 % of the direct damage |
| June 2013 | 866.5 MEUR | 985 MEUR | EUSF case study Austria 2013 (direct damage) |
| mean | 240 to 285 MEUR a year | | Rechnungshof 2025/35 |

### Result (million EUR at 2020 prices; error against the recorded loss)

| Model | 2002 | 2005 | 2013 | Mean 1950-2023 |
|---|---|---|---|---|
| before: power law, protection 30 years | 2,472 (-39 %) | 139 (-82 %) | 1,259 (+28 %) | 175 |
| after: flood maps, protection 30 years (the game's value) | 20,392 (+407 %) | 1,077 (+39 %) | 21,983 (+2,132 %) | 1,099 |
| flood maps, protection 80 years (FLOPROS model layer, area mean of the states) | 1,556 (-61 %) | 502 (-35 %) | 12,516 (+1,171 %) | 393 |
| flood maps, protection 100 years (FLOPROS design layer and urban policy) | 1,466 (-64 %) | 499 (-36 %) | 1 (-100 %) | 177 |

The flood-map rows value the units off the maps (no rows in the table, streams below about 150 km2) with the power
law, as the game does. Before that fallback the maps alone gave 19,058, 1,028 and 21,903 MEUR and a mean of 1,027.
The power-law mean of 175 MEUR differs from the 248 MEUR of the 2026-11-24 entry because that entry counted every
season of a campaign and this replay counts one flood per unit and year. People flooded in 2002: maps 355,000, power law
236,000; 2013: 350,000 and 228,000 (protection 30 years).

Largest units of the maps (protection 30 years): 2002 and 2013 the Danube units 432, 417 and 343 (2 to 3.6 bn EUR each,
mapped HQ100 depths of 2.3 to 3.3 m over 37 to 116 km2), 2006 the March unit 392 (3.9 bn; the March flood of 2006 broke
the dike at Duernkrut). Years with mapped damage above 1 bn: 1954, 1965, 1966, 1972, 1975, 1981, 1999, 2002, 2005, 2006,
2007, 2009, 2010, 2013; most of them are known Austrian flood years.

### Assessment

Negative result for the game's parameters: with 30 years of protection everywhere, every overtopped unit floods its
whole undefended footprint, and the mean is four times, the large events five to twenty times the recorded losses. The
timing is right (the large mapped years are the known flood years) and the exposure agrees with the Rechnungshof, so
the error lies in the protection: the Danube (100 to 1,000 years and more, FLOPROS), Vienna and the larger towns are far
better protected than 30 years. A single higher value does not fix the events either: 2013 drops to zero at 100 years
while 2002 stays at a third. The power law (whose value per person was fitted to the mean in the 2026-11-24 entry) stays
closer to the events. Open: a protection level per unit (FLOPROS per state, or HORA/BWV protection data where the
licence allows), the unmapped small streams.

### Reference campaigns and scenarios (seeds 1 to 3, before and after)

Runs of main's `data/logs/meas/r9.sh` (campaigns to 2100, passive and steady; the scenarios of `scenarios.toml` passive
and scripted), before with the binary of e66ef53 and the packages without the table, after with the branch and the
three packages rebuilt with step `flood`; `scenarios.toml` and `modes.toml` unchanged. Means of the three seeds; flood
damage is the sum of the seasons' "floods" lines, per year over 1950-2023.

| Run | Flood damage, MEUR a year 1950-2023 | Points (to 2100 or end) | Other change |
|---|---|---|---|
| Austria campaign, passive | 244 -> 1,672 | 47.1 -> 46.0 | approval 60.0 -> 58.5 |
| Austria campaign, steady | 218 -> 1,553 | 59.0 -> 57.8 | standing 57.6 -> 53.8, elections lost 9.7 -> 11 |
| Greimpersdorf campaign, passive / steady | 24 / 21 -> 427 / 421 | 64.2 / 78.3 unchanged | none |
| Opponitz campaign, passive / steady | 21 / 18 -> 54 / 50 | 69.7 / 79.6 unchanged | none |
| Austria floods, laws and floods | damage 5,135 -> 67,320 (target 5,300) | 56.1 unchanged | damage target missed in all seeds |
| Greimpersdorf floods, laws and floods | damage 23 -> 2,937 (target 600) | 66.6 unchanged | damage target missed in all seeds |
| Austria recovery, scripted | 269 -> 508 | 38.3 -> 37.9 | debt 0.0014 -> 0.0026 of GDP (target 0.0032 missed in seeds 1 and 3) |
| Austria recovery, passive | 269 -> 507 | 37.1 -> 35.9 | debt 0.0061 -> 0.0099 of GDP |

The other scenarios keep their points and targets (the Ybbs dry and clean-river scenarios have no flood). The flood
damage of the game rises seven times on Austria and seventeen times on Greimpersdorf (its catchment flood stands for a
fifth of the country, `flood_scale`), and the scripted levee programme of the floods scenarios no longer reaches the
damage targets: the levees protect only the share of the mapped 100-year zone they cover up to 100 years, while the
whole undefended footprint floods above the 30-year base protection in the units without levees.

### Protection per unit and the decision rule (user decision of 2026-12-19)

Every unit on the maps takes the FLOPROS merged river layer of the Austrian state that holds most of its people (100
years in six states, 1,000 years in Ober- and Niederoesterreich and Wien), with dated places: Machland Nord (units 419,
420, 466: bankfull until 2011, 100 years from the dam of 2012, Land Oberoesterreich) and the Danube in Vienna (units 389,
432: 10,000 years from the relief channel of 1988, Stadt Wien and the FLOPROS design layer). Sources of every value in
`regions/austria/flood_maps.toml` `[protection]`; no value was fitted. Rule fixed before the run: the maps become the
damage default only if each of 2002, 2005 and 2013 lies within a factor of about 2 of the record and the mean within a
factor of 2.

| Model | 2002 | 2005 | 2013 | Mean 1950-2023 |
|---|---|---|---|---|
| power law (the game) | 2,472 (x 0.61) | 139 (x 0.18) | 1,259 (x 1.28) | 175 (x 0.61 to 0.73) |
| flood maps, protection per unit | 3,544 (x 0.88) | 754 (x 0.97) | 80 (x 0.08) | 367 (x 1.29 to 1.53) |

Largest mapped units: 2002 Machland (419: 1,228 MEUR; 466: 396), 2005 the Ill in Vorarlberg (792: 411), 2013 none above
30 MEUR (Machland protected since 2012, the other Danube units at 1,000 years). The 2013 damage of the Eferding basin
and along the Danube outside Machland is missing because the merged layer gives the whole of Upper and Lower Austria
1,000 years. 2013 is outside the factor of 2: the rule is not met. The power law stays the damage default
(`[flood] map_damage = false`); the maps give the flood-zone people of the levee quote and the levee cover, the analysis
measure and the mapped area.

### Reference campaigns and scenarios with the chosen default (seeds 1 to 3)

`data/logs/meas/run.sh` as above, with `map_damage = false` and the packages rebuilt with the protection table. Against
the runs before the branch every campaign and scenario is identical except the two scripted floods scenarios, whose
levee programme now sizes its projects on the people of the mapped 100-year zone:

| Run | Before | After |
|---|---|---|
| Austria floods, laws and floods: damage (target 5,300 MEUR) | 5,135 (met in 3 seeds) | 5,337 (met in seed 2 only: 5,363, 5,285, 5,363) |
| Greimpersdorf floods, laws and floods: damage (target 600 MEUR) | 22.7 | 31.3 (met) |

Points, approval, debt and the other targets of all runs are unchanged (debt of the two floods runs within 0.0004 of
GDP). `scenarios.toml` is unchanged; the Austria floods target now lies 1 % below the scripted result in two seeds.
