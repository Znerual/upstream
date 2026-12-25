# Passenger model: base year from the record, changes from the model

Continues `docs/research/mobility.md` (data, literature, prototype, design). There the prototype carried changes and failed on levels. So the base year is built from
records, and the model gives changes only. Work in `data/logs/mobility/base/` (not versioned). Sections 1 and 2 were written and committed (1b345d08) before the base year was built and before the experiments were compared.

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

## 3. Results (written after the comparison)

### 3.1 Base year

National and state totals are met by construction: car 86.3 bn person-km of residents, railway 13.0 bn, other public transport 11.3 bn. The drivers among the residents make 61.8 of the 72.8 bn car vehicle-km of the country; the other 11 bn are the rest term (foreigners, and what the survey misses).
**Data and rule.** Of 3.00 M commuters between municipalities, 2.57 M (86 %) stand in a recorded flow to a municipality or district; the rest is spread by the rule. The state totals of car and public transport are survey values of 2013/14 brought to 2024 with one national factor. All other trips between nodes and all long-distance trips except the weekly commuters are filled by rules and scaled. Trips of 100 km and more hold 27 % of the car and 34 % of the public transport km.
The factors that bring the prototype's pattern to the totals show how far it was off: 0.79 to 1.77 for other car trips by state, 0.27 (Vienna) to 2.05 (Vorarlberg) for the railway.

**Held-out levels: failed.**

| Check | Result | Criterion | Verdict |
|---|---|---|---|
| Light vehicles at stations, by link inside Austria (63 links) | median ratio 0.73, 27 % of the links within 30 %, correlation of logarithms 0.42 | 0.7 to 1.3 and half of the links | median passed, spread **failed** |
| Over the limit of Vienna, car | 271,000 a mean day against 463,278 on a working day | within 25 % | **failed** |
| Over the limit of Vienna, public transport | 119,000 against 141,317 | within 25 % | passed (-16 %) |

The first run gave one station to several links; the table gives each station to its nearest link (changed after the protocol; the first run gave 0.77 and 30 %, so the verdict is the same). The pattern of the misses: links to the border hold 0 to 20 % of the count, because travellers from abroad are not in the matrix (Brenner 0.10, Nickelsdorf 0.00, Tarvisio 0.15); links beside large cities hold two to three times the count, because the graph has one road where there are several (Mödling to Vienna 2.8, Linz to Freistadt 2.6); parallel links get all or nothing.
**Consequence for the game:** the load of a link in the base year is the count where a station stands, and the matrix gives only its change. A link without a station keeps the model's value and is marked as filled by a rule.

### 3.2 Natural experiments

Elasticities of the finished model, from its constants: fuel price on car-km -0.23, fares on railway-km -0.34, time in the train on railway-km -0.60.

| | Record | Model | Verdict |
|---|---|---|---|
| E1 Arlberg tunnel 2024 | -17.9 points (median of 8 stations of the S16 -17.1 %, control +0.7 %; stations -9 to -53 %) | -15.9 % | **passed** |
| E2 fuel price 2012 to 2016 | car person-km +8.5 % (2014 +3.3 %) | +12.6 % (2014 +4.0 %) | **passed**, 1.5 times too strong |
| E3 Klimaticket 2019 to 2023 | railway person-km +9.0 % (regulator), +9.9 % (Eurostat) | +11.2 %, of which fares 6.7, people 2.8 | **passed** (values seen before) |
| E4 Koralm line | about 7,000 passengers a day in the first half year, 10,000 later | 16,900 at 29 trains a day and direction | **failed** (criterion 5,000 to 14,000) |

- E1: two stations (Flirsch, Pettneu) have two or three usable months only and show the largest fall; without them the median is -15.3 %. Part of the modelled fall is a change of route (-9.0 % with the routes held). The base years are 2022 and 2025, because the tunnel was closed in the summer of 2023 as well.
- E2: without the fall of the fuel price the model gives +3.8 %, so the price is needed for the record; the full long-run reaction within four years is too much.
- E3: all of the fare effect rests on the price index of railway travel (-17 % in real terms). The model knows no after-effect of the pandemic; if travel was still held down by it in 2023, the model is too weak and not too strong.
- E4: the model gives the state after full adjustment, and it starts from a railway share on Klagenfurt to Graz that is a rule, not a record. The factor is too high by 1.7 against the later figure. No constant was changed because of it.

**Use in the game.** Changes of cost act with a delay (half of the remaining reaction in a year, own estimate) in place of at once; this was not used in the table above. Effects of new lines are shown as uncertain, with the Koralm result named as the reason.
