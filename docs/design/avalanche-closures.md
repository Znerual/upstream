# Closures of roads and railways by avalanche danger

Status (2026-12-28): decided 2026-12-28 by the coordinator on the owner's mandate: option (a), section 7. Built: the mark on the present rule. Record: `docs/research/avalanche.md`, sections 28 to 33 in main;
sections 34 to 39 (rounds 14 and 15): danger level and days with damages passed, closures failed again (entry 2026-12-28-19). Closures in the transport model:
`docs/research/transport.md`, sections 10 and 18 to 21. Classes A, B and C: `feature-classes.md`.

## 1. What is known

| Part | Result | Class |
|---|---|---|
| Release of avalanches | passed abroad | A |
| Damages near roads | passed on Norwegian roads, area 0.876 against 0.822 | A, pending |
| Danger level | passed: same level on 62.5 against 58.6 % of 2,975 region days in Austria, 61.8 against 50.3 % in Norway | A, pending |
| Closures by day | order of the days and total number met in Norway and British Columbia; the number by valley failed in Norway (0.653, 0.80 asked), the spread of the winters in British Columbia (3 of 5 winters, 4 asked) | not A |
| Closures in the game today | 95 mm of snowfall in three days on 25 mm of old snow, lines below mapped paths; closed 0.6 to 5 days | fitted to the frequency of one railway line; class C, labelled since 2026-12-28 |

Section 34 of the record explains why a forecast by day is the wrong aim: even the true law would find about 40 % of the closures, with about 60 % of its alarms
false. A closure is a decision of people under a danger. It is a risk that belongs to a valley and a winter, and not a date that can be foretold.

## 2. Cases for a range

### 2.1 Closures on the Arlberg by danger level

A first count for this document. It joins the eight dated closures of the Arlberg railway (`transport.md`, section 10) with the highest recorded bulletin level
of the four regions on both sides of the pass (Lechtaler Alpen West, Verwallgruppe Mitte, Lechtaler Alpen Vorarlberg, Verwallgruppe West),
in the six winters in which closures were found: 1998/99, 2011/12 and 2017/18 to 2020/21. The bulletins of Tyrol are CC BY 4.0
(Avalanche Warning Service of the Province of Tyrol); the licence of those of Vorarlberg must be confirmed before the count is used.

| Highest level of the day | Days | Closures that began | Per day | 80 % interval |
|---|---|---|---|---|
| 4 or 5 | 91 | 8 | 8.8 % | 5.2 to 13.9 % |
| 3 | 373 | 0 | 0 | 0 to 0.6 % |

The two groups of winters agree: 4 closures on 46 days at level 4 or 5 in 2017/18 to 2020/21, and 4 on 45 in the other two. Over the 29 winters
with bulletins since 1993/94 there were 9.6 such days a winter, between 0 and 28, which gives 0.8 closures a winter; the press record holds at least 0.7. Limits: the
list of closures is a lower bound; the winters were chosen because closures were known, which makes the rate too high; and this is one line.

### 2.2 Norway by danger level

A first count from files that the tests of round 15 have spent: slides with a full closure of a road (Statens vegvesen, NVDB type 445,
NLOD) and the warned level of the region (NVE, varsom.no, NLOD), November to April of the winters 2016/17 to 2025/26, 23 regions, 587 squares of 10 km with release terrain
and road. Only first days are counted, and only closures with snow on the road, not those ordered in advance.

| Level | Closures | Per 1,000 days and squares | 10 to 90 % of the winters |
|---|---|---|---|
| 1 | 6 | 0.05 | 0 to 0.2 |
| 2 | 115 | 0.25 | 0.15 to 0.4 |
| 3 | 301 | 1.2 | 0.5 to 2.0 |
| 4 and 5 | 135 | 6.8 | 2.8 to 18 |

The chance grows about five times with each step of the level. Regions differ more than winters: at level 4 from 1.7 to 19 (10 to 90 % of 17 regions).

Both counts were made once for this design, with throw-away scripts. They must be repeated by a pipeline script, with checks, before any value enters a table.

### 2.3 Closures by winter and their length

| Case | Closures | Length | Source |
|---|---|---|---|
| Arlberg railway | at least 0.7 a winter, 2 days a winter | under 1 to about 5 days, mean 2.9 | press, `transport.md`, section 10 |
| Sustenstrasse, Wassen to Meien | 50 in 21 winters, 2.4 a winter | about a week a year in all | Canton of Uri, `avalanche.md`, sections 29 to 31; no licence stated |
| Vorarlberg, state roads by stretch, 2005 to 2013 | 0.38 a year on the mean exposed stretch, 29 in the whole period on the most closed | not given | Brucker 2013, `transport.md`, section 23 |
| British Columbia, seven lines, 12 winters | 247, 2.9 a line and winter | mean 0.5 days with an avalanche on the road, 0.9 for danger, 0.3 for blasting (`transport.md`, section 24) | DriveBC, OGL British Columbia, `avalanche.md`, section 33 |
| British Columbia, 59 lines, five winters | 306, 1.0 a line and winter; by winter 58, 51, 101, 64, 32 | as above | section 38, branch |
| Norway, squares of 10 km, eight winters | 377 days and squares, 0.08 a square and winter | mean 2.8 days (`transport.md`, section 23) | section 36, branch |

Lines differ more than anything else, by a factor of ten and more. That is what the failed criterion in Norway says as well.

## 3. Option (a): closure days by valley and winter as a risk

**The rule.** On each day at level 4 or 5 a line below mapped paths closes with a chance `p`; at level 3 with a much smaller one. All lines of one valley
share the draw, road and railway together. The length is drawn from the recorded lengths.

| Quantity | Range | From | Drawn |
|---|---|---|---|
| Chance for a day at level 4 or 5, on a line as exposed as the Arlberg | 5 to 14 % | section 2.1 | once per campaign |
| Chance at level 3 against level 4 | about a fifth at most, zero not excluded | sections 2.1 and 2.2 | once per campaign |
| Factor of a valley against the Arlberg | to be compiled; the mean exposed stretch in Vorarlberg has about half the closures of the Arlberg railway | Brucker 2013; ÖBB, ASFINAG and state road departments | once per campaign and valley, within the exposed length |
| Factor of a winter | 0.5 to 1.7, the five winters of British Columbia over their mean | section 2.3 | once per winter |
| Length | under 1 to 5 days, the recorded lengths of the Arlberg | section 2.3 | per closure |

The first range rests on eight events on one line. Under section 3 of `feature-classes.md` events count as cases, but the spread between
lines is not in it, so the factor of a valley must not be left at one without a label. The rate is defined on bulletin days, while the game has simulated levels: the
new law showed level 4 on 91 region days where the bulletins had 106. How many such days it gives on the Arlberg in the
record winters is to be computed before the rate is used.

- **Is class C open?** By `feature-classes.md`, section 2, for the total: the number of closures was right in both countries (sum ratio 0.99 in British Columbia), and the valley and the single winter were not. So neither a ranking of valleys nor a forecast for a winter may be shown as known.
- **The player sees** the danger level, the days a line was closed, and for each line "closures a winter: 0 to 3, untested range". No forecast names a day.
- **The player decides** nothing new. Works on the lines were tested and not built, because a line closes as a whole and a gallery on a short place removes no closure (`transport.md`, section 22). Snow bridges of the hazard module lower the chance of damage and stay as they are.
- **Transport:** still reads the list of closed links with day, cause and length; the source of the list changes.
- **Economy:** the losses change with the number of days. Today closed lines of all causes, floods and debris flows included, cost about 4 million EUR a year, 49 million in the worst season (`transport.md`, section 13). The part of the snow closures is to be computed.
- **Previews:** they run no snow layers, so they have no simulated level. They keep the snow rule or, better, use the mean chance by month; a preview must not reveal a draw.
- **What would make it A:** the closure logs of Vorarlberg and Tyrol, ASFINAG or ÖBB, or DriveBC from 2024/25 on, as unseen winters.

## 4. Option (b): closures from the record only

- **The player sees** the eight dated closures of the Arlberg and other documented ones as history. After the record no line closes for avalanche danger.
- **What acts:** closures before 2024 at their recorded dates; nothing afterwards. Classes A and B only.
- **Transport and economy:** about 3.4 closures a year disappear from the campaign (`transport.md`, section 20), and with them their part of the loss of about 4 million EUR a year by closed lines of all causes. Winter becomes too easy, in a country where avalanche closures happen every winter. The record is also incomplete: it holds one line, from press reports.
- **Judgement:** honest about knowledge and wrong about the country. An absent risk is also a statement, and here a false one.

## 5. Option (c): closure as the player's decision

The brief for this option set the cost of a closure against the risk of damage. The record does not support that trade: closing a road does not protect the road. The
avalanche damages the works whether or not the road is open. A closure protects the people on it.

- **Cost of a closure:** detours and lost deliveries by line and day, from the transport and economy modules.
- **What it avoids:** deaths of travellers. The formula of the Swiss guide by Wilhelm gives 20.7 deaths on Norwegian roads in 2012 to 2022 against 3 recorded (`transport.md`, section 24), so it must be scaled down by seven, with roads that were closed in time already in the record. The value of a prevented death is to be compiled (Unfallkostenrechnung Straße, Austria).
- **Who decides in reality:** the road authority orders the closure and the avalanche commission of the municipality advises it. The text of the Tyrolean law was not read for this document (the servers refused); it is to be confirmed. The player is the water administration and has neither role.
- **In play:** a decision several times each winter, for days inside a season that is played as one step. It would need a standing rule ("close at level 4") instead of a daily choice.
- **Transport and economy:** with "close at level 4" the older level law gave 85 closures a year on all lines and 5.1 on the Arlberg, against a record near 0.7 (`transport.md`, section 21). The losses would rise many times over.
- **Class:** the effect on lives would be C at best, and it concerns deaths. Not recommended.

## 6. Comparison and recommendation

| | (a) Risk by valley and winter | (b) Record only | (c) Player's decision |
|---|---|---|---|
| Realism | frequency and spread right, dates random | too few closures | wrong authority |
| Label | Untested range | record | Untested range on deaths |
| Effect on losses | to be measured; wider between winters | lower, by less than 4 million EUR a year | several times today's |
| Agent work | one to two days, with the count by script | under half a day | two to three days |
| Play-time cost | one draw for each valley and day at a high level, under 0.1 ms a season (estimate); the levels are computed already | none | as (a) |

Recommended: (a), replacing the 95 mm rule after the record, with recorded closures at their dates before. Until (a) is built, the present rule gets the label.

## 7. Decisions

The owner left the questions of this document to the coordinator, with one priority: accuracy of the simulation first, the game second.
Each answer below was decided 2026-12-28 by the coordinator on the owner's mandate.

1. **Option (a): a closure risk by valley and winter** from the tested danger level.
2. **The present 95 mm rule carries the mark "Untested range" until then.** Built on 2026-12-28: tab "Trade" of the Economy window and map layer "Transport". The rule itself is unchanged.
3. **The Arlberg rate is the reference**, with a factor for each valley, drawn widely and shown, if the range of the factor comes from the stretches of Vorarlberg.
4. **Road and railway of a valley close on the same day**, with separate lengths.
5. **The player never orders a closure.**
6. **No data requests are sent.** The feature therefore stays class C until closure logs become open.
7. **The season is November to April**, as in the records.

The risk itself is not built yet. The rounds 14 and 15 of the avalanches changed the same code and came first; they are merged since 2026-12-29.

## 8. What would be built first

Sizes are estimates on the basis given in `feature-classes.md`, section 12.

| Step | Agent work | Play-time cost |
|---|---|---|
| Label on the present rule | under half a day | none |
| Pipeline script for the two counts, with the list of cases and the licence of the Vorarlberg bulletins | half a day | none |
| Simulated days at level 4 on the Arlberg in the record winters; range of the valley factor | half a day | none |
| Draw in the core with a stream of its own, switch, previews, reference campaigns at both ends of the range, log entry | one day | under 0.1 ms a season, to be measured |
