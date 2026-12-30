# 2026-12-29: Range, untested (class C): main roads blocked by deep snow, 0.5 to 1.1 a year from 11 cases

Page: `docs/research/closure-cases.md`, section 4. Row `snow_blocked` of `regions/common/feature_classes.toml`.

## Attempt at class A

None. No open count of roads blocked by deep snow was found for Austria: ASFINAG and the state road services publish single messages. The rate was a judgement, 0.003 per km of open road and day with deep snow.

## Cases

Eleven independent events on main roads of the graph from 2012 to 2026 (press, each with its link on the page). Roads closed for avalanche danger in January 2019 are another rule and are left out, as are an accident and a road outside the graph. Hours: 82 events of British Columbia, 0.2 to 26.9 hours; the two dated Austrian closures, 2 and 10 hours, lie inside. Railways: Swiss trains of 2018 to 2021 (`docs/research/mobility.md`, section 5.2).

## Range

0.42 to 0.94 times 0.003 per km on roads, which blocks roads 0.5 to 1.1 times a year; the record has 0.73. The ends are the 80 % Poisson interval of eleven events in fifteen years. The old value blocked them 1.18 times a year, above the range. On railways the factor is 0.33 to 1.67, the interval of the Swiss record. A campaign draws one factor for each, evenly. A list from the press is not complete, so the range is rather too low.

## What it acts on

The hours in which a road or railway is blocked, and through them the detours of the freight.

## Campaigns at both ends of the range

Before: the branch point (main 32c8ac11). Low end, middle, high end: the three closure rules of this round held at that place of their ranges, all at once, so totals move by all three and the counts by cause by their own rule. Drawn: the game as built, one draw a campaign. Means per year over 1950 to 2100.

| Austria to 2100, seeds 1 to 3 | Before | Low end | Middle | High end | Drawn |
|---|---|---|---|---|---|
| Ways blocked by deep snow a year, no decision | 7.83 | 2.85 | 6.90 | 10.58 | 6.19 |
| Ways blocked by deep snow a year, steady | 7.84 | 2.86 | 6.91 | 10.60 | 6.20 |
| All closures a year, no decision | 19.76 | 14.10 | 19.70 | 24.23 | 17.91 |
| All closures a year, steady | 19.58 | 13.92 | 19.52 | 24.06 | 17.73 |
| Freight with a detour, thousand t a year, no decision | 788 | 553 | 590 | 609 | 564 |
| Freight with a detour, thousand t a year, steady | 778 | 551 | 588 | 608 | 561 |
| Freight without a way, thousand t a year, no decision | 85.1 | 82.9 | 85.1 | 85.3 | 83.4 |
| Freight without a way, thousand t a year, steady | 85.1 | 81.9 | 84.6 | 85.6 | 82.6 |
| Lost value added, million EUR a year, no decision | 9.57 | 8.11 | 8.56 | 8.79 | 8.27 |
| Lost value added, million EUR a year, steady | 9.44 | 8.09 | 8.53 | 8.80 | 8.25 |
| Points, no decision | 50.23 | 50.23 | 50.23 | 50.23 | 50.23 |
| Points, steady | 57.97 | 58.10 | 58.10 | 58.10 | 58.10 |

## What would move it to class A

A count of blocked roads by day and section from ASFINAG or the state road services, with unseen winters for the test.
