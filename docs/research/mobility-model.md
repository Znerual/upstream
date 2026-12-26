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
| Time under load | BPR, 0.27 and 2.45 | longer by 0.02 u / (1 - u), and a full train feels longer from 60 % of its seats |

The capacities are estimates by class of line (lanes; single, double or new track), raised where the count is higher. They are not records.

**Agreement with the freight model.** The passenger table owns the capacity of a line in the two units above. Both models use the same line identifiers, and the freight model keeps its own tonnes. In a season the order is: the freight model finds the closures; passengers travel with them; goods trains without a path are reported (`freight_without_path`) and do not yet change the freight.

- **Slow lines.** Snow, heat and cold come from the freight model only, with its limits (daily mean at the height of the line from 24.1 and 26.1 °C, and down to -8.6, -13.6 and -18.6 °C). An own rule for hot and cold days existed here until 2026-12-26; it is gone, because on years held out from the fit the limits of the freight model find the number of hot days better (this one gave half of it).
- **Less capacity.** The freight model asks `Passengers::crowding` how much longer a line takes with a share of its capacity, in the traffic of the season before (of the base year in the first season). The answer is in the speed of the slow line, and the travellers use the same speed. So goods and persons lose the same time, and nothing counts twice.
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
| Condition of a line, 1 new to 0 worn out | falls by `(1 - paid) / life` a year; at full payment it stays. Start 0.73 railway, 0.70 motorway, 0.60 other roads; a new line starts at 1 | railway: condition grade and life from reports; roads: **estimate** |
| Need for money | railway 1,780, motorways 874, state roads 320 MEUR a year | annual reports |
| Backlog | replacement value times the condition missing to 1 | railway value reported; roads **estimate** |
| Broken and buckled rails | random by line and season, from about 60 breaks and 45 buckles a year; more by warming (+38 % a K for buckles, -13 % a K for breaks) and by poor condition | counts of Austria, Czech record; the effect of the condition is an **estimate** without a source |
| Time lost at a fault | 3 h (break) or 16 h (buckle) closed; a traveller waits at most 1.5 h | **estimates** |
| Snow, hot and cold days | from the freight model (section 4) | `docs/research/transport.md` |
| Repair | flooded railway 0.4, debris flow 0.2 MEUR for a day of closure; a fault 20,000 EUR | first two from single events; the last an **estimate** |

A line paid at 70 % loses 0.086 of its condition in ten years on the railway (test `lines_wear_without_money_and_then_break_more`).

**Flooded roads are not paid here.** The game already pays them in the damage class `roads`, partly from the disaster fund. The report therefore holds repair only for flooded railways, for debris flows on railways and motorways, and for faults. All amounts are reported; no budget pays them before phase 2. Phase 2 needs only to set `paid` and to add lines.

**Not covered:** potholes from frost and rutting from heat on roads (no usable record found).

## 6. Results of the Rust model

Example `economy2_passengers` on the tables of the package.

| | Record | Prototype | Rust |
|---|---|---|---|
| Base year, car / railway / other, bn person-km | 86.3 / 13.0 / 11.3 (scaled to it) | 86.3 / 13.0 / 11.3 | 86.8 / 12.8 / 11.5 (settled) |
| E1 Arlberg, trips of the matrix | | -15.9 % | -16.0 % |
| E1 Arlberg, all counted persons | -17.9 points | | -9.5 % |
| E2 car person-km 2012 to 2014 / 2016 | +3.3 / +8.5 % | +4.0 / +12.6 % | +4.2 / +10.6 % |
| E3 railway person-km 2019 to 2023 | +9.0 % | +11.2 % | +12.2 % (**out of date**: +21.2 % settled, about +13.5 % with the delay of the game, since the railway reacts to train-km; section 8.1) |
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
