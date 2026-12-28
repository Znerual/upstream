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

## 4. The model in the game (`sim/upstream-game/src/economy2/passengers/`)

Off by default: `couplings.passengers` in `regions/common/economy2.toml`. Rules with sources: `regions/common/passengers.toml`. One call a season, after the closures of the freight model are known.

**Demand.** The trips of the base year (`pairs.csv`: 1,694 combinations of pair and market) grow with people and jobs of the state at both ends and with real GDP per head (up to 1.5 times the base year), and change with the cost by the formula of section 1. How much people travel, and by which mode, follows the times they know: half of the remaining difference between the known and the present time, price and number of trains disappears in a year, and a new line begins as the way that existed before it. Those who travel take the way that is fastest now: a timetable and a new line are known at once, dense roads by their usual time.
Railway trips of the base year on a pair whose way in the network takes more than three times the car time, or that has none, ride on lines that the network does not have. They count as other public transport; the network carries the share that follows from the cost (section 7).

**Supply.** `links.csv` gives for each road and railway line its time, load and capacity.

| | Road | Railway |
|---|---|---|
| Unit of the capacity | cars a day, both directions together; a lorry counts as two cars | train paths a day in one direction |
| Load in 2024 | count of the station on motorways and expressways (102 of the 213 lines have a count, roads and railways together), else the rule | passenger trains and goods trains of the tables |
| Change of the load | trips of the matrix on this line; the counted cars that the matrix does not hold (short trips, transit, foreigners) follow all car trips | passenger trains by the timetable, goods trains with GDP |
| Time under load | BPR, 0.27 and 2.45 | longer by 0.002 u / (1 - u) (section 10.1), and a full train feels longer from 60 % of its seats |

The capacities are estimates by class of line (lanes; single, double or new track), raised where the count is higher. They are not records.

**Agreement with the freight model.** The passenger table owns the capacity of a line in the two units above. Both models use the same line identifiers, and the freight model keeps its own tonnes. In a season the order is: the freight model finds the closures; passengers travel with them; goods trains without a path are reported (`freight_without_path`) and do not yet change the freight.

- **Times.** Since section 11 the time of 51 of the 55 railway lines at home is the mean of the trains in the timetable of 2024, plus 3 minutes at a node. Column `time` of `links.csv` says `timetable` or `estimated`; the old estimate stays in `estimated_hours`.
- **Slow lines.** Snow, heat and cold come from the freight model only, with its limits (daily mean at the height of the line from 24.1 and 26.1 °C, and down to -8.6, -13.6 and -18.6 °C). An own rule for hot and cold days existed here until 2026-12-26; it is gone, because on years held out from the fit the limits of the freight model find the number of hot days better (this one gave half of it).
- **Less capacity.** The freight model asks `Passengers::crowding` how much longer a line takes with a share of its capacity, in the traffic of the season before (of the base year in the first season). The answer is in the speed of the slow line, and the travellers use the same speed. So goods and persons lose the same time on roads, and nothing counts twice. Passenger trains lose a part of it only: 0 in snow and 0.067 in heat of what goods trains lose (section 11.1), and all of it in cold and on a line that met more than 30 cm of new snow in the season.
- **Lines blocked by snow for some hours** act like a fault: people wait, at most 1.5 h. Nobody changes the way.
- **Limits.** Lorries and cars that leave a closed line do not make the lines slower that take them. A line without a link of the freight graph (new lines) is never slow or closed. The dense traffic is that of a mean day, not of the peak hour.

One owner for each quantity (copy of the table in `docs/research/transport.md`, section 21, which leads):

| Quantity | Owner | Others |
|---|---|---|
| Closures, restrictions by weather, their days | freight, `closures.rs`, `winter.rs`, `transport.toml` | passengers read `ClosureState` |
| Longer ways, waiting and lost output of the freight | freight, `effect.rs`, cause 8 | |
| Longer ways and lost trips of persons | passengers | |
| Condition of a line, backlog, faults and wear; the factor of the condition on faults and on the length of repairs | passengers, `condition.rs` | freight only reads `ClosureState::condition`; the factor acts where the condition lives |
| Repair of railways after floods, and of all lines after debris flows | passengers, `condition.rs`, reported only | the freight books none |
| Repair of flooded roads | flood damage of the game, class `roads`, and the disaster fund | neither model books it; passengers book 0 for it |
| Quality of the winter service | freight, `winter.service`; the law sets it later | its cost: maintenance budget, passengers |
| Capacity of the lines, and time by load | passengers, `links.csv` and `load_factor` | freight gets a function, see below |
| Lorries and goods trains on a line | counts in the passenger table where a line has them (`counted`), else tonnes of the freight over the load of a vehicle | |

**Closures.** Each set of lines closed on the same days is routed once (at most 12 sets a season). Pairs whose way uses a closed line take another way, another mode, or stay at home. Counted are lost trips, changed trips, extra hours and their value.

## 5. Condition, faults and repair

| Part | Rule | Basis |
|---|---|---|
| Condition of a line, 1 new to 0 worn out | falls by `(1 - paid) / life` a year; at full payment it stays. Start 0.73 railway, 0.80 motorway, 0.60 other roads; a new line starts at 1 | railway: condition grade and life from reports; motorway: grade of the pavement; life of roads and start of other roads: **estimate** |
| Need for money | railway 1,780, motorways 874, state roads 320 MEUR a year | annual reports |
| Backlog | replacement value times the condition missing to 1 | railway value reported; roads **estimate** |
| Broken and buckled rails | random by line and season, from about 60 breaks and 45 buckles a year; more by warming (+38 % a K for buckles, -13 % a K for breaks) and by poor condition: `((1 - c) / (1 - start))^0.32` | counts of Austria, Czech record; the power is the Swedish elasticity of track failures to tonnes, its use on the condition an **assumption** |
| Time lost at a fault | closed as long as Dutch lines by a defective track (median 2.6 h, a tenth over 16 h); a traveller waits at most 1.5 h | record of 755 cases; the waiting time is an **estimate** |
| Snow, hot and cold days | from the freight model (section 4) | `docs/research/transport.md` |
| Repair | flooded railway 0.4, debris flow 0.2 MEUR for a day of closure; a fault 2,500 EUR | first two from single events; the last is the mean of all faults of the ÖBB in 2025 |

A line paid at 70 % loses 0.086 of its condition in ten years on the railway (test `lines_wear_without_money_and_then_break_more`).

**Flooded roads are not paid here.** The game already pays them in the damage class `roads`, partly from the disaster fund. The report therefore holds repair only for flooded railways, for debris flows on railways and motorways, and for faults. All amounts are reported; no budget pays them before phase 2. Phase 2 needs only to set `paid` and to add lines.

**Not covered:** potholes from frost and rutting from heat on roads (no usable record found).

## 6. Results of the Rust model

Example `economy2_passengers` on the tables of the package. The column Rust shows the state before section 11; the figures that moved since are in section 11.1.

| | Record | Prototype | Rust |
|---|---|---|---|
| Base year, car / railway / other, bn person-km | 86.3 / 13.0 / 11.3 (scaled to it) | 86.3 / 13.0 / 11.3 | 86.8 / 12.8 / 11.5 (settled) |
| E1 Arlberg, trips of the matrix | | -15.9 % | -16.0 % |
| E1 Arlberg, all counted persons | -17.9 points | | -9.5 % |
| E2 car person-km 2012 to 2014 / 2016 | +3.3 / +8.5 % | +4.0 / +12.6 % | +4.2 / +10.6 % |
| E3 railway person-km 2019 to 2023 | +9.0 % | +11.2 % | **failed**: +21.4 % settled (section 11.1). The first version gave +12.2 % and passed; since the railway reacts to train-km it does not (section 8.1) |
| E4 Koralm after full adjustment | 7,000, later 10,000 a day | 16,900 (**failed**) | 16,169 (**failed**); 11,207 after the repair of section 7, which is no test any more |

- E1: the matrix holds 60 % of the counted persons at the Arlberg; the game leaves the rest where it is. The stations of the record count everybody, so the fair figure for the game is -9.5 %. It meets the criterion (right sign, within 10 points), but it is little more than half of the record.

**Campaign from 1995, coupling on, against Eurostat** (no protocol was written for this comparison; it is a description, not a test).

| | Record | Game |
|---|---|---|
| Car person-km, 1996 to 2015 | +24 % | +14 % |
| Railway person-km, 2005 to 2024 | +78 % | +37 % |

The game grows about half as fast as the record. Before 2024 it knows only prices, train-km, people and income; faster trains, new stations and the new western line in detail are missing. So the history before 2024 is a rough background, and growth of the railway after 2024 without new lines is probably too low rather than too high.

**Years 2029 to 2036 of that campaign:** 16 to 32 broken and 19 to 42 buckled rails, 0.2 to 0.3 M hours lost by them, up to 0.7 M by closures (2036, 144 line-days of floods and debris flows), 0.1 to 0.7 M on slow lines, 6 to 24 MEUR in all, repair up to 39 MEUR a year. The fullest road is Korneuburg to St. Pölten, at 1.4 to 1.5 of its estimated capacity: no station stands there, so its load is a rule and probably too high.

**Run time of a season** (release, other work on the machine): median 1.2 ms without closures (budget 1 ms, slightly over), 3.5 ms with 4 closures (5 ms), 6.9 ms with 40 (20 ms).

## 7. Why the Koralm line was too full

The error was looked for with the result known. The repairs below follow from errors in the model and none of their constants was set by the Koralm figure, but **the Koralm line cannot count as a test after this.** Script `base/koralm.py`.

**Where the 16,938 passengers of the prototype came from.**

| Part | Before the line | After it |
|---|---|---|
| Daily trips Wolfsberg to Graz | 922 | 7,372 |
| Long trips Graz to Klagenfurt | 372 | 1,366 |
| Long trips Vienna to Klagenfurt | 1,078 | 1,254 |
| All others | 5,245 | 6,946 |

**Cause 1, the level: a wrong base trip.** A node stands for a region. The base year put 922 railway trips a day on Wolfsberg to Graz, where the railway of the network took 276 minutes against 53 by car. Nobody rides that way; the trips belong to lines that the network lacks. When the new line cut the way to 25 minutes, the model multiplied them by eight. In all of Austria 8,731 of 291,547 railway trips a day between nodes
are of this kind (more than three times the car time, or no way at all), so every new line of the player between two such nodes would have had the same error.
*Repair:* these trips count as other public transport, and the railway share of such a pair follows from its cost, with the share at equal cost taken from the pairs whose railway takes at most 1.5 times the car time. A first railway between two nodes gets its riders by the same rule; before, it would have had none. The limit of three does not matter: with two and four the result is 11,191 and 11,207.

**Cause 2, the first months: the delay acted on the way.** The new line was "known" as slowly as a new price, so even those who already travelled from Graz to Klagenfurt kept to the old way. With cause 1 repaired the line had 407 passengers in its first season. *Repair:* travellers take the fastest way at once, and only the amount of travel is delayed.

| Passengers a day | First season | After 1 year | After 2 | After 3 | Settled |
|---|---|---|---|---|---|
| Before | 1,987 | 2,980 | 6,667 | 11,592 | 16,169 |
| Cause 1 repaired | 407 | 642 | 3,305 | 7,408 | 11,207 |
| **Both repaired** | **7,067** | 7,324 | 8,647 | 9,630 | 11,207 |
| Record | about 7,000 (first half year) | about 10,000 | | | |

**What was looked at and is not the cause** (prototype, one change each): no new trips at all 13,190; access longer by 15 and 30 minutes 15,770 and 14,871; the trains stop everywhere and take 60 minutes 15,066; elasticity 1.2 for 1.6 13,204; half of the long-distance market 12,207. Each lowers the figure, but none has a reason of its own, so none was changed.

**What stays open.** The size of the long-distance market is a rule, and it carries most of the line. The rise within the first year is slower than in the record (+4 % against +40 %). The figures of the record are press figures of the operator, and a passenger group names up to 15,000 on single days. An independent test needs another new line with counts before and after: the western line of 2012 or a Swiss one. It should come before phase 2 shows the player
a number of passengers; until then effects of new lines are shown as uncertain.

## 8. Growth of travel: protocol (written before the runs)

The game grows about half as fast as the record (section 6). **The level comes from the record of 2024, so the growth is what the model must get right.** The yearly series were seen before this protocol was written; the split into periods is therefore a check for overfitting and not a blind test.

**Record.** Car person-km: Eurostat `road_pa_mov`, 1990 to 2007 and 2012 to 2017 (years between are missing); 2019 and 2024 from the modal split `tran_hv_psmod` (marked as estimated by Eurostat). Railway person-km: `rail_pa_typepas`, 2004 to 2024. It jumps by 13.8 % from 2007 to 2008, in domestic travel by the same share, while train-km grow by 3 %: probably a change of the survey, so no comparison goes across 2007/2008.

**Input for this check.** Recorded people, real GDP per head, prices and train-km (Eurostat, ÖAMTC), not the values of the game, so that an error of the model of travel is not mixed with one of the economy. The game's own path is compared with the recorded input separately.

**Terms, looked at one by one** (each switched off alone, and alone on): people, income, fuel price, fares, train-km, opened lines, density of the traffic. **Candidates for a repair, each with a source before it is used:** (a) elasticity of railway travel to train-km; (b) elasticity to income by market; (c) cars per head (`road_eqs_carhab`), which the model lacks; (d) lines opened before 2024 that are missing in `openings.csv`; (e) trains inside a node, which have no waiting time so far; (f) the train-km before 2004, which have no record and stand still.

**Periods.** Fit: car 1996 to 2007, railway 2008 to 2015. Test: car 2012 to 2017 and 2017 to 2024, railway 2015 to 2019 and 2019 to 2024 (2020 to 2022 left out: pandemic). A constant that the literature fixes stays there; at most one constant for each mode is fitted, inside the range of its sources.

**Criterion.** In each test period the growth in percent is between half and one and a half times the record, and the mean yearly error is below 0.7 percentage points. The four natural experiments of section 2 except Koralm are run again and must still pass.

### 8.1 Result

Growth over the period in percent, with the recorded input. The railway now reacts to train-km with an elasticity of 0.67 (Paulley et al. 2006), candidate (a). Nothing was changed after the test periods were read.

| Mode | Period | Use | Model | Record | Criterion |
|---|---|---|---|---|---|
| Railway | 2004 to 2007 | outside the protocol's periods | +10.1 | +8.3 | |
| Railway | 2008 to 2015 | fit | +14.8 | +18.0 | |
| Railway | 2015 to 2019 | test | +8.9 | +11.6 | passed |
| Railway | 2019 to 2024 | test | +18.3 | +12.8 | **failed**: size within the limits, mean yearly error above 0.7 points |
| Car | 1996 to 2007 | fit | +12.1 | +14.2 | |
| Car | 2012 to 2017 | test | +9.3 | +10.3 | passed |
| Car | 2017 to 2024 | test | **+3.4** | **-2.1** | **failed: wrong sign** |

- **Klimaticket (E3) fails.** Railway person-km 2019 to 2023: +21.2 % settled, about +13.5 % with the delay of the game, +9.0 % in the record. The size with the delay is right within a factor of two, the settled one is not. The probable cause (inferred, not isolated) is the strong reaction to train-km on top of the reaction to the fare. It stays as it is: every constant that would repair it would be set on the test.
- **Car travel 2017 to 2024 has the wrong sign.** Eurostat estimates the person-km of these years; the official vehicle-km of cars grew by 2.1 %. The two records disagree, so the size of the miss is uncertain, but the model is above both. Working from home explains about 0.3 % and was rejected as a repair, and so were cars per head.
- **Evidence after the fact, not used for any constant.** (1) The survey that accompanied the ticket (infas, KlimaTicket report 2023/24): holders travelled about 2.9 bn person-km by railway in 2023; without the ticket 22 % of the trips would have been made by car and 8 % not at all. As shares of the distance this would be about 0.9 bn person-km, or 6 to 7 % of all railway travel (own estimate; the share is of trips and is self-reported). (2) Statistik Austria, holiday trips of residents by main means of transport: railway 11.2 % in 2021, 15.3 % in 2022, 15.1 % in 2023, 13.6 % in 2024, 15.2 % in 2025; car 62.9 % in 2019 and 59.3 % in 2025. Both speak for a smaller effect of the ticket than the settled one of the model, and for a fall of the car's share on long trips that the model lacks.

**Verdict.** Growth to 2019 is repaired. The time since 2019 is not: the railway grows too fast and the car does not fall. The base year of 2024 comes from the record and is not touched by this; statements on a cheap ticket must be shown to the player as uncertain, with the model at the upper end.

## 9. Second test of a new line: protocol (written before the counts were looked up)

| | Chosen | Count | Reason |
|---|---|---|---|
| N1 | New western line Vienna to St. Pölten with the Lainz tunnel, December 2012 | railway passengers over the limit of Vienna by corridor, cordon surveys of 2010 and 2014 (Planungsgemeinschaft Ost) | the only new line in the tables with a survey before and after by corridor; the other corridors serve as control |
| N2 | Unterinntal, Kundl to Baumkirchen, December 2012 | railway passengers at a section or stations between Wörgl and Innsbruck before and after, if published | a line on an existing corridor: tests the change of time and trains only |
| N3 | First-year response | passengers in the first, second and third year after the opening: station Tullnerfeld (2012) and the Lötschberg base tunnel (2007) | shares of the settled figure; no use of Koralm |

The files of the cordon surveys were used before for the total of all corridors in 2022; the figures by corridor of 2010 and 2014 were not compared. Nothing is known yet about N2 and N3.

**Model.** N1: persons a day on the railway lines between Vienna and St. Pölten and Tulln, with the line and without it, two years after the opening, all other input as in 2014. N2: the same for Wörgl to Innsbruck, with the published change of travel time. N3: share of the settled reaction reached after one, two and three years.

**Criterion.** N1 and N2: right sign, and the additional passengers between half and twice the record (record: change of the corridor less the change of the others). N3: the share after one year within 15 percentage points of the record. If a count cannot be found, that is reported as such, and no other line is put in its place after the fact without saying so.

### 9.1 Predictions (written and committed before the counts were read)

Model of 2026-12-26 with the elasticity to train-km of section 8, recorded people, income, prices and train-km from 1996 on, tables of the package. Persons a day on the railway between Vienna and St. Pölten, both directions.

| | Without the new line | With it | Added |
|---|---|---|---|
| 2010 | 32,200 | | |
| 2013 | 33,262 | 41,850 | 8,588 |
| 2014 | 33,841 | 44,085 | **10,245 (+30 %)** |
| 2016 | 34,758 | 46,597 | 11,839 |

- **N1.** The corridor grows by 37 % from 2010 to 2014, the other railway corridors of Vienna by 7 to 8 %: 30 points more.
- **N3.** With the inputs of 2024 in every year the new line adds 71 % of the settled number in the first year, 84 % in the second, 91 % in the third.
- **N2.** No published change of the travel time Wörgl to Innsbruck was found, only the statement that the new line relieves the old one. Without it there is no prediction; the test is not made unless one turns up.

### 9.2 Result (counts read after the commit of 9.1)

**N1 passes.** Cordon survey, persons on a working day into Vienna, 5 to 24 h, railway only (Planungsgemeinschaft Ost, 2014, table 19):

| Corridor | 2008-10 | 2014 | Change |
|---|---|---|---|
| St. Pölten | 14,050 | 20,650 | +47 % |
| Klosterneuburg, Stockerau, Mistelbach together (control) | 22,860 | 25,785 | +13 % |

The change above the control is 34 points, or 4,800 persons in one direction and 9,600 in both. The model adds 10,245 (30 points): 1.07 times the record, inside the criterion of half to twice. The corridor Gänserndorf is no control, because its railway was not counted again.

What the test does not show: the count is a working day and the model a mean day, which would put the ratio nearer to 1.2 to 1.3; the entry of the WESTbahn (December 2011) and the paid parking zones in western Vienna fall in the same years and are in the record, not in the model; the model puts nobody on the old line after the opening, while the survey still counts a third of the persons there (local stations that the network does not have).

**N2 was not made**: neither a published change of the travel time nor a count was found.

**N3 is open.** For the Lötschberg only two figures were found (7,600 persons a day before the opening, over 13,000 in 2017; BLS), for Tullnerfeld one (about 5,000 a day in 2018; ÖBB count in a thesis of TU Wien). Neither gives the first year. The predicted 71 % is untested.

## 10. Austrian train runs and timetable: protocol (written before the files were downloaded)

The owner allowed on 2026-12-26 the use of open data whose only condition is accepted terms. Known at this time are only the descriptions on the portal, not the period, the columns or any value.

| File | Provider | Licence | Use |
|---|---|---|---|
| `mmtis_zugfahrten.zip`, "Zuglaufdaten", updated weekly | ÖBB-Infrastruktur AG | CC BY 3.0 AT | delays and cancellations by train |
| `GTFS_Fahrplan_2027.zip` | ÖBB-Personenverkehr AG | CC BY 4.0 | travel time and trains by line |

**Split.** If the runs cover more than 18 months, the first 60 % of the days are for the fit and the rest is the test. If they cover less, odd ISO weeks are for the fit and even weeks are the test. Intervals come from resampled weeks.

| Question | Fit | Test | Criterion |
|---|---|---|---|
| D1: time by load, `rail_delay` (now 0.02, an estimate) | one constant on the fit days, over the lines of the network: mean delay added on a line against its share of the train paths in use | the test days | better than the present value in mean absolute error, and the sign of the slope repeats; else the estimate stays |
| D2: snow, heat and cold on the railway (values of `transport.toml`) | **nothing**: the values belong to the freight model and come from other countries | all days | the Austrian value of each class with at least 20 line-days lies with its interval over the value in use; a miss is reported to the freight model |
| D3: level of punctuality | nothing | all days | share of stops more than 5.5 minutes late against the condition report of 2025 (17.7 % long distance, 5.2 % local), within 3 points: a check that the file is read correctly |
| D4: travel time by line in `links.csv` | nothing | timetable of 2027 | time within 10 % on the lines without a change of the infrastructure since 2024; the misses are listed. The base year stays 2024 |

Not used for the growth of travel (section 8) and not for the Klimaticket test.

### 10.1 Result

**Files.** The runs cover 371 days from 2025-11-17 to 2026-11-22 (2,060,447 runs), so odd ISO weeks are the fit and even weeks the test. A row holds only the first and the last point of a train, planned and actual; no stop between, no cause. Two more timetables of the same provider and licence were loaded after the protocol: 2024 (the base year) and 2026 (the year of the runs).

**A mistake on the way.** The first evaluation of D2 found a place for only 48 of 1,310 codes of operating points, because the file writes them in capitals. Its weather numbers were thrown away. The repaired one places 884 codes. The criteria did not change.

**D3, level of punctuality: long distance failed.** Later than 5.5 minutes at the last point: 25.0 % of trains with a number below 1000 (condition report 2025: 17.7 %), 8.0 % of the others (5.2 %, within 3 points). The file knows only the last point, where delay is highest, the year is another one, and the number is a rough mark of long distance. So the check does not show that the file is read wrongly, but it does not confirm it either.

**D2, weather on the railway: the values in use are too strong for Austrian passenger trains.** Same train against its own calm days; weather from stations within 20 km of the two ends and below 1,200 m; intervals of 95 % from resampled weeks.

| Class | Runs, days | Speed | In use | Share run | In use | Delay added, min |
|---|---|---|---|---|---|---|
| New snow 1 to 5 cm | 10,685, 37 | 0.999 [0.996, 1.003] | 0.99 **miss** | 0.993 [0.977, 1.001] | 1.00 | +0.2 |
| 5 to 15 cm, same day | 3,036, 14 | 0.997 [0.995, 1.001] | 0.98 **miss** | 0.997 [0.993, 1.001] | 0.99 **miss** | +0.4 |
| 5 to 15 cm, next day | 2,917, 14 | 0.991 [0.988, 1.001] | 0.98 **miss** | 0.994 [0.987, 1.002] | 0.99 | +1.7 [0.7, 2.3] |
| 15 to 30 cm, same day | 333, 4 | 0.993 [0.944, 1.008] | 0.97 | 0.993 [0.989, 1.005] | 0.98 **miss** | +1.4 |
| 15 to 30 cm, next day | 327, 4 | 0.998 [0.995, 1.012] | 0.97 **miss** | 0.990 [0.986, 1.004] | 0.98 **miss** | +1.6 |
| Over 30 cm | none | | 0.89 | | 0.95 | not tested |
| Maximum 32 to 34 °C | 41,485, 53 | 0.997 [0.995, 0.998] | 0.98 **miss** | 0.999 [0.996, 1.000] | 0.99 **miss** | +0.4 |
| Maximum over 34 °C | 36,275, 32 | 0.995 [0.992, 0.999] | 0.97 **miss** | 0.995 [0.990, 1.001] | 0.98 **miss** | +0.6 |
| Minimum -20 to -15 °C | 565, 10 | 0.991 [0.977, 1.011] | 0.99 | 0.996 [0.992, 1.004] | 0.98 **miss** | +1.2 |
| Below -20 °C | 8 | | | | | not tested |

The direction agrees (heat and the day after snow slow the trains), the loss of speed is a tenth to a half of the values in use, except in the cold (10 days only), where it agrees. Limits: passenger trains only; a train counts as cancelled only over its whole way; the weather of the two ends is thinned out on long ways; the lines over the high passes are not seen where no station below 1,200 m lies near. Goods trains have less right of way and may lose more. **For the freight model:** the classes up to 30 cm and the heat are upper values for Austria; whether to lower them is its decision. No value was changed here.

**D1, time by load: the estimate of 0.02 is refuted, and nothing replaces it.** Route from the timetable of 2026 by number and planned times. A first matching asked for a stop at every node and found 68,788 runs; the second one also fills the nodes that a train passes, and found 378,804.

| | First matching | Second matching |
|---|---|---|
| Constant fitted on odd weeks | 0.0013 [0.0004, 0.0021] | -0.0005 [-0.0008, -0.0001] |
| The same from the even weeks | 0.0005 [-0.0001, 0.0011] | -0.0007 [-0.0011, -0.0004] |
| Mean error in the test weeks, fitted / 0 / 0.02, min | 2.527 / 2.534 / 3.447 | 3.086 / 3.088 / 4.716 |

By the letter the fitted constant passes, since it beats 0.02 and its sign repeats; but a negative constant has no meaning, and the sign hangs on the matching. What holds in both: the time added beyond the timetable is at most a tenth of 0.02 and cannot be told from zero. Two reasons keep this from proving that load costs no time: the timetable already holds the reserve for busy lines, and busy lines are the better built ones. *Proposed:* 0.002 as the upper end of the measured range, status "estimated", after the change has been run through section 6. Until this is decided the value stays 0.02.

**D4, time by line: failed.** Mean time of the trains against `links.csv`: within 10 % on 16 of 48 lines in the timetable of 2024 and on 17 of 45 in that of 2027; within 20 % on 35 and 33. The sum over the lines fits (2,018 minutes in the table, 1,972 in the timetable of 2024), so the times are not biased as a whole. Between 2024 and 2027 the timetable itself changes by less than 10 % on 38 of 44 lines: the misses are errors of the estimate from speed classes. Largest misses of 2024, table against timetable: Leoben to Bruck 26 / 12, Leoben to Selzthal 68 / 43, Linz to Wels 26 / 17, Wels to Attnang-Puchheim 29 / 21, Wiener Neustadt to Bruck 98 / 83, Vienna to Mistelbach 44 / 74, Mödling to Vienna 13 / 22, Vienna to St. Pölten on the new line 29 / 54 (the mean holds the trains of the old line; the fastest takes 30).
*Proposed:* take the times of the base year from the timetable of 2024 (CC BY 4.0) instead of the estimate. The number of trains cannot come from it: the file holds the trains of one provider, and lines with other operators fall short (Attnang-Puchheim to Salzburg 26 a day and direction against 72 counted).

Scripts: `runs.py`, `d1.py`, `gtfs.py`, `gtfssum.py` in `data/logs/mobility/base/` (not in the repository).

## 11. Times from the timetable, load and weather of passenger trains: protocol (written before the runs)

Decided after section 10.1: (1) the times of the base year come from the timetable of 2024, (2) `rail_delay` falls from 0.02 to 0.002, (3) passenger trains get their own loss of speed by snow and heat. Goods trains keep the values of the freight model.

**Times.** Line covered: at least two trains a day and direction between the main stations of its two nodes, mean of three weeks (from 2024-09-09, 2024-10-07 and 2024-11-04). Time: mean over the trains, plus the three minutes at a node that the table has always held. The new and the old line between Vienna and St. Pölten are told apart by the time of the train (up to 40 minutes: new). Every other line keeps its estimate, and `links.csv` says which is which. Trips by pair are **not** estimated again: they rest on the old times. No constant is changed after the runs; every figure of sections 6, 7, 8.1 and 9.2 that moves is listed, better or worse.

**Weather: what was already seen.** Section 10.1 shows the effect by class over all days. So this split cannot be blind; it can only show whether a value repeats. The effect by half of the weeks or by group of lines has not been looked at.

- **Constant.** One factor `f` by cause (snow of 1 to 30 cm, heat): time lost by passenger trains over the time that the values of the freight model would take from the same trains. Added time = planned way of the train at its own calm mean, times `f` times (1 / speed in use - 1).
- **Runs.** Only trains with a way of up to 60 minutes, since the weather is known at the two ends only. Longer ones are shown beside it and decide nothing. The calm mean of a train is taken inside its half.
- **Fit** on odd ISO weeks, **test** on even weeks. Second split, by line: half of the pairs of end stations (by a hash of their codes) against the other half.
- **Criterion.** In the test weeks the fitted `f` predicts the added time by class with a smaller squared error (weighted by runs) than both `f` = 1 and `f` = 0, and lies within the interval of 95 % of the test weeks (resampled weeks). If `f` = 0 is as good, the factor is still used but marked as not told from zero. If `f` = 1 is better, passenger trains keep the values of the freight.
- **Cold.** From -15 to -20 °C the measured speed (0.991) equals the value in use (0.99): no factor. Snow over 30 cm and cold below -20 °C have no runs: the values of the freight stay.
- **In the game.** The freight report gives for each slow line the days, the mean speed and the least capacity, not the classes. The least capacity tells whether a class outside the tested range was met in the season; then the whole entry keeps the value of the freight. That errs to the side of more loss.

**Two choices made with the new times on the table and before any run of the model with them.** (a) The old line between Vienna and St. Pölten keeps its estimate of 52 minutes: in 2024 only stopping trains use it (64 minutes in the timetable), but in the model it is the only line until December 2012 and the detour afterwards, when fast trains run on it too. The test N1 is run with both. (b) The Semmering tunnel keeps its published saving of 30 minutes against the new time of its line (86 instead of 98 minutes); its time falls from 68 to 56 minutes. The other planned lines keep their absolute times.

### 11.1 Result

**Which lines.** 51 of the 55 railway lines at home take the timetable. Estimates remain for Wiener Neustadt to Eisenstadt (33 minutes), Korneuburg to Horn (81), Vienna to the border at Drasenhofen (61), the old line Vienna to St. Pölten (52, choice (a) above) and all lines abroad. Larger changes, in minutes with the 3 at the node:

| Line | Estimate | Timetable | | Line | Estimate | Timetable |
|---|---|---|---|---|---|---|
| Vienna to Mistelbach | 44 | 77 | | Leoben to Selzthal | 68 | 47 |
| Vienna to Mödling | 13 | 25 | | Bruck to Leoben | 26 | 15 |
| Feldkirch to Buchs | 11 | 22 | | Bruck to Wiener Neustadt | 98 | 86 |
| Innsbruck to Brenner | 31 | 41 | | Klagenfurt to Wolfsberg | 72 | 61 |
| Vienna to St. Pölten, new line | 29 | 34 | | Linz to Wels | 26 | 20 |

The check of D4 for 2024 is no test any more: these times are the timetable. The result of section 10.1 stands as the failure of the estimates (16 of 48).

**Correction of 2026-12-27.** The fuel prices of 2011 and 2022 were missing in `history.csv` and are read now. After it (step 2 below as "before"): railway 2015 to 2019 +8.8 %, 2019 to 2024 +19.6 %; car 2012 to 2017 +9.7 %, 2017 to 2024 +2.6 %; no verdict changes. The Klimaticket line of the table compares autumns; by whole years it is +17.4 %, still failed (`klimaticket.md`, section 11).

**Figures that moved.** Step 1: times only. Step 2: also `rail_delay` 0.002. Weather and faults do not enter these runs.

| Figure | Record | Before | Step 1 | Step 2 | Against the record |
|---|---|---|---|---|---|
| Klimaticket, railway 2019 to 2023, settled | +9.0 % | +21.2 | +20.6 | +21.4 | worse, still **failed** |
| Railway 2004 to 2007 | +8.3 % | +10.1 | +10.1 | +10.2 | worse |
| Railway 2008 to 2015 (fit period) | +18.0 % | +14.8 | +13.7 | +13.8 | worse |
| Railway 2015 to 2019 (test) | +11.6 % | +8.9 | +8.7 | +8.9 | same, passed |
| Railway 2019 to 2024 (test) | +12.8 % | +18.3 | +17.9 | +18.8 | worse, still **failed** |
| Car, all periods | | +12.1 / +9.3 / +3.4 | same | same | 2017 to 2024 still **failed** |
| Koralm, settled, passengers a day | 7,000, later 10,000 | 11,224 | 9,563 | 9,567 | better (no test any more) |
| Koralm, first season / after a year / two / three | 7,000 / 10,000 | 7,030 / 7,831 / 8,853 / 9,636 | 5,878 / 6,644 / 7,582 / 8,261 | 5,876 / 6,645 / 7,584 / 8,262 | worse |
| New western line (N1), added passengers in 2014 | 9,600 | 10,245 | | 9,270 | 1.07 to 0.97, passed; with 64 minutes on the old line 10,980 (1.14), passed |
| N1, added in 2013 / 2015 / 2016 | | 8,588 / 11,241 / 11,839 | | 8,076 / 9,995 / 10,441 | |
| N1 with the inputs of 2024, settled in 2040 | | 17,696 | | 15,798 | |
| Railway in 2094, bn person-km | | 16.5 | 16.3 | 16.8 | |
| Congestion in 2094, M hours | | 47.74 | 47.81 | 47.50 | |

The base year (86.8 / 12.8 / 11.5 bn person-km), the Arlberg (-9.5 and -16.0 %), car travel 2012 to 2016 (+4.2 / +10.5 %), the fullest lines and the goods trains without a path did not move. **No failed check was repaired by the better times, and the growth of the railway fits slightly worse.** The times are kept because they are a record and the old ones a guess; the errors of the growth lie in the demand.

**Weather.** Ways of up to 60 minutes decide. `f`: time lost by passenger trains against the freight values; interval of 95 %; error: weighted squared error in the test part.

| | Split | Fit | Test part | Error with fitted `f` / `f` = 1 / `f` = 0 | Criterion |
|---|---|---|---|---|---|
| Snow, 1 to 30 cm | weeks | -0.06 [-0.40, 0.48] | 0.27 [-0.19, 0.41] | 0.044 / 0.200 / 0.031 | **failed** against `f` = 0 |
| | lines | 0.16 [-0.30, 0.39] | 0.23 [-0.06, 0.35] | 0.009 / 0.253 / 0.030 | met |
| Heat, from 32 °C | weeks | 0.067 [0.021, 0.145] | 0.18 [0.08, 0.26] | 0.011 / 0.544 / 0.027 | errors met, interval **failed** |
| | lines | 0.069 [-0.01, 0.14] | 0.16 [0.08, 0.25] | 0.008 / 0.657 / 0.024 | errors met, interval **failed** |

- **Firm:** the freight values (`f` = 1) are refuted for passenger trains in every split, by a factor of 4 to 80 in the error.
- **Not firm:** the size. For heat it is above zero in both halves of the year but did not repeat; for snow it is not to be told from zero.
- **In use:** snow 0, because the fitted value is negative and a negative loss makes no sense (the protocol did not foresee this case); heat 0.067, the value of the fit. The values of all weeks together, 0.21 [-0.14, 0.36] and 0.12 [0.05, 0.20], would have been chosen after the look at the test part and are not used. Both are marked as estimated: one year of data. What the test values would change is in section 11.2.
- **Not tested:** goods trains, more than 30 cm of new snow in a day, and below -20 °C. There passenger trains keep the values of the freight model.
- Closures and short obstructions by snow, and all days of snow, heat and cold, still come from the freight model.

### 11.2 Values of the faults, and what they do

| Value | Before | Now | Source |
|---|---|---|---|
| Effect of the condition on the number of faults | 1 + 2 (start - c) | ((1 - c) / (1 - start))^0.32 | Odolinski 2019 (VTI working paper 2019:1, table 6): track failures against the tonnes since renewal 0.32 [0.29, 0.35]. That the used-up part of the life behaves like the tonnes is an assumption |
| Effect of the condition on the length of a closure | the same factor | none | no source |
| Length of a closure | 3 to 16 h | 10, 25, 50, 75, 90 %: 0.3, 1.0, 2.6, 7.8, 16.1 h | Rijden de Treinen, 755 disruptions by a defective track, 2016 to 2025. The Netherlands are flat and dense: Austrian closures may last longer. The curve between the points has a mean of 8.7 h, the record 8.1 |
| Repair of a fault | 20,000 EUR | 2,500 EUR | ÖBB 2025: 56.4 MEUR for 22,693 faults of category 1, of all kinds |
| Condition of motorways in 2023 | 0.70 | 0.80 | ASFINAG: mean grade of the pavement 1.8 of 5 (2022) |
| Longest wait, condition of other roads, life of roads | 1.5 h, 0.60, 25 years | same | **no source found** |

**Campaign 2024 to 2033, coupling on, mean of a year** (seed 7, no player action; both columns in the same campaign, so weather and faults are drawn alike).

| | Before (all rules and times of section 10) | Now |
|---|---|---|
| Railway, bn person-km | 13.24 | 13.22 |
| Lost on slow lines, M hours | 3.25 | 3.12 |
| Lost by faults, M hours | 0.273 | 0.306 |
| Lost by closures, M hours | 0.108 | 0.108 |
| Trips not made, thousand | 39.6 | 40.1 |
| Cost of lost time, MEUR | 47.7 | 46.5 |
| Repair of faults, MEUR | 1.20 | 0.15 |
| Backlog of the roads, MEUR | 9,755 | 7,570 |

Car travel (88.96 bn person-km), congestion (103.3 M hours), 30 broken and 30 buckled rails and the repair of flooded lines (5.1 MEUR) did not move. The network of the model holds only a part of the lines of the record, so it has fewer broken rails than the 60 of the record.

**Every value that is still an estimate, halved and doubled** (or as named), one at a time in the same campaign. Shown is what moved; everything else stayed the same in the digits above.

| Value in use | Halved | Doubled |
|---|---|---|
| Longest wait, 1.5 h | faults 0.159, closures 0.083 M hours; cost 44.2 MEUR | 0.574, 0.148; 50.5 |
| Length of a closure by a fault (record of another country) | faults 0.143 M hours; cost 44.3 MEUR | 0.636; 50.7 |
| Broken rails (count) | 14 a year; faults 0.202 M hours; cost 45.1 | 62; 0.484; 48.8 |
| Buckled rails (count; seasons estimated) | 16 a year; 0.242; 45.6 | 58; 0.421; 48.0 |
| Buckles for a K, 38 % | 27 a year; 0.302 | 36; 0.366 |
| Breaks for a K, 13 % | 32 a year; 0.315 | 28; 0.301 |
| Repair of a fault, 2,500 EUR | 0.075 MEUR | 0.30 |
| Repair of a flooded railway, 0.4 MEUR a day | 2.5 MEUR | 10.1 |
| Repair after a debris flow, 0.2 MEUR a day | 0.18 MEUR | 0.71 |
| Condition of other roads in 2023, 0.60 | 0.30: backlog of the roads 9,970 MEUR | 0.90: 5,170 |
| Life of a line, 35 and 25 years | nothing while the need is paid | nothing |
| Condition and faults, 0.32 | nothing while the need is paid | nothing |
| Load of a railway line, 0.002 | 0 instead: nothing | nothing; 0.02: trips not made 40.13 for 40.14 |
| Heat, 0.067 | slow 3.116 M hours | 3.126; test value 0.18: 3.131 |
| Snow, 0 | | test value 0.27: 3.135 |
| Snow and heat as for goods trains | | both 1: 3.276; cost 48.5 MEUR |

With only 70 % of the need paid for ten years: faults 0.318 M hours for 0.306, 64 for 60 broken and buckled rails, backlog of the railway 23,330 MEUR for 17,080. Then the life counts (halved: 0.356 M hours, backlog 29,580; doubled: 0.317, 20,200) and the effect on faults a little (0.16: 0.318; 0.64: 0.355).

**Reading.** The estimates that matter are the longest wait and the length of a closure: each moves the lost time by faults by a factor of two. Even so, faults are a tenth of the lost time on slow lines and 0.3 % of the hours of congestion. None of the values moves the amount of travel. The figures are sums of few events (about 60 a year), from one seed.

### 11.3 Run time

The budget of 1 ms for a season without closures is met on a fast core and was met before; the 1.2 ms of section 6 were read on a slow one. The processor (Intel Core Ultra 7 265H) has cores of different speed, and the process landed on either. Bound to one core, old and new program in turn, other work on the machine:

| Median, ms | No closure | 4 closures | 40 closures |
|---|---|---|---|
| Fast core, before this round (3 runs) | 0.90 | 2.86 to 2.96 | 5.48 to 5.71 |
| Fast core, now (3 runs) | 0.89 to 0.92 | 2.91 to 2.95 | 5.64 to 5.78 |
| Slow core, now (2 runs) | 1.28 to 1.29 | 3.74 to 3.75 | 7.31 to 7.34 |
| Budget | 1 | 5 | 20 |

About 0.27 ms are the second and third round of choice, the rest mostly the search of ways. A search without a sorted queue was tried and was slower (1.07 against 0.92 ms). Proposal: keep 1 ms, read on a fast core, and accept 1.3 ms on a slow one.

## 12. Phase 2: design of the levers (text only, nothing of it is built)

It replaces sections 8.2 to 8.4 of `mobility.md` where they differ. Decided by the owner: a second purse on the recorded path, one government, real lines that open by themselves, free new lines marked as rough.

### 12.1 The second purse

- **Income.** The recorded programme as a share of the GDP, so that it grows with the economy: the federal budget paid 5,668 MEUR for mobility in 2025 (6,592 planned for 2027, 6,726 for 2028), of which 4,184 for the railway. From 2029 the share stays. Vignette (655 MEUR in 2025) and lorry toll belong to ASFINAG and pay the motorways; they are a second line of the same purse, so that a road price of the player has somewhere to go.
- **Spending in the record.** Orders of trains, grants for operation and upkeep, and yearly payments for past investment. The state pays 80 % of an investment of the ÖBB since 2017 as equal payments over 30 years, 100 % over 50 years for the Brenner tunnel; 1.5 bn EUR of such payments in 2025, 2.1 bn in 2030 (Budgetdienst 2025).
- **Rule in the game.** A work is paid the same way: 30 equal yearly payments from the first year of building (50 for a work above 5 bn EUR), at the interest of the game. The player therefore sees a small cost now and a bound budget later. The window shows the sum already bound for each of the next 30 years; that is the real limit of the programme, not the money of the year.
- **Balance.** What the player adds to the recorded path is paid by a general levy that households feel. The water fund never pays for transport and never gets money from it. A player who opens nothing gets the recorded path and no levy.

### 12.2 Works

Prices of the framework plan 2027 to 2032 (annex to III-363 d.B., Parliament), total of the project; cost per km with the lengths of `links.csv` or of the project. A plan is a forecast and not a bill, so the player sees the cost as a range.

| Work | Changes in the model | Cost, record | Time | State of the source |
|---|---|---|---|---|
| New line, long tunnel | new line with time, trains, paths; condition 1 | Semmering 4,370 MEUR for 27 km, 160 per km; Brenner 5,379 | 17 and 23 years | project sums |
| New line, mixed terrain | as above | Koralm about 6 bn EUR for 130 km, 46 per km; Unterinntal 2.4 bn for 40 km, 60 per km | 17 and 9 years | project sums |
| New line, start still to come | as above | Köstendorf to Salzburg 4,319; border at Kufstein to Radfeld 3,138; airport to Bruck 2,420 | 7 to 12 years of building | plan |
| Four tracks | train paths x 2, less time lost by load | Linz to Wels 1,448 MEUR (49 per km of the table); Meidling to Mödling 1,774 (120 per km, in the city) | 8 to 12 years | plan |
| Second track | paths of a double line | Werndorf to Spielfeld 734 MEUR | 9 years | one project |
| Electrification | emissions, running cost, some time | programme 1,309 MEUR | runs since 2018 | **no cost per km found** |
| Stations, regional lines | access time of a state | step-free programme 829, regional lines 1,035 MEUR | runs | **effect on access time not found: estimate** |
| Road capacity, or its reverse | cars a day, time by load | A26 657 MEUR; S10 325 and 362 for its parts | 6 to 10 years, estimate | projects; **no cost per km by class** |
| Free new line of the player | as a new line | 46 to 160 MEUR a km by the share of tunnel | 9 to 17 years | rough, and shown as rough |

All works of the plan for 2040 together: 25.8 bn EUR at prices of 2023 (Zielnetz 2040, draft). It is the natural upper mark for one programme.

### 12.3 Laws

| Law | Changes in the model | Cost, record | Strength in the model and its proof |
|---|---|---|---|
| Trains ordered | train-km against the record | 14.4 EUR a train-km (1.76 bn EUR for 122.2 million, 2025) | elasticity 0.67 (published); limited by train paths, freight loses its paths first |
| Buses and trams | access and waiting outside the main lines | 4.6 EUR a bus-km (Vorarlberg 2022) | **no Austrian figure for the effect** |
| Ticket price | real fare | Klimaticket 2024: 426 MEUR of expense, 244 of revenue | **the model is too strong**: +21.4 % against +9.0 %; the view shows the model as the upper end |
| Road price | cost of a car-km | vignette 655 MEUR in 2025 | elasticity of the cost (published); no Austrian test |
| Maintenance | condition of the lines | section 12.4 | decline from life and share; effect on faults 0.32 |
| Winter service | level of `winter.service` of the freight model | ASFINAG 47 to 56 MEUR a winter | freight model |

Fuel gets no law of its own: the carbon price reaches the pump. Laws keep political capital, sides, delay and compliance of `policies.toml`.

### 12.4 Maintenance share

- **Need** a year, prices of 2024 and 2025: railway 1,780 MEUR, motorways 874, state roads 320. The player sets the share that is paid, railway and road apart, from 50 to 130 %. The record is 86 % for the renewal of the railway (923 of 1,068 MEUR in 2025).
- **Above 100 %** the backlog falls. The condition rises by the same rule, (paid - 1) / life a year, never above the condition of a new line.
- **What 70 % means on the railway after ten years:** 534 MEUR saved a year; condition 0.73 to 0.64; backlog up by 5.9 bn EUR; broken and buckled rails up by 9 %. The money saved is 5.3 bn, so neglect does not pay, but it hardly shows in the travel of these years. That is what the sourced values say; the game must show the backlog, because the delays will not teach it.
- **Missing effect:** slow sections. A grade of 2.1 goes with 88 slow orders in the network of the ÖBB (1 January 2026); one pair of numbers gives no curve. Until a second one is found the model has no lost time by neglect except faults, and says so.

### 12.5 What the player sees

**Before a new line** (map, from node to node):

- time today and with the line, next to the car;
- **riders as a range, never as one number.** The model is run once for the year of opening and once for the settled state. Low end: half of the first season; high end: twice the settled state, the same rule as in the panel of a new line today. Reason: it is the criterion of the tests. The lines with a count gave 0.97 (Vienna to St. Pölten, 2014, a test), 0.96 to 1.37 (Koralm settled against 10,000 and 7,000, repaired with the result known) and 0.8 (Koralm, first season). Two lines do not prove a range, so the text says "rough estimate". For the Koralm line the rule gives 2,900 to 19,100 a day; the press figures are 7,000 and 10,000;
- where they come from: other trains, car, new trips;
- paths for goods trains, before and after;
- cost as a range (plan to plan plus half, an assumption), yearly payment and the last year of it;
- a mark at a free line: "No planner has checked this line."

**Condition** (accessor 16, new; the others stay as they are), one call for the window "Transport":

| Field | Content |
|---|---|
| `need_meur` | need of the year by class: railway, motorway, other road |
| `paid_share` | share in force by class |
| `backlog_meur` | cost of making all lines of the class new |
| `condition` | mean by length and class, 0 to 1 |
| `forecast` | condition and backlog after 5, 10, 20 and 30 years for a given share; a closed formula, no run of the model |
| `faults` | mean number of faults a year at that condition, as a range of 10 to 90 % of the years |
| `evidence` | by class: "measured" or "estimated"; the roads are estimated |

**During play:** the season report names the line with the most lost hours and its cause (closure, snow, heat, fault, load). The budget page shows both purses side by side. News for the opening of a line, for a year in which the bound payments pass half of the purse, and for a condition below 0.6.

### 12.6 Open before the code (decided on 2026-12-27: the recommended answer in all five; `klimaticket.md`, section 9)

1. The Klimaticket error: show the ticket as the upper end (recommended), or leave the law out until a second test exists?
2. Payments over 30 years as in the record (recommended), or the whole cost while building, as with the works of the water fund?
3. Upper limit of the maintenance share: 130 % is an estimate; building capacity has no source.
4. Works on roads without a cost per km: real projects only (recommended), or a rough price as for railways?
5. Effects without a source (stations, buses): leave them out at first (recommended), or estimates with a mark?

## 13. Timetables of all operators: protocol (written before the files were evaluated)

Files of the Mobilitätsverbünde Österreich OG (MVO), taken by the owner on 2026-12-26: railways 2026 (11 operators), Linz Linien, and the associations of Upper Austria, Vorarlberg, Carinthia, Salzburg, Tyrol and Styria for 2027. Seen so far: lists of operators and kinds of vehicle, number of trips, names of some stops. **Not there: the association of the east (VOR: Vienna, Lower Austria, Burgenland).**

They serve as a check. The shipped times stay those of the timetable of 2024 (section 11). A value of the MVO enters `links.csv` only for a line that the file of 2024 does not cover; its column `time` then says `mvo`, so that one filter finds all of them.

| Check | Rule | Criterion |
|---|---|---|
| M1 trains by line | trains a day and direction between the main stations (same rule as the times), railway file of 2026, weeks from 2026-09-07, 10-05 and 11-09, against `own` in `links.csv` | half of the lines within 25 %, median ratio 0.8 to 1.25. A line counts more trains than run its whole length (local trains), so the misses are listed by sign |
| M2 times by line | mean time in 2026 against the table (2024), same rule | 80 % of the lines within 10 %; the others are named. The table does not change |
| M3 lines without a time | Wiener Neustadt to Eisenstadt, Korneuburg to Horn, Vienna to Drasenhofen; the old line Vienna to St. Pölten keeps its estimate (section 11) | at least 2 trains a day and direction between the main stations: the value enters, marked `mvo`; else the estimate stays |
| M4 bus and tram between nodes | direct trips from a stop within 4 km of the centre of one node to one within 4 km of the other; weeks from 2027-03-08, 09-13, 11-08; speed: road km of the model over the mean time. In use: 35 km/h, and 25 minutes for access | median by pair, weighted by the trips of the pair, 28 to 42 km/h; the share of the trips on pairs with no direct vehicle is reported |
| M5 bus and tram inside a node | speed of all trips of the associations, km along the way over the time, weighted by vehicle-km. In use: 20 km/h | 16 to 24 km/h |

No constant changes in this round by M1, M2, M4 or M5; a miss gives a proposal. **The east:** M4 and M5 say "no data" for every pair with an end in Vienna, Lower Austria or Burgenland. These pairs are neither counted as pairs without a bus nor filled with the values of the west, and every share is given for the covered part, with the size of the uncovered one beside it.

**Extension for the east (2026-12-26, written after the file of the VOR had arrived and before it was opened; the results of M1 to M3 were known, those of M4 and M5 for the west had not been read).** All seven associations are now there; the rule "no data" ends.

- **M4, east:** the same rule, weeks and criterion, for all pairs with at least one end in Vienna, Lower Austria or Burgenland. Reported for the west, the east and all together; the criterion holds for each of the three. Pairs with an end in Vienna are listed on their own as well, without a criterion: their trips mostly go by railway or start outside the 4 km around the centre.
- **M5, east without Vienna:** the same criterion, 16 to 24 km/h, for the vehicles of the VOR that have no stop in Vienna.
- **M5, Vienna:** its own case, vehicles with at least half of their stops in Vienna (ids of stops beginning with `at:49`), by underground, tram and bus. The criterion is the same 16 to 24 km/h for the mean weighted by vehicle-km. This mean is **not** the mean of the travellers: an underground train carries many times a bus. So the speed weighted by places (assumed 600 underground, 200 tram, 80 bus) is shown beside it, as an estimate.
- Vehicles with some but fewer than half of their stops in Vienna count in neither group and are given as a number.
- A miss in Vienna only gives a proposal for Vienna only.

**Extension for the railway file of 2027 (written before it was opened; M1 and M2 with the file of 2026 were known: M1 failed with 15 of 49 lines, M2 passed with 40 of 48).** M1b and M2b: the same rules and criteria with the weeks from 2027-03-08, 09-13 and 11-08. They are a second look, not a second chance: the verdict of M1 and M2 stays that of 2026. Used for: which misses of 2026 are lasting and which come from works in those weeks. M3b: a line of M3 takes a value only if both files give one. Also reported: which regional railways each file holds.

### 13.1 Result

| Check | Result | Outcome |
|---|---|---|
| M1 trains by line, 2026 | 49 of 55 lines found; 15 within 25 %; median ratio 0.94 | **failed** (half needed) |
| M1b, 2027 | 48 lines; 18 within 25 %; median 1.10 | **failed** |
| M2 times by line, 2026 | 40 of 48 lines within 10 % (83 %) | passed |
| M2b, 2027 | 40 of 47 (85 %) | passed |
| M3 lines without a time | no direct train on any of the three lines, in either file | the three estimates stay; **no value of the MVO is in the game** |
| M4 bus and tram between nodes, west | 41 km/h weighted median (range 39 to 71) | passed, at the upper edge |
| M4, east | 27.2 km/h (27 to 98) | **failed**, just below 28; one pair, Mödling to Vienna, holds most of the weight |
| M4, all | 27.2 km/h | **failed** by the same pair |
| M5 bus and tram inside a node, west | 28.8 km/h | **failed**: 20 is too slow |
| M5, east without Vienna | 36.1 km/h | **failed**: 20 is too slow |
| M5, Vienna | 18.6 km/h; weighted by places 21.8 (estimate) | passed |

**Trains (M1).** The number of trains in use mixes a count of 2020 by section with a timetable, and the check sees only trains that stop at both main stations. The timetable of 2024 itself has 20 of 52 lines within 25 % and a median of 0.75. So the failure is one of the table and of the check, not of a change since 2024. High misses: Innsbruck to Wörgl 89 trains against 26 in use, Villach to Tarvisio 23 against 4. Low misses: Vienna to Mistelbach 14 against 122, Wels to Ried 5 against 33.
*Proposal, not done:* take the trains by line from the timetable of 2024, counting every train that passes and not only those that stop at both ends. It moves the waiting time, the paths left for goods trains and the load, so it needs a protocol of its own.

**Times (M2).** The misses that both years share: Villach to Klagenfurt +23 to +26 %, Klagenfurt to Judenburg +19, Selzthal to Bischofshofen +14, the border at Nickelsdorf +28 to +34, Wels to Vöcklabruck -16 to -19, St. Pölten to Amstetten -14, Amstetten to Linz -11 to -12. Where local trains were added the mean of all trains rises, so a part of this is the mix of trains and not the line (inferred). Villach to the Karawanks tunnel (+21 %) missed in 2026 only.

**No through trains north of Vienna.** From September 2026 on, and in the weeks of 2027, no train runs through from Vienna main station to Korneuburg and Mistelbach; in January to June 2026 there were 79 and 14 a day and direction. Floridsdorf to Korneuburg keeps its 83. Works on the line through the city are the likely cause (inferred, not looked up). The weeks were fixed before, so the result stays as it is.

**Wiener Neustadt to Eisenstadt** has no direct train in 2026 or 2027, but 22 direct buses a day and direction with 32 minutes. The model has 25 trains there with 33 minutes. The count behind it belongs to the section and probably to trains towards Sopron. *Proposal:* leave the line, mark it as wrong, and settle it with the count of trains above.

**Bus and tram.** Direct vehicles serve 7 of 403 pairs in the west (29 % of the trips) and 16 of 368 in the east (44 %). The rest needs a change, which the check does not see; for them 35 km/h plus 25 minutes stays untested. The speed grows with the distance: 38, 42 and 69 km/h (medians by pair, up to 30, up to 60 and over 60 km of road). One speed for all is too fast for the suburbs of Vienna and too slow for long express lines.
Inside a node the mean of all vehicles is that of country buses outside Vienna. *Proposal:* 20 km/h in Vienna, about 30 elsewhere. The effect should be small, because these times never change in the game and only set how strongly a fare counts (inferred). Weighted by vehicles, not by travellers: town buses with many passengers are slower (Linz 19 to 20, trams of Graz and Innsbruck 15 to 16).

**Which railways the files hold.** Neither railway file has the regional companies. They are in the files of the associations: Graz-Köflacher Bahn and Steiermarkbahn (Styria), Salzburger and Pinzgauer Lokalbahn (Salzburg), Stern & Hafferl (Upper Austria), Zillertalbahn and Stubaitalbahn (Tyrol), Badner Bahn and the lines of the NÖVOG (VOR). The file of 2027 adds the City Airport Train. None of these runs on a line of the model, so the lines miss nothing by it (read from the lists of routes, not tested by line).

**Licence.** The agreement (v1.1) allows copying, changing and passing on, with credit and the same duties for receivers. Section 7d sets a penalty of 20,000 EUR for each breach and also "im Falle kommerzieller Nutzung des lizenzierten Materials"; section 6a ends the licence with the validity of the data, except for statistics, research and development. So a published game should not hold values of these files. Today it holds none: the step `package` prints the number, and a test fails when it changes. The raw files and tables by line stay outside of the repository; the figures on this page are single results of the check.

## 14. Trains by line from the timetable: protocol (written before the count was run, 2026-12-27)

Decided by the coordinator: the trains of a line come from the timetable of 2024 (ÖBB, CC BY 4.0), and every train that passes counts, not only those that stop at both ends (failure M1, section 13.1). Known when this was written: `timetable.csv` (trains that stop at both ends), the counts of 2020 by section, and M1. Not known: any count by the rule below.

**Rule** (`pipeline/passenger_tables.py`, `passing_trains`). Weeks and main stations as for the times (section 11). A stop between two neighbouring nodes gets its place on the line from the mean time of the trains that call at both nodes. Between two calls a train takes the fastest way through the lines of the model; a hop that takes more than twice that time and ten minutes is left out. A train counts at a quarter, half and three quarters of the line; the line gets the median of the three, both directions halved. The two lines Vienna to St. Pölten are told apart by the time of the train (40 minutes), as before.

**Which lines.** All railway lines at home with at least 2 trains a day by this rule. Lines abroad keep their value. A line below 2 trains keeps its value, except Wiener Neustadt to Eisenstadt:
**Wiener Neustadt to Eisenstadt:** with fewer than 2 direct trains a day in the timetable of 2024 the line leaves the passenger model (the freight model keeps it).

| Check | Rule | Criterion |
|---|---|---|
| Z1 against the count of 2020 | new trains against the passenger trains of the Eurostat sections (`rail_tf_ns20_at`), lines with such a count. 2020 had a reduced timetable, so a small excess is expected | half of the lines within 25 %, and the median ratio from 0.9 to 1.3 |
| Z2 sum | train-km of all lines at home in a year (both directions) against 138.5 million passenger train-km of the country in 2024; the model lacks branch lines and city lines | 55 to 100 % |
| Z3 plausible | a line has at least 95 % of the trains that stop at both of its ends | all lines |

**Decision.** The new trains enter `links.csv` only if Z1, Z2 and Z3 hold. Otherwise nothing changes and the failure is recorded. The results of the model do not decide: no value is changed because of them.

**Reported before and after, with the verdicts of the old criteria:** railway 2008 to 2015, 2015 to 2019 and 2019 to 2024, car 2012 to 2017 and 2017 to 2024, the Klimaticket test by whole years, the new line of 2012 (N1), the Koralm railway, the lines with the largest change of trains, goods trains without a path, and the tests T1 and T2 of the ticket (`klimaticket.md`, section 11.3). The prediction of the ticket holders does not depend on trains and stays. A test that fails afterwards is reported as failed.

**Bus and tram inside a node** stay at 20 km/h. The miss of M5 (28.8 km/h in the west, 36.1 in the east without Vienna) is a known limit. Its figures come from files of the MVO, and no value derived from them enters the game (licence, section 7d). An open source that could settle Vienna: the timetable of Wiener Linien (GTFS, data.gv.at, CC BY 4.0). For the other towns no open file has been confirmed yet.

### 14.1 Result (run once, 2026-12-27)

| Check | Result | |
|---|---|---|
| Z1 against the count of 2020 | 20 of 44 lines within 25 % (22 needed); median ratio 1.12 | **failed** |
| Z2 sum | 87.7 million train-km, 63 % of the country (in use: 83.7) | passed |
| Z3 plausible | fails on Vienna to Kittsee (2 trains against 18 that stop at both ends) and the old line Vienna to St. Pölten (0.5 against 32) | **failed** |

**The trains by line stay as they are.** The rule sees what the old one missed: Bruck to Wiener Neustadt 55 trains instead of 32 (50 in use), Amstetten to Linz 60 instead of 24 (62 counted), Gleisdorf to Heiligenkreuz 22 instead of 3. Around Vienna it fails, probably for three reasons (read from the figures, not looked up in the timetable):

- Two lines that share stops or ends take each other's trains: the old and the new line to St. Pölten, Kittsee and Nickelsdorf.
- The city railway counts for the line beside it: Vienna to Korneuburg 297 trains against 88 in use, Mödling to Vienna 270 against 190.
- Trains that start at another station of Vienna than the main station have no way: Vienna to Drasenhofen 0 against 30 counted.

It was not repaired, because the repair would be fitted to the check. *Proposal for a new protocol:* places of the stops from the coordinates and the course of the line, and counts at a fixed section outside of the city, tested on lines not named here.

**Wiener Neustadt to Eisenstadt** has no direct train in the timetable of 2024 either, so the line has left the passenger model (decision of the coordinator; it does not depend on Z1 to Z3). The freight model keeps it. What moves:

| | With the line | Without |
|---|---|---|
| Koralm railway, settled, passengers a day | 9,567 | 9,555 |
| New western line of 2012 (N1), passengers added in 2014 | 9,287 | 9,341 |
| Vienna to Bruck an der Leitha, persons a day in 2014 | 5,178 | 7,027 |
| Railway 2008 to 2015 | +13.8 % | +13.9 % |
| Railway travel of 2034 | 14.0 bn | 13.9 bn person-km |
| All other growth figures, and all verdicts of sections 5 to 11 and of the ticket tests | | same |

Trips between the two towns that the matrix gives to the railway now take the way through Bruck an der Leitha and Vienna, and their number in the base year stays the same.

## 15. Bus and tram inside Vienna: protocol (written before the timetable was evaluated, 2026-12-27)

**Question.** Is the 20 km/h in use for bus, tram and underground inside a node right for Vienna? Source: timetable of Wiener Linien (GTFS, data.gv.at, CC BY 4.0), file of 21 December 2026. Seen: the list of its files. Known: check M5 with the files of the MVO, 18.6 km/h by vehicle-km and 21.8 by places (section 13.1), so this repeats a known result with a source whose values may enter the game; it is no unseen test.

**Rule.** All trips of the week from Monday 2027-01-11 if the calendar covers it, else of the last full week that ends before 24 December 2026. Speed of a trip: length of its shape between the first and the last stop over the time between them, stops included. Mean weighted by vehicle-km (sum of km over sum of hours), by underground, tram and bus and for all; beside it the mean weighted by places (600, 200, 80). Trips without a length or with a time of zero are left out and counted.

**Criterion** as for M5: 16 to 24 km/h for all vehicles by vehicle-km. If it holds, 20 km/h stays, for Vienna with an open source. If not, a value for Vienna only is proposed and not built. Other towns stay a named limit.

### 15.1 Result (run once, 2026-12-27)

Week from 2027-01-11, 223,542 trips, none left out.

| | km/h | Trips |
|---|---|---|
| Underground | 31.9 | 18,862 |
| Tram | 15.6 | 62,924 |
| Bus | 17.3 | 141,756 |
| **All, by vehicle-km** | **18.1** | criterion 16 to 24: **passed** |
| All, by places (estimate) | 21.6 | |

**20 km/h stays** and has an open source for Vienna now; the files of the MVO gave 18.6 and 21.8. For every other town the value is still untested by a source that may enter the game (known miss of M5, section 13.1).

## 16. Trains by line, second protocol (final form, 2026-12-27; evaluated in 16.1: **failed**)

Replaces the rule of section 14, which failed around Vienna. It was written before anything of it was run.

**Rule.** Timetable of 2024 (ÖBB, CC BY 4.0), the three weeks of section 11. Every stop has its coordinates from `stops.txt`, every line its course from the open network of the ÖBB (GeoNetz 12-2024). A stop belongs to a line if it lies within 500 m of the course; its place is the km along the course. Each line gets **one section** where trains are counted: the two neighbouring stops of the line with calls in the timetable that lie nearest to its middle by km, both at least 10 km from the centre of a node with more than 200,000 people where the line is long enough. A train counts if it calls at stops of this line on both sides of the section, one after the other in its own list of calls. Lines that run side by side (both courses within 500 m of the section) are told apart by the calls that lie on one course only; a train without such a call goes to the faster line if its speed between the two calls is above 130 km/h, else to the other. The count is the mean day of the three weeks, both directions halved.

**Lines for the verdict.** All lines at home with a count of 2020 except those named in section 14.1 (Vienna to St. Pölten old and new, Kittsee, Nickelsdorf, Korneuburg, Mödling and Drasenhofen; Bruck to Wiener Neustadt, Amstetten to Linz, Gleisdorf to Heiligenkreuz): their misses shaped this rule. They are reported apart.

| Check | Criterion |
|---|---|
| Z1 against the count of 2020 | half of the lines within 25 %, median ratio 0.9 to 1.3 |
| Z2 train-km of all lines at home | 55 to 100 % of 138.5 million |
| Z3 at least 95 % of the trains that stop at both ends | all lines but at most one in twenty |
| Z4 a line without a section by this rule | at most 10 % of the lines; they keep their value |

**Decision.** The new trains enter only if all four hold; then everything in the list of section 14 is reported before and after. It is run once. The results of the travel model do not decide.

### 16.1 Result (run once as written, 2026-12-27; Z2 and Z3 failed)

| Check | Result | |
|---|---|---|
| Z1 against the count of 2020, 36 lines | 20 within 25 %; median ratio 0.96 | passed |
| Z2 train-km of all lines at home | 72.4 million, 52 % of the country (55 asked for; in use 83.7 million) | **failed** |
| Z3 at least 95 % of the trains that stop at both ends | 7 of 54 lines miss (3 allowed) | **failed** |
| Z4 lines without a section | none | passed |

**The trains by line stay as they are.** The misses of Z3 are Feldkirch to Dornbirn (46 of 82 trains), Feldkirch to Buchs, Spittal to Villach, Klagenfurt to Wolfsberg, Vienna to Bruck an der Leitha (0 of 65), Linz to Wels (57 of 81) and St. Pölten to Amstetten (24 of 51). Cause, read from the lines: the rule asks for calls at stops of the line on both sides, one after the other. A train that passes a line without a call on it is not counted, and that is every fast train whose stations before and after lie beyond the ends or whose line runs on tracks beside the course. Vienna to Bruck lost its trains to the line to Kittsee, which has the same course and more stops of its own.

**An error of the program, not of the rule, was repaired in between.** The first run took the direction of the edges in the network file as given, so the courses came out about twice as long as the lines (Feldkirch to Dornbirn 69 km for 24); it gave Z1 17 of 36, Z2 42 %, Z3 20 misses, also a failure. The second run turns each edge by the places of its two ends, and the lengths agree with the table. The verdict is the same in both. Script `data/logs/mobility/ticket3/trains16/z16.py` (not in the repository).

Two protocols have now failed on the same question. The counts of trains need the route of each train over the network, not its stops; the timetable of the operator does not hold it. An open source with the passing times (the working timetable) was not found. No third rule is proposed.

### 16.2 Why seven lines miss, and a second error of the program (2026-12-27)

Every train that calls at both ends of a missed line was followed through the rule:

| Line | Trains at both ends | Counted | What happens to the others |
|---|---|---|---|
| Feldkirch to Dornbirn, Spittal to Villach, Linz to Wels | 82, 43, 81 | 46, 29, 57 | **error of the program:** a station got one place, its platforms others; a train at a platform some 50 m further on did not reach the section |
| Vienna to Bruck an der Leitha | 65 | 0 | all given to the line to Kittsee, which has the same course here |
| St. Pölten to Amstetten | 51 | 24 | call at Melk or Krummnussbaum, on the old line, more than 500 m from the course |
| Klagenfurt to Wolfsberg | 20 | 2 | call at Bleiburg and St. Michael, beside the course over the new line |
| Feldkirch to Buchs | 19 | 8 | Buchs itself lies off the course, because the network ends at the border |

With one place for each station the rule was run a third time, unchanged: Z1 21 of 36 and median 1.01 (passed), Z2 54.4 % (55 asked for), Z3 4 of 54 miss (3 allowed), Z4 none. **It still fails, by one line and by half a point, and the trains by line stay as they are.** The other four misses belong to the rule: it knows one course for a line and gives a train to one line only. None of them is an error of the travel model. **No third rule was tried** (`klimaticket.md`, 16.4): giving a line every train that calls at both of its ends would be the check Z3 itself, true by construction. The limit stands: trains by line come from the count of 2020 where there is one, and from the older rule elsewhere. Scripts `data/logs/mobility/ticket4/trains/` (not in the repository).
