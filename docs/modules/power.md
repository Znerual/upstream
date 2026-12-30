# Electricity by region and over the borders (hourly grid not built; states of the record and borders by season built 2026-12-28; fourth round 2026-12-30, section 8)

Stage 4 of the energy extension. The hourly balance (`docs/modules/hydropower.md`, section 4) treats Austria as one node. This note says
what nine regions would add and how to solve them fast enough. **Decision of 2026-12-27: not built** (section 5.3). Sections 1 to 4 are the design
as it stood before the test. Nothing of the grid is implemented; only the hand-over of the hours below is.
A second round with transit, the lines to Germany and one internal bottleneck (section 6) met every rule at the border and failed inside the country: also not built.
The third round (section 7, 2026-12-28) gave up hours and lines. The Energy window now shows the electricity of the nine states for 2005 to 2025, from the record, and the net flow over the six borders by season, which passed its test. A model of the states after 2025 failed two tests and is not built.
The fourth round (section 8, 2026-12-30) read the ENTSO-E Transparency Platform: it has no target for internal lines; the capacities of the borders were replaced by recorded ones, line outages turned out not to be the largest cause of redispatch.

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

Neither rule is met (validation entry 2026-12-27-07). With today's fleet the lines between the states are full in at most 0.3 % of the hours. With the fleet for 2030 they are full in 10 to 15 %, but only on the
way to Vorarlberg and only because the exchange was shared among the borders by their lines; with a free choice of the border no line is full in any hour. Fitted on 2019 and
2020 the regions give 1,471 and 1,671 congested hours for 2021 and 2022 against 406 and 54 in the record.

So this is **not** a proof that one node is enough: the congestion of the record is real (about 85 to 140 million EUR a year for all redispatch). It comes from trade through Austria, from
lines to Germany and from bottlenecks inside states, and the game simulates none of these. A regional grid would show the player full lines that follow from an assumption about the borders.
Therefore no switch, no line as a build action, no storage placement by region and no price by region. The outage model keeps its use of `grid_ties.csv`.

What would reopen the question: hourly flows over each border with a licence that allows derived values (then transit is an input), and a record of internal congestion after 2022 with power and place.
The cost of the test is no obstacle: 1 to 2 ms a season for all splits.

Real projects, for a later stage only (APG slides published by BMWET, file dated 25 June 2026; not in any table): Salzburg line, 128 km of 380 kV and 6 substations, about 1,000 million EUR, in service April
2025; Germany line at St. Peter, 2.5 km of 380 kV and a switching station, about 100 million EUR, April to December 2027.

## 6. Second round: transit, borders and two bottlenecks (protocol of 2026-12-27, written before the final fit and before any look at the test years)

### 6.1 Model

Sources and licences: `docs/research/power-grid-data.md`. The missing causes enter as follows.

1. **Network.** All 220 and 380 kV lines and transformers of Austria (OpenStreetMap through PyPSA-Eur) as a DC power flow with the six neighbours as nodes. Load, wind, sun, hydropower and gas sit at the bus nearest
   to their unit or plant. Before April 2025 the 380 kV line Salzburg - Tauern is replaced by the 220 kV double line. A border is no capacity but a set of lines, and transit is the flow that the neighbours put into them.
2. **Market flow.** The recorded flow contains the effect of the measures. The flow of an element *before* measures is therefore a linear function, fitted by least squares in the hours without any measure, of quantities that
   no measure changes: the scheduled exchange with each neighbour, Austria's load, wind, sun and run-of-river, and Germany's load, wind and sun. Realised thermal and storage generation is banned (finding 1 of the research page).
3. **Two elements**, those that APG names and the record can be compared with:
   - *border*: the lines St. Peter - Germany with Jochenstein, flow from Germany to Austria, plus `k` times the scheduled import from Germany for the German lines behind them. Record: `AT>DE Tennet`.
   - *internal*: Tauern (from April 2025 Pongau) - Weissenbach, flow from west to east. Record: `AT>AT`.
4. **Congestion.** Probability of a measure in an hour: logistic in (flow - capacity) / spread. The spread stands for outages, forecasts and dynamic ratings. Free constants fitted to the record: border `k`, capacity, spread; internal
   capacity before March 2021, capacity after July 2021, spread. Six in all.

After the record the schedules would come from recorded seasons drawn as blocks; that part has no test and is built only if the rest passes.

### 6.2 What was seen before this protocol

- The years 2015 to 2022 of the record in full, and **the form of the model was chosen on 2019 to 2022**: about twenty variants were compared by leaving out one year at a time. This is a departure from "protocol before any fit": the exploration came first, the
  final fit comes after. These years therefore prove nothing. For orientation, left-out years gave area under the curve 0.74 to 0.86 (border) and 0.83 to 0.89 (internal). Trees on all inputs do no better at the border, so the ceiling of these inputs is near 0.8.
- Of 2023 to 2026: the numbers in 5.1 (days, energy, cost, main causes), seven rows of the record of 10 to 12 January 2023 (printed when the export was tried), the hours that EPA26 describes in its text (21 January, 19 February and 1 July
  2025, 23 and 24 January 2026), and the state balances listed in `pipeline/grid_congestion.py` (20 of 2023, 12 of April, May, July and August 2025). The rest of the record of 2023 to 2026 was saved unread; SHA-256 of the files:
  2023 `916e91861f33`, 2024 `3f74b4dbecf7`, 2025 `4a829b412287`, 2026 `8012a8fb7e67`.
- The difference of finding 1 was not computed for any hour after 2022.

**Amendment before the freeze (same day, the test years still unread).** The first fit of the border as written in 6.1 (three constants) showed what the comparison on 2019 to 2022 had said already: with one
year left out this form gives 1.19, 1.55, 0.85 and 0.59 times the recorded hours of 2019 to 2022, so it breaks rule (a) in one year of four, and it has a falling trend where the record rises. The same thirteen drivers with free weights give 1.02,
1.20, 0.96 and 0.80 times, and a larger area under the curve (mean 0.81 instead of 0.80). The border element therefore takes free weights on the drivers of the market flow (fourteen constants instead of three); its direction, rule (d), is still judged by the
market flow at St. Peter. This is sensible because `AT>DE Tennet` also holds calls for lines inside Germany, which the flow at St. Peter alone does not see. The internal element stays as written, its line flow is better than free weights
(0.76 and 1.29 times against 0.68 and 1.44). The rules of 6.3 are unchanged.

### 6.3 Fit and test

Fit: 2019 to 2022 (internal without March to July 2021, when the line was rebuilt; the capacity after it so that the expected hours of August 2021 to December 2022 equal the record). Freeze by commit. Test, once: 1 January 2023 to 26 December 2026,
finished measures with the reason load flow, hours in UTC, years and months in local time. **The regions pass when every rule holds:**

| Rule | Limit | In 5.2 |
|---|---|---|
| (a) expected hours of **each** year 2023, 2024, 2025, 2026, for the border and for the internal element | within 50 % of the record | same, one element |
| (b) hours by month over the 48 months, for each element | r at least 0.5 | same |
| (c) monthly state balances that APG named and that were not seen (2024, from September 2025) | right sign in 80 %, mean absolute error at most 100 GWh | same |
| (d) direction: in the recorded hours of each element its market flow runs the way the measure says | at least 80 % | more than half |
| (e) place: in hours with exactly one of the two kinds, the model ranks the right element higher | area under the curve at least 0.7 | new |
| (f) hours: area under the curve for each element | at least 0.7 and above the mean of the same month and hour in 2019 to 2022 | new |
| (g) game: 2023 with load, wind, sun and run-of-river of the game's hourly balance in place of the recorded ones | (a) and (b) for both elements | new |

A year with few recorded hours gets no allowance. If one rule fails, nothing is built in the game.

**Rule (g), settled before the freeze.** A campaign without decisions keeps the recorded schedules as boundary; only the difference between the run with the player's levers and the reference run would move them, by the usual part of every border
(`border_part`). The game counts load and hydropower of the whole country, the public series a part of it, so each of the four quantities gets one factor, the ratio of the sums of 2019 to 2022 (`public_part`). The game's record ends with
its autumn 2023, so (g) covers January to November 2023.

**Frozen:** `data/research/power-grid/frozen-2026-12-27.json` (git-ignored, not in the repository, which is public; sha256 `9bd686ac50824349ddb40a2ab17f0657410b7bd712883ba4f0dc81db259711b7`; the commits of the protocol, the amendment and the freeze are on the local branch `game/power-grid-2`, tag `evidence/power-grid-2`), written by `pipeline/grid_congestion.py fit`. It holds weights derived from the OpenStreetMap network (ODbL) and constants fitted to counts of APG's record: a file for
the check, not for the game. In the years of the fit it meets every rule with the recorded drivers and with the game's drivers, which proves nothing. Seen of the sealed files before the freeze: checksums, column heads and the list of the
borders, states and reasons that occur, without counts.

### 6.4 Result and decision

**Failed, so nothing is built** (validation entry 2026-12-27-21). The border element met every rule on four unseen years: 1,163, 957, 1,784 and 2,414 expected hours against 1,324, 1,104, 1,760 and 2,185 recorded, r 0.83 over 48 months, and as good with the
drivers of the game's own balance. The internal element failed (42 against 363 hours in 2023, r -0.27): after the new conductors of 2021 the internal measures no longer come from Tauern - Weissenbach. The state balances have the right sign in 80 %
but an error of 126 GWh a month (limit 100).

So the first cause that section 5.3 named, trade through Austria over the lines to Germany, is now explained and predictable from open data. The bottlenecks inside the country are not, and a regional grid lives from them: the place of a park or a
store matters only if the right internal line fills. There is no switch, no line as a build action and no redispatch cost in the game.

Needed: the element and the power of each measure and the line outages (ENTSO-E Transparency 13.1.A, 10.1.A/B), hourly output of the large plants (16.1.A), all with the token that the owner does not have yet. A smaller scope is a decision of the
owner: the border alone (hours, power and cost of redispatch against Germany, the Germany line at St. Peter as a work). It was not a passing outcome of this protocol, it would not make the place of a plant matter, and its constants are fitted to
APG's record, whose terms do not allow use in a game; they would have to be fitted again to the open difference of schedules and flows (CC BY).

## 7. Third round: balances of the nine regions by year, borders by season (protocol of 2026-12-28, written before the freeze and before any look at the unseen years)

### 7.1 Why the internal lines and the state balances failed

| Part of round 2 | Cause | What follows |
|---|---|---|
| Internal element | **Record**: APG's file names no element and no power for internal measures; after the new conductors of 2021 the hours come from several unnamed places (section 6.4). **Input**: line outages and switching, the likely causes, are not open without a token. **Use**: the record is non-commercial, so no constant may come from it, and all its years (2014 to 2026) have been read. | It cannot be repaired here: there is neither an open target nor an unseen year. Not tested again. |
| State balances | **Structure**: every state got its share of the country's hydropower, although the game simulates each plant. **Target**: monthly figures from press texts, only for the states that APG chose to name (70 of 162 state months), without a licence. **Power**: with 70 values and 80 % right, the rule on the sign was at its limit; one state (Vorarlberg; the note on `storage`/`pumped_turbine_mw` in `power_balance.toml` says that its plants work in the German control block, so APG's figure may leave them out) carried most of the error. | The plants of a state are added up, and the target is the energy balance of the states (Statistik Austria), complete for nine states and every year. |
| Border to Germany | Passed, but its target (hours) and its constants come from APG's record, and its drivers are recorded hourly schedules, which the game does not have. | See 7.2, last paragraph. |

### 7.2 Scope

**The game will show**, for a country package, the balance of each of the nine states over the last four seasons (consumption, hydropower, wind and solar, thermal plants, biomass and other plants, surplus or need) and the net flow over the six borders by season.
It follows the mix of the country that the game already simulates, so the states add up to it, and the plants that the player builds count in their state.

**It will not show** hours, flows on lines between states, full lines, redispatch, prices by state, or a season's balance of a single state: no open record exists to test them. Monthly figures by state are published neither by Statistik Austria nor, with a licence,
by E-Control. The view says so.

**Internal lines as limits in stated situations** (the Salzburg line, west-east transit) were considered and are not built: published capacities exist for single lines, but the published congestion figures are yearly sums of all redispatch, most of it for lines in Germany, so no
rule could tell a right limit from a wrong one.

**Redispatch against Germany on permitted data.** The difference of scheduled and physical exchange (CC BY) gives the energy by season. On the development years 2019 to 2022 (15 seasons, one year left out) the quantities that the game simulates (net import, flow from
Germany, season) explain it with r 0.13 to 0.47, below the limit of 0.5 of section 6.3; the scheduled import from Germany explains it well (r 0.95 within the seasons), but the game does not simulate trade schedules. This failed on the development data, so no unseen year is spent on it and it is not built.

### 7.3 Model

`H`, `W`, `T`, `B`, `D`: hydropower, wind and solar, thermal, biomass and other generation, consumption of the country in the season (`energy.rs`). `s` a state, `b` a border.

- **Hydropower** `H_s = H (r_s + p_s) / 2`, `p_s = (a_s P_s + k_s N) / sum`: `r_s` mean share of the state in the record, `P_s` output of the simulated plants on its units, `N` small hydropower, `k_s` its part in the state (from the record less the listed plants), `a_s` = 1, or below 1 where the plants alone
  exceed the record (Carinthia 0.87). Half weight for the record share: the best of four forms with one year of 2005 to 2012 left out (118 GWh mean error; plants alone 132, record share alone 134, one factor by state 167). Plants of the player are added to their own state.
- **Consumption and the other sources**: the country's figure times the state's share of the year in the record; after the record the last share (consumption, wind and solar) or the mean of the last three years (thermal, other).
- **Borders** `F_b = Y_b / 4 + c_b,q + g_b (M - Y / 4)`: `Y_b` net import over the border in the record year (after the record its last year), `Y` their sum, `M` net import of the country in the season, `c` a pattern of the seasons (half the fitted one, best of three weights), `g_b` the response of a border to the country's
  net import, from the changes from year to year 1990 to 2012; `sum g = 1`, `sum_q c = 0`.

### 7.4 Years, criteria, power

Development: energy balances of the states 1988 to 2012 (sources by state only from 2005), trade by partner 1990 to 2012, flows by season 2018 to 2022. **Unseen**: the balances of the states **2013 to 2017 and 2024**, trade by partner **2013 to 2017**, flows by season **2015 to 2017**.
The years 2018 to 2023 and 2025 of the state balances entered earlier rounds and the outage model and are not used as evidence, nor are the flows of 2023 to 2026. The simulation is a campaign without decisions from 1988 with the weather of the record. All constants come from development years.

| Rule | Limit | Development data | Power |
|---|---|---|---|
| H1 mean error of the hydropower of each state with more than 1 TWh, simulated country total | at most 12 % | 4.7 to 7.5 % | 0.90 |
| H2 mean error of the split of the recorded total | below that of constant shares | 118 against 134 GWh | 0.95 |
| S1 balance of the states, shares of 2012 carried 1 to 5 years | mean error at most 700 GWh a year, no state above 1,500 | 445 to 618; largest state 982 to 1,337 | 3 of 3 hindcasts |
| S2 surplus or need right | at least 85 % of 45 | 94 to 100 % | 3 of 3 |
| S3 S1 | below the error of the mean balance of the last three years | 445 to 618 against 561 to 695 | 3 of 3 |
| S4 consumption of each state | mean error at most 15 % | largest state 6 to 12 % | 3 of 3 |
| S5 2024 with the shares of 2012 (hydropower by record share: the simulated record ends in 2023) | at most 1,000 GWh, right in 7 of 9 | no hindcast of 12 years possible | unknown |
| B1 flow over each border by season, year known | mean error at most 350 GWh, direction right in 90 % | 259 GWh, 98 % | 1.0 |
| B2 B1 | below a quarter of the year | 259 against 353 | 1.0 |
| B3 flow by year, from 2012, net import of the country known | mean error at most 1,700 GWh, direction 80 % | 1,160 GWh, 93 % | 10 and 11 of 12 hindcasts |
| B4 B3 | below the flows of 2012 unchanged | better in 12 of 12 | 12 of 12 |

The power figures resample the development years or count hindcasts; they are optimistic, because the form was chosen on the same years. S2 and the directions in B are easy (a state rarely changes sides); S3, B2, B4 and H2 are the rules that need the model.

**Decision.** The states are built if H1 to S5 all hold; the borders if B1 to B4 all hold. One failed rule in a part, and that part is not built. The record of all years then enters the game as data; the constants stay those of the freeze.

**Freeze.** `pipeline/power_regions.py fit` writes the constants, the file is committed (all its sources allow it), then `test --open-the-seal` runs once. No change of model, constants or rules after the freeze.

### 7.5 Result of the first test (freeze `a1690491`, one run)

| Rule | Result | Met |
|---|---|---|
| H1 | Styria 13.9 %, Carinthia 11.5 %, the others 2.8 to 5.6 % (limit 12) | **no** |
| H2 | 287 against 324 GWh | yes |
| S1 | 594 GWh a year; Upper Austria 1,602 (limit 1,500) | **no** |
| S2 | 35 of 45 (78 %) | **no** |
| S3 | 594 against 1,027 GWh | yes |
| S4 | largest state 10.1 % | yes |
| S5 | 2024: 1,478 GWh (limit 1,000), 9 of 9 right | **no** |
| B1 | 289 GWh a season, direction 100 % | yes |
| B2 | 289 against 375 GWh | yes |
| B3 | 1,082 GWh a year, direction 100 % | yes |
| B4 | 1,082 against 1,387 GWh | yes |

**The borders pass and are built. The states fail in this form and are not built in it.**

### 7.6 Second form of the states (protocol written before its freeze and before 2018 to 2023 and 2025 were read)

**Diagnosis on the opened years 2013 to 2017 and 2024.** (1) Wind and sun shared one key, but sun is spread over all states and wind stands in two: with one key Burgenland gets 5,600 instead of 3,600 GWh in 2024. (2) The hydropower mixed the level of the record with that of the listed plants; the levels differ by
state and drift (Styria from 8.7 to 10.3 % of the country), only the *deviation* of a year is what the simulation knows. (3) Thermal plants moved between states within a few years, so the last year is as good as a mean of three.

**Second form.** `H_s = H (r_s + p_s(t) - m_s)`, with `r_s` the mean share of the record and `m_s` the mean share of the simulated plants over the last three years that both have; weight 1 of the deviation, no constant fitted to it. Wind and sun have a key each. Consumption, wind, sun and thermal
plants keep the shares of the last year, the other plants the mean of three. In eight hindcasts (last years 2009 to 2016, one to six years ahead) the error of the hydropower falls from 235 to 211 GWh and that of 2024 from about 1,300 to 710 to 830 GWh.

**Two parts, decided separately.**

1. **Years of the record (2005 to 2025): data.** The state shares of the record, applied to the mix of the game. This is no model of the split, so there is nothing to pass; it is built. Reported without a rule: the difference between the game's hydropower by state and the record.
   Before 2005 the record has no sources by state: nothing is shown.
2. **Years after the record: the second form.** Test, once: last year 2017; unseen years 2018 to 2023, and 2025. The rules H1 to S5 of section 7.4 stay as they are, with 54 state years in S2, the mean balance of 2015 to 2017 in S3 and 2025 in the place of 2024 in S5. If one fails, the game shows no figures by state after 2025.

**What these years are worth.** They are not untouched: the state shares of 2018 to 2023 were an input of rounds 1 and 2, and the table of 2025 ships with the outage model. Nobody compared them with this model, and they were not read in this round (the file was written by the program and not opened).

**Power.** Of the eight hindcasts H1 passes in 3 (limits: Styria before 2013, Carinthia in the dry year 2017), S1 in 7, S2 in 4 (0.74 to 0.89 of the state years), all of them with a last year of 2013 or later, and H2, S3 in all, S5 (one year, 2024) in 5 of 7. All rules together would hold in one hindcast of eight. So the test is hard to pass; the limits are those of 7.4 and are not changed for it.

If the form passes, the constants of the game come from the same program with the last year 2025 (hydropower 2023, the end of the simulated record).

### 7.7 Result of the second test (freeze `667015d2`, one run) and decision

| Rule | Result | Met |
|---|---|---|
| H1 | Carinthia 12.2 %, the others 1.4 to 3.9 % (limit 12) | **no** |
| H2 | 165 against 267 GWh | yes |
| S1 | 635 GWh a year; Vienna 1,545 (limit 1,500) | **no** |
| S2 | 48 of 54 (89 %) | yes |
| S3 | 635 against 672 GWh | yes |
| S4 | largest state 5.3 % | yes |
| S5 | 2025: 805 GWh (limit 1,000), 7 of 9 right | yes |

Both misses are narrow, and both count. **The states after the record are not built.** All state years of the record are now spent: a third form could only be tested on 2026 and later.

**Built** (switch `enabled` in `regions/austria/power_regions.toml`, on):

- `sim/upstream-game/src/power_regions.rs`: the shares of the record applied to the seasons played, and the flow over each border with the constants of the first freeze. After 2024 the border flows start from that year; the test covers that case only as B3 (1,082 GWh a year from a record five years old at most).
- `sim/upstream-godot/src/power_regions.rs`: `UpstreamActions.power_regions()` and `power_unit_states()`. The figures are worked out from the saved seasons when the window asks (27 microseconds), so nothing is added to a season or a save, and a save made before shows them at once.
- `frontend/scripts/energy_regions.gd`: the section "Federal states and borders" of the Energy window, and the balance of the states as colours on the map. Before 2005 and after 2025 the window says why there are no states, before 1990 why there are no borders. Packages of a catchment have no section.
- Under "Lines inside the country", from 2026 on: the Salzburg line as history and one sentence on congestion with the quoted figures of section 5; nothing of it is simulated (`docs/design/power-states.md`, section 8). The states and these lines carry the mark "From the record" (`docs/design/feature-classes.md`).
- Tables: `power_states.csv` and `power_borders.csv` in `regions/austria`, written by `pipeline/power_regions.py tables`.

**Links.** Hydropower and consumption come from the season's mix, so weather, the economy and laws act on the states and borders through it; the player's plants and parks count in their own state. The cooling water of power stations (`water-use.md`, Works) has no link: a station short of water
does not lower the thermal generation of the mix, and the split of thermal generation follows the record. Nothing acts back from the states or borders on the game.

**Game against the record** (Austria from 1988 without decisions; no rule). Hydropower of a state is 178 GWh a year off in the mean of 2005 to 2025 (4 % in every state, the error of the country's total), its balance 169 GWh. The flow over a border is 83 GWh a year off in the mean of 1990 to 2024
(Germany 201), which is the error of the net import of the country alone, because the year of each border is the record.

## 8. Fourth round: records of the ENTSO-E Transparency Platform (protocol of 2026-12-30, written before the freeze and before any look at the years from 2022 on)

### 8.1 What the platform holds, and what follows for the grid

Fetcher `pipeline/entsoe_download.py`, reader `pipeline/entsoe_records.py`, inventory by year in `docs/research/power-grid-data.md`. In short:

- **There is no target for the internal lines.** The internal measures of Austria (13.1.A) name one placeholder, "Virtual Internal Line APG", in all 573 measures of 2018 to 2021, and 98 % of them carry 0 MWh. Element and power, for which rounds 1 to 3 waited, are not in the record.
  **The question of the internal lines is closed on this source**; sections 5.3 and 6.4 stand.
- Redispatch towards TenneT has its energy from July 2018 on (1,620 GWh in 2019, 1,301 in 2020, 2,478 in 2021 as published), before that 0. The element is a placeholder or "-" in 97 % of the measures.
- Outages of lines (10.1.A/B) are listed only where they cut the exchange with a neighbour by 100 MW or more. They name real lines on both sides of the border, nearly all are planned.
- Outages of thermal plants (15.1.A/B) are complete enough for a test: nine large plants with start, end and power by unit. The record gives a code for the reason and never says "cooling water".
- Costs (13.1.C) are complete by month from 2015 on.

### 8.2 What is tested

| Part | Mechanism of the game | Record | Fit | Unseen |
|---|---|---|---|---|
| K | Heat rule of the outage model (`[heat]` in `outage.toml`): 30 % of the thermal power of a state stands still when its river is above 28 °C and below 30 % of its mean flow | forced outages of the plants on the Danube (Simmering, Donaustadt, Theiss, Dürnrohr to 2019), flow at Korneuburg (eHYD) | summers 2015 to 2021 | summers 2022 and 2023 (the river record ends there) |
| V | The hourly balance counts the whole thermal fleet as available in every hour | outages of nine thermal plants, planned and forced | 2015 to 2021 | 2022 to autumn 2026 |
| L | "Line outages are the likely largest cause this model cannot see" (rounds 2 and 3) | hours of redispatch towards TenneT; days with a line or transformer near St. Peter out of service | October 2018 to 2021 | January 2022 to November 2026 |
| I | `import_capacity_mw` = 7,400 of the hourly balance and the outage model, of which 2,500 for five borders is an estimate without a source | capacity offered day ahead by border (11.1.A) and physical flows (12.1.G) | October 2018 to 2021 | January 2022 to November 2026 |

Not tested, with the reason: internal lines (no target, above); redispatch against Germany as a part of the game (every year of its hours has been read in rounds 1 and 2, the game does not simulate the trade schedules that explain it (7.2), and of its energy there are 14 development seasons, on which the mean of the season reaches r 0.53: a rule of r 0.5 would be a coin toss);
the largest unit outage and the black start (no blackout of Austria is on record; a forced outage of the largest block, 834 MW, is a ninth of the import capacity, so the balance covers it); weather outages of the outage model (the platform lists no line of the distribution grid).

**Fleet.** V and K use the fleet of 2021: a plant closed later would count as available.

**Terms of use.** V and K use items that are not on the platform's list for free re-use (articles 14 to 16). They serve as a check. **No constant that comes from them enters the game, whatever the result.** L and I use listed items (CC BY 4.0).

### 8.3 Rules, power, consequences

Program: `pipeline/power_records_test.py`; `power` prints the figures of the fourth column.

| Rule | Limit | Development years | Chance |
|---|---|---|---|
| K1 forced loss, share of the power not in maintenance, on summer days with the Danube below 1,302 m3/s (lowest fifth of the development summers) less that on the other summer days | upper bound (95 %, blocks of ten days) below 0.15, half of what the rule takes away | 0.044 against 0.019; bound 0.052 | no loss or 0.05 added: passes in 10 of 10 pairs of summers; 0.10 added: 5 of 10; 0.20 or 0.30 added: 0 of 10 |
| V1 share of the fleet available, by season: mean of the same season in the development years | mean absolute error at most 0.15 | 0.094 with one year left out | 0.99 |
| V2 the same error | below half the error of "all of it is available" | 0.094 against 0.277 | 0.97 |
| L1 hours of redispatch a day on days with such an outage over the other days of the same months | ratio at least 1.1, and at most 5 % of all shifts of the outages in time reach it | 1.28, chance 0.09 (17 months compared) | ratio 0.97; the second half misses its limit on the development years themselves, so a miss of L1 leaves the question open |
| L2 share of all hours of redispatch that comes on top on these days | at least 0.10 | 0.075 | 0.24 as in the development years; 1.00 if 3 hours a day more came on top |
| I1 highest net import (export) of an hour | at most the frozen sum of the six borders | import 5,208 of 8,177 MW, export 4,501 of 8,226 MW | near 1: an easy rule, it only finds a sum that is too small. The old 7,400 would pass it too |
| I2 capacity offered over all borders and hours with a value, over the frozen means in the same hours | within 20 % | 1 by construction | 0.95 (import), 0.96 (export) if nothing changed; 0.48 and 0.50 if the capacities fell by 20 %, 0.09 if by 30 % |
| I3 mean of the five borders without Germany in the hours in which all five have a value | nearer to the frozen mean (import 3,294, export 3,340 MW) than to the estimate (2,500 MW) | - | 0.87 and 0.84 if nothing changed; 0.10 and 0.14 if the capacities fell by 20 %, to about the estimate |

The figures of I2 and I3 draw blocks of six months, apart for the part that is fitted and the part that is tested. They assume that three of the five borders (Slovenia, Hungary, Czech Republic) lose their values in June 2022 (flow-based coupling of the Core region), so I3 rests on about half a year,
and I2 mostly on Switzerland and Italy.
**The border to Germany cannot be tested**: its offered capacity ends in March 2020. Its frozen mean, 4,883 MW, is the published long-term capacity (4,900 MW) that the game has already.
L needs at least 24 months with three days of each kind; with fewer, L is open whatever L1 and L2 say. The answers of the later years are longer than those of 2021 (below), so the outages may cover nearly every day.

**What happens.**

- *K passes*: the record holds no loss at the low flows that occurred, so nothing below the rule's own limits needs to be added. The rule itself stays untested (its flow never occurred: the lowest day at Korneuburg since 1996, 557 m3/s, is 30.1 % of the mean) and stays off with the outage model. *K fails*: a limit acts
  earlier than the rule says; the rule is wrong and stays off.
- *V passes*: the balance has a known, tested fault (it counts power that is not there). The remedy needs values with a licence, so the balance stays opt-in and off, and the owner is asked for the licence. *V fails*: the availability is no property of the season, and no such factor is planned.
- *L1 and L2 pass*: line outages belong into any later model of the border; "largest cause" may be said only if L2 reaches 0.30. *L2 fails*: the claim that they are the largest cause is dropped from the research documents. Neither builds anything, because the game has no redispatch.
- *I passes*, import and export each for itself, all three rules: the frozen mean of the five borders replaces the estimate of 2,500 MW beside the 4,900 MW of Germany (CC BY 4.0). It is a sum over borders, so an upper value for what can flow at once. *I fails*: 7,400 stays, marked as an estimate. The balance is off by default, so no campaign changes either way.

**Seen before this protocol.** The development years in full. Of the later years: the cost by month 2015 to 2026 (13.1.C, no part of a test); whether a file of a year is empty; the number of answers a year of redispatch towards TenneT was split into, which grows with the number of measures; the size of every file and the number of answers for the lines towards TenneT (200 outages each at most; one in 2021, two in 2022, five in 2023, four in 2024, three in 2025, at least five in 2026); the installed
capacity of the plants at the start of 2022. The hours of redispatch towards TenneT of 2022 to 2026 are those of APG's record and were read in rounds 1 and 2 (entry 2026-12-27-21), but never set against outages of lines. Border flows of 2018 to 2026 were an input
of round 2; their highest hour was not looked at. The outages of plants and lines after 2021 are otherwise untouched. The program was read again on 2026-12-30 by a second agent, who added the chances of I2 and I3 and the least number of months of L; no year was opened for it.

**Freeze.** `power_records_test.py fit` writes `docs/research/power-grid/frozen-records-2026-12-30.json`, the file is committed, then `test --open-the-seal` runs once. No change of rules, constants or program after it, except a defect that stops the run; such a change is reported.

### 8.4 Result and decision (freeze `f8e72827`, one run)

Years 2022 to November 2026; K summers 2022 and 2023.

| Rule | Result | Met |
|---|---|---|
| K1 | forced loss 0.044 on 81 low days, 0.036 on 163 others; bound of the difference 0.039 (limit 0.15) | yes |
| V1 | mean error 0.075 over 20 seasons (limit 0.15) | yes |
| V2 | 0.075 against half of 0.224 | yes |
| L1 | ratio 1.32, reached by 2.5 % of the shifts (386 days with an outage, 41 months compared) | yes |
| L2 | 0.066 of the hours come on top (limit 0.10) | **no** |
| I1 | highest net import 5,402 of 8,177 MW, net export 5,227 of 8,226 MW | yes |
| I2 | offered over frozen 1.19 (import), 1.01 (export); limits 0.8 to 1.2 | yes, import narrowly |
| I3 | five borders 3,585 (import) and 3,725 MW (export) in 3,814 hours up to 8 June 2022; frozen 3,294 and 3,340 | yes |

- **K.** No loss of power at low flow in the record. The heat rule never reached its own limits (0 days), so it is not confirmed; it stays off with the outage model.
- **V.** The hourly balance counts power that is not there: on average 22 % of the thermal fleet stood still in 2022 to 2026, 12 % in the winters on average (6 to 24 %) and about a third in the summers. The season explains most of it. The remedy needs values with a licence; the balance stays opt-in and off.
- **L.** Outages of lines near St. Peter go with a third more redispatch on the same day, in both periods (1.28 and 1.32), but add only 7 % of the hours. **They are not the largest cause.** The statement of rounds 2 and 3 is withdrawn. Nothing is built.
- **I.** `import_capacity_mw` is 8,194 and `export_capacity_mw` 8,240 (4,900 for Germany and the frozen means of the five others). Evidence for the other borders than Switzerland and Italy ends in June 2022, when the coupling by flows began. In force only with the opt-in balance:
  net imports 2015 to 2019 rise by 0.1 to 0.2 TWh a year, thermal generation falls by up to 0.1.
  The balance reaches the new limit in 2017 (8,194 MW), while the highest net import on record from October 2018 to 2026 is 5,402 MW: the sum over borders is an upper value, and the balance imports too much in its highest hours. That was not a rule of this protocol and is an open fault of the opt-in balance.
