# Feature classes A, B and C

Status (2026-12-28): in force. The owner allowed three classes of features on 2026-12-28; the working rule was decided 2026-12-28 by the coordinator on the owner's mandate
(section 11). Built: the mark, its table and the type of entry in the validation log (section 13). No new feature of class C is built.

## 1. The three classes

| Class | What it is | May it act on the game? | What the player reads |
|---|---|---|---|
| A | A mechanism that passed a test on data it had not seen, with criteria written down before | yes | no mark |
| B | A record that is shown, without a model behind it | no | the source and the years of the record |
| C | A value inside a range taken from comparable documented cases, not confirmed by a test | yes, only inside the stated range | "Untested range", the range, and the number of cases |

Class C is a fallback. It is open only to a feature whose attempt at class A failed for lack of data, and it is never used silently.

The rule applies to features and mechanisms, not to single constants. The rule tables hold several hundred values with the status
`estimated`, each with a source or a reason; they stay as they are. A constant becomes a matter of this rule when the feature it carries
would not exist, or would have no size, without it.

## 2. When class C is open

A failed test can mean two things, and only one of them opens class C.

| Outcome of the attempt at A | Meaning | Class C |
|---|---|---|
| Too few unseen cases, or a test that a true law would often fail (power under 80 %) | the question is open | allowed |
| The data exist but cannot be had or shipped (licence, closed register) | the question is open | allowed, with the missing source named |
| A test with enough power, and the law was wrong in its sign or no better than no law | the mechanism is refuted | not allowed for that mechanism |
| A test with enough power, and only one property failed (the place, or the single year) while the total held | the total is usable, the property is not | allowed for the total only; the failed property may not be shown as known |
| No attempt at A was made | unknown | not allowed before a written reason why no test is possible |

## 3. What counts as a comparable case

A case is one place, one event or one period with its own outcome. It is comparable when all of these hold:

1. The cause is the same kind: a paid yearly pass is not comparable with free rides for everybody.
2. The outcome is the same quantity, measured or counted, not modelled. A counterfactual estimate counts, marked as such.
3. The setting could occur in the game's region: climate, terrain, law and income are of the same order.
4. The source can be named, and its licence allows the figure to be used. A single figure may be quoted with its source; a table needs an open licence.
5. It is independent. Several studies of the same event are one case; their spread belongs to the uncertainty of that case.

All cases found are listed, also those left out, each with the reason. The list is closed before the range is computed. A case may
not be dropped because of its value.

## 4. How the range is derived

| Independent cases | Range | Share of further cases expected inside |
|---|---|---|
| fewer than 5 | no draw. The cases may be shown one by one (class B) | not stated |
| 5 to 19 | smallest to largest case | (n - 1) / (n + 1): 67 % with 5 cases, 82 % with 10 |
| 20 and more | 10 % to 90 % quantile | about 80 % |

The third column holds for cases that are exchangeable, that is, drawn from the same population; it is a statement about the method and
not a test. For a frequency (events in years or days) the range is the 80 % interval of the count (Clopper and Pearson), and events
that follow each other directly count once. Zero stays inside the range if any admitted case shows no effect. The range is not
narrowed by judgement. If it is too wide to be of use, the feature is not built.

## 5. How the game draws

| Kind of quantity | Draw | Example |
|---|---|---|
| A property of the world that does not change | once per campaign, by seed, evenly over the range | days of closure per day of high danger |
| Events | the chance once per campaign; the date and size per event, from the cases themselves | a spike of the world food price |
| A figure that is only displayed | the middle case, always together with the range | a share of a federal state in the consumption |

Rules for every draw:

- It comes from a stream of its own, by seed and year, so that switching the feature off changes no other draw, and it is stored in the save.
- The preview runs use the same draw as the campaign only for what the player could know. A drawn property of the world is not revealed by a preview; the preview shows the span.
- No draw is made during play that needs a fit or a search. The cost in a season is a table look-up.
- Every C feature has one switch. With the switch off, saves and results equal those of a build without the feature.

## 6. How it is labelled

The label stands next to the figure, not only in a help text. Text in the code is English with a German entry in the `.po` file.

| Place | English | German |
|---|---|---|
| Mark beside a figure | Untested range | Ungeprüfte Spanne |
| Tooltip | The game assumes a value between {X} and {Y}, from {N} comparable cases. No test on unseen data has confirmed it. | Das Spiel nimmt einen Wert zwischen {X} und {Y} an, aus {N} vergleichbaren Fällen. Keine Prüfung an ungesehenen Daten hat ihn bestätigt. |
| Message of an event | Scenario event: drawn with the frequency of the record, not caused by anything in the game. | Szenario-Ereignis: mit der Häufigkeit der Aufzeichnung gezogen, nicht durch etwas im Spiel verursacht. |
| Page Why and list of sources | the cases with place, year, value and source | the same |

"Range" is "Spanne" in `docs/glossary-de.md`; the mark needs an entry there when it is built. The mark is a word and not only a
colour. A settings page lists all active C features with their switches. A value computed from a C value by another module does not
carry the mark in every view, but the page Why of that value names the C feature among its causes.

## 7. How it is recorded

Class C gets a type of its own in the validation log, by the title, because the index shows titles only:

    Range, untested (class C): <feature>, <X> to <Y> from <N> cases

The entry holds: the failed or impossible attempt at A with a link; the list of cases, admitted and left out; the rule of section 4
that gave the range; what the feature acts on; the change of the reference campaigns with the feature at both ends of the range; and
the data that would move it to A. It never uses the words "passed", "validated" or "verified".

In the rule tables the status of such a value is `range, untested`. The introduction of the index in `pipeline/validation_index.py`
needs one sentence that explains the type. These documents themselves have no validation entry, since they hold no result.

## 8. Moving between classes

| Move | Condition |
|---|---|
| C to A | a protocol, a freeze and one test on data that neither the range nor the law has used, passed. The label goes away with the merge |
| C to B | the data turn out to be too few for a range, or the owner no longer wants the feature to act |
| C removed | a test with enough power refutes the mechanism; more than half of at least five new comparable cases lie outside the range; a source is withdrawn; or either end of the range breaks a check that the game passed without the feature |
| C renewed | new cases may widen or narrow the range once per round, by the same rule, with a new entry in the log |

A range is not tuned to improve a campaign, a score or another module's test.

## 9. What may never be class C

- Anything that decides an election or a score without a label. A C feature that moves approval or a score must be named in the breakdown of that approval or score.
- Anything attached to a named living person: no range for a person's popularity, conduct, health or decisions.
- An invented act of a named firm or party. The recorded price of a real ticket is class B; an invented contract of a real firm is not allowed.
- A mechanism that a test with enough power has refuted (section 2).
- The input of a test for class A. A law must be tested with every C feature switched off, or on the record.
- The water balance itself. Discharge, storage and groundwater stay with calibrated and tested parts; a C feature may change a demand or a cost, never create water.

## 10. Where present features stand

Results marked "branch" were reported on branches that are not in main at 1b7c31bb; their final reports are pending.

| Feature | Class | Remark |
|---|---|---|
| Heat pumps after the record; border flows by season | A | validation entries 2026-12-28-09 and 2026-12-28-12 |
| Release of avalanches (events) | A | `docs/research/avalanche.md`, sections 31 and 33 |
| Holders of tickets after a change of the price | A | `klimaticket.md`, section 20; entry 2026-12-28-18 |
| Days with damages of avalanches, danger level | A | `avalanche.md`, sections 34 to 39; entry 2026-12-28-19 |
| Electricity of the states 2005 to 2025; recorded tickets | B | shown, act on nothing |
| Food price spikes after 2024 | C, mark pending | `food-price-spikes.md`; the branch `game/water-demand-links-2` brings card and mark |
| Closures of lines by the 95 mm snow rule | C, labelled | fitted to the frequency of one line, found none of three closures in the winter 2011/12; `avalanche-closures.md` |
| Own water of industry and power stations | B, but it acts | the recorded volumes are an input of the water balance; section 13 |
| Growth of air conditioning | table only | no usable record (`docs/research/food-spikes-heat-pumps.md`, section 3); a candidate for C |

## 11. Decisions

The owner left the questions of this document to the coordinator, with one priority: accuracy of the simulation first, the game second.
Each answer below was decided 2026-12-28 by the coordinator on the owner's mandate.

1. **Features, not constants.** The rule covers features and mechanisms, not the single `estimated` constants of the tables. These have a source or a reason of their own.
2. **Labels first.** Features that already behave like class C are labelled before any new C feature is added.
3. **Refuted stays out.** C is closed to a mechanism that a test with enough power refuted.
4. **Five cases.** A value that acts needs at least five independent comparable cases; below that the cases are only shown.
5. **Draws.** One draw for each campaign for properties, one for each event for events. Displays show the middle case and the range.
6. **Words.** "Untested range" and "Ungeprüfte Spanne".
7. **Approval and scores.** A C feature may change approval if the breakdown names it. It reaches a score only through quantities that the game already measures.
8. **One by one.** C features go on one at a time, each with its own entry in the validation log and a decision of the coordinator recorded there. Accuracy comes first: when in doubt, the feature is shown and does not act.

## 12. What would be built first

Sizes are estimates. Their basis is that rounds of similar extent in this repository went from protocol to result within one calendar day.

| Step | Agent work | Play-time cost |
|---|---|---|
| Mark, tooltip, German text, glossary, status `range, untested`, sentence in the validation index | under half a day | none |
| Labels on food price spikes and on the snow rule | under half a day | none |
| Settings page with the list of active C features | half a day | none |

## 13. What is built (2026-12-28)

| Part | File |
|---|---|
| Table of all features of class B and C: class, source, cases, range, draw, page, validation entry, views | `regions/common/feature_classes.toml` |
| Rules of the table as tests: five cases for a C feature that acts, a mark in every view named, no mark without an entry | `sim/upstream-godot/src/feature_classes.rs` |
| The mark: `ClassMark.add(parent, "id")` puts "From the record" or "Untested range" beside a figure; tooltip with range and number of cases, a click opens a note with cases, draw and source | `frontend/scripts/class_mark.gd`, `class_mark_checks.gd` |
| Type of entry for class C and class B (`--new "title" --class C`), and the index that lists the types apart | `pipeline/validation_index.py` |

| Feature | Class | Acts | Mark in |
|---|---|---|---|
| Electricity of the states, 2005 to 2025 | B | no | Energy window |
| Lines and congestion inside the country, quoted figures | B | no | Energy window |
| Tickets of the record | B | no | Economy window, tab "Travel this season" |
| Own water of industry and power stations | B | **yes** | Supply window |
| Days closed for avalanche danger, 0.6 to 5 days from 8 closures | C | yes | Economy window, tab "Trade"; map layer "Transport" |
| World food price spikes, 3.9 to 14.0 % a year from 5 episodes | C | yes | pending, `game/water-demand-links-2` |

**A record that acts.** By section 1 a record does not act. The own water of the works does: the recorded volumes leave rivers and wells. The mark says so in its tooltip.
The volumes are an input like the weather of the record, and only their place passed a test (entry 2026-12-28-09).

**Heat pumps after the record have no mark.** Their diffusion passed its test (entry 2026-12-28-09), so they are class A, and the game shows no figure of them.

### Untested rules that act on fewer than five cases

These act today, have no mark and were not switched off. Each needs a decision of the coordinator. Constants inside tested parts are not listed (section 11, answer 1).

| Rule | Evidence | What it changes |
|---|---|---|
| Lines closed by debris flows (`transport.toml`, `debris_per_km`) | the rate is fitted to one event, June 2013, with five lines hit; for 2012 to 2021 the number has the right size, but the rule was met at none of five dated hits | 1.3 closures a year, 5.3 days each |
| Lines closed by floods for days (`flood_km`, `flood_days_road`, `flood_days_rail`) | June 2013 and press reports; design levels by judgement | 2.7 closures a year, 11.4 days each. All closures together cost about 4 million EUR a year |
| Roads blocked by deep snow for hours (`stuck_per_km`) | none: "judgement, no count of such closures is open" | about 5 to 10 lines a year for some hours |
| Network of large firms (`firm_network`) | none for Austria: no open source names supplier links; on by decision of the owner | in six campaigns GDP by at most -0.37 to +0.20 % in a season, about +0.01 % in the mean |
| Damage of ice jams, debris flows and avalanches to waterworks (`hazards.toml`, `[damage]`) | the triggers of debris flows and river ice were compared with records; the chance of a hit and the cost of a repair are estimates without a case | repairs paid by the water fund, condition of the works |
| Response of the electricity demand to hot days (`energy.toml`, `cooling_share`) | one study; the test on air conditioning had no usable record | 0.1 % of the consumption follows the cooling degree days. `game/water-demand-links-2` replaces it by a tested law |
| Effects of historic world events (`world_events.toml`) | the dates are record, the sizes are game design | approval, standing, prices of research and laws for some seasons |

Two more rules act and failed a test rather than lacking one, so class C is not open to them (section 2): the power law of the **flood damage** (2 of 10 held-out floods within a factor of 2,
entry 2026-12-28-07; no better model was found) and the path of the **economic model** after 2028, which does not beat an autoregression in the backtest and is shown as one seeded path with a fan.

## 14. Decided and not built: works on motorways

Decided 2026-12-28 by the coordinator on the owner's mandate. The works on motorways (`docs/research/transport.md`, sections 26 to 28) are shown as class C, labelled: works by road, number, size, cost and days
from the law frozen in 97e10d70, with ASFINAG as payer. They are display only and act on nothing: no effect on lost time, and no budget of the game pays.

Reason: every tested rule held on two unseen parts of the record, and the payer was right in 14 of 14 families; only the count of families fell short of the 20 required. That is a lack of data and not a refuted
mechanism (section 2). A later branch builds it, with its own entry in the validation log. It gets a row in the table then.
