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
| `replay.rs`, `testdata/` | Italy 2003, Spain and Portugal 2025 |
| `examples/outage_check.rs` | `fit`, `replay`, `portugal`, `frequency`, `cases`, `time` |
| `upstream-godot/examples/outage_weather_fit.rs`, `outage_seasons.rs` | fit of the weather losses; seasons of a game with their outages and pages |

| Table | Rows | Origin |
|---|---:|---|
| `regions/austria/blackstart_plants.csv` | 31 (18 named, 5 by class, 8 by rule; 3 without a capacity are not used) | operators, ministry, thesis; JRC plant table |
| `regions/austria/grid_ties.csv` | 23 (13 between states, 10 abroad) | PyPSA-Eur network from OpenStreetMap, **ODbL**, a file of its own |
| `regions/austria/outage_states.csv` | 9 | Statistik Austria, state energy balances 2025 |
| `regions/austria/outage_water.csv` | 9 | BML and Umweltbundesamt 2023 |
| `regions/common/outage_sectors.csv` | 25 sectors, all 64 products | Reichl et al.; CEPA for comparison |
| `regions/common/outage_services.csv` | 10 | TAB report 141 |

Validation only, in `sim/upstream-game/src/outage/testdata/` because `regions/` ships with a release and these two have no licence: `outage_statistics.csv` (21 years, E-Control)
and `outage_water_plants.csv` (survey of the works). No game code reads them. The commit that added the ties counts 22 rows; 23 is right.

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

The hours at the limit come from the hourly balance of the same season (`energy::balance_hours`).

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

1. **Voltage.** After the preparation (1.5 h) black-start plants try to start (hydropower 70 %, gas 50 % per attempt, one attempt an hour). A storage plant needs energy for 4 h at full power, `V H rho g eta / 3.6e9` MWh of
   its reservoir at the level of the season. Live borders bring voltage as well; a neighbour that went dark too does so after 6 h. A live state energises the next one after 1 h; islands that have run for 2 h are joined.
2. **Supply.** Black-start plants, imports (20 % of the capacity more per hour), and plants that needed voltage, with restart time and ramp by class. Storage runs down.
3. **Load.** `c` may rise by 8 percentage points per hour. In an island without the interconnected system all states together may add at most 20 % per hour of the generation that runs there. Load that returns after `t` hours draws `0.5 min(t / 6, 1)` more, decaying with 2 h.
4. **Flow.** A maximum flow over the ties inside each island (70 % of the thermal rating) feeds first the load that is on, then new load in four equal rounds. Without supply, load is shed again.

The unserved load of each hour is split into `Damage`, `Preparation`, `NoVoltage`, `PickUp`, `Island` and `Supply`; the parts add up.

## 3. Water

`loss(h) = u(h) (1 - r) (1 - e) F(h - s)`: `u` share of the load that is off, `r` people without restriction for 72 h (by state), `F` course of the failures in time (survey, 1 at 72 h), and the
levers `e` (share of the works at risk with new emergency power) and `s` (hours of added storage). Water returns 4 h after the electricity.
The survey assumed 20 % less demand and rests on self-assessment, so the result is optimistic.

**In the game** `WaterOutage::factor(state, day)`, 0 to 1, cuts the water delivered to the households of every unit of the state (`actions/outage.rs`), with the reason "no electricity". It
runs before anything counts the season, so shortage, approval, health and the explanations see it. The withdrawals and return flows of that day stay as they were.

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

- **Italy 2003**: 30 / 57 / 95 % of the load after 6.5 / 10 / 15 h against 50 / 70 / 99 %; 247 against 177 GWh. Too slow with the rate of 0.08.
- **Spain 2025**: 0.51 to 1.10 of the record at nine hours, within 10 % after the first.
- **Portugal 2025: fails.** 1,644 MW after 6 h, recorded are 120 MW; right only after 12 h. About half of the gap is that both black-start plants stood late after several failed starts, half that other plants stayed off
  in the islands. No parameter was tuned to it.
- **Austria**, nationwide: 99 % of the load after 14.2 h with live neighbours and 15.1 h with dark ones, inside the 10 to 24 h that APG states.
- **Reservoirs**: half full or at 1 % gives the same time; only empty ones count (15.9 h).
- **Weather outages** against the minutes of exceptional events, 2005 to 2023: fitted on the odd years, correlation 0.77 and 10.3 against 10.0 minutes a year on the even years. With the limits and the spread of the model
  8.7 minutes. Minutes by cause are not published. Thunderstorms (August 2022) are not in the daily weather and are underestimated.

## 7. Parameters

| Parameter | Value | Status |
|---|---|---|
| `external_rate_per_year` | 0.01 | estimated |
| `stress` (limit share, factors) | 0.95, 50, 500 | estimated |
| `spread_probability`, `neighbour_affected_probability` | 0.85, 0.3 | estimated |
| `weather.*` | table | estimated; in the game only the repair times count |
| `storm`, `wet_snow` | section 1 | derived (fit on the odd years) |
| `flood_depth_m`, `weather_spread`, `weather_share`, `heat` | 0.5; 0.5; 0.002 to 0.9; section 1 | estimated |
| `tank_most_h` | 48 | estimated |
| `escalation_at_full_loss` | 0.02 | estimated |
| `preparation_h`, `start_h` | 1.5, 0.25 | verified (Adibi 2004) |
| `start_success` | 0.7 hydropower, 0.5 gas | derived (Spain 2025), Adibi |
| `retry_h` | 1 | derived (Spain 2025) |
| `min_start_hours`, `unknown_storage_h`, `turbine_efficiency` | 4, 6, 0.9 | estimated |
| `border_delay_h` | 0.25 | verified |
| `import_ramp_share_per_h` | 0.2 | derived (Italy 2003) |
| `line_factor`, `tie_h`, `sync_h` | 0.7, 1, 2 | estimated |
| `follower` | table | estimated |
| `pickup_share_per_h` | 0.08 | estimated, open to the user's decision: Italy 2003 asks for 0.10 or more, Spain 2025 for 0.07 to 0.08 |
| `island_pickup_share_per_h` | 0.2 | derived (steps of 5 % of the generation, every 15 min in Portugal) |
| `neighbour_back_h` | 6 | derived (Spain to Portugal 2025) |
| `cold_load` | 0.5, 6 h, 2 h | estimated |
| `restored_share`, `horizon_h`, `report_share` | 0.99, 168, 0.05 | reporting and limits |
| `water_failure_curve` | table | derived (survey) |
| `water_refill_h` | 4 | estimated |

## 8. Levers

| Project | Acts on | Cost |
|---|---|---|
| `emergency_power` | `WaterLevers::emergency_power`: the people of the unit on the public supply, times the condition of the work | 25 EUR a person (estimate, no study found) |
| `elevated_storage` | `WaterLevers::extra_tank_h`: tank over the mean demand of the unit, at most 48 h | 4,000 EUR/m3 (Linz-Hitzing, 2022, one case) |

Both are build tools of the water supply, shown when the game has outages. A state counts by its people, so a work in one unit helps the state by the share of that unit.

Not built: black-start equipment of a storage plant (changes little at country level), a reserve in the reservoirs, flood protection of substations, stronger ties.

## 9. Limits

- 110 kV lines are missing, so a state hangs only on its 220 and 380 kV ties.
- Load that returns is uniform: no priority for hospitals or waterworks, which real plans have.
- Collapses take place in at most one event a season; weather outages that overlap a collapse are computed on their own and capped at the total.
- A course that runs past the end of the season is cut in the daily series.
- Water that an outage keeps from the households was still taken from its source.
- Flooded people stand for flooded stations; no station is placed on the map. The heat rule takes the largest river of a state for all its thermal plants.
- The outage model sees the balance of the season before the laws passed in the same turn, and the economy of the turn before.
- Economy and water are counted by season, so an outage of some hours is small there; the report carries the event.
- The load share and sector shares are those of 2025 for every year.
