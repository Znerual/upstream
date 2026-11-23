# Hydrogeology data for Upstream: karst extent and aquifer properties

Researched 2026-11-23. Tags: [V] verified from a page or record I read in this session (including search-result snippets quoting the page), [I] inferred. Not legal advice.

Limits of this research: bgr.bund.de, deutsche-rohstoffagentur.de, gis.geosphere.at and the EU INSPIRE geoportal refused or failed automated fetches (HTTP 400/403, DNS), so BGR's general terms (AGB) and the GeoSphere service licence text could not be read directly. Items depending on them are marked unclear.

## Summary table

| Dataset | Licence | Ship derived grids in a commercial game? | Format / scale | Size |
|---|---|---|---|---|
| GLHYMPS 2.0 | CC BY 4.0 [V] | Yes, with attribution | Shapefile, ~100 km2 mean polygon | 2.4 GB zip |
| GLHYMPS 1.0 | CC BY 4.0 [V] (Aquaknow record) | Yes, with attribution; superseded by 2.0 | Shapefile, vector | not read |
| WOKAM | "copyright" BGR/IAH/KIT/UNESCO; terms via BGR AGB | Unclear: calibration only until BGR confirms | Shapefile, 1:25,000,000 | not read |
| GLiM v1.0 0.5 deg raster | CC BY 3.0 [V] | Yes, with attribution (too coarse) | 0.5 deg grid | 37.8 kB |
| GLiM full-res GIS | none stated, "(c) CCGM-CGMW 2015" [V] | Unclear: calibration only | File geodatabase | not read |
| GeoSphere GBK500 geology | CC BY 4.0 [V] | Yes, with attribution | Vector (.mpkx), WMS, OGC API; 1:500,000 | not read |
| GeoSphere hydrogeological map 1:500,000 | not read | Unclear | WMS-type services only found | n/a |
| IHME1500 v1.2 | BGR AGB, not read | Unclear: calibration only | Shapefile, 1:1,500,000 | 406 MB |
| Pelletier 2016 | NASA EOSDIS terms [I] | Likely yes [I] | GeoTIFF, ~1 km | not read |
| SoilGrids 2017 depth to bedrock | ODbL 1.0 [V] | Yes, with share-alike duty on the database | GeoTIFF, 250 m | 1.4 to 8.5 GB |
| Shangguan 2017 DTB (own host) | not found | Unclear | GeoTIFF, 250 m (paper) | n/a |

## 1. GLHYMPS (permeability, porosity)

- GLHYMPS 2.0, Huscroft et al. 2018 (GRL, doi 10.1002/2017GL075860). Hosted on Borealis (Scholars Portal Dataverse), doi 10.5683/SP2/TTJNIU. Page title "Compiling and mapping global permeability of the unconsolidated and consolidated Earth ... (GLHYMPS 2.0) [Supporting Data]". [V]
- Licence: "Creative Commons Attribution 4.0 International License" (CC-BY 4.0), data-use note "Please use the data citation shown on the dataset page." [V] Page: https://borealisdata.ca/dataset.xhtml?persistentId=doi:10.5683/SP2/TTJNIU
- Files: GLHYMPS.zip (ESRI shapefile, 2.4 GB), Readme_GLHYMPS2_0.txt (4.3 KB). "The average polygon size is ~100 km2." No raster grid. [V]
- Fields (per the paper, not re-read here): permeability log k, porosity, hydraulic conductivity derived, and standard deviations. [I]
- GLHYMPS 1.0 (Gleeson et al. 2014): same Dataverse family, doi 10.5683/SP2/DLGXYO; the JRC Aquaknow record lists CC BY 4.0 for 2.0 and I did not read a separate 1.0 licence. [V for 2.0, I for 1.0] Use 2.0.
- Shippable: yes. CC BY 4.0 permits commercial use and adaptation; derived grids may ship if the credit (Huscroft et al. 2018, plus Gleeson et al. 2014) and a note on modifications are given. [I from licence terms]
- Caveat: global lithology-based permeability is coarse and is known to be biased in karst; use as a prior, not as truth. [I]

## 2. WOKAM (World Karst Aquifer Map)

- Provider BGR with IAH, KIT, UNESCO, 2017. Shapefile at 1:25,000,000, EPSG:4326, distributed through the BGR Product Center (GDI-DE record 473d851c-4694-4050-a37f-ee421170eca8). [V via search snippet]
- Required credit: "Datenquelle: WHYMAP WOKAM, (C) BGR Berlin, IAH Reading, KIT Karlsruhe, UNESCO Paris 2017". [V via snippet]
- Licence: BGR announced WHYMAP vector data as "freely available to the public" under UNESCO open-access aims, but the WHYMAP disclaimer says "All rights reserved" and the maps page says BGR and UNESCO "own the copyright on the maps and the data". Record points to BGR AGB (bgr.bund.de/AGB_en). [V via snippets; AGB text not read]
- Shippable: unclear. Free access is not a licence to redistribute or relicense. Use offline for calibration only until BGR confirms in writing (ask BGR product centre). [I]
- Scale 1:25M is far too coarse for Austria anyway (Austria is a few pixels wide). [I]

## 3. GLiM (Global Lithological Map)

- Hartmann and Moosdorf 2012 (G-cubed 13, Q12004). Carbonate sedimentary class is "sc" (Carbonate Sedimentary Rocks) in the 16-class scheme; this is from the paper, not read here. [I]
- 0.5 deg gridded v1.0 on PANGAEA, doi 10.1594/PANGAEA.788537: licence "Creative Commons Attribution 3.0 Unported", 37.8 kB, citation Hartmann and Moosdorf (2012). [V] Too coarse for a game.
- Full-resolution polygons: University of Hamburg page directs to CCGM.org (file LiMW_GIS 2015.gdb.zip, file geodatabase, [V]). CCGM page states only "(c) CCGM-CGMW 2015", no licence, no price. [V] Shippable: unclear; calibration only unless CCGM grants rights.
- Use case: global carbonate fallback layer, once rights are clarified.

## 4. Austria

- Geological Base Map of Austria 1:500,000 (GBK500, excerpt of Weber 1997 Metallogenetic Map). EGDI record: access and use conditions "Creative Commons BY 4.0", attribution "(c) GeoSphere Austria", "No limitations on public access". Vector, ArcGIS Map Package (.mpkx) via https://gis.geosphere.at/portal/home/item.html?id=d6b2602992064134af541ba03f5d6605, WMS, source doi 10.24341/tethys.255. [V] Record: https://metadata.europe-geology.eu/record/basic/13c81311-bf76-4749-8235-874040d77acd
- INSPIRE Geologic Units 1:500,000 (surface geology), OGC API Features, CC BY 4.0 (search-result snippet, record 30aa261e-4d45-4470-92b6-bac9c76bb344). [V via snippet] This is the practical route to carbonate polygons: filter lithology for limestone/dolomite (Northern Calcareous Alps, Southern Alps, etc.). [I]
- Service disclaimer: GeoSphere excludes liability for correctness and completeness. [V via snippet]
- Hydrogeological Map of Austria 1:500,000 (Schubert et al. 2003, GBA): aquifer types and lithology; text says karst rocks widespread in the Northern Calcareous Alps. [V] A GeoSphere simplified service "GE_Aquifer" (hydrolithological classes) and "aquifertypen_2000" exist at gis.geosphere.at. [V via snippet] I could not read their licence (HTTP 403) or find a download or data.gv.at listing. [unclear] Likely CC BY 4.0 like sibling GeoSphere services [I], but verify the service metadata before use, and ask GeoSphere for the vector data.
- No official Austrian karst distribution dataset found. Literature: Karstverbreitungs/Karstgefaehrdungskarten 1:50,000 for single sheets (1984, 1992), Atlas of Austria 1965 map "Karsttypen und Hoehlenverbreitung", UBA Karststrategie (BE-189, 2001) with the statement that karst covers about one fifth of the country, a NOe-Karst digital karst-geomorphology map (Speldok 30, 2021). None verified as open data. [V as literature, no licence found]
- data.gv.at: no listing located. [unclear]

## 5. IHME1500 (Europe)

- BGR and UNESCO, v1.2 vector (2019), shapefile at https://download.bgr.de/bgr/grundwasser/IHME1500/v12/shp/IHME1500_v12.zip, HTTP 200, 405,869,628 bytes (about 406 MB) [V by header check]. Also GeoTIFF, WMS, PDF on BGR product page. [V via snippet]
- Classes: aquifer productivity and lithology following the International Standard Legend, including karstified carbonate classes (karstic aquifers marked separately) [I from the ISL convention; legend not read here].
- Licence: metadata refers to BGR "General Terms and Conditions" (bgr.bund.de/agb_en); text not read. BGR announced the data as "publicly available as vector data". [V via snippets] Citation: "BGR & UNESCO (eds.) (2019): International Hydrogeological Map of Europe 1:1,500,000 (IHME1500). Digital map data v1.2. Hannover/Paris."
- Shippable: unclear; calibration only until BGR terms are read or confirmed. Austria sheet content is derived from the national map anyway, so prefer GeoSphere for Austria.

## 6. Thickness and depth to bedrock

- Pelletier et al. 2016 (JAMES), ORNL DAAC doi 10.3334/ORNLDAAC/1304: six GeoTIFF grids, about 1 km (30 arc-sec): upland soil, upland regolith, hillslope fraction, sedimentary deposit thickness, land cover, average soil plus sediment. Regolith grid is experimental with high uncertainty. Download requires an Earthdata login. [V via snippet] NASA EOSDIS open-data policy normally has no use restrictions; the DAAC licence text could not be read (certificate error). [I]
- SoilGrids250m 2017-03 absolute depth to bedrock (BDTICM, Hengl et al. 2017, PLOS ONE): ISRIC record gives "Open Database License (ODbl) v1.0". Files at https://files.isric.org/soilgrids/former/2017-03-10/data/: BDTICM_M_250m_ll.tif 8.48 GB, BDRICM 1.44 GB, BDRLOG 2.60 GB. [V] ODbL: commercial use allowed, attribution required, adapted databases shared under ODbL; produced works (a game's rendered maps) may use another licence but must credit (secondary description, [V via snippet]). Whether a bundled derived grid counts as a "derived database" or a "produced work" is a legal grey area; treat as unclear if the grid is shipped as moddable data.
- Shangguan et al. 2017 (JAMES, doi 10.1002/2016MS000686) global DTB, 250 m ensemble: I found no licence statement. The ISRIC BDTICM layer above is the Hengl (SoilGrids) product, not Shangguan's. [V that no licence found] The JRC catalogue labels the DTB set "NOT ACTUALLY AVAILABLE". [V via snippet] Treat as calibration only.
- Accuracy warning: ISRIC authors state depth to bedrock has large errors where training points are sparse. [V via snippet]
- Caveat: these are regolith/soil/sediment thickness, not aquifer thickness in karst or alpine valleys; Austrian aquifer thickness needs borehole data (see Recommendation). [I]

## Recommendation

Austria now:
1. Karst extent: GeoSphere GBK500 / INSPIRE surface geology 1:500,000 (CC BY 4.0), reclassify carbonate lithologies to karst. Optionally cross-check with GE_Aquifer hydrolithological classes once its licence is read. Credit "(c) GeoSphere Austria".
2. Hydraulic properties: GLHYMPS 2.0 (CC BY 4.0), clipped to Austria and rasterised to the game grid, as the shippable baseline. Override karst polygons with literature values for karst conductivity (calibration constants authored by us, not copied from data) and keep a clear provenance note.
3. Thickness: derive from game rules plus Pelletier 2016 (sediment thickness) for valley fills; use SoilGrids BDTICM only offline for sanity checks until the ODbL derivative question is settled. For real aquifer thickness, request data from GeoSphere/Austrian water-body authorities later.

Calibration only (offline, do not ship derived data): WOKAM, IHME1500, GLiM full resolution, Shangguan DTB. Use them to check that our karst mask and conductivity ranges are sane.

Globally later: GLHYMPS 2.0 for properties and for carbonate extent via its lithology-based polygons (the dataset itself carries no class flag in the page I read, so derive from permeability, or obtain GLiM rights from CCGM). Request written permission from BGR (WOKAM, IHME1500) and CCGM (GLiM) before shipping anything derived; both are small asks and WOKAM/IHME1500 are the best global/European karst sources. Check regional surveys per target country, since many European geological surveys publish CC BY data.

Open items before any release:
- Read BGR AGB (GSTC PDF) in a browser, or email BGR for WOKAM and IHME1500 terms.
- Read GeoSphere service licence for GE_Aquifer and aquifertypen_2000, and look for a Tethys DOI for the hydrogeological map.
- Read the ORNL DAAC data-use statement for Pelletier 2016.
- Decide how to credit; keep an ATTRIBUTION file covering GeoSphere Austria, Huscroft et al. 2018 and Gleeson et al. 2014.
