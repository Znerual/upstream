# Map views and fog of knowledge (front end)

Code: `sim/upstream-godot/src/views.rs` with `views/` (`table`, `frame`, `appearance`, `lakes`, `ice`),
`knowledge_state.rs`, `geology.rs`, `views_godot.rs`; GDScript `frontend/scripts/views.gd`,
shader `frontend/shaders/terrain_view.gdshader`. Data: `regions/common/views.toml` (embedded
with `include_str!`, like the station and knowledge tables). Design context: `docs/design.md`
sections 3.4 and 4, `docs/modules/observe.md`.

The map no longer shows the true model state. Every view has detail levels that grow with the
owned knowledge nodes and the stations in the monitoring network. The numbers on the map come
from `upstream_sim::observe` (measured readings with their sigma, estimates flagged) and from
`KnowledgeTree::band_width`; the true state is read only for what can be seen from the ground
(snow cover) and as the centre of a model estimate (below).

## View table (`views.toml`)

A view has a measurand (the readings it shows), a band quantity (`band_width` of model levels), a
legend range and ramp, and levels 1, 2, ...; level 0 (locked) is implicit. The level in force is
the highest whose requirements hold: all `nodes` owned, one of `nodes_any` owned, one station of
`stations_any` placed. `View::resolve` also returns the text of what the next level needs
("needs: Groundwater monitoring wells, a station: Groundwater monitoring well"). `ViewTable::validate`
checks every id against the knowledge tree, the station types and the measurands.

| View | Level 1 | Level 2 | Level 3 | Level 4 |
|---|---|---|---|---|
| Terrain | always | | | |
| Rivers and flow | rivers seen (no values) | discharge at gauges, estimated along the network (stream gauge) | model field (hydrological_model + gauge) | |
| Snow | snow cover seen | snow water equivalent, model (rain_gauges, weather_stations) | with satellite mapping (surface_water_mapping) | |
| Soil moisture | locked until a soil-moisture satellite stands | satellite product per unit | assimilated (hydrological_model) | |
| Geology | dominant class per unit (nmhs) | 1:500,000 map at display resolution, karst share, aquifer class (nmhs + geophysics) | | |
| Groundwater | qualitative statement | wells measured, interpolated elsewhere (groundwater_wells + a well) | unit field from the model node (hydrological_model) | display-resolution field, low uncertainty (+ pumping_tests, geophysics, a well) |
| Lakes and reservoirs | water surfaces always visible | storage and level with a level gauge or SWOT-class altimetry | | |
| Springs | karst share per unit (nmhs) | spring discharge with spring gauges, estimated for other karst units | | |
| Water quality | locked until a laboratory stands | TDS where sampled, estimated along the network | | |
| Nitrate, Faecal bacteria, River temperature | locked until a laboratory stands | nitrogen (shown as mg NO3/L), faecal coliforms, water temperature where sampled, estimated along the network | | |
| Soil frost | locked until a soil-temperature station stands (unlocked by weather_stations) | probes measured, estimated elsewhere (soil_temperature_station) | frost index per unit from air temperature and snow (weather_stations + hydrological_model) | probes plus index (sigma x 0.6) |
| Land cover | class shares of every unit (map data, always) | | | |
| Glaciers | area share of the unit (always) | ice volume (nmhs) | glacier darkening: late-summer bare-ice albedo from Landsat and Sentinel-2 (nmhs + surface_water_mapping; package file `glaciers/ice-albedo.csv`, display only) | |
| Health | death registry: cholera deaths per 100,000 per unit, one season late, no cases (always) | cholera cases per 100,000 of the last season with the deaths (health_surveillance); units at the declaration threshold of `rules.toml [cholera]` get an epidemic marker (`sim/upstream-godot/src/health_view.rs`, `frontend/scripts/health.gd`) | | |
| Water use | water use of the settlements per unit, public supply (census and supply statistics, solid) plus household wells (estimated, hatched by their uncertainty), always; the towns are drawn and coloured by it (`docs/modules/sites.md`) | | | |
| Wetlands | wetlands of the land-cover map and the player's drained and restored area (always) | plus the restoration potential (nmhs or surface_water_mapping) | storage state of the wetland cells, model estimate (plus hydrological_model) | |
| Floodplains | reconnected floodplain, retention polders and the restorable floodplain still diked (always, with player actions) | how often the reconnected floodplain floods (flooded days a year in three classes) and the habitat indicator, reconnected ha times flooded days a year (surface_water_mapping or hydrological_model) | | |

The settlement and industry models (`docs/modules/sites.md`) are drawn in every view; the quality views
emphasise the industry and colour it by the value of the view at its discharge point, so what the player
knows decides the colour. Emphasised sites stand on a dark plate with a light rim (`site_mask` of
`terrain_view.gdshader`).

A view can bring its own legend key (`Legend::key`, label and hatching per swatch) when solid and
hatched mean something else than measured and estimated; the water use view uses it.

The inspector's "Tap water" row of the quality views follows the same rules: the season mean nitrate
and the compliance are shown only with a laboratory (a station type that measures nitrogen) in the
unit, as a measurement with that station type's error and counted over its samples; otherwise the
row says "not measured".

The Soil frost view and its data are described in `docs/modules/soil-frost.md`, the Wetlands view in
`docs/modules/wetlands.md`, the Floodplains view in `docs/modules/floodplains.md` (section 5).

The Floodplains view (`floodplain_views.rs`) is a class map like the Wetlands view: the floodplain cells lie on the
lowest display cells of a unit, because the package has no floodplain map. Its habitat indicator is a game
indicator, not a habitat model: reconnected hectares times the flooded days a year of the floodplain store, in
hectare-days a year; the legend statement and the inspector say so. The restorable floodplain comes from the flood
statistics of the player actions (`Game::facts`, filled by `Campaign::publish_facts`); a landscape-only package gets
it from the same rules at load (`UpstreamSim.start_load(dir, regions)`). Without either the view is left out
(`view_info(...)["available"]`).

The inspector of the water use view also has a "Building code" row: the water-saving building code in force, its
compliance and cut, the household demand of the unit after the laws, and for a unit abroad that the law does not
apply (`landscape_views::building_code_row`, `docs/modules/society.md`).

Sources of a level: `visible` (no numbers), `static` (region data), `qualitative` (basin statement),
`stations` (observation readings only), `model` (readings where stations stand; elsewhere the
smaller uncertainty of the observation's estimate and the model estimate).

Model estimate: value = true value + deterministic normal error (seed, season, view, unit) with
standard deviation `sqrt((prior_rel v)^2 + prior_abs^2) * band_width(quantity) * sigma_factor`.
Groundwater: prior 40 m, so wells (0.5), pumping tests (0.7) and geophysics (0.7) give 20 m, 14 m and
9.8 m. This is a stand-in for a separate player state (see open issues in the final report).

## Uncertainty drawing

A view texel is `[value 0..1, amount 0..1, kind, inside]` (`views/appearance.rs`). `amount =
u / (u + 0.05)` with `u` the half width of `value +- sigma` on the legend scale; the shader
desaturates by `0.85 amount` and draws diagonal hatching with that amount for estimated and
model cells. Measured cells are solid, unknown cells grey with full hatching. The legend key says
measured, estimated, unknown.

## Geology data (package files)

`export_package --aquifer-table regions/austria/lithology_aquifer.csv` (with `--karst-table`)
adds to the package: `lithology.u8` (class per display cell by majority vote of the 25 m raster,
255 none), `geology.json` (class table: name, karst share, log10 conductivity, specific yield) and
`unit_geology.csv` (dominant class, its share, area-weighted aquifer values per unit).

## Lakes

The model has no lake outlines. `views/lakes.rs` draws a water body as a disc of its
`reference_area_m2` in the lowest display cell of the unit that holds it
(`UpstreamSim.lake_surfaces()`); the water bodies come from the basin
(`river.waterbodies`), so reservoirs added by the player appear. A region with polygons would
replace `lakes::surface`; suitable sources are HydroLAKES (CC BY 4.0) or the national
hydrography, rasterised or simplified offline.

## Glacier ice

The glacier layer holds the ice area per unit, not its outline. `views/ice.rs` draws it on the highest
display cells of every glacier unit: the share `ice area / unit area` of the unit's cells, highest first,
the last cell with the fractional remainder (`UpstreamSim.ice_cover()`, one value per display cell). The
terrain shader mixes the plain terrain colour towards ice (`ice_cells`) before a view is applied, so the
ice shows in the Terrain view and wherever a view draws the terrain itself (visible levels); views with
values draw over it. The ice follows the model state, so it retreats uphill as the glaciers shrink.

## Research window

`research_info.rs` joins the knowledge tree and this table into what each node gives the player:
the station types it unlocks, every view level that needs the node (or a station type the node
unlocks), with what else that level needs, the feature tags that have a player text in
`[features]` of `knowledge_tree.toml` (the others are placeholders for later modules), and the preview
bands it narrows. `UpstreamSim.research_info()` returns these per node with the tier name
(`[tree] tier_names`) and the prerequisite ids; the research window (`action_panels.gd`) groups the
nodes by tier, marks owned and missing prerequisites and lists the unlocks compactly, with the full
lines as tooltip.

## Knowledge state API (`knowledge_state.rs`)

`Game.knowledge: Knowledge` holds the tree, the owned nodes, the `Network`, the run seed and the
last `Observation`. Methods: `grant_node(id)`, `owned_nodes()`, `owned()`, `owns(id)`,
`add_station(type, Location, reference)` (type must be unlocked by an owned node), public
`network` for `set_type` and `maintain`, `station_types_present()`. The game calls
`Knowledge::observe(&truth)` after every simulated season (`Game::advance_season`); the true
state of the season stays in `Game` (`last_truth()`, not for display).

## Development setup

Environment variables read when the package loads: `UPSTREAM_SEED`, `UPSTREAM_DEV_PRESET=a,b`
(`[dev.preset.*]` of `views.toml`: `none`, `frost`, `gauges`, `wells`, `survey`, `groundwater_model`,
`groundwater_full`, `geology_survey`, `weather`, `satellites`, `wetlands`, `springs`, `health`, `all`),
`UPSTREAM_DEV_NODES=id,id`, `UPSTREAM_DEV_STATIONS=type@unit|outlet|basin|spread:N`. Screen:
`UPSTREAM_VIEW=id`, `UPSTREAM_INSPECT=unit`. The Floodplains view shows the flooding with `UPSTREAM_DEV_PRESET=satellites`
(or `wetlands`, `all`).
