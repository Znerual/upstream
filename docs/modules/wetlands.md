# Wetlands (roadmap module 3, part "wetlands")

Code: `sim/upstream-sim/src/wetland.rs` (store and layer), `basin.rs` (integration, `with_wetlands`,
`set_wetland_share`), `sim/upstream-cli/src/wetland_cmd.rs` (extent table, `basin --wetlands`),
`sim/upstream-godot/src/landscape_actions.rs` (drain and restore order, approval), `wetland_views.rs` (map
view and inspector), `wetland_api.rs` (tool data), front end `frontend/scripts/wetland_tool.gd`; data in
`pipeline/wetland_rasters.py`, `regions/common/wetlands.toml` and the `[wetlands]` table of the region. Units: mm and mm per day, shares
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

Not modelled: seepage and groundwater feeding of the wetland is an opt-in exchange
(`[exchanges] wetland_bottom_conductivity_ms` and `wetland_bottom_thickness_m` of
`regions/common/groundwater.toml`, default off; `docs/modules/groundwater.md`, validation entry
2026-12-21-09); peat accumulation and subsidence, a water-table dependent evaporation, snow
storage on the wetland (rain and snow are added as water equivalent on the day they fall), wetland
water quality (nutrient retention), flooding from the river (the wetland is fed by local runoff,
not by overbank flow of the reach).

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

`upstream-cli wetlands extent <units_dir> (--code RASTER:CODE,... | --pct RASTER,...) [--exclude MASK,...]
--out CSV` writes `unit,share,wetland_km2,source` (shares of the unit area; `--exclude` leaves out the cells
where a mask raster is 1); `upstream-cli basin ... --wetlands CSV [--wetland-params TOML] [--wetland-scale F]`
attaches the layer. Python only converts formats.

**Extents of the game package** (step `wetlands` of `build_region.py`, a default step before `display`):

| Table (`wetlands/units-<n>/`) | Content | Role |
|---|---|---|
| `present.csv` | cells of `present_codes` in the land-cover raster `present_raster` of the region's `[wetlands]` table (Austria: CORINE 1990, 411 and 412) | wetland share at the start of the game, simulated by the store |
| `potential.csv` | GLWD v2 wetland classes without the GLWD cells that overlap a modelled lake or reservoir | upper bound of the restore order (at least the present share) |
| `glwd2.csv` | GLWD v2 wetland classes, all cells | the table of the validation runs |

Lake cells: `wetland_rasters.py lakes` takes the GLWD classes 01 to 03 (lakes and reservoirs, from HydroLAKES in
GLWD v2), groups them into water bodies (8-neighbourhood) and keeps those that contain, or touch, the pour point of
a water body of the catchment's table (`waterbodies.csv`, not dropped; coordinates from `candidates.csv`); every
GLWD cell of such a water body is masked. The lacustrine wetlands that GLWD puts into the same 15 arc-second cells
as the Hallstaetter See or the Gosausee are then no restoration potential (they are lake in the model). A catchment
without a water-body table keeps all GLWD cells. `export_landscape` writes the component `wetlands`
(`wetlands.csv`, `wetlands.toml`, `potential.csv`) when either table has area, so a catchment with no mapped but
some restorable wetland gets an empty store that the player can fill.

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

Without the cells of modelled lakes the GLWD extent is 17.2 km2 (2.79 %) in the Traun and 9.9 km2 (1.95 %) in
the upper Ybbs at Opponitz, where CORINE 1990 maps 0.31 km2 (0.06 %, one unit).

The mapped present wetlands are tiny; GLWD gives 25 to 40 times more. GLWD v2 is a compilation of
inventories and models that does not remove drained land (the temperate peatland layers come from a
global peat map, the riverine classes from inundation modelling), so it is used here as the
**potential, pre-drainage extent**, and CORINE 1990 as the **remaining extent** around the start
of the calibration. Austrian figures for the loss are national and longer than the period:
nearly 90 % of the original peatland area drained or damaged (Umweltbundesamt, Moorinventar
Oesterreich), a loss of 48 % of open wetlands and raised bogs in two Salzburg municipalities
between 1953 and 2007 (Arming et al. 2008). No open dataset of the drained extent per year was
found; the Moorinventar Oesterreich (2025) is not open, but the mire cadastre of 1911 (polygons) and the
Moorschutzkatalog 1992 (points) of the Umweltbundesamt are (CC BY 4.0). Against them CORINE is spatially specific
but misses the small mires and GLWD is an area-generous, diffuse upper bound (9 times the 1911 mire area of the
Traun; no 1911 mire in the Ybbs catchments); details in `docs/validation.md`, 2026-11-23, "wetland layer in the
game packages". **Documented assumption:** the
wetland share is constant in time within a run (the extent table of one source); the history
is a game lever (drain, restore), and `--wetland-scale F` scales every share for a drained state.

## How to add a region

1. Add a `[wetlands]` table to the region's `region.toml`: `glwd_url`, `glwd_classes`, and for the
   present extent `present_raster` (a land-cover raster of the landcover step, for example
   `corine-at-1990`) with `present_codes` (its wetland codes). Without `present_raster` the present
   extent is empty and the layer holds only the restoration potential.
2. `build_region.py <catchment.toml> --steps wetlands,display` writes the GLWD percent rasters, the
   lake mask (when the catchment has water bodies), `present.csv`, `potential.csv` and `glwd2.csv`, and
   the package component `wetlands`. `[wetlands] enabled = false` in a catchment TOML switches the step
   and the component off.
3. Check the present extent at fixed parameters (`basin --params ... --wetlands present.csv`) against
   the run without it, as in the validation log, before relying on the package.

## Hydrology in the game

With the present extent the store is active in every package that has the layer: at the calibrated parameters the
CORINE extent changes the validation scores of the Traun, the Ybbs at Greimpersdorf and at Opponitz by at most 0.001,
and in the game the outlet volume over 120 seasons by -0.02 % (largest season 0.17 %). The layer therefore stays
consistent with the calibration, which was made without it. Restoring towards the potential changes the hydrology:
flood peaks of the unit fall a little; low flows rise where the slow release dominates and fall where the open-water
evaporation does (Traun +0.3 %, Ybbs -1.6 % for the whole potential at the outlet). The depths and the release
constant hardly matter at the outlet (sensitivity in `docs/validation.md`); the contributing ratio matters most.

## Game action

`Action::Wetland { unit, share }` (kind `wetland` in the actions API with `unit` and `share`):
the wetland share of the unit area after the order. Lower than now drains, higher restores. The
order runs through the project `land_use` (delay, budget, approval) with the cost weight
`area_ha / unit_ha x factor`, factors in `regions/common/landscape.toml` `[wetland]` (restore 1.5,
drain 0.4, estimates like the land-use factors); an order may change at most 10 % of the unit and
reach at most the restoration potential of the unit (30 % of the unit without a potential table).
When the package has a wetland layer the land-use order refuses the wetland group (use this action;
the land-use tool hides its wetland slider). The finished order is applied at the start of the next
season and produces a message of kind `wetland`. The preview applies the order to the ensemble and
adds the highest and lowest daily flow of the unit's reach (targets `PeakDischarge`, `LowDischarge`).

Interest groups (`[[wetland.approval]]` in `regions/common/landscape.toml`, groups of
`regions/common/groups.toml`): the net change of the wetland area against the start, in percent of
the basin area, shifts the target approval by `points_per_percent` every season while it lasts:
farmers -5 per percent restored (restoring takes farmland out of production; draining gives it, the
drained land becomes farmland), environmental groups +8. The game sends them as `Decisions::shocks` of
the society crate, which adds them to the season's shocks; the "why" panel names them "wetlands
restored" or "wetlands drained". A season's shift acts like a policy stance: approval moves towards
`baseline + shift` with the group's inertia. Farm output is not modelled in the economy of the
society crate (its output gap only counts water shortages), so the farmers' group carries the
benefit of drained land. The weights are game-design estimates (status estimated).

## Map view and tool

View `wetlands` (`regions/common/views.toml`, `wetland_views.rs`), drawn at display resolution with the
wetland cells on the lowest cells of a unit (valley floors, an illustration; the shares are data):

| Level | Needs | Shows |
|---|---|---|
| 1 | always | wetland of the land-cover map, restored and drained area of the player's orders |
| 2 | `nmhs` or `surface_water_mapping` | plus the restoration potential (former wetland and peat soil) |
| 3 | plus `hydrological_model` | the wetland cells by storage state (low, normal, full and releasing), a model estimate with relative error `0.3 x band_width(storage)` |

Inspector rows: wetland now, at the start, restored or drained by the player, restorable (level 2),
stored water with its uncertainty (level 3). The build tool "Wetland" (`wetland_tool.gd`, shown only for
packages with the layer) sets the wetland share after the order with a slider whose limits come from
`UpstreamActions.wetland_info` (change per order, potential); cost, delay, effect and approval shift come
from the common quote, the preview from the common preview.

## Tests

`wetland.rs`: no outflow below the normal depth; release `(V - V_nor)/10` and `V - V_mx` against
hand values; evaporation limited to the water present; mass balance and bounds over 20,000 random
days; the analytic steady state `V_nor + 9 I` for a constant inflow `I` (outflow `(V - V_nor)/10`
equals `I`); runoff held back and returned (conservation); parameter and table parsing.
Extent: the exclusion mask (`wetland_cmd.rs`). Basin: a layer with zero shares is bit-identical to no layer (1200 days, all outflows equal), the
basin balance closes over 1500 days, a wetland lowers the flood peak, draining and restoring
conserve the storage to 1e-9. Game: drain order through budget and delay with the balance closed,
restoring costs more than draining, refusals (no layer, land-use order with the wetland group,
too large a change, above the potential), the approval shocks and the message of a finished
restoration, the preview with the order applied, the view levels and inspector rows
(`actions/landscape_tests.rs`), the shock passthrough of the society crate (`turn.rs`), and the
ignored package comparison `real_wetland_layer_keeps_the_discharge_of_the_package`. The smoke test
(`landscape_checks.gd`) orders a restoration when the package has the layer.
