# Verification of constants and data licences

Checked 2026-11-23 against primary sources where reachable (AGENTS.md: a research number is
checked against its primary source before it becomes a game constant). Status values:
**verified** (value found in the primary source, or in the author's own restatement where
named), **corrected** (code or doc changed), **partial** (primary text not reachable, secondary
sources agree or disagree as stated), **not found** (left flagged). Module pages hold the
context: `docs/modules/lakes.md`, `water-use.md`, `quality.md`, `snow-glacier.md`,
`docs/research/data.md` (section 12).

## 1. Lakes and reservoirs

| Item | Old | New or confirmed | Status | Source |
|---|---|---|---|---|
| Open-water Kc, shallow water | 1.05, "FAO-56 chapter 4" | 1.05 (Kc mid and Kc end), chapter 6, table 12, category p, footnote 25; deep water (above 5 m, temperate) Kc mid 0.65, Kc end 1.25 | verified; reference corrected | Allen et al. 1998, FAO Irrigation and Drainage Paper 56, https://www.fao.org/4/X0490E/x0490e0b.htm |
| Hanasaki alpha, c criterion, exponent | 0.85, 0.5, squared | 0.85 "set semi-empirically", 0.5 and squared exponent "set empirically"; `r = S_ini/(0.85 C) i_mean` for c > 0.5, `r = (c/0.5)^2 (...) + (1 - (c/0.5)^2) i` otherwise | verified against the author's restatement; the 2006 paper (J. Hydrol. 327, 22-41, doi 10.1016/j.jhydrol.2005.11.011) is paywalled, its equation numbers "21-22" are unconfirmed | Hanasaki et al. 2008, HESS 12, 1007-1025, Appendix E, eqs. E1-E2 (p. 1022) |
| Hanasaki irrigation provisional release | `2 i / (1 + d/d_mean)` | `i/2 (1 + d/d_mean)` if d_mean >= 0.5 i, else `i + d - d_mean` | **corrected** (the code was wrong); test `hanasaki_irrigation_provisional_release_matches_published_form` | Abeshu et al. 2023, GMD 16, 5449, eq. 1 (p. 5454; restates Hanasaki et al. 2006) |
| Weir coefficient defaults | Cd 0.611 gives C 1.804; broad crest 1.6-1.7 | unchanged | not re-checked; textbook value (Chow 1959), inputs not constants | not retrieved |
| GLOBathy licence | CC0 vs CC BY-NC unresolved | **CC0 1.0** | verified | figshare API: "GLOBathy Waterbodies head-Area-Volume Relationships" (13402124) and "GLOBathy Bathymetry Rasters" (13404635) in collection 5243309, licence field CC0; the CC BY-NC 4.0 statement is on a UCAR mirror only |
| HydroLAKES licence | unknown | **CC BY 4.0** | verified | https://www.hydrosheds.org/products/hydrolakes |
| Global Dam Watch v1.0 licence (used by the `waterbodies` step) | CC BY 4.0 from the tech doc (section 5) | **CC BY 4.0** on the figshare record, with the request not to redistribute the data in whole in the original format; GRanD alone has no licence statement and is read only through GDW | verified (record metadata, 2026-11-23); the processed tables hold derived subsets and stay out of git | https://figshare.com/articles/dataset/Global_Dam_Watch_database_version_1_0/25988293 (license field), Lehner et al. 2024, ESSD 16, 3115 |
| GDW fields used | not checked | `CAP_MCM` capacity (million m3), `AREA_SKM`, `YEAR_DAM` (-99 = unknown), `MAIN_USE`, `LAKE_CTRL`/`DAM_TYPE` (lake control dams are natural lakes with a structure: the Traunsee entry carries the comment that the dam probably does not influence the level), `HYLAK_ID` link; `DEPTH_M` equals capacity over area (mean depth), not a maximum depth | verified on the Austrian records | GDW v1.0 shapefile attribute table and records |
| HydroLAKES fields used | not checked | `Vol_total` volume, `Lake_area`, `Dis_avg` (m3/s), `Pour_long/lat`, `Wshd_area`, `Lake_type` 1 lake, 2 reservoir, 3 lake with control structure; volumes of natural lakes are model estimates (Hallstaetter See: 263 Mm3 in the data against about 558 Mm3 in lake surveys, not verified in a primary source here) | verified fields; volume accuracy flagged | HydroLAKES TechDoc v1.0, point shapefile |
| GLOBathy maximum depth | not checked | `Dmax_use_m` per HydroLAKES id (CSV in the 115 MB basic-parameters archive, CC0 on the figshare record 13402070); can be below the HydroLAKES mean depth (inconsistent sources), then the model takes the flattest storage-area shape | verified; inconsistency handled in `waterbodies::derive` | figshare 13402070 |
| Lake rating defaults (mean head 0.5 m, Cd 0.611), reservoir fractions (dead 10 %, min release 10 % Tennant, max 10 x mean inflow), rule-curve shapes by purpose | design defaults | not verified constants: inputs in `regions/common/waterbodies.toml`, sedimentation 0.75 %/yr is the midpoint of Wisser et al. 2013 (0.5 to 1 %) | assumptions | `docs/modules/lakes.md` |

## 2. Water use

| Item | Old | New or confirmed | Status | Source |
|---|---|---|---|---|
| USDA-SCS effective precipitation | Pe = P(125 - 0.2P)/125 (P <= 250 mm), 125 + 0.1P above; "FAO Paper 33" | formula unchanged; attribution changed to CROPWAT (FAO Paper 46) | partial: formula appears in several secondary sources (agency guides, papers) but the FAO page was not retrievable. FAO Paper 33 is "Yield response to water"; Paper 25 (Dastane 1974) gives the SCS method as a table keyed to consumptive use | https://www.fao.org/3/x5560e/x5560e03.htm (Paper 25, table 8) |
| Tennant minimum flow | 10 % minimum, 30 % good | 10 % = minimum instantaneous flow for short-term survival habitat; 30 % = base flow for good survival habitat (text). Table 3: poor 10/10, fair 10/30, good 20/40, excellent 30/50, outstanding 40/60 (Oct-Mar / Apr-Sep), optimum 60-100 % | verified; code comment extended | Tennant 1975 report (Fisheries 1(4), 6-10, 1976), text under figs. 4, 5 and table 3, https://files.dep.state.pa.us/Water/BSDW/Public_Water_Supply_Permits/TennantMethodPaper_1975.pdf ; also quoted in Hanasaki et al. 2008 Appendix F |
| Macknick cooling medians | "269 and 672 gal/MWh" from a slide, unverified | withdrawal (table 3) / consumption (table 2), gal/MWh: nuclear tower 1101 / 672, once-through 44 350 / 269, pond 7050 / 610; coal generic tower 1005 / 687, once-through 36 350 / 250, pond 12 225 / 545; gas combined cycle tower 255 / 205, once-through 11 380 / 100 | verified; 269 and 672 are consumption medians of table 2; converter `Cooling::from_us_gal_per_mwh` and test added | Macknick et al. 2012, ERL 7, 045802, tables 1-3 (https://openei.org/datasets/files/969/pub/1748-9326_7_4_045802.pdf) |
| Howard and Bartram service levels | "about 20, 50, 100+; tier labels unconfirmed" | no access: often below 5 l/c/d; basic: average unlikely to exceed 20; intermediate (one tap on plot): about 50; optimal (multiple taps): 100 and above, up to 300; 7.5 l/c/d for consumption | verified | Howard and Bartram 2003, WHO/SDE/WSH/03.02, tables S1 and 6, section 3 |
| Huang et al. 2018 coefficients | "coefficient values not retrieved" | the HESS paper reconstructs withdrawals only; consumption is derived from consumptive water use efficiency (Floerke et al. 2013 simulation and USGS) in the Zenodo record (10.5281/zenodo.1209296, CC BY 4.0). The paper has no sectoral coefficient table and the code fixes none | verified (nothing to correct in code); journal name in `data.md` corrected (HESS, not ESSD) | Huang et al. 2018, HESS 22, 2117-2133 |
| Livestock drinking water | sheep 4-10, dairy 68-155, sow 12-45, poultry 0.09-0.22 L/head/day | sheep 4-6.5 to 9-10.5, dairy cow in milk 68-155, sow 13-23 (DAERA) or 24-45 lactating (WA), poultry 0.09-0.22 per bird | partial: extension services only; no FAO or primary table found; kept as input ranges | https://www.daera-ni.gov.uk/articles/water-advice-livestock-farmers , https://www.agric.wa.gov.au (search results) |
| FAO-56 crop parameters (irrigation model) | not in code | Kc, Kcb, stage lengths, root depth, p for 11 crops entered in `regions/common/crops.toml` | verified against the FAO-hosted chapters 6, 7 and 8 (table 12 `Kc ini` partly an image: group values used; table 17 partly garbled in the extract: reconstructed from column layout, cross-checked against table 12). Planting days, `root_ini_m` and the onion-as-vegetables choice are estimates | https://www.fao.org/4/x0490e/x0490e0b.htm (tables 11, 12), x0490e0c.htm (tables 17, 19, 20), x0490e0e.htm (table 22) |
| FAO-56 equations 71-85, 88 | not in code | implemented in `water_use/crop.rs` | partial: eq. 71, 72, 73, 75, 82-85 confirmed in the chapter text; eq. 74 and 77 are rendered as images, forms taken from example 31 and the standard form; eq. 76 (fc) and 88 (DP) from the published method as recalled, not re-read | same chapters |
| Yield response factor Ky | not in code | winter wheat 1.05, spring wheat 1.15, maize 1.25, potato 1.1, sugar beet 1.0, sunflower 0.95, soybean 0.85, onion 1.1, tomato 1.05, alfalfa 1.1; `1 - Ya/Ym = Ky (1 - ETa/ETm)` | verified; grape 0.85, orchard 1.0, grass 1.0 not in that table (estimated, flagged) | Steduto et al. 2012, FAO Irrigation and Drainage Paper 66, chapter 2 (https://fao.org/4/i2800e/i2800e02.pdf), table 1 and eq. 1 |
| INVEKOS Schlaege licence | unknown | CC BY 4.0 (INSPIRE metadata of the data.gv.at record, issuer Agrarmarkt Austria; the wording "CC-BY-AT 4.0" also appears); attribution "Datenquelle: Agrarmarkt Austria" | partial: licence read in a search summary of the INSPIRE record, the INSPIRE and data.gv.at pages were not reachable for a direct check; re-check before shipping derived data | data.gv.at datasets "INVEKOS Schlaege Oesterreich", https://gis.lfrz.gv.at/api/geodata/i009501/ogc/features/v1 |
| SPARTACUS v2 point series (validation forcing) | n/a | GeoSphere Austria data hub, CC BY 4.0 | verified in the pipeline docstrings of the existing SPARTACUS scripts | https://data.hub.geosphere.at/dataset/spartacus-v2-1d-1km |
| Austrian irrigation magnitude | irrigable 155,084 ha (Statistik Austria 2022), 2.3 % of agricultural land irrigated (BML 2009 study) | Austria 69 Mm3/year (BMLRT 2021b), Marchfeld about 20,000 of 60,000 ha, about 25 Mm3/year (Deissenberger 2021); 26 Mm3/year (1992-2005), 100-120 mm per irrigated field (Neudorfer 2018) | partial: read in the Umweltbundesamt AREAL report and the NOe water-future report, which cite the studies; the studies were not opened | https://www.bmluk.gv.at (AREAL Endbericht), https://www.noe.gv.at/noe/Wasser/Wasserzukunft_NOE_2050_Endbericht_der_Studie.pdf |

## 3. Water quality

| Item | Old | New or confirmed | Status | Source |
|---|---|---|---|---|
| BOD k20, theta | 0.35 1/d, 1.047 | unchanged | verified | Jones et al. 2023, GMD 16, 4481, eq. 4 and text (p. 4486), citing Van Vliet et al. 2021, Wen et al. 2017 |
| Faecal coliform kd | 0.7 1/d (assumed) | 0.82 1/d | **corrected** | DynQual table 1 (p. 4486) |
| FC theta | 1.07 | 1.07 | verified | DynQual table 1 |
| FC ks | 0.005 | 0.0068 m2/W | **corrected** | DynQual table 1 |
| FC ke | 1.0 1/m | 0.0931 TSS + 0.881 1/m; default TSS = 0 (0.881), `fc_attenuation_per_m` added | **corrected** | DynQual table 1 |
| FC settling velocity | 0.1 m/d | 1.656 m/d | **corrected** | DynQual table 1 |
| Per-capita BOD | 60 g | 60 g (DynQual table S1 rows 37-65 g by region; Directive 91/271/EEC, EW60) | verified | DynQual supplement table S1; https://www.bmluk.gv.at (EW60 = 60 g BSB5/d) |
| Per-capita FC | 2e9 CFU (unverified) | 1.3e10 CFU per person and day (table S1 rows 4.7e9 to 1.9e10) | **corrected** | DynQual supplement table S1 |
| Per-capita N, P | 11 g, 1.8 g (memory, ATV-DVWK A 131) | unchanged | partial: BOD5 60, COD 120, TKN 11 quoted from ATV-A 131 (2000) table 1 in a university course sheet; P 1.8 g only in a secondary encyclopedia entry; an Austrian source gives 8.8 g N and 1.5 g P per EW60. The standard was not opened | Uni Duisburg-Essen course sheet (ue_ar_ss_2006), de.wikipedia Einwohnerwert |
| Van Drecht et al. 2009 per-capita N, P | not used | not found | not found (abstract pages only) | doi 10.1029/2009GB003458 |
| OECD chlorophyll-TP | 0.91, -0.435 | unchanged | **not found** in a primary source. Phillips et al. 2008 (Aquat. Ecol. 42, table 2) list slope 0.910, constant -0.432 (R2 0.76) for Vollenweider 1976 and slope 0.79, constant -0.432 for OECD 1982 | Phillips et al. 2008, https://nora.nerc.ac.uk/id/eprint/5648/2/PhillipsN005648PR.pdf ; OECD 1982 report not retrievable |
| Vollenweider retention TP = L/(q_s (1 + sqrt tau)) | used | unchanged | partial: the form 1/(1 + sqrt(tau_w)) confirmed in a review of the OECD framework; the OECD regression constants (1.55, 0.82 recalled) were not found | secondary reviews only |
| Nuernberg internal release | 10 mg P/m2/d; 6 / 11 / 26 second-hand | 6.1 meso, 10.8 eutrophic, 25.6 hypertrophic, none oligotrophic (Nuernberg 1997 via a 2020 lake study) | partial, second-hand; Nuernberg 1988 is Can. J. Fish. Aquat. Sci. 45, 453-462 (earlier L&O citation unmatched) | https://link.springer.com/article/10.1007/s00027-020-00724-0 |
| Alexander et al. 2000 | "settling velocities", v_N 0.1, v_P 0.02 m/d | the paper gives first-order N loss rates by flow class (table 1): 0.455, 0.118, 0.051, 0.005 1/d for Q < 28.3, 28.3-283, 283-850, > 850 m3/s; no P, no velocities. Depth relation D = 0.2612 S^0.3966 | velocities remain assumptions (documented as such) | Alexander, Smith, Schwarz 2000, Nature 403, 758, table 1, fig. 2 |
| WHO nitrate | 50 mg/L as NO3 | 50 mg/L (50 000 ug/L), "based on short-term effects" | verified | WHO GDWQ 4th ed. + 1st addendum (2017), chemical fact sheet table |
| WHO arsenic | 10 ug/L provisional | 0.01 mg/L, flagged A, T (provisional) | verified | same |
| WHO fluoride | 1.5 mg/L | 1.5 mg/L | verified | same |
| WHO microcystin-LR | 1 ug/L (1998 provisional) | 1 ug/L (P), total free plus cell-bound, in the 2017 edition; the 2020 background document "Cyanobacterial toxins: microcystins" (section 8.1) keeps the provisional lifetime GV 1 ug/L and adds short-term 12 ug/L (about two weeks) and recreational 24 ug/L | verified; no value change | https://cdn.who.int/media/docs/default-source/wash-documents/wash-chemicals/microcystins-background-201223.pdf |
| Wolf et al. 2022 RR | 0.70, 0.50, 0.76, 0.53, 0.48 | unchanged; table 1 vs unimproved source: improved off premises 0.81 (0.70-0.94), improved on premises 0.79 (0.60-1.03), on premises higher quality 0.48 (0.26-0.87), on premises continuous 0.73 (0.37-1.44) | verified | Wolf et al. 2022, Lancet 400, 48-59, PMC9251635 |
| Limited and basic RR | 0.9, 0.8 (placeholders) | 0.81 and 0.79 | **corrected** as a mapping of the 2022 rows onto the JMP rungs (not values the paper assigns); test pins defaults | same |
| Wolf et al. 2023 | "basic and limited RR needed" | the main text (Table 1) gives only 0.48 (safely managed), 0.53 (sewer), 0.70 (handwashing); limited and basic are not given there (possibly in the appendix, not read) | not found | Wolf et al. 2023, Lancet, PMC10290941 |

## 4. Snow and glaciers

| Item | Old | New or confirmed | Status | Source |
|---|---|---|---|---|
| Hock 1999 equation | "eq. 5" | eq. 2 (model 2, `(MF + a I) T`, T > 0); eq. 5 is model 3 with measured global radiation. Storglaciaren values, table 1: MF 1.8 mm d-1 K-1, a_ice 0.8e-3, a_snow 0.6e-3 (from the PDF text layer, OCR-like) | **corrected** reference; hourly model applied to daily means (documented) | Hock 1999, J. Glaciol. 45(149), 101-111, doi 10.3189/S0022143000003087 |
| Pellicciotti TF, SRF, TT | 0.05, 0.0094, 1 C | same; model D eq. 3; model B (Hock form) MF 0.082, RF_snow 0.00052, RF_ice 0.00106; all hourly (table 2, central station) | verified; hourly-to-daily conversion documented | Pellicciotti et al. 2005, J. Glaciol. 51(175), 573-587, table 2 and eq. 3 |
| Huss 2010 delta-h | (6, -0.02, 0.12, 0), (4, -0.05, 0.19, 0.01), (2, -0.30, 0.60, 0.09) | unchanged; classes > 20 km2 (n = 8), 5-20 km2 (n = 12), < 5 km2 (n = 14) | verified; test `delta_h_matches_printed_expressions` added | Huss et al. 2010, HESS 14, 815-829, eq. 1 and fig. 3b |
| RGI 7.0 licence | "CC BY 4.0 per user guide, NSIDC ambiguous" | **CC BY 4.0** | verified in the user guide section 1.3; the NSIDC page states only a citation requirement; outlines comply with the GLIMS licence agreement | RGI 7.0 user guide, https://zenodo.org/records/8362857 (Zenodo licence cc-by-4.0) |
| Farinotti et al. 2019 ice thickness | "believed CC BY 4.0" | **CC BY-NC-SA 4.0** | verified; not shippable (non-commercial, share-alike); offline use only | ETH Research Collection record 20.500.11850/315707, Rights field |
| Austrian Glacier Inventory GI 1 (1969), GI 2 (1998) | not checked | both **CC BY 3.0** | verified 2026-11-23 (PANGAEA license field); used offline for start geometry and area checks | PANGAEA 10.1594/PANGAEA.844983 (Patzelt 2015), 10.1594/PANGAEA.844984 (Kuhn et al. 2015) |
| Austrian Glacier Inventory GI 3 (2006), GI 4 (2015) | "GI 3 CC BY 3.0; GI 4 not found" | both **CC BY 3.0** | verified | PANGAEA 10.1594/PANGAEA.844985 (GI 3, Fischer et al.), 10.1594/PANGAEA.887415 (GI 4, Buckel and Otto), license field |
| RGI 7.0 via the Copernicus CDS (`insitu-glaciers-extent`, version `rgi_7_0`, vector) | NSIDC download needs an Earthdata login | CDS repackaging of RGI 7.0, licence **CC BY 4.0** (catalogue `license` field, DOI 10.24381/cds.553f1387); used by `pipeline/rgi_download.py` | verified 2026-11-23; shippable with attribution (RGI 7.0 Consortium 2023, doi:10.5067/f6jmovy5navz) | CDS catalogue entry, https://cds.climate.copernicus.eu/datasets/insitu-glaciers-extent |
| PANGAEA mass balance series (Hintereisferner 10.1594/PANGAEA.818898, Vernagtferner 10.1594/PANGAEA.854639) | not checked | **CC BY 3.0** (license field of each dataset) | verified; used offline for calibration and validation only, not shipped; attribution in `docs/validation.md` | PANGAEA dataset headers |
| Volume-area scaling constants | `V = 0.034 A^1.375` | unchanged; 10 km2 gives 0.81 km3 (test) | verified against `glacier.rs` doc and test | Bahr et al. 1997, J. Geophys. Res. 102(B9), 20355-20362 |

## 5. Data licences (`docs/research/data.md` section 12)

| Item | Finding | Status | Source |
|---|---|---|---|
| GPCC terms | the product pages state only "quote citation"; DataCite has no rights entry; the DWD legal notice says re-use of Open Data server content is permitted under CC BY 4.0 with source acknowledgement, third-party content excluded; DWD CDC terms (May 2024) also CC BY 4.0 | partial: CC BY 4.0 by the server-wide notice, no GPCC-specific licence statement | https://www.dwd.de/EN/service/legal_notice/legal_notice_node.html ; https://opendata.dwd.de/climate_environment/CDC/Terms_of_use.pdf |
| ISIMIP input licences | CC0 1.0 (DataCite rights): ISIMIP3a atmospheric (10.48364/ISIMIP.982724), hourly 3a, ISIMIP3b bias-adjusted (10.48364/ISIMIP.842396), CHELSA-W5E5, population, land use, land transition, wood harvesting, reservoirs-and-dams, fixed assets, GDP; CC0 plus CC BY-SA 4.0: N-deposition inputs; CC BY-SA 4.0 only: ISIMIP3b ocean input; ISIMIP2 secondary population: CC BY 4.0 | verified | DataCite API, https://api.datacite.org/dois/10.48364/ISIMIP.982724 and the prefix 10.48364 listing |
| GRanD / GDW | GDW v1 is CC BY 4.0 (technical documentation section 4.1, pre-release delta version of the document), with a request not to redistribute the data in whole in the original format elsewhere; the GRanD page states no licence, only a disclaimer; GRanD is superseded by GDW | verified for GDW; partial for GRanD | https://jeodpp.jrc.ec.europa.eu/ftp/jrc-opendata/GDW/GDW_TechDoc_v1_delta.pdf ; https://www.globaldamwatch.org/grand |
| HydroSHEDS v1 products | WWF licence agreement ("HydroSHEDS Version 1 - License Agreement", Appendix A of the v1.4 technical documentation, section 7.1): free for non-commercial and commercial use, but distribution only incorporated into Derivative Works, never stand-alone, end-user licence at least as protective, no reverse engineering. The legacy CC BY-NC 3.0 label (Stanford catalogue) contradicts it. HydroRIVERS and HydroBASINS licence files not opened | verified for core data; open for HydroRIVERS / HydroBASINS | https://data.hydrosheds.org/file/technical-documentation/HydroSHEDS_TechDoc_v1_4.pdf |

## Changes in code

- `lakes.rs`: irrigation provisional release corrected, test added; doc comments updated.
- `quality/river.rs`: FC defaults from DynQual table 1, `fc_attenuation_per_m`, test added.
- `quality/loads.rs`: FC emission 1.3e10 CFU.
- `quality/health.rs`: limited and basic RR 0.81 and 0.79, test added.
- `water_use/demand.rs`: gallon converter and Macknick test, doc comments.
- `snow.rs`, `glacier.rs`: citation fixes, delta-h test.
- `water_use/crop.rs`, `irrigation.rs`, `river_call.rs`: new (FAO-56 crop model, irrigation demand, river-aware prior appropriation); see `docs/modules/water-use.md`.

## 6. Quality chain data (2026-11)

| Item | Finding | Status | Source |
|---|---|---|---|
| HydroWASTE v1.0 licence | CC BY 4.0 | verified (figshare API record, licence field) | https://api.figshare.com/v2/articles/14847786 |
| ESA WorldCover 2021 v200 | CC BY 4.0 per the product page; tiles read as cloud-optimised GeoTIFF from the public bucket | stated by provider, not re-read in the legal text | https://esa-worldcover.org/en/data-access |
| Eurostat aei_pr_gnb | Eurostat reuse policy (CC BY 4.0); N and P balances per ha UAA for Austria 2000-2023 read through the dissemination API | verified (data read) | https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/aei_pr_gnb |
| OpenStreetMap (Geofabrik) | ODbL 1.0, share-alike: offline use only | stated by provider | https://www.openstreetmap.org/copyright |
| Sewer connection Austria | 96 % (2020) and 96.5 % (2025); Upper Austria 92.2 % (2024) | read in search summaries of BMLUK pages and the UWWTD Lagebericht 2026, reports not opened | https://www.bmluk.gv.at/themen/wasser/wasser-oesterreich/zahlen/Abwasserentsorgung.html |
| Nitrate in Ybbs at Amstetten | 8.28 mg/L mean 2015-2019 (49 samples, winter 9.02, max 21.71); Ybbstal groundwater body 26.9 mg/L | verified (PDF text, Tabelle 1 and groundwater table) | BML Nitratbericht 2024, Zusatzband Auswertungen |
| Road salt amounts | Innsbruck 3.8 t per road km and winter; ASFINAG 41,000 to 70,000 t per winter | press reports in search summaries, not primary | search results 2026-11 |
| UK IID2 incidence 0.27 per person-year | used to set the baseline incidence | recalled, not re-read | Tam et al. 2012, Gut 61, 69-77 |

