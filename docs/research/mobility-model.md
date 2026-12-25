# Passenger model: base year from the record, changes from the model

Continues `docs/research/mobility.md` (data, literature, prototype, design). There the prototype carried changes and failed on levels. So the base year is built from
records, and the model gives changes only. Work in `data/logs/mobility/base/` (not versioned). **Status: protocol.** Sections 1 and 2 are written before the base year is built and before the experiments are compared.

## 1. Base year and model of changes

**Base year 2024.** Two markets: **daily** (road distance below 100 km, in two groups: work and education; other) and **long distance** (100 km and more). Three modes: car, railway, other public transport. Places: the 59 Austrian nodes of the freight graph; travel inside a node is a total.

| Quantity | Source | Kind |
|---|---|---|
| Person-km by state of residence, car and public transport | "Österreich unterwegs" 2013/14, table 4, times national growth to 2024 and people by state | data, brought forward by a rule |
| Railway person-km, car vehicle-km of the country | Eurostat 2024 | data |
| Commuters between nodes | Statistik Austria 2024, flows of 20 and more | data; the smaller flows are filled in proportion to the prototype's pattern, held to the official row totals |
| Other daily trips between nodes | pattern of the prototype (variant B) | rule, scaled to the totals |
| Long-distance trips | gravity on people and jobs, `d^-1.7`; recorded commuters of 100 km and more on top with one return trip a week | rule, scaled to the totals |
| Share of the long market in the km | survey: trips over 50 km hold what the lower classes leave of the mean length; beyond 50 km a Pareto tail | rule on data |
| Railway against bus | railway total of Eurostat less foreign passengers; pattern by the prototype | rule, scaled |
| Cars of foreigners | national vehicle-km less those of residents | rest term |

**Changes.** For a pair, market and mode `m` with generalised cost `g` (minutes; time, waiting, access, money at the value of time) the weight is `w_m = (g_now / g_base)^-1.6`. Trips of the pair change by `(sum of share x w)^0.6`, and the modes share them by `share x w`.

| Constant | Value | Reason (not fitted to an experiment) |
|---|---|---|
| Cost elasticity of a mode | 1.6 | time in the train is about 45 % of its generalised cost: -0.7 on railway time (literature -0.4 to -0.9); fares a quarter: -0.4 |
| Part of new trips | 0.6 | Bahn 2000: two thirds of the new riders are new travel |
| Resulting fuel elasticity of car-km | about -0.2 | literature -0.1 in the short and -0.3 in the long run |
| Trips with real income per person | 0.3 daily, 0.8 long distance | range 0.35 to 2 for all demand in the literature; my choice at its lower side |
| Trips with people and jobs | 1 | |
| Trains offered | through waiting: half the headway, at most 30 minutes | |

## 2. Natural experiments, chosen before the comparison

The line Vienna to St. Pölten was used in phase 0. "Not seen": I had not looked at the outcome when this was written.

| | Event | Outcome | Input of the model | Passed if | Seen before? |
|---|---|---|---|---|---|
| E1 | Arlberg road tunnel closed, 15 April to 22 November 2024; detour over the pass | light vehicles at the ASFINAG stations of the S16 between Landeck and Bludenz outside the tunnel, May to October 2024 against the mean of the same months of 2022 and 2025, less the change of the A12 east of Innsbruck and the A14. A year in which the tunnel itself counts below 5 % in a month is no base for that month | +15 minutes a way. The saved toll is no gain: the pass was free before, so who took the tunnel valued it higher | right sign and within 10 points of the record | **not seen** |
| E2 | Fall of the fuel price 2012 to 2016 | car person-km of Austria (Eurostat `road_pa_mov`) | real price of fuel, people, real income | half to twice the recorded change, and the right order of 2012, 2014, 2016 | **not seen**; the series may itself be modelled from fuel sales |
| E3 | Klimaticket, October 2021 | railway person-km 2019 to 2023 (13.3 to 14.5 bn, +9 %) | fares by the price index of railway travel against all prices, train-km, people, income, fuel | half to twice | **seen**: weaker |
| E4 | Koralm line, December 2025 | about 7,000 passengers a day in the first half year | the line in the railway graph | 5,000 to 14,000 | **seen**: weaker |

**Levels, held out of the base year:** light vehicles at the ASFINAG stations by link of the graph (median ratio 0.7 to 1.3, half of the links within 30 %), persons over the limit of Vienna 2022 (within 25 % for each mode). Not used in the building.
**Not chosen:** the Unterinntal line (no passenger figures by section found), the closed Tauern railway 2024/25 (no counts of its passengers found), the fuel price of 2022 (monthly counts begin in January 2022, and travel was recovering).
