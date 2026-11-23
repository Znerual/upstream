# Research: "history plus perturbation" climate for a water-management strategy game

Scope: methods to keep observed (ERA5-like) weather as the backbone while computing how player actions (land use, dams, irrigation, groundwater, emissions, AI countries) change climate and weather.

Tagging: [V] = stated in a source I retrieved through web search (search returns a summary of the page, I did not read full PDFs, so numbers should be re-checked in the paper before you rely on them); [I] = my inference or engineering judgement, not found in a source. The URL after a claim is where it came from. Claims with no URL are [I].

Limits of this research: one pass of ~20 searches, no full-text reading. Several requested items were not found (see "Gaps" at the end).

---

## 1. Nudging and specified dynamics

**Spectral nudging (RCMs).**
- Introduced by von Storch, Langenberg and Feser (2000): it imposes time-variable large-scale states on a regional model, because boundary forcing alone steers the interior large scales only weakly; small scales stay free. The authors call it a "suboptimal and indirect data assimilation technique". [V] https://data.sca.uqam.ca/Documents/GEM/Spectral_Nudging/2000_vonStorch_Spectral_Nudging.pdf (and search summary of the same literature)
- Large-scale nudging strongly reduces divergence between ensemble members (Feser thesis, cited in the search result) and removes domain-position sensitivity (Miguez-Macho et al.). [V] https://hcdc.hzg.de/imperia/md/content/hzg/zentrale_einrichtungen/bibliothek/berichte/gkss_berichte_2005/gkss_2005_9.pdf
- A 2018 review (von Storch, Cavicchia, Feser, Li) covers the current state. [V] https://doaj.org/article/f132fe16281a4617a8c529502bd9c51a
- Whether spectral nudging still matters in small domains was tested by Schaaf, von Storch, Feser (2017). [V] https://pure.mpg.de/pubman/item/item_2481578_2/component/file_2492387/mwr-d-17-0087.1.pdf

**Nudging in GCMs with a perturbation (the "specified dynamics" variant).**
- Kooperman et al. (2012), CAM5: nudging pre-industrial and present-day aerosol runs to the same meteorology gave a more stable aerosol indirect forcing from 10 years than free-running runs, and the effect was statistically detectable over 68% of the globe (nudged) vs 25% (free). [V] https://www.pnnl.gov/publications/constraining-influence-natural-variability-improve-estimates-global-aerosol-indirect (summary: https://eesm.science.energy.gov/publications/technical-note-use-nudging-aerosol-climate-model-intercomparison-studies)
- Zhang et al. (2014): nudging can change the model's own climate (e.g. reduced ice cloud in CAM5); nudging only horizontal winds, not temperature, stayed closer to the free-running climate and is recommended for aerosol studies. [V] https://acp.copernicus.org/articles/14/8631/2014/acp-14-8631-2014.html
- A CESM land-model working group talk (Arctic grass vs shrub) compared coupled, land-only and nudged setups; the nudged one keeps circulation near the control while the land surface responds, "magnitude of coupled response with variability of land-only". It is a slide deck, not a peer-reviewed result. [V] https://www.cesm.ucar.edu/sites/default/files/2024-03/2024-cesm-lmwg-mlaguepptx.pdf
- Land-surface nudging in E3SM (EAMv2) improved temperature, OLR and precipitation biases. [V] https://egusphere.copernicus.org/preprints/2025/egusphere-4277/egusphere-2025-4277.pdf (as returned by search; check URL form)

**Land-use intercomparisons.**
- LUCID (Pitman et al. 2009): 7 models, prescribed SST/sea ice, 5-member ensembles of 31 years. Local summer cooling in 5 of 7 models, latent heat flux changes of either sign, few significant precipitation changes, no common remote impact; disagreement came from LCC implementation, crop phenology, albedo and evapotranspiration parameterisation. [V] https://researchers.mq.edu.au/en/publications/uncertainties-in-climate-responses-to-past-land-cover-change-firs/
- LUMIP (Lawrence et al. 2016): phase one idealised coupled and land-only runs, phase two historical impact and land-management mitigation; global-mean effect of land cover change is small but regionally deforestation can match or exceed greenhouse-gas-driven change. [V] https://gmd.copernicus.org/articles/9/2973/2016/

**Pros and cons.**
- Pro: nudged control and perturbed runs share the same synoptic weather, so the difference is low-noise and local land effects emerge from a few years or one ensemble [V for aerosol: Kooperman link above; I for land use].
- Con: nudging suppresses any circulation response (changed storm tracks, monsoon shifts, teleconnections) and nudging strength can bias the mean climate. I found direct evidence of mean-climate distortion [V, Zhang 2014 link] but no paper that quantifies the suppressed circulation response itself. That statement is [I]: it follows from the method, since the wind field is relaxed to a prescribed state.
- Consequence for the game: nudged runs are good for local-to-regional thermodynamic response (temperature, evapotranspiration, local convective rain), and bad for large-scale circulation response (including from emissions). Use a different method for the latter (section 2).

---

## 2. Pseudo-global warming, delta method, storylines, event attribution

**PGW.**
- Schär et al. (1996): impose thermodynamic changes on a realised atmospheric flow through initial and lateral boundary fields of an RCM; the first test used +2 K and more water vapour over Europe and gave a spatially differentiated precipitation increase consistent with ~16% domain-mean vapour increase. [V] https://gmd.copernicus.org/articles/16/907/2023/ (Brogli et al. 2023, citing Schär)
- Future = control + delta, delta = SCEN minus HIST from a separate projection. The temperature perturbation leaves the horizontal geopotential gradient on pressure surfaces untouched, so dynamic forcing is preserved. The delta has a seasonal cycle but no interannual variability. [V] same Brogli link.
- Brogli et al. (2023) provide PGW4ERA5 software and report that PGW results are closely comparable to traditional dynamical downscaling for most climatological variables. [V] https://gmd.copernicus.org/articles/16/907/2023/gmd-16-907-2023.pdf
- Implication: PGW4ERA5 is directly relevant, since it perturbs ERA5-driven runs. [I]

**Storylines.**
- Shepherd et al. (2018, Climatic Change 151, 555-571): storylines are physically self-consistent unfoldings of past events or plausible futures, an alternative to probabilistic ensembles that frames risk event-wise. (Note: Climatic Change, not Nature Climate Change.) [V] https://link.springer.com/10.1007/s10584-018-2317-9
- Fit to the game: the game world is literally one storyline (observed weather, conditioned on player-driven forcing). [I]

**Event attribution.**
- World Weather Attribution protocol (Philip et al. 2020): event definition, observational analysis, model evaluation, multi-model multi-method attribution, hazard synthesis, vulnerability/exposure. It is a probability-based approach, not a storyline method, and is built from observations plus model ensembles, not from perturbed forecasts. [V] https://ascmo.copernicus.org/articles/6/177/2020/
- Forecast-based attribution (Leach and colleagues, ECMWF IFS): run factual and counterfactual perturbed-initial-condition forecasts; counterfactuals change initial and boundary conditions (ocean temperature, CO2, atmospheric initial state); any statement is conditional on the predictable part of the event. [V] https://www.ecmwf.int/sites/default/files/special_projects/2022/spgbleac-2022-request.pdf
- Events: PNW heatwave, UK storm, Pakistan floods. [V] https://www.wcrp-climate.org/images/lighthouse-activities/EPESC/EPESC-LEADER_meeting2025/presentations/Session%20D-2-1.%20Leach.pdf

---

## 3. Chaos, divergence and signal-to-noise

- Midlatitude intrinsic predictability limit is about two weeks (Lorenz 1969; Charney 1966 error-doubling time ~5 days); Zhang et al. 2019 estimate that a 10x smaller initial error extends skill to ~15 days; operational skill is below 10 days; a 2025 preprint argues the limit is only modestly beyond two weeks. [V] https://www.psu.edu/news/research/story/predictability-limit-scientists-find-bounds-weather-forecasting and https://arxiv.org/html/2504.20238v2
- Therefore: an unconstrained perturbed run decorrelates from control weather after ~2 weeks (any perturbation, however small, acts like initial-condition noise). [I, follows from the above]. Day-by-day weather in a free-running perturbed run carries no information about "what would have happened" beyond that; only statistics (seasonal means, distributions) do.
- Getting a low-noise delta, options ranked by cost: (1) nudging control and perturbed runs to the same winds (shared synoptics, section 1); (2) ensembles (LUCID used 5 members x 31 yr; Kooperman used 10 nudged years); (3) multi-year averaging; (4) linear-response kernels fitted offline then applied cheaply [I].
- Warning from LUCID: even with 5 x 31 years, few significant precipitation changes and no robust remote effect. [V] https://researchers.mq.edu.au/en/publications/uncertainties-in-climate-responses-to-past-land-cover-change-firs/ So a precipitation delta from land use for a single season will have a signal below natural noise in most places. [I]

**Expected signal sizes (published, mostly single-model, sign uncertain).**
- Amazon-scale deforestation: meta-analysis of 96 simulations gives mean basin rainfall change -12 +/- 11% for full deforestation; present deforestation estimated to have cut annual basin rainfall by 1.8 +/- 0.3%. [V] https://eprints.whiterose.ac.uk/id/eprint/92755/1/spracklen15_et_al-Geophysical_Research_Letters.pdf
- Scale threshold: models suggest 30-50% forest loss threshold for severe regional drying; small patches may see local rainfall increases until they exceed ~50,000 km2, then decreases. This is from a magazine article summarising Lawrence and Vandecar, not the paper itself. [V, secondary] https://www.earthmagazine.org/article/deforestation-hangs-climate-out-dry/
- Local observations show tropical deforestation gives warmer, drier local conditions, and regional/global effects need models. [V] https://link.springer.com/article/10.1038/nclimate2430
- Irrigation: precipitation response is of mixed sign: Central Valley WRF increased precipitation over most of the domain, Saudi Arabia (3 RCMs) local decrease from cooling with more rain downwind, European REMO convection-permitting reduces precipitation, MCS study up to +65% local precipitation, Great Plains rain mostly downwind. [V] https://experts.illinois.edu/en/publications/impact-of-irrigation-over-the-california-central-valley-on-region/ , https://pure.iiasa.ac.at/id/eprint/17793/1/Lo_2021_Environ._Res._Lett._16_064049.pdf , https://www.pnnl.gov/publications/considering-irrigation-improves-simulated-mesoscale-convective-systems-and-low-level
- Irrigation cooling (surface air temperature) is much more robust than irrigation rain. [I, consistent with LUCID's latent-heat/temperature vs precipitation split]
- Reservoirs: Lake Nasser reduces precipitation in its own basin and raises it farther away; Three Gorges effects disputed; northern Quebec reservoirs: changes within internal variability and only ~2% added watershed evaporation. [V] https://link.springer.com/article/10.1007/s00704-016-2010-8 , https://publications.polymtl.ca/4945/1/2016_Irambona_Impacts_boreal_hydroelectric_reservoirs_seasonal.pdf
- Rule of thumb for the game: land and water-body effects on temperature and evaporation: robust, local, sub-degree to a few K; on precipitation: small relative to natural variability except for very large area changes, and sign depends on region. [I]

---

## 4. ML emulators

- ACE2 (Allen AI / GFDL): 450M parameters, 6-hourly, 1 degree, 8 vertical levels, trained on ERA5 or on a SHiELD AMIP run; forced by SST, sea ice, top-of-atmosphere insolation and CO2; run for 81 years (1940-2020) following ERA5 trends mostly via SST. No land component, only land skin temperature as a prognostic; conserves global moisture but not energy. [V] https://arxiv.org/html/2411.11268v1
- Implication: ACE2 can be run as a perturbation experiment through its forcings (change CO2 or SST), but land use is not an input variable. Land-use perturbations cannot be passed in without retraining with land-surface boundary fields as forcing. [I]
- NeuralGCM (Kochkov et al., Nature 2024): hybrid dynamical core plus learned physics; accurate 1-15 day forecasts and multi-decade climate runs with prescribed SST; realistic tropical-cyclone counts at 140 km. A precipitation variant trained on satellite data (Yuval et al., Sci. Adv. 2026) runs at 2.8 degrees and is stable for decades. [V] https://research.google/pubs/neural-general-circulation-models-for-weather-and-climate/ and https://www.ncbi.nlm.nih.gov/pmc/articles/PMC12778041/
- Nudging ML models: I found no paper doing nudging of ACE2, NeuralGCM or GraphCast. [I] It is technically simple for NeuralGCM (a dynamical core exists, add a relaxation term in the state), and for autoregressive ACE2 one could mix the ERA5 state into the prognostic variables at each step (a hand-built "nudge"), but this is untested. In particular, ACE2 conserves moisture only globally [V], so repeated state replacement may produce unphysical water budgets [I].
- Counterfactual use: AI forecast models were used for attribution by shifting initial conditions by pre-industrial or late-century warming signals (Pangu, GraphCast, FourCastNet, SFNO, 2017 Oroville Dam atmospheric river): AI models give weaker attribution than the dynamical pseudo-reality, linked to poor extrapolation, but >500-member AI ensembles gave significant results where a 20-member dynamical ensemble did not. [V] https://arxiv.org/abs/2409.11605v1
- AI-driven anticipated attribution with FourCastNet-v2 (Florence, Iberian heatwave, Ciaran): consistent thermodynamic signals. [V] https://arxiv.org/abs/2408.16433
- A 2026 EMS abstract reports moisture-related signals are robust across AI models for both storms; wind and circulation responses are model-dependent. [V] https://meetingorganizer.copernicus.org/EMS2026/EMS2026-209.html
- Land-use sensitivity in ML: I found no paper emulating the surface energy or water flux response to deforestation. The closest are vegetation-model emulators (LPJ-GUESS forest carbon, random forests/NN, 95% runtime reduction, but trained only on regrowth potential, no land-use change) and carbon-sink emulators (spatial R2 0.08-0.35). [V] https://gmd.copernicus.org/articles/18/4317/2025/ , https://arxiv.org/pdf/2504.09189
- Judgement: ML emulators are good for the thermodynamic, global-forcing part (CO2, SST pattern) and as cheap many-member ensembles; they are not trustworthy for land-use sensitivity today. [I]

---

## 5. Futures beyond the historic record

| Option | Realism of weather structure | Realism of trend | Risks | Rating |
|---|---|---|---|---|
| (a) Replay historic years, add warming deltas (PGW or quantile mapping) | Highest: real storms, real sequences | Good if delta scaled to player emissions + AI countries | Repeats; shifts not variance; no new extremes | Best default [I] |
| (b) Weather generator conditioned on climate state | Marginals ok, spatial/temporal structure weaker | Can follow nonstationary state | Needs calibration; loses ERA5 realism | Add-on for variability [I] |
| (c) Free-running emulator | Depends on model; ACE2 tracked 81 yr of trend under real SST | Needs SST/CO2 forcing scenario | Drift, conservation, no land inputs | Optional spice [I] |

- Delta method is documented as easiest and cheapest, and as carrying no interannual variability, so the variability must come from the replayed observed year. [V] https://gmd.copernicus.org/articles/16/907/2023/
- Conditioned generators: Yuan et al. (HESS 2021) apply RCM climate-change signals to the occurrence and intensity of a stochastic precipitation generator, keeping temporal structure and beating empirical quantile delta mapping on marginals; Nguyen et al. (ASCMO 2024) argue stationarity fails and generators must be climate-informed. [V] https://hess.copernicus.org/articles/25/5259/2021/ , https://ascmo.copernicus.org/articles/10/195/2024/ascmo-10-195-2024.pdf
- ACE2 held trends for 81 years under observed forcings. [V] https://arxiv.org/html/2411.11268v1. Whether it stays stable for hundreds of years or under strongly off-historical forcing: unknown, not tested in sources I found. [I]
- Recommendation: (a) as backbone, with the year order shuffled (resampling of whole years) to avoid replaying history in the same order [I]; add (b) for rainfall sub-seasonal variability if wanted.
- I did not find literature specifically on analogue-year resampling for this purpose.

---

## 6. Regional coupling options

**Dynamical RCMs.**
- COSMO-CLM: 2000 to >30000 node-hours per simulated year across 50 km to 2.8 km (2021 chapter); an earlier chapter reported 9 to 2000 node-hours. [V] https://econpapers.repec.org/RePEc:spr:sprchp:978-3-030-66792-4_32 and https://econpapers.repec.org/RePEc:spr:sprchp:978-3-319-68394-2_24
- 12 km North America CORDEX run ~4 days wall time per simulated year (on a HPC system). [V] https://egusphere.copernicus.org/preprints/2026/egusphere-2026-1638/egusphere-2026-1638.pdf
- A WRF forum post mentions ~30 h per simulated year for an unspecified regional setup. [V, anecdotal] https://forum.mmm.ucar.edu/threads/wrf-simulation-speed-common-sense.5189/
- Cost grows ~8x per halved grid spacing (2x2 horizontal, half time step). [I]
- Estimate for a 25-50 km country domain on a desktop with a consumer GPU: no source gives this. My rough guess: WRF/ICON-LAM CPU-only on a 16-32-core desktop would take many hours to about a day wall time per simulated year at 50 km, 3-8x that at 25 km. Not benchmarked. [I] Benchmark a one-month run before deciding.
- Domain years can be run in parallel only if initialised from driving data each year. [V] https://www.energy.ca.gov/sites/default/files/2022-09/20220907_CDAWG_MemoDynamicalDownscaling_EPC-20-006_May2022-ADA.pdf This matches the nudged-run idea (restart each year from ERA5). [I]
- GPU RCM: COSMO has a GPU version (the ETH crCLIM slide tabulates GPU vs CPU node configurations, cost per model year). [V] https://downloado.dwd.de/pub/DWD/Forschung_und_Entwicklung/ICCARUS2019/Monday/02Demory.pdf Consumer-GPU availability is [I]: unknown.

**Cheap statistical coupling (moisture recycling).**
- UTrack (Tuinenburg and Staal 2020): Lagrangian moisture tracking on ERA5; 70% of land evaporation rains down over land (62-74% by month), 51% of land precipitation originated from land evaporation; high-resolution monthly climatologies 2008-2017 exist and were released as a dataset. [V] https://essd.copernicus.org/articles/12/3177/2020/essd-12-3177-2020.html
- Precipitationsheds with historical land-use change: upwind land-use changes reduced P-E in wetland basins globally; a Three Gorges tracking study found most local precipitation decline from reduced upwind moisture. [V] https://www.doaj.org/article/8144492d7768406d933a8ac2eb233cdc and https://hess.copernicus.org/articles/22/5191/2018/hess-22-5191-2018.pdf
- WAM2layers v3 (Kalverla et al., GMD 2025): offline Eulerian two-layer tracking on reanalysis or climate-model output; forward (where evaporated water rains) and backward mode; two layers fix large errors of one-layer WAM in directional wind shear. [V] https://gmd.copernicus.org/articles/18/4335/2025/
- Limits: tracking is diagnostic (attributes existing rain to sources), so it assumes precipitation responds proportionally to moisture supply and ignores feedbacks in dynamics and cloud processes. [I] Inference: with a change dE in a source area, rainfall change downwind is approximately the fraction of that source in the target's precipitationshed times dE times an efficiency factor <= 1. [I]

---

## 7. Proposed "divergence engine"

Principle: observed weather is the immutable skeleton; the player's world is skeleton plus slowly varying, spatially smooth, seasonal-mean deltas. Day-to-day synoptic structure is never simulated as diverged, since after ~2 weeks it would decorrelate anyway [V predictability above; I for the design choice].

### 7.1 Field responsibility

| Field | Source | Perturbed? | Method |
|---|---|---|---|
| Synoptic sequence (storms, blocking, ENSO phase) | ERA5 of the replayed year | No (kept); large-scale circulation response from emissions is added via PGW-type delta only | Replay, optional year resampling beyond record |
| Temperature (2 m) | ERA5 + delta | Yes | Emissions: CMIP6-style PGW delta scaled by cumulative player+AI emissions; land use/irrigation/reservoir: kernel response from nudged RCM pairs |
| Humidity, evapotranspiration, soil moisture | ERA5-Land, recomputed with a land water balance | Yes | Game's own hydrology model fed by perturbed T/P/radiation; land cover changes the ET partitioning directly (this is the strongest, most robust effect) |
| Precipitation | ERA5 + delta (multiplicative, seasonal) | Yes, but damped | Thermodynamic scaling (Clausius-Clapeyron-like) from warming; recycling term from moisture-tracking kernels; no remote dynamic change from land use (LUCID: none robust [V]) |
| Wind/circulation | ERA5 | Only via global warming delta | Not perturbed by local actions |
| Radiation / cloud | ERA5 | Minor albedo effect | From land cover |

### 7.2 Components

1. **Frozen history ledger.** Each season, once shown, is written to an append-only store (all variables, with the delta version id). Past turns are never recomputed; saves hold it. [I]
2. **Emissions-driven global delta.** Player + aggregated AI countries emissions -> global-mean warming via a simple climate model (FaIR-type or an ACE2/NeuralGCM-based pattern scaling, [I] simple option) -> regional seasonal delta via pattern scaling of CMIP6 deltas, applied PGW-style to ERA5 (ties to PGW4ERA5 [V]). Cheap, runs per season.
3. **Local land-water response kernels (offline, built once).** Run paired nudged RCM experiments (control with historical land use, perturbed with e.g. -25%/-50% forest, +irrigation, +reservoir, +wetland, in several sub-regions) for a few representative years (wet, dry, normal), 3-5 members if affordable. Store seasonal delta maps as kernels per unit perturbation, per season and per sub-region. Reason: LUCID shows large ensembles are needed to see anything in rain [V], so do this one expensive step offline and ship the result with the game. At runtime the delta = sum of kernels x current land state (assuming linear superposition at moderate perturbations; saturation/threshold behaviour beyond ~30-50% forest loss [V secondary] needs a nonlinear term fitted from 2-3 perturbation levels [I]).
4. **Moisture recycling for rainfall.** Pre-compute UTrack/WAM2layers source-sink matrices from ERA5 for the country and neighbours (backward and forward modes). At runtime, a change in ET of source cells gives a precipitation change in sink cells. This also gives cross-border effects (neighbour AI countries) cheaply. [I design, tools V]
5. **Background heavy run (optional, per game year).** If a player-driven land state leaves the kernel's validity range (e.g. >60% change), run a nudged RCM pair (ICON-LAM, WRF or COSMO-CLM; spectral nudging or wind-only nudging [V Zhang 2014]) for the next year in the background at 50 km, restarted from ERA5 for that year, and refit the kernel for the next turns. Cost is a hard unknown (section 6). If too slow, drop it; the game works with the kernels.
6. **Hydrology in the game, not in the climate model.** River flow, groundwater, reservoir storage and irrigation withdrawals run in the game's own model, driven by the perturbed P, T, PET. This handles dam/reservoir effects (storage, evaporation loss) deterministically rather than via atmospheric response (which is mostly within noise [V, Quebec]).

### 7.3 Timing

- Per season (seconds): apply emissions delta + kernels + recycling to the next season's ERA5 fields; hydrology runs.
- Per game year (background, minutes to hours): refresh kernels if the state moved out of range; recompute future-season deltas.
- Offline (once, before release): kernel runs, CMIP6 pattern libraries, tracking matrices.

### 7.4 No retroactive changes

- Action at turn t affects weather only from season t+1 onward (physically: land cover takes effect after the action; practically: avoids re-computation). [I]
- Delta stored per season in the ledger; if a recomputation changes future-season deltas, only the unshown future is replaced. The shown past keeps the old version.
- Pre-computed seasons beyond the current one are "provisional": the UI shows a forecast with uncertainty, not as fact. [I]
- Random seed per game and year; no player-visible randomness redrawn on reload (seeded noise for weather-generator variants). [I]

### 7.5 Beyond the record

- Default: resample whole historic years (with random order, no repeat within N years), add the emission delta growing with time (option a). Add a weather generator only if the game needs sub-seasonal variance beyond the record (option b [V for methods]). Free-running ACE2/NeuralGCM as a "chaos mode" at most (option c [I]: needs SST and CO2 scenario, drift and conservation risk [V ACE2 properties]).

### 7.6 What this design deliberately does not claim

- It does not simulate how weather would have diverged day by day. It simulates how climatological conditions shift while the storm sequence stays historical. For a game this is acceptable and consistent with the storyline idea [V Shepherd]. Chaos-limited timing is hidden, not modelled [I].
- Remote and circulation effects of land use are not modelled, since models disagree [V LUCID].
- Local precipitation effects of reservoirs and irrigation have low confidence; the game should expose them as small and uncertain, with temperature and evaporation effects as the main player-visible consequences [I].

---

## Gaps and open items

- No source found for: ML emulator nudging; ML emulators of land-use climate response; analogue-year resampling for futures; cost per simulated year of a 25-50 km WRF/ICON-LAM domain on a gaming PC; Prein et al. (2017) was not retrieved. These parts are [I] or marked unknown.
- Kooperman and Zhang findings are aerosol-focused; transferring them to land-use studies is [I].
- Lawrence and Vandecar details (the 50,000 km2 threshold) come through secondary coverage. Read the paper before using numbers.
- Next steps: (1) fetch and read Brogli 2023 and PGW4ERA5 code; (2) benchmark ICON-LAM or WRF 50 km on your desktop for one month; (3) read Lawrence and Vandecar and Spracklen 2015 in full; (4) test wind-only nudging in NeuralGCM or a hand-nudged ACE2.
