# Layered soil

Roadmap item 12 (`docs/design.md`, section 9). Code: `sim/upstream-sim/src/soil.rs` (the layered soil),
`sim/upstream-sim/src/land.rs` (the switch in the land column), `sim/upstream-sim/src/landcover/` (class rooting
depth, root distribution and infiltration factor), `Basin::set_compaction` in `basin.rs`; command line
`upstream-cli basin --soil-layers 1`; pipeline key `soil_layers = true` in `[calibration]` of a catchment TOML.
Calibration and validation numbers: `docs/validation.md`, "layered soil and new donors". Units: mm, mm per day, m.

## 1. Why

The HBV soil of the land column is one bucket per unit: rain enters it unless the bucket is wet, and evaporation
takes from it whatever the roots reach. The game needs three things the bucket cannot give:

- **fast runoff from a dry, crusted or compacted topsoil** (a summer thunderstorm on a field after harvest runs off;
  the same storm on a forest soil soaks in), so that land use and soil care change floods and erosion;
- **early and deep drought** as two states: a few hot weeks dry the topsoil (crops wilt, the fire risk rises) while
  the subsoil and the springs still hold water; a dry year empties both;
- **root uptake by depth**: deep-rooted forest keeps transpiring in a dry spell when grass has stopped, which is the
  green-water side of the land-use choices.

## 2. Formulation

Two layers per land column (per land-cover tile where the package has the land-cover layer): the **topsoil** with
capacity `C1` and the **subsoil** with capacity `C2`, together the field capacity `FC` of the bucket (the calibrated
plant-available water of the root zone). The response zones (upper zone, lower zone or the aquifer and karst
stores) are unchanged. A day:

1. **Frozen ground** (if on, `docs/modules/soil-frost.md`): the frozen share of rain and melt runs off at the
   surface, as before.
2. **Infiltration excess** (Hortonian runoff) of the rain on the unfrozen surface. In units with the hourly step
   (`docs/modules/subdaily.md`) the cascade's hourly rain meets the hourly capacity `F / 24`
   (`SoilLayers::rain_hours`, `hourly_infiltration_excess`); otherwise: within a rain day the rain
   intensity `i` is exponentially distributed with mean `P / D` (`P` the day's rain, `D` the hours with rain), the
   storm-intensity model of the derived-distribution approach (Eagleson 1978, Water Resources Research 14, 713-721).
   With an infiltration capacity `f` (mm/h) the expected excess over the day is
   `E[(i - f)+] D = (P / D) exp(-f D / P) D = P exp(-F / P)`, `F = f D` the daily infiltration capacity (mm/day).
   Only `F` enters, so the storm duration needs no data. `F` is
   `F = F_ref * k_class * 10^(-d c) * (1 - rho * max(0, 1 - w1 / w_r))`:
   - `F_ref`: capacity of the reference surface (pasture), **calibrated** (`infiltration_capacity_mm`, 10 to 1800,
     that is 0.4 to 75 mm/h on the hourly step). Upper bound: pastures in the Stubai Valley shed on average 0.18 of a
     simulated storm of 90 mm/h, so about 74 mm/h infiltrated (Leitinger et al. 2010, Journal of Hydrology 385,
     95-104, abstract read). Until 2026-12-15 the bound was 500 mm/day. It had been set for the daily formula, where
     `F = f D` with the `D` hours of rain of the day, about 7 at the stations of the cascade: 71 mm/h. The hourly step
     divides `F` by 24, so the same bound allowed 21 mm/h only and forced infiltration excess on every donor, most of
     all on the loess of the Goellersbach;
   - `k_class`: land-use factor of the class (`infiltration_factor` in `regions/common/landcover.toml`): forest 3
     (macropores and litter; about a factor 3 between tree cover and other land in the meta-analysis of Ilstedt et
     al. 2007, Forest Ecology and Management 251, 45-51), shrub 2, grass and wetland 1, cropland 0.6 (tillage crust),
     urban green and bare ground 0.5 (estimates);
   - `c`: compacted share of the surface (0 to 1), a game lever (`Basin::set_compaction`); `d = 1`: full compaction
     lowers the capacity by one order of magnitude (reductions of the saturated conductivity of compacted topsoils
     by about one order of magnitude, Alaoui, Lipiec and Gerke 2011, Soil and Tillage Research 115-116, 1-15; the
     abstract was not retrieved in the check of 2026-11-24, so the value stays a literature recollection). With a
     reference compaction `c_ref` (`Basin::compaction_reference`, the compaction of the calibration period) the factor is
     `10^(-d (c - c_ref))`: the calibrated `F_ref` belongs to the soil of the calibration years, a looser soil infiltrates
     more. A land-cover class takes `c` and `c_ref` times its `compaction_exposure` (`regions/common/landcover.toml`:
     cropland 1, grassland 0.5, other classes 0, estimates), so the unit's compaction is that of its fields;
   - water repellency of a dry topsoil: below the critical wetness `w_r = 0.4` of the topsoil (`w1 = S1 / C1`) the
     capacity falls linearly to `1 - rho = 0.5` of its value at a completely dry topsoil. Repellency of dry soils is
     widespread under forest and grass (Doerr, Shakesby and Walsh 2000, Earth-Science Reviews 51, 33-65) and vanishes
     above a critical water content (about 28 % by volume in the forest soils of Doerr and Thomas 2000, Journal of
     Hydrology 231-232, 134-147). `rho` and `w_r` are estimates, not calibrated.
   Snowmelt infiltrates at the low rates of melt and is not subject to the excess. The excess leaves as fast runoff on
   the same day (in karst units it enters the karst like the rest of the water leaving the soil).
3. **Saturation excess**: of the infiltrated water the share `w^beta`, the contributing area of the HBV soil
   (Gao et al. 2019, HESS 23, 787-809, eq. 1), recharges the response zones; the share `saturation_runoff_share` of the
   rain on that area stays on the surface and leaves as surface runoff instead (a fixed value of the parameter file, 0
   when absent; 0.15 in the country donors, `docs/modules/calibration.md`). Physical range 0 to 0.5: new water made up
   0.46 to 0.50 of the flood peak on average in the Hydrological Open Air Laboratory Petzenkirchen, Lower Austria,
   66 ha, by all surface paths together (Szeles et al. 2024, EGU24-20344). `w` is the wetness
   of the whole root zone `(S1 + S2) / FC` and `beta` the calibrated HBV exponent (Bergstroem 1995, in Singh (ed.),
   Computer Models of Watershed Hydrology, 443-476: the share of the catchment that is saturated and contributes). The
   rest enters the topsoil.
4. **Percolation between the layers**: water above `C1` drains into the subsoil, water above `C2` leaves as
   recharge: a cascade of stores filled to field capacity, as the soil layers of SWAT (Neitsch et al. 2011, Soil and
   Water Assessment Tool Theoretical Documentation 2009, section 2:3.2) and HYPE (Lindstroem et al. 2010, Hydrology
   Research 41, 295-319). Recharge feeds the upper response zone, and its percolation the aquifer cell or the karst
   stores of the unit, as before.
5. **Root water uptake by depth**: the roots follow the cumulative distribution `Y(d) = 1 - b^d` (`d` in cm) of Gale
   and Grigal (1987) with `b` per vegetation type from Jackson et al. (1996, Oecologia 108, 389-411, table 1):
   temperate coniferous forest 0.976, temperate deciduous forest 0.966, sclerophyllous shrubs 0.964, crops 0.961,
   temperate grassland 0.943 (also wetland and urban green), tundra 0.914 (bare alpine ground); 0.966 (all biomes)
   without land cover. The topsoil holds the share `r1 = Y(z1) / Y(z)` of the roots, `z1` the topsoil depth and `z`
   the rooting depth. Each layer's stress factor is the bucket's `f_i = min(1, S_i / (lp C_i))`. Uptake is
   compensated after Jarvis (1989, Journal of Hydrology 111, 107-117): with the weighted stress index
   `omega = r1 f1 + r2 f2`, actual evapotranspiration is `PET * min(1, omega / omega_c)`, taken from the layers in
   proportion to `r_i f_i`. `omega_c` (`uptake_critical`, 0.3 to 1) is **calibrated**; `omega_c = 1` is
   uncompensated uptake, smaller values let the wetter layer make up for the drier one.

**Layer geometry.** `C1 = topsoil_share * FC_ref`, `topsoil_share` **calibrated** (0.1 to 0.6), `FC_ref` the field
capacity of the reference rooting depth (1 m without land cover, the area-weighted rooting depth of the reference
mix with it). A land-cover class scales its field capacity by its rooting depth (as before) but keeps the same
topsoil: deeper roots add subsoil, so forest (1.2 to 1.5 m) has more subsoil water than grass (0.6 m) and reaches
it. The topsoil depth is `z1 = topsoil_share * z_ref`; with `topsoil_share = 0.3` and 1 m it is the upper 30 cm.

**Parameters.** Three calibrated (`topsoil_share`, `infiltration_capacity_mm`, `uptake_critical`), in a block of
their own in the parameter vector after the glacier parameters; the existing land, aquifer, karst and glacier
parameters are recalibrated with them. Literature constants (rooting depth, `b`, `k_class`, `d`, `rho`, `w_r`) are
defaults of `SoilLayers` and columns of the class table.

**Nesting.** With an infinite infiltration capacity, `omega_c = 1` and roots distributed like the storage, the layered
column partitions every input exactly as the bucket and evaporates the same while both layers are equally wet (test
`nests_the_bucket`). Calibration can therefore always fall back close to the bucket.

## 3. Switch and compatibility

`land::Params::layers: Option<SoilLayers>`: `None` is the bucket, unchanged bit for bit (the subsoil state stays 0
and every flux is the same). Parameter files record `soil_layers = 1` and the three values; without the switch the
values are ignored. Readers: `upstream-cli basin` (also `--soil-layers 1`), the country model (per donor), the assembly,
quality, MODFLOW and irrigation tools, and the game package (`package::parse_params`). Packages that were not
recalibrated keep their bucket.

## 4. Game levers

- **Land use** (`land_use` action, `Basin::change_land_use`): the class shares of the unit change, and with them the
  infiltration factor, rooting depth and root distribution of the tiles. Turning fields into forest lets more of a
  storm infiltrate and keeps transpiration going in dry spells; turning them into town sheds the impervious share
  and lowers the infiltration of the urban green.
- **Compaction** (`Basin::set_compaction(unit, share)`, 0 to 1, `Basin::compaction`), set by the game every season
  (`sim/upstream-godot/src/actions/flood_land.rs`, rules `[compaction]` and `[soil_care]` of
  `regions/common/landscape.toml`):
  - **baseline path** of the compacted share of the field surface: 0.05 (1950), 0.08, 0.14, 0.20, 0.26, 0.30, 0.33,
    0.35 (2020), constant after. Combine harvesters grew from about 4 t (1958) to about 36 t (2020) and their front
    wheel loads from 1.5 t to 12.5 t (Keller and Or 2022, PNAS 119, e2117699119, read); about 36 percent of European
    cropland subsoils are compacted (Harbo et al. 2025, European Journal of Soil Science, secondary). The shares are game
    values that follow the machinery weights. The reference of the calibrated soil is the mean of the path over
    1963-1992 (most donors' calibration years): 0.19;
  - the compaction follows its target with a time constant of 2 years when it rises and 10 years when it falls
    (compacted soil "may persist for decades", Keller et al. 2021, Soil Science Society of America Journal 85,
    1002-1020, abstract read; estimates);
  - **soil-protection law** (`soil_protection`, `PolicyKind::SoilProtection`, "Land, fields and roads" in the law window): target
    times `1 - 0.4 q` at strictness `q` (compliance-adjusted; axle-load and tyre-pressure limits, no traffic on wet soil;
    estimate); farmers and rural communities oppose it;
  - **soil-care programme** (`Action::SoilCare { unit }`, project `soil_care`): controlled traffic (fixed wheel lanes),
    lighter machines and cover crops on the farmland of one unit, target times `1 - 0.6` while it runs (game value;
    controlled traffic lowered runoff by 36 percent against wheeled plots, Li et al. 2007, Soil and Tillage Research 97,
    282-292, secondary). Set-up 100 EUR/ha, 150 EUR/ha and year (OEPUL 2023 catch-crop premiums 81 to 220 EUR/ha and
    year, AMA information sheet October 2025, read); farmers +0.15 target points per percent of the farmland enrolled.
  The path is applied only to packages with land cover (which knows the fields). It has no effect on the bucket: where a
  unit runs the single store, the tool, the quote and the inspector say that nothing changes.
- **Display**: `unit_topsoil` and `unit_subsoil` (GDExtension) give the two layers; `unit_soil` and `catchment_soil`
  report both together.

## 5. Calibration

All twelve donors of the country model carry the layered soil (2026-11-24, `docs/validation.md`, "layered soil and new
donors" and "steady-state spin-up, twelve donors and parameter zones"): three DDS seeds per catchment, the seed with the
best calibration objective kept; the parameter zones of the country model are calibrated the same way inside it
(`docs/modules/country.md`, 1.3). Selected values:

| Donor | topsoil_share | infiltration_capacity_mm | uptake_critical | field_capacity mm |
|---|---|---|---|---|
| Ybbs at Opponitz | 0.24 | 436 | 0.45 | 263 |
| Ybbs at Greimpersdorf | 0.22 | 487 | 0.66 | 225 |
| Traun at Steeg | 0.28 | 1794 | 0.75 | 307 |
| Oetztaler Ache at Tumpen (converted) | 0.59 | 934 | 0.90 | 373 |
| Lafnitz at Rohrbach | 0.49 | 1146 | 0.64 | 296 |
| Gurk at Maitratten-Gnesau | 0.60 | 1404 | 0.76 | 289 |
| Liesing at Kammern | 0.53 | 1068 | 0.52 | 363 |
| Kainach at Voitsberg | 0.53 | 880 | 0.68 | 290 |
| Grosse Rodl at Rottenegg | 0.44 | 1322 | 0.43 | 77 |
| Kamp at Zwettl | 0.53 | 1188 | 0.96 | 107 |
| Goellersbach at Obermallebarn | 0.10 | 1020 | 0.91 | 266 |
| Bregenzerach at Au | 0.13 | 1566 | 0.33 | 221 |

These are the sets for the hourly step (2026-12-15; the two Ybbs donors 2026-11-25, with the old bound of 500 mm/day).
The game package of the Oetztal has its own set (topsoil_share 0.30, 1,568 mm/day converted from the daily 457).
The daily sets of 2026-11-24 fitted discharge as well as the bucket did (best calibration objective higher in 10 of 11
catchments by 0.001 to 0.027, validation equal within the seed noise), but six of them ended at the old upper bound. With
10 to 1,800 mm/day only the Traun (1,794) ends near the bound. The capacity is still weakly identified by daily discharge:
the three seeds differ by 120 to 530 mm/day at the Gurk, the Goellersbach and the Kamp. A soil map or sub-daily discharge would be
needed to identify it.

## 6. Tests

`soil.rs`: water balance closes to round-off over 20 years (with and without frost and the lower zone), stores stay
within their capacities; the infiltration formula, the compaction factor and the repellency factor; the Jackson root
fractions and the layer capacities; compaction raises fast runoff for the same storm (and less water enters the
soil), a forest surface sheds less; deep roots keep transpiring longer in a dry spell, compensated uptake keeps closer
to the demand, the topsoil dries first; nesting of the bucket; the parameter-file switch.
`landcover/basin_tests.rs`: basin balance through a land-use change and a compaction change with the layered soil;
more forest lowers and compaction raises the fast runoff of a storm in a basin; the bucket ignores compaction; a forest
unit (exposure 0) ignores compaction, the reference compaction reproduces the absolute run and a looser field sheds less.
`soil.rs`: the reference factor `10^(-d (c - c_ref))`. `actions/flood_land_tests.rs`: the compaction follows the path,
the law and the programme lower it slowly, the single-store package gets the note; `landscape_actions.rs`: the path and
its reference.
`package.rs`: the switch in a package parameter file.

## 7. Limits

- One topsoil depth per basin (calibrated share of the reference root zone), no soil texture map: the infiltration
  capacity and the layer capacities do not vary with soil type inside a basin. A soil map (for example the European
  Soil Database or SoilGrids) would set `F_ref` and `C1` per unit.
- Daily step: the intensity distribution stands in for sub-daily rain; convective storms that bring a day's rain in
  an hour are not separated from long frontal rain of the same total.
- No capillary rise from the subsoil into the topsoil and no lateral flow between tiles.
- The repellency constants and the class infiltration factors other than forest are estimates.
- Compaction acts only on the surface infiltration; the subsoil conductivity and the percolation are not changed. At
  the daily step the effect shows in summer storms on farmland units (a 60 mm storm on the most agricultural unit of
  Greimpersdorf: 9.3 mm runoff with the 1950 compaction, 18.2 mm with that of 2020; `docs/validation.md`), hardly in the
  annual floods of the Ybbs, which come from long rain and snowmelt.
