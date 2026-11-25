# Settlements and industry on the map

Code: `sim/upstream-godot/src/sites_export.rs` (selection, clustering, sizing, written into the
package), `sites.rs` (tables and procedural models), `sites_api.rs` (class `UpstreamSites`),
`landscape_views.rs` (view `water_use`); front end `frontend/scripts/sites.gd`,
`frontend/shaders/sites.gdshader`. Parameters: `regions/common/sites.toml`. Pipeline:
`pipeline/industry_download.py`, the `display` step of `pipeline/build_region.py`
(`display_sites`). Licences: `docs/verification.md`, section 10.

The map shows the towns and the industry as small low-poly models. They are landmarks in every
view, emphasised in the views that concern them, and clickable.

## Data

Python only converts formats; the selection and sizing is Rust (`export_sites`).

- **Settlements** (`landscape/settlements.csv`). The 25 m population grids of the catchment
  (GHS-POP epochs 1975 to 2020, `population/ghsl-<epoch>.bin`) are summed to blocks of
  `block_m` (100 m). Blocks with at least `min_block_persons` persons in any epoch are cores,
  cores within `gap_blocks` blocks are joined (8-neighbour components): one component is one
  settlement. The population of a settlement in a campaign year is the sum over its blocks of
  the population grid as `upstream-cli demand` computes it for that year (epoch blend times the
  factor municipal census over grid total, `sim/upstream-sim/src/population.rs`), so the
  settlements follow the censuses 1951 to 2023 exactly as the demand tables do, and the years are
  those of `demand/demand-<year>.csv` of the package. The water use of a settlement is its
  population times the public withdrawal per person of its unit from that table (households,
  trade, public industry and network losses). The centre is the population-weighted centroid of
  the newest epoch, the footprint an ellipse (semi-axes 2 sigma of the core blocks). The name is
  that of the municipality with most of the core; several settlements of one municipality share
  it (older tables numbered them, "Name (2)"; the loader drops the number). The largest one of a
  municipality in the last table year is its main settlement (`sites::mark_main`), the others are
  its hamlets. Columns: `id, name, municipality, unit, x, z` (display cells), `major_cells,
  minor_cells, angle_deg, pop_<year>..., demand_<year>...` (m3/day).
- **Household wells.** When the package loads, `Sites::load` reads the demand tables
  (`demand/demand-<year>.csv`) and gives every settlement its self-supply: its population times the
  `household_self_supply_m3d` per person of its unit, plus the connected share and the household
  use per person. Wells are not metered, so this volume is an estimate with a 1-sigma uncertainty of
  `SELF_SUPPLY_REL_SIGMA` (30 %, a display choice). `Settlement::water_at` gives public supply,
  wells, total, connected share and litres per person for any year.
- **Industry** (`landscape/industry.csv`), from the candidate list `sites/industry-candidates.csv`
  of the catchment (`industry_download.py`):
  - `factory`: CORINE class 121 polygons (industrial or commercial units, CC BY 4.0) of the survey
    years in `[landcover] change_years`. Polygons of different surveys closer than `merge_m` are
    one site; a site first seen in survey `s` stands from the middle between the previous survey and
    `s` (from the start if `s` is the first survey), one missing in the last survey ends in the
    middle after its last one. The size class 1 to 3 follows the area (`factory_size_area_ha`).
  - `plant`: HydroWASTE wastewater plants (the point source list of the quality module), size
    class from the persons served (`plant_size_persons`).
  - A site discharges if a river of the terrain lies within `river_reach_cells` display cells; the
    discharge point is the nearest river point (`out_x, out_z, out_unit`). Sites outside the unit
    network are dropped.
  - `factory`, source `eprtr`: facilities of the EEA Industrial Reporting database (IED and
    E-PRTR, CC BY 4.0) with reported direct releases to water (`eprtr_convert.py`, then
    `industry_download.py --eprtr`, then `export_sites --eprtr`). A facility joins the nearest
    CORINE polygon site within `eprtr_match_m` (the site keeps position, area and survey years, takes
    the name of the largest facility and the reported load) or stands alone without years. The
    inspector shows the reported nitrogen, phosphorus and oxygen demand of the latest reporting year
    (kg per year, marked when carried over from other years) and the population equivalent
    (the largest of BOD, N and P against 60, 11 and 1.8 g per person and day), which also sets the
    size class on the thresholds of the plants (the larger of area class and load class). The
    quality model reads the same facilities with their whole series (`docs/modules/quality.md`,
    section 8). **Status 2026-11-25:** the data come from the Zenodo copy of the EEA v16 tables
    (`docs/verification.md`, section 10); the display steps of `build_region.py` and
    `build_country.py` now pass the table to `export_sites --eprtr` as well (before, only the
    candidate list got the facilities, so their load stayed 0) and rebuild the candidate list when
    the table is newer than it.
  - Columns `bod_kg, n_kg, p_kg, cl_kg, load_year, estimated` of `industry.csv` are empty for sites
    without a report; packages from before them load unchanged.

Nothing is region specific: the tables of a region are inputs, the thresholds are in
`regions/common/sites.toml`. A package without `landscape/settlements.csv` has no layer.

## Sites abroad

A country package covers units abroad (`docs/modules/country.md`, 1.1). Their water demand comes from the
GHS-POP grid like everywhere, but the municipal tables that name the towns are the country's own and the
CORINE extract ends at the border, so before 2026-11-24 the units abroad had demand but no towns or works on the
map. They are visual and informative only: greyed and hatched like their units, labelled with the neighbour,
no player interaction (`docs/modules/society.md`, "Foreign units belong to the AI neighbour").

Data (`pipeline/sites_abroad.py`, format conversion only, into the population folder of the country; called by
the `display` step of `build_country.py` with `[display] sites_abroad = true`):

- `places.csv`: GeoNames `cities500` (CC BY 4.0), the populated places (feature class P) inside the grid with
  name, ISO country code, feature code, population and position in the grid's CRS.
- `nres-<epoch>.bin`, `nres.json`: GHSL GHS-BUILT-S R2023A non-residential built-up surface (`GHS_BUILT_S_NRES`,
  100 m, epochs 1975 to 2020, European Commission JRC, reuse with acknowledgement), m2 per grid cell, read as the
  GHS-POP grids are (the 100 m cell at the centre of a grid cell times the area ratio).

Selection (Rust, `sites_export.rs`; parameters in `regions/common/sites-country.toml`):

- **Towns.** The settlement clustering is unchanged and runs over the whole grid. A settlement whose core lies
  mostly outside the municipalities of the tables is named after the most populous place of `places.csv` inside
  its blocks, else the most populous within `place_radius_m` (3 km) of its centre; its code is the GeoNames id, so
  several settlements named after one place form a main town and its outlying parts (`sites::mark_main`).
  Sections, historical, abandoned and destroyed places (`places_skip`: PPLX, PPLH, PPLQ, PPLW, PPLCH) never
  name a town. Without a name it is left out (`only_named`). Since 2026-11-24 its population is the GHS-POP grid
  scaled to the municipal totals of the neighbour exactly as at home, which is what the demand table of its unit holds:
  the population tables carry the municipalities abroad (`pipeline/population_abroad.py`: Bavaria with GENESIS and
  Heft 451, Czechia with the CZSO censuses, one zone per country scaled with a population index for the other parts;
  `docs/research/foreign-population.md`, Implementation), marked by the column `country` of `zones.csv`. Such a
  municipality scales the population and takes part in the back-cast (the persons of the dropped blocks are spread
  over the kept blocks of the municipality), but it never names a town or a factory (`Zones` in `sites_export.rs`),
  and its blocks count as abroad for the estates. Cells in no municipality at all keep the grid total of the
  settlement's part there, concentrated in the kept blocks, as before.
- **Industrial estates** (`industry_abroad`, `[industry_abroad]`). Blocks outside every own municipality whose
  non-residential surface covers at least `min_share` (15 %) of the block and that hold at most
  `max_persons_per_m2` (0.02, one resident per 50 m2 of it) residents: industrial and commercial estates, not town
  centres. The 8-neighbour components of the cores of all epochs are candidates; a site stands in the epochs whose
  cores in it cover at least `min_area_ha` (40 ha; CORINE maps from 25 ha), from the middle between the epoch
  before and its first epoch (from the start when that is 1975) to the middle after its last one. Position: the
  surface-weighted centre of its cores in its last epoch; area and size class: theirs (`factory_size_area_ha`);
  name: "Industrial area near" the most populous place within `name_radius_m` (5 km). Source `ghsl-nres`, dates
  `built`. Like CORINE class 121 the class mixes industry and large commerce (logistics, retail parks); it has no
  sector and no reported load.

A cluster that crosses the border is named after the municipality holding most of its core; the part abroad counts
as one competitor, so where it outweighs every single municipality the cluster takes its largest place instead.
Before 2026-11-24 such a cluster was left out: the Rhine valley of Vorarlberg with the Swiss Rheintal (350,000
people in 2023) was missing from the country map and is now drawn as Dornbirn.

The front end shows a town abroad with its country, its population as an estimate from the grid, its water use as
a model estimate and its growth (`frontend/scripts/sites.gd`); an estate with its area, size class and the GHSL
epochs it appears in. Licences: `docs/verification.md`, section 14.

With the census of the neighbours (2026-11-24, later the same day): 432 towns in units abroad (317 German, 90 Czech, 12
Slovak, 11 Hungarian, one Italian, one Slovenian) hold 4.0 million people in 1951 and 6.6 million in 2023 (of 5.6 and 8.4
million in the units abroad). Munich is drawn with 982,000 people in 1951 (city 830,833 at the census of 1950 plus the
suburbs of its cluster) and 1.93 million in 2023; Augsburg 250,000 and 401,000, Regensburg 141,000 and 205,000, Brno 309,000
and 413,000 (`docs/validation.md`). Screenshots: Munich, Brno and Bavaria in 1951 and 2020 (`UPSTREAM_SITES_YEAR`), looked at
by eye: the towns abroad are smaller and more hatched (household wells) in 1951, the Bavarian towns show 15 % wells
against Austria's 48 % (connection rates by owner, `docs/modules/water-use.md`).

Result (country package, 2026-11-24, before the census abroad): 419 towns in units abroad (308 German, 86 Czech, 12 Slovak, 11 Hungarian,
one Italian and one Slovenian; a few are Austrian towns in units that belong to a neighbour by area), among them
Munich (2.03 million in the cluster in 2023), Brno (403,000), Augsburg (386,000), Regensburg (214,000), Ingolstadt
(131,000), Rosenheim, Landshut, Kempten, Sopron, Jihlava, Memmingen, Passau and Znojmo; and 160 industrial estates
(121 in German units, 29 in Czech units, six in Austrian units on their foreign side, such as the
Bratislava-Devinska Nova Ves works and Burghausen). The towns abroad hold 6.6 of the 8.3 million people of the
foreign units (79 %; the Austrian towns 68 % of the Austrian units), so the demand tables and the towns agree.

## Models

All meshes are built in Rust (`sites.rs`) as flat-shaded triangle lists with vertex colours, in
the palette of the terrain, one `ArrayMesh` per site (so a map with 120 towns is 120 draw calls;
buildings are not instanced because every one differs). The randomness is a SplitMix64 generator
seeded by the id of the site, so the models are the same in every run.

- **Settlement.** Houses with gable roofs, sheds at the edge, apartment blocks in the dense centre
  and a church (nave, tower, spire) in the centre. Candidate building sites form a jittered grid
  inside the footprint ellipse (spacing at least 1.6 cells), ranked from the centre outwards; the
  number of buildings is `population^0.62 / 1.5` (11 for 100 people, 48 for 1,000, 330 for
  20,000), so a growing town fills outwards and the buildings of an earlier year are the first
  ones of a later year. Blocks start at 1,200 people (a larger share and more floors as the town
  grows), the church at 250 people (a taller tower for larger towns). No building stands in an
  industrial yard.
- **Factory.** Yard, hall, a second shed from size 2, chimney with a white band, tanks (more for
  larger sizes) and, where it discharges, an outflow pipe that follows the ground to the river
  and ends in an outfall head. **Plant:** yard, small building, round clarifier basins
  (`size + 1`), pipe.
- Buildings are exaggerated against the 250 m cell (`SETTLEMENT_SIZE` 3, `INDUSTRY_SIZE` 2) so a
  house is about one cell wide at the default zoom. When the player zooms in, `sites.gd` shrinks
  the buildings (not their layout) down to 55 % and rebuilds the meshes; the models stand on the
  terrain surface of `Terrain::height_at` (each building on its own ground height, with its walls
  reaching down to the lowest ground under it).
- Parts the views recolour (roofs, tank tops, chimney caps) carry vertex alpha 0.5; the shader
  `sites.gdshader` replaces their colour by the view colour and can fade a model to grey.

## Visibility

| View | Towns | Industry |
|---|---|---|
| any other view | models as they are, the larger towns named (see Labels) | models as they are, labelled when zoomed in or hovered |
| Water use (`water_use`) | larger, on a plate, roofs coloured by their total water use (public supply and wells) on the view ramp (log scale 1 to 1000 m3/day), labelled with the total and the share of the wells | dimmed |
| Water quality, Nitrate, Faecal bacteria, River temperature | smaller and dimmed | larger (1.8 times), on a plate, roofs, tank tops and chimney caps coloured by the value of the view at the discharge point, labelled, with a ring and pin marker on the river at the outflow |

**Plates.** Emphasised sites stand on a dark plate with a light rim: `sites.gd` writes a mask with
one texel per display cell (the footprint ellipse of a town plus a margin, a disc around the yard of
a factory) and `terrain_view.gdshader` darkens the view colour under it (`site_plate`, 0.58) and
draws the rim along its edge. Pale models and roofs in the view colour stay visible on any fill,
and the fill colour still shows through the plate. The walls of emphasised models are lightened
(`emphasis` of `sites.gdshader`).

**Labels.** Only the main settlement of a municipality carries its name. A town is named when its
population is at least 300 (water use view 40, quality views 1,200) times the square of the zoom
ratio (camera size over the default), so zooming in names smaller towns; hamlets get a small grey
label (in the water use view their use) only below a zoom ratio of 0.6. Active industrial sites of
one name within 24 cells are one cluster with one label on its largest site ("... (3 sites)"); in
the quality views these labels come first, elsewhere they show below a zoom ratio of 0.45. The site
under the mouse always shows its own label. Every frame the labels are placed by priority
(hovered site, then industry in the quality views, then population): a label is hidden when its
screen rectangle overlaps a placed one, leaves the free map area or lies under a panel
(`layout.covered_rects`). The outlet gauge label takes part as a label of priority 1,500.

Fog of knowledge. The models and the census population are always visible: a town is known. The
colour of a factory comes from the frame of the view (`view_frame`): the cell at the discharge
point, with the uncertainty of the view (desaturated when estimated, grey when not known), so a
river that no laboratory samples shows the grey of an unknown value. The terrain colouring of the
view is as before. The view `water_use` is region data (source `static`, level 1, always
available): per unit the water use of its settlements in the current year, public supply plus
household wells. Population, connection and public supply are census and supply statistics
(solid); a unit with wells is drawn as estimated, hatched in proportion to the uncertainty of the
wells, and the legend has its own key for the two. The statement splits the total.

## Inspector

A click on a model (picked on the ground point, before the unit pick) opens the Inspector tab:
for a town the population in the current year (census), the connected share, the public supply
with its litres per resident and day, the household wells as an estimate with its uncertainty,
the total and the share of the wells, the household use per person and day, the growth over the
table years (a hamlet is named as the outlying settlement of its municipality); for an industrial site the kind, size class, area or persons served,
the unit it discharges into; then what the active view shows of the unit (the discharge unit for
industry) with its source and uncertainty, through `view_inspect`, so only what the player knows.
The source of an industrial site is named from `regions/common/site_sources.toml` (the `source`
column of `industry.csv` mapped to the name of the register; a source missing there shows its id).
`UPSTREAM_INSPECT_SITE=town:N|works:N` opens it in a screenshot run.

## History

Code: `sites_history.rs` (built-up history, plant dating, size steps), `sites_export.rs`
(`settlements_with_history`, `industry_with_history`), `population.rs` (`extent_ratio`,
`core_weights`), `sites.rs` (`settlement_mesh_at`, `Industry::state`, `industry_mesh_at`), front end
`sites.gd`, `views.gd` (legend, population chart), `sites.gdshader` (grow-in). Region tables:
`regions/austria/industry_history.csv`, `wastewater_plant_history.csv`, `site_history.toml`.

### Settlements before 1975 (back-cast)

GHS-POP starts in 1975. Before, the census population of a municipality would be spread over the
1975 pattern, suburbs included. The back-cast shrinks every settlement to its historic core:

1. **Built-up extent ratio.** A land-use reconstruction gives the built-up area per year: HILDA+
   GLOB-1.0-f (Winkler et al. 2021, Nature Communications 12, 2501; 1 km, yearly from 1899, class 11
   urban; CC BY 4.0), the years 1950 to 1975 in steps of 5. For every settlement the built-up area is
   counted in the box of its blocks plus `history_margin_m` (1,000 m); its ratio is the area of the
   year over that of 1975, shrunk towards the ratio of the whole raster with a pseudo-area of
   `history_prior_km2` (4 km2), since a village holds few 1 km cells:
   `ratio = (A_year + k ratio_region) / (A_1975 + k)`, clamped to [`history_min_ratio` (0.1), 1]
   (`population::extent_ratio`). Between the history years the ratio is linear and reaches 1 at the
   first epoch (`sites_history::ratio_at`).
2. **Core blocks.** The blocks of a settlement are ranked by their 1975 density; the densest are kept
   whole until `ratio` times the number of populated blocks is reached, the marginal block partly,
   the densest always (`population::core_weights`). Historic centres are the densest parts of
   European towns, the peripheral low-density blocks are the post-war suburbs.
3. **Census.** The persons of the dropped blocks leave the zone total of the pattern, so the census
   population of the municipality is spread over the kept blocks: the municipal totals stay exact,
   the population moves into the cores. Blocks outside every settlement (scattered farms) keep
   their value. The demand tables of the units keep the 1975 pattern (simulation unchanged), so the
   unit split of a municipality that spans two units can differ slightly before 1975 between the map
   and the demand.
4. **Drawn extent.** Per table year the settlement's built blocks (blocks with at least
   `min_block_persons` in the pattern of the year, weighted by the kept share; after 1975 the epoch
   blend, so the growth from 1975 to 2020 shows too) give `ext_<year> = sqrt(built / most built of
   any year)`, at least 0.15, the factor of the footprint semi-axes. The model admits the building
   candidates up to that radius (`sites::settlement_mesh_at`); the candidates keep their order, so
   the town of an earlier year is the first buildings of a later one. When the population wants more
   buildings than the extent holds, the houses get taller (up to 1.6 times): a compact old town.

Data: the catchment's land-cover manifest (`landcover/landcover.json`, its `history` list, step
`landcover`) when it has one, else HILDA+ converted onto the population grid by the `display` step
into `sites/built/` (`landcover_rasters.py hilda`) once the states file is in `data/raw/hilda/`;
without either the settlements keep the 1975 pattern (as before). Tests: `extent_ratio`,
`core_weights` (`population.rs`), `built_up_ratios_per_box_and_region`,
`back_cast_shrinks_the_town_to_its_core_and_keeps_the_census` (the census is kept, the extent
shrinks, the table round-trips), `a_smaller_extent_draws_a_compact_town_nested_in_the_larger`.

### Industry before 1990 and closures

CORINE starts in 1990. The region table `regions/<region>/industry_history.csv` lists major works
with water relevance (steel, metal, aluminium, magnesite, mines, salt, power stations with cooling,
refinery, paper and pulp, chemicals, textiles, food): `id, name, sector, lat, lon, opened, closed,
size, sizes, match_m, river, water, source, confidence`. `opened` and `closed` are years of
industrial operation at the site (`closed` empty: working in 2023), `size` the class 1 to 3 at its
peak (employees under 500, 500 to 2,000, over 2,000; power stations under 100, 100 to 400, over 400 MW),
`sizes` steps `year:class;...` when it changed, `source` the pages the years were read on and
`confidence` how firmly (high: both years read; medium and low with the reason).
`industry_download.py --history` converts the positions; `export_sites` merges:

- A works joins a CORINE polygon site within `match_m`, closest record-polygon pairs first (one
  works per polygon and one polygon per works, so two neighbouring works such as VOEST and Chemie
  Linz do not reach for the same polygon) (the record's column, else
  `history_match_m` = 1,500 m; positions in the table are often the town, large premises reach
  farther; 0 for mines and salt works, which are not class 121). The site keeps the polygon's position
  and area and takes the name, sector, years and size steps of the record: the record wins over the
  survey years (a polygon can be mapped before a works opened or after it closed, when other firms
  use the premises). Unmatched works stand alone.
- Polygons without a record keep their survey dates (`dates = survey`).
- A closed site stands **derelict** for `DERELICT_YEARS` (8): grey walls, the hall roofs with a gap
  in the middle, no smoke, no outflow pipe, no recolourable parts; then a **brownfield** for
  `BROWNFIELD_YEARS` (12): a weedy yard with rubble heaps and a chimney stump; then it is gone
  (`Industry::state`). Active factories smoke; mines have a headframe and a spoil heap, power
  stations a second chimney and cooling towers from size 2 (`sector`).

Wastewater plants (HydroWASTE has no dates): `wastewater_plant_history.csv` holds the first operation
years read for 19 plants (Vienna 1980, Linz-Asten 1982, Innsbruck 1969, Salzburg-Siggerwiesen 1986,
Klagenfurt 1967, Villach 1972, Steyr 1986, the four Muerzverband plants 1975 to 1977, Moedling 1904,
Waidhofen an der Ybbs 1989, Woerthersee West 1967, Zell am See 1975, the Attersee, Traunsee-Nord,
Ebensee and Mondsee plants 1969 to 1976), positioned on their HydroWASTE plant. The others are dated
along the national share of the population connected to municipal treatment (`site_history.toml`:
Lagebericht 2018, table 7: 47.9 % in 1971, 57.9 % 1981, 71 % 1991, 86 % 2001, 95 % 2014, 96.5 % in
2024; 5 % in 1955 assumed): the plants of the whole national list (those outside the package as
`plant-ref` rows of the candidates, so a plant gets the same year in every package) are ranked by
persons served, largest first, and the plant of rank `k` of `n` takes the year in which the share
reached `(k + 0.5) / n` of its 2024 value (`PlantCurve::date`, `dates = estimated`, the inspector
says so). The ranks count plants, not persons: weighted by persons, the plants above 2,500 persons
would take 98 % of the share and the hundreds of small plants would all fall into the last years of
the series. The water-quality model reads its
plants without years (constant list with `plant_scale`, sewer series of `regions/austria/quality.toml`);
its inputs do not support years, so it is unchanged and the dated plants are display only (open point).

The country map draws plants of at least `min_plant_persons` (10,000; `sites-country.toml`).

Result (2026-11-24): the country package has 911 sites: 595 CORINE sites, 204 plants and the 112
works of the table (61 joined a polygon, 51 stand alone, 54 closed since 1950); in 1951 212 sites
stand, in 2023 798 stand, 10 are derelict and 33 brownfields. The lower Ybbs (Greimpersdorf) has
Boehlerwerk (from 1872, alone: no polygon of 25 ha), the Hausmening (1869) and Kematen (1870) paper
mills on their polygons, eight dated plants (Waidhofen 1989 recorded) and 118 towns, Amstetten at
extent 0.63 in 1951. Screenshots: `screenshots/sites-history/`.

### Front end

- Towns are rebuilt when the year changes; the houses with an index at or above the previous count
  rise out of the ground in 1.6 s (`grow_from`, `grow_t` of `sites.gdshader`: every vertex carries its
  building index and ground height in UV). A works that opens grows the same way. Screenshot runs
  skip the animation.
- **History control**: in the legend of the water use view, "Settlements and industry in <year>"
  with a slider from the first table year to the game year (or 2023) and "Back to now". It previews
  the towns, suburbs, works, derelict sites and plants of that year (labels, roof colours and the
  inspector follow); the game, the terrain colours and the budget are unchanged. The map follows the
  slider after 0.15 s. `UPSTREAM_SITES_YEAR=Y` sets it for screenshots.
- **Inspector**: a works shows its sector, opened and closed years with the kind of source (record,
  land-cover survey), the size class with its steps, its state (derelict or brownfield since) and the
  pages of the dates; a plant its first year (recorded or estimated); a town its population
  chart (`chart.gd`) over the table years with the year of the map marked, and the share of its largest
  built-up area in a compact year.
- Performance: town meshes are rebuilt only when the year or the zoom changes (as before), works
  meshes only when their state, size class or zoom changes. Measured on the country package (356
  towns, 911 sites; release library, info and mesh of every site): 57 to 82 ms for all towns of a
  year, 29 to 112 ms for all works; a season step within a year rebuilds nothing, a new year the
  towns and the few works that change state, a preview jump at most both (about 0.2 s).

## API (`UpstreamSites`)

`load(dir)`, `settlement_count()`, `industry_count()`, `years()`, `settlement_info(i, year)`,
`industry_info(i, year)`, `settlement_mesh(i, year, scale)`, `industry_mesh(i, scale)`; the meshes
are relative to the `x`, `z` of the info and carry vertex alpha 0.5 on recolourable parts.
`settlement_info` has `main`, `demand_m3d` (public supply), `self_m3d`, `self_sigma_m3d`,
`total_m3d`, `self_share`, `connected_share`, `household_l` and the footprint (`major`, `minor`,
`angle_deg`); `industry_info` has the yard `radius`.

## Open points

- Abroad, the municipal totals are census values in Bavaria and Czechia only; the German cells outside Bavaria
  (Baden-Wuerttemberg) and the small foreign parts follow a population index before 1975 (estimates, one factor per
  country part, so Bratislava's faster growth is missing), and 20 % of the Bavarian 1950 population in the domain comes
  from Kreis sums, not from the municipality rows of the scan (`docs/research/foreign-population.md`, Implementation).
- The estates abroad come from a built-up classification, not from land-cover polygons as at home: they are fewer
  and larger than CORINE sites, and the dates are those of the GHSL epochs.

- No reported industrial loads: the EEA hosts were unreachable again on 2026-11-23
  (sdi.eea.europa.eu timed out, discomap.eea.europa.eu, air.discomap.eea.europa.eu and
  discodata.eea.europa.eu answered 502 or timed out). CORINE needs 25 ha, so small works are
  missing; a polygon of the first survey (1990) without a works of the history table stands from
  the start of the campaign.
- The back-cast of the settlements rests on the HILDA+ urban class (1 km, itself a reconstruction).
  Its urban area changes little in Austria between 1950 and 1975 (over the country grid 6.1 % of the
  cells in 1950, 7.5 % in 1975, ratio 0.81; over the upper Ybbs 0.31), so the big towns of the
  country map are only about 10 % smaller in radius in 1950 (median extent 0.86, smallest 0.47);
  most of the visible growth comes from the population and the GHS epochs after 1975. A national
  series of settlement area (for example the Austrian land-use statistics) could replace it.
  municipal industrial employment of the Arbeitsstaettenzaehlung 1964, 1973 and 1981 is not online as
  open data (printed volumes only), so pre-1990 CORINE sites are not scaled by it.
- The industrial history table covers major works only; smaller works before 1990 are missing, and
  many positions are those of the town (merged with the nearest large polygon).
- Plants without a recorded year are dated by an estimate; the quality model keeps its undated plant
  list (its inputs have no years; dating them there would change its physics: untreated discharge
  before a plant opened).
- Player-built projects (wells, plants, treatment) are a separate system and unchanged; the plants
  drawn here are the existing ones of the data.
