# Map views and fog of knowledge (front end)

Code: `sim/upstream-godot/src/views.rs` with `views/` (`table`, `frame`, `appearance`, `lakes`, `ice`),
`knowledge_state.rs`, `geology.rs`, `views_godot.rs`, `borders.rs`; GDScript `frontend/scripts/views.gd`, `chart.gd`,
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
legend range and ramp (with `range_follows_data = true`, set for nitrate, water quality and river
temperature, the top of a linear range rises to the next round value, 1, 2, 2.5 or 5 times a power
of ten, above the highest unit value shown, so values above the table range keep distinct
colours and the legend names them), and levels 1, 2, ...; level 0 (locked) is implicit. The level in force is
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
| Sediment and turbidity | locked until a laboratory stands | season mean suspended sediment (mg/L, log scale) where sampled, estimated along the network; the inspector adds soil loss, sediment into the river, soil care, reservoir capacity left and raw-water turbidity (`sediment_view.rs`, `docs/modules/sediment.md`) | | |
| Soil frost | locked until a soil-temperature station stands (unlocked by weather_stations) | probes measured, estimated elsewhere (soil_temperature_station) | frost index per unit from air temperature and snow (weather_stations + hydrological_model) | probes plus index (sigma x 0.6) |
| Land cover | class shares of every unit (map data, always) | | | |
| Glaciers | area share of the unit (always) | ice volume (nmhs) | glacier darkening: late-summer bare-ice albedo from Landsat and Sentinel-2 (nmhs + surface_water_mapping; package file `glaciers/ice-albedo.csv`, display only) | |
| Health | death registry: cholera deaths per 100,000 per unit, one season late, no cases (always) | cholera cases per 100,000 of the last season with the deaths (health_surveillance); units at the declaration threshold of `rules.toml [cholera]` get an epidemic marker (`sim/upstream-godot/src/health_view.rs`, `frontend/scripts/health.gd`) | | |
| Water use | water use of the settlements per unit, public supply (census and supply statistics, solid) plus household wells (estimated, hatched by their uncertainty), always; the towns are drawn and coloured by it (`docs/modules/sites.md`) | | | |
| Wetlands | wetlands of the land-cover map and the player's drained and restored area (always) | plus the restoration potential (nmhs or surface_water_mapping) | storage state of the wetland cells, model estimate (plus hydrological_model) | |
| Ecology | ecological status class of every reach after the WFD, estimated from the pressures; inspector with the limiting element (always, `ecology_views.rs`, `docs/modules/ecology.md`) | | | |
| Hydropower | plants of the region and the player's, sized by capacity, units washed by the state of the river at the plant (residual flow, peaking; always, `hydro_views.rs`, `docs/modules/hydropower.md`) | | | |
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

The weather of the season plays over every view after Next season (rain, snowfall, cloud, strong wind, storms hour
by hour, flash floods and hazards marked): `docs/modules/weather-map.md`; the view list switches it under "Over the
map".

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

## National borders

Code: `pipeline/border_lines.py` (package file), `sim/upstream-godot/src/borders.rs` (loader and distance field),
`frontend/shaders/terrain_view.gdshader` and `main.gd apply_borders` (drawing), checks `border_checks.gd` and
`pipeline/tests/test_border_lines.py`.

The map draws the border of the player's country, and the borders between two neighbours where the map shows
foreign land, as a line on the terrain in every view: over the land colouring, the foreign hatching and the
selection tints, below the labels and site plates (separate geometry drawn later). The player's border is a dark
magenta core (about 3 px) in a light halo (about 7 px); a border between neighbours is a thinner grey line in a
fainter halo. The widths are in screen pixels at every zoom.

- **Package file** `borders.json` (display step of `build_region.py` and `build_country.py`, after the display
  terrain): `{format, player, sources, lines: [{kind: national|foreign, countries, points}]}`, points in
  display-grid cells (x east, z south, from the upper-left corner of `terrain.json`), simplified to a quarter of a
  cell and clipped to the grid. A catchment package holds only the part of a border inside its map: the Ybbs maps
  lie inside Austria and have no line; the Oetztal map has 73 km of the Italian border along the main ridge; the
  country map 2,450 km of national border in 11 lines (Germany, Czechia, Slovakia, Hungary, Slovenia, Italy,
  Switzerland, Liechtenstein, and the Jungholz part) and 757 km between neighbours in 11 lines.
- **Sources.** The player's territory is the union of a polygon layer named in `[border]` of the region table, for
  Austria the municipality boundaries of Statistik Austria on 1 January 2026 (they follow the BEV cadastre;
  CC BY 4.0, commercial use with attribution; 83,879 km2). The neighbours and the borders between them are Natural
  Earth admin-0 1:10 million (public domain), the source of the owner grid (`docs/modules/country.md`, 1.1). GISCO
  boundaries are excluded by their download terms; VG250 (dl-de/by-2.0) and RUIAN (CC BY 4.0) would allow
  commercial use but cover only Germany and Czechia, so the borders between neighbours stay on Natural Earth.
  Every run of the national outline is labelled with the nearest neighbour polygon; a border between neighbours
  is cut where it enters the player's territory and joined to its outline where Natural Earth puts the tripoint
  off it. The About window lists the sources.
- **Drawing.** `Borders::distance_field` gives, on a grid of 2 to 8 texels per display cell (at most about four
  million texels; 4 on the country map), the distance in cells to the nearest national and foreign line, capped
  at 8 cells. The terrain shader samples it with linear filtering and divides by the cells per pixel from the
  screen-space derivatives of the cell position, so the line keeps its width at every zoom and lies on the
  relief without z-fighting.
- **Stale packages.** `border_lines.py` belongs to the display code of the manifest and the Natural Earth and
  territory shapefiles are its inputs, so new boundary data or code makes a package stale.
  `package_manifest::EXPECTED_OUTPUTS` lists `borders.json` for the section `display`: a package exported before
  the borders existed is stale as well and is offered for re-export.

## The land around the map

Code: `pipeline/continent_map.py` (data), `frontend/scripts/continent.gd`, `frontend/shaders/continent_sheet.gdshader` and
`continent_lines.gdshader` (drawing), `terrain.rs margin_fade` (transition), check `continent_checks.gd`.

The map of a package lies on a drawing of Europe with coasts, seas, large lakes, the larger rivers, the borders of the
countries and the names of countries, seas, rivers and cities. It is for orientation only: no view colours it and nothing
in the simulation reads it.

- **Data.** `regions/common/continents/europe.json` (lines and names, km in EPSG:3035) and `europe-water.png` (signed
  distance to the shore, 2.5 km a pixel), about 1 MB together, committed. Source: Natural Earth 1:10 million (public
  domain), simplified to about 5 km (rivers finer). Rebuild with
  `uv run -q --project pipeline python -I pipeline/continent_map.py` after `pipeline/raw_fetch.py` has the layers of
  `raw_sources.toml`. A package finds its continent by its coordinate system; without one it keeps the plain paper.
- **Borders are those of today** in every year of the campaign, as the national borders above: the drawing does not
  follow the history (Czechoslovakia, Yugoslavia, the Soviet Union, the two German states).
- **Transition.** `margin_fade` is 0 in the catchment and 1 at the edge of the display grid. The terrain shader lowers the
  relief to the sheet by it and blends its colour into the paper, so the rectangle of the package does not show.
- **Names** are placed with the names of the basin (`sites.gd`) and give way to them; each kind and rank has a largest
  height of the view. Beyond 2.6 times the first view (`FAR_ZOOM`) the names of the basin disappear, and a catchment gets
  its own name in red at its place in the continent.

## Transport links

The layer "Transport" stands under "Over the map" in Map views, in games that run the economic model with a package that has the folder `transport/` (`docs/research/transport.md`). Files: `frontend/scripts/transport_map.gd` (layer), `sim/upstream-godot/src/transport_api.rs` (accessors), `sim/upstream-game/src/economy2/transport/view.rs` and `detour_view.rs`.

- **Lines.** Corridors between places: a road is a full stroke, a railway a thin stroke with sleepers, the Danube a wash of water. Links abroad are paler. The places come as longitude and latitude; the accessor turns them into ETRS89-LAEA (EPSG:3035), so the layer needs a package in this reference system. The lines are drawn over the map at the same width at every scale.
- **Closed links.** Red, broken when the link is open again at the end of the season. A sign in the middle names the cause, and beside it stand the days left, or the days that it was closed. Avalanches and avalanche danger share a sign; the words name them apart.
- **Slow links.** Snow slows a line until the winter service has cleared it. Such a line is open, so it is not red: it has a violet wash, wider from 4 and from 10 days. The three with the highest cost carry their days and their speed. A line that snow blocked for some hours has the sign and the hours, and no red stroke (`ClosedLink::is_brief`: cause snow, one day at most). It counts as a closed line nowhere: not in the headline, the Trade tab, the page Why, the season report or the newspaper.
- **Detours.** An ochre band under every link that carried at least 5 thousand t more than without the closures. It is wider from 50 and from 200 thousand t. A link whose tonnes are too uncertain has the narrow band whatever the model says.
- **Panel.** Number of closed lines, key, number and speeds of the slow lines, number of the blocked ones, the list of closed and slow lines on demand, a link to the page Why, and the line that this is a graph and that closures are drawn by chance. It gives way to the build panel.
- **Under the mouse** a link names its places, length, freight and closures, and for a slow line days, speed and capacity. Links with less than `effect.shown_kt` a year say that their freight is too uncertain to be shown. A link that avalanche danger can close says so (`snow`, from the column `avalanche` of `links.csv`).

- **Below avalanche paths.** With the avalanche tables of a package the lines in `avalanche_links` have short strokes on one side, like the foot of a slope. It says where a line lies and nothing on closures: snow closes a line by the rule of the transport model.

The freight is that of recent years, so nothing is drawn before the year of the table of the industries (`structure_year`). In a year of the record the panel says that the closures change nothing.

The layer reads its data through the cache of the Economy window, once a season and only while it is on. Nothing in a save depends on it.

**Readings.** Buttons at the top of the panel change what the lines show; "Closures" is the one described above. The other two need the travel of persons (`economy.md`, section 5e) and say in one line when the game does not simulate it. Code: `frontend/scripts/travel_map.gd`.

| Reading | Width | Colour |
|---|---|---|
| Traffic load | persons a day, wider from 5,000, 20,000 and 50,000 | share of the capacity in use: free, dense from 60 %, full from 85 % |
| Condition | the same for all | good, fair below 65 of 100, worn below 45 |

**Fullest trains.** In a game with the flat-rate tickets the fold "The fullest trains" of the tab "Travel this season" lists the railway lines with the largest share of their seats taken; a click on a line opens the reading "Traffic load" with its figures (`frontend/scripts/tickets.gd`; `economy.md`, section 5e).

- A line whose traffic a rule fills is broken. A line abroad is a thin grey stroke, because its traffic is not known. Red stays with the closures.
- Under the mouse a line gives its main figure and what is uncertain about it. A click lists all figures, each with its basis: count, timetable, rule, estimate or simulated.
- A line that opened after the base year shows a range of persons, from half to twice the figure of the model. One of two tests on new lines was far too high (`docs/research/mobility-model.md`).
- The steps are chosen for the display. In a campaign from 2023 with seed 1, 25 of 135 lines at home are full and 31 dense in autumn 2024, 28 and 31 of 139 in autumn 2034; 8 and 9 of the full ones have no count.
- Nothing pays less than the full upkeep yet, so "Condition" shows the start value by the kind of line. The panel says so.

## Avalanche danger

The layer "Avalanche danger" stands under "Over the map" in games with the danger level of the snow model (`avalanche.md`). Files: `frontend/scripts/danger_map.gd` (layer), `danger_panel.gd` (day, country, bulletin). It reads the `avalanche_*` accessors once a season and only while it is on; nothing in a save depends on it.

- **"2 to 3".** A region near the limit between the levels 2 and 3 (`avalanche_between`) has a wide badge "2–3" in both colours, the colour between them on the map, a class of its own in the strip, the key and the counts, and the name "Moderate to considerable danger" in its bulletin. The details say what it means and which level the official bulletins had more often. A save does not hold the marks: after a load the season shows single levels, and the panel says so.
- **Regions.** Every warning region has the colour of its level inside its official outline (`avalanche/region_lines.json`): the colours of the European scale, green, yellow, orange, red (`Style.DANGER`), without steps between them, and the outlines as thin ink lines. Every region has its number, because green and red alone do not tell levels apart for everyone. Numbers that would cover each other stay away; the highest level goes first. All 140 regions appear, also the 9 that no unit counts to. A region without release terrain has no level and no colour.
- **How the areas reach the map.** `avalanche_region_areas` fills the outlines on a raster of four texels per display cell and side (exact to a quarter of a cell, as the outlines) and gives a point inside every region for its number and for the way to it. `views.gd set_find` takes the raster as `areas`; then a texel of `find_units` in the terrain shader is a region, not a unit. A click asks the raster, so it opens the region under the pointer also where a unit lies in several regions. Without outlines in the package the units take the colour of the region that holds most of their release terrain, and no line is drawn between regions.
- **Day.** A strip of the season, one column a day: the shares of the regions at each level, or the level of the chosen region. A click or a drag chooses the day. The layer opens on the first day on which most regions have the highest level of the season. While the weather of the season is replayed, the day follows it.
- **Bulletin of a region**, after a click on the map or on a name: level and the heights at which the danger is largest, the weather and the snow behind it (`avalanche_why`), and the days of the season at each level.
- **Simulated avalanches** (`avalanche_events`), in the details: their number on the day and in the season, for the country or the region, and a note on the test and on winters with too few. Nothing on the map shows them, and nothing without the law or in a save from before it.
- **Roads and railways** below avalanche paths, with the mark of the layer "Transport". The two layers take turns, so that no closed line looks like the result of a level.

- **Height of the panel.** It opens low, about 210 px, so that at 1440 x 810 the whole country lies free below it: day, strip, levels, the level with its heights, the note that it is no official bulletin, and one line with the share of days and "closes no line, causes no damage". This note follows the switches `release` and `damage` of the snow model through the accessors `avalanches_close_lines` and `avalanches_damage_works`: with a switch on, avalanches of the same model close lines, or damage works from level 3 on, and panel and page Why say so. "Details" unfolds the weather behind the level, the named regions, the weak parts and the full notes; the choice stays from region to region. The check holds the folded panel to 230 px in both languages.
- **Weak parts of the model** stand small, in the details, with their skill: the share of level 4 (too often until December 2023, 3.1 against 2.5 % of the region days, about right in 2024/25, too rare in 2025/26, 1.5 against 2.8 %); three winters that were never used before, January to April 2024, 2024/25 with level 3 or 4 on 21.0 % of the region days against 10.7 % in the bulletins, and 2025/26; the likely problem and the likely slope direction (`avalanche.md`, section 5). There is no compass rose, and the page Why names neither.
- **Saves from before the model.** The season played has no levels, and the panel says that the snow history is missing. When the next season began without its layers (`short_history`), the panel says that the levels of the first two to three weeks are too low. They are shown all the same.

The panel says in every state, in short while it is folded and in full in the details: simulated and not an official bulletin; the level matches the official ones on about 56 % of days (56.2 % of the region days of all states from November 2021 to December 2023, `avalanche.md`, "Figures the views may quote", to which `danger_window_checks.gd` holds the texts); it predicts no single avalanche (details only); with both switches off, as by default, it closes no line and causes no damage, because closures and avalanche damage follow rules of their own (`transport.md` in the research folder, `hazards.toml`). Seasons without levels (summer, most of autumn) say so.

## Charts

Every graph of the front end is the shared chart `frontend/scripts/chart.gd`, so all look and behave the same
(look: `docs/ui-design.md`, "Charts"):

- **Enlarge and zoom.** A click on a chart opens a copy in an overlay (about 80 % of the window, up to 9 y ticks).
  There the mouse wheel zooms the time axis around the pointer, a drag moves it, a double click or Reset zoom shows
  the whole range, and the y range follows the values in view; Escape or a click beside it closes it. Box charts
  enlarge without zoom. The key figures of the season report open their history over the seasons played the same
  way (`hud.gd open_figure`).

- **Axes.** The x-axis carries time labels and a title: years at round steps (1, 2, 5, 10, 20, 25, 50, 100), the
  first day of the months for a span under a year and a half, or the categories of a box chart (the seasons ahead
  of a preview). The y-axis title is the quantity and unit, "Population (thousands)"; tick values lie at 1, 2,
  2.5 or 5 times a power of ten with as many decimals as the step needs. A chart is created with
  `Chart.new(x label, y label, unit)`; `chart_checks.gd` fails on a `Chart.new` without them and the chart prints
  "CHART FAIL" when it enters the tree without them.
- **Y range.** The data with 4 % of air at each end. Zero is included when the series crosses it or comes within
  its own spread of it (smallest value at most the difference between largest and smallest, that is the series at
  least doubles); otherwise the axis spans only the data, so a town that grows from 21,000 to 25,000 people shows
  its growth instead of a flat line. Such an axis carries a break mark at its foot (two
  slanted strokes), and the hover box says "The axis does not start at zero". A zero line is drawn stronger.
- **Logarithmic axis.** `log_y` draws positive values so that equal heights are equal changes in percent (the index of the
  share market); the text beside the chart has to say so.
- **Reading values.** Hover shows a guide and a box with the time (or the season name) and the value of every
  series; markers label a year (the year of the map, the end of the weather record); end labels give the last
  value; two or more named series get a legend row (the preview stack names its two colours once in its heading).
  Ticks and axis titles are 12 px, chart titles 13 px, at the game's 1440 x 810 layout.

| Graph | Where | x-axis | y-axis |
|---|---|---|---|
| Population of a town | inspector of a settlement | Year (table years, map year marked) | Population (thousands, or people below 10,000) |
| Measured outlet discharge per season | Season tab | Year | Mean discharge (m3/s) |
| Outlet discharge per season, gauge record and model | Season tab, landscape-only package and developer mode | Year | Mean discharge (m3/s) |
| Daily discharge of the season | Season tab, developer mode | Date (months) | Discharge (m3/s) |
| Global mean temperature with range | climate window | Year (1950 to the horizon) | Global mean temperature (K above 1850-1900) |
| Emissions of the country | climate window | Year (at least ten years) | Emissions of your country (MtCO2e per year) |
| Expected effect of an action | build panel, preview | Season ahead | the series and its unit (for example Outlet discharge (m3/s)) |
| Soil loss of a unit per season | inspector of the Sediment view | Year | Soil loss per season (t/ha) |
| Reservoir capacity left | inspector of the Sediment view, units with a reservoir | Year | Reservoir capacity left (% of the original) |
| Emissions of the peat soils | inspector of the Wetlands view, units with peat | Year | Emissions of the peat soils (t CO2e per year) |
| Managed recharge | inspector of the Groundwater view, units with recharge works | Year | Water put into the aquifer (thousand m3 per season), one line per kind of work |
| Highest hourly peak of the season | inspector of the Rivers view, units with the hourly step | Hour of the day | Flow at the unit outlet (m3/s): hourly flow, daily mean, storm-water inflow and throttled outflow |

The budget, supply and health windows show meters (shares of a whole), not series over time.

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
