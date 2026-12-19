# Floodplains and retention polders

Roadmap item 14 (`docs/design.md`, section 9). Code: `sim/upstream-sim/src/floodplain.rs` (the store),
`sim/upstream-sim/src/river.rs` (stepped in the routing), `Basin::set_floodplain` and `Basin::set_polder` in `basin.rs`;
game rules in `sim/upstream-godot/src/actions/flood_land.rs` with `[floodplain]` and `[polder]` of
`regions/common/landscape.toml`; costs in `regions/common/projects.toml` (`floodplain_restoration`, `retention_polder`);
front end `frontend/scripts/flood_tool.gd` (tool "Floodplain"). Measured effects: `docs/validation.md`, "floodplains, storm
water and soil compaction". Units: m3, m3/s, m, mm/day, days.

## 1. Why

Most Austrian rivers were straightened and diked in the 19th and 20th centuries; their floodplains no longer flood. Giving
the river room again (removing or setting back levees, opening side arms) stores part of a flood wave on the floodplain,
lowers the peak downstream, lets the flooded land recharge the groundwater and brings back floodplain habitat. A controlled
polder does the first two only for large floods. Both act on the flood repair of the water fund (`docs/modules/society.md`,
Mandatory costs) through the simulated peaks, with no discount anywhere. With flood maps in the package the lower peak has a lower return period and a smaller
mapped footprint (`docs/modules/flood-maps.md`).

## 2. Formulation

One store per reach for a reconnected floodplain and one for a polder. Each day, after the reach's linear reservoir has
routed its inflow to the outflow volume `V = Q * 86400` and before a lake or reservoir at the reach outlet:

1. **Losses** of the water standing on the store: the flooded area is `A * S / S_max` (a prismatic floodplain: flooded area
   proportional to the stored volume `S`, `S_max = A * d_max`); it loses seepage `s * A_flooded` to the groundwater and
   open-water evaporation (the reach's FAO-56 open-water rate) over the same area.
2. **Spill**: if `Q > Q_t`, the store takes `a * (Q - Q_t) * 86400`, at most its free volume. This is the bankfull-threshold
   exchange of overbank storage models: CaMa-Flood and the HYPE floodplain fill the floodplain with the river water above the
   bankfull storage (Yamazaki et al. 2011, Water Resources Research 47, W04501; Lindstroem et al. 2010, Hydrology Research 41,
   295-319). `a` is the share of the overbank flow that is held as still water rather than conveyed over the floodplain.
3. **Return**: if `Q <= Q_t`, the store drains as a linear reservoir, `S (1 - exp(-1 / T))` a day (the outflow rule of the SWAT
   impoundments, Neitsch et al. 2011, section 8:1.2, as in `wetland.rs`), never so much that the river rises above `Q_t`
   again. The last centimetre of mean depth drains on one day, so the store empties and its flooded days count real
   inundation.

The seepage is held as pending recharge and enters the aquifer cell of the unit (or the conceptual lower zone of its land
column) on the next day, because the aquifer of a day is stepped before the routing. Rain on the floodplain is rain on the
unit's land (counted by the land column); the store has no precipitation term. Its water counts in
`RiverNetwork::total_storage`, its evaporation in the basin's evapotranspiration, so the basin balance closes (tests).
In the quality chain the water taken by the store leaves the reach like an intake whose load stays on the floodplain
(deposition, uptake, denitrification) and the returned water enters as clean local inflow; for dissolved solids this
overstates the retention.

The polder is the same store with a higher threshold and a deeper basin, stepped after the floodplain of the same reach.

## 3. Parameters (game rules, `regions/common/landscape.toml`)

| Quantity | Reconnected floodplain | Polder | Source |
|---|---|---|---|
| Threshold `Q_t` | flow of the 1.5-year flood of the unit (bankfull) | flow of the 10-year flood (inlet opens) | Leopold, Wolman and Miller 1964; Williams 1978 (bankfull about 1.5 years, wide spread; not checked against the primary source). Polder: Altenheim polders used about every ten years (OiEau case page, secondary) |
| Depth `d_max` | 1 m | 3 m | modelled floodplain levels rise 0.5 to 1.6 m (Acreman, Riddington and Booker 2003, HESS 7, 75-85); 1 m quoted there after Hooijer (1996); Altenheim 17.6 Mm3 on 520 ha = 3.4 m (secondary) |
| Share `a` | 0.5 | 1 | game value, set so that a fully reconnected reach cuts its own peak by 10 to 15 percent (Acreman et al. 2003, table 1: -10 to -16 percent; Eder et al. 2024, Natural Hazards 121, 623-660: active Danube floodplains up to -17 percent for a 100-year flood) |
| Return time constant `T` | 5 days | 3 days | estimates |
| Seepage `s` | 10 mm/day | 10 mm/day | estimate (no primary field value found; clogging and soil type control it, Doble et al. 2011, MODSIM) |

The flood statistics are the GEV fits (regional L-moments) of the game's own annual maxima (`actions/costs.rs`), so thresholds and the flood
damage refer to the same hydrology.

**Restorable floodplain** of a unit: a strip along its river, `width = 15 * sqrt(mean annual flood in m3/s)` metres times
the river length, at most 8 percent of the unit area (downstream hydraulic geometry: channel width grows with the square root
of the flow, Leopold and Maddock 1953, USGS Professional Paper 252; the coefficient is a game value: about 210 m for a river
with a 200 m3/s mean annual flood, 30 m for a brook with 4 m3/s). The river length is the unit's reach, but at least
`sqrt(A / pi)`, the radius of a circle of the unit's area `A`: the water of a unit travels at least about that far to
its outlet, while the reach of a unit at the edge of the domain (the river leaves the country there) or at a confluence
just inside it is one or two grid cells long. In the 909-unit country package 68 units have a reach shorter than a
fifth of `sqrt(A)` (58 of them at the domain edge, for example the Danube exit unit: 0.28 km in 409 km2), which left
them almost no floodplain (`flood_land::floodplain_length_km`). Reconnection and polders share the strip. There is no
floodplain map in the package; a height-above-river analysis of the DEM would replace the strip.

## 4. Game action

`Action::Floodplain { unit, hectares, polder }`, kind `floodplain` or `polder` in the GDScript API.

| | Reconnection | Polder |
|---|---|---|
| Project | `floodplain_restoration`, 1 unit = 1 ha | `retention_polder`, 1 unit = 1 Mm3 |
| Cost | 50,000 EUR/ha (10,000 to 100,000); the Bavarian Danube setbacks cost about 10 MEUR per Mm3 of retention (Bavarian Landtag Drucksache 17/1520, 2014, answer 8), 100,000 EUR/ha at 1 m | 4 EUR/m3 (3 to 5, same source: controlled Danube polders) |
| Build time | 8 seasons | 12 seasons |
| Refusals | no flood record for the river; below 5 ha; above the restorable floodplain left (reconnected, diked or ordered) | the same with 10 ha minimum |
| Ecology | the floodplain element and the fields of the corridor, over six years (`river-restoration.md`); the quote names the status to expect | none |
| Interest groups | environmental groups +10, farmers -4 target points per percent of the player's area reconnected | farmers -3 per percent |

The effect of every working project is applied each season (`Campaign::apply_flood_land`), scaled by its condition: a
neglected polder holds less. Previews apply the order as if finished and show the highest and lowest daily flow of the
unit. The inspector of the land-cover view shows the connected area, the stored water and the flooded days.

## 5. Floodplains view and habitat indicator

The map view Floodplains (`sim/upstream-godot/src/floodplain_views.rs`, `floodplains` in `regions/common/views.toml`;
`docs/modules/views.md`) shows per unit:

| Level | Needs | Shows |
|---|---|---|
| 1 Works and river survey | always (with player actions) | reconnected floodplain, retention polders, restorable floodplain still diked (the strip of section 3 less the works) |
| 2 Flood mapping | `surface_water_mapping` or `hydrological_model` | the reconnected floodplain coloured by how often it floods (under 5, 5 to 30, over 30 days a year; display classes), the habitat indicator in the legend statement and the inspector |

Flooded days a year: the store counts the days that end with water on it (`Floodplain::flooded_days`) and the days
stepped since it was made (`Floodplain::days`); `flooded_days_per_year = flooded_days * 365.25 / days`, given once
a season (90 days) has passed. New parameters (a larger order, a lower condition) keep both counters.

**Habitat indicator** (game indicator): reconnected hectares times flooded days a year, in hectare-days of flooding a
year. It combines the two things the simulation computes, the area the river may flood and how often it does; it is
not a habitat model and the view says so in its legend and inspector. It ignores species, vegetation, the duration,
depth and season of single floods, groundwater levels and water quality. Polders are left out: they flood about once
a decade and are farmed in between. The interest-group approval of reconnection (section 4) stays the only effect of
habitat on the game.

There is no floodplain map: the cells are drawn on the lowest display cells of the unit (the valley floor beside the
river), as many as the area's share of the unit (at least one), as in the Wetlands view. Units abroad show no
restorable floodplain (the player cannot reconnect a neighbour's river); their own stores would still show. The
restorable floodplain needs the flood statistics: with player actions from the campaign, in a landscape-only package
(no demand tables, for example the Oetztaler Ache) from the same rules (`[flood]` of `regions/common/actions.toml`,
`flood_land::restorable_floodplain_all`), computed when `UpstreamSim.start_load` gets the regions directory. Inspector
rows: reconnected area and its share of the
unit, polder, restorable area (still diked, of the whole strip), and at level 2 the flooded days (mean a year, days
counted) and the habitat indicator.

## 6. Tests

`floodplain.rs`: water balance and bounds over 400 days; nothing below the threshold; a polder holds the outflow at its
opening flow until full (analytic); the return is the linear reservoir `S (1 - exp(-1/T))` and never lifts the river above
the threshold; seepage and evaporation over the flooded area; a smaller store returns the excess. `river.rs`: a floodplain on
a headwater lowers the outlet peak and keeps the network balance. `landcover/basin_tests.rs`: basin balance with floodplain,
polder and changes during the run in both groundwater modes; a floodplain lowers the outlet peak and raises the aquifer
recharge. `actions/flood_land_tests.rs`: peaks, flood repair and aquifer head with floodplain and polder in the game loop;
limits and reasons; preview; `the_floodplains_view_shows_reconnection_flooding_and_the_habitat_indicator` (areas, flooded
days a year, indicator = area times flooded days, classes and rows by level). `the_floodplain_strip_runs_along_at_least_the_radius_of_the_unit`,
`the_flood_record_cache_and_the_landscape_only_floodplain_match_the_campaign`. `floodplain.rs`:
`flooded_days_per_year_count_the_days_with_water`. `flood_cache.rs`: bit-exact round trip, key changes with the record
years and the package files; the game reads a matching shipped cache and writes a miss only to the user cache, never
into the package. `floodplain_views.rs`: indicator, frequency classes, cells.
`landscape_checks.gd` (smoke): quote, order and the works in the unit facts on both packages, then the Floodplains view
at level 2 (flooding classes, the indicator called a game indicator, the inspector rows).

## 7. Limits

- Daily step: a wave that passes a reach within hours is lumped into its daily mean; the attenuation of a sharp peak is
  underestimated, that of a long flood about right.
- No floodplain map: the restorable area is a strip by hydraulic geometry, the depth one value per kind.
- The share `a` and the seepage are game values; the habitat gain is an approval effect and a map indicator (area times
  flooded days), not a simulated ecology.
- Polders open at a fixed return period; no forecast-based operation.

Since 2026-11-25 the habitat indicator is replaced by the floodplain element of the ecological status
(`docs/modules/ecology.md`): the Floodplains view points to the Ecology view, and its inspector shows the element's class;
the indicator remains only for a game without the ecology model.
