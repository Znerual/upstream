# Large outages and black-start restoration

Code `sim/upstream-game/src/outage/` (model), `sim/upstream-godot/src/outages.rs` and `actions/outage.rs` (weather and game), evidence `docs/research/blackout.md`.
**Off** (`enabled = false` in `regions/austria/outage.toml`). A game has outages when that switch and the hourly electricity balance (`power_balance.toml`) are on and the
package has `energy/`. The balance begins in 2015, so there are no outages in earlier years.

| File | Content |
|---|---|
| `params.rs` | `OutageParams` (common), `RegionOutage`, `Tables` |
| `weather.rs` | storm, wet snow, flood and heat of the simulated season |
| `trigger.rs` | collapse of the grid; weather outages from a table for callers without weather |
| `restore.rs` | hourly restoration, `Restoration` |
| `consequence.rs` | water, sectors, cost; interfaces `EconomyOutage`, `WaterOutage` |
| `report.rs` | `EventReport`: what was affected and why |
| `season.rs` | `OutageModel::season`, `SeasonInput::from_balance` |
| `recorded.rs`, `testdata/restoration_*.csv` | load curves of 16 recorded blackouts, estimate of pick-up rate and delay |
| `replay.rs`, `testdata/` | Italy 2003, Spain and Portugal 2025 |
| `examples/outage_check.rs` | `rates`, `replay`, `portugal`, `frequency`, `cases`, `time` |
| `upstream-godot/examples/outage_weather_fit.rs`, `outage_seasons.rs` | fit of the weather losses; seasons of a game with their outages and pages |

| Table | Rows | Origin |
|---|---:|---|
| `regions/austria/blackstart_plants.csv` | 31 (18 named, 5 by class, 8 by rule; 3 without a capacity are not used) | operators, ministry, thesis; JRC plant table |
| `regions/austria/grid_ties.csv` | 23 (13 between states, 10 abroad) | PyPSA-Eur network from OpenStreetMap, **ODbL**, a file of its own |
| `regions/austria/outage_states.csv` | 9 | Statistik Austria, state energy balances 2025 |
| `regions/austria/outage_water.csv` | 9 | BML and Umweltbundesamt 2023 |
| `regions/common/outage_sectors.csv` | 25 sectors, all 64 products | Reichl et al.; CEPA for comparison |
| `regions/common/outage_services.csv` | 10 | TAB report 141 |

Validation only, in `sim/upstream-game/src/outage/testdata/` because `regions/` ships with a release and these have no licence: `outage_statistics.csv` (21 years, E-Control),
`outage_water_plants.csv` (survey of the works), `restoration_cases.csv` (16 blackouts) and `restoration_curves.csv` (278 points read from the reports). No game code reads them. The commit that added the ties counts 22 rows; 23 is right.

Every parameter stands with value, status and source in `regions/common/outage.toml`; section 7 lists them.

## 1. Trigger

A collapse comes at the hourly rate

```text
rate(h) = R / 8766 * f(h),   f = 1, f_limit (imports >= 95 % of the capacity) or f_unserved (unserved load)
P(season) = 1 - exp(-sum rate(h))
```

`f_limit` = 50 and `f_unserved` = 500 are estimates; only the direction is supported (risk rises steeply near the limit, Dobson et al. 2007). The collapse starts in a state
drawn by load and passes each tie with probability 0.85 (branching process), so its size runs from one state to the country. Each neighbour is dark as well with
probability 0.3.

The hours at the limit come from the hourly balance of the same season (`energy::balance_hours`). The turn takes that balance over and does not compute it again, unless a law or an event of the turn
changed its input (`power.md`, section 0); the outages see the balance before that change.

**Weather outages** come from the weather of the season, by state and day (`people`: share of the unit in the people of the state):

| Kind | Index of the day | Lost share at index 1 |
|---|---|---:|
| Storm | `sum people * max(0, v / v98 - 1)^3`; `v` highest hourly wind (daily mean of the unit times the hourly shape of its state), `v98` its 98 % quantile 1991 to 2020 | 0.492 |
| Wet snow | `sum people * max(0, S / 20 mm - 1)^2`; `S` precipitation of two days, weighted from 0 at -1 and 2.5 degrees C to 1 half-way | 0.0113 |
| Flood | people in the flooded area of the units above their protection, times `min(1, depth / 0.5 m)` | 1 (not calibrated) |

A seeded factor with mean 1 (log standard deviation 0.5) spreads the loss; less than 0.2 % of a state is no event, 90 % the most. Broken supply returns in a straight line over twice the
mean repair time (6, 10 and 16 h). With probability `0.02 x` an event that takes the share `x` grows into a collapse.

**Heat.** When the largest river of a state is warmer than 28 degrees C in the season and carries less than 30 % of its mean flow on a day, 30 % of the thermal power of the state stands still. The
missing power raises the imports, so the hour can reach the limit or fall short. All three numbers are estimates, and the rule needs the quality chain for the temperature.

Without weather (`SeasonInput::weather = None`) events are drawn from the table `[weather.*]`: density `x^-2` between 1 % and 60 %.

## 2. Restoration

Hour by hour, for the share `c` of a state's load that is switched on:

**Pace.** One draw per blackout, for all states, from two lognormal laws that were estimated on recorded blackouts (`recorded.rs`, `docs/research/blackout.md` section 1):

| | Median | Spread (factor of one standard deviation) | Range |
|---|---|---:|---|
| Pick-up rate, share of the load per hour | 0.145 | 3.0 | 0.033 to 2.56 |
| Hours until 5 % of the lost load is back | `3.22 GW^0.30`, times 0.224 with a live neighbour | 2.0 | 0.22 to 7.3 |

For 9 GW the delay is 1.4 h with and 6.2 h without live neighbours. The preparation is the delay less the switching of the first line and the time of the first 5 %; the imports rise 3.4 times as fast as the load (share of
their capacity). Weather outages do not use the pace.

1. **Voltage.** After the preparation black-start plants try to start (hydropower 70 %, gas 50 % per attempt, one attempt an hour). A storage plant needs energy for 4 h at full power, `V H rho g eta / 3.6e9` MWh of
   its reservoir at the level of the season. Live borders bring voltage as well; a neighbour that went dark too does so after 6 h. A live state energises the next one after 1 h; islands that have run for 2 h are joined.
2. **Supply.** Black-start plants, imports, and plants that needed voltage, with restart time and ramp by class. Storage runs down.
3. **Load.** `c` may rise by the pick-up rate. In an island without the interconnected system all states together may add at most 20 % per hour of the generation that runs there. Load that returns after `t` hours draws `0.5 min(t / 6, 1)` more, decaying with 2 h.
4. **Flow.** A maximum flow over the ties inside each island (70 % of the thermal rating) feeds first the load that is on, then new load in four equal rounds. Without supply, load is shed again.

The unserved load of each hour is split into `Damage`, `Preparation`, `NoVoltage`, `PickUp`, `Island` and `Supply`; the parts add up.

## 3. Water

`loss(h) = u(h) (1 - r) (1 - e) F(h - s)`: `u` share of the load that is off, `r` people without restriction for 72 h (by state), `F` course of the failures in time (survey, 1 at 72 h), and the
levers `e` (share of the works at risk with new emergency power) and `s` (hours of added storage). Water returns 4 h after the electricity.
The survey assumed 20 % less demand and rests on self-assessment, so the result is optimistic.

**In the game** (`actions/outage.rs`, before anything counts the season) every claim of a unit takes only a share of the water that the season gave it:

| Claim | Share | Missing water |
|---|---|---|
| Households, services and farms on the public supply | `WaterOutage::factor(state, day)`, levers included | shortage, "no electricity" |
| Households with an own well | share of the electricity served on the day | shortage, "no electricity" |
| Industry with own intakes, and its part of the public supply | 1 less the hours in which it stands still, the same hours as in the closed cells of section 4, branches weighted by their electricity | no shortage: closed firms ask for less |
| Animals | 1 (generators at the tractors, assumption) | none |

Withdrawals, treatment and network losses, consumption and return flows shrink by the same share (`Allocation::cut_use`). What a well did not pump stays in the groundwater of its cell; river, spring and reservoir water that was
not taken, less the waste water that did not come, runs down the river on the same day (`Game::book_unused`). The balance of the season and the ledger of the units stay closed.

**Waste water.** The plants keep 34 % of their removal of organic matter, 19 % of nitrogen and 35 % of phosphorus while the electricity is off (`sewage_kept`, Austrian survey, reference year 2022). The rest of what they hold back on a
normal day goes to the river of the unit: person-days, tonnes and the worst rise of the oxygen demand stand in `EventReport::sewage`; nitrogen and phosphorus raise the means of the season in every river downstream and so reach
the ecological status. Sewage in cellars and streets where lifting stations stop is not computed.

## 4. Economy

A sector with ride-through `t`, restart time `g` and dependence `d` loses `d (sum of u(h) from h = t, plus g u(t))` hours of output. The cost of the energy `E` not supplied is
`E c1 D^b`, `b = ln(c48 / c1) / ln 48`, with the mean duration `D` and the published costs `c1`, `c48` of 1 h and 48 h.

**In the game**, with the economic model on (`economy.md`), the closed cells go through `SeasonSummary::power_closed` into its solver, which spreads the loss along the supply chains. Without that
model an outage does not lower the GDP; its report still shows the damage. Interface `EconomyOutage`:

- `availability[state * days + day]`, `weekly(state)`: share of the load served, 13 weeks;
- `closed_cells(tables, states, products)`: share of the capacity lost over the season in the order `state * products + product`, which is the argument `closed` of `Baseline::season`
  in `economy2/shock.rs`. It holds the direct loss only; missing deliveries are the solver's part. Do **not** add `cost_meur` of the report to the solver's loss: both
  describe the same damage. The solver knows states by code: pass the codes of `outage_states.csv` (1 to 9).

A blackout of 12 h closes about 0.5 % of a 13-week season. The weekly steps of the solver cannot see hours, so the restart times in `outage_sectors.csv` carry the effect.

## 5. Report

`EventReport` holds the trigger with its cause, the outcome of every black-start plant (started, empty reservoir, failed, idle) and the states whose voltage goes back to it, per state the unserved
energy by reason, the origin and hour of the voltage and the hour of full supply, the sectors, the services that failed (with the reason in the table) and the
water supply: first hour with 5 % of the people affected, worst hour, share without reserve. Sums by state, by reason and by sector (with grid losses) equal the total (tested).
The reports of a season stand in `TurnResult::outages` and in the save; a season without outages writes nothing. The page Why (`explain.md`) has them as `outage` (season), `outage:n` (cause, and why load stayed without supply),
`outage_where:n`, `outage_who:n`, `outage_water:n` and `outage_start:n`. A blackout, and a weather outage of 5 % of a state or more, is a message of the season.

## 6. Checks

Numbers and method: validation entry of 2026-12-23. In short:

- **Rates.** Between 20 and 80 % of the lost load the 16 cases took 0.033 (Ontario 2003) to 2.56 (Albania 2024) of it per hour. **They do not support one rate**, only a wide spread. Size explains part of it (rate in proportion to
  `GW^-0.45 +- 0.14`), but the rule fixed in advance rejects it: one case left out at a time the error of the logarithm falls from 1.13 to 0.90, on the held-out half it rises from 0.82 to 0.85. Live neighbours do not help
  the rate (0.82, 1.16). For the delay both drivers pass (0.97 to 0.56 and 1.13 to 0.80; 10 cases, 4 without live neighbours).
- **Italy 2003**: 41 / 64 / 84 % of the load after 6.5 / 10 / 15 h as mean of the draws, recorded 50 / 70 / 99 %. The record lies at the 58 and 43 % quantile of the runs, the last point outside all of them (Sicily behind 200 MW).
  With the rate and delay of Italy itself 26 / 50 / 84 %: too slow. Energy not supplied 257 to 277 GWh, recorded 177.
- **Spain 2025**: with its own rate and delay within 8 % at the eight hours after the first point; among the draws the record lies between the 34 and 69 % quantile. Italy and Spain are part of the 16 cases, so this tests the steps of the
  model and not the laws.
- **Portugal 2025: missed for the first nine hours.** The record lies at the 5 to 8 % quantile until 9 h and at 40 % after 12 h (mean 1,774 MW after 6 h, recorded 120). With the recorded hours of both starts 957 MW; if no other plant
  runs before the connection to Spain as well, 172 MW. No parameter was tuned to it.
- **Austria**, nationwide, mean of 200 draws: 25 / 50 / 99 % after 4.0 / 6.6 / 11.9 h with live neighbours, 7.8 / 10.4 / 15.7 h with dark ones. Over all collapses 99 % is back after 10 h (median) and 30 h (90 %); APG states 10 to 24 h.
- **Reservoirs**: half full or at 1 % gives the same time; only empty ones count (16.2 h).
- **Weather outages** against the minutes of exceptional events, 2005 to 2023: fitted on the odd years, correlation 0.77 and 10.3 against 10.0 minutes a year on the even years. With the limits and the spread of the model
  8.7 minutes. Minutes by cause are not published. Thunderstorms (August 2022) are not in the daily weather and are underestimated.

**Time**, Austria, 24 seasons 2015 to 2020, CPU, machine under load (validation entry 2026-12-23-20): the outages add 2.3 to 2.5 ms (median) to a season without an event and 4.6 to 4.9 ms to one with events. The targets of 5 and 50 ms are
met; since the turn takes over the balance. The rest: wind and snow of the units 1.4 to 1.5 ms, floods 1.0, the model 0.4, water that was not used 1.6 to 1.7 (only with events). Open savings: the hourly wind of the states is
computed for the balance already (`Power::hourly_wind` builds it again), and the flood damage of the units is computed again for the turn.

## 7. Parameters

| Parameter | Value | Status |
|---|---|---|
| `external_rate_per_year` | 0.01 | estimated |
| `stress` (limit share, factors) | 0.95, 50, 500 | estimated |
| `spread_probability`, `neighbour_affected_probability` | 0.85, 0.3 | estimated |
| `weather.*` | table | estimated; in the game only the repair times count |
| `storm`, `wet_snow` | section 1 | derived (fit on the odd years) |
| `flood_depth_m`, `weather_spread`, `weather_share`, `heat` | 0.5; 0.5; 0.002 to 0.9; section 1 | estimated; 28 degrees C is the usual limit in German permits, no Austrian one was found |
| `tank_most_h` | 48 | estimated |
| `escalation_at_full_loss` | 0.02 | estimated |
| `first_load_h` | section 2 | derived (10 recorded blackouts) |
| `start_h` | 0.25 | verified (Adibi 2004) |
| `start_success` | 0.7 hydropower, 0.5 gas | derived (Spain 2025), Adibi |
| `retry_h` | 1 | derived (Spain 2025) |
| `min_start_hours`, `unknown_storage_h`, `turbine_efficiency` | 4, 6, 0.9 | estimated |
| `border_delay_h` | 0.25 | verified |
| `import_ramp_factor` | 3.4 | derived (Italy 2003, South Australia 2016) |
| `line_factor`, `tie_h`, `sync_h` | 0.7, 1, 2 | estimated |
| `follower` | thermal 2.5 and 11 h, others table | thermal derived (Eastern Denmark and Italy 2003), others estimated |
| `pickup_share_per_h` | section 2 | derived (16 recorded blackouts) |
| `sewage_kept` (region) | 0.34, 0.19, 0.35 | derived (BML and Umweltbundesamt, reference year 2022) |
| `island_pickup_share_per_h` | 0.2 | derived (steps of 5 % of the generation, every 15 min in Portugal) |
| `neighbour_back_h` | 6 | derived (Spain to Portugal 2025) |
| `cold_load` | 0.5, 6 h, 2 h | estimated |
| `restored_share`, `horizon_h`, `report_share` | 0.99, 168, 0.05 | reporting and limits |
| `water_failure_curve` | table | derived (survey) |
| `water_refill_h` | 4 | estimated |

## 8. Levers

| Project | Acts on | Cost |
|---|---|---|
| `emergency_power` | `WaterLevers::emergency_power`: the people of the unit on the public supply, times the condition of the work | 25 EUR a person (estimate; one contract with 1,170 EUR/kVA) |
| `elevated_storage` | `WaterLevers::extra_tank_h`: tank over the mean demand of the unit, at most 48 h | 1,400 EUR/m3 (median of ten Austrian tanks, 490 to 7,100) |

Both are build tools of the water supply, shown when the game has outages. A state counts by its people, so a work in one unit helps the state by the share of that unit.

Not built: black-start equipment of a storage plant (changes little at country level), a reserve in the reservoirs, flood protection of substations, stronger ties.

## 9. Limits

- 110 kV lines are missing, so a state hangs only on its 220 and 380 kV ties.
- Load that returns is uniform: no priority for hospitals or waterworks, which real plans have.
- Collapses take place in at most one event a season; weather outages that overlap a collapse are computed on their own and capped at the total.
- A course that runs past the end of the season is cut in the daily series.
- Water that nobody pumped returns to the river without delay; lakes and reservoirs pass it on, and hydropower and the daily quality chain of the season, which ran before, do not see it. On the scale of a season it is too little to matter.
- Untreated nitrogen and phosphorus run downstream without loss, so the rise is an upper bound; oxygen, fish kills and bacteria are not followed beyond the reported rise of the oxygen demand.
- The pick-up rate of a recorded blackout holds whatever slowed it down (plants, lines, starts). Used as the bound of a state, with plants and lines modelled as well, it makes the model somewhat too slow (Italy).
- Flooded people stand for flooded stations; no station is placed on the map. The heat rule takes the largest river of a state for all its thermal plants.
- The outage model sees the balance of the season before the laws passed in the same turn, and the economy of the turn before.
- Economy and water are counted by season, so an outage of some hours is small there; the report carries the event.
- The load share and sector shares are those of 2025 for every year.
