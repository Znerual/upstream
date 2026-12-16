# 2026-12-16: Climate pledges by ambition, treaties at the borders of the country map

Branch `feature/levers`, CPU path, 10 km map of Austria (1,216 units) and Ybbs at Opponitz.

**Climate pledges** (`modes_run`, campaign to 2100, `steady`, office kept, `UPSTREAM_RUNS_PLEDGE`). Mean standing abroad and points;
seeds 1 to 3 differ by less than the last digit, 30 % was run with seed 1 only.

| Pledge at every summit | Standing, rule before | Standing | Points | Grade |
|---|---|---|---|---|
| 2 % | 64 | 47.5 | 76.7 | excellent |
| 5 % | 47 | 48.4 | 76.9 | excellent |
| 10 % | 30 | 41.7 | 75.2 | good |
| 30 % | not run | 24.2 | 70.9 | poor |
| the cut of the last five years | not run | 48.4 | 76.9 | excellent |
| stays away | not run | 44.3 | 75.9 | good |

Before, the smallest promise earned the most. Now it does not, but the gain of ambition stays small on the Ybbs: emissions rise from
1995 to 2005 and from 2025 to 2050, so every fixed pledge above 5 % is missed for decades. With the carbon price at its maximum from
1990 the order is the same (5 % 48.4, 10 % 41.3, 20 % 28.2, 30 % 24.1). The targets and grades were not measured again.

**Borders of the country map** (ignored test `treaties_act_on_the_borders_of_a_country`, 12 seasons from 1950, seed 1; flows and
pollution are means of seasons 7 to 12, pollution in multiples of the agreed limit, ratio is the lowest season of all 12).

| River from | Inflow, m3/s | Inflow, hostile neighbour | Lowest ratio to the natural flow, plain / hostile | Pollution in, plain / pollution limit |
|---|---|---|---|---|
| Czechia | 19.7 | 16.4 | 0.784 / 0.686 | 2.55 / 1.85 |
| Germany | 2,411 | 2,106 | 0.996 / 0.864 | 0.83 / 0.77 |
| Hungary | 3.68 | 3.68 | 0.995 / 0.994 | 6.05 / 6.05 |
| Italy | 7.1 | 6.38 | 0.994 / 0.892 | 0.49 / 0.44 |
| Slovakia | 206 | 202 | 0.953 / 0.939 | 2.42 / 1.85 |
| Slovenia | 0.056 | 0.054 | 1.010 / 0.991 | 14.62 / 14.62 |
| Switzerland | 230 | 219 | 1.000 / 0.950 | 0.41 / 0.37 |

Hungary, Slovakia and Slovenia lie downstream in the region table and owe nothing; only the player does there. The table asked for
80 % of the natural flow with 5 points of tolerance, which only hostile Czechia broke. It now asks for 95 % with 3 points: hostile
Germany, Italy and Czechia break it, hostile Switzerland (0.950) stays within the tolerance in these years. One season of Czechia
falls to 0.784 without ill will, from the water use of its own towns and farms on small rivers; it would count as a breach. A
pollution limit lowers what crosses the border by 28 % for Czechia, 11 % for Italy and 8 % for Germany and Switzerland; the rivers
from Slovakia improve too (24 %), since part of their water comes from Czechia. Czechia stays above the limit in spite of it, so it
breaks the treaty in these years, and so would the player towards Hungary (5.9), Czechia (2.8), Slovakia (1.25) and Slovenia (1.12);
the Diplomacy window says so before the proposal. Full data sharing narrows the flow outlook to 0.877 of its width.
