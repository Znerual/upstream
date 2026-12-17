# Lakes and reservoirs (roadmap module 3)

Wetland storage has its own page: `docs/modules/wetlands.md`.

Code: `sim/upstream-sim/src/lakes.rs` (water balance), `waterbodies.rs` (region table, parameter
derivation, placement by year), `river.rs` and `basin.rs` (integration). Units: m3, m3/s, mm/day,
m, days. Equations and sources are cited in the module documentation; this page gives the
interface, the checks, the integration, and (from "Water bodies from data") the data pipeline,
the region table and the validation on the Hallstaetter See.

## Model

Daily balance for every water body, closed exactly in `Outflow`:
`S1 = S0 + inflow + P*A - E*A - withdrawal - outflow`. The area A is read from the
bathymetry at the start of the day; evaporation and withdrawal are limited to the water
present.

- Storage-area-level: `Bathymetry::PowerLaw` (A = A_max (h/H)^p, V proportional to
  A^((p+1)/p); `from_volume_area(V, A, b)` fits it from a full volume, a full area and
  the area-volume exponent b) or `Bathymetry::Table` (hypsometric table such as the
  head-area-volume relations of GLOBathy, exact integration and inversion). Above the
  top the walls are vertical.
- `Lake`: free-overflow sill, Q = C L H^1.5, `weir_coefficient(cd)` = (2/3) Cd sqrt(2g).
  Solved implicitly each day (bisection), so a flood never drains the lake below the sill.
- `Reservoir`: capacity, dead storage, minimum and maximum release, sedimentation, and a
  `ReleasePolicy`:
  - `RuleCurve`: target live-storage fraction by day of year (`RuleCurve::monthly`,
    cyclic interpolation); water above the curve is released over `flood_release_days`,
    downstream demand is served with hedging `((S-dead)/(target-dead))^h` below the curve,
    minimum flow always, cap at `max_release`, spill when full.
  - `Hanasaki`: Hanasaki et al. (2006), evaluated daily, for irrigation and other
    purposes, alpha = 0.85 (checked against Hanasaki et al. 2008, Appendix E, eqs. E1-E2, and
    Abeshu et al. 2023, eq. 1; the irrigation provisional release was corrected, see
    `docs/verification.md`). Wired up and tested against hand calculations; for a
    player-built reservoir the rule curve is the primary scheme (it is controllable).
- Sedimentation: `sedimentation_per_year` as a fraction of the original capacity
  (Wisser et al. 2013: 0.5-1 %/yr for most reservoirs). Sediment fills the dead pool first
  and then the live pool; `Reservoir::dredge` removes it (game lever). If storage exceeds
  the shrunken capacity the excess is spilled and counted in `spill_m3`. With the sediment layer
  (`docs/modules/sediment.md`) the fixed rate is zero and `Reservoir::deposit_sediment` adds the
  sediment that settles from the catchment's load (Brune trap efficiency, dry bulk density 1.1 t/m3).
- `open_water_evaporation_mm(et0, kc)`: lake coefficient on FAO-56 ET0 (Kc 1.05 shallow, FAO-56 table 12; deep water 0.65 mid and 1.25 end).
- `Waterbody` enum (`Lake` or `Reservoir`) with one `step(&Forcing, day_of_year)`.

## API

```rust
let mut res = Reservoir::new(params, initial_storage_m3);
let out = res.step(&Forcing { inflow_m3, precip_mm, evaporation_mm, withdrawal_m3, demand_m3 }, day_of_year);
// out.outflow_m3 = release_m3 + spill_m3 goes to the downstream reach
```

`withdrawal_m3` is an intake for supply (taken from the water body, not passed on),
`demand_m3` is the downstream demand the reservoir is asked to release for. Lakes ignore
`demand_m3` and the day of year.

## Integration (river.rs, basin.rs; applied, text of the original proposal)

A lake or reservoir sits at the outlet of a reach: the reach's linear reservoir routes
the river stretch above it, the water body then regulates what leaves.

1. `RiverNetwork` gets `pub waterbodies: Vec<Option<Waterbody>>` (length = reaches, all
   `None` initially) and `total_storage()` adds `w.storage_m3()` of every `Some`.
2. `RiverNetwork::step(&mut self, local_runoff_mm, velocity_ms)` becomes
   `step(&mut self, local_runoff_mm, velocity_ms, atmos: &[Atmosphere], day_of_year: u32)`
   with `struct Atmosphere { precip_mm, evaporation_mm, withdrawal_m3, demand_m3 }`
   (`Default` for reaches without a water body). Inside the loop, directly after
   `let out_volume = (s0 + inflow_volume - s1).max(0.0);` and before the storage update:

   ```rust
   let mut out_volume = (s0 + inflow_volume - s1).max(0.0);
   self.storage[i] = s0 + inflow_volume - out_volume;
   if let Some(wb) = self.waterbodies[i].as_mut() {
       let a = &atmos[i];
       let o = wb.step(&lakes::Forcing { inflow_m3: out_volume, precip_mm: a.precip_mm,
           evaporation_mm: a.evaporation_mm, withdrawal_m3: a.withdrawal_m3,
           demand_m3: a.demand_m3 }, day_of_year);
       out_volume = o.outflow_m3;
   }
   outflow[i] = out_volume / DAY_S;
   ```
   (The existing `self.storage[i] = ...` line stays where it is; the water body keeps its
   own storage.) Supplied withdrawals and evaporation are returned by adding an
   `Vec<Outflow>` to the result if the front end needs them.
3. Run-time construction: `RiverNetwork::set_waterbody(reach: usize, wb: Waterbody)` and
   `remove_waterbody(reach)`. Building a reservoir is
   `network.set_waterbody(reach, Waterbody::Reservoir(Reservoir::new(params, dead_storage_m3)))`;
   it starts empty (at its dead pool) and fills from the next day. No network rebuild is
   needed because the topological order is unchanged. Removing a body drops its water
   (report it as a loss to the balance, or release it over the next days).
4. `Basin::step` (basin.rs, just before `self.river.step(...)`): build `atmos[i]` from the
   unit's `Forcing`: `precip_mm = forcing[i].precipitation` (rain and snow as water
   equivalent), `evaporation_mm = lakes::open_water_evaporation_mm(forcing[i].pet, kc)`;
   `demand_m3` and `withdrawal_m3` come from the (not yet built) demand module.
5. Avoid double counting: the land column of a unit already produces runoff from rain
   falling on the lake area. Either (a) `Basin` reduces the unit's land area weight by the
   lake area A_lake / (area_km2 * 1e6) when it feeds the column (cleanest, needs the
   area at the start of the day), or (b) accept the error while A_lake is a small share
   of the unit (typical for reservoirs; matters for large natural lakes). Proposal: (a).
6. `Basin::storage_mm` includes `river.total_storage()`, so water bodies are in the basin
   balance; the balance in the basin test then needs the additional evaporation and
   withdrawal terms returned by the step.
7. Region input: bathymetry tables, sill levels and reservoir parameters come from
   `regions/<region>/` tables (for example derived from HydroLAKES and GLOBathy offline);
   no names or coordinates are in the Rust code.

## Water bodies from data

Pipeline step `waterbodies` (`pipeline/build_region.py`, enabled by `[waterbodies] enabled = true`
in the catchment TOML) builds `data/processed/<catchment>/waterbodies/`:

1. `pipeline/waterbodies_candidates.py` merges the sources named in `regions/<country>/region.toml`
   (`[waterbodies] sources`) inside the catchment box into `candidates.csv` (format conversion
   only):

   | Source | Gives | Licence (checked on the provider page, `docs/verification.md`) |
   |---|---|---|
   | HydroLAKES v1.0 points (Messager et al. 2016) | lake area, volume, mean depth, mean outflow, outlet (pour point), catchment area, type (lake, reservoir, lake with control structure) | CC BY 4.0 |
   | Global Dam Watch v1.0 reservoirs (Lehner et al. 2024; includes GRanD) | capacity, year, main use, lake-control flag, link to the HydroLAKES id | CC BY 4.0 (figshare record 25988293); asks not to redistribute the data in whole in the original format; GRanD alone states no licence and is not read separately |
   | GLOBathy basic parameters (Khazaei et al. 2022) | maximum depth per HydroLAKES id | CC0 |
   | `regions/<country>/reservoirs.csv` | national override of name, year, purpose, volume, area and greatest depth by candidate id (Austria: Attersee, Traunsee, Mondsee, Wolfgangsee and Irrsee from the lake data of the Land Oberoesterreich, "Basisdaten der groessten Seen von Oberoesterreich", land-oberoesterreich.gv.at/139552.htm, read 2026-11-24; see `docs/validation.md`, country layers) | per country |

   GLOBathy's head-area-volume relations (`GLOBathy_hAV_relationships.nc`, 525 MB, CC0) were not
   downloaded: the power-law shape fitted to volume, area and maximum depth is used
   (`Bathymetry::Table` can take them later). Selection thresholds (`min_lake_area_km2`,
   `min_reservoir_capacity_mm3`) are in `regions/common/waterbodies.toml`.
2. `upstream-cli waterbodies <grid> --units <units dir> --candidates ... --defaults ... --out ...`
   snaps each outlet to the unit network and derives the parameters (`waterbodies::derive`),
   writing `waterbodies.csv` (the region table; editable by hand):
   - Snapping: the cell within `snapping.radius_cells` that lies inside the network and whose
     upstream area best matches the source catchment area (log ratio, plus a small distance
     penalty); bodies whose snapped upstream area is off by more than `max_area_ratio` are
     skipped (listed in the output). The water body regulates the outflow of the unit that
     contains the cell (the outlet of that unit's reach). One body per unit: the largest by volume
     stays, the others are marked `dropped`.
   - Share (since 2026-11-24): a body whose snapped upstream area is smaller than the area at its
     unit's outlet lies on a side stream of the unit (or above its lower part) and receives only
     the share `min(1, snapped / outlet area)` of the reach's routed outflow; the rest bypasses it
     and joins its outflow at the reach outlet (`RiverNetwork::set_waterbody_share`, set by
     `WaterbodySchedule::place_due`, so the game and the country runs share it). Before, the
     whole reach went through the body: on the country units of 50 km2 a 0.4 km2 lake on a
     137 km2 side stream, sized for that stream (weir 2 m wide), took the Danube at Donauwoerth
     and turned it into a seasonal store (r 0.91 to 0.71 in 1963-1992). The quality boxes keep
     one outlet box per reach (lake and bypass mixed).
   - Lake: HydroLAKES volume and area are those at the outlet sill, so the sill lies at the maximum
     depth. Storage-area shape: power law with exponent `p = Hmax / Hmean - 1` (GLOBathy `Hmax`,
     clamped to `shape.min_exponent .. max_exponent`; flattest exponent if `Hmax` is not above the
     mean depth; `lake.area_volume_exponent` if unknown). Weir width from the mean outflow `Q` and
     the design head `h = lake.mean_head_m` above the sill: `L = Q / (C h^1.5)`, `C = (2/3) Cd
     sqrt(2 g)`. A lake with a regulating weir (HydroLAKES type 3, GDW "lake control") is a lake.
   - Reservoir: capacity from GDW (HydroLAKES `Vol_res` otherwise), area, dead storage
     `reservoir.dead_fraction`, sedimentation `0.75 %` per year (Wisser et al. 2013), minimum
     release `0.1 Q` (Tennant 1976), maximum release `10 Q`, rule curve by purpose
     (`[rule_curve]` in the defaults: hydropower, irrigation, supply, flood control, other; game
     design assumptions, marked as such). A reservoir with degree of regulation `V / (Q yr)` below
     `run_of_river_below_regulation` is run of river (target 0.97 all year).
   - Year: the construction year from GDW (empty if unknown or for lakes).
3. In the run (`upstream-cli basin ... --waterbodies <table>`), `WaterbodySchedule::place_due`
   places a record in its construction year through `Basin::set_waterbody` (the lake area leaves
   the land share of its unit there). Lakes and dams built before the first simulated year start
   at the sill level or at `initial_fraction` of the live storage; dams built later start at their
   dead storage and fill from their inflow. `--waterbody-series FILE` writes the daily level,
   storage and outflow. The basin's day of year follows the dates while water bodies are active
   (rule curves, leap years). The water added by placements is an initial condition of the balance
   (`place_due` returns it); the balance test is `schedule_places_bodies_in_their_year_and_conserves_water`.

Not modelled: removal of dams (GDW `REM_YEAR`), several bodies in one unit, cascades inside a unit,
flood storage above full supply level. Hydropower plants on a reservoir unit turbine its release without changing its
rule curve (`docs/modules/hydropower.md`).

## Operation of single reservoirs and transfer tunnels (2026-11-24)

**Operating rules.** The rule curve of a reservoir comes from its purpose (`[rule_curve]` of
`regions/common/waterbodies.toml`). Where the purpose curve does not fit a reservoir, the region table
`regions/<country>/reservoir_operation.csv` gives its own rule: `id` (the water body id), `rule_curve` (twelve
monthly target shares of the live storage, January first, separated by `;`), `min_release_m3s`,
`flood_release_days` and the `source` (stated values and what was derived from them). Empty cells keep the
purpose default. `upstream-cli waterbodies --operation TABLE` applies it to the derived records
(`waterbodies_cmd::apply_operation`), so the region table of water bodies, the country runs and the game carry the
same rule. The table holds operation only; a plant model (hydropower) can attach to the same reservoir ids. Austria:
Ottenstein and Dobra (the Kamp chain is held near full for energy, with pre-lowering only before floods; the purpose
curves of the source data, Alpine hydropower and irrigation, drew them down every winter), Vranov and Nove Mlyny
(storage zones held full, published minimum flows), Dalesice (daily pumped storage), Brno and Vir I, Sylvenstein
(normal level, flood zone kept free) and the Forggensee (full from 1 June to 15 October, drawn down in winter, after
its operating rule of 2021).

**Transfer tunnels** (`sim/upstream-sim/src/diversion.rs`). Alpine storage reservoirs are fed by collector tunnels
from neighbouring valleys. A tunnel takes, every day, at most its capacity and at most the share of its intake unit's
outflow that drains to the intakes (intake catchment over the area at the unit outlet), and delivers it into the
reservoir on the next day, directly (not through the side-stream share). Water in transit counts in the network
storage. The region lists the tunnels as `[[diversion]]` in `regions/<country>/supply.toml` (the table of the supply
lines), with sources; `pipeline/supply_transfers.py` snaps each intake to the cell whose upstream area matches the
published intake catchment and writes `supply/diversions.csv`; the country runs take it with `--diversions`, the game
package carries it as `landscape/waterbodies/diversions.csv`, and `WaterbodySchedule::with_diversions` puts the tunnels
in service in their year. A line may also end at a river point
(`to = {lat, lon}`): the Achensee, which drains north into the Isar in the terrain, feeds the Achenseekraftwerk on the
Inn since 1927 (out of the basin).

**Schemes known from the gauge records (2026-12-17).** Most storage schemes publish neither their intakes nor the catchments
they take from, yet the gauges below them fall to a tenth of their flow in the year the scheme starts, and the model, right
until then, carries several times the observed water afterwards (Zemmbach at Sausteinaste: 1.02 until 1968, 8 after 1971).
An intake may therefore name the `share` of the river's water it takes at the gauge, with `catchment_km2` the catchment of
the river at that point: `share = 1 - (observed / simulated after the start) (simulated / observed before it)`, both from years
up to 1992. The same ratio in 1993-2023, which the fit has not seen, differs by 0.01 for the three largest schemes and by at
most 0.08. Ten lines were added this way or from published canal capacities: the Zemm, Ziller, Malta, Trisanna, Ill (Walgau),
Moell (Fragant) and Melach (Silz), and the Kehrbach, the Katzelsdorfer Zuleitung and the Trautmannsdorfer Kanal of the Leitha.
A line without a published capacity has no limit (999 m3/s). The catchment that an older line has already taken further
upstream is subtracted from the area at the outlet. Not modelled for want of flows: the mill channels of the Traisen at
Herzogenburg, the canals of the Piesting, the collectors of the Stubai and Oetztal valleys and of the upper Lieser.

**Published reservoir catchments.** `reservoir_operation.csv` takes an optional `inflow_catchment_km2`: the published
catchment with the collector intakes of the reservoir's own unit. It replaces the snapped catchment that sets the
reservoir's share of its unit's water and scales the release limits derived from it (a store fed by collectors must be
able to release its winter drawdown). Schlegeis 151 km2, Finstertal 139 km2, Gepatsch 279 km2 less the Taschach tunnel
(validation entry 2026-11-25-16). `country run --reservoir-storage CSV` writes the mean storage of every reservoir by
month from 1993 (the modelled hydropower reservoirs swing by about 390 Mm3 against about 1,000 Mm3 of published usable
volume in the Danube basin).

## How to add a region

1. In `regions/<country>/region.toml` add `[waterbodies] sources = [...]` (the sources above are
   global; for another provider add a reader to `pipeline/waterbodies_candidates.py` that writes
   the same candidate columns). Optional: `regions/<country>/waterbodies.toml` (keys of
   `regions/common/waterbodies.toml` to override, for example regional rule curves) and
   `regions/<country>/reservoirs.csv` (national data by candidate id).
2. In the catchment TOML set `[waterbodies] enabled = true` (and `level_gauge_hzb` where the
   gauge source has lake levels).
3. `build_region.py regions/<country>/catchments/<name>.toml --steps waterbodies,calibrate`
   (calibration then includes the water bodies when the table exists).
4. Check `waterbodies.csv`: snapped upstream area against the source catchment, the unit's outlet
   against the lake outlet, sill and weir width; edit by hand where the sources are wrong.

## Tests (in lakes.rs)

Mass conservation over 20,000 random days (lake) and 100 years (reservoir, both policies,
with sedimentation and withdrawals); non-negative and bounded storage; analytic cone volume
V = A H / 3 and level round trips; weir coefficient (Cd 0.611 gives 1.804) and the analytic
steady-state level (Q / (C L))^(2/3); Hanasaki release rule (eq. E2) and the irrigation
provisional release (Abeshu eq. 1) by hand; sedimentation 0.75 %/yr
over ten years; minimum flow kept until the dead pool; spill when full; drawdown to the
rule curve; hedging factor; rule-curve cyclic interpolation; run-time addition.

## Verification status (2026-11, details in `docs/verification.md`)

| Value | Source | Status |
|---|---|---|
| Open-water Kc 1.05 (shallow, below 2 m); deep water Kc mid 0.65, Kc end 1.25 | FAO-56 chapter 6, table 12, category p, footnote 25 | verified (page text); the old reference to chapter 4 was wrong |
| Hanasaki alpha 0.85, criterion c = 0.5, squared exponent, `r = k r'` | Hanasaki et al. 2008, HESS 12, 1007, Appendix E, eqs. E1 and E2 (the author's own restatement) | verified against the restatement; the 2006 paper and its equation numbers 21-22 not opened |
| Irrigation provisional release `r' = i/2 (1 + d/d_mean)` if d_mean >= 0.5 i, else `i + d - d_mean` | Abeshu et al. 2023, GMD 16, 5449, eq. 1 | corrected (code had `2 i / (1 + d/d_mean)`); test added |
| Weir coefficient `C = (2/3) Cd sqrt(2 g)`, Cd 0.611 gives 1.804 | textbook (Chow 1959) | not a game constant, defaults are inputs; not re-checked in the book |
| GLOBathy licence | figshare records of the dataset (collection 5243309: head-area-volume relations and bathymetry rasters) | CC0 1.0 verified; a UCAR mirror lists CC BY-NC 4.0, which is not the authors' statement |
| HydroLAKES licence | hydrosheds.org product page | CC BY 4.0 verified |

## Open points

- Area-volume exponent and weir coefficient defaults are inputs, not verified constants;
  GLOBathy's own head-area-volume relation was not read (the paper page was not retrievable).
- The 2006 Hanasaki paper itself is paywalled and was not opened; the scheme was checked
  against the author's 2008 restatement and a 2023 restatement.
- No thermal stratification or water quality here (module 6); no lake heat storage in
  the evaporation (Kc is one constant, deep lakes need a monthly Kc).
- Reservoir evaporation uses the area at the start of the day; fine at daily step.
- Hydropower, flood-storage zone above full supply level and downstream control points
  (release to meet a gauge target several reaches down) are not modelled.
