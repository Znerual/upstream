# Soil erosion and sediment

Roadmap item 16 (`docs/design.md`, section 9). Code: `sim/upstream-sim/src/sediment/` (`rusle.rs` the soil-loss
factors, `terrain.rs` the grid computations, `mod.rs` the layer), `Basin::with_sediment` / `set_sediment` /
`set_soil_care` in `basin.rs`, `Reservoir::deposit_sediment` in `lakes.rs`, the turbidity terms of
`quality/treatment.rs` and `quality/supply.rs`; command line `sim/upstream-cli/src/sediment_cmd.rs`; game
`sim/upstream-godot/src/sediment_view.rs`, `landscape.rs` (component `sediment`), `frontend/scripts/views.gd`
(inspector charts). Constants: `regions/common/sediment.toml`, each with its source and status. Validation:
`docs/validation/` (entry "Soil erosion and suspended sediment"). Units: t (dry mass), mg/L, m3, MJ mm ha-1 h-1,
t ha h ha-1 MJ-1 mm-1, km2 and ha, days.

## 1. Why

Land use changes the water quality not only through nitrate: bare fields wash soil into the rivers, the rivers carry
it to the intakes as turbidity, and the reservoirs fill with it. Before this module the reservoirs lost a fixed 0.75 %
of their capacity a year whatever happened upstream, and the drinking-water chain knew turbidity only as the heavy-rain
term of the treatment stages. The module gives the land levers (land use, the soil-care programme, compaction,
wetlands, floodplains, reservoirs) a sediment effect the player can see on the map and in the treatment costs.

## 2. Formulation

Per unit and day, after the river step of the basin:

1. **Soil loss** by RUSLE (Renard et al. 1997, USDA Agriculture Handbook 703) at a daily step, `A = R K LS C P`:
   - **Erosivity** `R` of the day from the unit's rain as a gauge measures it (the liquid rain of the land column
     divided by the calibrated catch correction): `EI30 = a P^b` for `P >= 12.7 mm` (Richardson, Foster and Wright
     1983, Transactions of the ASAE 26, 153-157; `b = 1.81`, `a` 0.41 from May to September and 0.18 otherwise, as
     restated by Xie et al. 2016, Journal of Hydrology 535, 547-558, eq. 11). Both scales are multiplied by 0.445 so
     that the Austrian units of the country forcing reach the national May-October mean of 1085 MJ mm ha-1 h-1 of
     1995-2015 (159 stations with 15-minute data, Mitrovits et al. 2019, EGU2019-13410). No erosion under a snow cover
     above 5 mm water equivalent.
   - **Erodibility** `K` per terrain cell from the EPIC equation (Williams 1995; SWAT Theoretical Documentation 2009,
     eqs. 4:1.1.5 to 4:1.1.9) with the SoilGrids 2.0 sand, silt, clay and organic carbon (0-5 and 5-15 cm, weighted
     1:2), converted to SI by 0.1317 (Foster et al. 1981) and reduced by the coarse fragments as stone cover
     (`exp(-0.04 (Rc - 10))`, Poesen et al. 1994 as used by Panagos et al. 2014). Compaction of the fields raises K
     through the permeability term of the erodibility nomograph (`2.5 (p - 3)` in `100 K`, Wischmeier and Smith 1978,
     eq. 3): full compaction against the reference of the calibration (one order of magnitude of conductivity,
     `docs/modules/soil.md`) is two permeability classes.
   - **Topography** `LS` per cell: L of Desmet and Govers (1996) with the contributing area at the cell inlet (at
     most 305 m of slope length), S of McCool et al. (1987) and the length exponent of McCool et al. (1989), on the
     Horn gradient of the terrain grid.
   - **Cover** `C` per land-cover group (forest 0.00116, cropland 0.233: EU means of Panagos et al. 2015; grassland
     0.008 calibrated on the national grassland soil loss; bare and sparse 0.1; sealed, water, ice and wetland 0),
     **practice** `P` (cropland 0.9883, the Austrian mean of Panagos et al. 2015, ESP 51, table 6).
   The group shares follow the land-cover layer of the basin (land-use change acts here); a basin without it uses the
   shares of the reference map. The static product `K LS` is the mean over the group's cells in each unit, so a
   field on the valley floor and a meadow on a steep slope keep their own topography.
2. **Delivery** to the reach: the same sum with `K LS SDR`, where the delivery ratio of every cell comes from its
   connectivity index (Borselli, Cassi and Torri 2008: `IC = log10(D_up / D_dn)`, weighted by C, slope 0.005 to 1)
   through `SDR = 0.8 / (1 + exp((0.5 - IC) / 2))` (Vigiak et al. 2012; InVEST defaults). The karst share of the unit
   keeps its sediment underground; the share of the runoff that drains through a wetland leaves 70 % of its sediment
   there; glacier runoff carries glacial flour at 1500 mg/L (calibrated; the Rofenache at Vent carries 0.54 g/L on
   average over all its water with 28 % glacier cover, Schmidt et al. 2022, Earth Surface Dynamics 10, 653-669).
3. **Transport** through the reaches, upstream first: each reach is a mixed box of suspended mass. The transport
   capacity is the simplified Bagnold form of SWAT, `c_max = c_sp v^1.5` (SWAT 2009, eqs. 7:2.2.1 to 7:2.2.5) with the
   velocity at the day's flow `v = v_mean (Q / Q_mean)^0.34` (Leopold and Maddock 1953), `v_mean = Q_mean / (W d)` from
   the downstream hydraulic geometry `W = 7.2 Q^0.5`, `d = 0.27 Q^0.39` (Moody and Troutman 2002, as in
   `channel.rs`) at the running mean flow; the routing velocities of the hydrology are effective parameters of the
   donor calibrations and are not used. Above the
   capacity the excess settles on the bed; below it the water takes up the bed deposits, and above a critical flow
   (twice the running mean) the channel itself erodes by the SWAT channel erodibility, scaled by the reach gradient
   (the slope in the bed shear stress), the excess shear stress `(Q / Q_c)^0.4 - 1` and the **sediment supply of the
   unit's rocks**: the lithology factor L of the BQART model (Syvitski and Milliman 2007, Journal of Geology 115, 1-19,
   section "Lithology Factor": 0.5 hard acid plutonic or high-grade metamorphic, 0.75 mixed mostly hard, 1 carbonate,
   volcanic or mixed, 1.5 softer lithologies predominate, 2 sedimentary rocks, unconsolidated cover or alluvium, 3
   exceptionally weak), averaged over the unit's cells of the lithology map (`regions/austria/lithology_sediment.csv`
   assigns the classes of the GeoSphere map; crystalline 0.5, flysch, molasse and Quaternary 2, phyllite and
   metasediments of the greywacke zone 1.5; cells without a class count 1). Water going onto a floodplain or polder
   leaves its sediment there; intakes take it with the water. **Boundary inflows** (the cut points of the country
   model) carry a sediment rating `C = a (Q / Q_mean)^b` (`regions/austria/sediment_boundaries.csv`, fitted with
   `upstream-cli sediment rating` by least squares in logarithms with Duan's smearing, Ferguson 1986): the Swiss
   Rhine from the eHYD loads of Lustenau minus those of the Ill at Gisingen against the cut discharge, the Swiss Inn
   with the rating of the Inn at Innsbruck at the cut's mean flow, the German and Czech cuts with the rating of the
   Danube at Hainburg (the Bavarian GKD has public suspended-sediment stations under CC BY 4.0, not read yet). A lake
   or reservoir that takes only its own catchment's share of the unit's water (`RiverNetwork::waterbody_share`) lets
   the rest of the sediment bypass it.
4. **Lakes and reservoirs**: a mixed box whose settling rate keeps the share `TE = 1 - 0.05 / sqrt(tau)` of the load
   at the mean flow (Voeroesmarty et al. 1997 after the Brune curve; `tau` in years from 0.67 of the reservoir
   capacity, or the lake volume at the sill, over the running mean inflow). The settled mass fills a reservoir at
   1.1 t/m3 (`Reservoir::deposit_sediment`; the fixed `sedimentation_per_year` is set to zero while the layer is
   attached, also for reservoirs built later), so the capacity loss follows the catchment, and the trap efficiency
   falls as the reservoir fills.
5. **Karst springs** turn turbid after storms: water reaching the spring quickly through the conduits carries
   sediment flushed from the sinks and resuspended in the conduits (Pronk, Goldscheider and Zopfi 2006, Hydrogeology
   Journal 14, 473-484: base 0.3 NTU, a primary peak of 35 NTU with the step rise of discharge after a 21 to 48 mm
   storm in a Jura karst system). The spring turbidity is `0.1 + 2 max(0, Q / Q_mean - 2)` NTU, at most 50 NTU, with
   the running mean of the spring discharge (the form and the numbers are estimates around that event); it enters the
   raw water of the spring sources.
6. **Turbidity** of a surface source is its suspended sediment over 1.5 mg/L per NTU (van Hamel et al. 2025, Porte du
   Scex fit). It passes the treatment stages: filtration removes 98 % (coagulation and filtration), 90 % (slow sand)
   or 99 % (membranes); a disinfection stage loses log removal between 1 and 5 NTU of the water reaching it, half of
   it at 5 NTU and above (WHO criteria, the size an estimate); the coagulation cost follows the raw turbidity with the
   elasticity 0.25 (Dearmont, McCarl and Tolman 1998). The supply season reports the raw and tap turbidity and the days
   above 1 NTU (operational limit at the plant, Directive (EU) 2020/2184).

**Budget.** `delivered + glacier + channel = exported + withdrawn + floodplain + lake deposits + change of the reach,
bed and lake stores`, closed to round-off (test `sediment_mass_is_conserved_through_reaches_and_a_reservoir`).

## 3. Data and licences

| Data | Use | Licence |
|---|---|---|
| SoilGrids 2.0 (ISRIC; Poggio et al. 2021, SOIL 7, 217-240), sand, silt, clay, soil organic carbon, coarse fragments, 0-5 and 5-15 cm, read from files.isric.org by `pipeline/soilgrids_rasters.py` | K per cell | CC BY 4.0 (ISRIC README of the data folder: "publicly available under the CC-BY 4.0 License"); commercial use with attribution |
| ESA WorldCover 2021 (as in `docs/modules/landcover.md`) | C weights of the connectivity, group shares | CC BY 4.0 |
| Terrain grids of the catchments and the country | LS, connectivity | as in `docs/modules/country.md` |
| eHYD daily suspended loads (Schwebstoff-Tagesfracht, 34 stations, Hydrographic Service of Austria) | validation only (`pipeline/sediment_gauges_ehyd.py`: gauge table for `country run --sediment-gauges`) | as the other eHYD data, CC BY 4.0 |
| GeoSphere Austria, INSPIRE Geologic Units 1:200,000 Austria (`data/raw/geosphere-inspire-200k`) | dolomite and limestone test (`--lithology-detail`, not adopted) | CC BY 4.0 |
| NGP 2021 impounded reaches (`stau.gpkg`, Umweltbundesamt / BMLUK) | run-of-river impoundments (`--impoundments`, not adopted) | CC BY 4.0 |
| ESDAC RUSLE2015 layers (K, R, C, P, LS of the JRC) | **not used** | the ESDAC terms allow any use "including commercial gain" but forbid passing the data to third parties under any circumstances, so they cannot ship with the game or its packages |

Published figures quoted for calibration or comparison (numbers only, no data copied): Mitrovits et al. 2019 (national
erosivity), Schmaltz et al. 2020 (EGU2020-21695, national soil loss of farmland by RUSLE), Panagos et al. 2015 (C, P),
van Hamel et al. 2025 (SSC-turbidity, Alpine specific yields).

## 4. Running

```sh
uv run --project pipeline python -I pipeline/build_region.py regions/austria/catchments/ybbs-opponitz.toml --steps sediment,display
upstream-cli sediment prepare --dem <grid/dem> --units <units-N> --landcover <landcover/esa-worldcover-2021> \
  --map regions/common/landcover_map_esa-worldcover.csv --classes regions/common/landcover.toml \
  --soil <sediment/soilgrids> --out <sediment/units-N> [--rasters 1] \
  [--lithology-detail PREFIX --lithology-detail-table CSV] [--impoundments CSV]
uv run --project pipeline python -I pipeline/lithology_dolomite.py <insp_ge_gu_sg200_epsg4258.gpkg> <grid/dem> OUT
uv run --project pipeline python -I pipeline/impoundments_units.py <stau.gpkg> <units-N> OUT.csv
uv run --project pipeline python -I pipeline/sediment_gauges_ehyd.py <data/raw/ehyd/owf> <grid/dem> OUT_DIR
upstream-cli sediment erosivity --forcing <units-N/forcing> --units <units-N> --years 1995-2015 --owner AUT --target-summer 1085
upstream-cli basin ... --sediment <sediment/units-N> [--sediment-out DIR]
upstream-cli country run ... --waterbodies TABLE --sediment DIR --sediment-gauges CSV --sediment-owner AUT \
  [--sediment-max-elevation 1000] [--sediment-from 2008]
```

`--sediment-out` writes `years.csv` (erosivity, soil loss, delivered, outlet and lake sediment, reservoir fill),
`units.csv`, `groups.csv` (soil loss per land-cover group) and `outlet.csv` (daily discharge, SSC, load). The country
run writes `sediment/sediment-gauges.csv` (observed and simulated mean annual loads on the days with observations).

## 5. Game

- **Package component** `landscape/sediment/` (`units.csv`, `sediment.toml`; `export_landscape --sediment-params`).
  The game attaches the layer after the spin-up, so suspended sediment and bed start empty and the reservoirs fill
  from the campaign start; every season is recorded per unit (`Landscape::sediment_history`).
- **Levers that act**: land use (the C and `K LS` of the groups; turning fields into forest or meadow lowers the soil
  loss), the soil-care programme (cover crops lower the cropland C by 20 percent at full enrolment), compaction (path,
  soil-protection law, soil care: the nomograph term of K), wetland restoration (traps the sediment of the water that
  drains through it), floodplain reconnection and polders (keep the sediment of the water they take), reservoirs
  (trap and lose capacity; the existing `Reservoir::dredge` restores it), treatment plants (filtration holds back the
  turbidity before the disinfection). Buffer strips themselves are roadmap item 21.
- **View** "Sediment and turbidity" (`views.toml`): season mean suspended sediment of the reaches, log scale 1 to
  1000 mg/L in the load ramp, measured where a water-quality laboratory samples (new channel `suspended_sediment` with
  a large persistent error), estimated along the network elsewhere.
- **Inspector**: soil loss of the unit last season and per year over the seasons played (estimate of the soil-loss
  equation), the sediment that reached the river, soil care, the capacity its reservoir has left, and the raw-water
  turbidity where a laboratory samples; charts of the soil loss per season and of the reservoir capacity left
  (`views.gd sediment_chart`, x Year, y t/ha and % of the original).
- **Season report**: turbid drinking water (tap above 1 NTU on a tenth of the days of a unit and raw water reaching 5 NTU, the WHO single-sample value) as a caution; a
  reservoir passing 5, 10, 25, 50 or 75 % of capacity lost as a brief. Nothing otherwise.

## 6. Tests

`rusle.rs`: the erosivity law and its seasons, EPIC K against a hand calculation and the texture order, S and m of
McCool, L of Desmet and Govers equal to the plot formula on a uniform slope, the SDR and trap-efficiency shapes, the
stone and permeability terms. `terrain.rs`: gradient of a plane, LS down a plane equals the plot formula and the cap,
connectivity closed form and its order, aggregation. `tests.rs`: soil loss equals the factor product, soil care and
compaction; no erosion under snow or below the threshold; mass conservation through reaches and a reservoir with
withdrawals over 3000 random days, non-negative stores, reservoir fill equal to the deposited mass over the density;
the Brune share at steady state; the bed taken up in a flood; karst and wetland retention; channel erosion only above
the critical flow and in proportion to the gradient; table and parameter parsing. `treatment.rs`: turbidity shields
disinfection unless filtered first; the cost elasticity. Churchill's trap efficiency against the form of Lewis et al.
(2013) and its fall with the flow (`rusle.rs`); the mass test runs with impoundments on the outlet reach and closes with
their deposits.

## 7. Limits and open points

Buffer strips (`land-levers.md`) hold back the delivered sediment of the crop and grass groups
(`SedimentLayer::buffer_trap`).

Two open points of the follow-up were built and tested on the split of the 30 gauges (2026-11-25, docs/validation,
"River leakage, recharge of the Pannonian lowland, Hintereisferner start surface and sediment trapping in run-of-river
chains"); neither is adopted, because neither beats the present model on the calibration half (set A, mean absolute
log ratio 0.39):

- **Limestone against dolomite** (`upstream-cli sediment prepare --lithology-detail PREFIX --lithology-detail-table
  CSV`): a more detailed class raster overrides the factor of the base map where its class is listed. The detailed map is
  the INSPIRE harmonisation of the GeoSphere provincial maps 1:200,000 (CC BY 4.0, `pipeline/lithology_dolomite.py`,
  every unit's representative lithology; Salzburg, Upper and Lower Austria, Vienna, Burgenland, Styria, Vorarlberg,
  parts of Tyrol, not Carinthia); the INSPIRE form of the 1:500,000 map lists dolomite only as a minor part of its
  carbonate units. Limestone 0.5 to 1 against dolomite 1.5 to 2: set A 0.39 in every pair. The premise does not hold for
  the Steyr: its catchment is 33 % dolomite and 29 % limestone (Hauptdolomit of the Upper Austrian Prealps), the most
  dolomite of all gauged catchments, so a higher dolomite factor raises it (8.3 to 9.3 times); 98 % of its simulated
  load is channel erosion in steep carbonate units, where the capacity, not the rock, sets the supply. The Lech lies
  outside the detailed map (14 % covered).
- **Run-of-river impoundments** (`--impoundments CSV`, `pipeline/impoundments_units.py` from the NGP 2021 survey
  `stau.gpkg`, the impoundments above the significance length: 728 impoundments, 1,227 km in 297 units): a reach without
  a water body keeps the share of Churchill's sedimentation index at the day's flow (`rusle::churchill_trap_efficiency`,
  `TE = 1.12 - 8.00 SI^-0.2`, `SI = tau / u` in s2/ft; Churchill 1948 in the continuous form of Lewis et al. 2013, Water
  Resources Research 49, 1017-1029, eqs. 2, 3 and 6), with the volume of the impoundments from their length, the width of
  the downstream hydraulic geometry and the mean depth of a level pool on the reach gradient (`impounded_volume_m3`: normal
  depth plus half the head `S L_i` of an impoundment of mean length `L_i`). `[transport] impoundment_bed_share` puts a
  share of the settled sediment on the reach bed, where floods take it up again (drawdown flushing). The impoundments
  trap 3.0 Mt a year at the present constants and lower the Drau at Lavamünd from 5.3 to 3.6 times and the Steyr from 8.3
  to 4.2 times, but the impounded Enns and Inn fall below their observations (Jägerberg 0.72 to 0.38, Oberaudorf 0.89 to
  0.47); refitted on set A (c_sp 0.003 to 0.008, channel erodibility 0.04 to 0.08, bed share 0 to 1) the best is 0.41 to
  0.42 against 0.39 without impoundments, while set B improves from 0.69 to 0.62. With the whole deposit on the bed
  (bed share 1) floods take it all up again and nothing changes.

Validation: `docs/validation.md`, entries "Soil erosion and suspended sediment" and "Sediment on the calibrated country
set" (split-sample calibration on the calibrated country set: 22 of 30 gauges within a factor 2, median ratio 1.07).

- **Steyr and steep carbonate catchments.** The Steyr is eight times too high with or without a separate dolomite class:
  its load is channel erosion at transport capacity in steep units; the low observed yield (25 t/km2/yr) points to a
  supply limit of the karst channels (armoured beds, karst springs instead of surface runoff) that the model lacks.
  Flysch and greywacke catchments of the Kitzbühel Alps are a third to a quarter of the observed loads.
- **Run-of-river chains** trap fine sediment (Drau at Lavamünd five times too high); Churchill's index traps too much on
  the impounded Enns and Inn, where drawdown flushing passes the floods' load; the operation of the chains is not
  modelled.
- **German and Czech cuts** use the rating of the Danube at Hainburg until the Bavarian GKD stations are read.
- **Resolution.** LS on the 200 m country grid and the 25 m catchment grids differ; the erosivity is calibrated on the
  10 km units of the country. EPIC K of humus-rich Alpine soils is low (mean 0.015) against the nomograph-based values
  of European maps (about 0.03).
- **Annual C.** The cover factor is a yearly mean per group; the season of bare seedbeds is not resolved, and crops are
  not separated (the irrigation crop fields could give a crop-specific C).
- **Bare land.** WorldCover's bare and sparse group in the Alps is rock and scree; its soil loss (about 40 to 60 t/ha a
  year at C = 0.1) is gross erosion on scree slopes, not sheet erosion of soil.
- **Karst spring turbidity** is an event form with estimated constants around one Jura spring event (Pronk et al. 2006);
  no Austrian spring series was found to check it.
- **Reservoir sedimentation** of the Austrian table is about 0.05 % of capacity a year (2008-2023, mostly Alpine storage
  reservoirs with small catchments), below the 0.5 to 1 % of global reservoirs (Wisser et al. 2013).
- The disinfection loss in turbid water and the turbidity removal of the stages are estimates around the WHO and EU
  limits; the cost elasticity holds for 6 to 89 NTU.
