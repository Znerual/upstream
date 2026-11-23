# Lakes and reservoirs (roadmap module 3)

Code: `sim/upstream-sim/src/lakes.rs`. Units: m3, m3/s, mm/day, m, days. Equations and
sources are cited in the module documentation; this page gives the interface, the
checks and the proposed integration into `river.rs` and `basin.rs` (not applied here).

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
  the shrunken capacity the excess is spilled and counted in `spill_m3`.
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

## Integration proposal (river.rs, basin.rs)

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
