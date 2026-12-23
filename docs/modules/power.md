# Electricity grid between regions (design note, not built)

Stage 4 of the energy extension. The hourly balance (`docs/modules/hydropower.md`, section 4) treats Austria as one node. This note says
what nine regions would add and how to solve them fast enough. Nothing of the grid is implemented; only the hand-over of the hours below is.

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
