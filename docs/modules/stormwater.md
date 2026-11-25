# Storm water in towns

Roadmap item 14 (`docs/design.md`, section 9). Code: `sim/upstream-sim/src/stormwater.rs` (retention basins),
`sim/upstream-sim/src/landcover/tile.rs` (disconnected impervious surfaces), `Basin::set_storm_basin` and
`Basin::set_disconnected` in `basin.rs`, the overflow factor of `quality/sources.rs`; game rules in
`sim/upstream-godot/src/actions/flood_land.rs` with `[storm_water]` of `regions/common/landscape.toml`; costs in
`regions/common/projects.toml` (`storm_retention`, `storm_unsealing`, `sewer_separation`); front end
`frontend/scripts/flood_tool.gd` (tool "Storm water"). Measured effects: `docs/validation.md`, "floodplains, storm water and
soil compaction". Units: m3, mm, mm/day, days, ha.

## 1. Why

Roofs, streets and yards shed rain at once. In towns with combined sewers a heavy storm overflows untreated sewage into the
river (combined-sewer overflows); separate storm sewers send the rain straight to the river. Three classic measures change
this: retention basins (storage tanks in combined systems), disconnection and unsealing (soakaways, swales, green roofs,
permeable paving), and the separation of combined sewers.

## 2. Formulation

The sealed area of a unit is the impervious share of its land-cover classes (`impervious` in `regions/common/landcover.toml`:
town 0.6, bare rock 0.2) times the unit area; without a land-cover layer there is no sealed area and the tool is not offered.

- **Disconnection** (`LandCover::set_disconnected`, share `d` of the impervious surface): the impervious share of a tile passes
  `(1 - d)` of its rain and melt to fast runoff as before; the share `d` enters the upper response zone of the tile's pervious
  part (a soakaway passes storm water below the root zone), from where it leaves as interflow over days or percolates to the
  aquifer. Tiles with less than 5 percent pervious area have no soakaways.
- **Retention basin** (`stormwater::DetentionBasin`, volume `V`): fed by the runoff of the connected impervious surfaces of the
  unit (`LandCover::last_sealed`), it drains as a linear reservoir with an emptying time constant of 1 day (the throttle; basins
  should be empty within about a day, DWA-A 117), spills above `V` on the same day and infiltrates through its floor
  (`V / 1.5 m` floor area, 200 mm/day, a partly clogged infiltration basin; estimates). Seepage enters the aquifer cell (or the
  lower zone) on the same day. A daily model cannot resolve the throttle, which cuts peaks within hours: the basin shows as a
  shift of part of a storm day's urban runoff to the next day and as the infiltrated volume.
- **Combined-sewer overflows** (`UnitSources::overflow_factor`): on heavy-runoff days a share of the plant load bypasses
  treatment (`[sewer_overflow]` of the region's quality table, 5 percent in Austria). The factor of a unit is
  `(1 - 0.5 r) (1 - d) (1 - s)` with `r` the share of the sealed area served by retention, `d` the disconnected share and `s`
  the separated share: separation and disconnection take the storm water out of the combined sewer, storage holds back half of
  the overflow load at full cover (game value; the Austrian KARL study: above a hydraulic efficiency of 60 percent the RB 19
  target is met; the RB 19 minimum design brings 40 to 60 percent of the annual rain runoff to the plant; BMLUK).

Separation does not change the water quantity: the river gets the same storm water.

## 3. Game action

`Action::StormWater { unit, measure, share }` (`measure` = `retention`, `unsealing`, `separation`); each order adds `share` of
the unit's sealed area (at most 25 percent per order).

| Measure | Project, unit | Cost (central, range) | Cap | Source |
|---|---|---|---|---|
| Retention | `storm_retention`, 10,000 m3; 200 m3 per ha of sealed area | 400 EUR/m3 (100 to 1,500) | 100 % | DWA-A 117 sizing about 180 to 360 m3/ha for throttles of 20 to 3 l/(s ha) (Bavarian LfU Merkblatt 4.3/9 examples, secondary); concrete storage tanks about 1,000 EUR/m3 (KARL study, BMLUK, read); open basins cheaper (estimate) |
| Unsealing | `storm_unsealing`, 1 ha | 250,000 EUR/ha (100,000 to 800,000) | 60 % | estimate; green roofs keep 27 to 81 percent of the annual rain (Mentens et al. 2006, Landscape and Urban Planning 77, 217-226, secondary) |
| Separation | `sewer_separation`, 1 ha | 150,000 EUR/ha (50,000 to 400,000) | 100 % | estimate; needs a wastewater plant in the unit (a combined system); about 26 percent of the Austrian sewer network is combined (BMLUK UWWTD report, secondary) |

Refusals: no land-cover data; almost no sealed area (under 1 ha); unknown measure; share under 1 or over 25 percent; the cap
of the measure reached by works built or ordered; separation without a wastewater plant. The works are applied every season,
scaled by their condition. The inspector of the land-cover view shows the basin volume and the disconnected share.

## 4. Tests

`stormwater.rs`: balance and bounds; a storm is spread over the next day and spills above the volume (analytic); a permeable
floor takes water out of the river. `landcover/basin_tests.rs`: basin balance with basins, disconnection and changes in both
groundwater modes; soakaways and a basin lower the runoff of a storm in a town unit and keep the water in the ground.
`quality/sources.rs`: the overflow factor scales the bypass load. `actions/flood_land_tests.rs`: limits and reasons, the basin
and the disconnection reach the basin, the overflow factor, the balance. Smoke test on both packages.

## 5. Limits

- Daily step: the throttle effect on urban peaks (minutes to hours) is not resolved; at the scale of the Ybbs units the
  towns are a small share of the land and the daily river peaks barely change (`docs/validation.md`).
- One sealed share per unit from the land cover; streets and roofs are not separated, so the cap of disconnection is a
  game value.
- The overflow model is the bypass heuristic of the quality chain: overflow volume, frequency and the first flush are not
  simulated.

## Hourly step

Where the unit runs the sub-daily step (`docs/modules/subdaily.md`), the basin steps by the hour
(`DetentionBasin::step_hours`): the day's town runoff in the rain's hourly shares, the throttle releasing
`1 - exp(-1 / (24 T))` of the store each hour and the basin spilling above its volume within the hour. The throttle
then cuts the urban peak within the day, which the daily step cannot show.
