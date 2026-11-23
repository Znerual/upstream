# Drinking-water quality and lakes: research for a seasonal strategy game

Tags: [V] = stated in a source I retrieved (search results or abstracts; full texts were not read, so "verified" means "seen in the cited source snippet"). [I] = inferred or from background knowledge, not confirmed in this round. Where a figure is unverified, the text says so.

## 1. Water-quality models

| Model | Constituents | Resolution / step | Language, licence, cost |
|---|---|---|---|
| DynQual v1.0 (Jones et al. 2023) | Water temperature, TDS (salinity), BOD (organic pollution), faecal coliform (pathogen proxy) | 5 arcmin (~10 km), daily; released data monthly, 1980-2019 | Open source code on Zenodo and GitHub (UU-Hydro/DYNQUAL); no cost |
| WorldQual (WaterGAP3) | Faecal coliform, BOD, TDS (loadings and concentrations) | 5 arcmin grid, monthly means | Part of WaterGAP3; licence not found |
| IMAGE-GNM (Beusen et al. 2015) | N and P from diffuse and point sources, in-stream retention | 0.5 degree; yearly in-stream retention step | Coupled to IMAGE and PCR-GLOBWB; licence not found |
| Global NEWS (Seitzinger et al. 2005) | DIN, DIP, DON, DOC (later DOP) export to coast | 5,761 watersheds, annual | Regression-style; licence not found |
| SWAT / SWAT+ | Sediment, nutrients, pesticides; daily step | Basin, HRU-based | Licence not confirmed; free tools exist [I] |
| HYPE / World-wide HYPE | N and P in land, rivers, lakes | Catchment-based | Code LGPL; World-wide setup CC BY 4.0 on request, possible EUR 4500 extraction fee |
| QUAL2Kw | 1-D river, DO, BOD, nutrients, algae; GA calibration | Reach scale, steady flow | Excel/VBA plus Fortran; licence not confirmed |
| INCA (N, P, sediment, C, metals) | N and P mass balance, mineralisation, nitrification, denitrification | Semi-distributed, daily, multi-reach | Licence not found |

Evidence:
- DynQual constituents, resolution, years and open code: [V] https://gmd.copernicus.org/articles/16/4481/2023/ (paper); https://csdms.colorado.edu/wiki/Model:DynQual . It builds on DynWat, which solves the energy-water balance for water temperature and ice thickness [V] (same paper). Hotspots are northern India and eastern China; deterioration is strongest in sub-Saharan Africa and South Asia [V] (same paper).
- WorldQual: monthly FC, BOD, TDS at 5 arcmin within WaterGAP3, for 1990-92 and 2008-10 [V] https://doi.pangaea.de/10.1594/PANGAEA.933463 . A continental-scale model with simple equations, first applied to Europe in SCENES [V] https://nora.nerc.ac.uk/id/eprint/18635/1/N018635PP.pdf . DynQual is its dynamic successor in spirit [I].
- IMAGE-GNM: 0.5 degree grid, annual nutrient spiralling retention, uncalibrated, RMSE under 50% at 8 stations for N and 5 for P [V] https://gmd.copernicus.org/articles/8/4045/2015/ .
- Global NEWS: 5,761 watersheds, DIN/DIP/DON/DOC, function of land use, nutrient inputs and hydrology [V] https://www.pbl.nl/en/publications/sources-and-delivery-of-carbon-nitrogen-and-phosphorus-to-the-coastal-zone-an-overview-of-global-nutrient-export .
- SWAT+: daily step; sediment, nutrient and pesticide modules [V] https://portal.nifa.usda.gov/web/crisprojectpages/1012803-enhancing-the-capabilities-of-swat-to-simulate-runoff-and-pollutant-transport-in-agricultural-landscapes.html ; model page https://swat.tamu.edu/software/plus/ . Licence not confirmed.
- HYPE: LGPL code; World-wide HYPE CC BY 4.0 by request, extraction fee EUR 4500 [V] https://hypeweb.smhi.se/model-water/access-to-worldwide-hype/ and https://hypeweb.smhi.se/model-water/documentation-download-open-source-code/ .
- QUAL2Kw: modernised QUAL2E, 1-D, steady flow, genetic algorithm calibration, Excel plus Fortran [V] https://apps.ecology.wa.gov/publications/SummaryPages/0503044.html ; https://csdms.colorado.edu/wiki/Model:QUAL2K . Public-domain status unconfirmed.
- INCA: semi-distributed, daily, multi-reach; INCA-P tracks dissolved and particulate P and sediment; soil P is simple [V] https://discovery.dundee.ac.uk/ws/files/37913649/INCA_P_EM_S_2016_Final_Unformatted_1_.pdf ; https://centaur.reading.ac.uk/35109/ .

Takeaway for the game [I]: none of these can run inside a game. DynQual's four-constituent set (temperature, TDS, BOD, faecal coliform) is the right menu; WorldQual-style "load divided by discharge" is the right arithmetic; INCA/HYPE show the mass-balance structure to copy in miniature.

## 2. Groundwater quality and cheap models

- Nitrate lag. A global leaching model for 1900-2000 put peak vadose-zone nitrate storage at 605-1814 Tg, largest where the vadose zone is thick (North America, China, Europe); travel times can delay the response to better farming by decades [V] https://eprints.lancs.ac.uk/id/eprint/87925/ ; https://lancaster.ac.uk/lec/news-and-events/news/2017/november/the-global-nitrate-time-bomb . Cheap model: a nitrate store N_s per aquifer that receives a leaching flux L = f_leach * surplus and drains to the aquifer with a time constant tau (tau scaled by vadose depth, decades). Concentration in the aquifer follows a one-box mixing equation [I].
- Saltwater intrusion. The Ghyben-Herzberg relation d = rho_w / (rho_s - rho_w) * h gives about 38-40 m of freshwater below sea level per metre of water table above it; it assumes a sharp interface and static conditions [V] https://pubs.usgs.gov/wsp/1613c/report.pdf (summary via search; see also https://en.wikipedia.org/wiki/Lens_(hydrology) ). A 40 cm sea-level rise shrinking an atoll lens by up to 50% is reported only on Wikipedia, the primary (Chui and Terry 2013) was not checked [I]. Cheap model: lens thickness = 40 * (head above sea level); pumping lowers head; coastal wells turn brackish when the interface rises above the screen; relaxation slow (years) [I].
- Irrigation salinisation: no primary source retrieved this round. Cheap model [I]: root-zone salt store with input = irrigation volume * water TDS, output = leaching fraction; yield and soil damage when the store exceeds a threshold; recovery needs drainage.
- Arsenic. Random-forest map of probability of groundwater arsenic above 10 ug/L at 1 km, 11 predictors, over 50,000 points; 94-220 million people potentially exposed, 94% in Asia; cannot resolve single wells [V] https://eawag.ch/en/info/portal/news/news-detail/millions-of-people-drink-groundwater-contaminated-with-arsenic ; https://www.sciencenews.org/article/arsenic-contamination-drinking-water-global-map-risk .
- Fluoride. Random-forest map, 250 m pixels, over 400,000 measurements from 77 countries, threshold 1.5 mg/L; about 180 million people, mostly Asia and Africa [V] https://www.ncbi.nlm.nih.gov/pmc/articles/PMC9343638/ ; https://eawag.ch/en/info/portal/news/news-detail/fluoride-in-groundwater-global-map-shows-all-risk-areas-for-the-first-time . Cheap model: per-region probability p_geo; each well drawn from that probability; contamination does not change with player actions except by choosing a different source or treating [I].
- Subsidence. 19% of the world population may face high probability of subsidence, 86% of the exposed population in Asia; 200 locations in 34 countries documented; the map ignores existing mitigation [V] https://www.preventionweb.net/news/global-map-shows-nineteen-percent-global-population-may-face-high-probability-subsidence ; https://pubs.usgs.gov/publication/70217075 . Cheap model: cumulative overdraft (pumping minus recharge) on compressible aquifers accumulates irreversible subsidence; effect on infrastructure and coastal flood risk [I].

## 3. Lakes and reservoirs

- Eutrophication. Cyanobacteria benefit from warming (stratification, faster growth), and become more sensitive to nutrient plus temperature in eutrophic lakes [V] https://carey.biol.vt.edu/wp-content/uploads/2013/09/Rigosi_etal_2014_LO.pdf . A nutrient pulse affected chlorophyll-a more than warming in an experiment [V] https://frontiersin.org/articles/10.3389/fmicb.2018.01851/pdf . One study defined a bloom as chlorophyll-a above 10 ug/L [V] https://jlimnol.it/jlimnol/article/download/jlimnol.2018.1636/1375/11322 .
- Vollenweider-type model: steady-state phosphorus mass balance with retention coefficient R; chlorophyll rises with P supply; does not fit N-limited lakes [V] https://pubs.usgs.gov/of/1980/0328/report.pdf ; https://nelson.wisc.edu/wp-content/uploads/stauffer.pdf ; https://d.lib.msu.edu/etd/45843/FULL_TEXT/view . Exact OECD coefficients were not retrieved; the usual form is TP_lake = L / (z * (rho + sigma)) with sigma approximated by a function of rho [I].
- Internal loading ("anoxia begets anoxia"): bottom anoxia releases sediment P, feeding algae whose decay deepens anoxia; longer stratification gives more time for oxygen depletion [V] https://link.springer.com/article/10.1007/s10021-025-01003-5 (search summary; paper not read). Rostherne Mere projection: internal loading the main driver, stratification about 14 days longer by 2100 [V] https://nora.nerc.ac.uk/id/eprint/536506/1/N536506JA.pdf (search summary).
- Thermal models. FLake: two layers (mixed layer plus self-similar thermocline), good surface temperature, weaker summer stratification; GLM, Simstrat, LAKE: k-epsilon closures; LakeEnsemblR runs FLake, GLM, GOTM, Simstrat, MyLake [V] https://hess.copernicus.org/articles/29/1183/2025/hess-29-1183-2025-supplement.pdf ; https://unige.ch/climate/lakemip/results.html . For a game, a two-layer seasonal box (epilimnion and hypolimnion, mixed in autumn and spring) captures the essentials [I].
- Bathymetry. GLOBathy: over 1.4 million waterbodies matched to HydroLAKES, 1 arcsecond maps, max depth validated at 1,503 lakes, includes head-area-volume relations; licence stated as CC0 by Google Earth Engine, CC BY by NOAA repository (conflict) [V] https://link.springer.com/article/10.1038/s41597-022-01132-9 ; https://developers.google.com/earth-engine/datasets/catalog/projects_sat-io_open-datasets_GLOBathy_GLOBathy_bathymetry .
- Evaporation. Global lake evaporation 1500 +/- 150 km3 per year (1985-2018); reservoirs 16% of evaporation volume with about 5% of lake storage [V] https://www.atmos.albany.edu/facstaff/zhou/pdf/pdf_papers/Zhao_et_al_2022.pdf ; https://engineering.tamu.edu/news/2022/06/with-changing-climate-global-lake-evaporation-loss-larger-than-previously-thought.html . Per-lake game rule: E = area(V) * pan-like evaporation depth per season, with an area-volume curve from GLOBathy [I].
- Sedimentation. Large reservoirs lose 0.5-1.0% of capacity per year for most reservoirs, net decline about 5% against installed capacity (Wisser et al. 2013) [V] https://scholars.unh.edu/earthsci_facpub/397 ; https://core.ac.uk/download/72052538.pdf . Game rule: capacity -= 0.75% * 0.25 per season, scaled by catchment erosion and upstream forest [I].

## 4. The drinking-water system

Treatment steps (what they remove):
- Coagulation-flocculation-sedimentation: about 1.6 log Cryptosporidium (range 0.4-3.7) and 1.5 log Giardia (0-3.3) [V] https://www.canada.ca/en/health-canada/services/publications/healthy-living/guidelines-canadian-drinking-water-quality-guideline-technical-document-enteric-protozoa-giardia-cryptosporidium/page-6-guidelines-canadian-drinking-water-quality-guideline-technical-document-enteric-protozoa-giardia-cryptosporidium.html .
- Granular filtration: WHO-cited ranges 0.2-4.4 log bacteria, 0.4-3.3 protozoa, 0.0-3.5 viruses; slow sand over 4 log Cryptosporidium [V] https://kwb-r.github.io/qmra.db/articles/database_content.html ; https://pmc.ncbi.nlm.nih.gov/articles/PMC7930114/table/t0010 .
- Chlorine works by CT, weak on Cryptosporidium; UV 2-6 log (1.5-4 in excess rain); membranes 3-6 log; coagulation-filtration drops to about 1.5 and 1.3 log in heavy-rain periods [V] same Norwegian table at https://pmc.ncbi.nlm.nih.gov/articles/PMC7930114/table/t0010 .
- Chemical removal (nitrate, arsenic, fluoride, salts) needs ion exchange, adsorption or RO; conventional filtration does not do it [I].
- RO desalination: seawater RO energy 3.5-4.5 kWh/m3 (modern plants about 3.5), broad range 3-7 [V] https://www.frontiersin.org/journals/sustainable-cities/articles/10.3389/frsc.2020.00009/full ; https://kleinmanenergy.upenn.edu/wp-content/uploads/2020/08/Sea-Change_0-1.pdf . Cost: efficient plants below 1 USD/m3, a 2015 benchmark average about 0.8 USD/m3 [V] same Penn report; https://thundersaidenergy.com/downloads/desalination-by-reverse-osmosis-the-economics/ .
- Conventional treatment cost: no clean benchmark retrieved. Malaysian actual treatment cost RM1.10-1.15/m3 (about 0.25 USD) [V] https://thesun.my/malaysia-news/news-malaysia-news-negeri-sembilan-water-tariff-hike-to-improve-services-says-mb-dj14591626/ . Order of magnitude 0.05-0.3 USD/m3 treatment only [I].
- Distribution losses: global non-revenue water 346 million m3/day (about 126 billion m3 per year), valued 39 billion USD per year; reducing by one third saves 13 billion USD (year of study unverified) [V] https://thesourcemagazine.org/bursting-at-the-seams-new-study-highlights-the-realities-of-water-loss/ . Earlier World Bank baseline about 48.6 billion m3 per year [V] same page.

Health links usable in a game:
- Burden: 829,000 WASH-attributable diarrhoea deaths and 49.8 million DALYs in 2016, 60% of diarrhoeal deaths; 297,000 under age five [V] https://pmc.ncbi.nlm.nih.gov/articles/PMC6593152 . Later estimate: unsafe WASH attributable fraction of diarrhoea 0.69 (0.65-0.72), 1.4 million preventable deaths in 2019 across four outcomes [V] https://eprints.whiterose.ac.uk/id/eprint/159013/ (search summary of Wolf et al. 2023).
- Intervention relative risks (Wolf et al. 2022, 124 studies): point-of-use filtration 0.50, solar 0.63, on-premises improved supply with better quality 0.48 (two studies), sanitation overall 0.76, sewer connection 0.53, handwashing 0.70; no study of safely managed service [V] https://pmc.ncbi.nlm.nih.gov/articles/PMC9251635 . Use as multiplicative modifiers on a baseline diarrhoea incidence [I].
- Floods raise diarrhoea incidence, RR 1.40 (1.29-1.52, 42 studies); heavy rainfall and flooding most common precursors of outbreaks; low rainfall can also raise risk through less dilution of effluent [V] https://pubmed.ncbi.nlm.nih.gov/33284047/ ; https://research.aber.ac.uk/en/publications/extreme-water-related-weather-events-and-waterborne-disease/ .
- JMP ladder: safely managed (improved, on premises, available when needed, free of faecal and priority chemical contamination), basic (30 min round trip or less), limited (over 30 min), unimproved, surface water [V] https://washdata.org/report/jmp-methodology-2017-update ; https://data.unicef.org/topic/water-and-sanitation/drinking-water/ .
- WHO guideline values (nitrate 50 mg/L, fluoride 1.5 mg/L, arsenic 10 ug/L, microcystin-LR provisional 1 ug/L): not confirmed from the retrieved pages. Fluoride 1.5 and arsenic 10 appear in the Podgorski papers above [V]; nitrate and microcystin from memory [I]. Document: https://who.int/publications/i/item/9789240045064 .

Wastewater as main lever: HydroWASTE shows about 1,200,000 km of rivers receive upstream plant effluent and 2,533 plants have dilution factor below 10 [V] https://ui.adsabs.harvard.edu/abs/2022ESSD...14..559E ; https://essd.copernicus.org/articles/14/559/2022/ . That treatment level times dilution drives BOD and pathogen load is the core logic of WorldQual and DynQual [I, consistent with above].

## 5. Data

| Dataset | Content | Licence |
|---|---|---|
| GEMStat / UNEP GEMS/Water archive | Global freshwater quality | Open subset CC BY 4.0 on Zenodo (v3, 2 Feb 2026); full database by request, providers own the data [V] https://gemstat.org/about/ ; https://zenodo.org/records/18459694 |
| GLORICH | >1.27 million samples, >18,000 locations, catchments | CC BY-NC-SA 4.0 [V] https://doi.pangaea.de/10.1594/PANGAEA.902360 |
| Water Quality Portal (USA) | >430 million results from EPA, USGS, USDA | Licence not confirmed; US federal data generally open [I] https://www.waterqualitydata.us/ |
| Waterbase (EEA) | European monitoring | Not retrieved; EEA data is generally CC BY [I] |
| HydroWASTE | 58,502 plants with outfall, dilution factor | CC BY 4.0 [V] https://hydrosheds.org/products/hydrowaste |
| Fertiliser | Lu and Tian 2017: N and P fertiliser, 0.5 degree, 1961-2013; FAOSTAT country series | Licences not confirmed [V for content] https://essd.copernicus.org/articles/9/181/2017/essd-9-181-2017.pdf |
| Sanitation / water access | JMP service ladder data | Not confirmed; free to download [I] https://washdata.org |
| Arsenic, fluoride maps | 1 km and 250 m probability grids | Licence not checked; Eawag hosts data [I] |
| Lake bathymetry | GLOBathy; HydroLAKES for volume | CC0 or CC BY (conflict) [V] see above |
| Modelled constituents | DynQual monthly 10 km datasets 1980-2019 | Zenodo, open [V] https://gmd.copernicus.org/articles/16/4481/2023/ |

Practical note [I]: for a country-level game with sub-basin tiles, DynQual output, HydroWASTE, the two Eawag maps, JMP, GLOBathy and HydroLAKES are enough; GEMStat/GLORICH are for calibrating or sanity-checking.

## 6. Seasonality

- Summer: warm temperature plus stratification favour cyanobacteria; longer stratification deepens hypolimnetic anoxia and internal P release [V] sources in section 3. Low summer flow reduces dilution of effluent [V] https://research.aber.ac.uk/en/publications/extreme-water-related-weather-events-and-waterborne-disease/ .
- Heavy rain and first flush: runoff mobilises pathogens, sewer overflows contaminate supply; the effect depends on antecedent conditions (dry spell then storm worse) [V] https://pubmed.ncbi.nlm.nih.gov/33284047/ . Treatment efficiency itself falls in heavy-rain periods (log removal 1.5 versus 2.7-3.1) [V] Norwegian table above.
- Winter road salt: deicers drive chloride, sometimes to about 5 g/L in affected waters; EPA recommendation 230 mg/L for aquatic life; salinisation also from fertiliser, sewage, mining; high chloride kills Daphnia and can promote algal blooms [V] https://www.nsf.gov/news/road-salts-are-threatening-worlds-freshwater ; https://pmc.ncbi.nlm.nih.gov/articles/PMC6439464 . A seasonal peak in winter and early spring is physically plausible but no monthly data were retrieved [I].
- Monsoon and cholera: in Bangladesh, low rainfall predicts a spring peak and high rainfall a monsoon peak; fall incidence correlated with flood extent and high flow; in wetter areas rainfall can dampen transmission, in drier areas it triggers resurgence [V] https://researchonline.lshtm.ac.uk/id/eprint/3429918/ ; https://pmc.ncbi.nlm.nih.gov/articles/PMC3820342 ; https://link.springer.com/content/pdf/10.1186/1476-072X-7-31.pdf .
- Aquifer processes (nitrate, salt wedge, subsidence) act on years to decades, so a seasonal turn mostly accumulates them [I].

## 7. Proposed minimal module

Turn = one season (S: spring, summer, autumn, winter). All values per tile, reach, lake or aquifer; driven by the existing climate and hydrology layer (runoff Q, temperature T, precipitation anomaly).

### State variables

River reach r:
- Q (m3/s, from hydrology), T_w (deg C, relaxes to air temperature, damped by flow), BOD (mg/L), FC (faecal coliform proxy, log10 per 100 mL), TDS (mg/L), N (mg/L), P (ug/L).
- Update (WorldQual/DynQual style [I]): concentration = (upstream load + local loads - decay) / Q. Local loads = population * per-capita emission * (1 - treatment removal) + agricultural surplus * delivery fraction (scaled by seasonal runoff) + road salt in winter.
- Decay: BOD and FC first-order, k rising with T_w (Arrhenius, theta about 1.047 for BOD [I]); FC also dies faster in summer sunlight [I].

Lake / reservoir l (volume V, area A, mean depth z from GLOBathy/HydroLAKES):
- TP (ug/L), chlorophyll-a, cyanobacteria index, hypolimnetic oxygen, sediment P store, stratified flag, sediment-lost capacity.
- Per season: P in = river load, out = outflow * TP + retention (Vollenweider-style, R from residence time). Summer: if stratified and hypolimnetic O2 < threshold, internal load releases from sediment P store. Chlorophyll = a * TP^b scaled by temperature factor; cyanobacteria index = f(chl, T, stratification). Bloom when chlorophyll above about 10 ug/L plus warm and stratified [V for 10 ug/L above, rest I].
- Water balance: dV = inflow - outflow - withdrawals - A(V) * E_season + P_rain * A. Capacity falls by sedimentation (0.5-1.0%/yr [V]).

Aquifer a:
- Head h, nitrate store (vadose) and nitrate concentration, TDS/salinity, interface position (coastal), geogenic As and F (static probability maps), cumulative subsidence.
- Rules from section 2: slow nitrate lag, Ghyben-Herzberg lens, salt store from irrigation, overdraft subsidence.

### Treatment and delivery per city
- Chosen treatment train (none, chlorination, coagulation plus filtration plus chlorination, plus UV or membrane, RO). Each train removes log pathogens and fractions of turbidity/algae; chemical contaminants need advanced steps [V sections 4, I for chemical].
- Heavy-rain and cyanobloom seasons cut the effective log removal (use 1.5 versus about 3 log [V]).
- Distribution: NRW fraction (global average roughly 25-30% [I, from 126 billion m3 lost; share not verified]); contamination ingress risk when pressure drops (intermittent supply) [I].
- Cost per m3: treatment 0.05-0.3 USD, RO about 0.8-1 USD with 3.5-4.5 kWh/m3 [V/I as above].

### Health and service outcome
- Baseline diarrhoea incidence by service level (JMP ladder: surface, unimproved, limited, basic, safely managed) times modifiers: sanitation 0.76 (sewer 0.53), handwashing 0.70, point-of-use filtration 0.50 [V Wolf]. Flood or storm season multiplier up to 1.4 [V]. Cholera outbreak chance when sanitation low, high FC, and flood season [I, with the Bangladesh seasonality above].
- Chemical hazards: arsenic above 10 ug/L, fluoride above 1.5 mg/L, nitrate above 50 mg/L as separate chronic risk counters with delay [I]; guideline numbers need confirming.
- Output metrics shown: service level share per JMP rung, DALY-like index, WASH deaths per season, treatment cost, unaccounted-for water.

### Parameters and calibration
- Per-capita BOD about 60 g/day, FC emission, nutrient emission per capita [I, standard wastewater engineering, to be sourced].
- Region-level sanitation and treatment level initial values from JMP and HydroWASTE; fertiliser surplus from Lu and Tian or FAOSTAT.
- Validate qualitatively against DynQual monthly maps and GEMStat open subset [V].

### What the player sees and can influence
- Sees: river quality map per season (colour: BOD, FC, salinity, nutrients), lake health with bloom warnings, aquifer wells with arsenic/fluoride/nitrate risk, boil-water or outbreak alerts, reservoir capacity decline.
- Levers: build and upgrade wastewater treatment (largest lever on river BOD and FC [I]), sewer connection, fertiliser rules (slow payoff for nitrate, faster for P in lakes), buffer strips, drinking-water treatment trains, desalination, leak reduction (NRW), pumping limits to prevent salt intrusion and subsidence, road salt policy, source switching, reservoir dredging, aeration or destratification of lakes, emergency point-of-use filter handouts.
- Delays the player feels: nitrate decades, subsidence irreversible, lake internal load years, wastewater plants multi-season build time [I].

## Gaps to close in a next round
Full-text verification of DynQual parameters and licence; SWAT+, WorldQual, INCA and QUAL2Kw licences; WHO guideline numbers; cost per m3 for conventional treatment; irrigation salinisation primary sources; Waterbase and JMP licences; Chui and Terry 2013 on atoll lenses; per-capita pollutant emission factors.
