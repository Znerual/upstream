# Whole-country model (Austria as one connected model)

Roadmap item 11 (`docs/design.md`, section 9). Code: `sim/upstream-sim/src/assembly.rs` (assembly of member
models), per-unit parameters in `basin.rs` (`Basin::unit_land`, `Karst::unit_params`, `build_aquifer_zoned`) and
`river.rs` (`RiverNetwork::reach_velocity_ms`), `sim/upstream-sim/src/country.rs` (domain, river snapping,
regionalisation), CLI `upstream-cli assemble` (`assemble_cmd.rs`) and `upstream-cli country network|boundaries|
regionalise|run` (`country_cmd.rs`, `country_model.rs`), pipeline `pipeline/build_country.py` with the region table
`regions/austria/country.toml`, game package zones in `sim/upstream-godot/src/package.rs`. Units: m3/s, mm, km2,
days.

So far every game package is one catchment above one gauge (Ybbs, Traun, Oetztaler Ache). The player leads a
country, so the model has to cover the country: every river, every town, one budget and one set of laws. This
page is the design and the stage plan; the validation numbers are in `docs/validation.md`.

## 1. Design

### 1.1 Domain and partition

- **Terrain.** One country grid: Copernicus DEM GLO-90 (free licence with attribution, commercial use to be checked: `docs/verification.md` 12;
  `pipeline/dem_copernicus.py`), averaged to 200 m cells in EPSG:3035 over 46.15 to 49.25 N, 9.3 to 17.4 E
  (3128 x 1858 cells). The national BEV model (25 m, the catchment packages) ends at the border; the country
  model needs the foreign headwaters of rivers that enter Austria, and 25 m over the country (134 million
  cells) is far beyond what a coarse country model needs. Terrain analysis (depression filling, D8,
  accumulation, units) is the existing Rust code (`terrain.rs`), run once on the country grid.
- **Country mask.** The country's territory rasterised on the grid (Natural Earth admin-0, public domain,
  selected by the ISO code of `region.toml`). It decides which units the player governs, not the hydrology.
- **Domain.** All cells in the country plus every foreign cell whose water reaches a country cell, minus
  everything that drains through a **cut point**. Cut points are listed in the region table
  (`regions/austria/country.toml`); at each one the river leaves the model and its water re-enters as a
  boundary inflow (`docs/modules/boundaries.md`) with the neighbour id of the society module, so the
  diplomacy factor `border_flow_factor` acts on it:

  | Cut point | Why | Inflow series (eHYD) | Neighbour |
  |---|---|---|---|
  | Danube at Passau, above the Inn | 47,000 km2 of Bavaria and Baden-Wuerttemberg | Achleiten minus Schaerding (Inn) from 2000; Aschach minus Schaerding 1977-1999 | germany |
  | Ilz at Passau | Bavarian Forest, joins the Danube at Passau | none: inside the Danube series | |
  | Inn at Kajetansbruecke (Martina) | Engadin, 2,160 km2 | Kajetansbruecke, 1951-2023 | switzerland |
  | Alpenrhein at Bangs, above the Ill | Swiss and Liechtenstein Rhine, 4,650 km2 | Bangs from 1996; Lustenau minus Gisingen (Ill) 1951-1995 | switzerland |
  | March at Hohenau, below the Thaya | Moravia and the Thaya, 24,100 km2 | Hohenau from 1986; Angern 1977-1985 | czechia |

  Days without any gauge pair (the Danube and the March before 1977) get the mean of the same day of year
  (`docs/modules/boundaries.md`). The 200 m terrain joins the Thaya and the March in their flat floodplain above the
  real confluence, so one cut below both is used. Smaller foreign headwaters stay in the model and are simulated
  like the rest: the Bavarian Inn between Kufstein and Passau (Mangfall, Alz with the Chiemsee, Rott; the Inn is a
  border river below the Salzach), the Saalach and the Berchtesgaden Ache in Bavaria, the upper Drau in Italy, small
  Swiss, Slovenian and Hungarian border areas. Their units belong to the neighbour (`country.csv`, the country share
  of every unit), not to the player.
- **Domain rule.** Country cells are always in the domain; a foreign cell is in it when its water reaches a country
  cell and passes no cut. Foreign water that ends in a cut is in the cut's observed series already, and border
  rivers above a cut would otherwise pull whole foreign basins in (the Czech Thaya and March above the Austrian
  border reaches).
- **Exits.** Rivers that leave the domain (Danube at Wolfsthal, Mur, Drau, Raab, Leitha, Lainsitz, Lech, Isar,
  the Austrian Thaya into Czechia) end in outlet units. The network is a forest with several outlets; the
  main outlet (the Danube exit) is the package's gauge unit.
- **Water that leaves and comes back.** Austrian water that drains through a cut point (the Thaya and
  the Austrian March tributaries above Hohenau, the Tyrolean Lech and Isar into the Danube above Passau, the
  Austrian side valleys above Kajetansbruecke and Bangs)
  is simulated up to the border, leaves the model there and is contained in the observed inflow at the cut.
  Hindcasts are right; a player action on those rivers does not reach the lower March or the Danube.
  Accepted limit of the cut points (open: show it in the game).
- **Units.** 50 x 50 cells of 200 m (10 km, about 100 km2) with slivers merged, about 1,000 units. The design
  draft sized the player country at 5 km cells (3,400); 10 km keeps the forcing package of the game below
  1 GB (units x 27,027 days x 6 float32) and a season step well below a second. The per-catchment packages
  (25 m terrain, 5 km units) stay for detailed play and calibration.

### 1.2 Members and coupling

The country is partitioned into **members**: the calibrated catchments (Ybbs above Opponitz, Ybbs between
Opponitz and Greimpersdorf, Traun above Steeg, Oetztaler Ache above Tumpen) and the regionalisation zones of
the rest. A member is a set of units with one parameter set.

Two couplings were considered:

1. **Lock step** of separate basins, each member's outlet feeding the next member's boundary inflow live
   every day (`BoundaryInflows::set_live`, exists since the boundary module).
2. **One network** with per-unit parameters: the members' units are concatenated, the outlet reach of an
   upstream member gets the receiving reach as its downstream reach, and every unit keeps its member's
   land parameters, flow velocity, karst parameters and aquifer cell.

Decision: one network (`upstream_sim::assembly::assemble`). Both give the same discharge (test
`assembled_equals_lock_step`, to 1e-9), but one network is one `Basin`: one game package, one water system
with sources and demand nodes anywhere in the country, river calls of senior rights along the whole river,
one quality network, one season step. Members on different terrain grids (the catchment packages) are
assembled by joining their networks (stage 2); the country model builds its units on one grid and assigns
the member parameters per unit (stage 3), which uses the same per-unit parameter paths.

Basin-wide stays basin-wide: the frozen-ground switch, the snow layer's and the land-cover layer's own
parameters, and the glacier layer's melt parameters (one set, from the Oetztal donor). Assembly of members
with these layers is refused for now; the country model attaches them once to the whole network.

### 1.3 Parameters for uncalibrated units (regionalisation)

Donors are the calibrated sets: Ybbs above Opponitz (limestone Alps, karst), Ybbs between Opponitz and
Greimpersdorf (flysch, molasse, valley gravels; the Greimpersdorf set), Traun above Steeg (Dachstein
karst, lakes), Oetztaler Ache above Tumpen (high Alpine, glaciers; Hargreaves PET in calibration).
Regionalisation in Austria was compared by Parajka, Merz and Bloeschl (2005, Hydrology and Earth System
Sciences 9, 157-171): spatial proximity (kriging, nearest neighbour) and physical similarity of catchment
attributes performed best and similarly, regression of parameters on attributes worst; Oudin et al. (2008,
Water Resources Research 44, W03413) found the same for 913 French catchments. With four donors, the
method is **similarity by attributes with proximity as tie-break**: every unit takes the parameter set of the
donor whose attribute vector is closest (standardised distance over mean elevation, karst share, mean annual
precipitation and aridity index PET/P of the unit), with the centroid distance as a small additional term so
neighbouring units with similar attributes share a donor. The glacier layer is basin-wide and takes the melt
parameters of the only glacier calibration (Oetztal). The donor of each unit is written to the unit table; the validation (stage 3) scores every gauge with the regionalised
sets and reports the donor mix.

The donors' land parameters include the precipitation corrections (`snow_correction`, `rain_correction`),
which partly compensate the gauge undercatch of the forcing in their region; transferring them is part of
the regionalisation and shows in the water balance of the validation gauges.

### 1.4 Forcing

- SPARTACUS (GeoSphere Austria, CC BY 4.0) covers Austria only (83,891 valid 1 km cells). The national
  yearly files of the data hub are downloaded once (`spartacus_download.py --full`, 5.4 GB for 1961-2023)
  instead of about 1,400 box requests (the API refuses requests over 10 million values).
- ERA5-Land point series (`era5land_points.py`) on a coarse lattice (0.2 degrees latitude by 0.3 degrees
  longitude, 242 nodes over the domain) supply humidity, radiation and wind for Penman-Monteith and the years
  1950 to 1960; each cell takes the nearest lattice node. A full 0.1 degree set would need about 1,300 nodes at
  2.5 minutes each.
- Units with less than half their area covered by SPARTACUS (foreign units and some border units) use
  the reanalysis for the whole period, with the monthly linear scaling of the nearest unit that has
  SPARTACUS coverage (ERA5-Land overestimates Alpine precipitation; the neighbour's correction is the
  best local estimate).
- The country grid is too large for the full SPARTACUS cube in memory (191,000 cells x 23,000 days x 3
  variables = 53 GB). The forcing is aggregated per year in Rust (unit means per day, streamed year by
  year), then merged with the reanalysis as for the catchments.

### 1.5 Game side

- **One package** `data/export/austria/` with the country units (one `Basin`, parameter zones `zones.csv` and
  `unit_zones.csv` beside the basin-wide `params.txt`, boundary inflows with neighbour ids, several outlets).
- **Map.** Display grid of 1 km (about 600 x 330 cells) instead of 250 m; elevation bands, rivers and
  units as in the catchment packages. Settlements from the population grids aggregated to the larger cells.
- **Performance budget.** A season (about 90 days) of 1,000 units must step in under 0.5 s on the desktop;
  the catchment model with aquifer and karst needs about 0.1 microseconds per unit-day (the 38-unit
  Greimpersdorf model runs 27,027 days in 0.1 s), so the hydrology of a country season is about 10 ms; measured
  with glaciers and the four boundary inflows: 36 ms per season of 909 units (`country run`).
- **National versus per unit.** Budget, laws, approval, diplomacy, research and the climate state are
  national already (society module). Demand, settlements, wells, health, wetlands, glaciers, land cover and
  water quality stay per unit. Climate patterns (the CMIP6 and EURO-CORDEX scaling) are fitted per catchment
  so far; the country package takes the patterns of one catchment (the Ybbs at Greimpersdorf) as a stand-in
  until patterns are fitted over the country's box.

## 2. Stages

1. **Design** (this page). Done.
2. **Assembly mechanism with a strict test.** Done: per-unit parameters in the basin, `assembly::assemble`,
   `upstream-cli assemble`; the Ybbs at Greimpersdorf assembled from Ybbs above Opponitz and Ybbs between
   Opponitz and Greimpersdorf against the monolithic Greimpersdorf model (`docs/validation.md`,
   "Ybbs at Greimpersdorf assembled from two catchment models"): the join reproduces the monolithic model
   to NSE 0.999 with one parameter set; the donor parameter sets move the series more than the partition.
3. **Austria-wide network and units**, forcing for all units, regionalised parameters, boundary inflows;
   KGE per eHYD gauge in `docs/validation.md` ("Austria as one model"). Done: median KGE 0.25 (1963-1992) and
   0.22 (1993-2023) over 167 and 219 gauges; good where a donor fits (Inn, Danube, the Ybbs and Traun regions),
   poor on the crystalline south and east and the northern molasse, for which no donor exists.
4. **Country game package** and loading in the game. Done: `data/export/austria` plays from 1950 with budget,
   laws, demand, towns, glaciers, wetlands, health and the cut inflows; the country package passes
   `frontend/scripts/smoke.gd`, and `frontend/check.sh` passes with the default package unchanged.

## 3. Implementation (stage 3)

Pipeline: `uv run --project pipeline python -I pipeline/build_country.py regions/austria/country.toml` with the steps

1. **terrain**: GLO-90 tiles (`data/raw/copernicus-dem/glo90/`, 66 tiles) averaged to 200 m (3128 x 1858 cells),
   the country mask (Natural Earth, 83,995 km2 of Austria on the grid) and the lithology of the GeoSphere map.
2. **network** (`upstream-cli country network`): depression filling, D8 and accumulation of the 5.8 million cells in
   0.9 s; the cut points snapped (`country::snap_to_river`: the nearest cell with at least the given upstream area,
   for rivers whose catchment the box does not hold; otherwise the area match); the domain
   (`country::domain`); the units (`terrain::unit_catchments`). Rivers that leave the domain inside a block whose
   largest river is another one get their own outlet unit, and slivers that drain out of the domain through no
   outlet join a neighbouring unit (both new in `unit_catchments`; a single catchment has neither, its unit
   networks are unchanged, checked bit for bit on ybbs-opponitz). Result: 96,184 km2 (the 83,995 km2 of the country
   and 12,190 km2 abroad), 909 units, 59 outlets; 795 units lie mostly in Austria.
3. **glaciers**: the Austrian Glacier Inventory 1969 (GI 1, 803 outlines, 544 km2) on the grid and the band tables
   per unit (`upstream-cli glaciers`), the start geometry of the 1950 game as for the Oetztal.
4. **gauges**: every eHYD discharge gauge with a daily series and at least 100 km2 (372 gauges).
5. **climate**: the national SPARTACUS files (`spartacus_download.py --full`), exported per year with only the
   83,891 cells that hold data (`export_spartacus.py --national`, 22 GB as float32), the ERA5-Land nodes of the
   0.2 x 0.3 degree lattice (242 nodes, `era5land_points.py --lattice 0.2,0.3 --workers 12`), and the forcing package
   (`upstream-cli forcing` reads the years one after the other; `--reanalysis-below 0.5`: 123 units with less than
   half their area in SPARTACUS take the scaled reanalysis on every day, with the monthly scaling of the nearest
   unit that has SPARTACUS). 49 s for 909 units and 27,027 days.
6. **boundaries** (`upstream-cli country boundaries`): the cut series as gauge sums and differences with fallback
   pairs (`boundary::combine_series`) and the standard boundary table, so the catchment tools and the game package
   read the cuts like any other boundary inflow.
7. **regionalise** (`upstream-cli country regionalise`): attributes per unit, donor footprints on the grid (the
   gauge snapped by area, units with at least half their cells upstream of it), the assignment, and the parameter
   zones of the units folder (`zones.csv`, `unit_zones.csv`, `zones/<donor>.txt`) that the game package copies.
8. **validate** (`upstream-cli country run`): the model with every unit's donor land, velocity, aquifer and karst
   parameters (`build_aquifer_zoned`: each zone's aquifer level with the lithology pattern of the zone), the
   reference evapotranspiration each donor was calibrated with, the glaciers with the Oetztal melt parameters, and
   the four cut inflows; gauges are placed on the unit outlet whose upstream area is closest to the published one
   (within 20 %, and on the gauge's own flow path); KGE per gauge for 1963-1992 and 1993-2023.
9. **population**, **display**: the population rasters and demand tables per unit, and the game package (stage 4).

## 4. Game package (stage 4)

`build_country.py --steps population,wetlands,climate_patterns,weather,display` writes `data/export/austria/`:

- the display terrain at 1 km (594 x 322 cells, `terrain_export.py --block 5`, rivers from 150 km2), the units
  with their parameter zones (`zones.csv`, `unit_zones.csv`, `zones/<donor>.txt`; `params.txt` holds the glacier
  donor's set, which the basin-wide glacier layer and the frozen-ground switch read), the forcing package (591 MB:
  909 units x 27,027 days x 6 float32), the observed Danube at Thebnerstrassl as the outlet record;
- the landscape components the country has data for: the four cut inflows (`landscape/boundaries`, with their
  neighbour ids), the glaciers of the 1969 inventory, the wetlands (present CORINE 1990 extent, GLWD v2 potential);
- the demand tables of 1951, 1971, 1991, 2011 and 2023 from the population rasters (GHS-POP tiles R4_C19 and
  R4_C20, scaled to the municipal censuses), and the settlements and industry (`export_sites`);
- the climate files (`export_climate`): the patterns of the Ybbs at Greimpersdorf as a stand-in
  (`[climate] patterns_from`), the heavy-day shares and land parameters per unit from the package, and the
  weather generator trained on the country forcing.

The landscape layers the catchment packages have came into the country package on 2026-11-24 (section 6).

Game changes: parameter zones in `package.rs` and `game.rs` (land, velocity, aquifer, karst, initial soil, PET
method per zone; a test checks that zones with the package's own parameters change nothing and that other zones
keep the balance closed), several outlets (the package outlet is the largest river; the season balance counts the
water leaving through the others, `SeasonReport::other_outlets_mm`), and a camera that zooms out to fit the
country map (`main.gd`).

## 6. Landscape layers and supply of the country package (2026-11-24)

### 6.1 Audit: Ybbs package against the country package

Every layer and view of the Ybbs package (`data/export/ybbs-opponitz`) against the country package as merged on
2026-11-24, and what closes the gap. Views whose layer is missing show as unavailable (`Runtime::has_layer`) or
draw nothing.

| Layer or view | Ybbs | Country before | Now | How |
|---|---|---|---|---|
| Land cover (view, land-use tool, CO2 per class, tile hydrology) | yes | no | yes | step `landcover`: WorldCover 2021 sampled at the 200 m cell centres, CORINE 1990-2018 (Austria only; units abroad keep their present mix through the survey years), HILDA+ 1950-1990; shares per unit 1950-2023 |
| Moisture recycling (item 13) | links only offline | no | yes | step `moisture` (UTrack, 26 one-degree cells); the package keeps the links between unit cells (`moisture` component) |
| Lakes and reservoirs (Lakes view, storage, rule curves, lake quality boxes) | Lunzer See | no | 78 lakes, 29 reservoirs | step `waterbodies` (HydroLAKES, GDW, GLOBathy) with national volumes for five Upper Austrian lakes (`reservoirs.csv`) |
| Water quality (Quality, Nitrate, Faecal bacteria, River temperature views; lab stations; tap water; sites coloured by quality) | yes | no | yes | step `loads`: HydroWASTE plants of Austria and the neighbours in the domain (764 plants), land use from the WorldCover raster, Eurostat surplus, OSM roads, 300 eHYD temperature gauges; E-PRTR industry still missing (data not retrievable) |
| Health view (cholera, death registry, surveillance) | yes | unavailable | yes | needs the drinking-water chain of the quality layer (`has_layer`: `quality.supply`) |
| Irrigation (FAO-56 fields, agricultural demand) | yes | no | yes | step `irrigation`: INVEKOS parcels of 2024 for the whole country (fiboa GeoParquet copy), rasterised, `irrigation units` run |
| Wetlands | yes | yes | yes, potential without lakes | the potential was computed before the lakes existed; rerun with the lake mask (2,584 instead of 2,680 km2) |
| Glaciers, boundary inflows | no (Ybbs) | yes | yes | unchanged |
| Climate patterns | Ybbs CMIP6 + EURO-CORDEX | copied from the Ybbs | fitted over the country box when the downloads finish (step `climate_patterns`) | see 6.3 |
| Weather generator | yes | fit running in main | as main | `weather` is symlinked once the fit exists |
| Supply lines (Vienna's spring water mains) | none | none | yes | step `supply`, region table `supply.toml` (6.2) |
| Groundwater, karst, springs, geology, soil-frost diagnostic, observation network and stations | yes | yes | yes | come from the basin and the knowledge tables; no package component |

Not in either package: eHYD spring and groundwater-well series (calibration only), the MODFLOW valley aquifer
(offline tool), E-PRTR industrial releases (the converter waits for the EEA data).

### 6.2 Supply of the towns

The passive player of the first country package ran into about 15 bn EUR of debt by 2020: only a third of the
public demand was delivered (2001-2010: 221 of 655 Mm3 per year in the domain), because the existing intakes of a
unit were sized once on the 1951 demand while the connection rate of the demand tables rises from 35 to 93 %.
Two changes (`sim/upstream-godot/src/water.rs`):

- **Municipal works follow the demand** (`[supply.municipal_works] follow_demand` of `regions/austria/water_use.toml`):
  each season the existing wells, spring catchment and river intake of every unit are raised to the baseline factors
  of `regions/common/actions.toml` times the demand of the year, never lowered; the player's projects add to them.
  Public supply is a municipal duty in Austria and the fund pays the connection grants already (society module).
- **Supply lines of the record** (`Transfer`): `regions/<country>/supply.toml` lists long-distance lines (source
  point and kind, town point and radius, year, capacity); step `supply` places them on the units, `export_demand`
  carries `supply/transfers.csv`, and from its year a line adds its capacity to the source and links every town unit
  to it. Austria: the I. (1873, 220,000 m3/day, Rax and Schneeberg springs, unit 350) and II. (1910, 217,000 m3/day,
  Hochschwab springs, unit 419) Wiener Hochquellenleitung to the Vienna units 151, 179, 180 and 181 (units with at
  least 20 % of their area within 12 km of the Stephansplatz); a line is the first link of its town units (the town's
  main source, before the own wells and the river intake).

Delivered public water (2001-2010, domain): household 482 of 485 Mm3 per year, industry 169 of 170; Vienna's units
0.96 to 0.97 of their demand. The domain's public withdrawal (0.73 bn m3 per year in 2011, of it about 1.5 million
people abroad) puts Austria at about 0.63 bn m3 per year, inside the 0.6 to 0.7 bn of the statistics. The irrigated farms get their own wells (`farm_wells_mm_day`, 10 mm per day
over the irrigated area). Passive player 1950-2020: 6.2 bn EUR debt at the end of 2020 instead of 15.1 bn; without the
sewer connection grants that the quality layer brings in (its sewer share), a reserve of 2.1 bn (`docs/validation.md`).

### 6.3 Climate patterns of the country

`climate_patterns` without `patterns_from` fits the CMIP6 daily (6 models, box widened by 1.5 degrees), the monthly
15-model ensemble and the EURO-CORDEX total precipitation over the country box (46.15-49.25 N, 9.3-17.4 E), as for a
catchment; the regional cut-outs go to `data/raw/euro-cordex-<name>`. One pattern for the whole country (open: per-unit
patterns for the Alpine west and the Pannonian east). Status 2026-11-24: the CMIP6 daily and monthly downloads of the
country box are complete; the EURO-CORDEX cut-outs were still downloading at the end of the session (27 of the run
files done), so the package keeps the Ybbs patterns as the stand-in. To finish: remove `patterns_from` from
`regions/austria/country.toml`, run `build_country.py --steps climate_patterns,display`.

### 6.4 Speed

A campaign turn of the country package (season, 909 units, with water use, quality and health chain and society):
151 ms before the layers, 1,255 ms with them before tuning, about 300 ms after (`real_campaign_season_time`): the
drinking-water chain keeps the volumes per node sparse, the cholera mixing runs row by row, land tiles without area
are skipped. Loading and spin-up take 25 to 30 s (lakes and tiles slow the convergence of the spin-up; 9 s without the
layers).

## 5. Tests

`assembly.rs`: the assembled model equals two members in lock step with a live boundary coupling (500 days,
different land, velocity, aquifer and karst parameters per member, to 1e-9 relative); the water balance of
an assembled model with an aquifer link across members closes; one member assembled alone gives its own
result bit for bit; outlets, boundary names and cycles are checked.
