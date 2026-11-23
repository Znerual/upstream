# Water use and allocation (roadmap module 4)

Code: `sim/upstream-sim/src/water_use/` (`demand.rs`, `allocate.rs`). Pure functions, no state.
Units: m3/day for flows, mm for depths, persons, ha. Region-independent: every population,
per-capita value, crop area, capacity and permit is an input.

## Interface

Demand (`water_use::demand`), all returning the volume to deliver at the point of use plus its
consumptive fraction (consumed share; the rest returns as wastewater, drainage or cooling water):

| Sector | Type and call | Equation |
|---|---|---|
| Household | `Household::demand_m3_day(doy)` | persons * L/person/day * (1 + a cos(2 pi (d - d_peak)/365)) / 1000 |
| Industry | `Industry { demand_m3_day, consumptive_fraction }` | input |
| Energy | `Cooling::demand_m3_day()`, `consumptive_fraction()` | MWh/day * m3/MWh withdrawal; consumption factor / withdrawal factor |
| Agriculture | `Irrigated::demand(doy, et0_mm, pe_mm)` | net = max(0, Kc ET0 - Pe); gross = net / efficiency; m3 = gross * ha * 10 |
| Livestock | `livestock_demand_m3_day(&[Herd])` | head * L/head/day / 1000 |

Helpers: `CropStages::kc(day)` (FAO-56 piecewise-linear Kc curve), `kc_climate_adjusted` (FAO-56
eq. 62), `effective_precip_usda_monthly` (USDA-SCS formula as in CROPWAT, FAO Irrigation and Drainage Paper 46; not Paper 33).
ET0 comes from `pet.rs` (Penman-Monteith or Hargreaves).

Allocation (`water_use::allocate`):

```rust
let alloc: Allocation = allocate(&sources, &nodes, &law);
```

- `Source { kind, available_m3d, capacity_m3d, reserved_m3d, mean_flow_m3d }`, kinds `River{reach}`,
  `Aquifer{cell}`, `Spring`, `Reservoir`, `Transfer`, `Desalination`, `Reuse`.
- `Node { demands: Vec<NodeDemand>, links: Vec<Link> (preference order, each with a pipe/pump
  limit), treatment_capacity_m3d, treatment_loss_fraction, network_loss_fraction, return_reach,
  return_cell, agri_aquifer_share, leak_aquifer_share }`.
- `NodeDemand { sector, demand_m3d, consumptive_fraction, public, permit_m3d, seniority }`.
- `Law { model: Proportional | SectorPriority(order) | Seniority, enforce_permits, env_flow:
  Off | Fixed(m3d) | FractionOfMean(f) }`.
- `Allocation { claims: Vec<ClaimResult>, source_withdrawal_m3d, return_flows, consumed_m3d,
  lost_m3d }` with helpers `river_withdrawal_m3d(n_reaches)`, `pumping_m3s(n_cells)`,
  `return_to_reaches_m3d`, `return_to_cells_m3d`, `shortage_by_sector`, `balance_residual_m3d`.
- `ClaimResult { requested, delivered, shortage, withdrawals, reasons }`; `explain()` gives the
  one-line "why" text. `ShortageReason`: `PermitCap`, `NoSupply`, `SourceDry`,
  `EnvironmentalFlow`, `SourceCapacity`, `SourceShared`, `OutrankedAtSource`, `LinkCapacity`,
  `TreatmentCapacity`. Every shortage has at least one reason (tested).

Rules. Proportional: claims on a scarce source are cut by one factor. SectorPriority: sectors
served in the law's order (unlisted ones last), pro rata inside a sector. Seniority: smaller rank
first, ties pro rata (prior appropriation). Permits cap each claim before ranking. Environmental
flow reduces the usable water of river sources (Tennant 1976: 10 % of mean flow minimum, 30 %
good). Within a ranking group the water is shared by progressive filling (all claims on an
oversubscribed source, pipe or plant are scaled equally, leftovers go to the next link).

Losses. A public claim withdraws delivery / ((1 - treatment loss)(1 - network loss)). Network loss
is physical leakage (the physical part of non-revenue water); leakage goes to the aquifer cell by
`leak_aquifer_share`, the remainder is lost. Plant residuals return to the river. Treatment
capacity limits plant inflow. Balance per call: withdrawals = consumed + returned + lost.

## Daily coupling in basin.rs (proposal, not implemented)

Order inside `Basin::step`, per day:

1. Demand: build `NodeDemand`s from the sector inputs, day of year, the unit's ET0 and rain
   (`pe_mm` = `effective_precip_usda_monthly` of a trailing 30-day sum divided by 30, or a fixed
   fraction; the land column already gives rain per day).
2. Availability per source: river = reach storage (m3) + yesterday's inflow (m3/day) as the
   amount a day's intake can reach; aquifer = drawable storage `sy * area * (h - bottom)`
   times a daily pumpable fraction, limited by the well capacity; spring = karst spring flow of
   the day (`day.spring_mm` * area); reservoir = releasable storage.
3. `allocate(...)`. The simulation loop owns the sources and nodes vectors; they are rebuilt
   each day or updated in place (capacities change only when the player builds).
4. Withdrawals from reaches (`river_withdrawal_m3d`) are taken before routing. `RiverNetwork`
   needs a `withdraw(reach, m3d) -> taken` that draws on reach storage (m3); without it the
   withdrawal can only reduce the day's local runoff, `mm = m3 / (area_km2 * 1000)`. A small
   change in `river.rs` is therefore requested (not made here).
5. Pumping: pass `alloc.pumping_m3s(n_cells)` instead of the zero vector at the `aquifer.step`
   call; `Aquifer::step` already reduces pumping where a cell would run dry. Feed the actual
   pumped volume (`StepBalance.pumping`) back as the reported withdrawal next day.
6. Return flows: `return_to_reaches_m3d` adds to the reach runoff (`mm = m3 / (area_km2 *
   1000)`) of the same day or next day (next day avoids a loop with step 4); `return_to_cells_m3d`
   adds to the aquifer cell's recharge (`mm = m3 / area_m2 * 1000`). Ordering upstream-first
   means a city's effluent reaches the downstream reach the same day through the routing.
7. Expose `alloc.claims` (delivered, shortage, reasons) in `BasinDay` for the "why" panel and
   for the society module (approval, health from unserved demand).

Interpreting a source as a shared river: allocation treats sources as independent stocks. A
reach's availability should already include upstream flow after upstream withdrawals. In a prior
appropriation system a senior downstream right can "call" on junior upstream users; that needs a
two-pass scheme (pass 1 on natural flows to find the call, pass 2 with reduced upstream
availability) or a river-aware extension of `Source`. See open questions.

## Typical values and verification status

Nothing below is a game constant; the game takes values from region data.

| Value | Source | Status |
|---|---|---|
| Kc_mid climate adjustment, example Kc_mid 1.20 -> 1.22 (u2 1.1 m/s, RHmin 30 %, h 0.75 m) | FAO-56 ch. 6, eq. 62 | verified against the FAO text (unit test) |
| Effective precipitation Pe = P(125 - 0.2P)/125, P <= 250 mm/month; 125 + 0.1P above | USDA-SCS method as implemented in CROPWAT (Smith 1992, FAO Irrig. Drain. Paper 46) | formula confirmed in several secondary sources; primary FAO page not retrievable, **still flagged**. The earlier attribution to FAO Paper 33 was wrong (Paper 33 is "Yield response to water"; the SCS method in Paper 25, Dastane 1974, is a table that depends on consumptive use) |
| Domestic service levels: no access below 5, basic average unlikely to exceed 20, intermediate (one tap on plot) about 50, optimal (multiple taps) 100 and above up to 300 L/person/day; 7.5 L/person/day for consumption | Howard and Bartram 2003, WHO/SDE/WSH/03.02, tables S1 and 6, section 3 | verified in the report text. "Basic" is an upper bound for the average, not a typical use |
| Livestock drinking water: sheep 4 to 10, dairy cow in milk 68 to 155, poultry 0.09 to 0.22 L/head/day | extension services (DAERA NI, Warwick compilation), not FAO | verified on the pages, ranges wide; no FAO primary table retrieved, inputs only |
| Cooling water medians in US gal/MWh (withdrawal / consumption): nuclear tower 1101 / 672, once-through 44 350 / 269, pond 7050 / 610; coal generic tower 1005 / 687, once-through 36 350 / 250; gas combined cycle tower 255 / 205, once-through 11 380 / 100 | Macknick et al. 2012, ERL 7, 045802, tables 2 and 3 (table 1 is renewables) | verified in the paper; `Cooling::from_us_gal_per_mwh` and a test use them. The earlier NETL-slide numbers 269 and 672 were the consumption medians of table 2, not withdrawals |
| Sector split, 0.5 degree monthly withdrawal; consumption from consumptive water use efficiency of Floerke et al. 2013 and USGS | Huang et al. 2018, HESS 22, 2117-2133 (the paper covers withdrawals; consumption is in the Zenodo record 10.5281/zenodo.1209296, CC BY 4.0) | verified from the paper and the Zenodo record; the paper holds no sectoral coefficient table, the code fixes none |
| Environmental flow 10 % (minimum instantaneous flow for short-term survival habitat) and 30 % (base flow for good survival habitat) of average flow | Tennant 1975 report / 1976 Fisheries 1(4), text under figs. 4 and 5 and table 3 | verified in the 1975 report text. Table 3 grades base flows: poor 10/10 %, fair 10/30 %, good 20/40 %, excellent 30/50 %, outstanding 40/60 % (Oct-Mar / Apr-Sep), optimum 60-100 % |
| Non-revenue water 346 million m3/day | docs/research/quality.md | unverified there, not touched here |

## Tests

`cargo test water_use`: FAO-56 Kc example, Kc curve, irrigation volume (1 mm on 1 ha = 10 m3),
USDA continuity, seasonal factor, cooling and livestock; allocation: proportional, sector
priority (both orders), seniority with ties, permit cap, environmental flow, source fallback,
link and treatment capacity, distribution loss and return flows, agricultural return split,
shortage reasons; 60 pseudo-random scenarios times 3 models checking delivered + shortage =
demand, withdrawals within availability minus reserve and capacity, water balance, determinism,
and that every shortage has a reason.

## Open questions

1. River-aware allocation (call on upstream users, downstream seniority) as a second pass or a
   network field in `Source`.
2. Daily versus seasonal granularity of permits (m3/day cap or season volume with carry-over).
3. Water markets and tariffs (demand response to price) belong to the society module; the
   per-capita demand is currently exogenous.
4. Desalination and reuse are plain sources; their cost, energy and stranded-asset risk are not modelled.
5. Reservoir operating rules (module 3) decide `available_m3d` and `reserved_m3d` of reservoirs.
6. Dual crop coefficient, soil water storage and rice paddies are not modelled; the daily ETc - Pe
   balance overstates irrigation when soil storage could buffer rain.
