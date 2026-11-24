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
  population times the public withdrawal per person of its unit from that table. The centre is
  the population-weighted centroid of the newest epoch, the footprint an ellipse (semi-axes 2
  sigma of the core blocks). The name is that of the municipality with most of the core, later
  settlements of the same municipality get a number. Columns: `id, name, municipality, unit, x, z`
  (display cells), `major_cells, minor_cells, angle_deg, pop_<year>..., demand_<year>...` (m3/day).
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
  - Not retrieved: the EEA Industrial Reporting database (E-PRTR) with reported releases to water,
    because its download host was unreachable (`docs/verification.md`, section 10). Without
    reported loads a factory has a size class from its area, not a load; adding E-PRTR rows
    (`kind = factory`, `source = eprtr`, the load) needs only a second reader in
    `industry_download.py`.

Nothing is region specific: the tables of a region are inputs, the thresholds are in
`regions/common/sites.toml`. A package without `landscape/settlements.csv` has no layer.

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
| any other view | models as they are, the three largest named | models as they are |
| Water use (`water_use`) | larger, roofs coloured by their public water use on the view ramp (log scale 1 to 1000 m3/day), named with the value, the nine largest | dimmed |
| Water quality, Nitrate, Faecal bacteria, River temperature | dimmed | larger, roofs, tank tops and chimney caps coloured by the value of the view at the discharge point, named, with a ring and pin marker on the river at the outflow |

Fog of knowledge. The models and the census population are always visible: a town is known. The
colour of a factory comes from the frame of the view (`view_frame`): the cell at the discharge
point, with the uncertainty of the view (desaturated when estimated, grey when not known), so a
river that no laboratory samples shows the grey of an unknown value. The terrain colouring of the
view is as before. The view `water_use` is region data (source `static`, level 1, always
available): per unit the public water use of its settlements in the current year.

## Inspector

A click on a model (picked on the ground point, before the unit pick) opens the Inspector tab:
for a town the population in the current year, the public water use, the use per person, the
growth over the table years; for an industrial site the kind, size class, area or persons served,
the unit it discharges into; then what the active view shows of the unit (the discharge unit for
industry) with its source and uncertainty, through `view_inspect`, so only what the player knows.
`UPSTREAM_INSPECT_SITE=town:N|works:N` opens it in a screenshot run.

## API (`UpstreamSites`)

`load(dir)`, `settlement_count()`, `industry_count()`, `years()`, `settlement_info(i, year)`,
`industry_info(i, year)`, `settlement_mesh(i, year, scale)`, `industry_mesh(i, scale)`; the meshes
are relative to the `x`, `z` of the info and carry vertex alpha 0.5 on recolourable parts.

## Open points

- No reported industrial loads (E-PRTR not reachable); CORINE needs 25 ha, so small works are
  missing, and the 1990 survey is taken for 1951.
- Settlement growth before 1975 follows the municipal censuses on the 1975 pattern.
- Player-built projects (wells, plants, treatment) are a separate system and unchanged; the plants
  drawn here are the existing ones of the data.
