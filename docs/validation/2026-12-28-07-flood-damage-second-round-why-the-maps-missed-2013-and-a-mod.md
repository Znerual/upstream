# 2026-12-28: Flood damage, second round: why the maps missed 2013, and a model of three parts that fails on ten held-out floods

Branch `game/flood-damage-1` off main 38a5afde. Diagnosis, data, formulas and protocol: `docs/modules/flood-maps.md`, section 8.
Protocol commit 4b552135, freeze fa00b7a7, then one test. **Negative result: three of the four criteria fail; nothing changes in the
game.** The power law stays (`[flood] map_damage = false`). It fails the same test as well.

### Why the maps missed 2013

Recorded 985 MEUR (2020 prices), maps with FLOPROS and the power law off the maps 135, missing 850: protection standards on the
Danube 315 (37 %), infrastructure that no JRC class holds 194 (23 %), rivers below their state-wide standard and small rivers 341
(40 %). Return period, exposure and depth-damage functions are not the cause; the functions err high (54,000 to 66,000 EUR per
flooded person).

### Test (million EUR at 2020 prices)

| Event | Record | New model | ratio | Power law | ratio | New, gauge return periods: ratio | Source of the record |
|---|---|---|---|---|---|---|---|
| 1965 (held out) | 234 | 39 | 0.17 | 208 | 0.89 | 0.32 | HANZE |
| 1975 (held out) | 32 | 660 | 20.5 | 865 | 26.8 | 23.5 | HANZE |
| 1991 (held out) | 120 | 320 | 2.66 | 80 | 0.67 | 2.21 | BML (DaFNE) |
| 1997 (held out) | 212 | 1,469 | 6.93 | 1,183 | 5.58 | 28.8 | HANZE |
| 1999 (held out) | 43 | 262 | 6.08 | 285 | 6.60 | 3.40 | HANZE |
| 2006 (held out) | 93 | 211 | 2.28 | 472 | 5.10 | 2.25 | FloodRisk II |
| 2016 (held out) | 13 | 0 | 0.00 | 0 | 0.00 | 0.01 | HANZE |
| 2018 (held out) | 339 | 20 | 0.06 | 6 | 0.02 | 0.10 | EU Solidarity Fund, with storm |
| 2021 (held out) | 83 | 1 | 0.01 | 0 | 0.00 | 0.74 | EU Solidarity Fund |
| 2023 (held out) | 181 | 185 | 1.02 | 50 | 0.27 | 0.47 | EU Solidarity Fund |
| 1966 (fit) | 333 | 312 | 0.94 | 1,381 | 4.15 | 0.83 | HANZE |
| 2002 (fit) | 4,020 | 7,515 | 1.87 | 2,119 | 0.53 | 0.90 | EU Solidarity Fund |
| 2005 (fit) | 777 | 299 | 0.39 | 148 | 0.19 | 0.88 | EU Solidarity Fund |
| 2009 (fit) | 170 | 650 | 3.83 | 212 | 1.25 | 1.06 | HANZE |
| 2013 (fit) | 985 | 1,179 | 1.20 | 1,411 | 1.43 | 1.28 | EU Solidarity Fund |

Eight smaller events count in the sum only (1958, 1983, 1987, 1995, 1996, 2012, 2017, 2022; recorded together 506, new model 20,
power law 7).

| Criterion (ten held-out events, simulated peaks) | Limit | New model | Power law | Result |
|---|---|---|---|---|
| events within a factor of 2 | 8 of 10, more than the power law | 1 | 2 | **fails**, worse than the power law |
| worst factor | 4, less than the power law | 288 (2021) | no damage at all in 2021 | **fails** (better than the power law) |
| rank of the states, mean Spearman | 0.5, more than the power law | 0.65 (1965 1.0, 2016 0.53, 2018 0.55, 2021 0.74, 2023 0.40) | 0.42 | passes |
| sum of all 23 events 1951 to 2023 over the recorded sum | 0.7 to 1.3, closer than the power law | 1.61 | 1.04 | **fails**, worse than the power law |

With the return periods corrected at the gauges (decides nothing): 1 of 10 within a factor of 2, worst factor 101, rank 0.77, sum
1.69. Not testable: 1954 and 1959 (no published total), 2024 (the forcing ends in 2023).

### Diagnosis

- **The damage step does not generalise.** With the return periods of the gauges the five fit events lie within a factor of
  1.3, but only one held-out event lies within 2. Seven parameters on five events, four of them after 2000, were too many;
  the good fit was no evidence.
- **Vienna in 1997 and 1975.** The small-river term is an amount per inhabitant. The unit of the river Wien (226 km2, return
  period 195 years simulated) takes 681 MEUR and the rest of Vienna 722, although its basins are built for far rarer floods. Taken
  out after the test, as a check that decides nothing: 1997 0.32 (gauges 1.78), 1975 13.1 (7.0); still 1 of 10 within a
  factor of 2 with simulated peaks and 2 of 10 with the gauges. The failure is not this one fault.
- **The simulated peaks miss events.** Gauges above the 30-year flood, observed / simulated: 1965 13 / 5, 1975 7 / 23, 1997
  14 / 3, 1987 5 / 0, 1999 9 / 13, 2006 3 / 10, 2021 9 / 0, 2023 4 / 11. No damage function repairs 2021.
- **Damage without a rare daily flood.** 2016 and most of the small events (1958, 1983, 1995, 1996, 2017) are cloudbursts
  or floods that no gauge or simulated daily peak shows; half of the torrent events of the cadastre fall in months below a
  return period of 1.05 years, and the yearly torrent damage has a rank correlation of 0.05 with the model.
- **The record itself is uncertain by a factor of two and more.** 1975: 140 million ATS (HANZE) against 330 in Styria alone (the
  year to October). 1965: 600 million ATS (HANZE) against 520 in Tyrol and 567 in Carinthia. 1997: 2.0 billion ATS against 2.5
  in Lower Austria alone. The total of 2018 holds the storm damage.

### What would decide

1. The official flood zones HQ30, HQ100 and HQ300 with the present works (BML, CC BY 4.0, INSPIRE service 000801). They would
   replace the undefended maps, the protection shares and the per-inhabitant term. Their host refuses automated clients in
   its robots.txt, so they were not fetched; the owner can download them by hand.
2. Recognised damage of the Katastrophenfonds by municipality or district and event, not payments by Land and year.
3. Simulated peaks that hold the rank of the floods: the check at the gauges above is the measure. As long as 2005 and 2021
   are missing in Tyrol, no event test on simulated peaks can pass.

### Order of work and deviations

The first fits on the open events ran before the protocol was committed (the task asked for the protocol first); the
held-out figures were sealed until the test. Four model forms were tried, one was tested. The ten held-out events are spent. Scripts,
sealed files and the output of the test: `data/logs/flood-damage-1/` (not versioned; hashes in the module page).

Reproduce the peaks: `cargo run --release -p upstream-godot --example flood_month_peaks -- data/export/austria <out>`.
