# 2026-12-29: Range, untested (class C): price spikes of imported food, 3.9 to 14.0 % a year from 5 cases

Branch `game/water-demand-links-2`, option (a) of `docs/design/food-price-spikes.md`, chosen by the owner on 2026-12-28. Code `sim/upstream-game/src/food/card.rs`, switch `prices.scenario_card` in `regions/common/food.toml`. This entry holds no test: no data have confirmed the range.

## Attempt at class A

El Nino and the oil price failed on 1993 to 2024 (`docs/research/food-spikes-heat-pumps.md`). In the second round no driver could be tested: a driver that doubles the odds for each standard deviation would pass in 14 % of the cases, all years are spent, and the harvest of Austria has the wrong sign (`docs/research/water-demand-round-2.md`, section 2.2).

## Cases

Austrian import unit value of food above its centred five-year mean by more than 8 %, FAOSTAT, 1961 to 2024. Years in a row are one case.

| Case | 1973/74 | 1980 | 1995 | 2004 | 2008 |
|---|---|---|---|---|---|
| Size | +10.1 % | +10.8 % | +16.0 % | +8.5 % | +15.8 % |

Left out, because the measure does not see them: the world crises of 2011 (+3.7 %) and 2022 (-0.7 %). The measure compares a year with the years around it, so a lasting rise is not a spike.

## Range

Chance of a year: 80 % interval of Clopper and Pearson for 5 of 64 years, 3.9 to 14.0 %, drawn once per campaign. Size: one of the five recorded sizes (8.5 to 16.0 %), and half of it in the year after. The rule expects 67 % of further sizes inside the range.

## What it acts on

It acts on the import price of food, by it the consumer food price, the farm income, the approval of households and farmers, and the cost of living. The message and the food window say "Untested range", name the cases and the crises left out, and give no cause. A preview shows no spike. The invented cause "droughts or crises in the exporting countries" is gone. A campaign saved before keeps its old draws.

## Campaigns at both ends of the range

Austria to 2100, seed 1, on the branch with main 13118337 merged, played on 2026-12-30. Low end: chance 3.9 % a year, size 8.5 %. High end: 14.0 % and 16.0 %. Indices are means over the period, 1 is no change.

| | without decisions, low | without decisions, high | steady strategy, low | steady strategy, high |
|---|---|---|---|---|
| Points to 2000 / 2050 / 2100 | 48.7 / 51.2 / 50.3 | the same | 52.5 / 56.8 / 58.4 | the same |
| Import price of food, 2028 to 2050 | 1.020 | 1.052 | 1.020 | 1.052 |
| Import price of food, 2051 to 2100 | 1.023 | 1.049 | 1.023 | 1.049 |
| Consumer food price, 2028 to 2050 | 1.006 | 1.016 | 1.006 | 1.016 |
| Consumer food price, 2051 to 2100 | 1.007 | 1.016 | 1.007 | 1.016 |
| Farm income, 2028 to 2050 | 1.009 | 1.024 | 1.009 | 1.025 |
| Farm income, 2051 to 2100 | 0.981 | 0.994 | 0.981 | 0.994 |
| Mean approval, whole campaign | 65.9 | 65.5 | 54.9 | 54.6 |
| Elections lost | 3 | 3 | 8, the same years | 8, the same years |

The range moves food prices and farm income visibly and the approval by 0.3 to 0.4 points. It changes neither points nor the outcome of an election, and GDP by less than 0.001 %. With a drawn position (the default) the points are those of both ends.

With the switch off the runs to 2100 without decisions (three packages, seed 1) equal those of the build before the card in every figure.

## What would move it to class A

A longer or finer price record (monthly import prices by product from 1988, Eurostat Comext) with a driver that the game simulates, or comparable records of several countries whose spikes are independent. None is at hand.
