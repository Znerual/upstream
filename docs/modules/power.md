# Electricity grid between regions (tested 2026-12-27, not built)

Stage 4 of the energy extension. The hourly balance (`docs/modules/hydropower.md`, section 4) treats Austria as one node. This note says
what nine regions would add and how to solve them fast enough. **Decision of 2026-12-27: not built** (section 5.3). Sections 1 to 4 are the design
as it stood before the test. Nothing of the grid is implemented; only the hand-over of the hours below is.

## 0. Hours of the balance for other models

`energy::balance_hours(cfg, state, energy)` computes the balance of the season with the player's levers ahead of the turn and returns a `power_balance::season::LeverRun`: the `BalanceInput` and the `BalanceResult` with
its hours (`keep_hours`). A model reads the hours by reference (`outage::season::SeasonInput::from_balance`). The caller then hands the run to `resolve_turn_with`, which passes it through `energy::step` to `season_balance`.

`season_balance` builds the input of the turn and takes the run only if every value of the two inputs is equal; otherwise it computes the balance again. That happens when the turn itself changed the input: a law
that comes into force or changes (carbon price, renewables programme) or a world event with such an effect. So the hand-over saves time and never changes a result. The parameters of the balance are not compared: both calls
must have the same `Config`. The run lives for one turn, it is not part of `SeasonSummary`, `TurnResult` or a save. `resolve_turn` is the same without a run.

The run without the levers (the reference of the price index) is always computed.

## 1. What it should answer

Whether the place of a park, a pumped-storage plant or a line matters: wind in Burgenland and Lower Austria, storage in the west, load in Vienna and
Upper Austria. New levers: reinforcing a line between two regions, and the limits that a full line sets on a new park.

The prototype `data/logs/energy/grid.py` (220 and 380 kV lines of OpenStreetMap, 160 random hours) compares a power flow over every
line with a transport model between regions. Two of its conclusions have to be repeated on real data before any work starts: how often a
line is full with today's fleet, and whether nine regions reproduce the curtailment of the full network. If no line between the regions is ever
full with the fleets a player can reach, the grid adds nothing and should not be built.

## 2. Regions and data

| Item | Source | State |
|---|---|---|
| Nodes: the nine federal states | decision of the user | `units-energy.csv` has the state of every unit |
| Wind, solar, parks per state | `PowerModel`, summed by state instead of over the country | small change |
| Hydropower per state | plants with their unit; small hydropower by the share of the state | the rest of the country needs a key |
| Load per state | `regions/austria/outage_states.csv`: consumption by state and sector 2025 (Statistik Austria) | exists |
| Thermal capacity per state | plant list with positions | open: licence and completeness |
| Lines between states | sum of the thermal ratings times a security factor (0.7 in the prototype) | `regions/austria/grid_ties.csv` (`pipeline/outage_tables.py ties`): OpenStreetMap through the PyPSA-Eur network v0.7, ODbL, a file of its own |
| Exchange with abroad | the import capacity, split by border state | estimate |

A transport model (flows bounded by the capacity of the border between two states, no Kirchhoff law) is enough for a game with nine nodes; parallel
flows are then too favourable. The security factor is the one parameter to fit, on recorded redispatch volumes.

## 3. Solver

A generic linear programme takes 1.5 ms per hour for the regions, so 3.3 s for the 2,190 hours of a season, without storage across
hours. The present balance takes well under a tenth of a second per season. Target: at most 0.2 s per season with both runs (levers and reference),
that is about 45 microseconds per hour and run.

Three properties make that possible:

1. **An hour without a full line needs no grid** (how many there are is to be measured). Solve the country as one node (as now). Take the net position of every state at that price and test
   whether the lines can carry it. If yes, the hour is done: the one-node solution is optimal, because the grid only removes choices.
2. **The test is cheap.** A net position is feasible when for every set of states the export does not exceed the capacity of the lines that leave
   the set (max-flow min-cut). Nine states give 255 splits into two sets, each with a limit in both
   directions; only connected sets with a connected complement matter. The capacities
   of the cuts are computed once per game year, the test is one matrix product per hour.
3. **A congested hour is a small convex problem.** Every state has a rising, piecewise linear supply curve `G_s(p)` (thermal steps, import at the
   border), as `Supply` in `power_balance/mod.rs` has for the country. The cost is convex and the flows are bounded, so the problem is a convex
   minimum-cost flow. Its dual has one price per state: raise or lower the price of one state at a time until its balance closes, with
   lines full between states of different price. Start from the prices of the hour before. The tightest cut splits the country into two groups with one
   price each; probably that split often is the solution already (to be measured), and solving the groups recursively gives the rest.

**Storage** couples the hours. The present stores choose their output against the price of the country (`Store::solve`, a few rounds with the
pumped storage). With regions each store sees the price of its own state: alternate between the stores with prices fixed and the hours with
the stores fixed, as the two stores already do. Convergence is not guaranteed; the number of rounds and the gap to the linear programme are
the first thing to measure.

## 4. Order of work and tests

1. Prototype in Python on dumped seasons (`power_balance_check dump`): share of congested hours for the fleet of today and for the largest fleet
   the parks allow. Stop here if it is near zero.
2. `power_balance/grid.rs`: cuts, the hourly solution, the stores. Tests: energy closes in every state; lines without a limit give the
   one-node balance bit for bit; zero capacity gives nine separate balances; the cost is never below the one-node cost.
3. Against `balance_lp.py` extended by regions: cost within 1 % on the test seasons.
4. Data tables, opt-in switch, then the lever and the map of the lines.

Open: the split of the exchange by border, the load key, thermal plants per state, the licence of the line data, and whether prices per state appear in the
game at all (Austria has one price zone; the operator pays for redispatch instead).

## 5. Evidence and protocol of the decision (2026-12-27, written before any regional result)

### 5.1 What the record says

All sources read on 2026-12-27. The terms of use of apg.at allow its texts and images for "personal, non-commercial and non-public use" only and name no licence
for the data, so nothing of APG is shipped or enters a table of the game; single published figures are quoted here and used for this check only.

| Quantity | Record | Source |
|---|---|---|
| Hours with a measure inside Austria (`AT>AT`) | none before July 2018; 208 in 2018, 1,241 in 2019, 968 in 2020, 406 in 2021, 54 in 2022 | APG, historical data on redispatching 2014 to 2022 (quarter hours, markt.apg.at) |
| Hours with a measure on the border to Germany | 3,523 in 2018, 2,541, 2,023, 2,739, 2,924 in 2022 | the same file |
| Days with redispatch | 237 (2022), 217 (2023), 203 (2024), 215 (2025) | APG press releases of the annual balances |
| Energy of redispatch | 722 GWh (2023: storage plants 366.8, thermal 354.9), 667 GWh (2025, increases) | APG annual balance 2023; APG report on the grid reserve, 13 August 2026 (EPA26), 3.1.4 |
| Cost | about 94 (2022), 141.6 (2023), 84.0 (2024), 87.2 million EUR (2025) | APG annual balances |
| Main causes 2025 and 2026 | the lines St. Peter - Pleinting and St. Peter - Altheim (Germany) and the transformers at Zell am Ziller; calls of German operators are the largest part of all measures in Austria | EPA26, 3.1.2 and 3.1.4 |
| Direction | overload from west to east and north to south, driven by trade through Austria from western to south-eastern Europe with little wind in Austria | EPA26, 2 and 4; APG system analysis Q4 2021 to Q3 2023 |
| Corridors inside Austria | Tauern - Weissenbach (both 220 kV systems), Inn valley (220 kV), Danube line St. Peter - Ernsthofen (220 kV) | APG system analysis Q4 2021 to Q3 2023 |
| Known gap of the 380 kV ring | Salzburg line St. Peter - Tauern, 128 km, about 1,000 million EUR, in full service since April 2025 | APG, BMWET |
| Renewable energy curtailed | 9 GWh in March 2026 (mostly run of river), 10.1 GWh in June 2026 (run of river only), 3.0 GWh in August 2026 (mostly wind), none from October to December 2025; wind at most 225 MW (2025) and 440 MW (2026) | APG monthly reports, March and June through trade press; EPA26, 3.1.1 |

No yearly sum of curtailed wind and no transfer capacity between the states was found; APG publishes capacities for the borders of the country only. The capacities
between states are therefore the thermal ratings of `grid_ties.csv` times one security factor `f`. The file gives power for few of the internal measures (most say 0 MW), so
the energy moved inside Austria cannot be tested.

### 5.2 Test

Diagnosis first: the one-node dispatch is the market result of a country with one price zone. An hour is congested when the net positions of the states in that dispatch
exceed the capacity of a cut between two groups of states (section 3, all 255 splits). This needs no solver and gives the lower bound of the energy to move.

- Input: the seasons of a campaign without decisions, hourly balance with prices by year. States share the hourly series of the country by their part in the year's
  consumption and generation by source (Statistik Austria, energy balances of the states), storage by plant capacity, exchange with abroad by the ratings of the lines
  over each border. Transit through Austria is not in the balance and is not added.
- Grid before 2025: the tie Salzburg - Upper Austria counts with one 220 kV double line (983 MVA). The gap lay inside Salzburg, so this puts it at the border of the state, to the
  disadvantage of the one-node model.
- `f` is the only constant. A priori 0.7 (n-1 margin of PyPSA-Eur). Fit: hours of 2019 and 2020. Test, once: 2021 and 2022, and the 24 monthly state balances that APG named for
  March and August to December 2023.

**One node is enough** when, with `f = 0.7`, fewer than 1 % of the hours of each year 2021 to 2023 are congested and the energy to move is below 0.1 % of the consumption, and the same
holds for the fleet of the national grid plan for 2030 (wind 17 TWh, PV 21 TWh a year, OeNIP 2023). Reported beside it, without a rule: the fleet for 2040 (29 and 41 TWh).

**The nine regions pass** when, with the fitted `f`, (a) the congested hours of 2021 and of 2022 are each within 50 % of the record; (b) the hours by month correlate with
r of at least 0.5 over the 24 months; (c) at least 80 % of the state balances have the right sign and their mean absolute error is at most 100 GWh a month; (d) the flow over
the full cut goes from west to east in most congested hours.

If neither holds, the congestion of the record exists but does not follow from what the game simulates; then nothing is built either.

Known before the test: the hours of all years by month (the file was read as a whole) and the state balances. Not known: any result of the regions, except the prototype of section 1
on random hours, whose output was not kept.

### 5.3 Result and decision

Neither rule is met (validation entry 2026-12-27-03). With today's fleet the lines between the states are full in at most 0.3 % of the hours. With the fleet for 2030 they are full in 10 to 15 %, but only on the
way to Vorarlberg and only because the exchange was shared among the borders by their lines; with a free choice of the border no line is full in any hour. Fitted on 2019 and
2020 the regions give 1,471 and 1,671 congested hours for 2021 and 2022 against 406 and 54 in the record.

So this is **not** a proof that one node is enough: the congestion of the record is real (about 85 to 140 million EUR a year for all redispatch). It comes from trade through Austria, from
lines to Germany and from bottlenecks inside states, and the game simulates none of these. A regional grid would show the player full lines that follow from an assumption about the borders.
Therefore no switch, no line as a build action, no storage placement by region and no price by region. The outage model keeps its use of `grid_ties.csv`.

What would reopen the question: hourly flows over each border with a licence that allows derived values (then transit is an input), and a record of internal congestion after 2022 with power and place.
The cost of the test is no obstacle: 1 to 2 ms a season for all splits.

Real projects, for a later stage only (APG slides published by BMWET, file dated 25 June 2026; not in any table): Salzburg line, 128 km of 380 kV and 6 substations, about 1,000 million EUR, in service April
2025; Germany line at St. Peter, 2.5 km of 380 kV and a switching station, about 100 million EUR, April to December 2027.
