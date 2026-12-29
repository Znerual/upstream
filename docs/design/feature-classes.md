# Feature classes A, B and C

Status (2026-12-28): the owner allowed three classes of features on 2026-12-28. This document proposes the working rule for them.
Sections 1 and 2 restate the decision; sections 3 to 9 are proposals until the questions of section 10 are answered. Nothing here is built.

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
| Damages of avalanches, danger level, holders of tickets | A, pending | branches `game/avalanche-15` and `game/ticket-travel-9` |
| Electricity of the states 2005 to 2025; recorded tickets | B | shown, act on nothing |
| Food price spikes after 2024 | behaves like C, no label | `food-price-spikes.md` |
| Closures of lines by the 95 mm snow rule | behaves like C, no label | fitted to the frequency of one line, found none of three closures in the winter 2011/12; `avalanche-closures.md` |
| Growth of air conditioning | table only | no usable record (`docs/research/food-spikes-heat-pumps.md`, section 3); a candidate for C |

## 11. Questions for the owner

1. Does the rule apply to features only, and not to the single `estimated` constants of the tables? Recommended: yes, features only.
2. Should features that already behave like C (food price spikes, snow rule) get the label now? Recommended: yes, before any new C feature is built.
3. Is C closed to a mechanism that a test with enough power has refuted? Recommended: yes.
4. Is five the smallest number of independent cases for a value that acts? Recommended: yes; below that the cases are only shown.
5. How is the range used: drawn once per campaign for properties, per event for events, middle case for displays? Recommended: yes, as in section 5.
6. Are "Untested range" and "Ungeprüfte Spanne" the right words? Recommended: yes.
7. May a C feature change approval and scores if the breakdown names it? Recommended: approval yes, scores only through quantities that the score already measures; no score term of its own.
8. Are C features on by default? Recommended: on one by one, each by the owner's decision after its entry in the log.

## 12. What would be built first

Sizes are estimates. Their basis is that rounds of similar extent in this repository went from protocol to result within one calendar day.

| Step | Agent work | Play-time cost |
|---|---|---|
| Mark, tooltip, German text, glossary, status `range, untested`, sentence in the validation index | under half a day | none |
| Labels on food price spikes and on the snow rule | under half a day | none |
| Settings page with the list of active C features | half a day | none |
