# Boundary inflows (water from outside the model)

Code: `sim/upstream-sim/src/boundary.rs`, CLI in `sim/upstream-cli/src/waterbodies_cmd.rs`,
pipeline steps `network` and `boundaries` in `pipeline/build_region.py`. Units: m3/s, m3, days.

The upstream part of a catchment can lie outside the modelled region: another country or another
model domain (design.md 3.7 diplomacy, section 5). A boundary inflow injects a discharge at the
upstream end of one reach of the unit network. The reach routes it like any other inflow
(linear reservoir, `river.rs`), so the water passes lakes, withdrawals and the quality layer and
is part of the basin balance: `ReachInput::boundary_m3` per reach and `BasinDay::boundary_inflow_m3`
for the basin. Without boundary inflows nothing changes. The nutrients of that water are in `docs/modules/quality.md`, section 9.

## Kinds

| Kind | Numbers come from | Typical use |
|---|---|---|
| `observed` | a gauge series (m3/s per day) at the border | a neighbour country's gauge record, hindcast from 1950 |
| `neighbour` | the simulated outflow of another catchment's run: a stored series (`simulated.csv`) or live (`Source::Live`, `BoundaryInflows::set_live` each day, two basins in lock step) | another model domain, game runs with several catchments |
| `scenario` | a constant (`Source::Constant`) or any series, times the factor | treaty flows, "what if the neighbour keeps 80 %" |

Every inflow has a `factor` (default 1). The society module's `SimInputs::border_flow_factor`
(`policy.rs`, `diplomacy::border_flow_factors`: share of the natural flow a neighbour passes on,
cut by a cheating or hostile neighbour, `min_border_flow` treaty keeps it at 1) is applied with
`BoundaryInflows::apply_border_flow_factors(&[(neighbour_id, factor)])`: an inflow carries the
neighbour id (`BoundaryInflow::from_neighbour`), the adapter calls the method once per season.
Inflows of the same neighbour share the factor. `Basin::boundary` is a public field, so the
adapter sets factors and live values directly.

## Series

Entry `k` of a series is the flow of the `k`-th simulated day. The CLI aligns a `date,value`
file to the run's dates (value is the second column, so a `simulated.csv` of another run works as
it is). Gaps (no record, negative values) are filled with the multi-year mean of the same day of
year of the valid values, the overall mean if that day has none; `filled_days` reports how many.
Past the end of a series the last value is kept. Observed boundary flows are therefore only as
good as the gauge: gaps are climatology, not data.

## Cutting the catchment

`upstream-cli network ... --boundary "name:row,col,area_km2;..." --boundary-out DIR` snaps each
point to the river cell whose upstream area matches `area_km2` (like the outlet), removes
everything that drains through it from the catchment mask, and writes `DIR/geometry.csv`
(`name,reach,row,col,snapped_km2,target_km2,snap_m`): the unit that contains the first cell
downstream of the point receives the inflow. The unit network, labels, forcing and the
groundwater links then cover only the area below the border. `pipeline/build_region.py` does this
in the `network` step from the `[[boundary]]` entries of the catchment TOML and writes
`boundaries/boundaries.csv` in the `boundaries` step (`name,kind,reach,neighbour,series`;
`series` is a CSV path, a constant in m3/s for a scenario, or `live`). `upstream-cli basin ...
--boundaries data/processed/<catchment>/boundaries/boundaries.csv` attaches them.

Caveat: land runoff and groundwater of the cut-off part stay out of the model, also across the
border (no groundwater link crosses it). The inflow enters at the upstream end of the reach, so
it is routed through the whole reach; the point is snapped, so the contributing area can differ
a little from the gauge's published area (see the validation numbers).

## How to add a region

1. Put each border in the catchment TOML:

   ```toml
   [[boundary]]
   name = "from-neighbour"      # unique within the catchment
   kind = "observed"            # observed | neighbour | scenario
   point_hzb = 207654           # gauge that defines the point and, for observed, the series
   # without a gauge of a supported source: x = ..., y = ..., crs = <EPSG>, area_km2 = ...
   neighbour = "upstream"       # optional id matched with border_flow_factor
   # kind = "neighbour": catchment = "<other catchment>", units = 200 (its simulated.csv)
   # kind = "scenario":  constant_m3s = 12.0
   ```

2. For gauge series of a country other than Austria, add the reader as a source in
   `pipeline/build_region.py` (the `boundaries` step calls the gauge converter of the country,
   like `ehyd_series.py`); the Rust code needs no change, it reads the `date,value` CSV.
3. Run `build_region.py regions/<country>/catchments/<name>.toml --steps network,boundaries,...`
   (the `network` step of an existing catchment must be rerun with `--force`).
4. Compare the outlet with the observed record; the neighbour id of each inflow must match the
   id in the country's `regions/<country>/` neighbour table.

## Tests (in `boundary.rs`)

Gap filling by day of year; factor and repeat of the last value; volumes per reach and the day
counter; table parsing; the water balance closes with a boundary inflow (basin storage, rain,
evapotranspiration, outflow and the boundary volume); two basins in lock step with a live
coupling give exactly the same outflow as one combined basin (all 600 days, to 1e-9 m3/s); a
treaty factor of 0.5 lowers the outlet by half of the inflow.
