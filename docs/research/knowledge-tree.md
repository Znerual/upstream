# Research notes: a knowledge tree for a water-management strategy game

Scope: real history and capability of hydrometeorological monitoring and prediction, as input for a research tree where knowledge level sets the detail and uncertainty of a seasonal forecast preview.

Method and honesty note: this was built from web search result summaries plus my own background knowledge. I did not open every primary page in full. Tags: **[V]** = the cited URL's search summary states the claim; **[I]** = inferred, from memory, or a game-design proposal (no URL, or the URL only supports part). Numbers tagged [I] should be checked before they go in a design doc. Costs for most technologies are not in the sources found and are [I] order-of-magnitude figures.

---

## 1. Monitoring technologies

| Technology | What it measures / history | Cost (order of magnitude) | Coverage |
|---|---|---|---|
| Rain gauge | Point rainfall; oldest instrument class [I] | Tens to hundreds of USD per gauge; main cost is the observer [I] | Point; needs a dense network [I] |
| Stream gauge + rating curve | Stage converted to discharge by a rating curve built from manual flow measurements. USGS: about 10,000 USD per full-record US station, 800-1,250 USD/yr operation, plus 500-1,250 USD/yr office processing (dated, US) [V] https://pubs.usgs.gov/publication/70247303 | ~10^4 USD build, ~10^3 USD/yr [V as above] | Basin outlets and key points |
| Lake/reservoir level gauge | Stage, converted to storage via a stage-volume curve [I] | 10^3-10^4 USD [I] | Single water body |
| Groundwater monitoring wells | Water level in a well; Jasechko et al. 2024 used 170,000 wells in 1,693 aquifer systems covering about 75% of global withdrawals, found declines over 0.5 m/yr widespread, accelerating in 30% of regional aquifers [V] https://www.ucl.ac.uk/mathematical-physical-sciences/news/2024/jan/global-groundwater-levels-declining-rapidly-they-can-recover | Drilling 10^3-10^5 USD per well depending on depth [I] | Sparse, point data in aquifers [I] |
| Evaporation pan | Open-water evaporation proxy, converted by a pan coefficient [I] | 10^2-10^3 USD [I] | Point |
| Weather stations / synoptic network | Temperature, humidity, wind, pressure, rain; global exchange over WMO's World Weather Watch (1963) [I] | 10^3-10^5 USD per automatic station [I] | National to global |
| Weather radar | Rainfall in the area around the radar. US NEXRAD (1988, 159 sites) replaced WSR-57/WSR-74 non-Doppler radars; network cost almost 1 billion USD; data voids in the western US [V] https://wikipedia.com/wiki/NEXRAD https://www.nationalacademies.org/read/9642/chapter/2 | ~10^6-10^7 USD per radar [I] | ~100-250 km radius per radar [I] |
| Radiosondes | Vertical profiles of temperature, humidity, wind, launched twice daily at fixed sites; main input to NWP [I] | Consumables, ~10^2 USD per launch [I] | ~800 sites globally [I] |
| Landsat / MODIS / Sentinel-1,2 | Surface water extent, irrigated area, snow cover. Landsat began 1972 [I]. Sentinel-1/-2 free data enable reservoir mapping; Sentinel-1 radar works through cloud [V] https://link.springer.com/article/10.1038/s41598-022-17074-6 | Free data; analysis cost only [I] | Global, 5-16 day revisit [I] |
| TRMM / GPM / IMERG | TRMM ran 1997-2015; GPM core launched Feb 2014; IMERG is 0.1 degree and 30 minutes, near-global, merging about a dozen satellites [V] https://gpm.nasa.gov/data/directory https://climatedataguide.ucar.edu/climate-data/trmm-tropical-rainfall-measuring-mission | Free data | Global |
| SMAP / SMOS | Soil moisture in the top few cm; SMAP launched Jan 2015 [V] https://podaac.jpl.nasa.gov/highlights/Log.html (depth detail [I]) | Free data | Global, 2-3 day revisit [I] |
| GRACE / GRACE-FO | Total water storage change. GRACE launched 17 Mar 2002, GRACE-FO 22 May 2018 [V] https://podaac.jpl.nasa.gov/GRACE-FO. Footprint about 150,000-200,000 km2 (a rule of thumb, correction-scheme dependent); a 63,000 km2 catchment resolvable at 2 cm error in one analysis [V] https://www.mdpi.com/2072-4292/10/6/852/htm https://www.wateronline.com/doc/paper-cautions-against-oversimplified-interpretation-of-grace-groundwater-data-0001. It cannot separate groundwater from soil and surface water without models [I] | Free data | Region-scale only |
| SWOT | Launched 16 Dec 2022; rivers wider than 100 m, lakes over 250 m x 250 m; height about 10 cm for water bodies over 1 km2, slope 1.7 cm/km [V] https://cnes.fr/en/projects/swot https://earthdata.nasa.gov/s3fs-public/2025-06/arset-swot-part1-qa.pdf | Free data | Global, intermittent revisit [I] |
| Water-quality labs and sensors | Salinity, nitrate, pathogens; Danube TNMN is a transnational water-quality network [V] https://icpdr.org/tasks-topics/tasks/flood-risk-management/icpdr-launches-danube-hydrological-information-system | Lab 10^5-10^6 USD; sensors 10^3-10^4 [I] | Point |
| Isotope tracing (3H, 14C, noble gases) | Groundwater age; separates old fossil water from recharge [I] | ~10^2-10^3 USD per sample [I] | Per sampled well |
| Pumping tests | Aquifer transmissivity and storativity at one well [I] | 10^4-10^5 USD per test [I] | Local, radius of influence |
| Geophysical surveys (ERT, airborne EM, seismic) | Aquifer geometry and salinity [I] | 10^5-10^6 USD per survey [I] | Regional, if airborne |

Network health matters for gameplay: the number of gauges reporting to global open datasets has declined for four decades; GRDC archive counts rose until about 1980 then fell, partly an artefact of reporting lag [V] https://www.sesync.org/research/tracking-pulse-earths-fresh-waters https://wmo.int/node/25271. WMO reports over 2,200 long-record US stream gauges lost between 1980 and 2005 even though total count stayed flat [V] https://wmo.int/node/25271. Game mechanic: networks decay unless maintained.

## 2. Prediction capability and skill

- **NWP**: skill improved about one day of useful lead per decade over 40 years; the Nature review (Bauer, Thorpe, Brunet 2015) names observations, physics, supercomputing and ensembles as the four pillars [V] https://wmo.int/node/25326 https://www.doi.org/10.1038/NATURE14956. Thorpe's abstract puts useful global forecasts at about 2 days in the early period and nearly 1 week now [V] https://w2w.meteo.physik.lmu.de/seminars/thorpe_lmu_abstract.pdf.
- **AI weather models**: GraphCast beat ECMWF HRES on 89.3% of 2,760 targets (Science abstract) and makes a 10-day forecast in under 60 s [V] https://deepmind.google/discover/blog/graphcast-ai-model-for-faster-and-more-accurate-global-weather-forecasting/. ECMWF made AIFS Single operational in Feb 2025 and AIFS ENS on 1 Jul 2025, with gains up to about 25% over IFS ENS, mainly upper air [V] https://www.ecmwf.int/en/about/media-centre/news/2025/ecmwfs-ensemble-ai-forecasts-become-operational.
- **Flood forecasting (GloFAS)**: skill defined as the maximum lead time (up to 30 d) with CRPSS above 0.5; v4 median CRPSS against persistence decays to about 0.6 by day 21; older v2 work gave global median CRPSS 0.78 at 3 d and 0.47 at 10 d, with no or negative skill at long lead in tropical Africa, the western South American coast and snow-dominated catchments [V] https://global-flood.emergency.copernicus.eu/technical-information/glofas-skill https://confluence.ecmwf.int/spaces/CEMS/pages/450756955/GloFAS+v4+forecast+skill https://hess.copernicus.org/articles/27/1/2023/. EFAS is the European sibling [I].
- **Operational streamflow ensembles**: NOAA HEFS forced by GEFS precipitation extended the skilful horizon for significant events by 1-3 days over 72-h QPF-only forcing; in Idaho snowmelt basins skill scores exceeded 0.6 to 7 days [V] https://repository.library.noaa.gov/view/noaa/59892/noaa_59892_DS1.pdf. Skill is modulated by snow fraction [V same]. Seasonal US water-supply forecasts show little or no improvement over time [V same search, secondary summary of a PNW study].
- **Seasonal / ENSO**: Cane-Zebiak coupled model gave the first real-time forecast of El Nino, 1986-87, issued autumn 1985 [V] https://dx.doi.org/doi:10.1038/321827a0 https://iridl.ldeo.columbia.edu/maproom/ENSO/New/canezebiak.html. Barnett et al. report three model classes predicted 1986-87 at 3-9 month lead [V same search]. NMME hindcasts for 1982-2015 reach 9-12 month leads [V] https://link.springer.com/doi/10.1007/s00382-017-3603-3. Correlation about 0.5 is treated as useful [V] https://www.climate.gov/comment/1992. A 2012-2014 review found 7-month-lead forecasts of little use in that period [V same URL]. Spring-barrier: forecasts from northern spring have lowest skill [V] https://core.ac.uk/download/161440192.pdf (as summarised in the search).
- **Seasonal precipitation**: skill highest in tropics and humid regions, solid in semi-arid rainy season but weak in dry months [V] https://essd.copernicus.org/articles/18/5259/2026/. SEAS5 tercile skill over the Greater Horn of Africa is negative at most grid points for MAM and JJAS but positive in OND [V] https://www.ecmwf.int/sites/default/files/elibrary/2019/18906-seasonal-forecast-skill-over-greater-horn-africa-verification-atlas-system-4-and-seas5-part12.pdf. Extratropical precipitation skill is low [I].
- **Drought early warning**: FEWS NET created 1985 by USAID after East and West African famines, renamed 2000 [V] https://en.wikipedia.org/wiki/Famine_Early_Warning_Systems_Network; a 2021 independent study reportedly found projections accurate in about 84% of cases [V same, secondary]. Funk et al. 2019 BAMS reviews 30 years [V] https://www.usgs.gov/publications/recognizing-famine-early-warning-systems-network-over-30-years-drought-early-warning. Offline mid-2025 after stop-work orders, resumed June 2025 [V same Wikipedia]. Game use: an event risk, a funded warning network can be interrupted.
- **Climate projections**: IPCC's likely equilibrium climate sensitivity range stayed 1.5-4.5 C from Charney 1979 through AR5 (AR4 said 2.0-4.5), then AR6 (2021) narrowed it to 2.5-4 C [V] https://www.metoffice.gov.uk/research/news/2020/new-science-shows-global-warming-unlikely-to-be-small. First IPCC report was 1990 [I].

## 3. Institutions and data sharing

- **WMO data policy**: Resolution 40 (1995) for weather data, Resolution 25 (1999) for hydrological data "free and unrestricted", Resolution 60 for climate; consolidated into the Unified Data Policy (Res. 1, 2021) with Core (shall exchange) and Recommended (should exchange) categories [V] https://community.wmo.int/resolution-40 https://old.wmo.int/extranet/pages/prog/hwrp/documents/Resolution_25.pdf https://wmo.int/wmo-unified-data-policy-resolution-res1. WMO itself dates from 1950 [I].
- **Mekong**: China's 2002 arrangement gave rainy-season daily upstream discharge and rainfall; in 2020 it agreed to year-round data from two Yunnan stations plus notice of unusual water level changes, after downstream drought in 2019-20 and suspicion about dams [V] https://www.rfa.org/english/news/china/pledges-08242020185639.html. Dam operating data and storage levels remain unshared apart from notices of major changes; MRC/LMC study recommends near-real-time sharing [V] https://dialogue.earth/en/water/lack-data-dam-activity-mars-mekong-governance-efforts/. This is the model for the "upstream neighbour" mechanic.
- **Danube**: ICPDR approved the Danube Hydrological Information System (DanubeHIS) in Dec 2023; data converted to a common format (WaterML 2.0) and pooled from national providers; a data policy was being drafted [V] https://icpdr.org/tasks-topics/tasks/flood-risk-management/icpdr-launches-danube-hydrological-information-system. The convention is dated 1994 [I]; the link between it and flood data exchange was not found.
- **Value of services**: World Bank says at least 3 USD of benefit per USD invested in hydromet, and 13 USD billion annual asset losses saved in Africa [V] https://www.worldbank.org/en/news/feature/2017/09/12/improving-weather-forecasts-can-reduce-losses-to-development-in-africa; a GFDRR brief gives benefit-cost 1:3 to 1:15 [V] https://www.gfdrr.org/sites/default/files/publication/1517998_GENEVA_Brochure_FINAL.pdf; Africa Hydromet Program first phase about 600 million USD for 15 countries [V] https://www.worldbank.org/en/results/2017/12/01/hydromet. Early warning: 24 h notice cuts damage 30% (Global Commission on Adaptation, via UN/WMO); tenfold return per WMO, up to 15:1 per another WMO brochure [V] https://wmo.int/ru/node/25761 https://www.un.org/sites/un2.un.org/files/2025-12-02-fast-facts/EarlyWarnings_FastFacts.pdf. Benefits come mostly from better forecasts of extremes [V] https://gfdrr.org/en/node/10259. I did not retrieve the specific BCR table in the 2018 State of Hydrological Services report (https://www.gfdrr.org/sites/default/files/publication/state-of-hydrological-services_web.pdf); read it before fixing game numbers.

## 4. Uncertainty sizes for the preview

| Quantity | Typical uncertainty | Source |
|---|---|---|
| Discharge from a rating curve, stable site, median flow | 95% width 3-17% | [V] https://pubs.usgs.gov/publication/70169002 (Kiang et al., via search summary) |
| Discharge, extrapolated high flow or unstable low-flow control | 28-200% | [V] same |
| 500 UK stations | widths 10-397%; over 80% of stations under 40% at mean and high flows | [V] https://www.ncbi.nlm.nih.gov/pmc/articles/PMC4755227/ |
| Salt-dilution gauging | about +-5% | [V] https://www.frontiersin.org/journals/water/articles/10.3389/frwa.2023.1323139/full |
| Streamflow forecast, 1-10 d, global median CRPSS | 0.78 at 3 d, 0.47 at 10 d (relative to persistence) | [V] https://hess.copernicus.org/articles/27/1/2023/ |
| Streamflow forecast, 3 weeks | median CRPSS about 0.6 (v4, vs persistence; different benchmark) | [V] ECMWF GloFAS v4 page above |
| GRACE-only groundwater storage | Only above about 150,000-200,000 km2; no separation of groundwater without ancillary data | [V] URLs in section 1 |
| Groundwater storage with no wells | Not quantified in sources found. Proposed game value: +-50% or worse on trend [I] | |
| CMIP6 regional precipitation | Model response is the largest uncertainty at all horizons; high agreement means at least 80% of models share sign; in southern Africa's main rainy season models disagree on sign and magnitude | [V] https://www.ipcc.ch/report/ar6/wg1/figures/chapter-8/figure-8-23/ https://link.springer.com/10.1007/s41748-020-00161-x |
| CMIP6 internal variability | Single realisations per model mix model spread and internal variability | [V] https://doaj.org/article/ad7f8a9bfc8d4e47acaa631482a859fd |

Gap: I found no clean "percent per degree" CMIP6 spread number; the game should use sign agreement (high/low) plus a plume that scales with horizon and region [I].

---

## 5. Proposed knowledge tree (30 nodes, 5 tiers)

Conventions [I]: costs in "budget units" where 1 unit = a season of a small ministry's discretionary budget; time in seasons (turns). `Band` = multiplier on the width of the forecast preview's uncertainty band for the named quantity (1.0 = the "probably enough water" baseline). Tiers roughly follow real chronology but are gated by capability, not date. Every node can decay if maintenance is skipped (see section 1).

### Tier 0: Baseline
- **0. Anecdote and expert opinion.** Prereq: none. Free, 0 turns. Reveals: one line, "probably enough water for the next years". Band 1.0 on everything; no numbers shown.

### Tier 1: Point observation (historical scale: 19th to early 20th century instruments)
1. **Rain gauge network.** Prereq 0. 1 unit, 2 turns. Reveals: seasonal rainfall totals vs normal in briefing. Narrows past-rainfall band; no forecast change. Based on rain gauges.
2. **Weather stations and synoptic reporting.** Prereq 1. 2 units, 3 turns. Reveals temperature and a current-conditions panel. Enables NWP data later. WMO World Weather Watch.
3. **Lake and reservoir level gauges.** Prereq 0. 1 unit, 2 turns. Reveals current storage in numbers. Storage band 1.0 to 0.4.
4. **Stream gauges.** Prereq 0. 2 units, 3 turns. Reveals river flow at main outlets. Flow band 1.0 to 0.5.
5. **Rating-curve campaigns (gauging crews).** Prereq 4. 1 unit, 2 turns, ongoing upkeep. Cuts discharge error from 40%+ to about 10-15% [I from 3-17% stable, up to 200% extrapolated]. Flow band 0.5 to 0.3.
6. **Groundwater monitoring wells.** Prereq 0. 3 units, 4 turns, scales with number of aquifers. Reveals aquifer level trends; first appearance of "aquifer falling 0.5 m/yr" warnings. Groundwater band 1.0 (no wells) to 0.5.
7. **Evaporation pans.** Prereq 2. 1 unit, 2 turns. Reveals evaporation losses from reservoirs; turns heat into a visible water loss in the briefing.

### Tier 2: Networks and national service (mid-20th century)
8. **National hydromet service (NMHS).** Prereq 2, 4. 3 units, 6 turns, recurring cost. Unlocks staff slots, data archive, decay protection for nodes 1-7. Based on national services under WMO (founded 1950 [I]).
9. **WMO data exchange membership.** Prereq 8. 1 unit, 2 turns. Imports neighbouring-country synoptic data and global NWP output. Enables 1-3 day forecast for temperature and rain. Short-term rain preview appears; Band for this season 0.8. WMO Res. 40/25/Unified Data Policy.
10. **Radiosonde station.** Prereq 9. 3 units, 4 turns. Improves local NWP initial conditions; cuts 3-day rain band by about 10% [I].
11. **Weather radar.** Prereq 9. 6 units, 8 turns, high upkeep. Reveals rain-event detail and flash-flood warning with hours of lead; flood-event band 0.7. NEXRAD-type network.
12. **Water-quality laboratory.** Prereq 8. 3 units, 4 turns. Reveals salinity, nitrate, pathogens as usable-supply fraction (not just volume).
13. **Hydrological model for operations.** Prereq 5, 8, 3. 3 units, 6 turns. Converts rain forecast into flow and storage forecast; storage/flow band for 1-4 weeks 0.4 to 0.3. Based on operational models behind GloFAS/EFAS/HEFS.

### Tier 3: Space and sub-surface (1970s-2010s)
14. **Landsat/Sentinel surface-water mapping.** Prereq 8. 2 units, 3 turns, free data plus analysts. Reveals lake and reservoir area, irrigated area; checks unreported neighbour reservoirs. Based on Landsat (1972 [I]), Sentinel-1/2.
15. **Satellite precipitation (TRMM/GPM/IMERG).** Prereq 8. 2 units, 3 turns. Fills rain-gauge gaps; reveals upstream rainfall including in foreign territory. Rain band 0.9 to 0.7 in gauge-poor regions.
16. **Soil-moisture satellites (SMAP/SMOS).** Prereq 15, 13. 2 units, 4 turns. Reveals soil wetness; raises runoff forecast skill and agricultural drought signal. Runoff band x0.85.
17. **GRACE-class gravimetry.** Prereq 6 or 14. 3 units, 5 turns, needs an analyst team. Reveals national or regional total water storage trend; groundwater band 1.0 to 0.7 for large aquifers only (over about 150,000 km2); small countries get little.
18. **SWOT-class altimetry.** Prereq 14. 3 units, 5 turns. Reveals river height and slope for wide rivers and lakes, including upstream; unlocks independent verification of neighbour reservoir releases. Band for storage in foreign reservoirs 0.4.
19. **Isotope tracing of groundwater age.** Prereq 6. 2 units, 4 turns. Reveals fossil vs renewable share; changes the briefing from "level" to "recharge vs mining". Groundwater band to 0.5.
20. **Pumping tests and aquifer characterisation.** Prereq 6. 3 units, 5 turns. Reveals aquifer storage capacity and yield; groundwater band 0.5 to 0.35.
21. **Geophysical surveys.** Prereq 20. 5 units, 8 turns. Reveals aquifer geometry and saline intrusion risk; groundwater band to 0.25 in surveyed aquifers.

### Tier 4: Forecasting systems (1980s onward)
22. **Numerical weather prediction access (regional ensemble).** Prereq 9, 10. 4 units, 6 turns, compute upkeep. Reveals 7-10 day rainfall with probability; days-ahead band halves. Based on ECMWF-type ensemble NWP; roughly one extra day of usefulness per decade (use as tech-year scaling).
23. **Flood forecasting system (EFAS/GloFAS-style).** Prereq 13, 22. 4 units, 6 turns. Reveals flood/low-flow probability to about 10 days, longer for large slow rivers (CRPSS 0.5 horizon about 2-4 weeks in good basins, none in snow or tropical-Africa-like basins). Flow band 0.3 to 0.2.
24. **ENSO monitoring and seasonal outlook.** Prereq 22, 2. 4 units, 8 turns. Reveals a seasonal wetter/drier tercile outlook, strong in ENSO-teleconnected regions (tropical and semi-arid rainy seasons), weak elsewhere. Uses Cane-Zebiak-lineage coupled models and NMME. Band per country: tropics 0.7, midlatitude 0.95. Spring barrier.
25. **Seasonal streamflow and water-supply forecasts.** Prereq 24, 13. 3 units, 6 turns. Reveals next-season reservoir inflow range; snow-fed countries gain most; note skill has plateaued [V]. Inflow band 0.7 in snow basins.
26. **Drought early warning system (FEWS NET-style).** Prereq 24, 15, 16. 4 units, 8 turns. Reveals food and water stress risk 3-6 months out as event warnings; vulnerable to funding interruption (event card).
27. **AI weather models.** Prereq 22. 2 units, 3 turns (cheap compute, needs skilled staff). Adds about 1-2 days of useful skill at low running cost and an ensemble option; extends days-ahead band reduction by about 15% [I from GraphCast 89.3%, AIFS ENS up to 25%].

### Tier 5: Climate and diplomacy
28. **Regional climate downscaling and CMIP6 ensembles.** Prereq 22, 8. 5 units, 10 turns. Reveals multi-decade plume with agreement flags (80% sign agreement rule); shows low-agreement regions honestly. Long-horizon band narrows only slightly (model spread dominates).
29. **Greenhouse-gas attribution and scenario module.** Prereq 28. 3 units, 6 turns. Adds scenario sliders (emissions pathway); shows that scenario spread is small near term and grows later, while model spread dominates throughout. Based on IPCC assessments from 1990 [I] and the sensitivity range narrowing to 2.5-4 C in AR6 [V].
30. **Transboundary data-sharing treaty.** Prereq 8, 18. 2 units, 4 turns plus diplomacy cost. Real-time upstream gauge and dam data; Mekong-style limited vs Danube-style full sharing as two tiers (daily gauge data; reservoir operations). Unlocks upstream flow band 0.3 and early warning of releases; failure to agree leaves dependence on SWOT/Landsat inference. Value check: 3 to 15 USD benefit per USD in the literature gives a design target for the payoff.

### How the preview should use the tree
- Briefing shows, per quantity (rain, flow, storage, groundwater, evaporation, quality), a median plus a band whose width = baseline width x product of the `Band` multipliers of owned nodes (floor at 0.15 so no knowledge level is perfect).
- Horizon logic: weather nodes (22, 27) fix what is visible at 1-2 turns ahead; seasonal nodes (24-26) fix 1-3 turns ahead with tercile probabilities; climate nodes (28, 29) fix 10+ years as plumes with agreement flags.
- Unexamined nodes show text only ("probably enough water"); the first numeric reveal is the point of the tree.
- Maintenance and shocks: gauge networks decay (see section 1), funding-driven warning outages (FEWS NET 2025), and unshared dam data (Mekong) are all real events to model.
- Open items before fixing numbers: per-station radar/gauge costs from the World Bank "Charting a Course" report (https://openknowledge.worldbank.org/handle/10986/38071), the State of Hydrological Services BCR table, a quantified CMIP6 percent spread, and a source for groundwater storage uncertainty without wells.
