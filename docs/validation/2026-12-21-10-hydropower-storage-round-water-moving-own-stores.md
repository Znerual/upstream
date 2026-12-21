# 2026-12-21: Hydropower storage round: water-moving own stores

Question: storage plants whose catchment the network does not resolve (own store, `PlantStore`) shifted the energy
of the plant through the year, but not the routed flow (`docs/modules/hydropower.md`). Make the own stores move
water (seasonal shift, turbine schedule), as an opt-in switch first, and measure it on the Austria package.

## Change

`[store] move_water = false` in `regions/common/hydropower.toml` (`PlantDefaults::move_water`). When on:

- `Fleet::take_own_stores` removes the plants' own stores and builds one synthetic reservoir per unit from the own
  stores on that unit: capacity and current water are the sum of the stores, the rule curve is the hydropower rule
  curve of the defaults, and the water-body share is the sum of the plant inflow shares (clamped to 1). Units that
  already have a water body keep their own stores.
- In the game (`Hydro::take_own_stores` from `Campaign::load`) and in the country run (`Recorder::attach_storage`
  before the loop) the synthetic reservoirs are placed with `Basin::set_waterbody` / `RiverNetwork::set_waterbody_share`;
  the plants then turbine the regulated unit outflow like plants linked to a reservoir. The later fleet step no
  longer double-stores the water.
- Default off: `move_water = false` leaves the hydrology and the energy unchanged (all tests and the package smoke
  runs pass with the default).

Tests: `hydropower::tests::move_water_takes_own_stores_into_synthetic_reservoirs` (own stores taken into one
synthetic reservoir per unit, stores cleared, existing water bodies keep their store; default off returns empty).

## Measurement

Austria package, `river_quality` 2013-2015-2019 (`data/export/austria`), `move_water = false` (base) against `true`:

- 182 of 1,216 units change their mean outflow; largest absolute change 0.112 m3/s at unit 1021 (2.4 % of its flow)
  and unit 977 (0.3 %); 172 units change river nitrate (largest 1.59 mg N/L at a small unit), one unit changes
  groundwater nitrate by 0.001 mg N/L.
- GZUEV groundwater bodies: half 0 0.49, half 1 0.50, all 0.49 (unchanged); rivers half 0 0.34 -> 0.33, half 1
  0.29 -> 0.29, all 0.32 -> 0.32, x2 0.95 -> 0.95; median ratio 1.12 -> 1.13. The change is small and not a clear
  gain on the validation half.
- The own stores now move water through the basin water balance; the plants still turbine the regulated outflow
  with the same peaking and residual rules.

## Outcome

The storage round is implemented as an opt-in switch (`move_water`, default false); the default behaviour stays
unchanged. On the Austria package the effect is neutral/slightly positive on river nitrate and neutral on
groundwater; no recalibration of the donors, zones or sets was done because the switch is not adopted. The
synthetic reservoirs preserve the water balance; the country and game paths compile and the game path was exercised
by the `river_quality` run with the switch on. Logs: `data/logs/hydro-storage/` (`base.csv`, `move.csv`,
`base-gw.log`, `move-gw.log`, `base-river.log`, `move-river.log`).
