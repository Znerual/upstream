# Electricity by state: options after the third round

Status (2026-12-28): decided 2026-12-28 by the coordinator on the owner's mandate: option (a), section 8, built. Record: `docs/modules/power.md`, sections 5 to 7, and
`docs/research/power-grid-data.md`. Classes A, B and C: `feature-classes.md`.

## 1. What is known

| Part | Result | Class |
|---|---|---|
| Flows over the borders by season | passed: 289 GWh a season, right direction in 100 % | A, on |
| Electricity of the nine states, 2005 to 2025 | record of Statistik Austria, `regions/austria/power_states.csv` | B, shown |
| States after the record | failed twice. Second test: hydropower of Carinthia off by 12.2 % (limit 12), balance of Vienna by 1,545 GWh (limit 1,500), the other criteria met. Mean error of the balances 635 GWh a year against 672 for the naive forecast | not A |
| Congestion inside the country | the lines between the states are full in at most 0.3 % of the hours today; the recorded measures do not follow from what the game simulates (section 5.3) | refuted for this model |
| Redispatch against Germany on open data | failed on the development data, r 0.13 to 0.47 (section 7) | not A |

All state years on record are used. A new test needs the balances of 2026 and later. The failure of the states is narrow, but the
gain over the naive forecast is small as well: 6 %.

## 2. Which water decisions depend on electricity

| Decision of the player | What it needs from the electricity model | Needs states or lines? |
|---|---|---|
| Residual-flow law (0 to 1) and limit on hydropeaking | output lost, national price | no; it acts plant by plant and river by river |
| New run-of-river plant (5 to 400 MW), upgrade of a plant | head and flow at the site, national price, income of the fund | no |
| Pumped storage (50 to 1,000 MW) | value of shifting energy between hours and seasons, national | no; Austria is one price zone |
| Carbon price, support of renewables | national generation and price | no |
| Price of electricity as a cost of the water supply | national price; about 30 % of the running cost of the networks | no |
| Cooling water of power stations | generation of the single station, flow and temperature of its river | no state, but the station and its river |
| Heat pumps and air conditioning | national demand by season; hot dry summers | no |

No decision about water depends on the balance of a state. Hydropower gives about 60 % of the electricity, so the strong link between
water and power is at the river and at the national price, and both exist already.

The weakest link that matters for water is cooling. The withdrawal of the power stations is a recorded volume (at most half the flow of a
reach, 1.5 % used up), the return temperature is not simulated, and a station short of water still generates. The tested link from output to
withdrawal failed (mean error 13.5 %, limit 10 %; `docs/research/industrial-water.md`). Air conditioning has no usable record and grows by a
derived share only (`docs/research/food-spikes-heat-pumps.md`, section 3).

## 3. Option (a): no model of the states

- **The player sees** the borders by season, the states as a record to 2025 with its source, and after 2025 the sentence that no forecast by state is made because two tests failed.
- **The player decides** what section 2 lists. The Salzburg line appears as a recorded project in the history of the grid: St. Peter to Tauern, 128 km, 380 kV, about 1,000 million EUR, in full service since April 2025 (APG and BMWET, quoted in `power.md`, section 5). It is not a build action.
- **What acts:** as today. Classes A and B only.

## 4. Option (b): shares of the states after 2025 as a range

The recorded shares of a state in the country move little in consumption and more in wind and solar power. Absolute change of the
share over all states, 2005 to 2025, computed for this document from `regions/austria/power_states.csv` (Statistik Austria,
Energiebilanzen der Bundesländer):

| Percentage points | after 1 year: median, 90 % | after 5 years | after 10 years |
|---|---|---|---|
| Consumption | 0.13, 0.42 | 0.27, 0.76 | 0.45, 1.13 |
| Hydropower | 0.36, 1.58 | 0.47, 1.67 | 0.52, 1.92 |
| Wind and solar power | 0.25, 2.08 | 1.03, 7.16 | 1.75, 7.64 |

- **The player would see** each state after 2025 as a band around its last share, times the simulated national figure, with the mark "Untested range". The band would grow with the years to the ten-year values and not be extended beyond them.
- **What acts:** nothing. A state has no price, no line and no purse.
- **Limits:** the values of different start years overlap and are not independent: ten-year changes have two independent periods for each of nine states. Large single changes exist (wind and solar share of Burgenland: 18 points in ten years). The band says how much shares moved in the past, not where new plants will be built.
- **Is class C open?** Barely. The cause is that no unseen year is left, which is a lack of data; but two tests failed on accuracy, and the feature decides nothing.

## 5. Option (c): congestion inside the country from published totals

Published totals of redispatch: 237 days in 2022, 217 in 2023, 203 in 2024 and 215 in 2025; 722 GWh in 2023 and 667 GWh in 2025; cost between 84 and
142 million EUR in the years 2022 to 2025 (`power.md`, section 5). Four objections stand against a class C feature made from them:

1. **They are not internal congestion.** Most of the measures are taken for lines in Germany. The hours with a measure inside Austria fell from 1,241 in 2019 to 54 in 2022 after one line got new conductors.
2. **The licence.** The terms of APG allow personal, non-commercial use only. A single quoted figure is possible; a constant of the game derived from the record needs a permission (`power-grid-data.md`, "What only the owner can obtain").
3. **Too few cases.** Four years of days and two of energy are fewer than the five that `feature-classes.md` proposes.
4. **No decision depends on it.** The cost is paid through the network tariff, which the player does not set.

A version that keeps to these limits is one sentence with quoted figures in the view of the grid (class B).

## 6. Option (d): wait for the token

With a token for the ENTSO-E Transparency Platform the project could read redispatch by element (13.1.A), outages of lines
(10.1.A/B) and generation by unit (16.1.A). The owner has to register and ask for the token by e-mail; the terms of reuse differ by
item and must be read first.

| Item | What it could settle | Use for water |
|---|---|---|
| Redispatch by element | whether internal congestion can be tested at all | low |
| Outages of lines | the outage model | low to medium (pumps and waterworks without power) |
| Generation by unit | output of single thermal and pumped storage plants | the most useful: cooling water by station, and use of pumped storage |

The token does not repair the model of the states: it holds no yearly balance by state.

**Done on 2026-12-30** (`docs/modules/power.md`, section 8). The record names no element for internal measures, so internal congestion cannot be tested. Outages of lines near St. Peter add 7 % of the hours of redispatch and are not its largest cause.
Outages of plants show no loss of power at low flow, and that about a fifth of the thermal fleet stands still on average; their terms allow a check only.

## 7. Comparison and recommendation

| | (a) | (b) | (c) | (d) |
|---|---|---|---|---|
| New decision about water | none | none | none | possibly cooling water by station |
| Risk of a false statement | low | medium | high | none until built |
| Agent work | under half a day | half a day to one day | half a day for the sentence; the feature is not recommended | one day to read and judge the data, then a round |
| Play-time cost | none | under 0.1 ms a season (estimate) | none | none |

Recommended: (a) now. Ask for the token only if cooling water is wanted. The next work on power that serves the core of the game would
be a limit on cooling water in low and warm rivers: a station below its limit generates less, and the national price answers. The rules of
water law for the temperature of returned water, and records of stations that had to reduce output, are to be compiled (permits, the
Austrian ordinances on waste water, reports of operators). It needs a protocol of its own and is not part of this document.

## 8. Decisions

The owner left the questions of this document to the coordinator, with one priority: accuracy of the simulation first, the game second.
Each answer below was decided 2026-12-28 by the coordinator on the owner's mandate.

1. **Option (a): the record of the states to 2025 is enough.**
2. **No shares of the states after 2025.** Nothing depends on them, and two tests failed.
3. **No internal congestion.** One sentence with quoted figures takes its place.
4. **The Salzburg line is history** and not a build action.
5. **No token is requested now.** No data requests are sent. (The owner obtained one later; used on 2026-12-30, section 6.)
6. **Cooling water limits of thermal plants are the next work on power**, as an attempt at class A with its own protocol. It is part of the branch `game/water-demand-links-2`.
7. **Air conditioning becomes class C only after five comparable cases** of countries or regions are compiled.

Built on 2026-12-28 in the section "Federal states and borders" of the Energy window: the mark "From the record" on the states, and under "Lines inside the country" the Salzburg line and the sentence on congestion.
Both appear from 2026 on, after the last year they quote.

## 9. What would be built first

Sizes are estimates on the basis given in `feature-classes.md`, section 12.

| Step | Agent work | Play-time cost |
|---|---|---|
| Sentence on the end of the record, Salzburg line as history, quoted redispatch figures, German text | under half a day | none |
| List of sources for cooling limits (law, permits, recorded reductions of output) | half a day | none |
| Protocol and test for cooling limits | one round, about a day | to be measured; a check for each station and day |
