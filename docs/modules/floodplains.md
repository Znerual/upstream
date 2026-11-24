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
Mandatory costs) through the simulated peaks, with no discount anywhere.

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

The flood statistics are the Gumbel fits of the game's own annual maxima (`actions/costs.rs`), so thresholds and the flood
damage refer to the same hydrology.

**Restorable floodplain** of a unit: a strip along its reach, `width = 15 * sqrt(mean annual flood in m3/s)` metres times
the reach length, at most 8 percent of the unit area (downstream hydraulic geometry: channel width grows with the square root
of the flow, Leopold and Maddock 1953, USGS Professional Paper 252; the coefficient is a game value: about 210 m for a river
with a 200 m3/s mean annual flood, 30 m for a brook with 4 m3/s). Reconnection and polders share it. There is no floodplain
map in the package; a height-above-river analysis of the DEM would replace the strip.

## 4. Game action

`Action::Floodplain { unit, hectares, polder }`, kind `floodplain` or `polder` in the GDScript API.

| | Reconnection | Polder |
|---|---|---|
| Project | `floodplain_restoration`, 1 unit = 1 ha | `retention_polder`, 1 unit = 1 Mm3 |
| Cost | 50,000 EUR/ha (10,000 to 100,000); the Bavarian Danube setbacks cost about 10 MEUR per Mm3 of retention (Bavarian Landtag Drucksache 17/1520, 2014, answer 8), 100,000 EUR/ha at 1 m | 4 EUR/m3 (3 to 5, same source: controlled Danube polders) |
| Build time | 8 seasons | 12 seasons |
| Refusals | no flood record for the river; below 5 ha; above the restorable floodplain left (reconnected, diked or ordered) | the same with 10 ha minimum |
| Interest groups | environmental groups +10, farmers -4 target points per percent of the player's area reconnected | farmers -3 per percent |

The effect of every working project is applied each season (`Campaign::apply_flood_land`), scaled by its condition: a
neglected polder holds less. Previews apply the order as if finished and show the highest and lowest daily flow of the
unit. The inspector of the land-cover view shows the connected area, the stored water and the flooded days.

## 5. Tests

`floodplain.rs`: water balance and bounds over 400 days; nothing below the threshold; a polder holds the outflow at its
opening flow until full (analytic); the return is the linear reservoir `S (1 - exp(-1/T))` and never lifts the river above
the threshold; seepage and evaporation over the flooded area; a smaller store returns the excess. `river.rs`: a floodplain on
a headwater lowers the outlet peak and keeps the network balance. `landcover/basin_tests.rs`: basin balance with floodplain,
polder and changes during the run in both groundwater modes; a floodplain lowers the outlet peak and raises the aquifer
recharge. `actions/flood_land_tests.rs`: peaks, flood repair and aquifer head with floodplain and polder in the game loop;
limits and reasons; preview. `landscape_checks.gd` (smoke): quote, order and the works in the unit facts on both packages.

## 6. Limits

- Daily step: a wave that passes a reach within hours is lumped into its daily mean; the attenuation of a sharp peak is
  underestimated, that of a long flood about right.
- No floodplain map: the restorable area is a strip by hydraulic geometry, the depth one value per kind.
- The share `a` and the seepage are game values; the habitat gain is an approval effect, not a simulated ecology.
- Polders open at a fixed return period; no forecast-based operation.
