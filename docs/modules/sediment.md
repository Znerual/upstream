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
   there; glacier runoff carries glacial flour at 2000 mg/L (calibrated; the Rofenache at Vent carries 0.54 g/L on
   average over all its water with 28 % glacier cover, Schmidt et al. 2022, Earth Surface Dynamics 10, 653-669).
3. **Transport** through the reaches, upstream first: each reach is a mixed box of suspended mass. The transport
   capacity is the simplified Bagnold form of SWAT, `c_max = c_sp v^1.5` (SWAT 2009, eqs. 7:2.2.1 to 7:2.2.5) with the
   velocity at the day's flow `v = v_mean (Q / Q_mean)^0.34` (Leopold and Maddock 1953), `v_mean = Q_mean / (W d)` from
   the downstream hydraulic geometry `W = 7.2 Q^0.5`, `d = 0.27 Q^0.39` (Moody and Troutman 2002, as in
   `channel.rs`) at the running mean flow; the routing velocities of the hydrology are effective parameters of the
   donor calibrations and are not used. Above the
   capacity the excess settles on the bed; below it the water takes up the bed deposits, and above a critical flow
   (twice the running mean) the channel itself erodes by the SWAT channel erodibility, scaled by the gradient of the
   unit's main channel (the slope in the bed shear stress; from the outlet cell up the largest inflow to the border of
   the unit or the channel head, on the river-conditioned flow directions, `terrain::main_channels`), the excess shear stress `(Q / Q_c)^0.4 - 1` and the **sediment supply of the
   unit's rocks**: the lithology factor L of the BQART model (Syvitski and Milliman 2007, Journal of Geology 115, 1-19,
   section "Lithology Factor": 0.5 hard acid plutonic or high-grade metamorphic, 0.75 mixed mostly hard, 1 carbonate,
   volcanic or mixed, 1.5 softer lithologies predominate, 2 sedimentary rocks, unconsolidated cover or alluvium, 3
   exceptionally weak), averaged over the unit's cells of the lithology map (`regions/austria/lithology_sediment.csv`
   assigns the classes of the GeoSphere map; crystalline 0.5, flysch, molasse and Quaternary 2, phyllite and
   metasediments of the greywacke zone 1.5; cells without a class count 1). The channel gives no more than its
   **store of loose material** holds (`sediment/channel.rs`): banks and side slopes supply 450 t of fines per km of stream and
   year times the lithology factor, the store holds two years of it, and a flood that has emptied it leaves an armoured bed
   (`[channel_supply]`, calibrated on half of the gauges, entry 2026-12-16; 0 t: unlimited). Water going onto a floodplain or polder
   leaves its sediment there; intakes take it with the water. **Boundary inflows** (the cut points of the country
   model) carry a sediment rating `C = a (Q / Q_mean)^b` (`regions/austria/sediment_boundaries.csv`, fitted with
   `upstream-cli sediment rating` by least squares in logarithms with Duan's smearing, Ferguson 1986): the Swiss
   Rhine from the eHYD loads of Lustenau minus those of the Ill at Gisingen against the cut discharge, the Swiss Inn
   with the rating of the Inn at Innsbruck at the cut's mean flow, the German and Czech cuts with the rating of the
   Danube at Hainburg (the Bavarian GKD has public suspended-sediment stations under CC BY 4.0, not read yet). A lake
   or reservoir that takes only its own catchment's share of the unit's water (`RiverNetwork::waterbody_share`) lets
   the rest of the sediment bypass it.
4. **Lakes and reservoirs**: a mixed box whose settling rate keeps the share `TE = 1 - 0.05 / sqrt(tau)` of the load
   (Voeroesmarty et al. 1997 after the Brune curve; `tau` in years from the running mean storage of the reservoir, or
   the lake volume at the sill, over the running mean inflow). The curve was fitted to surveys over years (periods of
   record, Lewis et al. 2013), so it holds for the load of many years, most of which passes in floods: the settling rate
   is `TE / (1 - TE) Q_M / V` with the running mean outflow `Q_M` weighted by the suspended mass, not the mean outflow.
   A day without outflow counts with the mass in the lake. `Q_M` is at least the mean inflow, whose residence time the
   curve uses: a lake that evaporates its inflow would hold its sediment in suspension for ever (entry 2026-12-26-08).
   **Tunnels and canals** (`RiverNetwork::diversions`) take the sediment of the water they take, from a reach or a lake,
   and bring it a day later to the reach or lake they lead to (`diverted_t`; until 2026-12-26 it stayed where the water
   had left, entry 2026-12-26-10).
   The settled mass fills a reservoir at 1.1 t/m3 (`Reservoir::deposit_sediment`; the fixed `sedimentation_per_year` is
   set to zero while the layer is attached, also for reservoirs built later), so the capacity loss follows the catchment,
   and the trap efficiency falls as the reservoir fills.
   **Run-of-river impoundments** of a reach without a water body (the NGP 2021 survey, 728 impoundments, 1,227 km in 297
   units; `impounded_km`, `impoundments` of `units.csv`) keep the share of Churchill's sedimentation index at the day's
   flow (`rusle::churchill_trap_efficiency`, `TE = 1.12 - 8.00 SI^-0.2`, `SI = tau / u` in s2/ft; Churchill 1948 in the
   continuous form of Lewis et al. 2013, Water Resources Research 49, 1017-1029, eqs. 2, 3 and 6). Their volume
   (`impounded_volume_m3`) is the length times the width of the downstream hydraulic geometry times the mean depth of a
   level pool on the channel gradient (normal depth plus half the head `S L_i` of an impoundment of mean length `L_i`), or
   the published volume (`regions/austria/impoundment_volumes.csv`: Klaus on the Steyr, 12.6 million m3). The deposits
   fill the pool above the normal depth; then the river runs through it at its own depth and the load passes, the
   quasi-stationary bed the four lower Inn reservoirs reached within about 20 years (Schmalfuss, TU Muenchen).
   `[transport] impoundment_bed_share` puts a share of the deposit on the reach bed, where floods take it up again
   (drawdown flushing; 0).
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

**Budget.** `delivered + glacier + channel = exported + withdrawn + floodplain + lake deposits + impoundment deposits + change of
the reach, bed and lake stores`, closed to round-off (test `sediment_mass_is_conserved_through_reaches_and_a_reservoir`).

## 3. Data and licences

| Data | Use | Licence |
|---|---|---|
| SoilGrids 2.0 (ISRIC; Poggio et al. 2021, SOIL 7, 217-240), sand, silt, clay, soil organic carbon, coarse fragments, 0-5 and 5-15 cm, read from files.isric.org by `pipeline/soilgrids_rasters.py` | K per cell | CC BY 4.0 (ISRIC README of the data folder: "publicly available under the CC-BY 4.0 License"); commercial use with attribution |
| ESA WorldCover 2021 (as in `docs/modules/landcover.md`) | C weights of the connectivity, group shares | CC BY 4.0 |
| Terrain grids of the catchments and the country | LS, connectivity | as in `docs/modules/country.md` |
| eHYD daily suspended loads (Schwebstoff-Tagesfracht, 34 stations, Hydrographic Service of Austria) | validation only (`pipeline/sediment_gauges_ehyd.py`: gauge table for `country run --sediment-gauges`) | as the other eHYD data, CC BY 4.0 |
| GeoSphere Austria, INSPIRE Geologic Units 1:200,000 Austria (`data/raw/geosphere-inspire-200k`) | dolomite and limestone test (`--lithology-detail`, not adopted) | CC BY 4.0 |
| NGP 2021 impounded reaches (`stau.gpkg`, Umweltbundesamt / BMLUK) | run-of-river impoundments (`--impoundments`) | CC BY 4.0 |
| VERBUND, technical description of the Klaus plant (one number) | published volume of the Klaus reservoir | fact quoted with its source |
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
uv run --project pipeline python -I pipeline/impoundments_units.py <stau.gpkg> <units-N> OUT.csv [--volumes CSV]
uv run --project pipeline python -I pipeline/sediment_gauges_ehyd.py <data/raw/ehyd/owf> <grid/dem> OUT_DIR
upstream-cli sediment erosivity --forcing <units-N/forcing> --units <units-N> --years 1995-2015 --owner AUT --target-summer 1085
upstream-cli basin ... --sediment <sediment/units-N> [--sediment-out DIR]
upstream-cli country run ... --waterbodies TABLE --sediment DIR --sediment-gauges CSV --sediment-owner AUT \
  [--sediment-max-elevation 1000] [--sediment-from 2008]
```

`--sediment-out` writes `years.csv` (erosivity, soil loss, delivered, outlet and lake sediment, reservoir fill),
`units.csv` (with the sediment settled in the water body of the unit, the fillable volume of its impoundments and the part
deposits hold), `groups.csv` (soil loss per land-cover group) and `outlet.csv` (daily discharge, SSC, load). The country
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
connectivity closed form and its order, aggregation. `channel.rs`: a flood empties the store, the years fill it, no supply
means no limit; `tests.rs`: over ten years of floods the channel gives the store and the supply, not more. `tests.rs`: soil loss equals the factor product, soil care and
compaction; no erosion under snow or below the threshold; mass conservation through reaches and a reservoir with
withdrawals over 3000 random days, non-negative stores, reservoir fill equal to the deposited mass over the density;
the Brune share at steady state; the bed taken up in a flood; karst and wetland retention; channel erosion only above
the critical flow and in proportion to the gradient; table and parameter parsing. `treatment.rs`: turbidity shields
disinfection unless filtered first; the cost elasticity. Churchill's trap efficiency against the form of Lewis et al.
(2013) and its fall with the flow (`rusle.rs`); the mass test runs with impoundments on the outlet reach and closes with
their deposits. The Brune share of a load that ten flood days a year carry; an impoundment that fills, then passes the
whole load, with a closed budget; a reach with a denormal remainder of water counts as dry; a lake that stands still on half of the days keeps the
share of the curve like one that lets out a litre; a lake that evaporates its inflow stays clearer than its river; the main channel up to the
unit border or the channel head (`terrain.rs`).

## 7. Limits and open points

Buffer strips (`land-levers.md`) hold back the delivered sediment of the crop and grass groups
(`SedimentLayer::buffer_trap`).

Tested on the split of the 30 gauges and not adopted (an option enters the model only if it beats it on the calibration
half):

- **Limestone against dolomite** (2026-11-25; `upstream-cli sediment prepare --lithology-detail PREFIX
  --lithology-detail-table CSV`): a more detailed class raster overrides the factor of the base map where its class is
  listed. The detailed map is the INSPIRE harmonisation of the GeoSphere provincial maps 1:200,000 (CC BY 4.0,
  `pipeline/lithology_dolomite.py`, not Carinthia). Limestone 0.5 to 1 against dolomite 1.5 to 2 leaves set A at 0.39 in
  every pair. The Steyr catchment is 33 % dolomite and 29 % limestone, the most dolomite of all gauged catchments, so a
  higher dolomite factor raises it.
- **Bank vegetation** (2026-12-15): the critical shear stress of the banks times the vegetation coefficient of SWAT 2009
  (Table 7:2-1 after Julian and Torres 2006: grass 1.97, sparse trees 5.40, dense trees 19.20) by the land cover of the
  channel cells. Forest share is the strongest covariate of the observed yields, but the coefficients lower the Steyr no
  more than the Lech, the Bregenzerach and the Grossache, which are already too low: set A 0.66 to 1.07.

Validation: `docs/validation.md`, entries "Soil erosion and suspended sediment", "Sediment on the calibrated country
set" and "Sediment trapping" of 2026-12-15 (split-sample calibration: validation half 9 of 15 gauges within a factor 2,
all gauges 22 of 30) and "a limited supply of the channels" of 2026-12-16 (validation half 10 of 15, all 24 of 30, median
ratio 0.98). Since the parameter sets chosen by the gauges and the channel routing (2026-12-17 and 2026-12-18) 21 of 30 lie within a
factor 2, median ratio 0.87: the rivers are less lively and erode their channels less. The constants were fitted again on the calibration
half without a gain and stay (entry 2026-12-26-13).

- **Steyr.** 4.8 times too high (6.0 before the supply limit of the channels, 8.7 before the Klaus reservoir). The observed
  yield (25 t/km2/yr) is a seventeenth of that of the Lech, also in carbonate rock; no open data set we hold separates
  the two. Flysch and greywacke catchments of the Kitzbuehel Alps are a third of the observed loads.
- **Drau.** Lavamuend is 2.0 times too high (3.4 before the supply limit, which lowers the Isel and the upper Drau).
- **Run-of-river chains.** The operation of the weirs (drawdown flushing in floods) is not modelled; the volume of all
  impoundments but Klaus is geometric, and that of the wide lower Inn reservoirs is underestimated. The pools start
  empty in a campaign and in the country runs.
- **No wind in shallow lakes.** The steppe lake on the Hungarian border (unit 648, 140 km2) shows 2.8 mg/l in the mean of
  1950 to 2100, the load of its tributaries after settling. Real shallow lakes are turbid because waves stir up the bed.
  In Lake Balaton (600 km2, 3.2 m deep on average) the stress of the waves on the bed exceeded that of the mean current
  in every significant wind event, and waves were taken as the main cause of resuspension (Luettich, Harleman and
  Somlyody 1990, Limnology and Oceanography 35, 1050-1067; abstract, the full text was not opened). A term would need, per
  lake: (1) the wind at a step of hours, with its direction: the forcing has a daily mean at 2 m, and the stress grows
  faster than the wind, so a daily mean misses the events; (2) the fetch along that direction, from the outline of the
  lake, of which the model has the area only; (3) the depth of the day over the area, since only the bed that the waves
  reach is stirred (`Bathymetry` gives area by level); from these the height and period of the waves and the stress on the
  bed; (4) a critical stress, a rate of erosion and a settling velocity of the bed material, to be fitted to a turbidity
  record of the lake, which we do not hold; and (5) the reed belt, which calms the water. Not built. Turbidity, light
  and drinking water of shallow lakes are too favourable until then.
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
- **Reservoir sedimentation** of the Austrian table is about 0.09 % of capacity a year (2008-2023, mostly Alpine storage
  reservoirs with small catchments), below the 0.5 to 1 % of global reservoirs (Wisser et al. 2013). Against the surveys
  of five storage reservoirs (Habersack 1996, IAHS Publ. 236, table 1) the simulated filling is 0.28 to 3.3 times the
  measured one; the supply limit did not narrow that (validation entry of 2026-12-16).
- The disinfection loss in turbid water and the turbidity removal of the stages are estimates around the WHO and EU
  limits; the cost elasticity holds for 6 to 89 NTU.
