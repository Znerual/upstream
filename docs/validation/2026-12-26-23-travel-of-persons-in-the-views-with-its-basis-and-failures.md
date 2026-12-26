# 2026-12-26: Travel of persons in the views, with its basis and its failures

The passenger model (`docs/modules/economy.md`, section 5e) had accessors and no view. Now the map layer "Transport" has the readings "Traffic load" and "Condition", the Economy window the tab "Travel this season", and the chain of causes the page `travel`. The coupling `passengers` stays off by default, and then every view says so in one line. Branch `game/passenger-views-1`.

**What the views say about their figures.** Every figure of a line names its basis (count, timetable, rule, estimate, simulated). Lines whose traffic a rule fills are broken strokes: 36 of 135 lines at home. 38 lines at home end at the border, and their panel says that travellers from abroad are missing. A line that opened after 2024 has a range of persons, from half to twice the figure of the model.

**Known failures, measured again on main 5f5c6a46** (example `economy2_passengers`, tables of the package):

| Test | Record | Model | Result |
|---|---|---|---|
| Railway person-km 2019 to 2024 | +12.8 % | +18.3 % | fails: 1.1 points a year too fast, limit 0.7 |
| Klimaticket, railway person-km 2019 to 2023 | +9.0 % | +21.2 % | fails: more than twice |
| Koralm railway, persons a day after full adjustment | 7,000, later 10,000 | 11,224 | no test any more; before the repair 16,169, failed |

Section 6 of `docs/research/mobility-model.md` still gives +12.2 % and "passed" for the Klimaticket. That is from before the elasticity to the train-km. The tab and the page Why state the first two failures; the panel of a new line states the third.

**Tests:** all accessors with their fields, the sum of the causes against the change, the tab in four states, both readings, a click on every line, the range of a new line, and the same views without the coupling, in English and German; page, season line and story in Rust. No view changes the campaign.

**Limits:** the range of a new line is the criterion of the tests, not a computed interval. "Condition" shows start values by the kind of line, because nothing pays less than the full upkeep yet. The capacity is an estimate by the kind of line.
