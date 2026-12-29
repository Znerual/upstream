# Flat-rate tickets as policies: design note

**Status 2026-12-28 (section 20): the holders are in the game, their travel is not.** History: status 2026-12-27: design, decisions (section 9), protocol (section 10) and results (section 11). **Result: the record proves no effect on travel (11.1); the test on the price rises passed for the holders (11.5); two checks failed (11.2, 11.3); the switch stays off. State tickets (sections 12 and 13): built, off; Vienna 2012 proves no effect on travel, the unseen test on Vorarlberg failed, the one on Vienna 2026 is open. Third round (section 14): diagnosis, a third model and foreign cases; Geneva, Prague and the growth 2019 to 2024 pass, the Deutschlandticket, the years 2015 to 2019 and the size of the effect fail; everything stays off. Fourth round (section 15): the effect, the Deutschlandticket and the railway of 2025 pass; the railway 2015 to 2019 misses its limit by a hair, and the holders fail on unseen cities and states; everything stays off. Fifth round (section 16): holders follow the record, the model gives the response and a range; the railway of 2015 to 2019 passes, the fares abroad (R5) and the independence from the calendar (T2c, S8) fail, the unseen tests have too few cases; everything stays off. Sixth round (section 17): the frozen model fails on new cases abroad. Seventh and last round on open data (section 18): separate laws for free cards and paid passes and a slower response to fares; free cards pass, all four unseen tests as a whole fail; everything stays off, with a proposal for recorded tickets as history (18.7). Eighth round (section 19, 2026-12-28): new data on free rides, fares and passes in the United States, France and Japan; free rides raise trips by about a third in the United States (passed) and far more in France (failed), the price of a pass fails for school passes; everything stays off.** Continues `mobility-model.md` (sections 4, 8 and 12). Decided by the owner: a ticket for the whole country as a policy with a price the player sets;
state tickets as a separate policy for each state; the effect estimated by a counterfactual and given as a range; the effect follows the decision (earlier, never, repealed); two tests (section 6); an unseen test named beforehand, the price rises of 2025 and 2026.
Sections 1 to 8 are the design. The protocol is section 10; it was committed before any fit and before any figure of section 7 was read.

## 1. Summary

1. **The known mismatch is not the effect of the ticket.** +21.4 against +9.0 % is the growth of all railway travel from 2019 to 2023. About 6 points of the model's growth come from the cheaper fares; the rest is timetable, people and prices.
2. **+21.4 % is measured with the wrong months.** The program compares the autumn of 2023 with the autumn of 2019, and the tables are interpolated between the middles of the years, so the pandemic timetable of 2020 lowers the start and the timetable of 2024 raises the end. With the values of the two years alone the model gives +17.4 %.
3. **The counterfactual, taken as it stands, gives an effect below zero.** Without the fall of the fares the model grows by +10.5 to +11.0 %, more than the record with the ticket (+9.0 %). Everything depends on the after-effect of the pandemic, which the model lacks. The range will be wide and may contain zero.
4. **The ticket is not a cheaper kilometre for everybody.** Today it acts as a fall of the mean fare. It should act on those who buy it: a price for the year, then no price for a ride. This is the main change of the model.
5. **The base year of 2024 contains the tickets.** A game without a ticket must take them out; the price index of the fares contains them too, and must not be used beside the policy.

## 2. What the model does today

`history.csv` holds one real fare for all travel, the price index CP0731 (passenger transport by railway) over all prices, 2024 = 1. It falls from 1.189 in 2021 to 1.000 in 2023 (1.032 in 2022 by the index itself; the table has no row for that year). The national ticket, the state tickets and ordinary fares are mixed in it.

**Runs for this note** (2026-12-27; example `economy2_passengers experiments`, settled, with copies of `history.csv` in which the years around 2019 and 2023 hold the values of these two years; the record of these years was known before). No constant was changed.

| Railway person-km, 2019 to 2023 | Growth | Share of the term |
|---|---|---|
| As published (autumn to autumn, interpolated) | +21.4 % | |
| Values of the two years | +17.4 % | |
| the same, fuel price of 2019 | +16.6 % | fuel 0.7 % |
| the same, train-km of 2019 | +10.0 % | timetable 6.7 % |
| the same, real fare of 2019 | +10.5 % | fares 6.2 % |
| the same, real fare of 2021 | +11.0 % | fares 5.8 % |
| the same, train-km and fare of 2019 | +3.5 % | people, income, fuel |
| Record: regulator / Eurostat | +9.0 / +9.9 % | |

- 17.4 against 9.0 is 1.9 times the record. The criterion of section 2 of `mobility-model.md` was "half to twice", so this reading would pass narrowly. **The verdict "failed" stays** until the coordinator decides: the reading was changed with the result known.
- The model's fare effect (about 6 %) agrees with the estimate from the survey of the holders (6 to 7 %, section 8.1 there). That is no proof: the two are effects on different things, and the survey is self-reported.
- **Fault in the table, not repaired here:** `history.csv` has no row for 2011 and 2022. The reader skips years with a footnote mark in the list of the ÖAMTC ("2011*", "2022**"). The model interpolates a real fuel price of 1.01 for 2022; the list gives 1.24. The year of the fuel price shock, a confounder here, is therefore missing.

## 3. Data

"On disk": in `data/logs/mobility/raw`. Licence "facts": no open licence stated; single figures are quoted with the source, no table is shipped (practice of `mobility.md`, section 2).

| Need | Source | Licence | State |
|---|---|---|---|
| Price of the national ticket | Ministry: 1,095 EUR from 26 October 2021, 1,179.30 from 1 January 2025, 1,300 from 1 August 2025, 1,400 from 1 January 2026; reduced 821 / 884.20 / 975 / 1,050 | facts | on disk |
| Prices and start of the state tickets | Court of Audit 2025/38, table 9 (section 4.4) | facts | on disk; prices after August 2024 **missing** |
| Tickets sold | Court of Audit: 278,717 in 2023, 4 % of the adults, by age; Upper Austria and Salzburg | facts | on disk; **by month and category missing** |
| State tickets sold, all states | transport associations, parliamentary answers | facts | **missing**; about 1.6 million of both kinds in September 2024 (infas) |
| Kilometres of the holders | infas 2023/24: 2.9 bn person-km by railway in 2023, 70 % long distance; almost 12,000 km a head | facts | on disk |
| Spending before the ticket | infas: mean 850 EUR a year, 73 % below the price of the ticket, about a tenth below 100 and a tenth above 2,000 | facts | on disk; the curve is a figure in the PDF |
| What the holders would have done | infas, trips in 2023: 70 % public transport, 22 % car, 8 % no trip; in 2022 75 % public transport | facts | on disk |
| Railway person-km and passengers | Eurostat `rail_pa_total`, `rail_pa_typepas` | CC BY 4.0 | on disk, Austria only; **other countries needed** (openly offered) |
| Railway by quarter | Eurostat `rail_pa_quartal` | CC BY 4.0 | on disk; the rows of 2015 to 2024 are empty, so it cannot carry the counterfactual by quarter |
| Train-km | Eurostat `rail_tf_trainmv` | CC BY 4.0 | on disk |
| Fuel price | ÖAMTC; as an open replacement the Weekly Oil Bulletin of the EU Commission | facts; the Bulletin's terms **to be checked** | on disk / not fetched |
| Working from home | Eurostat `lfsa_ehomp` | CC BY 4.0 | on disk |
| Vienna: passengers and yearly passes, 2010 to 2024 | city of Vienna, Wiener Linien | **to be checked** | missing; for 2011 to 2015 Court of Audit: yearly passes +100 %, passengers +8 % |
| Ordinary fares without the tickets | yearly tariff changes of ÖBB and the associations | facts | **missing**; needed to split CP0731 |
| Money | Court of Audit: expense 2024 426 MEUR, of which 182 from the budget; 831 EUR net revenue a ticket; state tickets 214 MEUR from the federation (2024, plan) | facts | on disk |
| Germany: 9-Euro-Ticket, Deutschlandticket | reports of VDV, infas, Ariadne | facts | on disk; **foreign evidence**, never a constant without this mark |

**Steps that stay with the owner:** a written request to the ministry or One Mobility GmbH for sales by month, category and state; requests to the associations for the sales of the state tickets; any registration for microdata of travel surveys. The round can start without them; the build-up over time then rests on yearly figures.

## 4. Model

### 4.1 Who holds a ticket

A person with yearly spending `s` at ordinary fares buys at price `P` if `ln s + k + e > ln P`; `k` is what the ease of a flat rate is worth and `e` its spread. With `ln s` normal (mean `m`, spread `σ`) and `e` normal (spread `τ`), `S² = σ² + τ²`:

- share of persons with a ticket: `h(P) = Φ((m + k - ln P) / S)`
- share of the kilometres at ordinary behaviour that they hold: `q(P) = Φ((m + k + σ² - ln P) / S)`

This is a closed form, monotone in the price, and it needs no persons in the game. It is a derivation of this note (log-normal spending with a probit of the logarithm of the price), not a published model of the ticket; the log-normal form is an assumption to be checked on the spending curve.

**Three values, three figures of 2023** that are already known: 3.7 % of the adults hold the ticket; they hold about 15 % of the railway km before new trips (70 % of 2.9 bn out of about 13.6); 73 % of the buyers spent less than the price. The first two give `σ² / S` of about 0.75 and a price elasticity of the number of holders of about `-2.2 / S`; only the third fixes `S`. So the reaction to a price rise is a **prediction** and not a fit. That is what the unseen test examines.
Caution: the 278,717 include free tickets for conscripts and volunteers, and the reduced categories; the fit uses the full-price category as soon as its number is known.

### 4.2 What a ticket does to travel

For a holder the fare of a ride is zero inside the area of the ticket. The weight of railway and other public transport in a cell becomes a mean over the holders and the others:

`w = [(1 - q) g(fare)^-1.6 + q g(0)^-1.6]_now / [the same]_2024`

- With the tickets of 2024 `w` is exactly 1, so the recorded base year is reproduced without new tables. Without a ticket `q = 0` and `w < 1`: travellers are taken out.
- The price of the year `P` decides only on who holds a ticket. New trips and changes of mode follow from the existing formula with its published constants.
- `q` differs by market: 70 % of the holders' km are long distance. One factor for the long market, taken from this share.
- **Double counting:** the real fare of `history.csv` is replaced by the ordinary fare without the tickets. Until a tariff series is found: CP0731 to 2021, then constant in real terms, with the range of ±5 % in the counterfactual.

### 4.3 National and state ticket together

A person is in one of three classes: ordinary fares, state ticket, national ticket. The national ticket covers all state areas, so nobody holds both. The state ticket acts on cells with both ends in its state; the national one on all cells at home. A person takes the national ticket if the spending outside the state is worth the difference of the two prices, else the state ticket if the spending inside is worth its price. The shares of the three classes add up to 1 (test).
If the national ticket is repealed, its holders fall back to the state ticket where one is in force, not to ordinary fares. So the effect of the repeal depends on the state tickets, and the report must say which case it shows.

### 4.4 State tickets in the record

Prices in EUR, full category (Court of Audit 2025/38, table 9).

| State | Yearly pass before | Start | At the start | August 2024 |
|---|---|---|---|---|
| Vienna | 365 (since 2012, before that 449) | as before | 365 | 365 |
| Lower Austria and Burgenland, region | none | 10/2021 | 550 | 495 |
| Vienna, Lower Austria and Burgenland together | none | 10/2021 | 915 | 860 |
| Carinthia | none | 01/2022 | 550 | 399 |
| Upper Austria | 2,340 | 10/2021 | 695 | 550 |
| Salzburg | 595 | 01/2022 | 365 | 365 |
| Styria | 2,398 | 01/2022 | 588 | 499 |
| Tyrol | 509.40 | 03/2022 | 519.60 | 561.80 |
| Vorarlberg | 385 | 11/2021 | 355 | 421 |

In Vienna, Tyrol and Vorarlberg the price hardly changed, in Upper Austria and Styria it fell to between a quarter and a third (the Upper Austrian price before is a computed one for all zones). The states therefore differ in the size of the change, which helps the estimate (section 5.3). Salzburg had a cheaper ticket from 2020 already.

### 4.5 In time

- **Build-up.** The share of holders moves towards `h(P)` with its own speed, fitted to the yearly sales of 2022 to 2024. It replaces the general delay of the fares for the ticket; otherwise the delay would count twice.
- **Repeal or a higher price.** Tickets run out within 12 months. After that the holders are gone, and their trips fall back with the general delay (half of the rest in a year). **Assumption:** no source for the way back was found. Of the holders 43 % say they would use public transport "much less" and 3 % not at all (infas); that is an intention.
- **Calendar.** Nothing in the code depends on 2021. A game that starts after the introduction has the tickets in force at their real prices; one that starts earlier can pass them earlier, and passes them by default at the recorded date (question 3).

### 4.6 Money and what the player sees

- **Transport purse** (`mobility-model.md`, section 12.1), never the water fund: expense = lost ordinary fares of the holders + compensation for new trips + sales cost; revenue = holders x net price. Check for 2024: 426 and 244 MEUR.
- **Report:** holders, revenue, expense, fares lost, travellers gained (range), car km saved (range), trains above 60 % and above 100 % of their seats.
- **Crowding** uses the existing term (from 60 % of the seats a train feels longer, up to 30 %). A cheap ticket without more trains so loses a part of its travellers. Buses and city lines have no seats in the model: no crowding there, and the view says so.
- **No single number for the effect:** always a range, with the word "estimated".

### 4.7 Files

| File | Change |
|---|---|
| `sim/upstream-game/src/economy2/passengers/tickets.rs` (new) | sections 4.1, 4.3, 4.5: holders, shares of the km, money; tests |
| `.../passengers/demand.rs` | `cost` and `respond` with the mean over holders and others; base cost with the tickets of 2024 |
| `.../passengers/mod.rs` | `Input` gets the prices in force; `State` gets the holders by state (`serde(default)`, old saves load); `Report` gets the fields of 4.6 |
| `.../passengers/rules.rs`, `regions/common/passengers.toml` | section `[tickets]` with `m + k`, `σ`, `S`, speeds, range of the effect; own switch, off |
| `.../passengers/view.rs` | the cause "tickets" apart from "prices" |
| `regions/austria/passengers/tickets.csv` (new) | area, category, date, price, source, status; no state name in the code |
| `regions/austria/passengers/history.csv`, `pipeline/passenger_tables.py` | ordinary fare without tickets; rows 2011 and 2022; copy and check of `tickets.csv` |
| `sim/upstream-game/src/data.rs`, `policy.rs`, `policy_text.rs`, `regions/common/policies.toml` | kinds `national_ticket` and `state_ticket`, level in EUR a year; one state policy for each row of the region's table. Today there is one policy for a kind (`effective_by_kind` takes the first), so state tickets need a look-up by policy and area |
| `sim/upstream-game/src/economy2/mod.rs` (`Model::travel`) | passes the prices in force; no compliance factor on a price |
| `sim/upstream-godot/src/travel_api.rs` | one new accessor `economy_tickets()`; the signatures of the others stay |
| `sim/upstream-game/examples/economy2_passengers.rs` | whole years in place of the autumn; mode `tickets` for the counterfactual and the tests |
| `docs/modules/economy.md`, `frontend/lang/de/*.po` | accessor table, German texts |

**Off means off:** with the ticket switch or the coupling `passengers` off, all results and saves equal main; the policies are then not offered. **Run time:** the second cost for the holders adds powers in each of three rounds, against a budget of 1 ms that is used to 0.9 on a fast core. Measured before the merge; if it does not fit, `g(0)^-1.6` is kept between the rounds where the times do not change.

## 5. The estimate

### 5.1 Method

`effect(year) = record(year) / run without tickets(year) - 1`, railway person-km, for 2022, 2023 and 2024 (2021 has two months of it).

1. **Without tickets:** recorded people, income, fuel price, train-km and lines; ordinary fares; state passes as they were before October 2021 (Vienna 365, Salzburg 595 and so on), because these belong to the baseline.
2. **Check before the ticket:** 2008 to 2015 and 2015 to 2019. Known: +8.9 against +11.6 % for 2015 to 2019, so the run is too low by 0.7 points a year. This error enters the range with **both** signs over four years (±2.7 points); it is not used as a correction.
3. **Extension** to 2024 with each confounder at its lower and upper end.
4. **Range:** lowest and highest value over all combinations of the ends, not a sum of squares, because the ends are bounds and not deviations. The middle is the run with all middles.
5. **What the range describes** is national and state tickets together: they came within five months. The split between them follows from the model (4.3), is marked as such, and has no test of its own except 5.3.

### 5.2 Confounders

| Confounder | Direction on the estimate | Bound |
|---|---|---|
| **After-effect of the pandemic** (largest) | hides the ticket | Lower and upper end from controls without a new cheap ticket: (a) railways of other countries, 2023 and 2024 over 2019, less their own train-km and people; countries with a cheap national ticket of their own are out (Germany from June 2022), the list is fixed in the protocol; (b) Vienna's city lines, where the price stayed at 365 EUR |
| Working from home | hides the ticket | rise of the share from 2019 to 2024 (`lfsa_ehomp`) times 1 to 3 days a week, on the trips to work only. **Contained in (a) and (b)**: counted once, there; shown apart for information |
| Train-km, +9.8 % from 2019 to 2023 | looks like the ticket | elasticity 0.40 (Infras) to 0.75 (Paulley); 0.67 today, worth 6.7 % |
| Fuel price of 2022 | looks like the ticket | the two rows repaired; fuel elasticity of car-km -0.1 to -0.3; worth 0.7 % in 2023, more in 2022 |
| Ordinary fares | either | constant in real terms ±5 % |
| Real income | small | elasticities 0.35 and 1.0 on long trips |
| Older yearly passes that only changed their name | none on travel, large on sales | sales are never used as travellers; new holders less former pass holders where the figures exist (Upper Austria 10,595, Salzburg 34,764 passes before) |
| Foreign travellers | either | domestic person-km as a second reading: 12.27 bn in 2019, 13.32 in 2023, 13.73 in 2024 |

### 5.3 Second and third estimate

- **From the holders:** 2.9 bn person-km, of which 22 to 30 % would not have been by public transport: 0.6 to 0.9 bn, or 5 to 7 % of the railway without the ticket. National ticket only. The upper end contains the trips not made; shares are of trips, not of km.
- **Synthetic control** (Wallimann 2024): +6.8 points by one method and +3.3 (not significant) by the other as a mean after the introduction, -0.6 points in 2022 alone. Five donor companies.
- **Buses, a check of the state tickets:** lines without a change of the timetable, 2019 to 2023: Upper Austria +5 %, Salzburg +18 % (Court of Audit). Already seen, so a weak test.
- **Vienna 2012** (449 to 365 EUR): yearly passes +100 %, passengers +8 % from 2011 to 2015, which the evaluations put down mostly to more inhabitants. A model that gives a large effect here is wrong. Also already seen.
- **Against a large effect:** the Court of Audit found demand on the railway growing less than supply (+8.2 against +9.8 %) and no sign of a shift from the car in the counts.

**Rule for the range in the game, fixed now:** the envelope of the counterfactual (5.1) and of the holders' estimate. If the counterfactual contains zero, the range in the game starts at zero and the text says that the record does not prove an effect. The model runs with its own middle; it must lie inside the range, and no constant of section 4 is moved to bring it there. If it lies outside, the ticket ships switched off.

## 6. Tests

T1 and T2 use known figures. T1 is partly and T2 mostly true by construction, so they check the program; **only U1 to U3 examine the idea.**

| | Test | Passed if |
|---|---|---|
| T0 | Ticket switch off, and coupling off | results and saves equal main byte by byte; a resumed run with the switch on equals the uninterrupted one |
| T1a | Year 2024 with the real tickets | person-km by mode within 0.1 % of the base year (identity) |
| T1b | Campaign from 2023 with the real tickets, 2023 to 2024 | growth of railway person-km within 2 points of the record (+2.8 %) |
| T1c | The same campaign, 2023 | national holders within 15 % of 278,717, their railway km within 20 % of 2.9 bn; expense and revenue of 2024 within 20 % of 426 and 244 MEUR |
| T1d | Run on recorded inputs from 2015 with the tickets from October 2021 | growth 2019 to 2023 and 2019 to 2024, with the pandemic bounds of 5.2 applied, contains the record (+9.0 to +9.9 %; +12.0 to +12.8 %) |
| T2a | Campaign from 2023, national and state tickets repealed at once, against T1b, after five years | railway person-km lower by a value inside the range of section 5, and within 1 point of the model's own middle |
| T2b | Never introduced against introduced and repealed | same railway travel within 0.5 % ten years after the repeal |
| T2c | Introduced in 2015 in place of 2021 | the same curve of holders six years earlier, up to people and income |
| T2d | Price from 0 to 2,500 EUR in steps | holders and railway travel never rise with the price; at 0 EUR and at 2,500 EUR all values stay finite and the shares between 0 and 1 |
| T2e | Same ticket with and without more trains | travellers gained are fewer without more trains when lines are above 60 % of their seats |

T1b is weak: one year, and the base year is 2024. The record of the package ends in 2023, so the values of 2024 come from the tables, not from the package.

## 7. Unseen test: the price rises

**Steps (known, published before they took effect):** 1,095 to 1,179.30 EUR on 1 January 2025 (+7.7 %), to 1,300 on 1 August 2025 (+10.2 %), to 1,400 on 1 January 2026 (+7.7 %); +27.9 % together. Consumer prices rose by 24 % from 2021 to 2025 (ministry). **So in real terms the three steps do little more than restore the price of 2021.** With a real price the model will predict a small loss against 2021 but a clear one against 2024; the protocol fixes the price index before the figures are read.

| | Figure | Passed if |
|---|---|---|
| U1 | National tickets at full price in force at the end of 2026 or the last month published, against July 2025 | change within half and twice the prediction, and the right sign |
| U2 | The same at the reduced price (975, 1,050 EUR) | as U1 |
| U3 | Railway person-km, first half of 2026 against first half of 2025, less train-km and people | inside the predicted range. **Weak:** the expected change is probably smaller than the error of the model; a pass proves little, and the prediction says so |

- The protocol holds the prediction in numbers with its range, the data source, the treatment of early purchases before each step (the first day of validity counts, not the purchase) and of the free tickets for people of 18 (since July 2024), which are left out.
- The sales follow with a delay of up to 12 months, because each ticket runs for a year.
- If the state tickets or Vienna's pass changed their prices in the same months, their dates and prices (not their sales) go into the prediction.
- **Second unseen test, foreign evidence:** the price rise of the Deutschlandticket. Used only for the shape of the curve, never for a constant.

**What is already spent. The rule was not kept fully, and this limits the test:**

| Seen | Where | Consequence |
|---|---|---|
| 330,000 holders, 5 May 2025, after the step of January 2025 | in the ministry's announcement of the prices, opened for this note to read the prices | **the first step is no unseen test**; U1 therefore starts in July 2025 |
| Railway in the whole of 2025: person-km and passengers | committed in `mobility.md`, table "Totals" | yearly 2025 is no test; U3 uses 2026 against 2025 by half-years |
| Main means of transport of holiday trips in 2025 | committed in `mobility-model.md`, section 8.1 | not used |
| German reports on 2025 and 2026 | partly read in earlier rounds; how far is not recorded | the protocol treats the Deutschlandticket as seen until this is cleared |

**Files that hold or may hold figures after the rises; not to be opened before the protocol:** `eurostat/rail_pa_quartal.csv`, `rail_pa_total.csv`, `rail_pa_typepas.csv`, `rail_pa_intcmng.csv` (rows from 2025), `schienen-control/sc_jb2025.*`, `budgetdienst/bd_ug41_2027_28.*`, `rechnungshof/rh_2026_7_angebotsplanung.*`, `klimaticket/infas_2025.pdf`, `literature/dticket_halbjahr2025.*`, `dticket_infas2026.*`, `bmv_dticket_2026_pm.*`, `pik_dticket.*`. The programs of the round read tables through one function that drops all rows from 2025 on. The Court of Audit report and the infas report were read for this note with every line that names 2025 or 2026 removed.

## 8. Order of work

1. Answers to section 9. 2. Protocol: donor countries, bounds, price index, tests. 3. Data to 2024, table repair, section 5. 4. Section 4 with the switch off; T0 to T2. 5. **Prediction for U1 to U3 committed.** 6. Figures after the rises read; result written, passed or not. The national ticket and the counterfactual come first; the state tickets are a second branch if the first grows beyond about 1,000 lines.

## 9. Decisions (2026-12-27)

The owner gave the open questions to the coordinator, who decided:

1. **Reading of the Klimaticket test.** The example uses whole years (+17.4 %) and prints both readings. The verdict "failed" of the old test stays.
2. **A range that contains zero** is shipped as it is. The switch is off by default until U1 is evaluated, and the view states that the record does not prove an effect on travel.
3. **Before 2021.** The ticket comes by itself at the recorded date as a law in force. The player can repeal it or pass it earlier.
4. **States.** Nine policies. The joint ticket of Vienna, Lower Austria and Burgenland is left out; this is a limit of the model.
5. **Price** in the prices of the game (2020), rising with consumer prices; the record is converted.
6. **Categories.** One price for the player; reduced categories at 75 %; free tickets left out.
7. **Range of the price** 0 to 2,500 EUR. The view marks a result as outside Austrian evidence below the lowest price of a yearly ticket in the record, in prices of 2020: for the national ticket below its own lowest recorded price (885 EUR, 2024), for a state ticket below the lowest of any state (284.8 EUR, Vienna 2025). Both are computed from `passengers/tickets.csv` and `state_tickets.csv`, whose prices are those as sold over the consumer prices of their year. (Changed later on 2026-12-27: the first version marked below a fixed 365 EUR, a price in the money of its time, which recorded state tickets undercut in prices of 2020. The mark changes, no response of the model does. Sections 11 and 12 are kept as written and name the old figure.)
8. **Sides** (game design): households and environmentalists for it; rural people for the national and weakly against the state ticket of a city; industry neutral.
9. **Money.** Lost fares and compensation are reported and not booked, as the passenger model does today. Never the water fund. Booking follows with the second purse.
10. **Fuel prices of 2011 and 2022** were repaired first, in a commit of their own (section 10.1).
11. **Sealed files.** The 19 files of section 7 lie without read permission in `data/logs/mobility/sealed/`. They stay closed until the prediction for U1 to U3 is committed.
12. **Written requests.** None is sent; the round does not wait. The owner may ask the ministry for the sales by month and category.

Section 12.6 of `mobility-model.md` was decided with it: the ticket is shown as the upper end; payments run over 30 years; 130 % stays as a marked estimate; road works are real projects only; effects without a source (stations, buses) are left out.

## 10. Protocol (written before any fit)

### 10.1 What is known at this point

- All Austrian figures to 2024 that this note names, the growth of the model of section 2, and the sales by category of the Court of Audit (2025/38, table 1, in ticket-years):

| | 2021 | 2022 | 2023 | 2024 |
|---|---|---|---|---|
| Full price (with disabled persons) | | 96,265 | 133,929 | |
| Reduced (youth and seniors) | | 74,142 | 98,476 | |
| Free (army, civilian service) | | 4,721 | 11,349 | |
| All | 118,524 (scaled to a year) | 175,128 | 243,754 | 293,742 |

- **The 278,717 of sections 4 and 6 are tickets sold in 2023, with the free ones. The number in force in the mean of the year is 243,754, or 232,405 without the free ones.** The model has no free tickets (decision 6), so it is compared with 232,405.
- A rough calculation by hand, made while this protocol was written: the share of buyers who spent less than the price (73 %) hardly tells one value of `S` from another. Section 4.1 is wrong in this point. The fit therefore uses all three shares of the spending curve.
- The railway figures of other countries have not been opened. From general knowledge I expect Switzerland and France above 2019 and the Netherlands below it. I also know roughly that the city lines of Vienna carried about a sixth fewer passengers in 2023 than in 2019.
- After the repair of the fuel price the railway of the model grows by +8.8 % from 2015 to 2019 (record +11.6), and by +19.6 % from 2019 to 2024 (+12.8). The values of 2019 and 2023 do not change by it.

### 10.2 Donor countries

Railway person-km (`rail_pa_total`), passenger train-km (`rail_tf_trainmv`) and people (`demo_gind`), Eurostat, asked for **to 2024 only and without Austria**, so that no figure after the price rises can come with them.

- **In:** every EU or EFTA country with at least 2 bn person-km in 2019 and all three series for 2019 and 2022 to 2024.
- **Out, with the reason fixed here:** Germany (9-Euro-Ticket 2022, Deutschlandticket 2023), Luxembourg (free since 2020), Spain (free season tickets from September 2022), Portugal (passes cut in 2019, national railway pass 2023), Hungary (country and county passes 2023), Slovenia (national passes and free travel from 2020), Ireland (fares cut by a fifth in 2022), Greece (accident and closed network 2023).
- A country that leaves for missing data is named. No country leaves or enters after its figures were read.

**After-effect** of a donor `c` in year `y`: `A = [person-km(y) / person-km(2019)] / [trains^E x people]` with the ratios of the same years and `E` the elasticity to train-km in force in the combination. Lower end, middle and upper end: the quartiles and the median over the donors, each country counted once. The full span is shown beside it and does not enter. Working from home, income and fuel of the donors are contained in `A`.
Vienna's city lines are another market, and they carry holders of the ticket too. They do not enter; if an open figure is found it is quoted.

### 10.3 Counterfactual

`without(y) = record(2019) x G(y) x A(y)`, where `G` is the growth of the model from 2019 on recorded people, income, fuel price and train-km, with ordinary fares and without tickets. It runs from 1996 **with the delay of the game**, because the game runs so; the settled reading is shown beside it. `effect(y) = record(y) / without(y) - 1` for 2022, 2023 and 2024.

| Input | Lower | Middle | Upper |
|---|---|---|---|
| `A` | first quartile | median | third quartile |
| Elasticity to train-km, all together | 0.40 | 0.75 (in use: 0.67 and 0.08 by waiting) | 0.75 |
| Fuel elasticity of car-km, by an exponent on the real price | -0.1 | -0.23 | -0.3 |
| Ordinary fares from 2022 | -5 % | the real level of 2021 | +5 % |
| Income elasticity of long trips | 0.35 | 0.8 | 1.0 |
| Error of the model, from 2015 to 2019 | -0.7 points a year | 0 | +0.7 points a year |
| Record | Eurostat | mean of the two | regulator |

Range: lowest and highest value over all combinations of the ends. Middle: all middles. The regulator gives 2023 and 2024 only; 2022 uses Eurostat.

### 10.4 Range in the game

As fixed in section 5.3: the envelope of the counterfactual of 2023 and 2024 and of the holders' estimate (5 to 7 %); it starts at zero when the counterfactual contains zero. No constant moves to bring the model into the range. If the middle of the model (national ticket at its real price against none, 2024, settled) lies outside, the ticket stays switched off and the page says why.

### 10.5 The curve of the holders

- **Persons:** full price 26 to 64 years, reduced 18 to 25 and from 65 (Court of Audit, table 5: 4,947,812 and 2,578,628 in 2023); they grow with the population.
- **Spending** at ordinary fares is log-normal (`m`, `sigma`), and a person buys if `ln s + k + e > ln P` (section 4.1). Fitted for the full price in 2023:
  - exactly: 133,929 holders; mean spending of the holders 850 EUR; mean spending of all adults = fare per km of the rules (0.09 EUR) x km of railway and other public transport in the base year / adults;
  - `S` by least squares of the probits of three shares: 10 % of the buyers below 100 EUR, 73 % below the price, 90 % below 2,000 EUR.
  - Range of `S`: the lowest and the highest value when one of the three shares is left out in turn. If one of them has no solution, half or twice `S` stands for it.
- **Reduced price:** the same `S`, its own level from 98,476 holders at 75 % of the price.
- **Km:** `q = Phi(u + c)` by market with `u = Phi^-1(h)` for the full price. `c` for long and daily railway trips from 2.9 bn person-km in 2023, scaled to the paying holders, less the 30 % that would not have been made by public transport, 70 % of it long. Other public transport takes `c` of the daily railway (assumption: no figure).
- **Build-up.** Each season a quarter of the tickets runs out. An old holder renews with the share `h*(now) / h*(when the ticket was bought)`, at most 1. New holders are a fixed part of the gap between `h*` and the number in force. In the first season of a new ticket the part `118,524 / h*` joins at once. The part and the level of `h*` come from the sales of 2022 and 2023, exactly. **Check** (not fitted): paying holders in 2024 between 85 and 100 % of 293,742; the rest are free tickets of that year, whose number is unknown.
- **Checks of the form** (not fitted): the model's part of new travel among the holders' km against 30 % in the survey, criterion 20 to 40 %; the km of a holder who joined in 2023 or 2024 against the mean, survey 9,000 against 12,500, criterion: fewer.

### 10.6 Price index

HICP, all items, Austria, yearly mean, 2020 = 1: 1.028 in 2021, 1.116 in 2022, 1.202 in 2023, 1.237 in 2024, 1.282 in 2025. For 2026 the mean of the months published when the prediction is made. A nominal price stays from step to step, so the real one falls in between.

### 10.7 Tests

T0 to T2 as in section 6, with these changes, made before any run: T1c compares with 232,405 holders and with 2.9 bn x 232,405 / 243,754 = 2.76 bn person-km; expense = km of the holders x fare per km + 60 EUR for each ticket (sales and administration, 17.7 MEUR in 2024), revenue = holders x price less 10 % value added tax.
**If only the national ticket is built** (section 8), the state tickets stay in the ordinary fares of the base year. Then T2a repeals the national ticket alone, the holders fall back to ordinary fares, and T1d is read with this gap named: before October 2021 the model has the state tickets in its fares.

**U1 to U3** as in section 7. The prediction gets its own commit before a figure after July 2025 is read. It holds: the number at the full and at the reduced price for July 2025 and for the end of 2026, relative to July 2025, with its range from the range of `S`; the railway in the first half of 2026 against that of 2025. Accepted as a source: figures of the ministry, One Mobility GmbH, the Court of Audit, Parliament or Eurostat that are open without a request or a registration. A figure for all categories together that contains free tickets does not decide U1. **If the figures by category are not open, U1 and U2 stay open.** The test runs once.

## 11. Results

### 11.1 Counterfactual (run once after the protocol)

**Donors.** In: Switzerland, Czechia, Denmark, Finland, France, Italy, Norway, Romania, Sweden, Slovakia (10). Left out by the rules: the eight countries of the protocol; Belgium and Poland (person-km and train-km not published), the Netherlands (train-km missing); Bulgaria, Estonia, Croatia, Lithuania, Latvia (below 2 bn person-km).

| After-effect `A`, train-km elasticity 0.75 | Quartile | Median | Quartile | Full span |
|---|---|---|---|---|
| 2022 | 0.843 | 0.860 | 0.953 | 0.82 (Slovakia) to 1.01 (Romania) |
| 2023 | 0.903 | 0.943 | 1.028 | 0.86 (Slovakia) to 1.09 (Finland) |
| 2024 | 0.930 | 0.991 | 1.025 | 0.75 (Slovakia) to 1.11 (Finland) |

**Effect of the national and state tickets together on railway person-km** (example `economy2_passengers counterfactual`):

| | Record against 2019 | Model without tickets | Effect, middle | Range |
|---|---|---|---|---|
| 2022 | -3.1 % | +8.1 % [4.9, 9.1] | +4.3 % | -8.7 to +12.2 % |
| 2023 | +9.5 % | +11.5 % [6.6, 13.2] | **+4.1 %** | **-8.9 to +18.2 %** |
| 2024 | +12.4 % | +14.3 % [7.9, 16.4] | **-0.8 %** | **-9.3 to +15.8 %** |
| 2023 / 2024, settled | | +11.0 / +14.2 % | +4.6 / -0.7 % | -8.9 to +19.4 / -9.4 to +16.4 % |

- **The range contains zero in every year. The record does not prove an effect of the tickets on railway travel, and it does not disprove one of up to a sixth.** The spread of the donor countries alone is larger than any plausible effect.
- Without the after-effect of the pandemic the effect would be -1.8 % in 2023: the sign of the middle rests on the donors.
- **Range in the game** by section 10.4: 0 to 18 % of the railway travel without tickets. It holds national and state tickets together.

### 11.2 Holders, and the national ticket in the model

- **Curve:** `S` = 2.99 (2.32 to 3.04 when one share is left out); shares of the buyers 9.6 / 78.7 / 90.7 % against 10 / 73 / 90 % in the survey. The number of holders falls by 0.77 % for a price 1 % higher.
- **Build-up:** 0.427 of the gap joins in a season; 52 % of the long-run number in the first season. The sales of 2022 and 2023 are met by construction.
- **Check on 2024, not fitted: failed.** The model has 246,000 holders, 84 % of the 293,742 tickets; the criterion was 85 to 100 %. A part of the 2024 tickets was free (persons of 18), their number is unknown. Nothing was changed after this.
- **Checks of the form, not fitted: passed.** New travel is 28 % of the km of the holders (survey 30 %, criterion 20 to 40 %). A holder who joins at the margin travels 61 % (long) and 73 % (daily) of the mean holder's km (survey 72 %).
- **Effect in the model:** the national ticket at the price of 2024 against none, settled: railway **+8.3 %**, car -0.4 %, other public transport +1.3 %. This lies inside the range of 11.1 (0 to 18 %) and above the survey (5 to 7 %, which counts travel new to public transport only). No constant was moved to reach it.

The game shows travellers gained and car km saved as the range 0 to 18 % scaled by the model, never as one figure (`economy_tickets()`).

### 11.3 Tests T1 and T2 (run on 2026-12-27, example `economy2_passengers tickets`)

| Test | Result | |
|---|---|---|
| T1a year 2024 with the ticket against the base year | -0.001 / +0.020 / +0.006 % (car, railway, other) | passed |
| T1b railway 2023 to 2024 | +1.5 % (record +2.8, within 2 points) | passed |
| T1c holders 2023; their railway km | 232,400; 2.95 bn (2.76) | passed (holders by construction) |
| T1c expense and revenue 2024 | 434 (426) and 219 (244) MEUR | passed |
| T1d railway 2019 to 2023 with the after-effect | +8.5 to +23.6 % (record 9.0 to 9.9) | passed, at the lower edge |
| **T1d railway 2019 to 2024 with the after-effect** | **+14.9 to +26.6 % (record 12.0 to 12.8)** | **failed** |
| T2a kept against repealed in 2024, railway of 2028 | +7.1 % (settled at that price +7.6) | passed |
| T2b introduced and repealed against never, ten years later | +0.008 % | passed |
| T2c introduced in 2016 against 2022 | the same curve | passed |
| T2d price from 0 to 2,500 EUR | monotone and finite; holders 5.0 million at 0 EUR, 109,000 at 2,500 EUR | passed |
| T2e a ticket of 100 EUR without and with 1.5 times the trains | +18.90 and +19.11 % | passed, by a small margin |

**T1d fails because the model without any ticket already grows as fast as the record (section 11.1); a ticket on top makes it too fast.** The gap of the state tickets (section 10.7) does not explain it: they were in the fares before 2021 and stay there. The switch stays off.
T2e shows that the crowding of the model is weak: 1.5 times the trains gain 0.2 points. A free ticket (0 EUR) gives +37 % railway travel; no Austrian or foreign figure supports a value below 365 EUR.

### 11.4 Prediction for U1 to U3 (written before any figure after July 2025 was read)

Example `economy2_passengers prediction`, at the real prices of `regions/austria/passengers/tickets.csv`: 920.2 EUR until August 2025, 1,014.4 in autumn 2025, 1,061.5 from January 2026 (prices of 2020; consumer prices of 2026 = mean of January to November). At equal population: a record is divided by the growth of the population. Free tickets are not in it. Ends: the lowest and the highest `S`.

| Tickets in force against July 2025 | Full price | Range | Reduced price | Range |
|---|---|---|---|---|
| Autumn 2025 (September to November) | -2.0 % | -2.5 to -2.0 | -1.9 % | -2.4 to -1.9 |
| Winter 2026 (December 2025 to February) | -4.1 % | -5.1 to -4.0 | -3.8 % | -4.8 to -3.8 |
| Spring 2026 | -7.7 % | -9.9 to -7.6 | -7.3 % | -9.3 to -7.2 |
| Summer 2026 | -10.4 % | -13.2 to -10.2 | -9.8 % | -12.5 to -9.6 |
| **Autumn 2026 / end of 2026** | **-10.8 %** | -13.8 to -10.6 | **-10.2 %** | -13.1 to -10.0 |

- Level in July 2025: 139,800 at the full and 102,600 at the reduced price, 242,400 paying holders. The model is probably too low here, as in 2024.
- **U1 passes** if the change of the full-price tickets at the end of 2026 lies between -5.4 and -21.6 %; **U2 passes** between -5.1 and -20.4 %. For another last month: half to twice the value of its season.
- **U3:** railway person-km of the first half of 2026 against that of 2025, less people (one to one) and train-km (elasticity 0.75): **-0.5 to +1.1 %**, middle +0.4 %. The price steps make up -0.06 points of it (0 to -0.13); the rest is cheaper fuel and fares, and the error of the model is 0.7 points. So U3 cannot tell whether the ticket works.

### 11.5 Unseen test (evaluated once, 2026-12-27, after the commit `46706d76` of the prediction)

**Source:** answer 6816/AB of the ministry to Parliament, 23 December 2026: tickets in force by category on 31 July 2025, 31 December 2025, 30 April 2026 and 31 July 2026. Open, without a request. The last month published is July 2026, so the season "summer 2026" of the prediction decides. Population: +0.20 % a year (Eurostat).

| Against 31 July 2025, at equal population | December 2025 | April 2026 | **July 2026** | Prediction for July 2026 | Passes between | |
|---|---|---|---|---|---|---|
| **U1** Classic: 174,913, 163,840, 159,823, 159,570 | -6.4 % | -8.8 % | **-9.0 %** | -10.4 % (-13.2 to -10.2) | -5.2 and -20.7 % | **passed** |
| **U2** youth, senior and special: 131,275, 126,249, 125,093, 123,559 | -3.9 % | -4.9 % | **-6.1 %** | -9.8 % (-12.5 to -9.6) | -4.9 and -19.6 % | **passed**, near the lower limit |
| **U3** railway, first half of 2026 | | | | -0.5 to +1.1 % | | **open** |

**U3 is open:** Eurostat marks every quarterly value of Austria as confidential (`rail_pa_quartal`), and no open source for half-years was found. Missing: person-km and train-km of the railway by quarter for 2025 and 2026.

What the two passes do not show:

- **Both records lie outside the predicted range itself** (-13.2 to -10.2 and -12.5 to -9.6); they pass by the criterion of half to twice, which is wide. The model loses too many holders.
- **The fall comes earlier than predicted:** Classic had lost 6.4 % by December 2025, the model 4.1 % in that winter. The record may hold people who bought just before 1 August 2025.
- **U2 passes only as a sum.** Youth tickets fell by 13 %, senior tickets rose by 7 % in spite of the price. The model has one curve for both. The free ticket for persons of 18 ended in the same year (25,193 to 0), and some of them may have bought a youth ticket.
- **An offer in May and June 2026** (9,154 tickets, 5,618 of them Classic, that could be given back after two months) holds up the number of July 2026. In April 2026, before it, Classic stood at -8.8 % against a prediction of -7.7 % for spring.
- **The level is wrong:** 306,188 paying holders in July 2025 against 242,400 in the model, which is 21 % too low, as in 2024. The change is tested, not the level.
- The test examines who buys. **It says nothing about the effect on travel**, which stays unproven (section 11.1).

**Decision:** the switch stays off. U1 has passed, but T1d and the check on 2024 failed, and U3 is open. Nothing was fitted to these figures, and they are spent now.

### 11.6 State tickets: not built in the first round (now sections 12 and 13)

The country ticket alone takes more than about 1,000 lines with its tests and the example, so the round stops here (section 8). For the next one, figures by state are open now: regional tickets at the end of 2023, 2024 and 2025 (3707/AB and 6816/AB) for Vorarlberg, Tyrol, Salzburg, Upper Austria, Styria, Carinthia and Vienna; Lower Austria and Burgenland only together with a part of Vienna's region. Missing: sales by price category, and the years before 2023 for six states.

## 12. State tickets: protocol (written before any fit, 2026-12-27)

### 12.1 What is known at this point

Seen and therefore no test: all of sections 1 to 11; the regional tickets by state at the end of 2023, 2024 and 2025 (3707/AB, 6816/AB), with them Vienna's 793,644, 828,205 and 867,182 yearly passes; passes sold in 2019 in Upper Austria (10,595) and Salzburg (34,764; **correction of section 15.2:** by the footnote of the table this is the end of 2020, after the reform of that year); for Vienna 2011 to 2015 passes +100 % and passengers +8 % (Court of Audit), and from a search made for this section passengers of 906.6, 900.0, 931.2 and 939.1 million in 2012 to 2015 and passes of 582,114, 648,227 and 698,968 in 2013 to 2015. The same search said that Vienna's pass costs 467 EUR from January 2026.
**Not seen:** any number of Vienna's passes or passengers after 31 December 2025; the passes of Tyrol, Vorarlberg and Salzburg around their own reforms of 2017, 2014 and 2020, except the one of 2019 above. The reports of the states that hold them lie on disk since phase 0; nothing of them on passes is in the notes of the project, and I have not opened them. Prices and the existence of sources were collected by a second agent that was told to keep every number of holders and its direction out of its report.

### 12.2 Which case estimates and which tests

**Vienna 2012 estimates** (449 to 365 EUR on 1 May 2012). **Vienna 2026 tests** (365 to 467 EUR on 1 January 2026), and as a second test the reform of one other state, Tyrol 2017 before Vorarlberg 2014 before Salzburg 2020: the first of them with an open number of passes before and after it.

**Response of the holders.** A person buys if the spending at ordinary fares is worth the price (section 4.1), so the price `P` counts against the ordinary fares `F` of the same place: `h = Phi(u - ln(P / F) / S)`. In the game `F` is constant in real terms. In the record `F` is the geometric mean of the single ticket and the monthly pass; the ends of its range are each of the two alone. `h`: passes over the adults, 82.4 % of the people (section 10.5).
`S` follows from the passes of 2011 (mean of the year or its end, as published) and 2015, when the build-up is over. What the passes would have done without the lower price:

| Confounder | Lower end of the response | Middle | Upper end |
|---|---|---|---|
| Trend of the passes per adult before 2011 | goes on as in the years from 2005 (or the first published one) to 2011 | half of it | none |
| Parking management in five districts from October 2012, underground to Aspern from October 2013, fuel price | contained in the trend: no separate figure for passes is known | | |

If the trend alone explains the record at one end, the response is zero there and `S` has no upper limit. The result is `S` with its range; no other figure enters.

**Effect on travel.** `effect = record(2015) / record(2011) / (people x others) - 1` for the passengers of the city lines, over all combinations of the ends:

| Confounder | Lower | Middle | Upper |
|---|---|---|---|
| People, elasticity one | as recorded | | |
| New underground sections 2011 to 2015, share of the network length, times 0 to 0.75 (elasticity to the offer) | 0 | 0.4 | 0.75 |
| Parking management, all passengers | 0 | +1 % | +2 % (assumption: 5 of 23 districts; no figure found before this was written) |
| Fuel price 2015 against 2011, real, cross elasticity | 0 | 0.07 | 0.15 |
| Count of the passengers | a change of method in 2012 is known from the search; if the reports give no figure for it, ±1 % | | |

### 12.3 Model

- **Nine laws**, each with a price in EUR a year of 2020. Without its law a state has the yearly pass that its association sold before (Court of Audit, table 9; Vienna 449, Upper Austria 2,340, Salzburg 595, Styria 2,398, Tyrol 509.40, Vorarlberg 385 EUR; none in Lower Austria, Burgenland and Carinthia). So a repeal brings the old pass back.
- **Nobody holds two tickets.** `T(P) = Phi(u - ln(P / P2024) / S)` is the share of the adults that wants any ticket valid in the whole state, national ones included. The national holders `n` are the first of them (they spend most), so `state = max(0, T - n)`. A cheaper national ticket takes state holders one for one, and a repeal gives them back to the state. `u` of a state is set so that the regional tickets of the end of 2024 come out; `S` is that of Vienna for all.
- **Limits by this rule:** a state ticket does not take buyers from the national ticket; the share `n` is the same in all states.
- **Travel.** Only journeys with both ends in the state: the holders of both kinds together make the share `Phi(Phi^-1(n + state) + c)` of the km, `c` as in section 10.5. All other journeys know the national ticket alone.
- **In time** as in section 10.5: a quarter of the tickets runs out in a season, `first` and `join` of the national ticket.
- **Money** is reported and not booked. Reduced price 75 %. Free tickets are left out. Range of the price and the mark below 365 EUR as for the national ticket.
- **Lower Austria and Burgenland** have two laws with the price of the common ticket, whose holders are split by people. Journeys between the two states, and the joint ticket with Vienna, are left out.
- **Switch** `state_tickets.enabled`, off. It needs `tickets.enabled`, because the ordinary fares of the record change with it. The national ticket alone gives what it gave before.

### 12.4 Tests

| | Test | Passed if |
|---|---|---|
| S1 | **Unseen: passes of Vienna**, last date published in 2026 against 31 December 2025, per adult | change between half and twice the prediction with the right sign; if the middle prediction is smaller than 2 %, the record lies inside the predicted range |
| S2 | **Unseen: the reform of the second state** | as S1 |
| S3 | Passengers in Vienna, 449 to 365 EUR in the model against the effect of 12.2 | inside its range |
| S4 | Switch off | results and saves equal main; with the national ticket alone the output of the example `tickets` is that of main |
| S5 | Year 2024 with all recorded tickets | person-km by mode within 0.1 % of the base year |
| S6 | No double counting | in every state and season national and state holders together are at most `max(T, n)` in the long run and never more than all adults; the introduction of a national ticket does not raise them where `n < T` |
| S7 | Repeal | travel in the state by railway and other public transport falls; ten years later within 0.5 % of a run without the law |
| S8 | Earlier law | the same curve of holders, earlier |
| S9 | Price 0 to 2,500 EUR | holders and travel never rise with the price; all values finite |
| S10 | Known figures, **weak**: regional tickets at the end of 2023 and 2025 | each state within 15 % |

The prediction for S1 and S2 gets its own commit before a figure is read. Each is evaluated once. If a source needs a request or a registration, the test stays open. S2 may use the number before the reform as an input.
**Range in the game:** the effect of 12.2 against the model's own value for the same step, from zero if the range contains zero. No constant moves to bring S3 to pass.
**Decision:** the switch stays off if S1 or any of S3 to S9 fails or S1 is open. Since it needs the national ticket, which stays off, a full pass gives a proposal to the coordinator and no change of a default.

## 13. State tickets: results

### 13.1 Vienna 2012: response of the holders and effect on travel (run once after the protocol)

**Record.** Yearly passes of Wiener Linien 313,000 in 2005, 371,600 in 2011, 698,968 in 2015; passengers 875.0 and 939.1 million in 2011 and 2015. (The Court of Audit's "+100 %" is +88 % in these figures.) Per adult: 23.1, 26.4 and 46.6 %; before 2011 the share grew by 2.2 % a year. Prices 2011 to 2015: yearly pass 449 to 365, single ticket 1.80 to 2.20, monthly pass 49.50 to 48.20 EUR.

| Ordinary fares `F` | `ln(P / F)` | `S`: trend goes on / half / none |
|---|---|---|
| single ticket | -0.41 | 0.86 / 0.80 / 0.75 |
| both | -0.29 | 0.62 / **0.575** / 0.54 |
| monthly pass | -0.18 | 0.38 / 0.35 / 0.33 |

**`S` = 0.575 (0.33 to 0.86).** It is a fifth of the national ticket's 2.99: in Vienna many more people changed the kind of ticket for a price 25 % lower than the spending curve of the national ticket would say.

**Effect on travel:** passengers +7.3 %, people +6.4 %, real fuel price -21 %. **+1.4 %, range -2.4 to +5.6 %.** It contains zero: **the record of Vienna does not prove that the cheap pass made people travel more.** What it proves is that they changed their tickets. The game shows 0 to 5.6 %, scaled by the model.

### 13.2 Tests without an unseen figure

Example `economy2_state_tickets`. No constant was changed after a result.

| Test | Result | |
|---|---|---|
| S3 passengers in Vienna for the step of 2012 | +1.5 % (1.0 to 2.8 with the ends of `S`; record -2.4 to +5.6) | passed |
| S5 year 2024 | -0.003 / +0.035 / +0.023 % (car, railway, other) | passed |
| S6 no double counting | first run **failed**, by up to 3.3 % (Tyrol): the renewal rule kept holders for good after several price steps in a row, with and without a national ticket. The part too many now leaves as the tickets run out. After that | passed |
| S7 repeal | public transport falls in every state; rest after ten years below 0.001 % | passed |
| S8 earlier law | the same curve | passed |
| S9 price 0 to 2,500 EUR | monotone and finite; 7.6 million holders at 0 EUR | passed |
| **S10 known figures, weak** | 7 of 16 off by more than 15 %: Carinthia +15 and -29 %, Upper Austria -18 and -26 %, Styria +16 %, Tyrol +20 %, Vorarlberg +38 % (its price of 2023 is not known) | **failed** |

**S10 shows that Vienna's response is too strong for the other states.** When prices rose in 2025 the model loses holders in Carinthia, Upper Austria and Salzburg, and the record gained them. The largest `S` of the range still misses 5 of 16.

A check outside the protocol: in 2011 the holders of yearly passes made 38 % of the journeys in Vienna (Wiener Linien). The rule for the km (`c` of section 10.5) gives 55 %. It was fixed before and stays.

### 13.3 Prediction for S1 and S2 (written before any figure after the steps was read)

Rule: settled before the step, `n` = 3.1 % in Vienna and 0 in Vorarlberg, renewal by season as in the game; ends: all nine pairs of `F` and `S` of 13.1. The prices came from the second agent (12.1).

**S1, Vienna, 1 January 2026.** Yearly pass 365 to 467 EUR; single ticket 2.40 to 3.20, monthly pass 58.70 to 75. The other fares rose even more, so `ln(P / F)` = -0.02, and the model says that Vienna **loses no holders**:

| Passes per adult against 31 December 2025 (867,182) | Middle | Range | Passes if |
|---|---|---|---|
| Winter (to February 2026) | +1.1 % | -0.1 to +1.8 | inside the range |
| Spring | +1.8 % | -0.2 to +2.9 | inside the range |
| Summer | +2.2 % | -0.2 to +3.5 | +1.1 to +4.4 % |
| Autumn, end of 2026 | +2.4 % | -0.3 to +3.8 | +1.2 to +4.8 % |

**S2, Vorarlberg, 1 January 2014.** Tyrol 2017 falls out: no open number before the reform was found. Pass for the whole state 592 to 365 EUR, single ticket 1.30 to 1.40; the monthly pass of 2013 was not found and is taken at consumer prices. The model describes tickets for the whole state, so the passes of that kind at the full and the reduced price decide: 5,375 sold in 2013 (3,140 and 2,235), 1.7 % of the adults. **Sold in 2014: +508 % (+280 to +1,313); passes between +254 and +1,016 %.** For information, all yearly passes with those for one or two zones and the additional cards of schools (50,597 in 2013): +170 % (+113 to +293). I expect the second to be far too high, because most of them had other prices.

### 13.4 Unseen tests (evaluated once, 2026-12-27, after the commit `38568f26` of the prediction)

| | Record | Prediction | |
|---|---|---|---|
| **S1** Vienna 2026 | no open number of passes at a date of 2026. Wiener Linien say only that January 2026 had 1.4 % more holders of yearly passes than **November 2025** | against 31 December 2025: +1.1 % in winter | **open** |
| **S2** Vorarlberg 2014, passes for the whole state at the full and the reduced price | 5,375 in 2013, 18,281 in 2014 (9,440 and 8,841): **+237 %** per adult | +508 % (+280 to +1,313), passes from +254 % | **failed**: right sign, far too strong |
| S2, for information: all yearly passes | 50,597 and 60,109: +18 % | +170 % | far too strong |

- **S1 stays open and is not counted as a pass.** The base of the published figure is November, and in November and December people bought passes at the old price. The new reduced pass for young people, which came at the same time, took in students from the semester ticket. The figure is spent now; the number at the end of 2026 is not known and can still decide S1.
- **S2 with S10 says the same:** the response of Vienna does not carry over to other states. Vorarlberg alone would give `S` of about 0.9, against 0.575 for Vienna and 2.99 for the national ticket (a rough figure after the test, used nowhere). Nothing was fitted to these figures; both are spent.
- Sources: state of Vorarlberg, press documents on the report of 2014; Verkehrsverbund Vorarlberg, report 2014; Wiener Linien, press release of early 2026.

**Decision:** `state_tickets.enabled` stays off: S2 and S10 failed and S1 is open. With it on, each state sells too few tickets after a rise of the price and too many after a cut. In Vienna the numbers at the end of 2023 and 2025 fit within 1 %, but the price did not change in these years, so this says little about the response to the price.
*Proposal for a next round:* one response for Vienna and another for the other states, with a new unseen test; candidates are the tickets of the states at the end of 2026 (after the price steps of 2026) and Vienna after its step to 483.10 EUR in January 2027.

### 13.5 Prices by state

`regions/austria/passengers/state_tickets.csv` (step `states` of `pipeline/passenger_tables.py`). To August 2024 from the Court of Audit, after it from the transport associations, states and press. **Not certain:** the begin of the 421 EUR in Vorarlberg (January 2024 is inferred, its price of 2023 is missing, so 355 EUR stands there too long) and of its 448 EUR (1 June 2026 or the turn of the year). Upper Austria is the ticket with the city zones.

### 13.6 Limits

The joint ticket of Vienna, Lower Austria and Burgenland, free tickets, and journeys between Lower Austria and Burgenland on their common ticket are left out. Each state has one curve for the full and the reduced price. The old passes keep their last price in real terms back to 1950. A state ticket takes no buyers from the national ticket. The money that a state pays for its ticket is the ordinary fares of the holders, an estimate that no published figure by state tests.

## 14. Third round: diagnosis, and protocol (written before any fit, 2026-12-27)

### 14.1 What went wrong

**Railway travel grows too fast with the ticket (T1d).** From the runs of sections 11.1 and 8.1 of `mobility-model.md`; no new figure was needed.

| 2019 to 2024, railway person-km | Points |
|---|---|
| Record | +12.0 to +12.8 |
| Model without tickets | +14.3 |
| of it trains offered (train-km +15.2 %, elasticity 0.75) | +9.7 |
| of it people | +3.2 |
| Ticket on top | +8.3 |

1. **Trains.** The elasticity 0.75 is the mean of only three short-run estimates (Balcombe et al. 2004; Paulley et al. 2006). It is not known to be causal: trains are added where travel grows. No value for the railway that corrects for this was found. Swiss lines gave 0.40 (Infras). It makes two thirds of the growth.
2. **After the pandemic.** Its after-effect was taken from countries whose real fares fell in the same years (Italy, Czechia, Romania, Slovakia: the fares lagged behind inflation). So it was estimated too mild. And the game itself does not know it at all.
3. **Many new holders gain nothing on their daily trips.** Of the buyers of 2023, 49 % had a weekly, monthly or yearly ticket before (infas, chart 8). Their next ride on the daily way cost nothing already. The model lets all of them react as if each km had cost the mean fare.
4. **Saturation is not the cause**: with 3 % of the adults holding a ticket there is none.

**Size to expect** (literature up to 2024; sources in 14.6): holders' railway km that are new 20 to 30 % (survey; the Court of Audit books 25 %), so 0.4 to 0.8 bn person-km or 3 to 6 % of the railway; two synthetic controls +3 and +6 points of passengers, with intervals that nearly or fully include zero (Wallimann 2024). Germany 2023: rail trips above 30 km +30 to +34 %, but surveys disagree on new travel (4 to 15 % of the trips with the ticket); old subscribers changed little (7 % from the car, 1 % new), new ones more (26 and 10 %). Vienna and Tallinn: hardly any effect on travel. The 8.3 % of the model lie above all of the Austrian evidence.

**Holders outside Vienna.** Vorarlberg +508 % for +237 %, and seven of sixteen known figures by state missed:

1. **People learn slowly.** Tickets went on growing by 2 to 48 % from the end of 2023 to that of 2024 at nearly constant prices, and most went on growing in 2025 although the prices rose. The model has nearly finished the build-up after a year (43 % of the gap in a season), so it reads slow growth as a response to the price.
2. **Few people can use it.** Public transport makes 38 % of the trips on working days in Vienna, 13 % in Vorarlberg and 6 % in Carinthia (Österreich unterwegs 2013/14). The curve lets every adult become a holder.
3. **Vienna 2012 was more than a price.** Parking fees came in the same months, and the record cannot tell them apart.

### 14.2 What is seen and what is not

**Seen, and so development data:** everything in sections 1 to 13, with Vienna 2012, Vorarlberg 2014, the tickets by state 2023 to 2025 and the national ones to July 2026; railway person-km of the ten donor countries in 2019 and 2022 to 2024, of Germany in 2024 (+8.9 % on 2019, in a report of a second agent), and of Austria.
**Not seen in this project:** passes sold after the price cuts in Geneva (December 2014), Prague (July 2015) and Graz (January 2015); users of the Deutschlandticket after its price rises of 2025 and 2026; railway person-km of all countries before 2019, and after it of those that are not donors, except Germany. They were collected by a second agent into files without read permission, or lie in tables that the programs read with a cut-off. **From general knowledge** I expect strong growth in Slovakia after 2014 and growth in Portugal, Spain and Ireland; I know no figure well enough to use it. The number of users of the Deutschlandticket is roughly known to me as "13 to 14 million".
**The sealed files** of section 7 stay closed. A prediction for railway travel after the rises exists (U3, commit `46706d76`) and has no figure; section 14.5 says when they may be opened.

### 14.3 Model: what changes

**Holders.** `h*(P) = M Phi(u - ln(P / P0) / S)`, with one `S` and one speed of the build-up for the nation and all states. `M` is the share of the adults that public transport can reach: `M = min(1, K x s)`, `s` the share of public transport in the trips on all days (Österreich unterwegs: Burgenland 6.8, Carinthia 5.4, Lower Austria 10.6, Upper Austria 7.7, Salzburg 9.6, Styria 9.5, Tyrol 9.8, Vorarlberg 12.8, Vienna 35.4, Austria 14.6 %). Renewal as before: a quarter runs out in a season, and a part `join` of the gap joins; `first` in the first season of a new ticket.

- **Development data**, each group with the same weight, error in the logarithm: (a) Vienna 2011 to 2013, 2014 and 2015; (b) Vorarlberg, passes for the whole state sold in 2013 and 2014; (c) national ticket, full and reduced price: means of 2022 and 2023, ends of 2023 and 2024, July 2025, November 2025 to July 2026; (d) eight rows of the states, ends of 2023, 2024 and 2025. Every ticket has its own level `u`, which carries no information on the response.
- **Three variants:** A, `M = 1`; B, `K` fitted; C, the old form with one `S` for the nation and one for the states, `M = 1`. All with `join` and `first` fitted. **Choice:** the smallest mean error when each of the groups (a) to (d) is left out in turn (levels of the group fitted on its first figure). A difference below a tenth goes to the variant with fewer constants.

**Travel.**

1. **Trains and trend from other countries.** Eurostat, all countries but Austria, 2004 to 2019, differences over four years: `ln(person-km / people) - 0.47 ln(income) + 0.34 ln(real fare) = trend + E ln(train-km)`. The two elasticities are those of the game (income: mean of its markets). Two constants are fitted, `E` and `trend`; interval from resampled countries. Windows that hold an event of 14.4 are left out, and so are jumps of more than 25 % in a year in person-km or train-km (change of statistics). `E` replaces the 0.75 whatever it is. The trend enters the recorded years up to 2024 only if its interval of 90 % excludes zero, and it never goes on after 2024.
   This is no causal value either: trains follow travel. It is an upper end, with ten times the data.
2. **The pandemic as a recorded shock.** After-effect of the ten donors for 2020 to 2024 as in section 10.2, now less their income, their real fares and the trend, with the new `E`. Median by year, relative to 2024, enters `history.csv` as a factor on railway and other public transport. The base year stays as recorded.
3. **Who held a pass before gains nothing on daily trips.** `switched` = 0.49 of the holders (infas). Only the others see their fare fall to zero in the daily market. On long trips all of them do. Money and km of the holders count all, as before. The same for the tickets of the states.
4. **Seats.** The crowding of the model stays (section 11.3 shows that it is weak). No new constant: no load by line is published.

### 14.4 Tests

| | Test | Passed if |
|---|---|---|
| **V1** unseen | Geneva: yearly passes for adults sold in 2015 and in 2016 against 2014, 700 to 500 CHF | mean of the two changes between half and twice the prediction, with the right sign |
| **V2** unseen | Prague: yearly coupons in the window published by the city against the 170,000 before, 4,750 to 3,650 CZK | the same |
| **V3** unseen | Deutschlandticket: users of 2025 against 2024, 49 to 58 EUR | the same; if the predicted change is below 2 %, inside the predicted range |
| V4 unseen, information | Graz: 399 to 228 EUR; two published numbers before (11,000 and 14,000) | reported against both; decides nothing |
| V5 | known figures by state (S10): 16 values | each within 15 % |
| V6 | known: paying holders of the nation 2024 (ends of 2023 and 2024, mean) and July 2025 | within 15 % |
| **V7** unseen | **Travel and price, other countries.** Events below | slope of the record on the prediction between 0.5 and 2, lower end of its 90 % interval (resampled events) above zero, and the right sign in three of four events |
| V8 | T1d as in section 10.7, with the new constants: railway 2019 to 2023 and 2019 to 2024 with the quartiles of the after-effect | contains the record, **and the middle lies within 5 points of it** (new, stricter) |
| V9 | railway 2015 to 2019 (section 8 of `mobility-model.md`) | still passed: between half and one and a half times the record, yearly error below 0.7 points |
| V10 | new travel among the holders' km | 20 to 40 % as before |
| V11 | national ticket 2024 against none | inside 0 to 18 % and inside or within 2 points of the 3 to 6 % of the surveys |
| V12 | T0 to T2 and S3 to S9 of the earlier sections | as there |

**V7, events:** a country and year, not a donor in the years after 2019, whose real price index of the railway (CP0731 over all items) fell by at least 8 % in one year or 12 % in two. Read from the table of prices, before any person-km:

| Before the pandemic (from the year before to the year after the fall ends) | After it (2019 to 2024) |
|---|---|
| Slovakia 2014 to 2016 (-16 %, free for students and pensioners); Croatia 2014 to 2017 (-20 %); Finland 2015 to 2018 (-16 %, a donor, but its years before 2019 are unseen); Czechia 2017 to 2019 (-13 %, the same); Portugal 2018 to 2019 (-6 %: below the limit, taken because the reform of the passes of April 2019 is the nearest case to a flat-rate ticket) | Ireland, Spain, Slovenia, Luxembourg, Croatia, Bulgaria, Estonia, Latvia, Portugal |

Out: Greece (closed network), Hungary (no person-km), Belgium and Poland (series ends), the Netherlands and Germany after 2019 (no train-km; seen).
**Prediction** of an event: `-1.6 ln(1 - 0.2125 (1 - r))`, `r` the real fare after over before. It is the formula of the game for a fare of 21 % of the cost, elasticity -0.34. **Record:** change of `ln person-km`, less people, less `E` times trains, less 0.47 times income, less the median of the same for the countries without an event in the same span (the ten donors after 2019).

**No criterion is looser than the one that failed:** V1 to V3 as S2, V5 as S10, V8 as T1d with an addition.

### 14.5 Decision

- **Holders pass** with V1, V2, V3, V5 and V6. **Travel passes** with V7 to V11. V12 must hold for anything to be switched on. S1 stays open; it has no published number and no longer decides, because V1 to V3 take its place. That is decided here, before they are read.
- Both pass: the coupling `passengers`, `tickets.enabled` and `state_tickets.enabled` go on. Holders pass and travel fails, or the reverse: all three stay off, because the ticket has no part that works without the other. The coupling alone (without tickets) may go on only if V8 without the ticket and V9 pass.
- The model and the predictions for V1 to V4 and V7 are frozen by a commit. Then each outcome is read once.
- **Sealed files.** After the freeze, with a prediction for the holders' railway km of 2024 and the part of them that is new, `klimaticket/infas_2025.pdf` may be opened, and `schienen-control/sc_jb2025.*` with a prediction for the railway of 2025 against 2024 (its yearly total from Eurostat is known, so this is information and no test). The German files may be opened after the prediction for V3. The others stay closed.

### 14.6 Sources of this round

| Source | Used for | Terms |
|---|---|---|
| Eurostat `rail_pa_total`, `rail_tf_trainmv`, `demo_gind`, `nama_10_pc`, `prc_hicp_aind`, 1996 to 2024 | `E`, trend, after-effect, V7 | CC BY 4.0 |
| Österreich unterwegs 2013/14, report and annex C | reach of public transport by state | facts; no licence stated. The microdata need a signed declaration and may not be passed on: not used |
| infas, KlimaTicket report 2023/24; Court of Audit 2025/38 | ticket held before, new travel | facts |
| Answers 3707/AB and 6816/AB to Parliament | tickets in force | facts |
| Balcombe et al. 2004 (TRL593); Paulley et al. 2006; Litman (VTPI); Wallimann 2024; Ariadne fact check of the Deutschlandticket 2025; VDV market research 2022; Destatis 2022; Sommer and Bieland 2018 (Vienna); Cats et al. (Tallinn) | size to expect | facts |
| State of Upper Austria, press releases of 15 June 2022 and 20 January 2023; OÖVV, fares of 2025 and 2026 | variants, shares and prices of its ticket | facts, no licence stated |
| Microcensus 2010 (canton of Geneva, statistical office); MiD 2023 (Germany), short report | share of public transport for V1 and V3; both from search results, not read in the document | facts |
| Unireso reports 2014 to 2016 (Geneva); press on Prague and Graz; VDV (Deutschlandticket) | V1 to V4 | facts, terms not stated |

### 14.7 Fits, two changes of the protocol, and predictions (written before any outcome of V1 to V4 and V7 is read)

**Holders, the three variants of 14.3.** Error with each group left out: A 0.157, B 0.120, C 0.261. By the rule B wins. But none of the three can pass the known figures V5 and V6: A and B miss the holders of the nation by 27 to 33 % in 2026 (one `S` cannot serve a ticket at 1,000 EUR and one at 400 EUR), and B and C miss Carinthia or Upper Austria by more than 25 %.

**Change 1: four more variants, tried after the protocol.** They use only development data, but they were built with the misses in sight, so V5 and V6 are weak evidence from here on: they say that the form *can* hold the figures. V1 to V3 are not touched by this.

| | Difference | Error left out |
|---|---|---|
| D | reach, and two `S` | 0.135 |
| E | D, with a jump at the start only where nothing was sold before | 0.143 |
| F | D with `S` of the nation held at 2.99 (from the former spending of the buyers, section 11.2); the national holders spread over those who want a ticket of the state, instead of being the first of them | 0.123 |
| **G** | F, and tickets are given up only while more people hold one than want one | 0.111, with change 2 **0.092** |

**Change 2: price of Upper Austria.** The table held the dearest variant (695, then 550 EUR). The state published on 15 June 2022 that 68 % had bought the variant without the city zones, whose price stayed at 365 EUR, 28 % the one with Linz (621, then 495 EUR), and over 500 persons the dearest. The table now holds the mean of the variants (448.5, 407.8, 439.1 and 521.3 EUR). The change was looked for because the state missed V5 (-20 % for 2023). It is an error of the input, and with it B has 0.136. Without it G fails V5 by this one value.

**Frozen: G.** `S` 2.99 for the nation and 0.493 for the states, `K` 2.825, `first` 0.498, `join` 0.163. All 16 values of V5 lie within 15 % (largest: Upper Austria 2023 -13.8 %, Carinthia 2023 +12.7 %), those of the nation within 5.5 %. `S` and `K` are not well separated: `S` 0.46 to 0.55 and `K` 2.8 to 3.4 when a group is left out.

**Travel.** 216 windows of 25 countries: `E` = **0.489** [0.21, 0.75], trend -0.10 % a year [-0.76, +0.65], so no trend is used. After-effect of the pandemic on the ten donors, quartiles and median against 2019:

| | 2020 | 2021 | 2022 | 2023 | 2024 |
|---|---|---|---|---|---|
| Median | 0.613 | 0.630 | 0.846 | 0.910 | **0.941** |
| Quartiles | 0.571, 0.648 | 0.539, 0.656 | 0.801, 0.926 | 0.883, 0.948 | 0.918, 0.976 |

In 2024 it was 0.991 without the donors' own incomes and fares.

**Predictions, holders.** Reach: Geneva 0.435 (public transport 15.4 % of the trips, microcensus 2010), Prague 1 (more than 35 %), Germany 0.28 (10 %, MiD 2023), Graz 0.56 (about 20 %). Adults as in Austria.

| | Prediction | Passed if the record is in |
|---|---|---|
| V1 Geneva, passes for adults sold | 2015 +23 %, 2016 +45 %; **mean +34 %** | +17 to +68 % |
| V2 Prague, coupons in the window after the cut | **+52 %** | +26 to +104 % |
| V3 Deutschlandticket, users 2025 against 2024 | **+19 %**, nearly all of it the build-up that goes on; the rise alone -0.3 % | +9.5 to +38 % |
| V4 Graz, end of 2015 | +195 % of 11,000; +167 % of 14,000 | information |

V3 is the test of the slow build-up more than of the price: the model starts empty in May 2023. I expect that it is hard to pass.

**Predictions, V7** (elementary law of 14.4):

| Event | Real fare | Predicted effect | | Event 2019 to 2024 | Real fare | Predicted effect |
|---|---|---|---|---|---|---|
| Slovakia 2014 to 2016 | -16 % | +5.7 % | | Ireland | -31 % | +11.7 % |
| Croatia 2014 to 2017 | -19 % | +6.9 % | | Spain | -23 % | +8.5 % |
| Finland 2015 to 2018 | -17 % | +6.1 % | | Slovenia | -45 % | +17.5 % |
| Czechia 2017 to 2019 | -13 % | +4.6 % | | Luxembourg | -38 % | +14.5 % |
| Portugal 2018 to 2019 | -6 % | +2.0 % | | Croatia | -20 % | +7.4 % |
| | | | | Bulgaria | -16 % | +5.7 % |
| | | | | Estonia | -9 % | +3.2 % |
| | | | | Latvia | -13 % | +4.7 % |
| | | | | Portugal | -13 % | +4.6 % |

The slope is taken through zero. Programs and logs: `data/logs/mobility/ticket3/holders/` and `panel/` (not in the repository).

### 14.8 Results of the unseen tests V1 to V4 and V7 (opened once, 2026-12-27, after commit `944a10cb`)

`cases/outcomes.csv` (rows Geneva, Prague, Graz and Germany) and the railway person-km of the events. The other rows of that file (Tyrol, Salzburg, Carinthia, Styria, Linz, Innsbruck) were not read.

| | Prediction | Record | Result |
|---|---|---|---|
| V1 Geneva | +34 % (2015 +23, 2016 +45) | +30 % (45,696 to 57,763 and 61,394 passes: +26, +34) | **passed** |
| V2 Prague | +52 % | +66 % (about 170,000 to 282,223) | **passed** |
| V3 Deutschlandticket | +19 %; at least +9.5 % needed | 13.4 M in 2024; 13.5 M in February and 14.6 M at the end of 2025: +1 to +9 % | **failed** |
| V4 Graz, information | +195 % or +167 % | 34,000 sold: +209 % or +143 % | close |
| V7 travel, 14 events | slope 0.5 to 2, lower end above 0, right sign in 3 of 4 | slope 1.22, 90 % interval [0.05, 2.26], right sign in 11 of 14 | **passed**, only just |

**V1, V2 and V4.** One curve with one spread, fitted to Vienna, Vorarlberg and the states of today, meets three foreign cities within a fifth of the growth or better. The first year is a little too slow (Prague, Geneva 2015), the second in Geneva too fast.
**V3.** The rise in price did little, as predicted. What fails is the build-up of a ticket for a whole country: Germany had more than 13 million users within its second year. The likely reason is that many held a subscription before and were moved over; no figure for it was read. The model lets the ticket go on growing by a fifth in its second year.
**V7** is weak evidence. The events scatter by some 25 % around the prediction, which is many times the effect looked for.

### 14.9 Results of the tests in the game model, V5, V6 and V8 to V12

Model with the frozen constants in Rust, branch `game/ticket-travel-3-model` (examples `economy2_passengers tickets|history|counterfactual` and `economy2_state_tickets`; log `data/logs/mobility/ticket3/v8_v12.log`). No constant was changed after the freeze.

| | Result | |
|---|---|---|
| V5 known figures by state | largest miss Upper Austria 2023 -13.9 %, Carinthia 2023 +12.8 % | **passed**, in sample, with change 2 |
| V6 holders of the nation | within 5.5 % (section 14.7) | **passed**, in sample |
| V8 railway 2019 to 2023 | +7.1 % [+3.9, +11.5], record +9.0 to +9.9 % | **passed** |
| V8 railway 2019 to 2024 | **+12.9 %** [+10.1, +17.1], record +12.0 to +12.8 %; second model +21 % in the middle | **passed** |
| V9 railway 2015 to 2019 | +7.5 %, record +11.6 %: 0.96 points a year too low, 0.7 allowed | **failed** (the second model passed with +8.8 %) |
| V10 new travel among the holders' km | 25 % | **passed** |
| V11 national ticket of 2024 against none | +8.5 %; at most +8.0 % allowed | **failed** |
| V12 T1a, T1b, T1c, T2a to T2e, S3, S5, S7 to S9 | as before | **passed** |
| V12 S6, no double counting | passed when run to 2040; the check of 2030 comes too early for the slower build-up, and its formula follows the new rule for the national holders | passed, with a changed check |

The railway of 2008 to 2015 is also worse: +12.4 against +18.0 % (second model +13.9 %). Counterfactual with the new constants: effect of all tickets on the railway in 2024 +7.1 % [-5.1, +20.1]. It still contains zero.

### 14.10 Verdict

- **Holders fail** by V3. **Travel fails** by V9 and V11. By 14.5 **the coupling `passengers` and both kinds of tickets stay off**, and the model of the game stays as it was. The third model is parked on its branch. So is the corrected price of Upper Austria, because the figures of section 13 rest on the old table.
- **What is better understood:** the growth after 2019 is explained once the pandemic is taken against incomes and fares and the trains count less. The response to the price carries over between cities. The reach of public transport and slow learning explain why Vorarlberg and Carinthia are not Vienna.
- **What stands in the way:**
  1. The weaker effect of the trains that fits 2019 to 2024 is too weak for 2008 to 2019. The interval of `E`, 0.21 to 0.75, holds both. The other countries cannot settle it.
  2. The effect of the ticket lies at the upper edge. The constants `c` (km of the holders) are still those of the second model; they were fitted when every holder gained on the daily way. They were not refitted, because the protocol did not name them.
  3. The start of a ticket for a whole country depends on how many subscribers are moved over. The model has one start for all, taken from Austria.
- **For a fourth round:** fit `c` anew under the rule of point 3 of 14.3 (development data: infas 2023); give the start of a national ticket a part that is moved over; choose `E` on the Austrian years 2004 to 2015 together with the panel. Unread and still usable for the holders: Tyrol 2017, Salzburg 2020 and 2022, Carinthia 2022, Styria 2022, Linz 2013, Innsbruck 2015. For the travel no unread case is left except the railway of 2025 and later; the panel of V7 is spent.
- **Sealed files of section 7:** none was opened. The two files that 14.5 allows were not needed.

## 15. Fourth round: protocol (written before any fit, 2026-12-27)

### 15.1 What went wrong, from figures already known

1. **Subscribers who move over do not explain Germany.** Section 14.8 took them for the likely reason. But 45 to 50 % of the first users of the Deutschlandticket held a subscription before (VDV, 2023 and 2024), and in Austria 49 % of the buyers of 2023 and 55 % of those of 2021 held a pass (infas, chart 8). The fitted start of 0.498 already *is* this group. What differs is the contract: the German ticket is bought by the month and can be given up every month, the Austrian one is paid for a year.
2. **States without a pass of their own started from the wrong place.** Upper Austria and Styria began from a computed sum of all zones (2,340 and 2,398 EUR) that hardly anybody paid, so from almost no holders. In fact 10,595 and about 10,000 people held passes for a route or some zones and moved over.
3. **The new travel of the holders is too large on the railway.** V10 counted railway and buses together (25 %). On the railway alone it is about a third, because on long trips every holder gains the whole fare. The Court of Audit books 729 of 2,915 million person-km in 2023 as new (25 %) and 429 of 2,144 in 2022 (20 %; report 2025/38, table 2).
4. **The test on 2008 to 2019 was run with too little growth put in.** The program gave every state the people of the country and set the jobs equal to the people. From 2015 to 2019 the jobs grew by 6.0 % and the people by 2.7 %; from 2008 to 2015 Vienna grew by twice the rate of the country. The game itself has people and jobs by state. This is a fault of the test, not of the model, and it was found by reading the program, before a run.
5. **The trains cannot settle 2008 to 2015:** train-km grew by 6 % only, so a change of `E` by 0.26 moves the railway by 1.5 points.

### 15.2 What is seen and what is not

| Case | Seen | Not seen |
|---|---|---|
| Linz 2013 | price 385 to 285 EUR for residents; 5,413 residents with a yearly pass before; all kinds of passes at the end of 2012 | every count after July 2013 |
| Innsbruck 2015 | price 462 to 330 EUR; 6,000 adults with a pass two weeks after, about 1,000 of them new | every later count |
| Salzburg 2022 | tickets at the ends of 2023 to 2025 (they set the level); 34,764 passes at the **end of 2020** (section 12.1 wrongly says 2019), so **the reform of 2020 is spent**; and, read in this round, the sentence of the Court of Audit that more tickets were sold than forecast | any count of 2021 and 2022 |
| Carinthia 2022, Styria 2022 | ends of 2023 to 2025; 1,200 and 10,000 passes that moved over | any count of 2022 |
| Tyrol 2017 | **spent in this round:** the address of a source, in the list of inputs, holds the result (from 92,700 to 135,000, "over 45 %") | reported, decides nothing |
| **Berlin, social ticket 2023** (new) | 27.50 to 9 EUR a month from January 2023; sold 1,252,872 in 2022 (2.15 million in 2019); 503,000 adults entitled | sales from January 2023 on |
| Madrid, youth pass 2015 (new) | prices, sales before | sales after; the age limit changed too, so it decides nothing |

Berlin's 29-euro subscription of 2022 is left out: the published figure is not a count. Other cities had no count before in an open primary source; the list of what was examined is in `data/logs/mobility/ticket4/cases/`.

**The railway from 2025 on is a weak test.** The yearly total of 2025 was written into `mobility.md` in phase 0. I have not read it in this round, but the project cannot call it unseen. **Two sealed files are copies of documents that were read before the sealing or in round 3** (same size to the byte): `infas_2025.pdf` is the report on 2023/24, `pik_dticket.*` the fact check of Ariadne. They hold nothing unseen.

### 15.3 Model: one form, no variants

**Holders.** `h* = M Phi(u - ln(P / P0) / S)`, `M = min(1, K s)`, renewal and the spread of the national holders as in variant G of section 14.7.

- **Start.** National ticket: 49 % of the long-run holders move over in the first season (infas; measured, no longer fitted). State tickets: the counted passes before the law move over, column `old_k` (Carinthia 1.2, Upper Austria 10.6, Salzburg 34.8, Styria 10.0 thousand); without a count, those who want the old pass for the whole state; Lower Austria and Burgenland, without either, 49 % as the nation. After a repeal the old passes come back.
- **A ticket sold by the month** gives three occasions to join in a season: `join_m = 1 - (1 - join)^3`. No constant of its own. The game sells tickets by the year and does not use it; it serves Germany (known) and Berlin (unseen).
- **Shares of public transport, now read in the documents:** Geneva 18 % (microcensus 2015), Germany 11 % (MiD 2023), Prague 42 % (yearbook of transport 2016, working days), Graz 19.8 % (2013), Linz 20.7 % (2012, working days), Innsbruck 16 % (2011, working days), Berlin 27 % (2018, Senate).
- **Upper Austria keeps a mean price, now with a record:** 68, 28 and 2.5 % (without cities, with Linz, all) in June 2022 and 52, 37 and 9 % on 1 October 2024. Weights fixed at the mean of the two dates.
- **Fitted: `S` of the states, `K`, `join`.** Five groups with the same weight: (a) to (d) of section 14.3 and (e) Geneva, Prague and Graz, which are known now. `S` of the nation stays 2.99.

**Travel of the holders.** `c` of the daily and of the long market, and the part of the long travel without a gain (`switched`, second value), from three figures of 2023: 11,959 railway km a holder (2,915 million over 243,754), 70 % of it long, 25 % of it new. Exactly determined. Check, not fitted: 12,243 km and 20 % in 2022.

**Trains.** One value of `E` for all years: the minimum of `((E - 0.489) / 0.164)^2` (25 countries, section 14.7) plus `(yearly error / 0.7 points)^2` of the Austrian railway in 2004 to 2007 and 2008 to 2015, with people and jobs by state. 2015 to 2019 and 2019 to 2024 do not enter. The after-effect of the pandemic is computed again with this `E` (14.3, point 2).

### 15.4 Tests

| | Test | Passed if |
|---|---|---|
| **H1 to H6** unseen | Linz, Innsbruck, Salzburg, Carinthia, Styria, Berlin: change against the count before | between half and twice the predicted change, right sign |
| **H7** unseen | mean of the absolute `ln(record / predicted change)` over H1 to H6 | at most 0.35 (a factor of 1.4; new) |
| H8 | known: the 16 values by state (V5), the nation (V6), Geneva and Prague (V1, V2) | as in section 14.4 |
| H9 | known: Deutschlandticket 2025 against 2024, with the rule for monthly tickets | half to twice of +5 % (middle of the record of +1 to +9 %) |
| **R1** weak | railway person-km 2025 against 2024 | within 2 points (as T1b) |
| R2 | known: railway 2008 to 2015 and 2015 to 2019 | V9 for both |
| R3 | known: 2019 to 2023 and 2019 to 2024 | V8 |
| R4 | known: new travel among the holders' km; national ticket of 2024 against none | V10; V11, **at most +8.0 %** |
| R5 | known: slope of the 14 events abroad with the new `E` | V7 |
| R6 | T0 to T2, S3 to S9 | as before |

**Bound of R4, restated and not moved:** 3 to 6 % of the railway, with 2 points of room. Sources: 0.43 and 0.73 bn new person-km in 2022 and 2023 (Court of Audit 2025/38, table 2), which is 3.6 and 5.5 % of the railway without them; up to 30 % of the holders' trips (infas); +3.3 and +6.8 points in two synthetic controls (Wallimann 2024). Since the new part is fitted to the first source, R4 checks the size in 2024 and is no independent proof.

**Which count decides.** Linz and Innsbruck: the first count dated nine months or more after the step with the definition of the count before; Salzburg, Carinthia and Styria: the count nearest to the end of 2022 between June 2022 and March 2023; Berlin: tickets sold in 2023. The prediction is given by season. If the definition does not fit, the case is open. **Holders are decided only if four of the six cases are.** Every other count of the cases is reported.

**Trains by line.** Diagnosis only, no third rule: there is no count left that has not shaped a rule.

### 15.5 Decision

- **Holders** pass with H1 to H8. H9 is a condition for saying that the monthly rule holds; the game does not use it. **Travel** passes with R1 to R5. R6 must hold for anything.
- All pass: `passengers`, `tickets.enabled` and `state_tickets.enabled` go on (decision of the coordinator). Travel passes and only cases of cities and states fail while V6 holds: the national ticket may go on alone. Travel fails: all stay off.
- No variant after this commit. If one is needed, an amendment is committed before any outcome is read. Constants and predictions are frozen by a commit; then each outcome is read once.
- Sealed files to be opened after the freeze: `eurostat/rail_pa_total.csv` and `schienen-control/sc_jb2025.txt` for R1. The others stay closed.

### 15.6 First fits, and amendment 1 (written before it is run and before any unseen outcome is read)

**Holders** (15.3, no change): `S` of the states 0.453, `K` 2.489, `join` 0.151, start 0.49. Mean error with a group left out 0.080 (variant G of round 3: 0.092, on four groups).

**Trains** (15.3, no change): `E` = 0.488 [0.335, 0.638], so the value of round 3 stays. With people and jobs by state the railway grows by 9.4 % from 2004 to 2007 (record 8.3), 12.9 % from 2008 to 2015 (18.0; 0.64 points a year too low, inside the limit) and **8.1 % from 2015 to 2019 (11.6; 0.80 points a year too low, limit 0.7: R2 would fail).**

**Amendment 1: a commuter for every job.** The search for the reason led to the growth of the way to work, `(people_a people_b jobs_a jobs_b)^0.25`. If the jobs of the whole country grow by 10 % and the people do not, this makes 5 % more commuters. But every job that is taken is one commuter. The form breaks a balance and is an error, whatever the test says. New form: `(jobs_a jobs_b)^0.5`; for equal growth everywhere the commuters grow with the jobs. No constant is added. `E` is fitted again by the rule of 15.3.

I looked for this error because R2 missed. So **R2 is no evidence for the model any more, only a condition**; R1 is what remains for the travel. The limits do not change. If R2 still fails, the travel fails and there is no second amendment for it.

### 15.7 Constants and predictions (frozen by the commit of this section, before any unseen outcome is read)

**With amendment 1:** `E` = 0.476 [0.324, 0.628]; after-effect of the pandemic 0.613, 0.630, 0.846, 0.910 and 0.942 for 2020 to 2024. Railway 2004 to 2007 +9.8 % (record 8.3), 2008 to 2015 +12.9 % (18.0; 0.63 points a year too low), **2015 to 2019 +8.5 % (11.6; 0.72 points a year too low, limit 0.7). R2 fails, by a hair, and stays failed.** By 15.6 there is no further change for it. So **the travel fails before the seals are opened**, and the unseen cases below decide only what is known about the model, not whether it goes on.

**Travel of the holders:** `c` 0.897 (daily) and 1.062 (long), part of the long travel without a gain 0.164. Check, not fitted, 2022: 12,380 km a holder (12,243) and 26 % new (20 %).

| Test on known data | Result | |
|---|---|---|
| R3 railway 2019 to 2023 and to 2024 | +6.5 % [+3.5, +11.1]; +12.3 % [+9.4, +16.3] | passed |
| R4 new part of the holders' km (railway and other); national ticket of 2024 against none | 21 % (railway alone 25 %); **+7.5 %** (limit 8.0; round 3: 8.5) | passed |
| R5 slope of the 14 events with the new `E` | 1.23 [0.06, 2.27], right sign in 11 | passed |
| H8 states; nation; Geneva and Prague | largest error 12 %; 5.3 %; -2 to +10 % and -7 % | passed, in sample |
| H9 Deutschlandticket 2025 against 2024 | **+4.6 %** (2.5 to 10 wanted; +15.6 % without the rule for monthly tickets) | passed, known |

**Predictions, unseen.** Seasons count from the step on; all in change against the count before.

| | Before | Prediction |
|---|---|---|
| H1 Linz, residents with a yearly pass | 5,413 | by season +32, +59, +82, **+102 (12 months)**, +119, +133, +145, +155 % (24 months), +171 % (30 months) |
| H2 Innsbruck, adults with a yearly pass | 5,000 | +22, +41, +56, **+70 (12 months)**, +81, +91, +99, +106 % (24 months) |
| H3 Salzburg, end of 2022 | 34.8 thousand | **49.8 (+43 %)**; summer 43.8, autumn 47.1 |
| H4 Carinthia, end of 2022 | 1.2 thousand | **4.0 (+236 %)**; summer 2.9, autumn 3.5 |
| H5 Styria, end of 2022 | 10.0 thousand | **38.8 (+288 %)**; summer 27.0, autumn 33.5 |
| H6 Berlin, tickets sold in 2023 | 1.253 million | **3.06 million (+144 %)** |
| R1 railway 2025 against 2024 | | **+1.5 %** (people +0.3 %, jobs 0.0 %, GDP per head +0.4 %, trains +0.3 %, recorded tickets and fares) |

H6 is hard: the count of 2022 holds the summer of the 9-Euro-Ticket, and the Deutschlandticket began in May 2023.
Programs and logs: `data/logs/mobility/ticket4/` (not in the repository).

### 15.8 Results of the unseen tests (opened once, 2026-12-27, after commit `17d4eca8`)

Opened: `ticket3/cases/outcomes.csv` with its documents, `ticket4/cases/outcomes.csv`, `ticket4/inputs/outcomes_chance.csv`; of the sealed files `eurostat/rail_pa_total.csv` and `schienen-control/sc_jb2025.txt`. All other sealed files stay closed.

| | Count that decides (rule of 15.4) | Record | Prediction | Record over prediction | |
|---|---|---|---|---|---|
| H1 Linz | more than 11,600 tickets for residents, 30 October 2017 | +114 % | +201 % | 0.57 | **passed** |
| H2 Innsbruck | over 12,000 adults with a yearly pass, 24 February 2016 | +140 % | +70 % | 2.01 | **failed**, on the limit |
| H3 Salzburg | no count of 2022 with the definition of the 34,764 | | +43 % | | **open** |
| H4 Carinthia | 6,000 tickets sold since the start, 11 January 2023 | +400 % | +236 % | 1.69 | **passed** |
| H5 Styria | 18,222 tickets, September 2022 | +82 % | +235 % (autumn) | 0.35 | **failed** |
| H6 Berlin | 2,309,880 tickets in 2023 | +84 % | +144 % | 0.59 | **passed** |
| H7 mean of the absolute `ln` | five cases | 0.67 | | at most 0.35 | **failed** |
| R1 railway 2025 against 2024 (weak) | Eurostat 14,842 to 14,978 million person-km; regulator +0.7 % | +0.9 % | +1.5 % | 0.6 points | **passed** |

**Reported and not deciding:**

- Linz, June 2018: 13,274 residents, +145 % against +204 % predicted.
- Innsbruck counts all yearly tickets another way: 10,090 in 2015, +41 % on 2014; the prediction for the mean of 2015 is +47 %. With 5,000 adults before (6,000 two weeks after the step less about 1,000 sold) the case is uncertain by itself.
- Salzburg by the yearly statistics of its association, another definition: 20,982 yearly passes of adults in 2021, 45,888 in 2022, 57,542 in 2023. The start was much faster than the model has it. Counted with this, H3 would have failed.
- Styria: 18,222 in September 2022 and 83,278 at the end of 2023 can hardly be the same kind of count; the price fell by a fifth in March 2023. The case counts as failed, because the rule names it.
- Tyrol 2017 (spent): 92,700 to 135,000 in three years. Madrid, passes for the young: 2.48 to 5.79 million a year from 2014 to 2016, with a higher age limit.

**What this says.** The direction is right in all five. The size scatters by a factor of two to both sides: too slow in Innsbruck and Carinthia (and Salzburg), too fast in Linz, Styria and Berlin. The error has no common sign, so no change of one constant repairs it. Definitions of the counts, the promotion of a ticket and what else was on sale differ from place to place, and the model knows only price, reach and the count before. In-sample errors of 6 to 7 % (15.6) gave far too good a picture of that.

### 15.9 Verdict

- **Holders fail** by H2, H5 and H7. **Travel fails** by R2 (0.72 against 0.70 points a year from 2015 to 2019), though R1 and R3 to R5 pass. By 15.5 **the coupling `passengers` and both kinds of tickets stay off.** The national ticket cannot go on alone either, because the travel failed. The fourth model is parked on the branch `game/ticket-travel-4-model`, with all its unit tests repaired; the game keeps the second model.
- **What is better than in round 3:** the effect of the national ticket is inside its bound (+7.5 %; 8.5 before); the Deutschlandticket is met with the rule for monthly tickets (+4.6 %); one elasticity of the trains, 0.476, serves 2004 to 2015 and 2019 to 2025; two errors were found, the half-counted commuters (15.6) and the people and jobs of the test.
- **The railway of 2015 to 2019** grew by 3 points more than people, jobs, income, prices and trains explain. The model has no quality of the timetable (interval, connections, new trains), and 0.476 comes with a wide interval.
- **What unseen data is left:** nothing for the holders among the cases collected so far; of the national ticket the sales after July 2026. For the travel the railway from 2026 on. A test on new cities needs new sources; candidates that were not reached: Porto and Lisbon 2019, Hesse 2017, Paris 2015.
- **Proposal for the owner:** the size of a state's or city's first years cannot be predicted within a factor of 1.4 from price and reach alone. Either the holders are shown as a range of a factor of two, and the test asks whether the record lies in the range, or the law follows the recorded holders and only the response to a *changed* price is modelled. Both are new goals and need a decision; I did not change the goal after the result.

## 16. Fifth round: protocol (written before any fit, 2026-12-27)

Decided by the coordinator: holders of a recorded ticket follow the record; the model gives only the response to what the player changes; a ticket where none was recorded is shown as a range of a factor of two, and the seed draws the outcome inside it; after the record the holders follow the response from the last recorded value.

### 16.1 What is known when this is written

1. **The railway of 2015 to 2019 was tested against a series with a break.** The record of R2 was `rail_pa_typepas` (+11.6 %). It holds only the undertakings with detailed reporting: above 200 million person-km a year by Regulation 91/2003, article 4, and above 100 million since Regulation 2016/2032. `rail_pa_total` holds all railways, and grows by 9.5 %. The difference of the two is 605, 616, 636 and 671 million person-km in 2012 to 2015 and 476, 485, 441 and 491 in 2016 to 2019: some 0.2 bn entered the detailed series in 2016 (+5.1 against +3.2 % in that year). The panel of 25 countries behind `E` and test R1 use `rail_pa_total` already; only the Austrian record did not. That the 0.2 bn are undertakings which passed the lower threshold is an inference from dates and size; the names are not published.
   **The right record is `rail_pa_total` for every year** (2004 to 2007 +10.8 instead of +8.3 %, 2008 to 2015 +16.8 instead of +18.0 %, 2019 to 2024 +12.0 instead of +12.8 %).
   The fourth model gave +8.5 % for 2015 to 2019, so I can see that R2 will probably pass. **R2 is therefore a condition and no evidence**, as in amendment 1. The evidence for the baseline is test (c).
2. **Most holder cases of rounds 3 and 4 lie within a factor of two when the holders are compared, not the change of the holders** (record over prediction for Linz 0.71, Innsbruck 1.41, Carinthia 1.49, Styria 0.54, Berlin 0.75). On the change two of these five lie outside. The range is defined on the holders, because this is what the coordinator decided and what the player reads; that is the wider of the two measures, and both are reported.
3. The record of the price rises of 2025 and 2026 (section 11.5) is spent. It is not used for any fit here.

### 16.2 Model

**Record.** `R(t)`: holders by ticket and season, linear between the counts; before the first law of a state its old passes; after the last count the last value. Nation by category, without free tickets.

**Response.** Two stocks with the same law: one under the law in force (`act`), one under the recorded law (`ref`). Holders `H = R x act / ref`, at most those whom public transport reaches. If the player changes nothing, `H = R` exactly. The stock moves towards

`w = M Phi(Phi^-1(R / M) - ln(P / P_rec) / S)`,

`P_rec` the recorded price (after the last count, the price at the last count); without the law, the old passes. A quarter of the tickets runs out in a season and is renewed by `min(1, w now / w when bought)`, and a part `join` of the gap joins: the law of round 1, whose unseen test was passed.

- **Price above the record: `S` = 2.99 for every ticket.** It is the only value whose response to a rise was tested on unseen figures (U1, U2). No fit.
- **Price below the record:** the nation 2.99, because nothing else is known for it; the states `S`, `K` and `join` fitted to the spent cases of price cuts with a count before: Vienna 2012, Vorarlberg 2014, Geneva 2014, Prague 2015, Graz 2015, Linz 2013, Innsbruck 2015, Berlin 2023; each case the same weight, error in the logarithm. One form, no variants.
- `join` of the nation 0.427 as in round 1.
- **A later start** and a new start after a repeal are responses: `act` begins with 49 % of `w` (nation) or with the old passes (states).

**Range.** A ticket that comes into force before its recorded introduction has no record. Its holders are `F x` the model of section 15.3 (price, reach, build-up; levels from the tickets of 2024), `F = 2^x` with `x` drawn once from -1 to 1 by the seed of the campaign; never fewer than the old passes and never more than those reached. It keeps `F` as long as it is in force. The view gives both ends and never `F`.

**Travel.** As in section 15, with the recorded holders. Fitted again by the rules of 15.3, unchanged: `E` with the record of 16.1; the after-effect of the pandemic; `c` and the part without a gain from the three figures of 2023. No quality of the timetable is added and no factor for a period. The share of people, jobs, income, prices, trains and new lines in the growth of 2015 to 2019 is reported.

### 16.3 Tests

| | Test | Passed if |
|---|---|---|
| **(a)** unseen | holders after an introduction or a price cut of a quarter or more, cases from new sources | the record lies between half and twice the model's holders in **at least 80 % of the cases**; at least five cases, else open |
| (a0) calibration, spent | the same for the cases of rounds 3 and 4 | reported, 80 % |
| **(b)** unseen | holders after a smaller change of the price of an existing pass | right sign in three of four; slope of the record on the prediction (through zero, logarithms) between 0.5 and 2; lower end of its 90 % interval (resampled cases) above zero; at least five cases, else open. This is the criterion of V7 |
| **(c)** unseen | growth of railway person-km over five years to 2019 in countries never used for a fit | mean absolute error, every country with the same weight, at most **0.7 points a year**; at least three countries, else open |
| (d) | railway of Austria in 2026 | prediction only; no figure exists |
| R1 to R5 | section 15.4 | as written there, limits unchanged; the record by 16.1 |
| R6 | T0 to T2, S3 to S9 | as before. T1c (holders) is true by construction now |

**Rules for the cases, fixed before I know any.** A second agent collects them; the counts after the change lie in files without read permission.

- (a) and (b): every case with an open count after the change counts, whatever its result. The count that decides is the first one nine months or more after the step with the definition of the count before; if there is none, the first with a comparable definition, marked. Reach by 15.3 (`K` times the share of public transport in the trips). A monthly ticket by the monthly rule of 15.3.
- (a) without a pass before: the level is the mean of the levels of the nine states, at the price in Austrian purchasing power of 2020.
- (b): the record is the change less the trend of the counts before (at least three yearly counts in up to five years), else less the growth of the people. A case whose window contains 2020 or 2021 is left out.
- (c): elementary law of 14.3, `ln(person-km / people) = E ln(trains) + 0.47 ln(income) - 0.34 ln(real fare)`; windows of five years that do not overlap, counted back from 2019. Out: windows with a recorded change of the statistics, a line closed for months or opened for high speed, or a jump of more than 25 % in a year in the trains; and countries without one of the series. The reason is written down before the freeze.
- A case that is dropped is named with its reason before the freeze.

**Reported and not deciding:** the measure of (a) on the change; how often "nothing changes" would lie within a factor of two, because a wide range is easy to meet; the share of windows of (c) within 0.7 points; the error of (c) for a guess of growth with the people alone.

### 16.4 Decision

- R1 to R6, (a), (b) and (c) pass: `passengers`, `tickets.enabled` and `state_tickets.enabled` go on.
- The nation goes on alone, with `passengers`, if R1 to R6, (a) and (c) pass and (b) fails or stays open: the response to its own price has its own unseen test (U1, U2), the states have none.
- (c) or one of R1 to R6 fails, or (a) fails: everything stays off.
- An open test is not a passed one.
- Constants and predictions are frozen by a commit; then every outcome is read once. No variant after this commit without an amendment committed before an unseen outcome is read.

**Trains by line: no third rule, the limit is stated.** The table in use holds the count of 2020 on nearly all lines that have one. The four misses (section 16.2 of `mobility-model.md`) could be repaired by giving a line every train that calls at both of its ends, but that is the check Z3 itself: it would then be true by construction, and nothing would be left to test the rule with. On the largest miss, Vienna to Bruck an der Leitha, the repaired rule would give 65 trains, the table has 78 and the count 80.

### 16.5 First fits of the baseline: R2 passes, R5 fails (written before any unseen outcome is read)

By the unchanged rule of 15.3 with the record of all railways: **`E` = 0.525** [0.373, 0.678] (0.476 with the series that has the break). After-effect of the pandemic 0.614, 0.631, 0.847, 0.909 and 0.940 for 2020 to 2024.

| | Model | Record | Error, points a year |
|---|---|---|---|
| 2004 to 2007 | +10.1 % | +10.8 % | -0.22 |
| 2008 to 2015 | +13.2 % | +16.8 % | -0.44 |
| 2015 to 2019 | +8.7 % | +9.5 % | **-0.18** (limit 0.7; round 4 -0.72 against the other series) |

**R5 fails by its own criterion.** The slope over the 14 events abroad is 1.21 [0.05, 2.26], inside the limits, but the sign is right in 10 of 14 events and three of four are asked for (11 of 14 with `E` below 0.5). The event that changes sides is Latvia 2019 to 2024, from +0.1 to -0.7 %. The test hangs on a tenth of a point, but the rule for `E` was committed before this was known, and the value 0.476 rests on a record with a break. So `E` stays 0.525, and there is no amendment for R5.

**Consequence by 16.4: everything stays off in this round, whatever the unseen tests give.** They are run all the same, because they say whether the new form of the holders holds.

### 16.6 Amendment 1: the reach of the response (written before it is run and before any unseen outcome is read)

The fit of 16.2 to the eight spent cuts gives `S` 0.551, **`K` 1.643**, `join` 0.401 (error 0.13; 0.23 with a case left out). This `K` contradicts the record: in Tyrol public transport would reach 16 % of the adults and in Vorarlberg 21 %, where 19 and 24 % held a ticket at the end of 2024. The response needs `R < M`, so the form cannot be computed there.
Change: `K` keeps the 2.489 of section 15.6, which was fitted together with the counts of the states; `S` and `join` are fitted to the eight cuts. One constant fewer, and the same reach in both laws of the game. No other value of `K` was tried.

### 16.7 Freeze: results on known data and predictions for the unseen cases (no unseen outcome has been read)

**Known data.** Constants: response of the states `S` 0.601, `join` 0.260, `K` 2.489; of the nation 2.99 and 0.427; `E` 0.525; `c` 0.895 and 1.057; part without a gain on long travel 0.165.

| | Result | |
|---|---|---|
| Fit to the eight spent cuts | error in the logarithm 0.18; 0.23 with the case left out | no criterion |
| R1 | 2025 against 2024 +1.8 %, record +0.9 % (spent) | passed |
| R2 | section 16.5 | passed |
| R3 | 2019 to 2023 +6.6 % [+3.5, +11.0], record +8.9; 2019 to 2024 +12.6 % [+9.9, +16.9], record +12.0 | passed |
| R4 | national ticket +7.5 % of the railway (limit 8.0), new travel 21 % | passed |
| R5 | 10 of 14 signs, 11 needed | **failed** |
| R6, T2c and S8 | the effect must depend only on the time since the decision, not on the calendar | **failed as written** |
| R6, others | T0, T1a to T1d, T2a, T2b, T2d, T2e; S3 to S7, S9 | passed |

**T2c and S8 contradict the task of this round, which I overlooked in the protocol.** A ticket that follows its counts depends on the calendar, because the counts do. Two introductions before the record give the same curve; that part passes. The criteria were not rewritten: R6 counts as failed.
S3 and S6 were adapted to the new model in the code of the test: S3 now starts from the old passes and runs to the count of 2015, S6 is bounded by the people whom public transport reaches. Their figures are therefore not the same test as in round 4.
The spent case of Vorarlberg is weak: 5,375 and 18,281 hold only the full and the reduced price, while the state reported 41,195 state-wide passes for January to October 2014, and the source of the two figures was not found again.

**Growth of the railway from 2015 to 2019, each cause alone:** people and jobs +3.5, trains +3.0, income +3.3, opened lines +0.4, fares -0.5, fuel price -1.0 %; model +8.7, record +9.5 %.

**(a) Introductions and cuts of a quarter or more.** One case can be computed, five are needed: **open**.

| Case | Prediction | |
|---|---|---|
| Berlin, pupils, free from 1 August 2019 | from 81,429 subscriptions to 176,900 on 1 May 2020 (nine months), 193,800 after twelve | range 88,500 to 241,900 at nine months; the upper end is the number of those reached |

Marked: the count before holds two operators and no monthly cards (about 30,000) and no tickets for low incomes (about 64,000). Share of public transport 0.27, as for Berlin in 16.2; a free ticket is wanted by all who are reached.
Dropped before the freeze: Paris region 2015 (price before the change missing; a single price for zones is no cut of a quarter for all); Brussels pupils 2021 (the only count is 16 days into the school year, against whole years; those entitled and the share of public transport missing); Strasbourg 2021 (the count before is only a lower bound of another definition; share of public transport missing); Porto, Lisbon, Hesse, Munich and Nuremberg pupils (no count before or no count after).

(a0), spent: holders of the record over those of the model. Introductions of rounds 3 and 4: Linz 0.71, Innsbruck 1.41, Carinthia 1.49, Styria 0.54, Berlin 0.75: 5 of 5 within a factor of two; on the change 0.57, 2.01, 1.69, 0.35, 0.59: 3 of 5. These figures come from the law of round 4.

**(b) Smaller changes of the price.** Three cases can be computed, five are needed: **open**.

| Case | Real price | Prediction | Count that decides | Trend before |
|---|---|---|---|---|
| Switzerland, GA, December 2016 | +5.0 % | -2.25 % | end of 2017 | +1.7 % a year (2013 to 2015) |
| Nuremberg, JahresAbo, January 2019 | +1.3 % | -0.5 % (mean of the year) | 2019, only comparable count | +0.8 % a year (2016 to 2018) |
| Dresden, August 2018 | +0.4 % | -0.12 % | 2019 on the base of 2017 with the new definition, marked | +6.1 % a year (2015 to 2017) |

Dropped: Basel, December 2023 (trend and level before touched by 2020 and 2021; reported only, prediction -0.4 % for 2024); Cologne 2019 (price change missing); Vienna 2026 (no open count found); Stuttgart 2019, BahnCard, Halbtax and other years of the GA (series missing or overlapping).
Population, consumer prices and the shares of public transport of 0.13 (Switzerland, Nuremberg) and 0.20 (Basel) are entered from general knowledge, without a source. Two of the three predictions are smaller than any count can show. The set is therefore too weak to support the law even if it had five cases.

**(c) Railway abroad.** Two windows remain, three countries are needed: **open**.

| Window | People | Trains | Income | Real fare | Prediction |
|---|---|---|---|---|---|
| United Kingdom 2014 to 2019 | +3.0 | +6.4 | +7.0 | +4.4 | **+1.64 % a year** (people alone +0.60) |
| North Macedonia 2009 to 2014 | +0.8 | -11.2 | +13.9 | +32.5 | **-1.90 % a year** (people alone +0.16) |

(Causes: logarithms times 100.) Out: United Kingdom 2004 to 2009 (high-speed lines 2007 and 2009) and 2009 to 2014 (measure of the train-km changed in 2010); North Macedonia 2014 to 2019 and Turkey, all windows (trains jump by more than 25 %; high-speed lines in Turkey from general knowledge); Netherlands (trains missing 2012 to 2017); Japan, all windows (high-speed openings 2010, 2011, 2015 and 2016, closures of 2011, trains missing in 2004).

**(d) Railway of Austria: 2026 against 2025 +0.9 %** (+0.7 without the Koralm line). People +0.31 % and income +0.4 % as from 2024 to 2025, my assumption; recorded prices of the tickets; fuel, other fares and train-km of 2025, because no figure for 2026 was used.

Hashes (SHA-256, first 16) of the files in `data/logs/mobility/ticket5`, not in the repository: `response/law.py` 3003b369456928e7, `response/unseen.py` 29855325e25c763c, `panel/predict.py` b16f03ff6200a4b9, `cases/inputs.csv` c85197b0b580c35e, `cases/examined.csv` 435c99ab77940fd7.

### 16.8 Results of the unseen cases (opened once, on 27 December 2026 after the freeze `2469e9af`)

Opened in `data/logs/mobility/ticket5`: `cases/outcomes.csv`, `panel/sealed/eurostat_pkm.csv`, `panel/national/outcomes.csv`. Nothing in `data/logs/mobility/sealed` was opened in this round.

**(a) open; the only case lies outside the range.** Berlin, pupils, 1 May 2020: 360,186 subscriptions of the two operators against 176,900 predicted, 2.04 times, and above the upper end of 241,900. After a year (1 August 2020) it is 1.9 times. Every pupil holds the free ticket; the model lets only 67 % be reached. A part of the rise is the definition: some 94,000 a month had other tickets of the same tariff before. The case counts as a miss.

**(b) open; the direction is right in one of three cases.**

| Case | Counts | Less the trend | Prediction |
|---|---|---|---|
| Switzerland, GA | 460,000 to 480,000 (end of 2017) | **+0.8 %** | -2.25 % |
| Nuremberg, JahresAbo | 565,770 to 576,647 | **+1.1 %** | -0.5 % |
| Dresden | 150,100 to 161,100 (2019) | -5.0 % | -0.1 % |

Slope -0.3. The steps are small against the trends, so this says little about the law, but it does not support it. Reported only: Basel 2022 to 2024 (both cantons) +7.7 %, a recovery after the pandemic.

**(c) open; one country fits, the other does not at all.**

| Window | Model | Record | Error, points a year | Error with the people alone |
|---|---|---|---|---|
| United Kingdom 2014 to 2019 | +1.64 | +2.11 (Eurostat); +1.19 (national regulator) | -0.47 | -1.51 |
| North Macedonia 2009 to 2014 | -1.90 | -12.39 | **+10.5** | +12.6 |

Mean absolute error 5.5 against the limit of 0.7; one of two windows within 0.7. Of the six excluded windows two lie within 0.7: Turkey 2004 to 2009 (+0.71 against +0.52) and 2014 to 2019 (+6.69 against +7.27); United Kingdom 2009 to 2014 has +0.96 against +4.17. **The elementary law misses growth that comes from something other than trains, income and fares**, in both directions.

### 16.9 Verdict: everything stays off

| Test | Result |
|---|---|
| R1 to R4 | passed (R1 and R2 on data known before) |
| R5 | **failed**, 10 of 14 signs, 11 needed |
| R6 | **failed as written** (T2c, S8) |
| (a0) spent | 5 of 5 within a factor of two |
| (a) unseen | open, 1 case of 5; that case is a miss |
| (b) unseen | open, 3 cases of 5; 1 of 3 signs |
| (c) unseen | open, 2 countries of 3; mean error 5.5 points a year |
| (d) | 2026 against 2025 +0.9 %, waits for the record |

By 16.4 `passengers`, `tickets.enabled` and `state_tickets.enabled` stay off. The holders that follow the record, the response and the range are built and can be switched on by hand. No constant was changed after the freeze.

**What a next round needs:** a criterion for T2c and S8 that fits holders that follow counts (independent of the calendar only before the record begins); a reach that grows when a ticket is free; more openly published counts before and after (Nuremberg pupils lack one report); and a decision whether R5, which hangs on one event of 0.7 %, is worth a wider set of events.

**Commuters** (amendment 1 of section 15): the growth of commuting now follows the jobs at both ends, `(jobs_a jobs_b)^0.5`, instead of the mean of people and jobs. This is an error of main's switched-off model and is corrected on this branch whatever the tests say.

## 17. Sixth round: amendment and predictions (written before any new outcome is read, 2026-12-28)

The model is the one frozen at `2469e9af`. No constant changes, no refit. This round completes the evidence and reads the verdict.

### 17.1 Decisions of the coordinator

1. **T2c and S8 apply to the time before the record begins.** Holders that follow counts must depend on the calendar. The criterion is now: two introductions before the first recorded ticket give the same curve. Both programs already compute this part.
2. **R5 is repeated on a wider set**, defined below before its outcomes are collected. Criterion in the same form: right sign in at least 11 of 14 events (79 %), slope through zero between 0.5 and 2, lower end of its 90 % interval above zero.

### 17.2 How the cases were collected, and what is not blind

Assisting agents collected the inputs with documents and were told neither to report nor to use a figure after a step; several came across one and marked the case ("seen"). I have read none. The predictions come from frozen formulas, so nobody could bend them; what remains is the choice of the cases, and the rules for it are below. **From general knowledge I expect** that several hundred thousand young people in Scotland hold the free bus card, which is more than the model allows, and that ridership of Mexico City fell after 2013. Neither changed a rule.
The search was wide but not complete: many cities on the list were not examined or gave no document. That is a limit, and no selection by result.

### 17.3 R5, wider set: 57 events, at least 30 needed, 45 right signs needed

An event is a change of the **real** fare (fare less consumer prices) of at least 8 % on a national or regional railway or a city network, rise or cut. Prediction as in 14.4, `-1.6 ln(1 - 0.2125 (1 - r))`. Record: change of travel less 0.525 times that of the service, less the comparison named here.

| Group | Rule | Events |
|---|---|---|
| Known, 14 | section 14.4, records unchanged: 10 right signs | |
| National railways, 14 new | Eurostat, all countries of the panel, prices alone: 8 % in a year or 12 % in two; from the year before to the year after; at least 8 % left over the window. Out: overlap with a known event, years after 2019 (donors, or seen), Greece (14.4), trains that jump by more than 25 %. Less people, 0.47 times income and the median of the countries without an event in the window. The person-km of these windows were inside the fit of `E`, but nobody looked at them one by one | CZ 2007-2010 (+12.4 %), EE 2004-2007 (+17.7 %), EE 2007-2011 (+27.8 %), HU 2005-2008 (+35.9 %), IE 2008-2011 (+13.1 %), IT 2008-2012 (+15.1 %), LT 2005-2008 (+11.6 %), LT 2008-2011 (+26.4 %), LT 2013-2016 (+13.1 %), LV 2006-2011 (+68.7 %), LV 2014-2017 (+9.9 %), PT 2010-2014 (+21.4 %), RO 2005-2008 (+14.8 %), SK 2010-2013 (+32.8 %) |
| United States, 18 new | the 50 largest agencies of 2002; general fare changes 2003 to 2018 whose average, or prices of single ticket and monthly pass, stand in a primary document; steps within 12 months are joined; the four agencies of New York with one common step are one event. National Transit Database: twelve months before the first against twelve after the last step, less the median of the other agencies without a known step in that time. People and income cancel against them only roughly | NYCT-2009 (+11.6 %), CTA-2009 (+13.6 %), SF-2003 (+23.9 %), SF-2009 (+30.5 %), MBTA-2012 (+21.3 %), MBTA-2016 (+8.4 %), NJT-2010 (+22.5 %), NJT-2015 (+8.8 %), MARTA-2009 (+22.1 %), MARTA-2011 (+27.9 %), SEPTA-2013 (+9.0 %), HNL-2003 (+37.8 %), HNL-2009 (+40.5 %), KCM-2008 (+34.6 %), KCM-2010 (+25.3 %), KCM-2015 (+11.2 %), DART-2009 (+24.9 %), ACT-2009 (+16.8 %) |
| Other networks, 11 new | the same limit; last full year before against first full year after (a step in the first days of January counts for that year); joined and merged as above; less people, 0.47 times national income and the network's own trend of up to three years before | LON-BUS-0506 (+22.9 %), LON-BUS-10 (+9.0 %), LIS-11 (+11.9 %), POR-11 (+11.0 %), MAD-11 (+21.7 %), TOR-10 (+8.0 %), CDMX-10 (+43.6 %), CDMX-13 (+60.3 %), SAO-10 (+12.2 %), PRG-08 (+15.7 %), PRG-11 (+9.4 %) |

**Real changes are given in brackets.** All 43 new events are rises, because the cuts were in the first set: the wider set tests the other direction of the law. **Chance to pass if the law is exactly true:** about 84 %, from the scatter of windows without an event (6 to 10 %) and an assumed 5 % for a network over a year. With the national events alone it would be 54 %, so a narrow miss would say little and a clear one much.
Dropped or not usable: 34 US steps (31 without a document for the average or the pass, 3 below the limit), 13 agencies not reached; London Underground, London bus 2004 and 2007, New Zealand 2022, Madrid 2012, Sao Paulo 2015 (below the limit or in the pandemic); Rome, Milan, Turin, Buenos Aires, Brisbane, Tallinn, Budapest (documents missing); Dunkirk, Montpellier and some twenty others were not examined.

### 17.4 (a) Tickets without a record: eight cases, five needed

Rules of 16.3 unchanged: record between half and twice the model in at least 80 % of the cases; the first count nine months or more after the step (a yearly number of sales: the first full year; monthly tickets: tickets in a month). A free ticket is wanted by all who are reached. No pass before: law of 15.3 with the mean level of the nine states, price in Austrian purchasing power of 2020. For a ticket held before: response of 16.7. **New rules, before any outcome:** a case needs a pass for a period as its unit, so registrations of a payment card (Malta 2022) are out; the price of the pass itself must change (England 2006 is out: the pass was free before).

| Case | Before | Reached | Thousand after 12 months | after 24 |
|---|---|---|---|---|
| Portugal, rail pass 49 to 20 EUR a month, October 2024 | 2,680 | 34 % | 153.1 [76.5 to 306.1] | 157.1 [78.6 to 314.3] |
| Geneva, under 25 free, January 2025 | 48,650 | 45 % | 51.4 [48.7 to 51.5] | 51.5 [48.7 to 51.5] |
| Bari, yearly pass 250 to 20 EUR, February 2023 | 2,658 | 40 % | 78.2 [39.1 to 112.1] | 100.9 [50.4 to 112.1] |
| Scotland, buses free under 22, January 2022 | 0 | 22 % | 143.4 [71.7 to 208.3] | 174.7 [87.3 to 208.3] |
| Slovenia, pensioners free, July 2020 (counts from 2022) | 0 | 11 % | 44.2 [22.1 to 64.2] | 53.8 [26.9 to 64.2] |
| Slovakia, trains free for pupils, students and pensioners, November 2014 | 0 | 42 % | 740.7 [370.3 to 1076.1] | 902.1 [451.1 to 1076.1] |
| Hungary, county and country pass, May 2023 | 0 | 67 % | 2075.0 [1037.5 to 4149.9] | 2310.2 [1155.1 to 4620.3] |
| Seoul, Climate Card, January 2024 | 0 | 100 % | 1347.9 [674.0 to 2695.9] | 1500.7 [750.4 to 3001.4] |

Weak inputs, all from documents: Portugal has a mode share for Lisbon and Porto only (mean 13.5 %), and the ticket also covers more trains; Bari commuting trips only; Scotland and Slovenia all adults instead of those entitled; Slovakia 28 % of motorised trips times the 60 % of trips that are motorised; Geneva counts yearly passes plus a twelfth of the monthly ones; its people are 5 to 24 years old.
Dropped: Strasbourg 2021 (count before is a lower bound of another definition, start in the pandemic); Porto 2019 (cut below a quarter); Portugal's pass of 2023 (its count is the start of the case above); Berlin 65plus, Berlin 29 euros, Hesse, Bavaria and pupils of North Rhine-Westphalia (overlap with the Deutschlandticket); Warsaw, Krakow, Flanders (no cut of a quarter); Ireland (discount card); Luxembourg, Dunkirk, Czechia 2018, Estonia (no holders to count). **No count before:** Lisbon 2019, Hesse pupils 2017, Montpellier, Brussels, Wallonia, Spain 2022, Tallinn, Paris 2015, Basel, Bonn, Wales, Lille, Stavanger, Genoa, Denmark, Baden-Wuerttemberg, Bavaria pupils.

### 17.5 (b) Changes of the price of a pass: one case, five needed, so open whatever it says

New minimum: 4 % real, because smaller steps drown in the trend (16.8). Three searches (some 600 calls) gave **one** case that meets all rules.

| Case | Real price | Prediction, first year | |
|---|---|---|---|
| Madrid, monthly pass, January 2009 | +8.0 % | **-2.5 %** | counts 2004 to 2008, trend -0.1 % a year |
| Madrid, monthly pass, 2013 on 2011 | +5.4 % | -1.8 % | reported only: overlaps the first |
| Mannheim, yearly pass, 2015 and 2016 | +4.6 % | -1.9 % in the first year of the joint step | reported only: the price rise stands in a press reprint |

Dropped: Swiss GA 2014 (the count of 2015 was an input of round 5: spent); GA and Halbtax 2010 and 2012 (counts 2008 to 2010 missing); GA 2007, 2011, Halbtax 2014, Freiburg 2012 (below 4 %); Munich and Helsinki 2019 (year after in the pandemic); Vienna 2026 (no full year); Lisbon 2011, Toronto 2010, Dresden, Cologne, Berlin, BahnCard (price or counts missing); Hamburg, Stuttgart, London, Zurich, Paris, Brussels, Stockholm, Copenhagen, Prague, Budapest and others (no yearly holders found).

### 17.6 (c) Railway abroad: six new countries, three needed

Law, windows and limit of 16.3 (mean absolute error 0.7 points a year, each country the same weight). Countries: none of the 25 of the fit and none of round 5; examined were all with a national railway statistics that could be read. **Rule for outliers, before looking:** out is a window whose network runs fewer than 5 million passenger train-km a year (one large order or one closed line then moves the total), or whose trains jump by more than 25 % between two years with a figure, or that holds the opening of a high-speed line. By this rule North Macedonia (some 1.4 million) would have been out; round 5 is not rewritten, and its two countries are not counted again.

| Window | Prediction, % a year | People alone | |
|---|---|---|---|
| Israel 2014-2019 | +7.06 | +1.96 | counts |
| Israel 2009-2014 | +4.46 | +1.88 | counts |
| Netherlands 2014-2019 | +2.24 | +0.56 | counts |
|  Serbia 2014-2019 | +1.11 | -0.53 | out: trains jump by more than 25 |
| Serbia 2009-2014 | -1.90 | -0.52 | counts |
| South Korea 2004-2009 | +4.08 | +0.50 | out: high-speed line 2004 inside |
| South Korea 1999-2004 | +2.37 | +0.62 | out: high-speed line 2004 inside |
| South Korea 1994-1999 | +4.65 | +0.87 | counts |
| Taiwan 2014-2019 | +1.45 | +0.16 | counts |
| Taiwan 2009-2014 | +3.72 | +0.28 | counts |
| United States (Amtrak) 2009-2014 | +1.60 | +0.80 | counts |

Weak: the Dutch trains grow by an even 1.9 % a year from 2015 on, which looks like an estimate of the office; the Taiwanese fare is the unchanged tariff, and the count is the state railway without the high-speed company; Israel has no exclusion for the line to Jerusalem (2018, below 200 km/h). For all of Serbia's lines in the floods of 2014 no document on closures was collected. Incomplete: India, Bosnia, Montenegro (one input each), Georgia, Moldova, Ukraine, Russia, Kazakhstan, Argentina, Chile, South Africa, Morocco, Tunisia, Malaysia, Indonesia, Thailand, Australia, New Zealand, Canada, Mexico (trains or fares); Egypt, China and Brazil were not searched.

### 17.7 Decision

As decided by the coordinator: all of (a), (b), (c), R1 to R5 (wider) and R6 (as amended) pass: the coupling and the recorded tickets go on. (b) fails: nothing goes on, diagnosis for a next round. Only (a) fails: nation and recorded state tickets may go on, a ticket without a record is refused. Only (c) fails: nothing goes on. **An open test is not a passed one (16.4), and (b) is open already, so nothing goes on by this round.** The tests are run all the same.
Outcomes are read once after this commit, into `data/logs/mobility/ticket6/sealed`, with a log of each opening. Programs (SHA-256, first 16): `r5.py` ed6389b57c5faa92, `us_events.csv` c24de87199e21722, `world_events.csv` 7f5196912db4b24a, `a.py` 91e75171273f5467, `b.py` 083868abe4637f34, `c.py` 3e5ac73359446c3d, `panel/events.py` abf328bc0fc4e8c2.

### 17.8 Results (outcomes read once, on 28 December 2026 after the amendment `9b8ad4bf`)

| Test | Criterion | Result |
|---|---|---|
| **(a)** ticket without a record | record within half to twice of the model in 80 % of at least five cases | **failed**: 2 of 8 |
| **(b)** price change of a pass | five cases; three of four signs; slope 0.5 to 2 | **open**: one case |
| **(c)** railway abroad | mean absolute error at most 0.7 points a year, three countries | **failed**: 1.71, five countries |
| R1 to R4 (known, run again) | as in 16.7 | passed, same figures |
| **R5**, wider | 45 of 57 signs; slope 0.5 to 2, lower end above zero | **failed**: 32 of 57 signs; slope 0.54 [0.20, 0.91] |
| R6 as amended | T2c and S8 before the record | passed: the curves of two introductions before the record are identical, for the nation and all states |

**(a)**

| Case | Count that decides | Model then | Record over model |
|---|---|---|---|
| Portugal, rail pass | 67,000 passes sold in September 2025 (month 11, "over") | 153,100 | 0.44 |
| Geneva, under 25 free | 108,994 in 2025 | 51,000 | 2.14 |
| Bari, pass for 20 EUR | 26,714 yearly passes in 2024 | 92,900 | 0.29 |
| Scotland, free buses under 22 | 535,231 cards, October 2022 (month 9) | 131,800 | 4.06 |
| Slovenia, pensioners free | 230,000 holders, September 2023 (press on ministry figures) | 59,600 | 3.86 |
| Slovakia, free trains | 847,404 registered, November 2015 (press; ministry 845,692) | 740,700 | **1.14** |
| Hungary, county and country pass | 616,565 passes sold in February 2024 (month 9) | 1,901,000 | 0.32 |
| Seoul, Climate Card | 700,000 activated cards, January 2025 | 1,348,000 | **0.52** |

Seoul has no count of monthly charges in month 9 or later, so its holders decide; the growth of the cumulative charges would give about 850,000 a month (0.63). Other readings (Portugal 54,000 as the mean of the year, Hungary 809,000 as the mean of 2024, about 100,000 active users in Slovenia) change the number of hits by one at most.

**(b)** Madrid 2009: passes -10.6 % less the trend, prediction -2.5 %: direction right, four times as large, in a year of recession and of a new card that made a pass valid for 30 days from its first use. Reported only: Madrid 2013 on 2011 +0.7 % less the trend (-1.8 predicted), Mannheim 2015 +1.2 % (-1.9 predicted).

**(c)** Error in points a year, model less record: Israel -0.51 and +0.14, Taiwan -1.93 and +1.43, Amtrak -0.85, Serbia 2009 to 2014 +0.86, South Korea 1994 to 1999 +4.83 (the crisis of 1998 lies in the window). Without South Korea the mean is 0.93, still above the limit. A guess with the people alone has 2.34. **The Netherlands dropped out**: Eurostat has no person-km for 2014 in the named series. The sum of its quarters gives -0.7, the reports of the Commission +1.9 % a year against +2.2 predicted; the test fails with either. Out by the rules, for information: Serbia 2014 to 2019 +9.96, South Korea 1999 to 2004 +2.47 and 2004 to 2009 +2.16.
The program stopped once at an empty line for the Netherlands in the file of outcomes; a copy that skips empty lines gave the result, nothing else was changed.

**R5** by group:

| Group | Right signs | Slope [90 %] |
|---|---|---|
| known, 14 (13 of them cuts from 9 to 45 %) | 10 | 1.21 [0.05, 2.26] |
| new, 43, all rises | **22** | 0.34 [0.04, 0.62] |
| of these national railways, 14 | 9 | 0.57 [-0.17, 1.39] |
| United States, 18 | 7 | 0.15 [-0.13, 0.44] |
| other networks, 11 | 6 | 0.29 [-0.22, 0.52] |

This is no narrow miss: a true law passes in 84 of 100 cases by the estimate of 17.3, and 22 of 43 is chance. Looked at afterwards, and so no test: the 21 rises of 20 % and more do no better (10 right) than the smaller ones (12 of 22), and events that touch the years 2008 to 2011 (14 of 27) no worse than the others (8 of 16). The law expects -5.7 % in the median event, the record has -1.0 %.
Limits of the comparison: prices of the single ticket and the monthly pass stand for the mean fare in many US events; the comparison agencies may have had steps that were not found, which pulls the effect to zero; people and income of the cities are not in the US figures.

### 17.9 Verdict: everything stays off

(a), (c) and R5 failed, (b) is open. By 17.7 `passengers`, `tickets.enabled` and `state_tickets.enabled` stay off. No constant was changed. Every new outcome is spent now.

### 17.10 Diagnosis for a seventh round

These patterns were seen after the fact. They are ideas to test on other cases, not findings.

1. **The reach is wrong in both directions, and price tells which.** Free tickets lie far above the model in three of four cases (2.1, 4.1, 3.9 times; Berlin 2019 in 16.8: 2.0), because `M = 2.489 x share of public transport` caps those who may hold one. A free card is taken by people who hardly ever travel; it needs no reach. Tickets with a price lie below it in all four cases (0.29, 0.32, 0.44, 0.52). In Hungary and Seoul the level came from the Austrian states; in Portugal and Bari the count before was very small, and the response to a cut of 59 and 92 % came out too strong. One factor of two cannot cover an error that has a sign. A next form needs two laws: registration for a free card, and purchase of a paid one, with a level that does not come from Austria alone and a response that flattens for deep cuts.
2. **The response to a price that rises is weaker than the law, in travel.** The slope is a third for rises and about one for cuts, but the two sets differ in more than the sign (railways after 2019 against cities before it). An asymmetric law is a guess until it is tested on cuts and rises of the same networks. For passes almost nothing is known: over two rounds six observations, two with the right sign, most of them smaller than the noise.
3. **The railway needs more than people, trains, income and fares.** The errors go both ways and are largest where a crisis, a rival line or a new timetable falls into the window. The limit of 0.7 points a year was met by Israel only. That the Austrian record is met (R2, R3) says less than it seems: the elasticity of the trains was fitted with the Austrian years 2004 to 2015.
4. **The size of R4 rests on one source.** The effect of the national ticket (+7.5 %) is fitted to the Court of Audit and checked by nothing unseen.

**What can go on without these laws:** the recorded tickets with their recorded holders need none of (a) and (b), but their effect on travel needs the coupling, and that fails with (c) and R5. The honest alternative is to show the holders, prices and public money of the recorded tickets as history, without any effect on travel. That is a new goal and needs a decision of the owner.

**What a request of the owner would add** (no letter was sent): SBB or Alliance SwissPass, GA and Halbtax at the end of 2008 to 2010 (two cases for (b), since the windows of the four steps overlap); the Verkehrsverbund Rhein-Neckar, its price releases for 2015 and 2016 (one case, though its outcome is read now); the Toronto Transit Commission, Metropass sales 2005 to 2009; Carris, prices and sales of passes 2010 to 2012; the operators in Dresden and Cologne, price history; Ticino, the sales report Arcobaleno 1997 to 2010 (its page refuses programs); Lisbon, passes sold in 2018. With all of them (b) would have about five cases.

## 18. Seventh round: two laws for tickets, a new response to fares, a new baseline (2026-12-28)

### 18.1 Reservation of the test data (committed before any outcome of it is read and before any fit)

**Rule.** Spent, and therefore for development: every case whose figure after the change was read in rounds 1 to 6 (the 57 fare events, the holder cases of sections 11 to 17, the 25 countries of the panel, and the United Kingdom, North Macedonia, Israel, Serbia, South Korea, Taiwan, Turkey and Amtrak).
**Everything else is reserved for the test.** There is no split by chance: the unread cases are few, so none of them is used for development. A case belongs to the test by its place and date, never by its result.
Collecting agents store the figures after a step in files without read permission and do not report them. A case whose outcome was displayed to a collecting agent stays in ("seen by the collector"); a case whose outcome I have read is out.

| Group | Reserved |
|---|---|
| F1 fares, United States | agencies outside the 18 events of 17.3: BART (90003), GTJC (20147), New Orleans (60032), Las Vegas (90045), San Antonio (60011), Detroit (50119), Puerto Rico (40105), Nashville (40086), Liberty Lines (20079), Long Beach (90023), San Diego Trolley (90054), Cincinnati (50012), Buffalo (20004); the 34 steps of the 50 largest agencies that lacked a document in round 6; and the agencies of rank 51 to 150 by trips in 2002. Outcome: National Transit Database (public domain), monthly trips and vehicle miles |
| F2 fares, Great Britain | Department for Transport, bus: English metropolitan areas, English non-metropolitan areas, Scotland, Wales (journeys, vehicle miles, fares index). Office of Rail and Road, railway: journeys and passenger-km by sector or by franchised operator. The national total of the railway and the buses of London are spent |
| F3 fares, other official series | Statistics Canada, Swiss Federal Statistical Office, Statistics Norway, Statistics Sweden, Statistics Denmark, Destatis by state, Australia (BITRE), New Zealand |
| F4 fares, cities | the cities marked "not examined" in round 6: Dunkirk, Montpellier, Aubagne, Niort, Copenhagen, Stockholm, Gothenburg, Oslo, Manchester, Liverpool, Northern Ireland, Dublin, Paris 2015, Barcelona, Athens, Warsaw, Krakow, Bratislava, Bucharest, Belgrade, Genoa, Bologna, Florence, Naples, Montreal, Vancouver, Ottawa, Calgary, Edmonton, Sydney, Melbourne, Perth, Adelaide, Hobart, Auckland, Wellington, Singapore, Hong Kong, Seoul, Tokyo, Osaka, Taipei, Beijing, Delhi, Mumbai, Manila, Jakarta, Cairo, Santiago, Rio de Janeiro, Bogota; and those incomplete there: Rome, Milan, Turin, Buenos Aires, Brisbane, Tallinn, Budapest |
| A tickets | every free card and every paid pass outside the list of spent cases, wherever a count nine months or more after the start is published |
| B price of a pass | every change of the price of a pass by at least 4 % real outside Madrid, Mannheim, Nuremberg, Dresden, Basel, the Swiss GA of 2014 and 2016, and the Austrian tickets |
| C railway | every country, or railway company with its own statistics, that is in no list above: Japan by company, India, Australia, New Zealand, Canada, Bosnia, Montenegro, Moldova, Ukraine, Kazakhstan, Argentina, Chile, Malaysia, Indonesia, Thailand, and others found |

**Not blind.** The file of the National Transit Database was read by the program of round 6 to form medians of the 50 largest agencies. No figure of a reserved agency was printed.
From general knowledge I expect: that free cards for older people in Great Britain are held by most of those entitled, that bus travel outside London fell over the years while fares rose, and that travel in Sao Paulo, Rio and Santiago has fallen since about 2014. This cannot be undone; the predictions come from formulas fitted to spent data only.
`data/logs/mobility/sealed` stays closed.

### 18.2 Protocol (written before any fit of this round and before any reserved outcome is read)

**Forms.** For each part the forms below are fitted to the spent data. The form with the smallest error on cases left out is taken; a form with more constants must beat the simpler one by more than one standard error of the difference. No other form is tried without an amendment. In total twelve forms.

| Part | Forms | Left out in turn |
|---|---|---|
| **Free card** | L1: holders = `q` x people entitled, from the ninth month on; never fewer than held a pass before. One constant, no reach | case |
| **Paid pass**, new or cut by a quarter or more | P1: `h = Phi((ln(s f / P) + k) / S)`: `s` trips by public transport of an adult in a month (90 x share of public transport in the trips), `f` the ordinary single fare, `P` the price of a month. Those whose spending exceeds the price buy; `k` holds the discount of other tickets and the ease, `S` the spread. P2: the same with `P` against the income per head in place of `s f`, times the reach `min(1, 2.489 x share)`. Both: never fewer than before; build-up of 16.7 (0.49 at the start, `join` 0.151 a season, three occasions for a monthly ticket) | case |
| **Price change of a pass** below a quarter | the frozen response of 16.2 (`S` 2.99), unchanged: nothing spent can improve it | |
| **Travel and fares** | effect `-1.6 ln(1 - a (1 - r))`, `r` the ratio of the real fares. T1: one `a`. T2: `a` for rises and for cuts. T3: `a` for railways and for cities. T4: `a (1 - 0.5^(t / 2 years))`, `t` from the middle of the step to the middle of the year after: short and long run | event, squared error over the scatter of its group |
| **Railway, baseline** | growth of person-km over five years = people + `E` trains + `B` income - response to fares. G0: as frozen (0.525, 0.47). G1: `E`, `B` fitted. G2: G1 and one trend for all. G3: G1 and a share `p` of what the five years before left unexplained. G4: G1 with the fuel price or, without it, the income of the year before (delay) | country |

**Weights.** Free and paid: every case the same, error in the logarithm. Travel: the four groups of 17.8 with their own scatter. Railway: every country the same; absolute errors, because the criterion counts them.
Austria is not in the fit of the baseline. The chosen form must keep R1 to R4 inside their limits; if it does not, G0 stays.

**Test cases.** Rules of 16.3 and 17.3 to 17.6 with these additions:

- **Fares.** Real change of at least 8 %. **The events that decide are those of at least 15 %, if there are 30 of them; else all.** Reason: with a scatter of 5 % a small step says nothing, whatever the law. A false law passes neither set more easily than the other. Both sets are reported. Comparison: agencies or companies of the same statistics without a known step (median), else the own trend of up to three years before. Series with an official fares index but without a dated step: windows of five years that do not overlap, counted back from 2019, at least 8 % real.
- **Tickets.** At least five cases; the count nine months or more after the start (17.4). Cases with free and paid tickets count together; each law is also reported alone.
- **Price of a pass.** Comparison: the trend before, or, for companies of one statistics, the median of the companies without a step in the same window. With such a comparison the year before may be 2022, because the recovery cancels. Numbers of trips with passes count as passes where the statistics computes them from the passes sold.
- **Railway.** Rules of 17.6 (at least 5 million train-km, no jump above 25 %, no high-speed line opened). A company counts as a country; several companies of one country have the weight of one.

**Criteria, none looser than before.**

| | Passed if |
|---|---|
| (a) | record between half and twice the model in at least 80 % of at least five cases |
| (b) | at least five cases; right sign in at least four of five (80 %); slope of the record on the prediction, through zero, between 0.5 and 2 |
| (c) | mean absolute error at most 0.7 points a year, at least three countries |
| R5 | at least 30 events; right sign in at least 79 %; slope between 0.5 and 2, lower end of the 90 % interval above zero |
| R1 to R4, R6 as amended | limits unchanged |

**Before the freeze** the chance to pass is computed for each test under the assumption that the law is exactly true, with the scatter of the spent data. It changes no criterion.

**Decision** (of the coordinator). All pass: the coupling and the recorded tickets go on, the laws of the player included. R5, (b), (c), R1 to R4 and R6 pass and only (a) fails: recorded tickets and changes of their price go on; a ticket where none was recorded is refused. R5 or (c) fails, or (b) fails or stays open: nothing goes on, and section 18 ends with a proposal for a version without an effect on travel. An open test is not a passed one.

### 18.3 First fits on spent data: fares and railway (no reserved outcome has been read)

**Fares, 57 events.** Error: squared, over the scatter of the group (cities 6 %, United States 6 %, railways 16 and 18 %), event left out.

| Form | `a` | Local elasticity | Error left out | Slope |
|---|---|---|---|---|
| no response at all | | 0 | 1.039 | |
| frozen, at once | 0.2125 | -0.34 | 1.531 | 0.54 |
| T1 one constant | 0.056 [0.01, 0.10] | -0.09 | 0.997 | 2.00 |
| T2 rises, cuts | 0.047, 0.256 | -0.07, -0.41 | 0.996 | 1.05 |
| T3 railways, cities | 0.178, 0.041 | -0.28, -0.07 | 0.992 | 1.02 |
| **T4 short and long run** | **0.216** [0.05, 0.36] | **-0.35 in the long run**, -0.06 to -0.10 within the first year | **0.980** | 1.44 |

By the rule of 18.2 **T4 is taken**: one constant, smallest error. Rises and cuts, or railways and cities, need no constants of their own (differences 0.001 and 0.005, with a standard error of 0.06).
- The long run is the law that was frozen (0.2125, fitted to nothing here): **what was wrong is the time it takes.** The game lets half of the rest happen in a year; T4 takes two years for the half. All events with small effects are measured after half a year to a year.
- **The gain is small:** T4 explains 6 % of the variance, and T1, T2 and T3 do as well within the error. The choice of T4 rests on its simplicity.
- **Against the reviews the first year is very weak.** Buses -0.4 in the short run, -0.56 in the medium and -1.0 in the long; metros -0.3 and -0.6; suburban railways -0.6 (Paulley et al. 2006 after Balcombe et al. 2004, 1 or 2 years as short). -0.2 to -0.5 in the first year and -0.6 to -0.9 after five to ten (Litman, 2004 with later updates). -0.59 in the short run for the United States (Holmgren 2007, as quoted by Litman). For rises -0.4 and -0.7, for cuts -0.3 and -0.6 in England (Dargay and Hanly, as quoted by Litman), so no large asymmetry there either. Wardman 2014 was found as an abstract only. The published values rest on fares per trip and many years of data; ours on list prices of single tickets and passes, on short windows, and on comparisons that may contain steps we do not know. All three pull towards zero.

**No form of this law can improve the count of signs.** Every form predicts a fall after a rise and a gain after a cut; it always has 32 of the 57 signs right. The count of signs measures the scatter of travel against the size of the steps, and not the law. I had not seen this when I wrote the protocol. The criterion stays.

**Railway, 68 windows of five years in 31 countries.** Mean absolute error in points a year, country left out.

| Form | Constants | Error |
|---|---|---|
| people alone | | 2.65 |
| **G0 frozen** | `E` 0.525, `B` 0.47 | **2.20** |
| G1 fitted | 0.60, 0.59 | 2.33 |
| G2 with a trend | 0.64, 0.37, +0.3 % a year | 2.49 |
| G3 with the past miss | 0.48, 0.76, 0.30 | 2.34 |
| G4 delayed income | 0.55, 0.26 | 2.35 |

**G0 stays.** Why it misses:

- **Not the supply measure and not the income:** with free constants the error does not fall. The miss is not a lasting property of a country either: its correlation with the miss of the five years before is 0.11.
- **Not one direction:** the mean miss is -0.15 points a year, its scatter 2.9. In eastern Europe it is 3.2, elsewhere 1.5. In 20 of 68 windows the person-km jump by more than 10 % between two years, which none of the inputs explains (changes of the timetable, rival buses, closed lines, counting).
- **The limit lies at the noise of the record.** A single year lies 2.7 % off the line of its neighbours. That alone makes an error of 0.77 points a year in a window of five years, even for a perfect law. 26 % of the windows lie within 0.7.
- **Chance to pass (c)** with the scatter of the spent countries: 5 % with three countries, 1.4 % with five, 0.3 % with eight. The Austrian figures pass (R2: 0.22, 0.44 and 0.18), which is as good as the best foreign countries (Switzerland, Serbia, United Kingdom, Israel) and no proof that the law is general.

**R1 to R4 with the slower response.** The game has one speed for all costs. I ran the known tests with both speeds for everything, which are the two ends; T4 changes ordinary fares only and lies between.

| | Half in one year (frozen) | Half in two years | |
|---|---|---|---|
| R1 2025 against 2024 (record +0.9 %, 2 points) | +1.8 % | +2.1 % | passed |
| R2 2004 to 2007, 2008 to 2015, 2015 to 2019 (+10.8, +16.8, +9.5 %) | +10.1, +13.2, +8.7 % | +8.8, +13.7, +8.6 % | passed (largest miss 0.6 points a year) |
| R3 2019 to 2023, to 2024 (+8.9, +12.0 %) | +6.6, +12.6 % | +5.3, +11.2 % | passed |
| R4 national ticket, settled | +7.5 % | +7.5 % | passed |
| R6, T2a | +6.5 % | +5.3 % against +7.0 % settled, 1 point allowed: failed | so the speed of the ticket itself stays |

**Free cards.** Share of those entitled who hold one: Slovakia 0.33, Slovenia 0.38, Scotland 0.58, Geneva 0.95, Berlin pupils 1.00. **`q` = 0.585**; all five lie between half and twice.

**Paid passes, 20 spent cases** (nine tickets of today in Austria, Germany, Hungary, Seoul, Portugal, Bari, Geneva, Prague, Graz, Linz, Innsbruck, Berlin). Error in the logarithm, case left out.

| Form | `k` | `S` | Error | Within half to twice |
|---|---|---|---|---|
| P1 price against the spending at single fares | -8.90 | 6.42 | **0.91** | 12 of 20 |
| P2 price against the income, times the reach | -7.02 | 3.26 | 0.96 | 12 of 20 |
| the same share everywhere | | | 0.99 | |

By the rule **P1 is taken**, but neither law knows much: a guess of the mean share is hardly worse. A spread of 6.4 means that the price hardly matters between places, which contradicts the response of the same places over time (0.6). What differs between Vienna (50 % of the adults), Germany (20 %) and Portugal (0.7 %) is what the pass covers and how good the service is, and neither price, spending nor share of public transport holds that.
Inputs: single fares by document in `ticket7/dev`; those of Vienna, Vorarlberg, Graz 2015 and Linz 2017 are moved with consumer prices or older, Carinthia has none (mean of the capitals).

### 18.4 Freeze: constants and predictions for the reserved cases (no reserved outcome has been read)

**Constants.** Free card `q` 0.585. Paid pass P1: `k` -8.904, `S` 6.415, start 0.49, `join` 0.151. Price change of a pass: `S` 2.99, `join` 0.427, as frozen. Fares T4: `a` 0.216, half after two years. Railway G0: `E` 0.525, `B` 0.47, with T4 (after 2.5 years on average).
Model forms tried in this round: twelve, as in the protocol. No amendment.

**R5: 45 events, none read before; at least 36 right signs needed.** Only 28 have a real step of 15 % or more, so by 18.2 all 45 decide.

| Group | Events (real change, prediction) |
|---|---|
| United States, 20 | SamTrans 2005 (+15, -0.8 %), 2009 (+30, -3.0), San Antonio 2013 (+11, -0.6), Sacramento 2009 (+19, -1.6), 2016 (+9, -0.5), 2018 (-11, +0.6), Caltrain 2005 (+19, -1.4), Austin 2008 (+59, -3.2), Orange County 2009 (+21, -1.1), 2013 (+25, -1.3), Cleveland 2006 (+20, -1.1), 2008 (+39, -4.8), Buffalo 2009 (+17, -0.9), Dallas 2012 (+31, -1.7), Long Beach 2009 (+21, -1.1), Cincinnati 2009 (+19, -1.0), Santa Clara 2009 (+15, -0.8), Phoenix 2009 (+34, -1.8), PATH 2011 (+13, -0.7), 2012 to 2014 (+31, -4.2) |
| Areas with an official fares index, 13 | bus: English metropolitan areas 1999-2004 (+18, -3.5), other England 1999-2004 (+20, -3.9) and 2014-2019 (+12, -2.3), Wales 1999-2004 (+20, -3.9), Scotland 2014-2019 (+9, -1.8), Ireland 2008-2011 (+24, -3.2) and 2011-2015 (+27, -4.4), Norway 2009-2014 (+10, -2.0), Switzerland with trams 2009-2014 (+10, -2.0); Swedish counties 2003-2006 (+12, -1.6); railway sectors of Great Britain 2004-2009: London and South East (+15, -2.9), long distance (+23, -4.5), regional (+15, -2.9) |
| Cities, 10 | Buenos Aires metro 2012 (+86, -4.5), Seoul metro 2012 (+13, -1.3) and 2015 (+17, -1.7), Incheon metro 2012 (+13, -1.3), Tallinn 2013 (free for residents, +5.8), Beijing buses 2007 (-62, +3.5) and 2014 (+93, -8.8), Brisbane 2010 to 2012 (+44, -7.2), Rome 2012 (+28, -2.8), Turin 2012 (+29, -2.9) |
| Japan, 2 | Tokyu (+10, -0.5) and Kintetsu (+14, -0.7), 2023, against the companies of the region without a step |

Out before the freeze: Delhi 2017 (network +69 %); Beijing metro 2007 and 2014 and Incheon 2015 (new lines in the window, no train-km); windows of the British buses that hold the new count of 2005 and of the railway sectors that hold the new source of 2003; Japanese steps below 8 % over all fares; JR Kyushu 2025 (no comparison). Weak: no service figures for six cities, the British sectors and Ireland to 2011; no population for five cities; no trend before for Seoul 2015, Brisbane, Rome and Turin; strikes were not searched for in the United States; most fares there are the mean of single ticket and pass. The growth of the whole British railway in 2004 to 2009 is spent, so its three sectors are not blind.

**(b): nine cases, five needed; eight right signs needed.** Work passes of Japanese railways, against the median of the companies of the same region without a step (all companies where the region has fewer than three). The ministry computes the trips with passes from the passes sold.

| Case | Real price | Prediction | | Case | Real price | Prediction |
|---|---|---|---|---|---|---|
| Tokyu, March 2023 | +10.5 % | -1.5 % | | Meitetsu, March 2024 | +5.2 % | -0.6 % |
| Kintetsu, April 2023 | +14.9 % | -1.8 % | | Shin-Keisei, October 2023 | +7.0 % | -1.3 % |
| Nankai, October 2023 | +5.8 % | -1.2 % | | Tokyo Monorail, March 2024 | +9.4 % | -1.8 % |
| Keikyu, October 2023 | +5.5 % | -1.3 % | | JR Shikoku, May 2023 | +20.7 % | -3.5 % |
| Keio, October 2023 | +7.5 % | -1.6 % | | | | |

Year before: fiscal 2022; after: 2023 (Tokyu, Kintetsu) or 2024. The share of the pass holders among those reached is taken as the share of the trips with passes. Known before: many companies of the comparison raised fares by about 10 yen for access works in 2023, which pulls the effect to zero; employers pay most work passes; passes may be bought ahead of a step. Out: JR Kyushu and JR Hokkaido 2025 (no comparison).

**(c): three countries, three needed.**

| Window | Prediction, % a year | People alone |
|---|---|---|
| Canada (VIA Rail) 1994-1999, 1999-2004, 2004-2009 | +1.44, +2.15, +0.78 | +0.95, +0.99, +1.04 |
| Hong Kong (MTR) 2009-2014, 2014-2019 | +3.47, +2.27 | +0.73, +0.76 |
| Japan, JR companies 2004-2009 | -0.01 | +0.04 |
| Japan, private railways 1999-2004, 2004-2009, 2009-2014, 2014-2019 | +1.00, +0.25, +0.75, +0.52 | +0.18, +0.04, -0.12, -0.10 |

Out: VIA 1989-1994 (trains halved), JR 1999-2004 and 2009-2019 (high-speed lines). Hong Kong counts car-km; the Canadian fare index covers all travel between cities. India, Australia, New Zealand, US commuter railways, Bosnia and Montenegro lack an input or refuse programs.

**(a): seven cases; six needed.** Twelve further cases lacked a count, the people entitled or the holders before.

| Case | People | Before | Prediction after 9, 12, 24 months, thousand |
|---|---|---|---|
| Montpellier, free for residents, December 2023 | 506,000 | 290,000 | 296 |
| Lisbon area, free for students to 23, January 2024 | at most 678,266 | not separable | 397 |
| London, free from 60, November 2012 | 365,000 (2018/19) | 0 | 214 |
| Taipei and New Taipei, 1,280 TWD a month, April 2018 | 5.81 million | 0 | 321, 351, 391 |
| Taipei to Taoyuan, 1,200 TWD, July 2023 | 8.07 million | model of the case above | 471, 488, 511 |
| Kaohsiung, Tainan, Pingtung, 999 TWD, July 2023 | 4.79 million | 12,000 | 166, 182, 202 |
| Taichung and three counties, 699 TWD, July 2023 | 4.45 million | 0 | 176, 192, 214 |

Out: Scotland from 60 (free before), Madrid youth (spent), refund and discount cards (K-Pass, Fair Fares, ORCA LIFT), Hesse pupils (people entitled missing), San Francisco youth (count not in a document that opens).

**Chance to pass if the laws are exactly true**, with the scatter of the spent data: R5 3 % for the signs (mean share of right signs 67 %) and 97 % for the slope; (c) 5 %; (a) about 48 % (free cards all, paid ones 12 in 20). So **I expect R5 and (c) to fail before anything is opened**, the first because steps of 10 to 30 % move travel by 1 to 5 % and a year of travel scatters by 5 %. The criteria stay.

SHA-256, first 16, in `data/logs/mobility/ticket7` (not in the repository): `fares7.py` 1c229b8c0531d9b9, `b7.py` 3875f223a86a91fe, `c7.py` f28a9555d85c9aed, `a7.py` aabeef01f8479052, `us/events.csv` b412cadad548df49, `series/inputs_long.csv` 13b249dc5db775ab, `series/windows.csv` 56e87b80ac02beff, `city/events_used.csv` cae7a80a95ea6749, `city/long.csv` 168f8a8a1372efde, `b_japan/events.csv` 95e1cf50e9c3720c, `b_japan/inputs.csv` ded791ea7f458541, `rail/national_inputs.csv` 17bf6957bdc85ed0, `us/known_steps.csv` 5093ddb023775eff.

### 18.5 Results (each outcome read once, on 28 December 2026 after the freeze `8adf8d8d`)

| Test, all unseen | Criterion | Result |
|---|---|---|
| **R5** fares, 45 events | 36 right signs; slope 0.5 to 2, lower end above zero | **failed**: 30 of 45 (67 %); slope 1.29 [-0.16, 3.09] |
| **(a)** tickets without a record, 7 cases | 80 % within half to twice, so 6 | **failed**: 5 of 7 (71 %); free cards 3 of 3, paid passes 2 of 4 |
| **(b)** price changes of passes, 9 cases | 8 right signs; slope 0.5 to 2 | **failed**: 4 of 9; slope 0.28 [-0.96, 0.98] |
| **(c)** railway, three countries | at most 0.7 points a year | **failed**: 1.42 (people alone 1.59) |
| R1 to R4 (known) | unchanged | passed (18.3) |
| R6 as amended (known) | unchanged | passed; the model of the game was not changed |

**R5 by group.**

| Group | Right signs | Slope [90 %] |
|---|---|---|
| United States | **16 of 20** | 2.13 [1.12, 3.38] |
| Cities | **8 of 10** | 1.39 [-0.02, 2.57] |
| Areas with a fares index | 5 of 13 | 0.61 [-2.74, 6.92] |
| Japan | 1 of 2 | 1.93 [-2.01, 3.90] |
| Steps of 15 % and more, 28 | 20 (71 %) | 0.66 [-0.52, 1.59] |

**Two faults of my program, both found at the opening.** (1) It stopped at a year without an income figure before it printed a result; the copy takes only trend years that have every input. (2) It mixed trips and person-km in one series for Sweden, Norway and Switzerland, which gave Sweden an absurd -88 %. With trips alone the count is again 30 of 45 and the slope 0.69 [-0.35, 1.53]. The verdict is the same; the table shows the frozen program.

**(a)**

| Case | Count that decides | Model then | Record over model |
|---|---|---|---|
| Montpellier | 410,000 residents with a free pass, April 2025 | 296,000 | **1.39** |
| Lisbon area, students | 285,000 a month (3.43 million loaded in 2024) | 397,000 | **0.72** |
| London from 60 | 312,000 cards, May 2019 | 214,000 | **1.46** |
| Taipei and New Taipei | 340,000 sold in October 2019, the highest month | 380,000 | **0.90** |
| Taipei to Taoyuan | 524,000 in April 2024 | 471,000 | **1.11** |
| Kaohsiung, Tainan, Pingtung | 83,000 in April 2024 | 166,000 | 0.499 |
| Taichung and three counties | 29,000 in April 2024 | 176,000 | 0.16 |

The sixth hit is missed by about a thousandth. The rule is not bent for it: a sum of 0.499 is outside, and by calendar month (the tenth) it is 0.46. London was counted six and a half years after the start; the law for free cards has no time in it.

**(b)** Record against the other companies: Tokyu +1.9, Kintetsu +0.6, Nankai -1.8, Keikyu +1.8, Keio +0.5, Meitetsu -0.9, Shin-Keisei -1.1, Tokyo Monorail +3.7, JR Shikoku -4.9 %. Eight of the nine predictions lie below 2 %; companies differ by that much without any step.

**(c)** Error in points a year, model less record: Japan 0.41 on average (JR -0.17; private railways -0.66, +0.17, -0.62, +1.16), Canada 1.44 (-0.75, +2.93, +0.64), Hong Kong 2.40 (-1.93, and +2.87 with the unrest of 2019 in the window).

### 18.6 Verdict: nothing goes on

R5, (a), (b) and (c) failed. By 18.2 `passengers`, `tickets.enabled` and `state_tickets.enabled` stay off. No constant was changed after the freeze, no amendment was made, twelve forms were tried. All reserved cases named in 18.4 are spent. By decision of the coordinator this was the last round on open data.

**What is known better now.**

1. **Free cards are solved within the limits of the test:** six tenths of those entitled hold one. Eight cases of eight, three of them unseen, lie within half to twice. That is a small sample for a wide range.
2. **Paid passes are not.** Where public transport carries 28 to 37 % of the trips the law met the record, where it carries 7 % it is two to six times too high. A price against the spending does not say enough.
3. **Dated steps of city fares move travel in the direction of the law:** 24 of 30 in the United States and in cities. In the set of round 6 it was 13 of 29 in the same two groups, so together 37 of 59 (63 %). In the first year the new American events are about twice as strong as T4 has it (elasticity near -0.2 and not -0.1), which agrees with the lower end of the reviews; those of round 6 showed almost nothing. The two sets contradict each other, and I have no explanation that was fixed beforehand.
4. **Windows of five years in whole areas show nothing about fares:** free travel for older people (Wales 2002, which I had named in 18.1), a boom of the railway or a crisis hides 10 to 20 % of price.
5. **The criteria ask for more than such data can give.** With a true law and this scatter, R5 would pass in 3 and (c) in 5 of 100 tries (18.4). The failures therefore do not refute the long-run law of 0.22; they say that it cannot be proven with open data. That is no reason to switch it on.

### 18.7 Proposal for an honest minimal version (built on 2026-12-28)

Built as proposed (`docs/modules/economy.md`, section 5e, "Tickets of the record"), with one correction: the 426 million EUR of 2024 are the whole expense and not the public one. The holders paid 244.05 of them and the federal budget 181.95 (Court of Audit 2025/38); the page shows all three.

**Recorded tickets as history, without an effect.** The game shows what was counted and claims nothing else.

- **What the player sees.** In the tab "Travel this season" (or, since the coupling is off, as a page of its own under "Public transport") a part "Flat-rate tickets in the record": one row for the national ticket and one for each state, with the date of the start, the price of the year in EUR and in prices of 2020, the holders at the last count with its date and source, and a line of the holders over time. For the national ticket also the public expense of 2024 (426 million EUR, Court of Audit 2025/38).
- **One sentence above the table:** "These tickets are part of the record. The game does not simulate their effect on travel: our model for it failed its tests on other countries." A fold gives the numbers of 18.5.
- **What the player cannot do.** No law for a ticket in the Law window, no price slider, no preview, no person-km gained and no car travel saved. Nobody's budget pays for a ticket. If the owner wants the law to be visible, it stands there greyed with the same sentence.
- **In time.** Before the first ticket the page says that there was none. After the last count (July 2026, states end of 2025) the row keeps the last count and says "no later count"; nothing is carried forward.
- **How.** Read from `holders.csv`, `tickets.csv` and `state_tickets.csv`, which are in the repository; no coupling, nothing in the state of the game, so old saves and all campaigns stay identical. Needs the texts in English and German, one accessor and one check.
- **What it leaves out on purpose:** the free cards, although their law passed, because Austria has no count to show and a card without an effect on travel would be an empty choice for the player.

**A second step, only if the owner wants a ticket the player can decide on:** state the effect openly as a rule of the game and not as a result (status "game design", as other rules without a proof), with the range from zero. That would change the goal of these rounds, realism before scoring, and I do not recommend it.

**Data that only the owner can ask for** would reopen the question for passes: 17.10 names the offices. For the railway and the fares no request is known that would lower the scatter of the yearly record.

## 19. Eighth round: powered tests on three open panels (2026-12-28)

Ordered by the owner: work on the two failed models goes on. `data/logs/mobility/sealed` stays closed.

### 19.1 Reservation of the test data (committed before any outcome of these tables is read and before any fit)

Three open tables that no round has looked at. A program splits them by a hash of the unit's name and writes the outcomes of the test units to files without read permission; nothing of them is printed. Prices, fares and service are inputs and are visible for all.

| Table | Terms | Unit, split | Outcome |
|---|---|---|---|
| U.S. National Transit Database, yearly time series 2.1, 2015 to 2025, fixed-route modes: fares, trips, vehicle miles by agency | public domain | state; two fifths develop, three fifths test. The agencies of the 38 events of rounds 6 and 7 never test | trips |
| Cerema, *Enquête nationale sur les transports collectifs urbains*, 1995 to 2016, some 390 networks | Licence Ouverte 2.0 | network; two fifths develop | trips |
| Japan, Ministry of Land, Infrastructure, Transport and Tourism, *Tetsudo tokei nenpo* (yearly railway statistics), fiscal years 2012 to 2024, 177 companies: trips, passenger-km and revenue by work pass, school pass and other tickets | government standard terms of use (compatible with CC BY 4.0) | company; the 33 companies that round 7 read and four tenths of the others develop | trips |

Seen when this was written: the numbers of rows; which US agencies lost their fares and when; which French networks report no paid trip (that uses trips only to see whether the paid part is below 2 %); the size and the year of the price steps in Japan. Not blind: I expect from general knowledge that networks which became free in France (Châteauroux, Aubagne, Gap) gained many travellers, by half or more.

### 19.2 Diagnosis of rounds 3 to 7

**Power of the old criteria.** 20,000 draws of each test with the scatter of its own data (`old_power.py`): share that passes if the law is exactly true, and if it is wrong.

| Criterion | True law | No effect | Law off by a factor of two |
|---|---|---|---|
| V7, R5 (rounds 3 to 5): 14 events, 11 signs, slope with interval | 7 % | 2 % | 4 to 8 % |
| R5 (round 6): 57 events, 45 signs | 29 % (17.3 said 84 %) | 0 % | 1 to 47 % |
| R5 (round 7): 45 events, 36 signs | 1 % | 0 % | 0 to 4 % |
| (b) (round 5, had there been five cases) | 37 % | 11 % | 24 to 30 % |
| (b) (round 7): nine cases, eight signs | 35 % | 1 % | 12 to 37 % |
| (c): 0.7 points a year, two, three, five, eight countries | 17, 9, 4, 1 % | | |
| H1 to H6 (round 4), change of the holders | 11 % | | 2 % |
| H7: mean error at most a factor of 1.4 | 10 % | | |
| (a): 80 % within half to twice (rounds 5, 6; paid passes of 7) | 41, 7, 39 % | | 15, 1, 22 % |
| V1 to V3, each alone; all three | 92 %; 78 % | | |
| R2: one window; all three windows | 64 %; 26 % | | |

**No unseen test as a whole reached 80 % for a true law.** The reasons: signs of small steps count noise; a mean absolute error has the scatter of the record in it and does not shrink with more cases; a share of cases inside a fixed range asks whether single places are alike, not whether the law is right.

| Model | Structure | Input | Target data | Power |
|---|---|---|---|---|
| **Holders, level of a ticket without a record** | price, reach and share of public transport do not explain why Vienna has 50 % and Portugal 1 % | the area and the quality of the service are missing | sales, holders and cards mixed; 28 spent cases scatter by a factor of 2.5 | low, but the scatter itself is the failure |
| **Holders, response to a price** | one spread for rises (2.99) and another for cuts (0.60), which cannot both be a demand curve; no saturation by the share that already holds one | list prices | nine and three cases, each step smaller than the noise | too low |
| **Travel** | the law speaks of the fare, but a ticket makes the next ride **free**; no test looked at rides that become free | mean of list prices for the fare paid | steps of 10 to 30 %, an effect of 1 to 5 %, noise of 5 % | too low |
| **Railway baseline** | growth of a country also holds timetable, rivals, counting | | one country, one window: noise 0.77 points a year | cannot be passed |

**What was missing** is therefore data in which the thing the game does really happens, many times: rides that become free, and passes whose price changes. The three tables of 19.1 hold some 90 such cases.

**What cannot be tested with open data.** (1) The level of a paid ticket without a record: with a scatter of a factor of 2.5 between places no law of price and reach can hold a range of two. To tell a law that is right in the mean from one that is off by a factor of two, 14 tickets with counts would do (standard error 0.25 in the logarithm), but the *single* ticket of the player stays uncertain by that factor. (2) The baseline of the railway of one country within 0.7 points a year: one window of a perfect law misses by 0.77 on average. A mean error over countries can be told from one that is 0.7 points off with some 65 countries (scatter 2.2); there are 30.

### 19.3 Protocol (written before any fit; only the scatter of development units without an event has been computed)

**What the two models have to do in the game**, and nothing more: (1) move the number of holders when the player changes the price of a recorded ticket or ends it; (2) say how much more the holders travel. A ticket before its recorded start stays refused, whatever the tests give (17.7 had this rule), because of point (1) above.

**Forms** (fitted to development data; the smallest error on units left out wins, a form with more constants must win by more than one standard error):

| Part | Forms |
|---|---|
| Rides that become free, or cease to be: change of `ln trips` less `E` times the change of `ln service` | Z0: the formula of the game at a fare of zero, `-1.6 ln(1 - 0.2125) = 0.38`, half after two years (T4). Z1: the same with its size fitted. Z2: one constant without time |
| Fare of an ordinary ride | T4 as frozen in round 7; T1: one constant without time, fitted |
| Holders and the price | H0: frozen (spread 2.99 for rises, 0.60 for cuts). H1: `h = M L(u - b ln P)` with the logistic function `L`, so the elasticity is `-b (1 - h / M)`: price elasticity with saturation. H2: one elasticity, and `h` at most `M` |
| Service | `E` = 0.525 as frozen, or fitted |

Development data: development units of 19.1; for the holders also the eight cuts of 16.2, the Austrian price rises (11.5) and the passes of 16.8, 17.8 and 18.5; for the fares also the 102 spent events. Each source has the same weight.

**Events, from inputs alone.**
- *Free, United States:* an agency is "free" in a year whose fares for a vehicle mile are below a tenth of its median paid value and "paid" above three tenths. Both directions count. From the last year before to the last year of the same state up to three years after; 2020 and 2021 are never an end. Less the median of the agencies of the same kind of report and the same set that charged fares throughout. Out: service changed by more than a factor of two.
- *Free, France:* a network free by its own statement (principle "free") or without a paid trip; from the last paid year to the third free year, or the nearest with a figure between one and five; less the median of all networks of the set in the same window.
- *Japan:* price for a passenger-km by kind of ticket leaves the median of all companies by 5 % or more in one year and by less than 2.5 % in the years beside it; fiscal years 2013 to 2018 and 2023; trips of the year after against the year before, less the median of the companies without a step.

**Estimator.** `theta`: Huber regression of record on prediction through zero, each event weighted by the scatter of its group among development units without an event. `theta` = 1 is a law that is exactly right. For Japan the same in elasticities. Heavy tails are the reason for Huber (standard deviation 0.27 against a robust 0.20 in the United States).

**Criteria.** The wrong law of each line is one that a player would notice:

| | Unseen test | Wrong by | Passed if |
|---|---|---|---|
| **F1** | rides free, United States | half the effect: the national ticket would bring 4 or 11 % more railway travel, not 7.5 % | `theta` between 0.75 and 1.25 |
| **F2** | rides free, France | the whole effect | `theta` between 0.5 and 1.5 |
| **F3** | ordinary fare, Japan | 0.3 in the elasticity: a fare 10 % higher moves 3 points more or fewer travellers | elasticity within 0.15 of the prediction |
| **P1** | price of a pass, Japan, work and school together | 0.3 in the elasticity: a price 30 % higher moves a tenth of the holders more or fewer | elasticity within 0.15 of the prediction |
| **B1** | service: `ln trips` on `ln service`, windows without an event of the test units of the United States and France | 0.2 in the elasticity | within 0.1 of `E` |
| R1 to R4, R6 as amended; U1, U2 | known | | limits unchanged |

**Power rule.** With the frozen predictions and the resampled residuals of development units each criterion is drawn 20,000 times. It counts only if a true law passes at least 80 % **and** the wrong laws named above fail at least 80 %. A criterion that misses this is reported as **open** and cannot be passed. Its limits are not moved.

**Decision.** Travel passes with F1, F2, F3, B1 and the known tests; holders with P1 and U1, U2. Both pass: the coupling `passengers`, the national ticket and the state tickets go on, with the start before the record refused. One fails or is open: they stay off. The old criteria (a), (b), (c) and R5 are not met by this and stay failed; they are replaced because of 19.2, before any figure of the new tables was read.

**Freeze.** Constants, predictions and power go into a commit; then the sealed outcomes are read once by the committed program. No criterion and no limit changes after this section.

### 19.4 Amendment 1: events need a document (written after a look at development units only, before any sealed outcome is read)

The rules of 19.3 find events in the accounts alone. The development units show that this mixes in artefacts, which would dilute the effect so that a true law fails: the French file calls Lyon and Arles free; small rural agencies in the United States move their fares into another account; in Japan a company that books pupils under another kind of ticket shows a "price" and a number of trips that move against each other by the same amount.

- **An event counts only if a document says so**: rides free for everybody on all or nearly all lines (or charged again), with its month; in Japan the change of the list price of that kind of ticket in percent, which also replaces revenue over passenger-km as the price. Documented events that the accounts did not show are added. The documents are searched by assistants who are told to report no ridership.
- **United States:** where the month is known, the years compared are the last full year before and the last year up to the third after the month; 2020 and 2021 are never an end. Rural reporters stay in.
- **Japan:** consumer prices and the steps of the consumption tax are taken off by the comparison with companies without a step in the window (none of 4 % or more, documented or in the accounts). Steps count from 4 % real. A step in October or later belongs to the following fiscal year.
- Everything else of 19.3 stays: split, estimator, criteria, power rule, decision.

### 19.5 First fits, and amendment 2 (written before any sealed outcome is read)

**Rides that become free: a clear signal, for the first time in eight rounds.** 20 documented events of the development set (19 American agencies and one group; free since 2014 to 2025): trips rose in 19 of 20 against the agencies that kept their fares.

| Form | Error left out | |
|---|---|---|
| no effect | 2.47 | |
| Z0, the formula of the game with the slow start of round 7 | 1.27 | twice too weak |
| Z1, the same with its size fitted | 0.99 | |
| **Z2, one constant** | **0.69** | `ln` +0.278 [0.24, 0.36], **+32 % trips** |

Events measured after half a year show as much as those after three years: people react to a free ride at once. Places differ by about 9 points beyond the noise.

**Price of a pass: who pays decides.** In the documented Japanese steps of the development companies school passes, which families pay, have an elasticity of -0.48 (12 steps); work passes, which employers pay for nearly everybody, -0.01 (16 steps). **Test (b) of round 7 used work passes only. It asked people who do not pay about the price.**

| Form for holders | Error left out |
|---|---|
| **H0, frozen since round 5** | **0.467** |
| H0 with the spread for cuts fitted again (0.75 instead of 0.60) | 0.462, not better by a standard error |
| H1, elasticity with saturation, `b` 0.80 | 0.874 |
| H2, one elasticity, 0.60 | 0.776 |

H0 stays, unchanged. It was never fitted to the Japanese passes. That a cut moves more people than a rise, which 19.2 called a contradiction, holds there too.

**Ordinary fares:** T4 1.70, T1 (elasticity -0.14) 1.72, no response 1.88: T4 stays. **Service:** 0.56 in the United States, 0.37 in France, mean 0.47; 0.525 stays, as it needs no constant.

**Amendment 2.**
1. P1 is decided by the passes that households pay, the school passes, because a ticket of the game is bought by households. Work passes are reported. The limit stays.
2. Japan: the years compared are the fiscal year before and after the one that holds the step, in whatever month. (19.4 said it otherwise for steps from October on.) Fiscal year 2022 is added; its larger scatter enters the weight.
3. An American agency of 19.1 that is spent and lies in a test state is left out, because its trips are sealed with the others.

### 19.6 Amendment 3: more unseen cases, because two criteria had too little power (before any sealed outcome is read)

The first power runs with the documented Japanese steps gave P1 78 % and F3 72 % for a true law, below the 80 % of the rule: both would have stayed open whatever the record says. The limits stay. The number of cases grows, with a rule that looks at inputs only:
1. **Japan, steps in fiscal year 2024**, the last year of the statistics: compared with 2023; price change and prediction are those of the months in force, at least six. Isumi Railway is left out: the line has been closed since a derailment in October 2024. With this P1 has 14 steps and 84 % (law wrong by 0.3: at most 9 % pass).
2. **F3 also takes documented changes of the basic single fare in the United States**: the 150 largest agencies of the monthly file that never had free rides and are not among the spent ones; changes of at least 8 % from 2003 to 2018 and from July 2022 on, found by a search that sees prices and dates only. Last full year before against first full year after, 2020 and 2021 never an end, no second change between, service corrected with `E`, against agencies of the same set without a known change. The change stands relative to agencies that kept their fare, so consumer prices cancel. The development agencies among them join the fit of the form (T4 or T1), again by the error left out, each source with the same weight.
3. On the development set the frozen form T4 is too weak for ordinary fares in Japan (record -0.29, law -0.10). This is said here so that nobody has to look for it later.

### 19.7 Amendment 4: P1 back to its first wording (before any sealed outcome is read)

**A slip, corrected.** 19.3 ends with "no criterion and no limit changes after this section". Point 1 of amendment 2 broke that: it cut the work passes out of P1 **after** the development data had shown that the law misses them (+0.17 for both kinds together with the law as it was, against a limit of 0.15). A change that turns a failure into a pass, made with the failure in view, is not a criterion any more, whatever the reason for it.

1. **P1 is again the test of 19.3: school and work passes together, limit 0.15.** Power 94 %, wrong laws pass in at most 4 %.
2. The reason stays, and belongs in the **law**, where it can fail: a pass that the employer pays does not respond to its price. The frozen law predicts H0 for school passes and zero for work passes. On the development set the error falls from 2.08 to 1.95, and the difference from +0.17 to +0.09. This term was chosen on development data and P1 now tests it with the rest. The game sells tickets to households, so the term changes nothing there.
3. **The school passes alone must pass as well**, with the same limit (power 83 %), so that the zero for the work passes cannot carry the test. This makes the protocol stricter than 19.3.
4. The result will also be given for the law without the term, on the same 26 steps.
5. Amendments 1 and 3 also changed how cases are found after 19.3. They were written with development data and power in view, without a figure of a test unit. For F3 the Japanese steps alone will be reported beside the joint result; alone they have 79 % power and stay open.

### 19.8 Freeze: constants, predictions and power (no sealed outcome has been read)

**The form of ordinary fares, now with 33 American fare changes of the development set:** T4 frozen 2.774, T1 left out 2.763 (difference 0.011, standard error 0.032): T4 stays.

**Constants.** Rides that become free: `ln` trips +0.278, at once (Z2). Service `E` 0.525. Ordinary fares T4, `a` 0.216, half after two years. Holders H0: spread 2.99 above and 0.601 below the price before, `join` 0.427; zero for passes paid by employers. **One constant is new; four are the frozen ones of rounds 5 to 7.** Forms tried in this round: Z0, Z1, Z2; H0 (also with new spreads), H1, H2; T4, T1; the term for employers.

**What the new constant does to the game.** The formula of the game gives a holder +0.38; with 0.278 the national ticket brings about seven tenths of the travel it brought: about +5.2 % of the railway instead of +7.5 %. That lies inside the bound of R4 (at most 8.0, sources 3 to 6 %).

**Power,** 20,000 draws with the resampled residuals of development units:

| | Cases | Prediction | A true law passes | Wrong laws pass | Counts |
|---|---|---|---|---|---|
| F1 | 21 events | +32 % trips | 87 % | half 5 %, one and a half 8 % | yes |
| F2 | 5 events | +32 % trips | 85 % | none 6 %, twice 9 % | yes |
| F3 | 29 steps: 14 Japan, 15 United States | below | 96 % | 0.3 off: 2 % | yes |
| P1 | 26 steps of 14 companies | below | 94 % | 0.3 off: 4 % and 2 % | yes |
| P1, school passes alone | 14 steps | below | 83 % | 0.3 off: 9 % and 7 % | yes |
| B1 | windows without an event | 0.525 | above 99 % | 0.2 off: below 1 % | yes |

The residuals are those of places without an event. A place with one may scatter more; F1 and F2 carry 9 points for that, the others nothing.

**Predictions F1:** the same +0.278 for City of Albany 2019 to 2023; City of Milton-Freewater 2015 to 2019; Frederick County, Maryland 2019 to 2023; City of Raleigh 2019 to 2023; City of Raleigh 2023 to 2025 (paid again); City of Fayetteville 2019 to 2022; City of Fayetteville 2022 to 2025 (paid again); Athens-Clarke County Unified Government 2019 to 2023; City of Rome 2019 to 2023; City of Durham 2019 to 2023; Research Triangle Regional Public Transp 2019 to 2023; Research Triangle Regional Public Transp 2023 to 2025 (paid again); Detroit Transportation Corporation 2023 to 2025; Dunn County Transit Commission 2022 to 2025 (paid again); City of Albuquerque 2019 to 2024; City of Iowa City 2022 to 2025; City of Lawrence 2022 to 2025; City of Fort Collins 2019 to 2023; City of Tucson 2019 to 2023; City of Los Angeles 2019 to 2023; City of Los Angeles 2024 to 2025 (paid again). A return of the fares counts with the opposite sign.

**Predictions F2:** the same for AUBAGNE 2008 to 2012; GAP 2004 to 2008; VITRE 2000 to 2004; CHATEAUDUN 2008 to 2012; CHATEAUROUX 2001 to 2004.

**Predictions P1:**

- 伊豆箱根鉄道 work 2023 price +25.0 %, prediction +0.0 %
- 伊豆箱根鉄道 school 2023 price +14.3 %, prediction -2.7 %
- 北大阪急行電鉄 work 2017 price +7.9 %, prediction +0.0 %
- 北大阪急行電鉄 school 2017 price +5.5 %, prediction -1.3 %
- 北越急行 work 2023 price +20.0 %, prediction +0.0 %
- 北越急行 school 2023 price +10.0 %, prediction -1.9 %
- 北陸鉄道 work 2023 price +11.0 %, prediction +0.0 %
- 北陸鉄道 school 2023 price +11.0 %, prediction -2.3 %
- 叡山電鉄 work 2023 price +5.4 %, prediction +0.0 %
- 叡山電鉄 school 2023 price +5.3 %, prediction -1.4 %
- 天竜浜名湖鉄道 work 2024 price +4.9 %, prediction +0.0 %
- 天竜浜名湖鉄道 school 2024 price +2.5 %, prediction -0.2 %
- 富士山麓電気鉄道 school 2017 price -19.3 %, prediction +33.2 %
- 東葉高速鉄道 school 2014 price -22.2 %, prediction +17.2 %
- 松浦鉄道 work 2024 price +9.0 %, prediction +0.0 %
- 松浦鉄道 school 2024 price +9.0 %, prediction -0.7 %
- 熊本市 work 2023 price +5.9 %, prediction +0.0 %
- 熊本市 school 2023 price +5.9 %, prediction -2.3 %
- 福井鉄道 work 2023 price +14.6 %, prediction +0.0 %
- 福井鉄道 school 2023 price +13.5 %, prediction -2.6 %
- 肥薩おれんじ鉄道 work 2024 price +20.8 %, prediction +0.0 %
- 肥薩おれんじ鉄道 school 2024 price +21.8 %, prediction -1.0 %
- 豊橋鉄道 work 2023 price +14.8 %, prediction +0.0 %
- 豊橋鉄道 school 2023 price +14.8 %, prediction -2.8 %
- 高松琴平電気鉄道 work 2023 price +13.6 %, prediction +0.0 %
- 高松琴平電気鉄道 school 2023 price +7.2 %, prediction -1.3 %

**Predictions F3:**

- 伊予鉄道 other 2024 price +5.5 %, prediction -0.2 %
- 伊豆箱根鉄道 other 2023 price +10.2 %, prediction -1.0 %
- 北大阪急行電鉄 other 2017 price +12.3 %, prediction -1.2 %
- 北越急行 other 2023 price +20.0 %, prediction -2.0 %
- 北陸鉄道 other 2023 price +11.3 %, prediction -1.1 %
- 叡山電鉄 other 2023 price +5.7 %, prediction -0.6 %
- 天竜浜名湖鉄道 other 2024 price +4.9 %, prediction -0.1 %
- 嵯峨野観光鉄道 other 2022 price +39.7 %, prediction -3.9 %
- 松浦鉄道 other 2024 price +9.0 %, prediction -0.3 %
- 熊本市 other 2023 price +5.9 %, prediction -0.6 %
- 福井鉄道 other 2023 price +17.8 %, prediction -1.8 %
- 肥薩おれんじ鉄道 other 2024 price +8.3 %, prediction -0.2 %
- 豊橋鉄道 other 2023 price +14.8 %, prediction -1.5 %
- 高松琴平電気鉄道 other 2023 price +14.4 %, prediction -1.4 %
- Lane Transit District (2011, 2013, 1.0) fare +16.7 %, prediction -1.7 %
- Centre Area Transportation Authority (2016, 2018, 0.9166666666667425) fare +14.3 %, prediction -1.3 %
- Transit Authority of River City (2011, 2013, 1.0) fare +16.7 %, prediction -1.7 %
- Gwinnett County Board of Commissioners (2011, 2012, 0.5) fare +25.0 %, prediction -1.4 %
- City of Madison (2008, 2010, 1.25) fare +33.3 %, prediction -3.9 %
- Suburban Mobility Authority for Regional (2008, 2010, 0.5833333333332575) fare +33.3 %, prediction -2.1 %
- Interurban Transit Partnership (2014, 2016, 0.75) fare +16.7 %, prediction -1.3 %
- Capital Area Transportation Authority (2007, 2009, 1.25) fare +25.0 %, prediction -3.0 %
- City of El Paso (2010, 2011, 0.5) fare +20.0 %, prediction -1.1 %
- Metropolitan Tulsa Transit Authority (2023, 2025, 1.0) fare +14.3 %, prediction -1.4 %
- Golden Empire Transit District (2014, 2016, 0.9166666666667425) fare +20.0 %, prediction -1.9 %
- City of Santa Monica (2009, 2011, 0.9166666666667425) fare +33.3 %, prediction -3.1 %
- Gold Coast Transit District (2023, 2025, 1.0) fare +33.3 %, prediction -3.3 %
- Regional Transportation Commission of So (2008, 2009, 0.5) fare +40.0 %, prediction -2.2 %
- Regional Public Transportation Authority (2008, 2010, 1.0) fare +40.0 %, prediction -3.9 %

Foothill Transit 2017 is left out: the fare with the card stayed.

**For information, no criterion:** Deutschlandticket from 58 to 63 EUR in January 2026 (real +6.4 %): sales of January to March 2026 0.3 to 0.4 % below those of October to December 2025.

**Development data, the same program:** F1 1.00, P1 +0.09, school passes +0.10, F3 -0.06 (Japan alone -0.18, which would fail; United States 0.00), B1 0.47. F3 can therefore hide a miss in Japan behind the United States; both will be shown.

**Decision as in 19.3** with 19.7: F1, F2, F3, B1, P1 and the school passes alone must pass, then R1 to R4 and R6 in the game. Otherwise everything stays off.

SHA-256 of the list of programs and inputs (`freeze.sha`): `bb14105a2a1d2a899acc189b11cd6dfb54d8ff2648b507ea3ebbb09f9c91ff0c`. Nothing in this section or before it changes from here on.

### 19.9 Results (each sealed outcome read once, after the freeze in `356145af`)

| | Cases | Record [90 % from the cases] | Limit | Result |
|---|---|---|---|---|
| **F1** rides free, United States | 21 events | `theta` 0.89 [0.44, 1.38], +28 % trips; gains in 15 of 21 | 0.75 to 1.25 | **passed** |
| **F2** rides free, France | 4 events (Châteaudun has no usable figure) | `theta` **2.68** [1.06, 2.93]: Aubagne +116 %, Vitré +131 %, Châteauroux +109 %, Gap +3 % | 0.5 to 1.5 | **failed**, effect too small in the law |
| **F3** ordinary fares | 29 steps | -0.22 against -0.09: -0.117 [-0.28, 0.04]. Japan alone -0.33 (outside), United States alone -0.05 | 0.15 | **passed** |
| **P1** price of a pass, work and school | 26 steps | -0.10 against -0.10: +0.003 [-0.20, 0.18] | 0.15 | **passed** |
| **P1, school passes alone** | 14 steps | -0.07 against -0.41: **+0.163** [-0.04, 0.79] | 0.15 | **failed** by 0.013 |
| **B1** service | 1,413 windows | 0.442 (United States 0.51, France 0.37) against 0.525 | 0.10 | **passed** |

**Verdict. Travel fails by F2, the holders by the school passes. `passengers`, `tickets.enabled` and `state_tickets.enabled` stay off, and the default game is the one of main.** R1 to R4 and R6 were not run with the new constant, because nothing is switched on.

**What the passes are worth.**
- **P1 passes because two errors cancel.** School passes answer less than the law says, work passes more (-0.14 against 0). The rule of 19.7, that school passes must pass alone, was made for this. Without it, or with the law of before amendment 4 (+0.084), the holders would have passed. The rule was in the freeze, so it holds. One small railway (Fujisan, a school pass 19 % cheaper, no more pupils) decides it: without it the difference is 0.07, without Toyo Rapid it is 0.33.
- **The power of 19.8 was too high for F1 and the school passes.** Places with an event scatter more than those without. From the scatter of the cases themselves a true law passes F1 in 66 % and the school passes in 55 %, not in 87 and 83 %. By the rule of 19.3 neither would have counted. F3 (87 %) and P1 (81 %) keep their power. The verdict does not depend on this: F2 misses by far more than its limit.
- Some American events look like other changes in the same years (Rome, Georgia -67 %; Fayetteville +89 % in the years in which fares came back). They stay in; the documents were not searched for a reason afterwards.
- The Deutschlandticket (information only): predicted -0.3 to -0.4 %, record **-2.7 %** (14.61 to 14.22 million tickets, October to December against January to March; the season is not removed, a year earlier it was -1.1 % with a larger price step). The law is probably too slow for a ticket that can be ended every month.

**What this round did find.**
1. **Free rides bring more travel.** 38 of 45 documented events in two countries show a gain, against 13 of 29 and 24 of 30 right signs for ordinary fare steps before. For rides that cost nothing to anybody the direction is therefore clear.
2. **How much differs by place far more than a single number can carry:** about a quarter to a third in American cities, more than double in three of four small French towns. A possible reason, not tested here, is how few people used the bus before; a law would need the share of public transport before, which these tables do not hold for France.
3. **None of this measures holders of a yearly pass.** They are people who chose to pay, and the rides of everybody are not theirs.

**What would decide it** (sizes from the scatter now known): 40 free-ride events for F1 instead of 21; at least a dozen in Europe with the share of public transport before; 42 steps of school or private passes instead of 14. Better than all of these is a direct series: see the list in 19.10.

**Spent now:** all test units of the American, French and Japanese tables, and the Deutschlandticket to March 2026. Another round on these tables would be a fit, not a test.

### 19.10 Sources searched in this round

| Source | Terms | Coverage | Use |
|---|---|---|---|
| U.S. National Transit Database, data.transportation.gov `npsm-38gk` and monthly file `8bui-9xvu` | public domain | 2002 to 2025 | used |
| Cerema, urban transport survey, data.gouv.fr `64d634d0a44bad3832e40886` | Licence Ouverte 2.0 | 1995 to 2016 | used |
| Japan, *Tetsudo tokei nenpo*, mlit.go.jp | government terms, compatible with CC BY 4.0 | 2012 to 2024 | used |
| Fare documents of American agencies and Japanese railways, press | facts only (dates, prices) | 211 and 113 rows | used; many American rows rest on search excerpts |
| Deutschlandticket: Bundestag 21/4498; ministry, interim report 2026 | facts only | May 2023 to March 2026, by month | information |
| SBB, reporting.sbb.ch/de/verkehr | free with source | 2021 to 2025, no step of the price in it | not used |
| SBB workbook with prices 2012 to 2025; data.sbb.ch; opendata.swiss | robots.txt forbids; 403 | | **refused** |
| Vienna, open data: yearly passes; passengers | CC BY 4.0 | 2002 to 2023; to 2024 | price step spent (section 12) |
| Vorarlberg annual reports; Salzburg table of passes | facts only | 2006 to 2023; 2018 to 2023 | spent; no price step |
| VOR, OÖVV, Tyrol, Styria, Carinthia | | | no counts of passes before 2021 found |
| Parliament: answers on the KlimaTicket | free use | | no further series by state and month |
| ÖBB annual and half-year figures | personal, non-commercial use only | | **refused** |
| Eurostat `rail_pa_quartal` | CC BY 4.0 | Austria 2004 to 2009 only | not usable |
| Statistics Austria, passengers by rail | free with source | yearly | known |
| INE Spain; KSH Hungary; ILR Luxembourg | CC BY 4.0 | travel, no counts of passes | not used |
| INE Portugal | not verified | | no answer to robots.txt, not tried again |

Refused on the way and not tried again: single pages of tokyu.co.jp, tetsudo-ch.com, core.ac.uk, apta.com, ripta.com, detroittransit.org, columbian.com, reviewjournal.com (403), lasvegassun.com (402).

**What the owner would have to obtain,** in the order of its worth:
1. **KlimaTicket holders by state and month, and trips or person-km of the same holders before and after they bought it** (BMIMI; One Mobility GmbH; the survey data behind infas 2024). This is the only item that measures the holders' own travel.
2. **Austrian railway person-km by quarter or half-year for 2021 to 2026** (Statistics Austria holds it as confidential; Schienen-Control). It decides test U3.
3. **Yearly passes by year, 2005 to 2021, with their prices,** from VOR, OÖVV, Salzburg, Tyrol, Styria and Carinthia: some ten to fifteen price steps in Austria itself.
4. **ÖBB: permission for commercial use** of the published yearly and half-year figures.
5. Deutschlandticket sales by month from April 2026 (ministry or VDV): one more year of a price step that is known to the day.
6. SBB or Alliance SwissPass: GA and Halbtax with prices 2012 to 2025 (the workbook exists; robots.txt keeps a program out, a person can ask for it).
7. An account for Destatis GENESIS (table 46181, passengers by quarter).
8. Added in round 9: **the fare before, and trips before and after, for some 56 towns outside the United States that made their transport free or nearly free** (associations such as UTP or VDV, or the towns). The 23 sealed towns can serve only if their fares before are found.

## 20. Ninth round: a law with the place in it

### 20.1 Reservation (committed before any new outcome is read, before any fit and before the protocol)

Round 8 failed because one number cannot hold a rise of 28 % in American cities and of more than 100 % in French towns, and because the errors of school and work passes cancelled. This round looks for a law that takes the size from the place, and tests holders by who pays.

**New cases,** none of them used in rounds 3 to 8: free or much cheaper public transport in Europe outside France before 2017, in Poland and its neighbours, in Brazil, Canada, Australia, Korea and Taiwan; passes whose price changed, by payer (holder, employer, school, student). Assistants collect events, inputs and outcomes from the same brief (`data/logs/ticket-travel-9/COLLECT.md`). Outcomes go into sealed files that I open once, after the freeze. The assistants write the number of outcome rows and their years into an open file, so no sealed file is touched before.

**Not blind:** from general knowledge I expect large gains in Hasselt, Templin and Dunkirk and a small effect in Luxembourg and Malta. The protocol will be written after the cases are collected, with the inputs in view, and before any fit. **After its commit it is not amended.** If it proves wrong, the round stops with a report.

**All data of rounds 3 to 8 are development data now.**

### 20.2 Protocol (committed before any fit with a property of the place; not amended afterwards)

**What was known when this was written.** The effects of all spent cases (19.9), the inputs of the new cases, and of their outcomes only the years and units. No effect has been set against a property of its place yet. If a rule below turns out to be unusable, the round stops there with a report; nothing is changed.

**The two parts are judged apart.** *Travel:* how much more people ride when a ride costs nothing. *Holders:* how many hold a ticket after its price changed.

#### Travel

**Quantity.** `y` = change of `ln trips` from the year before to the year after, less 0.525 times the change of `ln vehicle-km`, less the change of the comparison, with the opposite sign where fares came back.

**Development cases.** The 41 American events and the French ones of round 8 (including the test units, now spent), Tallinn 2013, and Neuves-Maisons, each if its service changed by less than a factor of two and trips, people and both years are known.

**Forms.** `n` is trips a year per inhabitant before the change, `N` the inhabitants. Only these two are known for nearly all new cases, so only they may enter the law:

| | Form | Constants |
|---|---|---|
| Z | `y = c` | 1 |
| S | saturation: `s = n / 1000` is the share of all trips (about 1,000 a year per person); the odds rise by `e^c`, so `y = c - ln(1 - s + s e^c)` | 1 |
| P | `y = exp(a - b ln n)` | 2 |
| Q | `y = max(0, a + b ln n + d ln N)` | 3 |

Fit: Huber loss of the error over `sqrt(noise^2 + 0.3^2)`, `noise` from places without an event. The smallest error with the case left out wins; a form with more constants must beat a simpler one by more than one standard error of the paired difference. **No constant for a country.** Fare against income, density, walking, households without a car, students, trip length, service per head and free rides before are looked at on the development cases for the diagnosis only.

**Stop before the test.** If Z wins, no property of the place that the new cases carry explains the difference between places. The travel part has then failed, and **its sealed outcomes stay closed** so that a later law can be tested on them.

**Unseen cases (23) and how their figures are read.** Trips a year per head: a month counts 12, a day 365, a weekday 300.

| Case | Before | After | Comparison | Service |
|---|---|---|---|---|
| Estonian counties 2018 | 2017 | 2019 | domestic long-distance lines | vehicle-km |
| Niort 2017 | 2016, recalculated | 2019 | none | vehicle-km |
| Dunkirk 2018 | 2017, counters | 2019 | none | vehicle-km |
| Calais 2020 | 2019 | 2022 | French networks of its class | vehicle-km, 2017 against 2022 |
| Mariehamn 2000 | 1999 | 2001 | none | none |
| Templin 1998 | 1997 | 1999 | none | none |
| Kristinehamn 1997 | 1996/97 | 1997/98 | none | none |
| Avesta 2012 | 2011, a day | 2012, a day | none | none |
| Akureyri 2007 | 2006 | stated change | none | none |
| Frydek-Mistek 2011 | 2010 | 2012 | Czech urban transport | +20 % |
| Valasske Mezirici 2017 | 2016 | 2018, or the mean 2017 to 2019 | none | none |
| Tomaszow 2018 | 2017, a month | 2018, a month | none | +40.6 % |
| Kalisz 2023 | 2022 | 2024 | none | vehicle-km if given, else none |
| Tczew 2023 | autumn 2022, a month | first figure after, a month | none | 1.1 to 1.5 million km |
| Raciborz 2024 | 2023 | 2024 | none | none |
| Polkowice 2014 | 2014 | 2015 | none | none |
| Lubin 2014 | before | 2015 | none | none |
| Walcz 2024 | 2023 | stated change | none | none |
| Sao Caetano 2023 | October 2023, a weekday | May 2024, a weekday | none | buses 42 to 57 |
| Luziania 2023 | October 2023, a day | December 2023, a day | none | none |
| Itaborai 2025 | before, a month | 2025, a month | none | none |
| Ibirite 2023 | before, a month | 2023, a month | none | none |
| Orangeville 2023 | 2022 | 2023 | none | none |

A case whose sealed figure is missing or in another unit falls out. If two figures fit, the first in the file counts. A sum of parts replaces a missing total. A factor of two or more in service takes a case out.

*Left out now, with the reason:* Hasselt 1997 (five times the buses); Bernay (half the service); figures before the change from March 2020 to March 2022, or without a date (Caucaia, Paranagua, Mariana, Parobe, Starachowice, Cheongsong, Morlaix); Canoas (flood of May 2024); Vargem Grande (two figures before, pandemic); no level or no inhabitants before (Bourges, Dinan, Boeun, Jincheon, Pfaffenhofen, Mielec, Belchatow, Mlawa); Cahors (a threshold); Luxembourg (pandemic and new tram); single weekdays (Sao Paulo, Presidente Prudente); one group only (Slovak railway, Montpellier).

**Criteria.**

| | Test | A wrong law | Passed if |
|---|---|---|---|
| **T1 level** | Huber mean of record less prediction in `ln trips` | wrong by 0.3: a third more or fewer trips | within 0.15 |
| **T2 place** | Huber slope of the record on the prediction, with an intercept | no dependence on the place (0); twice the dependence (2) | between 0.5 and 1.5 |
| **T3 range** | cases inside the 80 % range that the player would see (from the errors left out) | a range half as wide as the true scatter | at least 65 % |

*Reported, no criterion:* T1 for Europe and for the other countries; Queensland's fare of 50 cents (17 regions, against New South Wales); Spain and England after the pandemic; the Slovak railway.

#### Holders

**Rules by payer, each with its own constants and its own test.** *Holder:* H0 frozen (spread 2.99 and 0.601), H0 with a new spread for cuts, H1 or H2 of 19.3, on the eight cuts of 16.2, the Austrian rises and the passes of 16.8, 17.8 and 18.5. *School* and *employer:* one elasticity each, on the Japanese passes of round 8. Choice as above.

**Unseen cases, holder (4).** Lisbon 2019: January and February 2020 against January and February 2019; price: median of the listed passes for more than one town, to 40 euro. Porto 2019: passes at full price, 2019 against 2018, nine months in force; price: median of the listed zones. Reutlingen 2019: adult subscriptions within a year; -30 %. Budapest 2014: passes at full price, January to September; 10,500 to 9,500 forint. Left out: Madrid (its window crosses the pandemic and every comparison had the cut too), Calgary (which band the holders pay is not known), Heidelberg, Tarragona and Hungary 2023 (no number before with the same definition). Share of public transport: Lisbon and Porto 13.5 %, Reutlingen 13 %, Budapest 45 %.

**Unseen cases, school and employer.** School: Ireland 2022 (100 or 350 euro to nothing). Employer: Wiesbaden 2019. Brussels is left out (its page was fetched with a second user agent). One case each: by the power rule these two stay **open**.

| | Test | A wrong law | Passed if |
|---|---|---|---|
| **H-holder** | Huber mean of record less prediction in `ln holders` | wrong by 0.3 | within 0.15 |
| **H-school**, **H-employer** | the same | the same | the same |

The game sells its tickets to people who pay themselves. So **H-holder decides the part "holders"**; the rules for school and employer passes do not enter the game while they are open.

#### Power, freeze and decision

**Power.** 20,000 draws with the errors left out of the development cases, resampled around zero. They contain the scatter between places. For each new case without a comparison and for each without a figure on service normal noise of 0.10 is added. A criterion counts if a true law passes at least 80 % and each wrong law fails at least 80 %. Otherwise it is **open** and cannot be passed. If T1 or T2 is open at the freeze, the travel outcomes stay closed; the same holds for the holders with H-holder.

**Freeze.** Forms, constants, predictions, power and hashes in a commit. Then the program opens the files of the parts that have power, once.

**Decision, by part.**
- *Travel goes on* if T1, T2 and T3 pass and the known tests R1 to R4 and R6 hold with the new law. The player sees the 80 % range between places. This needs the coupling `passengers`; its fares and service passed in round 8 (F3, B1).
- *Holders go on* if H-holder passes and U1 and U2 still hold.
- *Travel alone:* the holders are those of the record; a ticket can be repealed, but its price cannot be changed and no ticket can start before its record.
- *Holders alone:* the player can change the price; the game reports holders and money and says that their travel is not simulated.
- *Neither:* everything stays off.

### 20.3 Fits, power and freeze (no sealed file has been opened)

**Travel: no property of the place explains the difference.** 44 development cases (38 American, 5 French, Tallinn).

| Form | Constants | Error left out |
|---|---|---|
| Z, one number (`ln` +0.32) | 1 | 0.480 |
| **S, saturation** (`c` 0.335) | 1 | **0.472** |
| P, power of the trips a head | 2 | 0.490 |
| Q, trips a head and inhabitants | 3 | 0.463, better than S by less than a standard error (0.04) |

By the rule S is taken. It misses the French towns by a median of 0.45 in the logarithm (they gain half as many trips again as it says) and the American ones by -0.06. It says +35 to +40 % for each of the 23 new towns, so it is a constant in all but name.

| Criterion | A true law passes | Wrong laws pass | |
|---|---|---|---|
| T1 level | 96 % | 1 and 3 % | counts |
| **T2 place** | **6 %** | 6 and 6 % | **open** |
| T3 range (-28 to +51 % around the prediction) | 89 % | 5 % | counts |

**By 20.2 the travel part ends here: T2 is open, its sealed outcomes stay closed, and the travel effect stays off.** Passing T1 alone would only have said that the mean is right, which is what round 8 already failed on.

**Diagnosis,** one property at a time on the same cases (effect of one standard deviation on `ln trips`, 90 % range):

| Property | Cases | Effect | Error left out, without and with it |
|---|---|---|---|
| **mean fare paid before** | 37 US | **+0.12** [0.06, 0.17] | 0.383, **0.327** |
| fare over income | 37 US | +0.10 [0.02, 0.14] | 0.383, 0.353 |
| inhabitants | 44 | -0.09 [-0.19, 0.00] | 0.480, 0.466 |
| transit to work | 42 | +0.09 [-0.01, 0.22] | 0.434, 0.444 |
| walking to work; households without a car | 42 | +0.05; +0.06, both ranges with zero | no better |
| trips a head; trips per vehicle-km; service a head; density; bicycle; car; trip length; students; income; pandemic; direction | 37 to 44 | all ranges with zero | no better |

- **The fare that is taken away is the one property that helps,** as one would expect: where riders paid little before (Lawrence 0.29 dollars, Albany 0.29, Raleigh 0.54) a free ride changes little. A part of this may be an artefact, because the mean fare is revenue over the same trips that the effect is measured against. Fares paid in the five French towns are not in open data.
- Seventeen properties were tried, so one with this strength is not safe. It is a proposal for the next law, not a result.
- The French towns differ from the American ones in nothing that these tables hold: trips a head, service a head and density overlap.

**What a test of a law with the fare would need:** with the scatter of 0.35 between places and the spread of 0.12 that the fare gives, 56 towns with the mean fare paid before, the trips on both sides and the service. The 23 sealed towns are still unseen and count towards them; 12 have a single fare, few the fare paid.

**Holders.** 15 development cases of passes that people pay themselves:

| Form | Error left out |
|---|---|
| **H0, frozen since round 5** | **0.196** |
| H0 with a new spread for cuts (0.60) | 0.204 |
| H1, H2 | 0.667, 0.661 |

By payer, in 60 Japanese steps: school passes -0.47 [-0.64, -0.32], work passes -0.02 [-0.18, 0.18].

**Power of H-holder** with four cases: a true law passes 91 %, a law wrong by 0.3 passes 3 % (too many) and 6 % (too few): **counts.** H-school and H-employer have one case each and stay **open**.

**Predictions:** Lisbon +24 %, Porto +49 % (mean of 2019), Reutlingen +185 %, Budapest +18 % holders. Inhabitants, rounded: Lisbon area 2.85, Porto area 1.72, Budapest 1.74 million, Reutlingen 165,000; of these 82 % adults, as in the development cases. Known weakness: the count of Lisbon holds all passes, with a new free pass for children.

**Freeze:** program `test9.py` (SHA-256 `5d3ea0f34890dd20b6adc79b955f73fe72d507b808b98a176b76fb46c7fccd19`), list of all programs and inputs `freeze.sha` (`3ed99942cc675f335d79033468657bcfd58d289c89feea665c4a5c4bbf447c35`). It reads the two sealed files of the holders and nothing of the travel cases.

### 20.4 Result of the holders (sealed files opened once, after the freeze)

| Pass | Record | Prediction | Error in `ln` |
|---|---|---|---|
| Lisbon 2019 | +30.5 % | +24.2 % | +0.050 |
| Porto 2019 | +42.1 % | +49.0 % | -0.048 |
| Reutlingen 2019 | +258 % | +185 % | +0.229 |
| Budapest 2014 | +10.8 % | +18.3 % | -0.066 |

| Criterion | Value | Limit | Power: true law, wrong laws pass | |
|---|---|---|---|---|
| **H-holder** | **+0.001** [-0.05, +0.21] | within 0.15 | 91 %; 3 and 6 % | **passed** |
| H-school, H-employer | not read out | | one case each | open |
| T1, T3 | not opened | | 96 and 89 % for a true law | not tested |
| T2 | not opened | | 6 % | open |

- **How firm this is.** Four cases. The estimator gives Reutlingen little weight; the plain mean of the errors is +0.04, also inside the limit. The upper end of the interval (0.21) is outside it. All four are cuts of city and regional passes; no national ticket and no rise is among them. The rise has its own older test (U1, U2).
- Lisbon counts all passes with the new free pass for children, so its record is too high by an unknown part.
- Sealed rows of the school and employer cases lie in the same two files. The program read the files whole but printed only the four cases, and nobody has looked at the others.
- **Slip in the freeze:** `test9.py` prints the names of the rows that it uses; this shows units and dates, no other figures.

**Decision by 20.2: holders alone.** U1 and U2 hold, because the rule for rises is unchanged. The player can change the price of a ticket; the game reports the holders and what they pay, and says that their travel is not simulated. The travel stays off with the coupling `passengers`.

**In the game** (`economy2/passengers/holders_only.rs`, switch `holders.enabled` of `passengers.toml`, on):

- The national ticket and those of the nine states come as laws with their recorded prices.
- **A ticket cannot be passed before its record begins:** nobody has counted its holders, and the test of such starts failed (18.5, 19.9).
- The national ticket now uses the tested spread for cuts, 0.601, instead of 2.99. At 30 % below the recorded price it had about a fifth more holders in the long run; now it has 2.3 times as many. **No national ticket was among the tested cases.**
- Fares lost and compensation are not shown: both need the travel.
- **No purse pays anything, so a ticket moves no approval** (decision of the coordinator, 2026-12-28: no approval for free). The federal budget pays the national ticket and the budgets of the states pay theirs, but the only budget of the game is the national water fund (`docs/design.md`, decision of 2026-12-21). Charging the fund would let the wrong body pay, and a sum beside it would be a cost that nobody feels. So `approval = false` stands in the ten laws: households and environmentalists still like a cheap ticket when the law is made (votes, camps, political capital), but the ticket in force changes nobody's approval, and the view says so. The water fund also paid staff for every ticket in force, 0.3 million EUR a year each, as for its own laws; it no longer does. The approval can come back once the game has a budget of the federation and the states.

**Known tests with the new spread for cuts.** R1 to R3 pass as before. **R4 fails:** the ticket at its price of 2024 brings +9.4 % of the railway, at most +8.0 are allowed (+7.5 with the old spread). The test keeps 885 EUR until 2030 while the record rises to 1,061, which the model now takes for a cut by 17 %. T2c in R6 fails as since round 5; S3 to S9 were not run again. By 20.2 these tests are conditions of the travel alone, so the holders stay on and the travel has one more reason to stay off.

**Campaigns.** With the tickets on and off, three scenarios and six campaigns to 2100 (passive and steady) give the same output: the tickets move no score, approval, debt or damage (validation 2026-12-28-18).

**Steps for main:** merge; the switch is on with the merge. The package needs `tickets.csv`, `state_passes.csv` and `holders.csv` in `transport/passengers/`, which the package of main has. No export, no new table.

**Can open data still decide the travel?** Not with the properties tried here. A law with the fare paid before needs about 56 towns with that fare, and the open tables have it for the United States only. The 23 sealed towns stay unseen for it. What would decide it is in the owner's list (19.10): travel diaries of holders before and after, and counts of riders by kind of ticket.
