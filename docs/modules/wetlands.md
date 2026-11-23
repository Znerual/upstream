# Wetlands (roadmap module 3, part "wetlands")

Code: `sim/upstream-sim/src/wetland.rs` (store and layer), `basin.rs` (integration, `with_wetlands`,
`set_wetland_share`), `sim/upstream-cli/src/wetland_cmd.rs` (extent table, `basin --wetlands`),
`sim/upstream-godot/src/landscape_actions.rs` (drain and restore order); data in
`pipeline/wetland_rasters.py` and `regions/common/wetlands.toml`. Units: mm and mm per day, shares
of the unit area, days.

## Formulation

The wetland routine of SWAT (Neitsch, Arnold, Kiniry, Williams 2011, Soil and Water Assessment Tool
Theoretical Documentation, Version 2009, Texas Water Resources Institute TR-406, chapter 8:1
"Equations: impoundment water routing", section 8:1.2 ponds and wetlands; equation numbers checked
against the PDF text, 2026-11-23), written as a depth over the wetland area because the area is
fixed by the data:

| SWAT | Meaning | Here |
|---|---|---|
| 8:1.2.1 | `V = V_stored + V_flowin - V_flowout + V_pcp - V_evap - V_seep` | the daily balance of `Wetland::step` |
| 8:1.2.7 | `V_pcp = 10 R_day SA` | rain on the wetland surface (the forcing's precipitation, snow as water equivalent) |
| 8:1.2.8 | `V_flowin = fr_imp 10 (Q_surf + Q_gw + Q_lat) (Area - SA)` | the share `fr_imp = min(1, catchment_ratio x wetland share)` of the unit's runoff to the river (land runoff, interflow, springs and aquifer drain) enters the wetland and is taken from the river inflow |
| 8:1.2.9 | `V_evap = 10 alpha E_0 SA`, alpha 0.6 | `evaporation_coefficient x ET0`, default 1.05 (FAO-56 table 12, shallow open water; cattail and bulrush 1.20), limited to the water present |
| 8:1.2.10 | `V_seep = 240 K_sat SA` | **left out**: fens, bogs and floodplain gleys have a very low bottom conductivity and SWAT gives no default; groundwater exchange of the wetland is not modelled |
| 8:1.2.14 to 8:1.2.16 | outflow 0 below `V_nor`; `(V - V_nor)/10` between `V_nor` and `V_mx`; `V - V_mx` above | `normal_depth_mm`, `max_depth_mm`, `release_days` (10) on the stored depth |

The wetland area is taken out of the unit's land share (as for a lake): the land column runs on
`land_fraction x (1 - wetland share)`, so rain and evaporation are not counted twice and the
basin balance (`storage_mm`, `precipitation`, `evapotranspiration` means) includes the store.
When the land-cover layer is on, its tiles of the group named in `landcover_group` are removed at
attach time (their water is released to the reach, the other classes keep their proportions) and
the history of later years does not bring them back.

### Why this formulation

- SWAT's store has four numbers (normal and maximum depth, evaporation coefficient, draining
  share), all with a physical meaning, none calibrated, and it is what the three candidates
  share at their core: it delays the flood (release at one tenth of the excess per day), holds
  water for the dry season (storage above the normal depth is released slowly, below it not at
  all) and evaporates near the potential rate.
- HYPE (Lindstroem et al. 2010, Hydrology Research 41, 295-319, internal and outlet wetlands)
  uses the same store with a rating-curve outlet; the outlet needs a rating coefficient per
  wetland that no open dataset gives. WaterGAP (Doell et al. 2003, J. Hydrol. 270, 105-134) needs
  wetland maps with a storage depth and works at 0.5 degrees with river-fed global wetlands;
  CaMa-Flood floodplains need a river network with floodplain topography at a finer resolution
  than the 200-unit networks here. Parsimony and data availability decide for SWAT.
- No calibrated parameter was added: the calibration vector is unchanged. The values of
  `regions/common/wetlands.toml` are literature or design values and are marked as such
  (`normal_depth_mm` 200, `max_depth_mm` 600, `catchment_ratio` 10 are estimates; SWAT has no
  defaults for them).

Not modelled: seepage and groundwater feeding of the wetland, peat accumulation and subsidence,
a water-table dependent evaporation, snow storage on the wetland (rain and snow are added as
water equivalent on the day they fall), wetland water quality (nutrient retention), flooding
from the river (the wetland is fed by local runoff, not by overbank flow of the reach).

## API

```rust
let layer = WetlandLayer::new(WetlandParams::from_toml(text)?, shares_per_unit);
let basin = basin.with_wetlands(layer);          // after with_landcover
let released_m3 = basin.set_wetland_share(unit, 0.02);   // drain (lower) or restore (higher)
```

`BasinDay` adds `wetland_precipitation`, `wetland_evaporation` (mm over the basin, already inside
`precipitation` and `evapotranspiration`) and `wetland_storage` (mm over the basin).
Draining a wetland releases the water of the lost area to the reach and gives the land back its
area (the land stores are diluted over it, the reclaimed soil starts dry); restoring floods land,
whose water enters the reach, and the new wetland area starts empty. Both conserve water exactly.

## Data

`upstream-cli wetlands extent <units_dir> (--code RASTER:CODE,... | --pct RASTER,...) --out CSV`
writes `unit,share,wetland_km2,source` (shares of the unit area); `upstream-cli basin ...
--wetlands CSV [--wetland-params TOML] [--wetland-scale F]` attaches the layer. Python only
converts formats.

| Source | Role | Licence (checked 2026-11-23, `docs/verification.md`) |
|---|---|---|
| CORINE Land Cover 1990 to 2018, classes 411 inland marshes and 412 peat bogs (Umweltbundesamt Austria / EEA, rasters from `pipeline/landcover_rasters.py corine-at`) | mapped wetland extent with a 25 ha minimum mapping unit; small fens are missing | CC BY 4.0 (data.gv.at records, see `landcover.md`) |
| ESA WorldCover 2021 v200 class 90 herbaceous wetland | present extent at 10 m; **0 cells in both test catchments** (the class is rare outside coastal and lowland wetlands) | CC BY 4.0 (see `landcover.md`) |
| GLWD v2.0 (Lehner et al. 2025, ESSD 17, 2277-2329, doi:10.5194/essd-17-2277-2025; data doi:10.6084/m9.figshare.28519994), classes 08 to 21 and 24, 25 (lacustrine, riverine, palustrine, ephemeral and temperate peatland wetlands, 15 arc-second area layers converted to percent of the cell by `pipeline/wetland_rasters.py`) | wetland extent including modelled floodplains and the global peatland map; **reads as potential or natural extent** (see below) | CC BY 4.0 (figshare API licence field and hydrosheds.org product page) |
| Copernicus HRL Water and Wetness | not used (the 20 m wetness product is a surface wetness index, not an inventory; licence not checked) | not checked |

Extent per catchment (km2 and share of the catchment area):

| Catchment | CORINE 1990 | CORINE 2018 | WorldCover 2021 | GLWD v2 |
|---|---|---|---|---|
| traun-steeg (615.2 km2) | 1.04 (0.17 %) | 0.84 (0.14 %) | 0 | 21.0 (3.4 %) |
| ybbs-greimpersdorf (1061 km2) | 0.31 (0.03 %) | 0.32 (0.03 %) | 0 | 13.6 (1.3 %) |

The mapped present wetlands are tiny; GLWD gives 25 to 40 times more. GLWD v2 is a compilation of
inventories and models that does not remove drained land (the temperate peatland layers come from a
global peat map, the riverine classes from inundation modelling), so it is used here as the
**potential, pre-drainage extent**, and CORINE 1990 as the **remaining extent** around the start
of the calibration. Austrian figures for the loss are national and longer than the period:
nearly 90 % of the original peatland area drained or damaged (Umweltbundesamt, Moorinventar
Oesterreich), a loss of 48 % of open wetlands and raised bogs in two Salzburg municipalities
between 1953 and 2007 (Arming et al. 2008). No open dataset of the drained extent per year was
found (the Moorinventar Oesterreich was not checked for a licence). **Documented assumption:** the
wetland share is constant in time within a run (the extent table of one source); the history
is a game lever (drain, restore), and `--wetland-scale F` scales every share for a drained state.

## How to add a region

1. Run the land-cover raster steps (or `pipeline/landcover_rasters.py` alone) for CORINE and
   WorldCover into `data/processed/<catchment>/wetlands/`, and
   `uv run --project pipeline python -I pipeline/wetland_rasters.py glwd TERRAIN OUT ZIP 8 9 ... 25`
   for GLWD v2 (zip `GLWD_v2_0_area_by_class_ha_tif.zip` under `data/raw/wetlands/glwd2/`).
2. `upstream-cli wetlands extent <units dir> --pct ... --out <catchment>/wetlands/units-200/glwd2.csv`
   (or `--code <raster>:411,412`; the code lists are region choices, not in the Rust code).
3. Run with `--wetlands <csv>` and compare with and without (see the validation log). For a
   game package pass `--wetlands CSV --wetland-params TOML` to `export_landscape`; the package then
   has the component `wetlands` and the action `wetland` (drain or restore).

## Game action

`Action::Wetland { unit, share }` (kind `wetland` in the actions API with `unit` and `share`):
the wetland share of the unit area after the order. Lower than now drains, higher restores. The
order runs through the project `land_use` (delay, budget, approval) with the cost weight
`area_ha / unit_ha x factor`, factors in `regions/common/landscape.toml` `[wetland]` (restore 1.5,
drain 0.4, estimates like the land-use factors); an order may change at most 10 % of the unit and
reach at most 30 %. When the package has a wetland layer the land-use order refuses the wetland
group (use this action). Draining has no side effects other than hydrology and costs; the loss
of the ecosystem service is not priced here.

## Tests

`wetland.rs`: no outflow below the normal depth; release `(V - V_nor)/10` and `V - V_mx` against
hand values; evaporation limited to the water present; mass balance and bounds over 20,000 random
days; the analytic steady state `V_nor + 9 I` for a constant inflow `I` (outflow `(V - V_nor)/10`
equals `I`); runoff held back and returned (conservation); parameter and table parsing.
Basin: a layer with zero shares is bit-identical to no layer (1200 days, all outflows equal), the
basin balance closes over 1500 days, a wetland lowers the flood peak, draining and restoring
conserve the storage to 1e-9. Game: drain order through budget and delay with the balance closed,
restoring costs more than draining, refusals (no layer, land-use order with the wetland group,
too large a change).
