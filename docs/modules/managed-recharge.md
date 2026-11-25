# Managed aquifer recharge: infiltration basins, injection wells, bank filtration

Roadmap item 20 (`docs/design.md`, section 9). Code: `sim/upstream-sim/src/managed_recharge.rs` (works, clogging, the
parameter table), the coupling in `basin.rs` (`Basin::managed_recharge`, `BasinDay::managed_recharge`) and
`quality/coupling.rs` (`GroundwaterQuality::inject`); game `sim/upstream-godot/src/actions/recharge.rs` (build action
`Action::Recharge`, quote, `sync_recharge`, season history), `recharge_view.rs` (inspector rows), `views.gd
recharge_chart`, the tools in `frontend/scripts/actions.gd`. Tables: `regions/common/managed_recharge.toml`,
`regions/common/projects.toml` (`infiltration_basin`, `injection_well`, `bank_filtration`). Validation:
`docs/validation/` (entry "Tap-water nitrate, peat emissions in the climate and managed aquifer recharge"). Units: m3 per
day, mg/L, days.

## 1. The works

Each work sits in a unit; it takes water from the unit's reach and puts it into the unit's aquifer cell.

- **Infiltration basins** (capacity `C`, m3/day of infiltration when clean). On a day they take `min(C f, Q - k Q_mean)`:
  the surplus of yesterday's outflow `Q` of the reach over `k = 1` times its mean flow. A settling pond removes 80 % of
  the suspended sediment first (estimate; Bouwer 2002: desilting).
- **Injection wells** (capacity `C`, m3/day when redeveloped) take treated wastewater, at most the effluent of the
  unit's plants (0.2 m3 per person served and day) and half the reach's flow. The water carries 10 mg/L nitrate-N (the
  limit of Directive 91/271/EEC, Annex I, table 2, for large plants in sensitive areas) and 600 mg/L dissolved solids.
- **Bank filtration** (capacity `C`, m3/day of wells) raises the well capacity of the unit like production wells; of
  the pumping of these wells (their part of the cell's wells times the cell's pumping of the day's allocation) the share
  `s / (1 + m_b)` seeps from the river through the riverbed into the cell (`s = 0.6`: Berlin Wannsee 61 to 97 %,
  Duesseldorf more than 90 %, Goettwitz 13 %; Grischek et al. 2010).

## 2. Water and mass

The works' takes join the withdrawals of the reach and get their share of what the reach could supply
(`RiverDay::withdrawn_m3` over the requested). The water waits one day (`RechargeLayer::pending_m3`, counted in
`Basin::storage_mm` like the return flows of the water use, and as a decided return in `BasinDay::returns_decided_m3`)
and enters the cell as recharge (mm over the unit). The water balance stays closed (tests
`managed_recharge_moves_river_water_and_nitrate_into_the_aquifer` and `basins_and_bank_wells_fill_the_aquifer_and_keep_
the_water_balance`). The nitrate-N and dissolved solids of the take (river water at the reach's concentration, effluent
at the table's) enter the cell's mixed box with the water (`GroundwaterQuality::inject`). The supply deficit of the day
excludes the works' requests.

## 3. Clogging

- **Basins**: a clogging layer adds a resistance in series with the soil (Darcy through the layer, Bouwer 2002, eq. 7),
  so the infiltration is `f = 1 / (1 + m)`; `m` grows on every flooded day by `(SSC (1 - r) / 10 mg/L) / 14` (at least
  2 mg/L: algae and dust). When `f` has halved, the basins are dried and cleaned for 14 days and start clean (Bouwer's
  example: 1 m/day falling to 0.5 m/day in 2 weeks of flooding, 2 weeks of drying, 0.37 m/day over the cycle; test
  `basins_take_the_surplus_and_follow_bouwers_cycle`: 0.356 of the clean capacity over the cycle against Bouwer's 0.37).
- **Injection wells**: `f = 1 / (1 + t / 180 days)`, `t` the days since the wells were redeveloped (every April);
  0.55 over a year (estimate; Bouwer gives no rate).
- **Riverbed at bank wells**: `m_b` grows on pumping days by `min(SSC / 10 mg/L, 5) / 365` and is scoured to zero by a
  flow of three times the mean (estimates).

## 4. Costs

From Ross and Hasnain 2018 (Sustainable Water Resources Management 4, 179-190, table 6, 2016 USD, 1.0541 USD/EUR) and
Ross 2025 (IAH, Economics of MAR): infiltration basins with natural water 0.77 USD capital and 0.13 USD O&M per m3
recharged a year, at Bouwer's loading 100 EUR per m3/day of clean capacity and 16.7 EUR a year; recharge wells with
recycled water 8.07 and 0.53 USD, at the injection factor 1,500 EUR per m3/day and 100 EUR a year; bank filtration
0.11 USD/m3 levelised, split like the wells with natural water: 280 EUR per m3/day and 16 EUR a year. Service life 30
years (the paper's assumption). No approval effects.

## 5. In the game

- Build tools **Recharge basin**, **Injection well**, **Bank filtration** (Build menu; shown where the region has an
  aquifer model). The quote refuses units without aquifer or of more than 80 % karst, basins and bank wells above a fifth
  of the reach's mean flow, injection above the effluent of the unit's plants; it states the basin area at 1 m/day, the
  threshold and the yearly water of a year of surplus.
- Groundwater view, inspector: rows per kind (capacity, clogging or drying now, the bank filtrate share, the water put
  underground so far) and the chart "Managed recharge" (thousand m3 per season, one line per kind).
- Previews include the works (`sync_recharge` in `Campaign::scenario`).

## 6. Effect on the packages

Works ordered at the start of 1990 in the six non-karst units with the most baseline wells, measured 1991-2019
(`actions::recharge_tests::measure_managed_recharge_on_the_packages`, ignored):

| Ybbs at Greimpersdorf | Recharged, Mm3/yr | Head of the cells, m | Outlet low flow, m3/s | Shortage, thousand m3/yr | Drought shortage 2003, 2015, 2018 |
|---|---|---|---|---|---|
| baseline | 0 | 271.92 | 8.17 | 444.6 | 2,244 |
| basins of 5 % of the mean flow (6.8 m3/s, 59 MEUR) | 25.7 | 274.64 (+2.7) | 8.77 (+7 %) | 444.6 | 2,244 |
| bank wells of half the baseline wells | 0.5 bank filtrate | 271.95 | 8.16 | 362.7 (-18 %) | 1,859 (-17 %) |
| both | 26.2 | 274.67 | 8.77 | 362.7 | 1,859 |

The basins raise the heads and the low flows but not the supply: the shortage of the package is a matter of well and
intake capacity, not of a falling aquifer. Bank wells add capacity with river water. The karst springs do not change
(the works fill the porous cells). The Ybbs above Opponitz is karst throughout: the tools refuse every unit there.

## 7. Limits and open points

- One aquifer cell per unit: the basins raise the head of the whole unit, not a mound under the basins.
- Injected effluent is taken from the reach (its water balance); the plants' load to the river is not lowered by it.
- No pathogens are carried into the aquifer (the aquifer sources keep their baseline); no recovery limit on banked water.
- The clogging constants of injection wells and riverbeds are estimates; the levelised cost of the basins on the
  Ybbs (about 0.56 EUR/m3) is above the paper's 0.19 USD because the river has a surplus on only part of the days.
