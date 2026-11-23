# Land cover, vegetation and moisture recycling

Code: `sim/upstream-sim/src/landcover/` (`params`, `tile`, `layer`, `history`) and
`sim/upstream-sim/src/moisture.rs`; command line in `sim/upstream-cli/src/landcover_cmd.rs`;
data in `regions/common/landcover*.toml|csv`; pipeline steps `landcover` and `moisture` in
`pipeline/build_region.py`. Design context: `docs/design.md` sections 3.4 (green and blue
water), 5.1 and 9 (module 5, land surface upgrade).

## What it does

1. Gives every unit catchment a land-cover mix (shares of forest, grass, crop, built and so on)
   for every year from 1950, composed from three datasets.
2. Runs one land column per class (sub-grid tile) with class parameters: crop coefficient on
   reference evapotranspiration, canopy interception, rooting depth, impervious runoff,
   snow melt scale, albedo and a CO2 effect on transpiration.
3. Lets the game change the shares of a unit (`Basin::change_land_use`) with conservation
   of all stores.
4. Turns a change in evapotranspiration into a change in precipitation downwind with moisture
   tracking data, monthly, with an uncertainty band (`moisture`).

Without a land-cover layer the basin runs exactly as before (one land column per unit); a
test checks that a single neutral class reproduces the plain basin to 1e-9.

## Data

| Role | Source | Licence | Used for |
|---|---|---|---|
| Present | ESA WorldCover 10 m 2021 v200 (Zanaga et al. 2022, doi:10.5281/zenodo.7254221), public COG tiles on AWS | CC BY 4.0 (Zenodo record and ESA download page) | Class shares of the present day |
| Surveys 1990-2018 | CORINE Land Cover 1990, 2000 (revised), 2006 (revised), 2012 (revised), 2018 as published for Austria by Umweltbundesamt GmbH on data.gv.at (EEA/Copernicus CLC, 25 ha mapping unit) | CC BY 4.0 (stated on the data.gv.at records), credits Umweltbundesamt and EEA | Changes since 1990, forest leaf-type split |
| Reconstruction 1950-1990 | HILDA+ GLOB-1.0-f, 1 km annual 1899-2019 (Winkler et al. 2021, Nature Communications 12, 2501; PANGAEA doi:10.1594/PANGAEA.921846) | CC BY 4.0 (PANGAEA) | Changes before 1990, i.e. the campaign start in 1950 |
| Moisture recycling | UTrack climatology 1 degree, monthly, ERA5 2008-2017 (Tuinenburg, Theeuwen and Staal 2020, ESSD 12, 3177; PANGAEA doi:10.1594/PANGAEA.912710) | CC BY 4.0 (PANGAEA) | Source-to-target evaporation footprints |
| CO2 | Law Dome and NOAA GML annual means in `regions/common/co2_observed.csv` | public domain, approximate | Stomatal effect until the climate layer supplies concentrations |

All of it is open under CC BY 4.0, so nothing is offline-only. LUH2 (also CC BY 4.0, 0.25
degree) was not used: HILDA+ has 1 km resolution and the same time span.

For a CORINE series outside Austria use the pan-European Copernicus Land Monitoring Service
product (free and open, attribution; the download needs an EU Login). HILDA+ has a newer
version (PANGAEA doi:10.1594/PANGAEA.974335, 1960-2020) without the 1899-1959 extension used
here for 1950.

Caveats of the data:

- HILDA+ before 1960 is an extrapolation of FAO national land-use trends ("missing
  observational data before 1960", its documentation), not a reconstruction from maps. The
  1950 mix is therefore an estimate; the 1950-1960 changes in particular are uncertain.
- The Austrian CORINE series is not consistent in its legend use: cropland classes 211 and
  242 swap between 1990 and 2000, and forest leaf types change between 2000 and 2006. The
  forest total and the built-up area are stable; the crop and grass split of 1990 versus 2000
  contains a legend artefact (see the validation log for its size).
- WorldCover 2021 v200 and the 2020 v100 map come from different algorithm versions; only
  the 2021 map is used, so there is no change signal after it.
- WorldCover maps 'shrubland' at a few per mille in the Alps; HILDA+ and CORINE carry more.
  The delta approach clips the shrub share at zero.

## Composition of the class shares

Rasters of dataset codes on the 25 m terrain grid are made by `pipeline/landcover_rasters.py`
(nearest neighbour, no statistics). `upstream-cli landcover compose` counts codes per unit,
maps them with `regions/common/landcover_map_<source>.csv` and composes the history in
`landcover/history.rs`:

- Each coarse dataset contributes only its change, never its absolute shares, because the
  class systems and resolutions differ (CORINE's 25 ha units see no small houses that
  WorldCover's 10 m pixels do). `S(y) = S_WorldCover + (CLC(y) - CLC(2018))` for the survey
  years and `S(y) = S(1990) + (HILDA(y) - HILDA(1990))` before 1990. Constant after 2018.
- Shares are composed per group (all forest together, because WorldCover and HILDA+ resolve
  only tree cover); the split into conifer and broadleaf forest uses the CORINE 2018 ratio
  of the unit.
- Only land groups change; open water and ice keep their present share (other modules own
  them); negative shares are clipped and the land groups are rescaled to the present land
  total of the unit.

## Tiles and parameters

`LandCover` keeps `[unit][class]` shares and states. Every unit calls
`land::soil_and_response` unchanged once per class, with the class's fields scaled, and
weights the fluxes by the share. This is a sub-grid tile approach rather than effective
parameters by area weighting because the soil routine is nonlinear in soil wetness
(`recharge = input * wetness^beta`), interception and the crop coefficient act before the
soil, and impervious runoff bypasses it; averaging parameters would average these terms and
could not tell a forest from a field with the same mean. Tiles share the unit's forcing,
aquifer cell, karst system and river reach; there is no lateral flow between them. The unit
column of the basin is the share-weighted mean of the tiles, so storage accounting and the
other layers (aquifer, karst, water use, quality) see no change.

Per class (`regions/common/landcover.toml`, values with sources in the file header):

| Quantity | Use |
|---|---|
| `kc_min`, `kc_max` | FAO-56 crop coefficient on reference ET (Allen et al. 1998, table 12); evaporative demand is `kc(day) * ET0 * co2_factor`, with `kc` following a phenology cosine with peak on `peak_doy` |
| `lai_min`, `lai_max`, `lai_storage_mm`, `wet_evap_ratio` | Canopy interception: daily Rutter/Gash-type loss `C (1 - exp(-R/C)) + ratio * R`, `C = storage * LAI(day)`. Intercepted water is evapotranspiration and is taken from the day's demand before the soil is asked. The canopy empties daily, so no canopy store is added to the balance |
| `root_depth_m` | Scales the field capacity of the tile relative to the basin's reference mix |
| `melt_scale` | Scales the degree-day melt factor (forest shading) relative to the reference mix; not used when the basin has a snow layer |
| `albedo_free`, `albedo_snow` | Ground albedo of the snow layer follows the class mix; `effective_albedo` for the climate layer. Kc already carries the radiation effect of the surface, so albedo is not applied a second time in the evaporation |
| `impervious` | Share of the tile that sheds rain and melt to fast runoff the same day |
| `co2_sensitivity` | Share of the stomatal CO2 response that applies to the class |

Level and pattern: the calibrated land parameters refer to the reference mix (the mean over
the calibration years); a class scales field capacity and melt factor by its value relative
to that mix. Two further levels join the calibration vector after the karst block,
`landcover_kc_scale` (0.5 to 1.5) and `landcover_interception_scale` (0.25 to 3). The class
pattern stays fixed while calibration tunes the levels.

### CO2 and transpiration

Stomatal closure at higher CO2 raises the surface resistance of the reference crop. The
Penman-Monteith numerator does not contain the resistance, so the ratio of evapotranspiration
at concentration C to the reference value is the ratio of the denominators
(Yang et al. 2019, Nature Climate Change 9, 44-48; the form as printed in eq. 2 of Yang et al.,
HESS Discussions hess-2019-701):

`(D + g (1 + 0.34 u)) / (D + g (1 + u (0.34 + 2.4e-4 (C - 300))))`

with `D` the slope of the saturation vapour pressure curve, `g` the psychrometric constant,
`u` the wind at 2 m (mean of the forcing package). At 420 ppm and 1.3 m/s wind this
lowers evapotranspiration by about 1 %, at 800 ppm by about 4 to 5 % (the test checks the
formula against a hand calculation). Milly and Dunne (2016, Nature Climate Change 6, 946)
reach the same direction from available energy alone. Interception evaporation is not
reduced; leaf area growth under CO2 (greening), which works the other way, is not modelled.
The concentration comes from `regions/common/co2_observed.csv` now and from `fair.rs` later:
set `LandCover::co2_ppm` per year. The ratio is `pet::co2_resistance_ratio`, shared with runs without
land cover (`basin --pet-co2`); `basin --co2-ppm X` holds one scenario concentration.

## Land-use change in the game

`Basin::change_land_use(unit, shares)` conserves every store. Water of shrinking tiles forms
a pool; growing tiles receive it in proportion to their gain, new area inheriting the pool's
mean store; if the pervious area shrinks overall (fields to town), the surplus is released
into the unit's river reach and returned in m3. Tests: stores before and after, and the water
balance of a basin through a change.

## Moisture recycling

`moisture.rs` holds the monthly source-to-target shares `f[s -> t]` (share of source cell
evaporation that precipitates in target cell t) and computes
`dP[t] = response * sum_s f[s -> t] * dE[s]` in volumes, converted to mm with the cell area.
`region_effect` takes the change of evapotranspiration of every unit (and optionally of
cells outside the region, for the neighbours' land use), returns the precipitation change
per unit and per cell with a band, and `precipitation_scale` turns it into a multiplier of
the unit's daily precipitation that keeps the daily pattern.

The `response` factor (share of the tracked evaporation change that becomes net rain change)
is the main assumption: 1 is the passive-tracer upper bound set by the moisture budget, 0
means the extra moisture changes stability and circulation so that nothing nets out locally;
defaults are 0 (low), 0.5 (central), 1 (high). Tracking uncertainty itself is smaller (Tuinenburg
and Staal 2020, HESS 24, 2419: about 10 points of continental recycling ratio, a few degrees
of transport distance, vertical mixing the largest term). The UTrack files give footprints
at 1 degree; the Ybbs catchment is one cell, so the effect is spread over about 8,800 km2
and is diluted accordingly. Cell labels are taken as cell centres; the dataset paper does not
state the convention, so a half-degree offset is possible. Footprints are renormalised by the
mean row sum of the region cells (1.050, integer storage; the paper says to divide by the
sum); shares below 5e-5 are dropped (about 5 % of the mass).

The tests check the budget (`sum dP <= response * sum dE`, exactly the tracked share), the
sign, the band, and the conversion between unit and cell volumes.

## How to add a region

1. Choose the sources in `regions/<country>/region.toml` under `[sources]`:
   `landcover_present`, `landcover_changes`, `landcover_history`, `moisture`, and fill a
   `[landcover]` table (class table path, years, source-specific settings such as the
   download links of the national CORINE files).
2. Add a source function in `pipeline/build_region.py` if the dataset is new (a
   `landcover_rasters.py` subcommand that writes a raster of dataset codes on the terrain
   grid), and a code map `regions/common/landcover_map_<source>.csv` (code to class or group of
   `regions/common/landcover.toml`; mixed classes by weights).
3. Run `build_region.py <catchment>.toml --steps landcover,moisture`. Outputs are in
   `data/processed/<catchment>/landcover/` (rasters, `landcover.json` manifest,
   `units-<n>/shares.csv`, `units-<n>/moisture/`).
4. A region with other vegetation (peak season in another month, other classes) copies
   `regions/common/landcover.toml` to `regions/<country>/landcover.toml`, edits it and points
   `[landcover] table` at it; `[phenology] peak_doy` sets the canopy peak. New classes need
   codes in the maps and parameters in the table; the Rust code has no class names.
5. Run the basin with `--landcover-shares data/processed/<catchment>/landcover/units-<n>/shares.csv`
   (plus `--landcover-out DIR` to keep results apart) and calibrate as usual; the two land-cover
   levels join the parameter vector.

Without CORINE or HILDA+ coverage, drop the `landcover_changes` or `landcover_history` source:
the shares are then constant at the present WorldCover mix. With another moisture product,
write the same `links.csv` (`month,src_lat,src_lon,tgt_lat,tgt_lon,fraction`) and
`unit_cells.csv` and the Rust side is unchanged.

## Run

```sh
uv run --project pipeline python -I pipeline/build_region.py \
  regions/austria/catchments/ybbs-greimpersdorf.toml --steps landcover,moisture
upstream-cli basin <units> <forcing> <discharge.csv> 0 ... \
  --landcover-shares data/processed/<catchment>/landcover/units-200/shares.csv \
  --landcover-out data/processed/<catchment>/landcover/run \
  --moisture-links data/processed/<catchment>/landcover/units-200/moisture/links.csv \
  --moisture-cells data/processed/<catchment>/landcover/units-200/moisture/unit_cells.csv \
  --calibrate 3000 --lc-experiments 1991-2020
```

Land-use experiments are defined in `regions/common/landcover_experiments.toml`.

## Limits and open points

- No lateral flow between tiles and no interaction of tiles through the shared aquifer cell
  other than recharge.
- Canopy and snow interception of snowfall are not modelled; forest snow enters only through
  the melt scale.
- One phenology curve for all vegetation; deciduous versus evergreen differ only through
  `kc_min` and `lai_min`.
- Impervious runoff reaches the river on the same day without sewer routing or infiltration
  of the pervious part of towns.
- Class parameters are literature midpoints marked `estimate`; check each against its
  primary source before it is treated as a game constant (see AGENTS.md).
