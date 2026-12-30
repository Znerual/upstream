# Water use and allocation (roadmap module 4)

Code: `sim/upstream-sim/src/water_use/` (`demand.rs`, `allocate.rs`, `river_call.rs`, `crop.rs`,
`irrigation.rs`). Mostly pure functions; the crop fields of `irrigation.rs` keep soil water state.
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
| Agriculture (simple) | `Irrigated::demand(doy, et0_mm, pe_mm)` | net = max(0, Kc ET0 - Pe); gross = net / efficiency; m3 = gross * ha * 10 |
| Agriculture (crop model) | `irrigation::IrrigationSystem` | daily root-zone water balance per crop (see "Crop water model" below) |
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
  return_cell, agri_aquifer_share, leak_aquifer_share, governed }`. `governed` (default true) is
  false for a unit abroad that the player does not govern: the law does not apply to its claims
  (below).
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

## Connection to public supply by owner (`upstream-cli demand`)

The demand tables split each unit's population into the connected part (public supply) and the self-supplied part
(household wells) with the connection rate of the year, linear between the nodes of the water-use table. A country
package holds units abroad (`docs/modules/country.md`, 1.5), and their neighbours had their own connection history:
Bavaria was at 89 % in 1969 when Austria was at about 65 %. So `upstream-cli demand` reads `owners.csv` of the units
folder (`unit,owner,neighbour`, written for country models) and gives a unit whose owner has a series
`supply.connection_rate_by_owner.<owner>` (ISO 3166 alpha-3) that series; own units, owners without a series and
catchments without `owners.csv` keep `supply.connection_rate` (`demand_cmd.rs`, `connection_rates`). The per-capita
use, losses and sector ratios stay those of the region for every unit.

Series of `regions/austria/water_use.toml` (sources in its header; `docs/research/foreign-population.md`):

| Owner | 1951 | 1961 or 1960 | 1969 to 1980 | 1990 to 2002 | Last value | Status |
|---|---|---|---|---|---|---|
| Austria (`supply.connection_rate`) | 0.35 | | 0.65 (1971) | 0.86 (1991) | 0.93 (2023) | before 2018 estimated |
| Germany (Bavaria) | 0.74 | 0.84 (1961) | 0.893 (1969), 0.959 (1979) | 0.979 (1991), 0.986 (2001) | 0.9946 (2022, Germany) | 1951 and 1961 estimated; 1969 Statistisches Jahrbuch 1972, 1979-2013 LfU Merkblatt 1.1/1 Tab. 12, 2022 Eurostat |
| Czechia | 0.40 | 0.55 (1960) | 0.74 (1980) | 0.83 (1990), 0.871 (2000) | 0.951 (2024) | 1951, 1960 and 1990 estimated; 1980 Krizz 1984, from 2000 Eurostat |
| Slovakia | 0.20 | 0.28 (1960) | 0.627 (1980) | 0.839 (2002) | 0.907 (2024) | 1951 and 1960 estimated; 1980 Krizz 1984, from 2002 Eurostat |
| Hungary | 0.25 | | | 0.90 (1995), 0.999 (2000) | 1.0 (2007) | 1951 estimated; Eurostat |
| Switzerland | 0.75 | | | | 0.992 (2012) | 1951 estimated; Eurostat |
| Italy, Slovenia, Liechtenstein | Austria's | | | | | no figure found |

The national (or Land) figure applies to every unit of the owner; rural uplands abroad are likely below it, as the
Austrian Alpine municipalities are likely below Austria's national rate. Test: `units_abroad_take_the_connection_rate_of_their_owner`
(own units, unknown and missing owners keep the region's rate; the owner's series at verified nodes),
`owners_are_read_by_unit`.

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

Interpreting a source as a shared river: allocation treats sources as independent stocks unless the
law is `Model::Seniority` and the water system is river-aware; then the river sources are linked
along the reach graph (next section).

## River-aware prior appropriation (`river_call.rs`)

`allocate::allocate` treats river sources as independent stocks. `river_call::allocate_on_river(
sources, nodes, law, &RiverGraph)` runs the same allocation with the reach graph under
`Model::Seniority`; other models pass through unchanged (tested equal to `allocate`).

Method: a priority sweep (StateMod and WEAP use the same rule). Rights are served in order of
seniority. With `F_p` the natural flow at reach `p` (the `available_m3d` of its river sources),
`R_p` reserve plus environmental flow, `D_q` the water already diverted at reach `q`, the slack of
reach `p` is `F_p - R_p - sum of D_q over q upstream of or equal to p`; a diversion at reach `r` is
limited by the minimum slack on the path from `r` to the outlet. Where that minimum lies below
`r`, the junior right is curtailed by a call from that reach: a senior downstream right is
served first and the junior upstream user gets only what may pass. This is equivalent to the
two-pass form (first pass on natural flow to find the calls, second pass with the curtailed
upstream withdrawals) and needs one pass. Intakes at one reach share one pool; each keeps its own
capacity. Equal seniority shares by progressive filling as before; where equally senior users
compete for one downstream constraint, the lower claim index goes first.

Ungoverned nodes (units abroad in a country package, `docs/modules/society.md`, "Rules stop at
the border"): no permit cap, no environmental flow at sources only they draw on, one pro-rata
group of their own before the ranked groups (under Proportional one group with all claims). The
call acts only between governed reaches: a governed right is limited by the slack of its own reach
and of the governed reaches downstream, so a call passes through a stretch abroad; an ungoverned
user is limited by its own reach only and never called, but its diversions lower the slack
downstream. Without ungoverned nodes the results are unchanged.

Interface: `RiverGraph::new(downstream)`, `RiverGraph::accumulate_upstream`, `allocate_on_river`
returns `RiverAllocation { allocation, calls }` with `RiverCall { source, reach, caller_reach,
withheld_m3d }` for every curtailed source that still had unmet demand. A curtailed claim carries
`ShortageReason::OutrankedAtSource` (no new enum variant: the game crate matches the enum
exhaustively).

Basin coupling (`basin.rs`, `WaterSystem::river_aware`, default true, effective only under
`Model::Seniority`): the natural flow of a reach is yesterday's routed outflow plus yesterday's
river intakes at and above the reach; the day's calls are in `BasinDay::river_calls`. Reservoir
sources and aquifers stay independent. Tests: textbook senior-downstream and junior-downstream
cases, a senior served from local inflow (no call), environmental flow, tributaries by
seniority, a shared reach pool, a comparison with an independent chain sweep on 200 random rivers
(also checking flow conservation and the flow minimum at every intake), pass-through of the
other models, and a basin water balance with and without the sweep.

Run time: a withdrawal changes the limit of every source on its river, so the limit of a source is computed where it is
read. Until 2026-12-17 every withdrawal renewed all limits, and a season on the 10 km map of Austria under this law took 16 times as
long (21 years with the law from 1974: 1,484 s, now 94 s, same results).

Demo (`upstream-cli irrigation call-demo`, Ybbs at Greimpersdorf, results in `docs/validation.md`):
two rights holders, an artificial drought, three laws.

## Crop water model (`crop.rs`, `irrigation.rs`)

`crop::Field` is one crop on one field per unit area; `irrigation::IrrigationSystem` runs all fields
of all units. Equations (FAO-56 = Allen et al. 1998, FAO Irrigation and Drainage Paper 56): Kc curve
with four stages (ch. 6, fig. 34); dual coefficient `Kc = Kcb + Ke` with `Ke = Kr (Kcmax - Kcb)`
limited by `few Kcmax`, topsoil evaporation balance with TEW and REW (ch. 7, eq. 71-78); root zone
`TAW`, `RAW = p TAW`, `Ks = (TAW - Dr) / ((1 - p) TAW)`, `ETc,act = (Ks Kcb + Ke) ET0`, `Dr,i = Dr,i-1 -
(P - RO) - I + ETc + DP` (ch. 8, eq. 82-85, 88); yield `1 - Ya/Ym = Ky (1 - ETa/ETm)` over the season
(FAO Paper 33, restated in FAO Paper 66 ch. 2). Single-coefficient mode (`Ks Kc ET0`) is selectable.

Scheduling: irrigate when the depletion at the start of the day reaches `trigger_fraction_of_raw`
times RAW and refill to field capacity (at most `max_net_mm_day`, at most `season_limit_mm` per
season, none in the late stage); gross demand is net divided by the method's application efficiency;
irrigation applied in the morning counts for Ks. The caller applies the delivered fraction (from the
allocation) with `IrrigationSystem::step`, so a shortage lowers `ETa/ETm` and the yield. In Austria `max_net_mm_day` is 7.5 mm,
10 mm at the well with sprinklers, the capacity of the farm wells. Without a daily depth a field asks for the whole refill each time it
passes the trigger, and the sum of the requests exceeds the need several times (`docs/research/irrigation-record.md`).

**Irrigated area.** The class shares hold inside an irrigation district. In the country package each district of
`regions/austria/irrigation_districts.csv` has one factor on them, such that its land with irrigation equipment is the one of the surveys (`equipped_ha`)
(`pipeline/irrigation_districts.py`, package file `landscape/irrigation/unit_scale.csv`). Inside a district the land is weighted by the water that the
groundwater body below it gives for irrigation (`irrigation_bodies.csv`, m3 a year over the body's irrigable crops) plus `[place] floor_mm` for water
from rivers; the floor over the sum is the share of the land without wells (`well_share`). Units without a row and the catchment
packages take `default_unit_scale`. `[[history]]` of `irrigation.toml` gives the share of this area in each year (Austria: 8 % up to 1960, all
from 1995); `Landscape::set_field_levers` applies it every season, together with the irrigation programme, and gives the rest to the rainfed fields.

**Start and depth by crop.** `[crop_rule.<crop>]` overrides `[rule]`: `start_at_usable_capacity` is the share of the usable water left in the root zone when
irrigation starts (trigger = `(1 - x) / p` of RAW), `season_limit_mm` the depth of a season. Austria starts at 30 % for field crops and 45 % for vegetables and
potatoes, the reduced irrigation of LBEG (2018). Vegetables for processing (peas, spinach, beans) are a crop of their own, `green_peas`, with a short season and 50 mm at the well.

**Passes.** `pass_mm` (at the well, in `[rule]` and `[crop_rule.*]`) is the depth of one pass of the equipment, 16 to 40 mm by crop in Austria (BMLFUW 2011). A started pass runs at the pace of `max_net_mm_day` until it is
applied, and the next one waits for the trigger again (`Field::pass_left_mm`). Without it a field asks for water on every day at the trigger, which keeps the whole surface wet and raises its evaporation.

**Area of the year.** `[[soil_class]]` (share, `theta_fc`, `theta_wp`) splits the irrigated land of every (unit, crop, method) by soil; the rainfed fields keep `[soil]`. A field on deep soil does not reach the trigger in a wet
year and stays dry, so the irrigated area follows the weather: `IrrigationSystem::watered_area_ha` counts the fields that got water. Austria has three equal soils of 120, 160 and 200 mm of usable water per metre.

**Different farms.** `[rule] start_lowest_usable_capacity` spreads the start of the farms: two groups on every soil, from the start of the crop down to this share of the usable water, one from the early and one from the late half. A farm below 0
never irrigates its equipped land. Austria has -0.06, fitted to the mean irrigated area of 2013 and 2016. Vegetables, peas and potatoes, crops of contracts, keep one start (`[crop_rule.*] fixed_start`).

**Winter.** With `[model] winter_carry_over` the irrigated fields lie bare between two seasons and lose water as FAO-56 chapter 11 has it (`Field::carry_over`). What the winter does not refill lies in the deep layers and meets the roots as
they grow down; percolation refills it first. The rainfed fields still start full.

**Small supplies** (`small_supply.rs`, `[supply.small]`). The people on house wells and springs of hamlets do not draw on the works of the town. Each unit has one shallow linear store fed by the recharge of its soils, with a half-life by
rock (90 days, 185 in crystalline rock and gravels; the 13 to 33 days of whole small catchments gave no usable fit). It is an index of the yield and holds no water of the balance. The supplies are built for the usual lowest yield of a year (`supply/small_reference.csv`, median of 1971 to 1997 from the campaign of `export_well_limits`) plus a
reserve that is exponentially distributed over them; the mean reserve (12.5 times the usual lowest yield) is fitted to one survey, Upper Austria in 2018, and is an effective number. At a lower yield a part of them runs short (`small_supply::shortage`). The water comes from the aquifer cell of the unit, before the town and the farms.
`regions/austria/small_supplies.csv` gives the share of people by area about 2018; it moves with the connection rate of the demand table. Links tell the two kinds of households apart by the bit `OWN_SUPPLY`.

**Own wells.** In the game the irrigation is claim 3 of a unit. It is no claim on the public network, so it bears no pipe loss. The farms have wells of their own:
a second source on the unit's aquifer cell, open to agriculture only (`Node::link_sectors`), sized for `farm_wells_mm_day` over the land with wells. Towns cannot use these pumps, and
fields cannot use the town's wells, springs and supply lines. Both draw on one cell, so they compete through its level; where the cell cannot give both what they ask on a day, `shared_cell.rs` splits it in proportion
or by the rank of the law. Land without wells takes from the river, whose intake is raised by the farms' pumps. The farms of a unit plan with the volume of the year
that their permits grant (`[model] permit_mm_year`, 133 mm in Austria) and stop asking when it is drawn. A pumping quota cuts this volume; the need beyond it then counts as unserved.

**Town wells.** Wells, spring catchment and river intake of a town are sized at 1.2, 1.2 and 0.1 times the demand of its unit (`regions/common/actions.toml`), and the river is the last link. The river therefore serves only where the groundwater
gives out, as in Austria, where the public supply is practically all groundwater and spring water. Up to 2026-12-28 the wells had 0.8 and the river 0.5: towns without springs took river water every day, and its low nitrate thinned their
wells for nothing. What is still taken from a river or a reservoir pays its treatment train in the budget line "Municipal waterworks" (`docs/modules/society.md`).

**Limits by the groundwater level** (`level_rule.rs`, `[restriction]`): a unit enters the restrictive phase when its head falls below the limit level and leaves it above the middle between
limit and warning level. Cereals, sunflower and vines without drip lines lose their water until the end of the calendar year, afterwards everything but drip lines. The rule acts from 1998 in the units of the district Neusiedl
am See (`level_rule` of `unit_scale.csv`) and, with the law `well_level_rule`, for the enforced share of the farms in every unit of the country. The levels are the lowest monthly mean and the lowest tenth of the months
of a passive campaign from 1970 to 1997 (`export_well_limits`, package file `level_limits.csv`): the model's own levels, because no gauge stands for a unit.

*Sub-regions* (`level_rule::Zone`). Where the region names the sub-regions of the authority (`irrigation_zones.csv`), each closes and opens on its own, and a unit loses the share of its irrigated land that lies in closed ones. Austria has the 18
sub-regions of the Seewinkel (two with the same wells count as one). A cell belongs to the nearest centre (`level_zones.csv`). The limit of a sub-region lies as many standard deviations below the mean of 1970 to 1997 as at its observation wells: the
lowest month at the middle one of three, because the authority closes when two of three are below (`pipeline/irrigation_zones.py`). This rule is stricter than the authority, whose limits are not published: on the wells themselves it closes 70 % of the area in the third quarter
of 2022, the authority 18 %. A law of the player uses the same zones. The irrigated land of the sub-regions follows their permitted land (`permitted_ha`, 23,613 ha in 2020).

**Bound of the programme.** `[model] irrigable_ha` (155,084 ha in Austria) caps `irrigation_max_expansion` of `food.toml` at the load, for the area and the cost.

**Old saves** keep the fields they were saved with (areas, soil, start and depth of irrigation, no passes, no winter, no limits by level or one per unit), their people on the works of the town (no small supplies), the groundwater without a reduced part, the size of the town's works (`WaterModel::intake_factors`), and permits that count
only under a quota. Their farms get wells of their own at the next season; the town keeps its own part.

Coupling (the caller owns the loop, as for the other demands): before `Basin::step`, call
`demand_m3d(doy)` and put each unit's value into its agriculture `NodeDemand` (`node_demand`
builds one; consumptive fraction = area-weighted efficiency, the rest returns through the node's
agricultural return share); after the step, compute `delivered / requested` per unit from
`BasinDay::allocation` and pass it to `step(doy, et0, rain, delivered_fraction)` together with the
unit's PET and precipitation. `take_harvests()` returns finished seasons (unit, crop, irrigated or
rainfed, area, relative yield `Ya/Ym`, ETc and irrigation) for the society crate.

Inputs per region: crop parameters (`regions/common/crops.toml`, generic FAO values), the region
table (`regions/<country>/irrigation.toml`: `[soil]`, `[method.*]` efficiency and wetted fraction,
`[rule]`, `[model]`, `[crop.*]` calendar overrides, `[[class]]` land-use class to crop, method and
irrigated share) and the class areas per unit (`unit_class_area_ha` from a class raster on the unit
label grid). A field group exists per (unit, crop, method) for the irrigated part and one for the
rainfed remainder (yield loss only).

Data for Austria: INVEKOS Schlaege (parcel polygons with crop use SNAR_BEZEICHNUNG, Agrarmarkt
Austria, open government data, CC BY 4.0 per the INSPIRE metadata; attribution "Datenquelle:
Agrarmarkt Austria"), downloaded for the catchment's bounding box from the OGC API Features
service (`pipeline/invekos_download.py`), rasterised on the unit grid (`rasterize_crops.py`).
INVEKOS does not flag irrigation; the irrigated share inside a district comes from the table (estimates, tuned on
the Marchfeld totals of the AREAL report), the area of the districts from the BMLFUW study of 2011 (65,338 ha).

Run: `upstream-cli irrigation units <units_dir> <forcing_dir> <discharge.csv> <lat> --crops ...
--table ... --crop-raster ...` (pipeline step `irrigation` of `build_region.py` does all), and
`irrigation point <forcing.csv> <lat> --areas CSV` for one district (validation).

## How to add a region (irrigation and river calls)

1. Add the land-use source to `regions/<country>/region.toml` (`sources.crops = "<name>"`) and an
   `[irrigation_settings]` table (crop table, region table, parcel year, run years); add the
   source's download and rasterisation functions to the `irrigation` step in
   `pipeline/build_region.py` (a new branch beside `invekos`), producing a class raster
   (`crops.bin` and `crops.json` with `classes`) on the unit label grid in
   `data/processed/<catchment>/irrigation/`.
2. Copy `regions/austria/irrigation.toml`: set `[soil]` from FAO-56 table 19 for the region's
   dominant soil (or add a soil raster later), `[method.*]` efficiencies from local practice,
   `[crop.*]` planting day and stage lengths for the local climate (FAO-56 table 11), `[[class]]`
   rows that map every class name of the land-use data to a crop id of `regions/common/crops.toml`
   (add a crop there with its FAO-56 values and Ky if missing), the irrigated share inside an
   irrigation district, `default_unit_scale` (share of farmland in districts) and
   `season_limit_mm` from reported use.
3. Check with `irrigation point` on one district against published irrigation volumes, record the
   result in `docs/validation.md`.
4. Prior appropriation needs no regional code: give the nodes' water rights `seniority` ranks
   (for example the year of the right) and use `Model::Seniority`; the reach graph comes from the
   unit network.

## Demand tables after the record

The demand tables of the packages end in 2023. After that year the people of every unit follow the population projection
of its municipalities (`docs/modules/population-path.md`): the table of 2023 with the people, the connected people and the
demands derived from them (households, services, public industry and farms, network loss) times the unit's factor;
self-supplied industry and livestock stay. Per-capita use, connection rates and losses stay those of 2023. With the
scenario `none` or a package without `demand/unit-zones-2023.csv` the table of 2023 holds, as before.

## Household demand in the game: heat and use restrictions

The demand table (`upstream-cli demand`) gives the household demand per unit and year with a fixed summer peak
(`household_peak`). The game moves it with three factors (`docs/modules/society.md`, "Policies and laws" and "Links to the
simulation"):

| Factor | Where | Equation | Source |
|---|---|---|---|
| Tariff and building code | `policy::target_demand_multiplier`, closes 25 % of the gap per season | `r^e (1 - 0.15 q)` | Dalhuisen et al. 2003 (elasticity), code: game design |
| Use restrictions after a drought | `links::step_restrictions`, `with_conservation`, from the next season | `1 - S`, `S >= 0.23 min(1, x / 0.1)`; 65 % of it fades over ten years, the rest within one | Nemati, Tran and Schwabe 2023 (cut, persistence); thresholds and times estimated |
| Heat | `weather_links::HeatOrder`, applied in `Game::advance_season` to the season it belongs to | `1 + b_s (T - T_n,s)`, `b` = 0 / 1 / 2 / 1 % per K (winter to autumn), clamped to 8 % | estimate bounded by Neunteufel et al. 2024 (outdoor use 10 to 20 L per person and day in houses; annual means at most 3 L apart) |

`x` is the share of the player's household demand unserved because the water was not there (dry source, low-flow rule,
source shared out); `T` the household-weighted mean air temperature of the season, `T_n,s` its 1991-2020 mean. The heat
factor applies to every unit (it is weather, not a law), the other two to the player's units only. No published
temperature elasticity of European household water use was found; Schleich and Hillenbrand 2009 (600 German supply areas)
report, in a search summary only, no temperature effect, and the Austrian study finds the daily use rising with the daily
mean temperature but no year-to-year correlation with climate indices, which keeps the response small.

## Works with their own water (`water_use/works.rs`)

Since 2026-12-28 industry and power stations that take their own water are in the country game: about 1,284 million m3 (industry) and
259 million m3 (power stations) in 2023, twice the public supply. Before, the column of self-supplied industry was zero in every unit, and nothing
asked for cooling water. The criteria, the record and the test are in `docs/research/industrial-water.md`.

**Volumes and places** are a table, `demand/works.csv` of the package: `unit`, sector, and m3 a day by year. `pipeline/works_water.py` makes it in the
`display` step of `build_country.py` from `regions/austria/works_water.toml` (national record by year, branch and state of 2023, large plants) and the works
of `industry_history.csv`. The volumes of 1951 to 1975, 2003 to 2017 except 2008, the split among the works of a branch in a state and the weights of the stations are estimates.
The cooling water after 2019 is a lower bound: one plant with about 350 million m3 a year left the survey. After the record the last year stays.

**Allocation.** A day runs in two steps: first the claims of towns and farms as before, then the works take from what is left.

- Wells give the recorded share of a place; the river gives the rest and stands in for wells that cannot deliver (most works' wells take bank filtrate).
- The environmental flow of the player's laws acts on the river. The groundwater quota cuts the well part of a permit and leaves river water alone; a works on wells
  loses as large a share as a town. No tariff acts, because no works pays one for its own water.
- A place takes at most `max_river_share` = 0.5 of yesterday's flow of its reach (estimate). The step is one day, and taking the whole flow of yesterday would make small rivers oscillate.
- 3 % (industry) and 1.5 % (cooling) are used up; the rest returns to the river of the same unit the next day. The return temperature is not simulated.

The works are a system of their own and not claims of the town allocation. So tariff receipts, grants, network costs and the shares of public shortage keep their meaning.

**Shortage** acts through the coupling that exists: the closures of the economic model and the shortage of the groups industry and energy take
`1 - (1 - public)(1 - own)`; a plant stands still without the water of the town or without its own. Without a shortage of the works nothing changes.

**Cooling water follows the generation** (`economy2/works.rs`, `couplings.works_cooling`, on since the second round): the volume of a station is that of the last
year of the record times `(steam generation of the last four seasons / that of the last year of the record)^0.36`, a MWh from gas counted as 0.44 of one from coal.
The exponent was fitted on the yearly changes of nine countries and tested once on seven others (0.59, standard error 0.12; five years ahead the error is 0.36 against 0.46 of a constant;
`docs/research/water-demand-round-2.md`). The yearly level of Austria before 2003 is not explained by it. Campaigns saved before keep the volume of the record.

**The water of industry does not follow output.** The link (water by product times output to the power 0.45, trend -1.08 % a year) failed twice: on Austria's own years, and in the
second round on nine unseen countries, where the slope is 0.06 (standard error 0.11). It is computed as a shadow and shown in the supply window; `couplings.works_water` switches it on.

**A shortage of cooling water does not lower the generation in the electricity mix.** Checked and not built: the stations get at least 99.7 % of their water in every season until
2100, no river at a station reaches the usual permit limit of 28 °C, and no Austrian record of curtailments was found (section 2.4 of the note).

**Switch.** `[works] enabled` of `water_use.toml`. Packages without the table (the Ybbs) and campaigns saved before have no works and play as before.

**In the game.** The supply window lists both groups with the delivered share and the split into rivers and wells; the view Water use names their total in
the legend, and the inspector the volumes of a unit. Large outages do not cut the works' water.

**Effect** (`examples/works_run.rs`, 36 seasons from 1998, against the same run without works): 99.97 % of the water asked is delivered. One of 186
places stays short, a paper mill on a river that nearly dries up (unit 644, 76 % of 0.06 m3/s); the station at St. Andrä gets 99.1 %. The low flow falls by 3 % in the mean of the
last seasons at the wells of Ternitz (unit 643, worst season -17 %) and by at most 2.5 % elsewhere; below Linz and Vienna by less than 0.1 %. The groundwater falls by up to 5.9 m in the
units of the largest well fields and by 0.15 m at the steel works in Linz. Deliveries to towns and farms do not change (below 0.001 %). A season takes as long as before (2.0 s, differences within the load of the machine).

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
| Crop Kc, Kcb, stage lengths, rooting depth and depletion fraction p | FAO-56 tables 11, 12, 17, 22 | verified from the FAO-hosted chapters (2026-11); table 12 `Kc ini` is partly an image in the HTML, group values used; calendars, `root_ini_m` and representative-crop choices are estimates (`estimated` list in `regions/common/crops.toml`) |
| Ky: winter wheat 1.05, spring wheat 1.15, maize 1.25, potato 1.1, sugar beet 1.0, sunflower 0.95, soybean 0.85, onion 1.1, tomato 1.05, alfalfa 1.1 | FAO Irrigation and Drainage Paper 66, ch. 2, table 1 (values of Paper 33) | verified; grape 0.85, grass and orchard 1.0 are not in that table (estimated) |
| Soil water: TEW eq. 73, Kcmax eq. 72, TEW and REW ranges (loam REW 8-10, TEW 16-22 mm, FC 0.20-0.30, WP 0.07-0.17) | FAO-56 ch. 7, tables 19, 20 | verified; eq. 74 and 77 rendered as images, forms taken from the worked example text and the standard form |
| Application efficiency sprinkler 0.75, drip 0.90, surface 0.60 | FAO Irrigation Water Management Training Manual 4 (Brouwer et al. 1989) | not retrieved, estimated |
| Marchfeld: about 60,000 ha developed, 20,000 ha (30 %) irrigated, 25 Mm3/year, Austria 69 Mm3/year; 100-120 mm per irrigated field, 200 mm in dry years; 40 mm/year over 65,000 ha (26 Mm3, 1992-2005) | Umweltbundesamt AREAL report (BMLUK), Wasserzukunft NOe 2050 (Neudorfer 2018, Deissenberger 2021, BMLRT 2021b) | read in the reports (2026-11), secondary to the cited studies |

In the game the mean flow of a river source is the mean outflow of its unit (`Campaign::set_season`), so the minimum-flow law keeps its share of that.

## Tests

`cargo test water_use`: FAO-56 Kc example, Kc curve, irrigation volume (1 mm on 1 ha = 10 m3),
USDA continuity, seasonal factor, cooling and livestock; allocation: proportional, sector
priority (both orders), seniority with ties, permit cap, environmental flow, source fallback,
link and treatment capacity, distribution loss and return flows, agricultural return split,
shortage reasons; 60 pseudo-random scenarios times 3 models checking delivered + shortage =
demand, withdrawals within availability minus reserve and capacity, water balance, determinism,
and that every shortage has a reason.

## Open questions

1. River-aware allocation: implemented, see below. Open: the allocation uses the previous day's
   flow (basin coupling), so on a falling hydrograph the environmental minimum can be breached
   by the day-to-day recession; losses and travel time along the river are not modelled.
2. Daily versus seasonal granularity of permits (m3/day cap or season volume with carry-over).
3. Water markets and tariffs (demand response to price) belong to the society module. The per-capita household
   demand of the game answers tariff and building code, the season's temperature and the use restrictions after
   shortages (section above); livestock and the own water of industry follow their tables, the cooling water of power stations
   the generation (section Works).
4. Desalination and reuse are plain sources; their cost, energy and stranded-asset risk are not modelled.
5. Reservoir operating rules (module 3) decide `available_m3d` and `reserved_m3d` of reservoirs.
6. Crop model: dual coefficient and root-zone storage are implemented (below). Not modelled: rice
   paddies, salinity leaching, capillary rise, multiple cropping, a soil map (classes of the irrigated land that are the
   same everywhere, one soil for the rainfed fields), climate adjustment of Kcb (standard u2 = 2 m/s, RHmin = 45 %), stage-wise Ky.
7. Place of the irrigation inside a district: weighted by the water of the groundwater bodies, not by permits. The water register
   (Wasserbuch) holds them; it is not open as data.
8. Farmer practice: the season limits by crop bind in every dry year, so the volume of the Marchfeld varies less in the model than in
   the record (`docs/research/irrigation-record.md`, section 16).
9. The volume of the permits is one value for the country, taken from the Seewinkel.
10. The farm wells grow with the irrigated area and are never too small, so irrigation is short only where a source is dry, a law cuts it or
   the level rule closes it. The limit levels are statistics of the model; the rule closes a whole unit where the authority closes one of 18 sub-regions.
