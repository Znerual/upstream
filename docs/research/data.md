# Open datasets for a climate and drinking-water simulation game

Research date: 2026-11-23. Legend: **[V]** = verified this session by fetching or searching the provider/secondary page (source named); **[I]** = inferred from prior knowledge, not re-checked: check before relying on it. License rows are the load-bearing part. Nothing here is legal advice.

## 0. Executive summary

- **Ship-safe (redistributable in a commercial game with attribution):** ERA5/ERA5-Land derived tables (CC-BY on the CDS page), CRU TS (ODbL, share-alike on the database), GLWD v2 (CC BY 4.0), HydroSHEDS v2 core (CC BY 4.0 per product page), ESA WorldCover (CC BY 4.0), Natural Earth (public domain), Global Carbon Budget (CC BY 4.0), WRI Aqueduct 4.0 (CC BY 4.0), ISIMIP3 model outputs (CC0 preferred; inputs may inherit licences), EDGAR non-CO2 GHG (CC BY 4.0, EU reuse policy).
- **Do not ship, or ask first:** GRDC discharge (no passing to third parties without written GRDC consent), WorldClim 2.1 (non-commercial, redistribution needs permission), MSWEP (CC BY-NC 4.0, separate application for commercial entities), HydroSHEDS v1 core data and HydroRIVERS (WWF licence agreement: derivative works only, never stand-alone, end-user licence required; confirm each download's licence file). HydroLAKES is CC BY 4.0 and GLOBathy CC0 (checked 2026-11), so both are ship-safe with attribution.
- **Recommended core stack for a 0.5 degree playable world:** ERA5 monthly (and daily where needed) for climate forcing, regridded to 0.5 degrees, with GPCC or CRU TS as an optional precipitation cross-check; ISIMIP3b bias-adjusted scenarios for futures; Meinshausen/SSP GHG concentrations for forcing; HydroSHEDS/HydroRIVERS (v2 if available) plus GLWD v2 and GDW/GRanD for the river network; ESA CCI/LUH2 for land cover; WRI Aqueduct and AQUASTAT for water-stress calibration and country balance.
- **Whole processed climate package for 1950-2024 at 0.5 degrees monthly:** roughly 1-8 GB depending on packing and land-only masking (section 10). A game build can ship a few hundred MB to ~2 GB; raw downloads from providers are 100 GB to several TB and should never be shipped.

## 1. Historic climate: precipitation, temperature, wind, humidity

### 1.1 ERA5 (single levels and pressure levels)
- What: ECMWF global atmospheric reanalysis; hourly 0.25 degree fields (atmosphere) with a 10-member 0.5 degree ensemble; includes 2 m temperature, dewpoint, 10 m and 100 m wind, total precipitation, evaporation, runoff, radiation, SST, soil moisture layers. **[V]** (CDS dataset page)
- Period/updates: 1940 to present, about 5-day latency; ERA5T early release may differ slightly from final. **[V]**
- Resolution: hourly (monthly means precomputed), 0.25 degree atmosphere, 0.5 degree wave model. **[V]**
- Format: GRIB (NetCDF via the CDS API conversion). **[V]**
- Size: full hourly archive is petabyte-class at ECMWF; a monthly-mean global subset of ~10 variables at 0.25 degrees is a few GB; hourly single variable 1950-2024 is ~0.5-1 TB. **[I]**
- License: CDS page states CC-BY (DOI 10.24381/cds.adbb2d47). **[V]** Historically it was the "Licence to use Copernicus Products" (also permits commercial use with attribution and a notice about modification). **[I]** Verify the licence text shown on the CDS "Licence" tab at download time.
- Access: CDS API (`cdsapi`, free ECMWF account); also ARCO ERA5 on Google Cloud and the NCAR RDA mirror. **[I]**
- Game use: precipitation is known to be biased (drizzle, wet in tropics, poor on orography); use ERA5 for temperature, wind, humidity, radiation, pressure and as the physically consistent driver, and bias-correct precipitation against GPCC/CRU.
- Recommendation: **core**. URL: https://cds.climate.copernicus.eu/datasets/reanalysis-era5-single-levels

### 1.2 ERA5-Land
- What: 9 km land-surface replay of ERA5 forcing: soil moisture (4 layers), snow, runoff, evaporation components, lake variables, skin temperature. Hourly, 1950 to present. **[I]** (page not fetched; same CDS licence family)
- Size: monthly means global ~ tens of GB; hourly is multi-TB. **[I]**
- Recommendation: **optional**; useful to calibrate the game's soil water and runoff response and for evaporation partitioning. URL: https://cds.climate.copernicus.eu/datasets/reanalysis-era5-land-monthly-means

### 1.3 MSWEP
- What: merged gauge, satellite and reanalysis precipitation, 0.1 degree, 3-hourly to monthly, 1979 to near-present (v2.8 hosted at ICDC Hamburg for 1979-2025). **[V]**
- License: CC BY-NC 4.0; public for research and education; commercial entities must apply through GloH2O. **[V]** (ICDC and GloH2O guidance via search)
- Recommendation: **skip for shipping**; fine for private calibration. URL: https://www.gloh2o.org/mswep/ ; https://www.cen.uni-hamburg.de/en/icdc/data/atmosphere/mswep-precipitation-amount.html

### 1.4 CHIRPS
- What: rainfall merging stations and satellite infrared, 0.05 degree, daily/pentad/monthly, 1981 to present, 50S-50N only. **[I]**
- License: described by UCSB CHG as public domain/open (CC0 style, "no restrictions"); confirm on the CHG page. **[I]**
- Limitation: no high latitudes, so unsuitable as the only source for a world map. Good for tropics/Africa accuracy.
- Recommendation: **optional** regional overlay. URL: https://www.chc.ucsb.edu/data/chirps

### 1.5 GPCC (Global Precipitation Climatology Centre)
- What: gauge-based gridded land precipitation; Full Data Monthly v2022 at 0.25, 0.5, 1.0, 2.5 degrees; coverage 1891-2020 for v2022, with the Monitoring Product extending to near-present. **[V]** (DWD download gate pages)
- Format: NetCDF; GPCC DOIs per resolution (e.g. 10.5676/DWD_GPCC/FD_M_V2022_250). **[V]**
- License (checked 2026-11): the GPCC product pages (opendata.dwd.de/climate_environment/GPCC/html/...) state only "Always quote citation when using data" and link DWD terms; DataCite has no rights entry for the DOIs. The DWD legal notice (https://www.dwd.de/EN/service/legal_notice/legal_notice_node.html) says open data of the Open Data server may be re-used "solely under the terms of the Creative Commons license BY 4.0" with source acknowledgement, and the server README points to it; DWD's separate CDC terms (Terms_of_use.pdf, May 2024) also say CC BY 4.0. **[V]** CC BY 4.0 with attribution is the working assumption; the GPCC folder carries no product-specific licence file, and third-party content is excluded by the notice, so it stays marked partial. See `docs/verification.md`.
- Size: 0.5 degree monthly 1891-2020 is well under 1 GB. **[I]**
- Recommendation: **core** observation reference for land precipitation (best long station record), pending licence check.

### 1.6 GPCP
- What: NASA/NOAA merged satellite-gauge precipitation, 2.5 degree monthly (v2.3, 1979-present) and 1 degree daily. **[I]**
- License: NOAA data, generally open (public domain, US government). **[I]**
- Recommendation: **optional**, coarse; useful for ocean precipitation. URL: https://www.ncei.noaa.gov/products/climate-data-records/precipitation-gpcp-monthly

### 1.7 CRU TS
- What: monthly climate fields (temperature mean/min/max, precipitation, wet-day frequency, vapour pressure, cloud cover, PET, diurnal range, frost days) on a 0.5 degree land grid. Latest listed version v4.10 (released 25 June 2026), 1901-2025, all land except Antarctica. **[V]**
- Format: NetCDF, gzipped; the full set is a few GB. **[I]**
- License: Open Database Licence v1.0 for the database; contents under DbCL v1.0; attribution and share-alike apply; credit "Climatic Research Unit, University of East Anglia". **[V]** Share-alike on the database implies a derived database built from it may need ODbL: a game that ships a transformed table of CRU values must either carry the same licence for that table or keep it outside the shipped assets. **[I]**
- Recommendation: **core** for a 0.5 degree land baseline; ships in size terms easily, licence handling needs care. URL: https://crudata.uea.ac.uk/cru/data/hrg/

### 1.8 W5E5 / ISIMIP3a obsclim (GSWP3-W5E5)
- What: bias-adjusted global 0.5 degree daily forcing combining WFDE5 over land and ERA5 over ocean; ISIMIP3a obsclim "GSWP3-W5E5" daily at 0.5 degrees, 1901-2019. **[V]** (ISIMIP pages via search; W5E5 composition per ECMWF page)
- Variables: precipitation, temperature (mean, min, max), humidity, wind speed, shortwave/longwave radiation, surface pressure. **[I]**
- License (checked 2026-11, DataCite rights field of the ISIMIP DOIs): ISIMIP3a atmospheric climate input data (10.48364/ISIMIP.982724) and its hourly and 3b bias-adjusted counterparts (10.48364/ISIMIP.842396) are CC0 1.0; CHELSA-W5E5 (10.48364/ISIMIP.836809) CC0. The ECMWF page's statement about the Licence to Use Copernicus Products concerns the ECMWF W5E5 distribution, not the ISIMIP record. **[V]** Nitrogen deposition inputs (10.48364/isimip.759077.4, .600567.1, .916797) list CC0 plus CC BY-SA 4.0, and ISIMIP3b ocean input data is CC BY-SA 4.0 only: share-alike applies there.
- Access: ISIMIP repository (https://data.isimip.org/), no login for download. **[V]** (download terms: agree to restrict use to the assigned licence)
- Size: global 0.5 degree daily, one variable 1901-2019, is about 5 GB packed; whole input set ~50-100 GB. **[I]**
- Recommendation: **core** as the single consistent daily, 0.5 degree, global forcing and historic baseline; it already matches ISIMIP3b scenario data (same grid, same bias-adjustment target). URL: https://www.isimip.org/gettingstarted/input-data-bias-adjustment/details/110

### 1.9 CHELSA
- What: downscaled 1 km (30 arcsec) climatologies, monthly and daily; V2.1 monthly 1979-2021, daily 1941-2025 (incomplete), climatologies 1981-2010 and 2071-2100, plus CHELSA-W5E5 daily (1979-2016). **[V]** (chelsa-climate.org version list)
- License: not on the landing page; commonly CC BY 4.0 for V2.1. **[I]** verify.
- Size: tens to hundreds of GB globally at 1 km; far above the game grid. Recommendation: **skip** except possibly for orographic precipitation lapse-rate tuning. URL: https://chelsa-climate.org/

### 1.10 WorldClim 2.1
- What: 1 km monthly climate normals (1970-2000) and bioclimatic variables, plus CMIP6 downscaled projections. **[I]**
- License: official statement is free for academic and non-commercial use; redistribution and commercial use need prior permission; some catalogues mislabel it CC-BY. **[V]** (worldclim.org/about.html via search)
- Recommendation: **do not ship; avoid for a commercial game**. CHELSA or CRU climatology are the substitutes. URL: https://worldclim.org/about.html

## 2. Climate projections and scenarios

### 2.1 CMIP6
- What: ~100 models, historical plus SSP scenarios, monthly/daily, native 50-250 km grids; ESGF nodes. **[I]**
- License: most CMIP6 output is CC BY 4.0 per model/experiment (some CC BY-NC 4.0 for a few modelling centres). **[I]** Check the `license` NetCDF attribute per file.
- Size: full archive is petabytes; one model, one scenario, monthly tas and pr is ~100 MB. **[I]**
- Access: ESGF (LLNL, DKRZ, CEDA nodes), Pangeo/Google Cloud CMIP6 zarr, CDS CMIP6 download. **[I]**
- Recommendation: **use via ISIMIP3b/NEX-GDDP**, not raw, for gameplay; raw CMIP6 only for ocean/AMOC fields. URL: https://aims2.llnl.gov/search/cmip6/

### 2.2 ISIMIP3b bias-adjusted climate inputs
- What: 5 CMIP6 GCMs (GFDL-ESM4, IPSL-CM6A-LR, MPI-ESM1-2-HR, MRI-ESM2-0, UKESM1-0-LL) bias-adjusted and downscaled to 0.5 degree daily, SSP1-2.6, SSP3-7.0, SSP5-8.5 to 2100, historical to 2014 (ISIMIP3b design). **[I]**
- License: ISIMIP3b bias-adjusted atmospheric input (10.48364/ISIMIP.842396) is CC0 1.0, secondary 3b inputs, population, land-use, wood-harvesting and land-transition input data (3a and 3b) are CC0 (DataCite rights fields, checked 2026-11); only ocean input data is CC BY-SA 4.0 only, and the nitrogen-deposition inputs list CC BY-SA 4.0 next to CC0. **[V]**
- Recommendation: **core** for the future scenarios because it matches the W5E5 baseline exactly. URL: https://www.isimip.org/gettingstarted/terms-of-use/licenses-publicly-available-isimip-data ; https://data.isimip.org/

### 2.3 NEX-GDDP-CMIP6
- What: NASA daily downscaled CMIP6 at 0.25 degree, 35 GCMs, historical 1950-2014 and SSP2-4.5/5-8.5 (plus SSP1-2.6, SSP3-7.0) to 2100; variables tas, tasmin, tasmax, pr, hurs, huss, rlds, rsds, sfcWind. **[I]**
- License: NASA open data, no restrictions on use with citation (NASA Earth Exchange terms). **[I]**
- Size: ~38 TB total on AWS; one model/scenario/variable ~ 10 GB. **[I]**
- Access: AWS open data bucket `nex-gddp-cmip6`, NASA NCCS THREDDS. **[I]**
- Recommendation: **optional** alternative if you want more models and 0.25 degrees. URL: https://www.nccs.nasa.gov/services/data-collections/land-based-products/nex-gddp-cmip6

### 2.4 CORDEX
- What: regional downscaling (0.11-0.44 degrees) over 14 domains; ESGF-hosted. **[I]**
- License: the CDS/ADS-hosted CORDEX data carry a dedicated "CORDEX licence (rev. 1)"; some centres restrict to non-commercial use. **[V]** (existence of the CORDEX licence via search) Details **unconfirmed**.
- Recommendation: **skip** for a world game; only if a regional zoom is added. URL: https://ads.atmosphere.copernicus.eu/licences/cordex-licence

## 3. Greenhouse gases and forcing histories

### 3.1 NOAA GML (Mauna Loa CO2, global CH4, N2O, SF6)
- What: monthly/annual global mean concentrations, Mauna Loa CO2 since 1958; plain text/CSV, a few MB. **[I]**
- License: US government data, public domain; request citation. **[I]**
- Recommendation: **core** for historic observed CO2/CH4/N2O. URL: https://gml.noaa.gov/ccgg/trends/data.html

### 3.2 Meinshausen et al. CMIP6 GHG concentrations
- What: historical (0-2014) and SSP future (2015-2500) global/latitudinal concentrations of 43 species; NetCDF; tens of MB. **[I]**
- License: CC BY 4.0 (input4MIPs, ESGF). **[I]**
- Recommendation: **core** forcing table; scenario selection maps directly to game difficulty. URL: https://input4mips.llnl.gov (see Meinshausen et al. 2020, GMD)

### 3.3 SSP scenario database (IIASA)
- What: SSP1-5 emissions, population, GDP, land use trajectories by region (IAM output). **[I]**
- License: IIASA SSP database terms (free registration; non-commercial terms in some versions). **[I]** Verify before shipping tables.
- Recommendation: **optional**; population/GDP projections for gameplay timelines. URL: https://data.ece.iiasa.ac.at/ssp

### 3.4 CEDS emissions
- What: gridded (0.5 degree) and national anthropogenic emissions of reactive gases/aerosols and CO2, 1750-2019 (v_2021 release, extended later). **[I]**
- License: CC BY 4.0 (Zenodo/PNNL). **[I]**
- Recommendation: **optional**; aerosols matter for precipitation dimming if modelled. URL: https://github.com/JGCRI/CEDS

### 3.5 Global Carbon Budget (GCB 2025)
- What: annual global and national fossil CO2, land-use change, sinks, 1750/1959-2024; xlsx/csv. Published ESSD 18, 3211 (2026). **[V]**
- License: CC BY 4.0 on figures, data and the ESSD paper; DOI 10.18160/GCP-2025. **[V]**
- Recommendation: **core** for country-level emissions in gameplay (CO2 by country, reconciled). 2025 fossil estimates are preliminary. **[V]** URL: https://globalcarbonbudget.org/ ; https://robbieandrew.github.io/GCB2025

### 3.6 EDGAR (JRC)
- What: country and gridded 0.1 degree emissions (CO2, CH4, N2O, F-gases) by sector, 1970-2024 (GHG 2025 edition). **[V]** (country totals per year and month in the 2025 release)
- License: EU-owned material under CC BY 4.0 with attribution. **[V]** Exception: IEA-EDGAR CO2 historically carried CC BY-NC-ND 4.0 (2024 page); the 2025 page does not restate it, so fossil CO2 terms are unclear. **[V]**
- Recommendation: **core** for non-CO2 sectors; for CO2 prefer GCB (CC BY 4.0). URL: https://edgar.jrc.ec.europa.eu/dataset_ghg2025

## 4. Ocean

- **HadISST1.1** (UK Met Office): monthly 1 degree SST and sea ice from 1870; Open Government Licence. **[I]** https://www.metoffice.gov.uk/hadobs/hadisst/
- **ERSSTv5** (NOAA): monthly 2 degree SST 1854-present; public domain. **[I]** https://www.ncei.noaa.gov/products/extended-reconstructed-sst
- **OISST v2.1** (NOAA): daily 0.25 degree SST 1981-present; public domain; ~ 100 GB netCDF for full. **[I]** https://www.ncei.noaa.gov/products/optimum-interpolation-sst
- **ENSO indices** (Nino 3.4, ONI, SOI, MEI): tiny text files from NOAA CPC/PSL; public domain. **[I]** https://psl.noaa.gov/data/climateindices/list/
- **RAPID-MOCHA AMOC array**: Atlantic overturning at 26.5N, 2004-present, daily/10-day Sv; open (rapid.ac.uk, NERC data policy; CC BY 4.0 style). **[I]** https://rapid.ac.uk/rapidmoc/
- Recommendation: HadISST (or ERA5 SST) as the ocean driver; Nino 3.4 and AMOC series as scripted event drivers and validation. Game ocean-current dynamics will be a parameterised box model rather than a data feed; CMIP6 `msftmz` offers AMOC strength per scenario.

## 5. Hydrography and surface water

### 5.1 HydroSHEDS family (HydroSHEDS, HydroRIVERS, HydroBASINS, HydroLAKES)
- What: void-filled elevation derivatives, flow direction and accumulation (3-30 arcsec), river line vectors (HydroRIVERS, 8.5 million segments, discharge estimates), nested basins levels 1-12, 1.4 million lakes. **[I]**
- License (checked 2026-11): HydroSHEDS v2 core products are advertised as free for scientific, educational and commercial use under CC BY 4.0. **[V]** (product page). HydroSHEDS v1 (core data as defined in its Appendix A; HydroSHEDS Technical Documentation v1.4, section 7.1 and the "HydroSHEDS Version 1 - License Agreement") is free for non-commercial and commercial use under a WWF licence agreement, not a Creative Commons licence: the licensed material may be distributed only incorporated into Derivative Works and never as a stand-alone product, each end user must accept a licence at least as protective, and reverse engineering is forbidden. **[V]** The legacy catalogue label CC BY-NC 3.0 (Stanford) contradicts the primary document and is not the licensor's statement. HydroLAKES is CC BY 4.0 (hydrosheds.org/products/hydrolakes, "By downloading and using the data the user agrees to the terms"). **[V]** HydroRIVERS and HydroBASINS v1 licence statements were not opened (assumed to follow the v1 licence agreement). The website terms of use cover site text only.
- Size: HydroRIVERS global ~1-2 GB shapefile; HydroBASINS levels 1-6 a few hundred MB; a 0.5 degree aggregated network is only a few MB. **[I]**
- Recommendation: **core**. Preprocess into a game-grade river graph; ship the derived graph only after the licence of the exact product version is confirmed. URL: https://www.hydrosheds.org/products ; https://hydrosheds.org/terms-of-use

### 5.2 MERIT Hydro
- What: 90 m global flow direction, flow accumulation, hydrologically adjusted elevations (Yamazaki et al. 2019). **[I]**
- License: CC BY-NC 4.0 for non-commercial; commercial use requires contacting the authors. **[I]**
- Recommendation: **research only**; use HydroSHEDS for shipped data. URL: https://hydro.iis.u-tokyo.ac.jp/~yamadai/MERIT_Hydro/

### 5.3 Reservoirs: GRanD and Global Dam Watch (GDW)
- What: GRanD v1.3 has 7,320 records (v1.1 plus 458 reservoirs, dam-removal column); GDW (Lehner et al. 2024, Scientific Data) merges barrier and reservoir datasets (~41,000 dams, ~35,000 reservoirs). **[V]** (USGS catalog, Scientific Data article)
- License (checked 2026-11): GDW v1 is "licensed under a Creative Commons Attribution 4.0 International License" per section 4.1 of the GDW technical documentation (pre-release delta version of the document, downloaded from the JRC open data server), with a request not to redistribute the data in whole in the original format on other websites. **[V]** The GRanD page on globaldamwatch.org states no licence, only a warranty disclaimer and the citation (Lehner et al. 2011); GRanD is superseded by GDW. **[V]** partial: use GDW, not GRanD, as the shipped source.
- Access: https://www.globaldamwatch.org/ (organisation name requested, no sign-in needed)
- Recommendation: **core** for existing dams and storage capacities. URL: https://www.globaldamwatch.org/directory

### 5.4 GLWD v2 (Global Lakes and Wetlands Database)
- What: 33 wetland and lake classes, 15 arcsec (~500 m), maximum wetland extent 18.2 million km2 (13.4% of land excl. Antarctica). **[V]**
- License: CC BY 4.0; Figshare DOI 10.6084/m9.figshare.28519994; paper ESSD 17, 2277-2329 (2025). **[V]**
- Size: rasters in the low GB; aggregated class fractions at 0.5 degree are about 1 MB per class. **[I]**
- Recommendation: **core** for wetland/marsh fractions, peatland proxy and lake areas. URL: https://www.hydrosheds.org/products/glwd

### 5.5 Global Surface Water (JRC, Pekel et al.)
- What: 30 m Landsat-based water occurrence, change, seasonality, 1984-2021. **[I]**
- License: Copernicus programme; free and open, attribution required. **[I]**
- Recommendation: **optional**; aggregate to 0.5 degree surface-water fraction and lake shrinkage trends. URL: https://global-surface-water.appspot.com/

### 5.6 GRDC river discharge
- What: station daily and monthly discharge for >10,000 stations, WMO-affiliated. **[V]**
- License: data user declaration forbids transfer of GRDC data, wholly or in part, to third parties or the public (including electronic media) without written GRDC consent; GRDC can request consent from the original providers on the user's behalf. **[V]** (GRDC policy guidelines, https://grdc.bafg.de/downloads/policy_guidelines.pdf)
- Recommendation: **calibration only, never shipped.** Derive aggregate statistics (e.g. mean annual discharge per game basin) only with GRDC approval or use published runoff products. URL: https://grdc.bafg.de/

### 5.7 GSIM (Global Streamflow Indices and Metadata)
- What: monthly/seasonal indices at 35,000 stations (Do et al. 2018; Gudmundsson et al. 2018), derived from national agencies; CC BY 4.0 for the archive. **[I]** Redistribution still carries provider terms; read per-station metadata.
- Recommendation: **calibration**; easier than GRDC. URL: https://doi.pangaea.de/10.1594/PANGAEA.887477

## 6. Groundwater and soil

- **GLHYMPS 2.0** (Huscroft et al. 2018): global permeability and porosity maps at ~1 km (shapefile/raster); typically CC BY or open per the Borealis/Univ. Toronto Dataverse record. **[I]** (search returned nothing relevant, so licence **unconfirmed**) https://borealisdata.ca/dataset.xhtml?persistentId=doi:10.5683/SP2/TTJNIU
- **IGRAC GGIS and GGMN**: groundwater monitoring wells, aquifer maps (transboundary aquifers, WHYMAP). Data held by IGRAC (UNESCO category 2); GGIS content is generally free for non-commercial use; per-layer terms **unconfirmed**. https://ggis.un-igrac.org/
- **WHYMAP** (BGR/UNESCO): hydrogeological maps at 1:25M, large aquifer systems, groundwater recharge; BGR terms vary per layer, many CC BY. **[I]** https://www.whymap.org/
- **GRACE / GRACE-FO** TWS anomalies: JPL mascon RL06, CSR, GFZ; ~1 degree, monthly, 2002-present; NASA open data (no restrictions; cite). **[I]** Access via PO.DAAC (Earthdata login). https://grace.jpl.nasa.gov/data/get-data/ Use: validation of a simulated total water storage trend; gap between GRACE (2017-2018) and GRACE-FO acknowledged.
- **Fan et al. 2013 water table depth** (Science): 30 arcsec depth map; hosted at http://thredds-gfnl.usc.es/thredds/catalog/table/catalog.html; licence **unconfirmed**; non-commercial reuse commonly assumed. **[I]**
- **SoilGrids 2.0** (ISRIC): 250 m soil properties incl. texture, bulk density, organic carbon; CC BY 4.0. **[I]** (not re-checked) https://soilgrids.org/ Size: global at 250 m is >TB; aggregate to 0.5 degrees (a few MB per property).
- **Springs databases:** no global open dataset of springs exists to my knowledge. **[I]** Practical substitute: a karst map (WOKAM, BGR/IAH: 1:40M world map of karst aquifers; https://produktcenter.bgr.de/terraCatalog/OpenSearch.do?search=WOKAM), carbonate rock fraction from GLiM/GLHYMPS, plus a game-defined spring generator driven by topography and permeability. Nationally, the USGS NWIS, German LfU, and Austrian eHYD hold spring locations/flows; these are regional.

## 7. Vegetation and land cover

- **ESA CCI Land Cover** (300 m, annual 1992-2022; v2.1.1): 22-class LCCS; CC BY 4.0 per ESA CCI open data policy (not re-checked this session). **[I]** CDS: https://cds.climate.copernicus.eu/datasets/satellite-land-cover
- **ESA WorldCover 10 m** (2020, 2021): CC BY 4.0 with attribution; commercial advertising use requires project approval. **[V]** https://worldcover2021.esa.int/download ; AWS open data `esa-worldcover`. 10 m is overkill; aggregate to class fractions at 0.5 degree.
- **MODIS LAI/NDVI** (MCD15A3H, MOD13A3): 500 m/1 km, 2000-present; NASA LP DAAC, open (cite); Earthdata login. **[I]** Use: seasonal LAI climatology per 0.5 degree cell, PFT-based transpiration scalers. https://lpdaac.usgs.gov/products/mcd15a3hv061/
- **Copernicus Global Land Service (CGLS) LC100 and LAI/NDVI**: 100 m land cover 2015-2019, 1 km/300 m LAI; free and open Copernicus licence. **[I]** https://land.copernicus.eu/global/
- **Hansen Global Forest Change** (30 m tree cover 2000, loss/gain to 2023+): CC BY 4.0. **[I]** (search did not return the licence) https://glad.earthengine.app/view/global-forest-change
- **LUH2** (Land-Use Harmonization 2): annual 0.25 degree land-use states and transitions 850-2100 (historic plus SSP scenarios), including crop, pasture, urban, primary/secondary forest; NetCDF ~ tens of GB. CC BY 4.0 via input4MIPs. **[I]** https://luh.umd.edu/ . Recommendation: **core** for historic land-use baseline and for the future-scenario land cover.
- **Peatland maps:** Global Peatland Map 2.0 (UNEP/GPI, 2022), PEATMAP (Xu et al. 2018), Hastie et al. 2022 (peat occurrence at 1 km). Licences vary (PEATMAP CC BY 4.0 on Leeds). **[I]** Fine for a marshland fraction when GLWD does not tag peat.

## 8. Water use and drinking-water access

- **AQUASTAT** (FAO): country-level water withdrawals by sector, renewable water resources, irrigated area, 1960s-present; CSV bulk download. Core database terms reference FAO statistical-database terms and CC; the 2025 snapshot publication is CC BY 4.0. **[V]** (partial) Check FAO's terms page for the core database; FAO commonly applies CC BY 4.0 with the IGO variant for some datasets. https://www.fao.org/aquastat/en/databases/maindatabase/
- **WHO/UNICEF JMP**: national estimates of safely managed drinking water, 2000-2024, CSV/xlsx; open, CC BY-NC-SA 3.0 IGO is typical for WHO datasets, but the JMP site states "free to use with attribution". **[I]** Verify. https://washdata.org/data
- **WRI Aqueduct 4.0**: baseline water stress/depletion/variability at HydroBASINS level 6 (monthly and annual, 1979-2019), future scenarios to 2080; licensed CC BY 4.0 with attribution "Source: WRI Aqueduct, accessed on [date]"; sharers are asked to register. Download is behind an email form. **[V]** https://www.wri.org/data/aqueduct-global-maps-40-data ; https://github.com/wri/Aqueduct40
- **Huang et al. 2018** (Hydrol. Earth Syst. Sci. 22, 2117-2133, not ESSD) gridded sectoral water withdrawal/consumption, 0.5 degree monthly 1971-2010 (irrigation, domestic, industry, livestock, thermal power); open on Zenodo (CC BY 4.0). **[I]** https://doi.org/10.5281/zenodo.1209296 . Recommendation: **core** as the baseline demand fields.
- **ISIMIP3 water demand/socioeconomic inputs**: gridded population, GDP, land use, irrigation maps at 0.5 degree under ISIMIP licensing (check per dataset). **[I]** https://data.isimip.org/

## 9. Countries, borders, economy, transboundary water

- **Natural Earth**: public domain, usable commercially and redistributable; attribution optional ("Made with Natural Earth"); name data from Wikidata CC0; caution on the third-party exceptions (JRC Europe rivers/lakes, time zones). **[V]** https://www.naturalearthdata.com/about/terms-of-use/ . Scales 1:10m/50m/110m. Border disputes are rendered as depicted; for a political-game audience use "worldview" variants consciously.
- **World Bank Open Data** (population, GDP, urbanisation, WDI): CC BY 4.0 by default, with certain indicators carrying third-party licences. **[I]** https://data.worldbank.org/ , https://datacatalog.worldbank.org/public-licenses
- **TFDD / Transboundary Freshwater Diplomacy Database (Oregon State)**: ~800 international freshwater agreements 1820-2020 (full text), conflict/cooperation event database, transboundary basin GIS layers. OSU encourages wide use, credit requested; formal licence not located. **[V]** (OSU/aggregators, partial) Treat as research reference; do not mirror the treaty texts. https://transboundarywaters.ceoas.oregonstate.edu/transboundary-freshwater-diplomacy-database/data
- **Transboundary Waters Assessment Programme (UNEP-DHI/GEF)** and **UN-Water SDG 6.5.2** data on transboundary basins/aquifers: open, UN terms. **[I]**
- **International Freshwater Treaties Collection** (Oregon Digital): https://od1.oregondigital.org/sets/freshwater-treaties **[V]** (existence only)

## 10. Pipeline advice

### 10.1 Regridding and subsetting
- Get ERA5 monthly/daily subsets through the CDS API with `area`, `variable`, `year` filters; the ARCO zarr on Google Cloud lets you subset lazily without full downloads. **[I]**
- **CDO** for the heavy lifting: `cdo -remapcon,r720x360 in.nc out.nc` (conservative remap, correct for precipitation and fluxes); `-remapbil` for smooth fields like temperature; `-monmean`, `-yearmean`, `-sellonlatbox`, `-selyear`, `-ifthen` for masks. **[I]**
- **xarray + dask + zarr** for processing; `xesmf` (ESMF regridder with weight reuse) for conservative remapping in Python; `rioxarray`/`rasterio` for GeoTIFF sources (WorldCover, GLWD, SoilGrids); `geopandas` for HydroRIVERS lines; `rasterstats` to aggregate fine rasters to cells.
- Rivers: do not regrid. Convert HydroRIVERS (or a Strahler>=3/4 subset) into a directed graph with `NEXT_DOWN` attributes; assign each river reach to 0.5 degree cells via centroid. For routing, a 0.5 degree flow-direction raster (STN-30p style or upscaled from HydroSHEDS with `cat.upscale`) gives a lighter model.
- Convention: standardise all sources onto a 0.5 degree regular lat-lon grid (720x360), CF-compliant NetCDF/zarr; store time as months since 1950-01. Keep one land/ocean/basin mask. Use conservative remapping for precipitation, runoff and land fractions, bilinear for temperature and pressure.
- Store provenance: a manifest file with dataset, version, DOI, licence, retrieval date, checksum, processing script.

### 10.2 Storage estimate: 0.5 degree monthly, 1950-2024
Grid: 720 x 360 = 259,200 cells; 75 years x 12 = 900 months. **[computed]**

| Layout | Per variable | 8 variables | 
|---|---|---|
| float32 global | 259,200 x 4 B x 900 = 0.93 GB | 7.5 GB |
| float32 land only (~67,000 cells) | 0.24 GB | 1.9 GB |
| int16 packed global | 0.47 GB | 3.7 GB |
| int16 packed land only | 0.12 GB | ~1.0 GB |
| zstd/zlib compressed (typical 2-4x on top) | | 0.3-2 GB |

Variables assumed: precipitation, T mean, Tmin/Tmax (or diurnal range), PET or net radiation, wind, specific/relative humidity, cloud/radiation, runoff. Add LAI (monthly climatology: 12 time steps, trivial), land-use fractions (annual, ~10 classes x 75 years x 0.25 degrees ~ 0.5-1 GB at int16), soil/aquifer parameters (static, <100 MB), GHG series (<1 MB). Future scenarios (ISIMIP3b, 5 GCMs x 3 SSPs x 2015-2100, monthly aggregates at 0.5 degrees): 8 variables x 1,032 months x 15 runs, int16 land-only ~ 15 GB, so ship at most one or two scenario ensembles (or an ensemble mean) per difficulty level, around 1-3 GB.
Daily data multiply this by ~30: 75 years of daily 0.5 degree, 8 variables is ~30-100 GB, only sensible as a download or as a generated stochastic weather layer fitted to the monthly statistics (a weather generator driven by monthly means, wet-day frequency from CRU, plus a rain-day sampler is the recommended game approach).
Raw downloads you will make during preprocessing: ERA5 hourly subsets 1-2 TB, ISIMIP3a/3b daily 100-300 GB, HydroSHEDS/GLWD/WorldCover/SoilGrids full resolution 50-200 GB. All of those stay on the developer machine.

### 10.3 What to ship and what to download
- **Ship in the installer (small, permissive, derived):** the processed 0.5 degree climate package (ERA5/ISIMIP-derived, ~1-2 GB compressed, or a lighter 1 degree version at ~250-500 MB for a minimal edition), derived river graph (<50 MB), GLWD/land cover/soil parameter grids (<200 MB), country borders (Natural Earth), country statistics (World Bank, GCB, EDGAR non-CO2, AQUASTAT summaries), GHG forcing tables, ENSO/AMOC time series.
- **Download on install / on demand:** additional scenario ensembles, higher-resolution regional zooms (0.25 degree ERA5 or 0.1 degree), GRACE validation series, daily weather packs.
- **Never ship:** GRDC discharge series (consent required), WorldClim and MSWEP derived layers, MERIT Hydro derivatives, any dataset with unconfirmed licences until checked.
- **Licence housekeeping for shipping:** keep a `LICENSES` directory with attribution strings; treat share-alike data (CRU TS ODbL, any CC BY-SA input in ISIMIP) as a separate, clearly delimited data pack so the game code and other assets remain unencumbered; confirm CC BY 4.0 reuse of derived content requires "indication of changes".
- **Authenticity note:** treat the weather as "historic plus perturbation": drive the sim by observed precipitation anomalies with a transfer function for the player's feedbacks (evaporation, vegetation, wetlands), rather than trying to re-run a full climate model.

## 11. Recommendation table

| Need | Dataset | Verdict | Licence status |
|---|---|---|---|
| Baseline climate | ERA5 (monthly + selected daily) | core | CC-BY [V] |
| Precip correction | GPCC (or CRU TS) | core/optional | GPCC: DWD open data, CC BY 4.0 per DWD legal notice [V partial]; CRU ODbL [V] |
| Forcing for scenarios | ISIMIP3a/3b | core | CC0 outputs and atmospheric/population/land-use inputs [V]; N deposition and ocean inputs CC BY-SA [V] |
| Alternate scenarios | NEX-GDDP-CMIP6 | optional | NASA open [I] |
| GHG history | NOAA GML, Meinshausen | core | open [I] |
| Country emissions | GCB, EDGAR | core | CC BY 4.0 [V], IEA-CO2 caveat [V] |
| SST/ENSO/AMOC | HadISST/ERA5 SST, NOAA ENSO, RAPID | core | open [I] |
| River network | HydroSHEDS/HydroRIVERS | core | v2 CC BY [V]; v1 WWF licence agreement, derivatives only [V] |
| Wetlands, lakes | GLWD v2, HydroLAKES, GSW | core | GLWD CC BY 4.0 [V]; HydroLAKES CC BY 4.0 [V]; GLOBathy CC0 (figshare) [V] |
| Dams | GRanD/GDW | core | GDW v1 CC BY 4.0 [V]; GRanD page states none [V partial] |
| Discharge validation | GRDC, GSIM | calibration only | GRDC restricted [V] |
| Soil, aquifer | SoilGrids, GLHYMPS, WHYMAP, GRACE | optional | mixed, check [I] |
| Land cover/veg | CCI LC, WorldCover, LUH2, MODIS LAI | core | WorldCover CC BY [V] |
| Water use | Huang 2018, AQUASTAT, Aqueduct | core | Aqueduct CC BY 4.0 [V] |
| Politics/economy | Natural Earth, World Bank, TFDD | core | NE public domain [V] |

## 12. Unverified items to confirm before shipping
Checked 2026-11 and moved out of this list (details and sources in `docs/verification.md`): GPCC terms (DWD open data, CC BY 4.0, partial), ISIMIP3a/3b input rights (CC0 for atmospheric, population and land inputs; CC BY-SA for ocean and N-deposition), GRanD/GDW licence (GDW v1 CC BY 4.0, GRanD none stated), HydroSHEDS v1 (WWF licence agreement, Derivative Works only), HydroLAKES (CC BY 4.0). Still open: HydroRIVERS and HydroBASINS licence file; ESA CCI Land Cover and Hansen GFC licences; GLHYMPS, Fan water table, SoilGrids licences; AQUASTAT core database licence; TFDD terms; IGRAC/WHYMAP layer terms; CHELSA licence; IIASA SSP database terms; CHIRPS terms. Item-level claims tagged [I] come from prior knowledge, not from pages fetched this session.
