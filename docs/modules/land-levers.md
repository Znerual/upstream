# Land levers: buffer strips, field drainage, peatland rewetting

Roadmap item 21 (`docs/design.md`, section 9). Code: `sim/upstream-sim/src/land_levers.rs` (equations and the
parameter table), the effects in `sediment/mod.rs` (`SedimentLayer::buffer_trap`), `quality/sources.rs` (buffer retention,
drained leaching, peat nitrate), `basin.rs` (`Basin::drainage`, `drain_capture`, `QualityLayer::shade_k`) and `ecology.rs`
(element riparian zone); game `sim/upstream-godot/src/actions/land_levers.rs` (levers per unit and season),
`land_levers_view.rs` (inspector rows, peat history), `actions/flood_land.rs` (buffer-strip order, quote, approval),
`frontend/scripts/flood_tool.gd`, `views.gd peat_chart`. Tables: `regions/common/land_levers.toml` (removal curves, shade,
drain capture, peat factors), `regions/common/landscape.toml` (`[buffer_strip]` approval, `[drainage]` path and service
life), `regions/common/projects.toml` (`buffer_strip`), `regions/common/policies.toml` (`drainage_ban`). Validation:
`docs/validation/` (entry "Land levers on the Ybbs packages and the country"). Units: m, ha, km, mm, t CO2e and kg N a year.

## 1. Buffer strips (build action `buffer_strip`)

A programme per unit: wooded and grassed strips of 10 m on both banks of the streams beside fields. The streams are the
cells of the terrain grid with at least 1 km2 upstream area, the field banks those with a crop or grass cell among their
eight neighbours (`sediment::terrain::stream_banks`, written by `upstream-cli sediment prepare` as `stream_km` and
`field_bank_share`); strip area `= stream km x 1000 x 2 x field-bank share x width / 10^4` ha.

- **Removal** of what the fields deliver at the surface, by width `w`: `E = K (1 - exp(-b w))` with sediment K 90.9 %,
  b 0.446/m; nitrogen 92.0 %, 0.160; phosphorus 89.5 %, 0.157 (Zhang, Liu, Zhang, Dahlgren and Eitzel 2010, Journal of
  Environmental Quality 39, 76-84, table 2; 30 m remove more than 85 % of each). At 10 m: 89 % of the sediment, 73 % of the
  nitrogen, 71 % of the phosphorus. They act on the delivered sediment of the crop and grass groups (sediment layer) and on
  the surface delivery of N and P of the quality sources, times the share of the field banks planted; not on leaching to
  the groundwater, the channel sources or the karst.
- **Shade**: the equilibrium temperature of the reach is lowered by `1.5 K x planted share x field-bank share` (riparian
  vegetation "would be able to reduce water temperature by 1 to 2 degrees C" on the Pinka, Trimmel et al. 2018, HESS 22,
  437-456).
- **Ecology**: element riparian zone, shown on reaches with strips (EQR 0.6 plus 0.4 times the planted share of the field
  banks). It does not cap the class: the first rule (reaches with at least 20 % field banks capped at good without strips)
  fitted the NGP 2021 status of the water bodies worse than the element only where strips exist (training half weighted
  kappa 0.30 against 0.36, held-out half 0.25 against 0.32; `docs/validation`, riparian rule), because the field banks of
  the terrain grid (crop or grass beside the stream) cover nearly every reach and are no map of degraded banks. The strips
  improve the status through the nutrients, the fine sediment and the shade.
- **Cost**: 594 EUR per ha of strip and year, the OEPUL payment for grassed runoff paths from 2024 (AMA information sheet
  Erosionsschutz Acker, October 2025), and 2,000 EUR/ha for planting (estimate). **Approval**: farmers +0.02, environmental
  groups +0.08, rural communities and anglers +0.02 target points per percent of the player's field banks planted
  (estimates).

## 2. Field drainage and the drainage ban (law `drainage_ban`)

- **Extent**: the drained share of the farmland follows a path to 7.5 % (Austria had 195,000 ha of drained agricultural
  land about 2000, Feick, Siebert and Doell 2005; about 7.5 % of the farmland), laid from the 1950s to the 1980s (path an
  estimate): 2 % in 1950, 4 % in 1960, 6 % in 1970, 7.5 % from 1985. It approaches a higher target within 3 years and a
  lower one over the service life of drains, 30 years (25 to 40 years, secondary).
- **Water**: drains take `drain_capture = 0.5` (estimate; no published share was found) of the percolation of the drained
  land to the river on the same day (`land_levers::drain_flow_mm`), in the basin from the recharge of the aquifer (or from
  the lower zone without one); the water balance stays closed (test `field_drains_keep_the_balance_and_speed_up_runoff`).
- **Nitrate**: the same share of the nitrogen leaching of the fields (and of the peat) goes to the river as surface load
  instead of the vadose zone and the aquifer (no delay, no denitrification in the groundwater).
- **Law**: strictness `q` multiplies the target drained share by `1 - q`, so the drains fail over their service life; from
  strictness 0.34 on, the player's wetland drainage orders are refused. Costs and stances in `policies.toml` (farmers and
  rural communities oppose, environmental groups and utilities support; estimates).

## 3. Peatland rewetting (the wetland tool on peat soils)

- **Peat soils** per unit from the GLWD v2 peatland classes 22 to 25 (Lehner et al. 2025, ESSD 17, 2277-2329, CC BY 4.0;
  GLWD reads as potential or natural extent, `wetlands.md`;
  `wetlands extent --pct`, `peat/units-<n>/peat.csv`, package `landscape/wetlands/peat.csv`). Peat outside the wetland of the
  start counts as drained in the farmland share of the unit (grassland and cropland by their shares); under forest and other
  land it is taken as undrained. Austria has 43,973 ha of peatland (Umweltbundesamt REP-0988), the Ybbs above Opponitz 4.9
  km2 and the Ybbs at Greimpersdorf 5.4 km2 of GLWD peat.
- **Lever**: restoring wetland with the wetland tool on such a unit rewets its drained peat (the quote names the change).
  The wetland store, its storage and evaporation are those of `docs/modules/wetlands.md`.
- **Emissions** per ha and year (IPCC 2013 Wetlands Supplement, tables 2.1 to 2.5 and 3.1 to 3.3, pre-publication text,
  GWP100 of AR5): drained grassland 29.5 t CO2e (CO2 6.1 t C, CH4 16 kg, ditches, N2O 8.2 kg N, DOC), drained cropland 37.7
  t CO2e, rewetted nutrient-rich peat 10.8 t CO2e (mostly methane). They are an account of the unit and the country (the
  inspector, the chart, `Campaign::peat_emissions_t`). The change by the player's wetland orders against the land of the
  start (rewetted drained peat; mapped wetland on peat that the player drains counts as drained instead of wet,
  emitting the rewetted factor before) enters the country's emissions in the climate layer
  (`Campaign::peat_change_t`, `ClimateGame::set_land_change_mt`, `docs/modules/climate-game.md`); the quote of a
  wetland order names it.
- **Nitrogen**: drained peat leaches 27 kg nitrate-N per ha and year (Tiemeyer and Kahle 2014, three years 19, 35, 26;
  secondary), rewetted 1 (not detectable ten years after rewetting at the Ahlenmoor; secondary), added to the leaching of
  the quality sources.

## 4. In the game

- Build tool **Buffer strips** (top bar, Build), with the strip area of the unit and the effect in the quote.
- Law **Ban on new field drainage** in the section "Land, fields and roads" of the law window.
- Inspector rows: nitrate and water-quality views (strips with their nitrogen retention, field drains, peat nitrate),
  sediment view (strips with their soil retention), river-temperature view (shade), wetlands view (peat soils drained and
  rewetted, their emissions and nitrate, with the chart "Peat soils" of the emissions per season, t CO2e per year).
- The ecology view lists the riparian zone among the elements of a reach. The width of the strips also counts as corridor that is no
  longer farmed (`river-restoration.md`).

## 5. Tests

`land_levers.rs`: removal curve values of Zhang et al., more than 85 % at 30 m, retention by planted share; peat
emissions and nitrogen lower after rewetting; drain flow; table parsing. `basin.rs`: water balance with drains and faster
runoff. `quality/sources.rs`: strips lower surface N and P, drains move leaching to the river with the total kept, peat N.
`sediment/tests.rs`: strips hold back field sediment only. `sediment/terrain.rs`: stream length and field banks.
`ecology.rs`: the riparian element shows the planted share and never caps the class. Game (`actions/land_levers_tests.rs`): strips reach the
sediment layer, the quality chain and the shade, with approval and rows; the drainage ban lowers the drained share slowly and
refuses wetland drainage; rewetting peat lowers its emissions and nitrate; the measurement on the packages (ignored).

## 6. Limits and open points

- The drained share is national (no Austrian drainage map; the EGU 2025 abstract on Lower Austria says the extent "remains
  largely unknown"), the drain capture an estimate; field drains are applied with an aquifer or without land-cover tiles
  only.
- The strips act on surface delivery only; their effect on bank erosion (part of the channel source of the sediment
  layer) is not modelled, so the sediment loads of Alpine rivers hardly change.
- Only the player's change of the peat emissions enters the climate layer (the national path without land use does
  not hold them); nutrient-poor bogs, forest on peat and the slow subsidence of drained peat are not separated.
- The costs of rewetting (opportunity cost 580 to 2,030 EUR/ha and year in Germany, Domke, Gocht and Grethe; MoorFutures 35
  to 67 EUR/t CO2e) are those of the wetland order of the land-use project, not a separate price.
