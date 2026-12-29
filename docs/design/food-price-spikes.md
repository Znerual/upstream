# World food price spikes

Status (2026-12-29): decided 2026-12-28 by the coordinator on the owner's mandate: option (a), section 8; built as `food/card.rs` (`docs/modules/food-trade.md`). The sections below describe the state before it.
The second round found no driver inside the game world to test (`docs/research/water-demand-round-2.md`, section 2.2). Record: `docs/research/food-spikes-heat-pumps.md`,
`docs/modules/food-trade.md`. Classes A, B and C: `feature-classes.md`.

## 1. What the game does today

After the last record year (2024) each year is a spike with the frequency of the record. A spike raises the import price by the mean size of the recorded spikes, and half of
it is carried into the next year (`sim/upstream-game/src/food.rs`). The draw depends on seed and year. This is class C in all but
the name, with three faults:

1. The player is not told that it is a draw.
2. The message gives a cause that nobody simulated: "droughts or crises in the exporting countries" (`sim/upstream-godot/src/actions.rs`).
3. Every spike has the same size, although the recorded ones differ by a factor of two.

A comment in `food.rs` also names 2011 and 2022 as spikes of the record; by the game's own measure they are not (section 2).

## 2. The record

Measure: Austrian import unit value of food against its centred five-year mean, a spike above +8 %. Source: FAOSTAT, CC BY 4.0, `regions/austria/food_history.csv`,
1961 to 2024, 64 years. The values were computed for this document with the rule of `food.rs`.

| Spike | 1973 | 1974 | 1980 | 1995 | 2004 | 2008 |
|---|---|---|---|---|---|---|
| Above the mean | +8.5 % | +10.1 % | +10.8 % | +16.0 % | +8.5 % | +15.8 % |

| Quantity | Value |
|---|---|
| Spike years | 6 of 64, 9.4 % a year; 80 % interval 5.0 to 15.9 % |
| Episodes (1973 and 1974 as one) | 5 of 64, 7.8 % a year; 80 % interval 3.9 to 14.0 % |
| Size | 8.5 to 16.0 %, mean 11.6 % |
| Near misses | 1979 +7.2 %, 2023 +7.0 % |
| World crises that did not reach Austria by this measure | 2011 +3.7 %, 2022 -0.7 % |

The last row matters: a crisis of the world market is not always a spike of the Austrian import price. The measure compares a year with its neighbours, so a
high price that lasts for several years, as around 2022, is hardly seen.

## 3. Drivers inside and outside the game world

| Driver | Inside the game? | State |
|---|---|---|
| Domestic harvest, from the simulated soil water and irrigation | yes | acts on domestic price and farm income; no source ties it to the world price |
| Harvest in Europe | no | no link found |
| World stocks of grain | no | second round running |
| El Niño | no | failed: no better than a constant chance, area 0.48 |
| Oil price | the game holds a path | failed: Brier score 1.5 % worse, area 0.67 (0.70 asked) |
| Export bans | no | an answer to the price, not a cause known beforehand |

Failed drivers may not return as class C by another door: a card must not say that El Niño or the oil price caused a spike.

## 4. Options

### Option (a): scenario card with a recorded frequency

- **The player sees** a card: "World market: food import prices are 14 % above their trend this year. Scenario event: drawn with the frequency of the record (5 episodes in 64 years), not caused by anything in the game." With it the mark "Untested range" and a link to the six recorded years.
- **What is drawn:** the chance once per campaign from 3.9 to 14.0 %; the size of each episode from the recorded sizes; the carry into the next year as today, which stands for episodes of two years such as 1973 and 1974.
- **What acts:** consumer price (half is passed on), approval of households, half of the change on farm income, cost of food imports. All these exist.
- **The player decides** what prepares for it, as today: the food reserve, which buffers half of a spike for 40 million EUR a year, sources of imports, the choice of crops, irrigation. The spike is what gives these decisions a value, so the link to water runs over irrigation and crops.
- **Class:** the record B, the draw C.

### Option (b): record only

Spikes appear in 1973 to 2008 as history and never after 2024. The food reserve would then lose its purpose in the future, and calm world markets until 2100
would be a claim that the record contradicts.

### Option (c): a mechanism

The chance in a year follows a driver that passed its test. The game must then hold a path of that driver after the record. For a driver
outside the game world this path has to be drawn as well, so the uncertainty moves one step back: only the clustering of spikes and an early warning are gained.

### Option (d): scenarios chosen by the player

A setting at the start: "world food markets: calm, as recorded, tense". Calm is the lower end of the chance and tense the upper end; no other number is invented. It can be added to (a) and suits teaching and comparison.

## 5. How an outside driver can appear honestly

- The card names what happened (the price) and not why. If the player asks for the cause, the answer is "outside the simulated world".
- The recorded frequency is on the card, with its years and its source.
- The card does not name a country, a government or a firm, and tells no invented story of a war or a drought. The recorded spikes may name their documented causes with a source, as history.
- The card comes with the season in which the price acts. There is no forecast and no preview of it; the preview shows a price without a spike and says so.

## 6. If the second round passes or fails

| | The driver passes | The driver fails or stays open |
|---|---|---|
| Chance in a year | from the tested law | recorded frequency, as in (a) |
| Path of the driver after the record | drawn; class C, unless it is in the game already | none |
| Sizes, effects, food reserve | unchanged | unchanged |
| Card | "World grain stocks are low; in such years spikes were more frequent" with the tested figures; the path stays marked as drawn | as in (a) |
| Mark | stays on size and path, goes from the chance | stays |

One interface holds both cases: a function that returns the chance for a year. Option (a) returns a constant.

## 7. Comparison and recommendation

| | (a) Card | (b) Record only | (c) Mechanism | (d) Setting |
|---|---|---|---|---|
| Realism | frequency and sizes of the record | none after 2024 | better clustering, if it passes | as (a) |
| Risk of a false statement | low with the label | medium | medium | low |
| Agent work | half a day | under half a day | half a day after a passed test | under half a day more |
| Play-time cost | none measurable (one draw a year) | none | none measurable | none |

Recommended: (a) now, with (d) as a later addition, and (c) only for a driver that passed.

## 8. Decisions

The owner left the questions of this document to the coordinator, with one priority: accuracy of the simulation first, the game second.
Each answer below was decided 2026-12-28 by the coordinator on the owner's mandate.

1. **Option (a): a labelled scenario card** with the recorded frequency.
2. **The invented cause leaves the message at once.**
3. **Episodes are counted** (5 in 64 years), because the carry already makes the second year.
4. **Sizes are drawn from the recorded ones**, not taken as their mean.
5. **The measure stays**, although it misses 2011 and 2022, and the game says so.
6. **The setting "calm, as recorded, tense" comes later**, together with other settings of the world.
7. **A driver from outside the game world that passes a test may be drawn as class C**, with the mark on its path.

Card, message and mark are built by the branch `game/water-demand-links-2`. The entry of the feature stands in `regions/common/feature_classes.toml` with the mark pending.

## 9. What would be built first

Sizes are estimates on the basis given in `feature-classes.md`, section 12.

| Step | Agent work | Play-time cost |
|---|---|---|
| Message without a cause, mark, German text, comment in `food.rs` corrected | under half a day | none |
| Sizes and chance drawn as in (a), switch, reference campaigns at both ends, log entry | half a day | one draw a year, not measurable |
| Setting for the world markets | under half a day | none |
