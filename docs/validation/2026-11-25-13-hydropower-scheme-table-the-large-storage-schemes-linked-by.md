# 2026-11-25: Hydropower scheme table: the large storage schemes linked by their published layout

Branch `sim/accuracy-eco-hydro`; model in `docs/modules/hydropower.md` (section 1, schemes). Follows "Hydropower on the
calibrated country model with its reservoirs" (2026-11-24-19), where 26 storage plants were linked to reservoirs by a rule
(Malta Hauptstufe 0.18 and Silz 1.77 of the reported output; Kops, Vermunt and Rodund on one small reservoir).

### The table

`regions/austria/hydropower_schemes.csv` (22 plants of seven schemes), from the operators' pages and brochures read on
2026-11-25 (Verbund plant pages, TIWAG brochures of Sellrain-Silz and Kaunertal, illwerke vkw plant and reservoir pages,
TIWAG Achenseekraftwerk); every row names its URL and quotes or derives its values (S stated, D derived). Per plant: the
reservoir of the water-body table or the intake point with the published usable volume, and the water:

| Water from | Plants |
|---|---|
| Published catchment with the collectors (the simulated runoff of that area at the intake unit) | Silz 139 km2 (Sellrain-Silz intakes), Kaunertal 279 km2 (107 natural and the Pitztal, Radurschl and Faggenbach transfers), Obervermuntwerk I 45 km2 (Silvretta), Vermuntwerk 107 km2, Kopswerk I 171 km2, Luenerseewerk 13 km2 |
| Published natural generation (reported generation less the pumped part, as full-load hours of the plant) | Kaprun Hauptstufe 552 and Oberstufe/Limberg II 86 GWh, Malta Hauptstufe 637, Oberstufe 45 and Unterstufe 118, Reisseck 85, Haeusling 192, Mayrhofen 700, Rosshag 328 (no pumped share or head published: upper bound), Gerlos 316, Funsingau 27, Jenbach 219 |
| None (pump-turbines whose scheme's water another plant of the table turbines, or only pumping) | Reisseck II, Kuehtai, Obervermuntwerk II, Kopswerk II |

Rodund I+II (no natural share published) and the plants not in the table keep the rule. Model changes: a published
catchment gives the plant that share of its intake unit's outflow (`Plant::catchment_km2`; the catchments of the transfer
tunnels into the unit count in the unit's area); published hours are not capped at the intake unit's outflow (the schemes
collect from several units); every plant is resolved with the mean flow of its own operating years (Malta's reservoir and
the Goess tunnel came in 1977: the mean over the whole record had scaled its share by 1.26); own stores without a natural
share stay dry.

### Results (country model of round 8 with the water bodies; the second column also with the Achensee diversion and the
published reservoir catchments of the Isar and Danube entry of the same day)

| Period | Observed natural, GWh/yr | Rule, GWh/yr (bias) | Scheme table, GWh/yr (bias) | RMSE rule / table, GWh | r of year-to-year changes |
|---|---|---|---|---|---|
| 1951-1969 | 11,248 | 12,100 (+7.6 %) | 12,197 (+8.4 %) | 1,211 / 1,284 | 0.82 / 0.81 |
| 1970-1989 | 26,546 | 25,949 (-2.2 %) | 26,537 (0.0 %) | 1,397 / 1,287 | 0.91 / 0.92 |
| 1990-2009 | 36,853 | 34,736 (-5.7 %) | 35,153 (-4.6 %) | 2,241 / 1,858 | 0.91 / 0.90 |
| 2010-2023 | 38,748 | 36,230 (-6.5 %) | 36,577 (-5.6 %) | 2,763 / 2,475 | 0.91 / 0.91 |
| 1951-2023 | 27,728 | 26,724 (-3.6 %) | 27,091 (-2.3 %) | 1,938 / 1,733 | 0.90 / 0.90 |

Plants, mean annual GWh (rule against table; reported values of the pumped-storage plants include pumping):

| Plant | Water | Rule | Table | Reported (natural) | Table / reported natural |
|---|---|---|---|---|---|
| Silz (with Kuehtai 0) | catchment 139 km2 | 900 | 392 | 531 for the group | 0.74 of the group; 137 hm3 a year turbined against the published 153 hm3 collectable (0.89) |
| Kaunertal | catchment 279 km2 | 480 | 558 | 661 | 0.84; 285 hm3 against the published 323 hm3 (0.88) |
| Vermuntwerk | catchment 107 km2 | 116 | 237 | 286 | 0.83 |
| Obervermuntwerk I + II | catchment 45 km2 | 44 + 0 | 35 + 9 | 21 + 253 incl. pumping | the pair's natural part is not published |
| Kopswerk I + II | catchment 171 km2 | 128 + 119 | 425 + 0 | 286 + 412 incl. pumping | 0.61 of the pair including pumping |
| Luenerseewerk | catchment 13 km2 | 0 | 36 | 410 incl. pumping (mostly pumped) | |
| Malta Hauptstufe | natural 637 GWh | 378 | 638 | 984 (637) | 1.00 |
| Kaprun Hauptstufe | natural 552 GWh | 467 | 548 | 552 | 0.99 |
| Rosshag | 328 GWh | 140 | 327 | 328 | 1.00 |
| Mayrhofen | natural 700 GWh | 612 | 667 | 700 | 0.95 |
| Jenbach | natural 219 GWh | 141 | 215 | 219 | 0.98 |

The plants driven by published generation reproduce it by construction (the difference is spill at the capacity and the
minimum part load); they are no test of the hydrology, they put the right volume and the right reservoir pattern into the
national sum. The plants driven by published catchments are a test: the simulated water of the collector catchments is
0.83 to 0.89 of the published volumes (Sellrain-Silz, Kaunertal, Vermunt), consistent with the high-Alpine runoff of the
units being slightly low and the collectors' own share of glacier melt. Kopswerk I alone takes all of the Kopssee's
water; the operator's split between Kops I and II is not published.

The national level rises by 1.3 points (1951-2023) and the RMSE falls by 11 %; most of the gain is in 1970-2023, when the
schemes run. The remaining deficit of 1990-2023 (-4.6 to -5.6 %) lies in the run-of-river plants (23 TWh, unchanged) and
the small-hydro aggregate. The strict residual-flow law costs 6.9 % (7.4 % before; `rest_loss_at_strict` 0.069), and
`regions/austria/hydropower_national.csv` is this run's seasonal series.

### Open points

- Design flows and collector capacities of the Verbund schemes (Kaprun, Malta, Zillertal) and the catchments of Kaprun,
  Malta and Zillergruendl are not on the operators' pages; the water-rights documents would have them.
- Rodund I+II and the Latschau basin: no published natural share; the illwerke water from Partenen to Latschau is not
  described on the pages read.
- Limberg III (2025) and Kuehtai 2 (in test operation) are not in the plant table.
- The positions of the Ill intakes (Silvretta, Vermunt, Kops, Luenersee) are approximate; they only pick the unit.
