# Large outages and black-start restoration

Code `sim/upstream-game/src/outage/`, evidence `docs/research/blackout.md`. **Off** (`enabled = false` in `regions/austria/outage.toml`) and **not wired into the turn**:
nothing in the game calls it yet, and the switch is read by no caller.

| File | Content |
|---|---|
| `params.rs` | `OutageParams` (common), `RegionOutage`, `Tables` |
| `trigger.rs` | weather outages, collapse of the grid |
| `restore.rs` | hourly restoration, `Restoration` |
| `consequence.rs` | water, sectors, cost; interfaces `EconomyOutage`, `WaterOutage` |
| `report.rs` | `EventReport`: what was affected and why |
| `season.rs` | `OutageModel::season`, `SeasonInput::from_balance` |
| `replay.rs`, `testdata/` | Italy 2003, Spain and Portugal 2025 |
| `examples/outage_check.rs` | `fit`, `replay`, `frequency`, `cases`, `time` |

| Table | Rows | Origin |
|---|---:|---|
| `regions/austria/blackstart_plants.csv` | 31 (18 named, 5 by class, 8 by rule; 3 without a capacity are not used) | operators, ministry, thesis; JRC plant table |
| `regions/austria/grid_ties.csv` | 23 (13 between states, 10 abroad) | PyPSA-Eur network from OpenStreetMap, **ODbL**, a file of its own |
| `regions/austria/outage_states.csv` | 9 | Statistik Austria, state energy balances 2025 |
| `regions/austria/outage_water.csv`, `outage_water_plants.csv` | 9, 5 | BML and Umweltbundesamt 2023 |
| `regions/austria/outage_statistics.csv` | 21 | E-Control, validation only |
| `regions/common/outage_sectors.csv` | 25 sectors, all 64 products | Reichl et al.; CEPA for comparison |
| `regions/common/outage_services.csv` | 10 | TAB report 141 |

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

Weather outages are Poisson events by state, season and kind. The share `x` of the state's load that is lost has the density `x^-2` between 1 % and 60 % (floods 40 %).
Broken supply returns in a straight line over twice the mean repair time. With probability `0.02 x` the event grows into a collapse. The caller can hand in its own events
(`SeasonInput::weather`) in place of the drawn ones; the triggers of `hazards.md` have no storm or wet snow on lines yet.

## 2. Restoration

Hour by hour, for the share `c` of a state's load that is switched on:

1. **Voltage.** After the preparation (1.5 h) black-start plants try to start (hydropower 70 %, gas 50 % per attempt, one attempt an hour). A storage plant needs energy for 4 h at full power, `V H rho g eta / 3.6e9` MWh of
   its reservoir at the level of the season. Live borders bring voltage as well. A live state energises the next one after 1 h; islands that have run for 2 h are joined.
2. **Supply.** Black-start plants, imports (20 % of the capacity more per hour), and plants that needed voltage, with restart time and ramp by class. Storage runs down.
3. **Load.** `c` may rise by 11 percentage points per hour. Load that returns after `t` hours draws `0.5 min(t / 6, 1)` more, decaying with 2 h.
4. **Flow.** A maximum flow over the ties inside each island (70 % of the thermal rating) feeds first the load that is on, then new load in four equal rounds. Without supply, load is shed again.

The unserved load of each hour is split into `Damage`, `Preparation`, `NoVoltage`, `PickUp` and `Supply`; the parts add up.

## 3. Water

`loss(h) = u(h) (1 - r) (1 - e) F(h - s)`: `u` share of the load that is off, `r` people without restriction for 72 h (by state), `F` course of the failures in time (survey, 1 at 72 h), and the
levers `e` (share of the works at risk with new emergency power) and `s` (hours of added storage). Water returns 4 h after the electricity.
The survey assumed 20 % less demand and rests on self-assessment, so the result is optimistic.

**Interface:** `WaterOutage::factor(state, day)`, 0 to 1, multiplies the deliverable public supply of every unit of the state (state of a unit: `units-energy.csv`).

## 4. Economy

A sector with ride-through `t`, restart time `g` and dependence `d` loses `d (sum of u(h) from h = t, plus g u(t))` hours of output. The cost of the energy `E` not supplied is
`E c1 D^b`, `b = ln(c48 / c1) / ln 48`, with the mean duration `D` and the published costs `c1`, `c48` of 1 h and 48 h.

**Interface for `game/economy-2`:** `EconomyOutage`

- `availability[state * days + day]`, `weekly(state)`: share of the load served, 13 weeks;
- `closed_cells(tables, states, products)`: share of the capacity lost over the season in the order `state * products + product`, which is the argument `closed` of `Baseline::season`
  in `economy2/shock.rs`. It holds the direct loss only; missing deliveries are the solver's part. Do **not** add `cost_meur` of the report to the solver's loss: both
  describe the same damage. The solver knows states by code: pass the codes of `outage_states.csv` (1 to 9).

A blackout of 12 h closes about 0.5 % of a 13-week season. The weekly steps of the solver cannot see hours, so the restart times in `outage_sectors.csv` carry the effect.

## 5. Report

`EventReport` holds the trigger with its cause, the outcome of every black-start plant (started, empty reservoir, failed, idle) and the states whose voltage goes back to it, per state the unserved
energy by reason, the origin and hour of the voltage and the hour of full supply, the sectors, the services that failed (with the reason in the table) and the
water supply: first hour with 5 % of the people affected, worst hour, share without reserve. Sums by state, by reason and by sector (with grid losses) equal the total (tested).
For the explanation system each of these is one page with parts that add up. No player text exists yet.

## 6. Checks

Numbers and method: validation entry of 2026-12-23. In short:

- **Italy 2003**: 45 / 73 / 97 % against 50 / 70 / 99 % of the load; 200 against 177 GWh. It bounds the pick-up rate from below, so it is not independent.
- **Spain 2025** (not used for any choice): within a factor of 1.8 (largest 1.72) at all nine recorded hours, always too fast after the first one.
- **Portugal 2025: fails.** The model serves 2,473 MW after 6 h, recorded are 120 MW; only after 12 h is it right (4,727 against 4,237 MW). Its two islands grew far more slowly and Spain's
  voltage arrived late. The model is therefore too fast wherever an area depends on few plants of its own.
- **Austria**, nationwide: 99 % of the load after 11 h, with live or dark neighbours, at the fast end of the 10 to 24 h that APG states and faster than the 20 to 30 h of a grid operator.
- **Reservoirs matter less than expected.** Half full or at 1 % gives the same time for the country, because the largest reservoirs hold enough even then and gas plants start too. Only empty reservoirs count: 16 h
  instead of 11 h. What holds the load back is the pick-up rate.

## 7. Parameters

| Parameter | Value | Status |
|---|---|---|
| `external_rate_per_year` | 0.01 | estimated |
| `stress` (limit share, factors) | 0.95, 50, 500 | estimated |
| `spread_probability`, `neighbour_affected_probability` | 0.85, 0.3 | estimated |
| `weather.*` | table | estimated (sum set to the statistics) |
| `escalation_at_full_loss` | 0.02 | estimated |
| `preparation_h`, `start_h` | 1.5, 0.25 | verified (Adibi 2004) |
| `start_success` | 0.7 hydropower, 0.5 gas | derived (Spain 2025), Adibi |
| `retry_h` | 1 | derived (Spain 2025) |
| `min_start_hours`, `unknown_storage_h`, `turbine_efficiency` | 4, 6, 0.9 | estimated |
| `border_delay_h` | 0.25 | verified |
| `import_ramp_share_per_h` | 0.2 | derived (Italy 2003) |
| `line_factor`, `tie_h`, `sync_h` | 0.7, 1, 2 | estimated |
| `follower` | table | estimated |
| `pickup_share_per_h` | 0.11 | estimated, at least 0.10 after Italy 2003 |
| `cold_load` | 0.5, 6 h, 2 h | estimated |
| `restored_share`, `horizon_h`, `report_share` | 0.99, 168, 0.05 | reporting and limits |
| `water_failure_curve` | table | derived (survey) |
| `water_refill_h` | 4 | estimated |

## 8. Levers (not built)

| Lever | Acts on | Cost found |
|---|---|---|
| Emergency power at waterworks | `WaterLevers::emergency_power` | none |
| Elevated storage | `WaterLevers::extra_tank_h` | Linz-Hitzing: 8 million EUR for 2,000 m3 (2022), one case |
| Black-start equipment of a storage plant | row in `blackstart_plants.csv` | none |
| Reserve in the reservoirs for restoration | `reservoir_level`; costs generation and competes with water supply | from the balance |
| Flood protection of substations | rate and size of `weather.flood` | none |
| Stronger ties | `grid_ties.csv` | not searched |

By the checks above, emergency power and tanks change what players see (water), while more black-start plants change little at country level.

## 9. Limits

- 110 kV lines are missing, so a state hangs only on its 220 and 380 kV ties.
- Load that returns is uniform: no priority for hospitals or waterworks, which real plans have.
- Collapses take place in at most one event a season; weather outages that overlap a collapse are computed on their own and capped at the total.
- A course that runs past the end of the season is cut in the daily series.
- The load share and sector shares are those of 2025 for every year.
