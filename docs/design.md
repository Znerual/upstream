# Upstream: design draft 4

Draft 4 adds the decisions of round 3 to draft 3, which merged the round-2 decisions with
seven research reports in `docs/research/`:

- `research/games.md`: comparable games and design lessons
- `research/models.md`: simulation components
- `research/data.md`: datasets and licences
- `research/divergence.md`: history-plus-perturbation methods
- `research/quality.md`: water quality, lakes, treatment, health
- `research/knowledge-tree.md`: monitoring and forecasting history, 30-node tree
- `research/languages-runtime.md`: model languages, runtime cost, Rust feasibility

The reports carry the sources. Most rest on search summaries and abstracts, not full-paper
reads; numbers must be checked against primary sources before they become game constants.

## 1. Pitch

You lead a real country that shares rivers, aquifers and rain with its neighbours. Keep
every citizen supplied with safe drinking water. The weather is the real historic weather;
your decisions, your neighbours' decisions and the world's emissions make it diverge.

Design target: a scientifically grounded simulation under the hood, shown through a
readable top-down low-poly map. Every outcome is traceable to its causes.

## 2. Decisions taken

| Topic | Decision |
|---|---|
| Turn | One season; four turns per year |
| Map | Real geography, top-down, abstract low-poly; models for rivers, lakes, buildings |
| Weather | Starts in a historic year and follows observed weather; deviation computed from player and world actions |
| Knowledge | Research tree; briefing and preview detail depend on knowledge level |
| Laws | Rules with parameters, delay, enforcement level, interest groups for and against |
| Players | Single-player first, AI neighbours |
| Realism | As scientifically based as possible; real simulation underneath |
| Language | Rust for the game-time simulation (see section 6) |
| Name | Upstream; repo `~/Code/Privat/upstream` |
| First country | Austria, in the Danube basin |
| Simulation domain | Player country at 5 km, rest of the basin at 10 to 25 km, globe only through the global temperature and ocean layer |
| Campaign start | 1950 |
| Technology dates | Each technology has a real earliest year; it appears suddenly as an opportunity, and the player decides whether to invest |
| Weather after the record | Simulated, not resampled (section 5.1) |
| Front end | Godot with godot-rust (gdext); simulation in a separate, engine-independent Rust crate |
| Licence policy | No GPL or non-commercial code or data inside the game; such tools only offline |
| First milestone | Rust simulation v0 for one Austrian catchment, validated against observed discharge |

## 3. Game loop

### 3.1 Time structure

| Layer | Length | Content |
|---|---|---|
| Sim step | 1 day (hydrology), sub-daily where needed | Rain, snow, evaporation, runoff, recharge, routing, quality |
| Turn | 1 season | Briefing, decisions, then the season animates on the map |
| Year | 4 turns | Budget, background model runs, annual report |
| Term | 4 to 5 years | Election or legitimacy check, treaty renewals |
| Era | Decades | Climate drift, infrastructure ageing, summits, technology availability |

Seasons are always four turns, but named and themed by local climate: temperate
spring/summer/autumn/winter; Nile flood and dry phases; monsoon pre/main/post.

### 3.2 The season turn

1. **Briefing.** What the player knows, at the precision their monitoring network and
   research allow (section 4). Early game: one sentence. Late game: stocks, quality,
   forecasts with bands, the Day Zero countdown.
2. **Decide.** Place and upgrade buildings on the map, pass or change laws, set budget,
   act in diplomacy. Each proposal shows the **preview ghost**: expected effect with an
   uncertainty band whose width and horizon depend on knowledge level.
3. **Simulate.** The season plays out on the map: rain, snow, river levels, lake colour,
   well levels, construction progress. Thresholds pause the animation.
4. **Consequences.** Season report: water-balance diagram per basin, decomposition panel
   for every crisis, click-through "why" tracer from a dry tap or a sick district back to
   causes. Predicted vs actual for every law past its delay.

### 3.3 Seasonal themes (temperate example)

| Season | Challenges | Opportunities |
|---|---|---|
| Spring | Snowmelt floods, fertiliser runoff, planting decisions | Recharge, reservoir filling |
| Summer | Peak demand, heat, low flow and poor dilution, algal blooms, stratified lakes | Construction on dry ground, tourism revenue |
| Autumn | First-flush contamination after first heavy rain, harvest water demand | Refill, budget and law session |
| Winter | Road salt, frozen pipes, snowpack uncertainty | Main recharge, construction window, maintenance |

### 3.4 Signature mechanics

1. **Fog of knowledge.** The true simulation state is hidden. The player sees measured
   values only. Monitoring stations (gauges, wells, weather stations, radar, labs) are
   buildings on the map; placement matters.
2. **Groundwater as a hidden bank account.** Response times from years to millennia.
   Overdraft shows late: dry wells, irreversible subsidence, dead springs, seawater intrusion.
3. **Quality, not only quantity.** Summer blooms, first flush, nitrate arriving decades
   after fertiliser, arsenic and fluoride in new wells, cholera risk in wet seasons with poor
   sanitation.
4. **Green and blue water.** Forests and wetlands act mainly locally: cooler, more
   evaporation, flood buffer, recharge, filtering. Their effect on rain downwind is modest and
   uncertain; the game shows it with its uncertainty, not as a strong lever.
5. **Greenhouse gases.** Warming raises evaporation demand, shifts snow to rain, intensifies
   extremes. Global emissions are a public-goods problem with all countries.
6. **Upstream/downstream asymmetry** and **data as diplomacy**.
7. **Virtual water** through food trade.
8. **Supply portfolio** with stranded-cost risk (desalination, reuse).
9. **Laws as rule systems** with parameters, delay, enforcement, interest groups; repeal
   with credibility cost.

### 3.5 Player levers

- **Buildings:** dams, reservoirs, wells, pipelines and transfers, water treatment plants
  (treatment train levels), wastewater plants, sewers, desalination, reuse, managed aquifer
  recharge, leak repair, monitoring stations, research institutes.
- **Land:** zoning brush (forest, wetland, crop type, city), buffer strips, drainage bans,
  peatland rewetting.
- **Laws:** allocation model and priorities, environmental flows, tariffs, pumping quotas
  and fees, fertiliser rules, road salt rules, building codes; zoning laws (building ban in
  flood zones, groundwater protection zones, settlement boundaries, land-take cap with retention
  areas; `modules/zoning.md`).
- **Energy and emissions:** generation mix, carbon price.
- **Knowledge:** research tree (section 4).
- **Diplomacy:** section 3.7.
- Status (2026-12-20): zoning laws (`modules/zoning.md`). The building ban in flood zones keeps the
  growth out of the 30- or 100-year zone: a ban from 1960 leaves Austria with 18 % fewer people in the HQ100 zone
  in 2023 and a 13 % lower expected flood damage. The groundwater protection zones cut the nitrogen surplus over the
  recharge areas of the public intakes, and their tap effect is small in the lumped groundwater box. After the
  record the new households take new building land, allocated by a rule fitted on CORINE 1990-2006 (R2 0.35 on
  2006-2018); settlement boundaries steer it and a land-take cap limits it and keeps the retention areas free.

### 3.6 Politics

Interest groups (cities, farmers, industry, environmentalists, rural, utilities) with
approval that gates action: low approval raises enforcement cost, delays laws and can end
the run.

### 3.7 Diplomacy

Few levers, centred on data sharing and benefit sharing:

- Per neighbour: relation, trust (decays), dependency, treaties.
- Treaties: minimum border flow, joint dam operation, aquifer caps, data sharing (Mekong-style
  partial or Danube-style full), flood warning, pollution limits at the border.
- Compliance is observable only through own or shared monitoring.
- Trade, side payments, aid, joint projects; complaints, tariffs, sanctions.
- Global climate summits with emission pledges and reputation.
- Status (2026-12-16): the Diplomacy window offers minimum border flow, pollution limits, partial and full data
  sharing, health checks, side payments, complaints, sanctions and withdrawal (`modules/society.md`). Not built: joint
  dam operation (no dam of two countries in the simulation), aquifer caps, flood warning, aid.

### 3.8 Win, lose, modes

- Lose: Day Zero in the capital, epidemic, unrest. A lost election leads into opposition: the player keeps the water
  administration and influences laws only through motions (`modules/society.md`). The winning camps govern with a programme that can
  repeal laws of the player; a victory without a majority needs a partner with demands and vetoes, and a narrow defeat can
  bring a place as junior partner. Camps are fictional. With the elections of real parties (off by default, item 31 of the roadmap) the water administration
  goes to the government: the player proposes laws, campaigns and sees what the government builds (`modules/politics-voters.md`, section 20). "Simple elections" in New game switches this off.
- Score: population-years with safe drinking water, ecosystem health, debt, standing.
- Modes: campaign, historic challenges, sandbox with editable model parameters, debrief
  report after each run.
- Status (2026-12-15): built (`modules/modes.md`). Campaigns to 2000, 2050 or 2100 with a score and a grade, six
  scenarios of Austria, a sandbox (with a collapse of the Atlantic circulation as a lever since 2026-12-16), free play
  after a completed run and the debrief. Not built: scenarios of other regions (no packages), a cleared Amazon (no such
  process in the model).

## 4. Knowledge tree and preview

Proposal from `research/knowledge-tree.md`: 30 nodes in tiers 0 to 5, each tied to a real
technology or institution.

- Tier 0: anecdote and expert opinion ("probably enough water").
- Tier 1: rain gauges, weather stations, lake gauges, stream gauges, rating campaigns,
  monitoring wells, evaporation pans.
- Tier 2: national hydromet service, WMO data exchange, radiosondes, radar, water-quality
  lab, operational hydrological model.
- Tier 3: Landsat/Sentinel water mapping, satellite rainfall, soil-moisture satellites,
  GRACE-class gravimetry, SWOT-class altimetry, isotope dating, pumping tests, geophysics.
- Tier 4: ensemble NWP, flood forecasting, ENSO and seasonal outlooks, seasonal streamflow
  forecasts, drought early warning, AI weather models.
- Tier 5: regional climate projections, greenhouse-gas scenario module, transboundary
  data-sharing treaty.

Availability: each node has its real earliest year (for example Landsat 1972, GRACE 2002,
AI weather models 2023). When the year arrives, the technology appears as an event ("a new
satellite mission offers ..."); the player decides whether and when to invest.

Preview rule: each quantity (rain, flow, storage, groundwater, evaporation, quality) has a
band; owned nodes multiply its width down (floor 15 %). Horizon depends on node class:
weather 1 to 2 turns, seasonal 1 to 3 turns as tercile odds, climate 10+ years as plumes
with model-agreement flags. Networks decay without maintenance.

Realism notes: seasonal rain skill is good in the tropics and weak in mid-latitudes; GRACE
resolves only large areas (about 150,000 km2 and up); ENSO forecasts suffer a spring
barrier.

## 5. Simulation architecture

### 5.1 Principle: history plus divergence

From `research/divergence.md`:

- ERA5 historic weather is the backbone.
- Global warming from emissions (FaIR) adds a pseudo-global-warming delta to the historic
  weather (temperature, humidity, precipitation scaling).
- Local land-use effects come from response kernels computed offline with nudged paired
  regional-model runs (perturbed minus control).
- Downwind precipitation effects come from precomputed moisture-tracking matrices
  (UTrack, WAM2layers), applied with stated uncertainty.
- Hydrology, dams, groundwater and quality run fully in the game's own model; this is where
  most player decisions act.
- A season, once shown, is stored and never recomputed. Actions take effect from the next
  season; unshown seasons are provisional.
- After the end of the record, the weather is simulated (decision of round 3). Proposal, to be
  checked: an ML atmosphere emulator (ACE2, or SpeedyWeather.jl as a physics fallback) runs
  one year ahead in the background slot, forced by scenario SST, sea ice and CO2. Its coarse
  output is downscaled to 5 km with a statistical model trained on the historic period
  (ERA5 and Austrian gridded observations), and land-use kernels are added on top. Open
  points: ACE2 weight licence, consumer-GPU speed, drift over decades, and how SST evolves
  with the game's emissions.

Why not a free-running atmosphere model: weather loses the historic storm sequence within
about two weeks; local land-use rain effects are small and mostly inside natural noise; ACE2
and NeuralGCM take no land-use input; regional climate models cost thousands of node-hours
per simulated year.

### 5.2 Three compute tiers

| Tier | When | What | Language |
|---|---|---|---|
| Season (instant) | Every turn and every preview | Daily land column per cell (snow, soil layers, Penman-Monteith ET with vegetation class and CO2 effect), river routing on the HydroSHEDS graph, lakes and reservoirs with GLOBathy/HydroLAKES volumes, groundwater cells, water quality, demand and allocation | Rust |
| Year (background) | While the player plays four seasons | Ensembles of the season model for preview bands; optional SpeedyWeather.jl or ACE2 sidecar for SST/CO2 response in future years | Rust host, sidecars |
| Offline (before release) | Data pipeline | CTSM/CLM5 runs to calibrate the Rust land column; nudged paired runs for land-use kernels; WAM2layers matrices; DynQual comparisons; ERA5 and other data preprocessing | Python (uv), Fortran models on a cluster |

Sizing: a country such as Austria at 5 km is about 3,400 cells; the Danube basin is about
32,000 cells. A daily step over a season is cheap in Rust at that size (to be benchmarked).

MODFLOW 6 was planned for the year tier, as a subprocess whose valley model corrects the fast aquifer. Measured on
2026-12-19 it is not in the game: the correction did not improve heads or low flows on held-out years, added water
without a physical flux, and a year of MODFLOW takes 1.5 s against 0.12 s for the four seasons it would correct
(`docs/modules/modflow.md`). It stays an offline reference tool.

### 5.3 Why JULES and CLM5 are not in the game loop

- CLM5/CTSM: permissive licence, but one 2015 benchmark gives about 59 simulated years per
  day on 600 tasks at 1 degree. A global year does not fit in the background slot on a
  desktop. A trimmed single-country run is borderline. Use offline to calibrate the Rust
  land column.
- JULES: licence for non-commercial research with registered access; redistribution not
  confirmed. Use offline only, if at all.
- Both: Fortran, MPI, NetCDF, large input sets, built for batch HPC.

### 5.4 Water-quality module

From `research/quality.md`:

- River reach: flow, water temperature, BOD, faecal coliform proxy, TDS, N, P. Mass balance
  with temperature-dependent first-order decay. Loads from population times emission times
  (1 minus treatment removal), agricultural surplus, winter road salt.
- Lake or reservoir: total phosphorus, chlorophyll, cyanobacteria index, hypolimnetic oxygen,
  sediment phosphorus, stratification flag, sedimentation (0.5 to 1 % capacity per year).
- Aquifer: head, nitrate (with vadose-zone lag), salinity and coastal interface, static
  arsenic and fluoride probability maps, cumulative subsidence.
- City: treatment train, non-revenue water, intermittent-supply ingress risk, cost per m3.
- Health: diarrhoeal incidence by JMP service level with WASH modifiers, flood-season
  multiplier, chronic risk counters for arsenic, fluoride, nitrate. Severe epidemics: cholera
  with its own transmission model (SIWR after Tien and Earn 2010, beta-Poisson dose-response
  on the tap water, case fatality by healthcare level), introduced by imports and
  neighbour outbreaks, spreading only through failed supply; the player sees case counts only
  with health surveillance (`modules/quality.md`, Severe epidemics).

### 5.5 Global and ocean layer

- FaIR for emissions to concentrations to global temperature.
- ENSO state from historic indices during the record; simple oscillator beyond it; mapped to precipitation and
  temperature patterns (not built).
- AMOC: a collapse as a lever of the sandbox with a prescribed time course and a regional pattern per share of the
  circulation lost, beside the pattern scaling (`modules/climate-game.md`, section 3). No ocean box model: the
  weakening that goes with the warming is part of the CMIP6 patterns.

## 6. Technology

Findings from `research/languages-runtime.md`:

- The established models are mostly Fortran (CLM5, JULES, Noah-MP, ICON, MODFLOW 6,
  CaMa-Flood), with Python (PCR-GLOBWB, CWatM, FaIR, ACE2), JAX (NeuralGCM), Julia
  (SpeedyWeather.jl) and C/C++ (LPJmL, VIC).
- No mature land-surface or hydrology model exists in Rust; the game-time model must be
  written in Rust, following published formulations.
- Licences: CTSM permissive, ICON and E3SM BSD-3, MODFLOW 6 public domain, CaMa-Flood and
  mizuRoute Apache-2.0, FaIR Apache-2.0, SpeedyWeather.jl EUPL-1.2, NeuralGCM code Apache-2.0
  with CC BY-SA weights, ACE2 code Apache-2.0; LPJmL AGPL; PCR-GLOBWB 2 and CWatM GPL-3.0.
- Rust ecosystem: ndarray, rayon, faer for numerics; wgpu for GPU compute; ort (2.0 release
  candidates) or burn/candle for ML inference; netcdf, zarrs, gdal crates for IO.
- Engines: Bevy 0.20 and godot-rust gdext 0.5 are both pre-1.0.

Explanations (done 2026-12-16, `docs/modules/explain.md`): chain of causes from a shortage, disease, flood or approval
back to the weather and the withdrawals, the water balance as a flow diagram, five advisors, a guided tour with first goals,
and a search for regions by measures and limits (`docs/modules/analysis.md`).

Saved campaigns (done 2026-12-15, `docs/modules/save.md`): a save is a snapshot of the state between two seasons in a
versioned file with a checksum; static data come from the package again. A loaded campaign goes on bit for bit. Start
screen, named saves, quick save and load, a yearly automatic save.

Language (done 2026-12-16, `docs/modules/language.md`): the game in English or German, chosen on the start screen and in
About, changed at once in a running game. The sources stay English; a finished sentence is translated when it is shown,
so saves and the simulation do not depend on the language.

Licence keys (done 2026-12-25, `docs/modules/licence.md`): a release opens only with a personal key, a signed text with the name of
the holder and a last day (90 days by default), checked without a network. A checkout, the checks and the campaigns of the gate need
none, and the key has no part in the simulation or in a save. An activation server that binds a key to a machine is not built.

Computing paths (done 2026-12-16, `docs/modules/gpu.md`): the seasons run on the CPU on every machine, so a campaign has the same
bits everywhere; the preview ensembles run on a graphics adapter where that is faster or allows more members.

Plan: one engine-independent Rust crate for the simulation (headless, testable), a separate
front end. Python only for the offline data pipeline.

## 7. Data plan

Unchanged from draft 2 (see `research/data.md`, section 11), plus:

- HydroLAKES and GLOBathy for lake volumes (licences to confirm).
- HydroWASTE for wastewater plants, JMP for sanitation and water service levels, GEMStat for
  quality validation, Podgorski and Berg arsenic and fluoride maps.

## 8. Open research gaps

- Benchmarks: Rust land column speed, SpeedyWeather.jl and ACE2 on consumer GPUs (MODFLOW 6: 1.5 s per year for a
  valley model of 7,660 cells, `docs/modules/modflow.md`).
- Licences: JULES redistribution, DynQual, mHM, ACE2 weights, GLOBathy, HydroLAKES, GPCC,
  GRanD/GDW, arsenic and fluoride maps.
- Numbers: WHO guideline values, treatment costs per m3, per-capita pollutant loads,
  groundwater storage uncertainty without wells, CMIP6 regional precipitation spread.
- Springs: no global database found.

## 9. Simulation roadmap

Decided order (round 5). Status as of 2026-11-24; the module pages and `docs/validation.md` hold the details.

1. Grid and river network (done): terrain analysis in Rust (depression filling, D8, accumulation,
   delineation, upscaling), model grid, linear-reservoir routing.
2. Groundwater and springs (done, except subsidence): aquifer stores, two-store karst, springs, wells.
   MODFLOW 6 runs as an offline reference tool only; its correction of the fast aquifer, measured on the game's schedule
   (2026-12-19), did not improve held-out heads or low flows (`docs/modules/modflow.md`).
   Land subsidence: not built (low relevance for Austria).
3. Lakes, reservoirs, wetlands (done): storage with bathymetry, operating rules, evaporation,
   sedimentation; wetland store after SWAT with the present extent in every game package, restoration
   potential as the bound of the drain and restore action, Wetlands view (`docs/modules/wetlands.md`).
4. Human water (done): sectoral demand, allocation by law, supply network, transfers. Irrigation demand
   comes from a daily FAO-56 crop water balance per unit and crop (yield loss under shortage feeds
   the society module); under prior appropriation a senior downstream right calls on junior
   upstream users along the reach graph (`docs/modules/water-use.md`). The irrigated area follows the weather
   of the year, farms have wells and permits of their own, and the Seewinkel closes by sub-regions (2026-12-28). Settlements and industry on the
   map from GHS-POP, CORINE and HydroWASTE (`docs/modules/sites.md`).
5. Land surface (done, with options off by default): energy-balance and temperature-index snow, glaciers
   (per-outline delta-h, firn, WGMS-calibrated; country glaciers held until the 1969 survey and with a
   precipitation factor per glacier from the 1998 inventory, ice thickness of the Alps and bands that narrow as they
   melt; hourly energy balance on the CPU and the GPU, off by
   default because it does not improve held-out balances; satellite albedo in progress), vegetation classes,
   interception, CO2 stomatal effect, moisture recycling (`docs/modules/landcover.md`,
   `docs/modules/snow-glacier.md`); frozen ground (CFGI, validated against DWD and ERA5-Land, off by
   default: `docs/modules/soil-frost.md`). Layered soil: not built.
6. Water quality and health (done): rivers, lakes, aquifers, treatment trains, waterborne disease with a
   regional case fatality, cholera epidemics (SIWR) with introduction, levers and the epidemic lose
   condition (`docs/modules/quality.md`).
7. Climate layer (done, except land-use kernels and ENSO): FaIR port fitted to HadCRUT5, RCMIP and
   PRIMAP-hist emissions with selectable SSP baselines, pattern scaling from a 15-model CMIP6 ensemble with
   EURO-CORDEX precipitation where the region selects it (`docs/modules/climate-layer.md`,
   `docs/modules/climate-game.md`). Land-use kernels and an ENSO state: not built (small effect,
   high cost for Austria). A collapse of the Atlantic overturning circulation: built as a sandbox lever. Its effect on
   Austria is not small, as this list said until 2026-12-16: the published model runs give a cooling of several
   kelvin and a drier summer half year (`docs/modules/climate-game.md`, section 3).
8. Observation model and forecast ensembles (done): fog of knowledge, stations, preview bands
   (`docs/modules/observe.md`, `docs/modules/views.md`).
9. Weather after the record (done): stochastic multi-site generator in Rust (`docs/modules/weather-generator.md`),
   perturbed by the same chain as the offline experiments; emulator sidecar and downscaling stay optional
   (`docs/research/weather-generator.md`).
10. Society (done): budget, interest groups, laws, health, diplomacy, AI neighbours (`docs/modules/society.md`);
    mandatory recurring costs of the water fund (network, grants to municipalities, outbreak response,
    administration and gauges, research staff, flood repair, drought emergency supply; 2026-11-24). Links to the
    simulation (2026-12-19, section "Links to the simulation" of the module page): household water answers the season's
    temperature and the use restrictions after droughts, electricity demand the degree days after the weather record,
    the domestic food price the simulated national harvest, and potential output the uninsured flood damage and chronic
    shortages after the observed GDP years, each for some years; every link can be switched off in its table. The own
    water of industry and power stations is in the game since 2026-12-28 with the volumes and places of the record
    (`docs/modules/water-use.md`, Works). The cooling water of the stations follows the generation; the link of industry to
    output failed two tests and is a shadow behind a switch (`docs/research/industrial-water.md`, `water-demand-round-2.md`). Heat pumps after
    the record follow a tested diffusion, and the response of the electricity demand to heat grows with the climate. Spikes of
    the world food price are a labelled scenario card (class C, `docs/modules/food-trade.md`): no driver that the game simulates explains the record.
11. Whole-country model (done, merged 2026-11-24; land cover, lakes, quality loads, irrigation, moisture links and the
    supply lines of the record in the country package since 2026-11-24, `docs/modules/country.md` section 6; open: the
    weather generator fit and the climate patterns of the country box): Austria as one connected model on a 200 m
    country grid with 10 km units, the foreign headwaters that drain into the country, observed inflows at the
    Danube, Inn, Rhine and March cut points, per-unit parameters regionalised from the calibrated catchments,
    and a country game package (`docs/modules/country.md`; validation in `docs/validation.md`). A second package on 5 km
    units since 2026-11-25; passive campaign to 2025, supply lines by spring catchment and limits of the map since
    2026-12-16 (module page, section 7).
12. Layered soil (done 2026-11-24): topsoil and subsoil per land column with infiltration excess by land use,
    compaction and dry-topsoil repellency (Eagleson exponential intensities), saturation excess, a cascade to the
    response zones and the aquifer or karst, and compensated root uptake by depth after Jackson and Jarvis
    (`docs/modules/soil.md`); compaction of the fields set by the game since 2026-11-24 (baseline path after the machinery
    weights, soil-protection law, soil-care programme; only units with the layered soil respond). All
    donors recalibrated once with it, together with seven new donors for the crystalline south and east, the
    Bohemian Massif and the Weinviertel: country median KGE 0.25 / 0.22 -> 0.61 / 0.56 (`docs/validation.md`).
    Frozen ground, the CO2 term in calibration and the glacier albedo variants retested and not adopted. The
    single store stays for packages that were not recalibrated.
13. Land use and weather (done 2026-11-24): moisture recycling (`moisture::Feedback`, UTrack footprints, central
    response 0.5 with the band 0 to 1) in the game at country scale, and the local temperature effect of forest
    (nights +1.7 K, Lee et al. 2011), settlements (+1.0 / +0.3 K, estimated) and cleared land on evapotranspiration
    and snowmelt, both acting on the player's departure from the historical land cover (`docs/modules/landcover.md`,
    "Land use and weather in the game"). Open: wetland drainage and restoration in the feedback, the neighbours'
    land use, the preview ensembles without the adjustment, a verified urban value.
14. Floodplains and storm water (done 2026-11-24): reconnected floodplains and levee setbacks, controlled retention
    polders (a store beside the reach above the bankfull or the 10-year flood, with return flow, evaporation and seepage to
    the aquifer; `docs/modules/floodplains.md`), and in towns retention basins, unsealing and roof disconnection and the
    separation of combined sewers (`docs/modules/stormwater.md`), as build actions with costs, refusals, previews and
    approval effects. They act on the flood repair of the water fund through the simulated peaks (lower season peak per
    unit) and on the combined-sewer overflows of the quality chain. On Greimpersdorf 1954-2023, reconnecting all restorable
    floodplain lowers the mean annual outlet maximum by about 14 percent and the flood repair by about 40 percent; urban
    measures do not change the daily river peaks of the Ybbs (`docs/validation.md`).
    Flood maps (2026-12-19, in review): per unit and return period the inundated area, depth, people and
    damage-equivalent area by land use from the JRC river flood hazard maps, with a protection standard per unit
    (FLOPROS, dated places); they give the flood-zone people of the levee quote and the analysis measure. The damage
    stays with the power law: the maps missed the 2013 loss by a factor of twelve under the decision rule
    (`docs/modules/flood-maps.md`). A second round (2026-12-28) split that factor (37 % protection on the Danube, 23 %
    infrastructure outside the damage classes, 40 % smaller rivers) and tested a model with dated protection, small rivers and
    torrents on ten held-out floods: 1 of 10 within a factor of 2, so the power law stays, although it fails the same test (2 of 10).
    Open: the official flood zones (CC BY 4.0, download by hand), damage records by municipality, better event peaks.

Added 2026-11-24 (user decision; not yet ordered among each other, suggested order for Austria: 15, 16, 17, 18,
then 19-22):

15. Hydropower and the energy system (done 2026-11-24, `docs/modules/hydropower.md`; national generation 1951-2023 within
    -2.8 % of E-Control on the calibrated country model with its reservoirs, r 0.91 of the year-to-year changes): power output of run-of-river plants and storage reservoirs from the
    simulated flow and head, hydropeaking below storage plants, residual flow at diversions as a lever and a
    conflict with ecology and fishing, and the player's energy levers of section 3.5 (generation mix and a
    carbon price) replacing the single energy-transition multiplier; hydropower makes about 60 percent of
    Austria's electricity, so it is the main energy-water-ecology trade-off of the country.
    Since 2026-12-23 the plants are sized against the simulated mean flows of their units: a campaign without decisions generates
    3.2 % less than the record of 2005-2023, before 15 % more (validation entry 2026-12-23-01).
    Extension (stages 1 to 3 done 2026-12-23, opt-in, off): an hourly electricity balance with wind and solar from the weather of every unit and parks the
    player builds. A grid of nine regions (stage 4) was tested against the redispatch record and not built (2026-12-27, `docs/modules/power.md`,
    section 5): fitted on 2019 and 2020 it misses the congested hours of 2021 and 2022 by a factor of 3.6 and 31, because the recorded congestion comes
    from trade through Austria and from bottlenecks inside states, which the game does not simulate. That one node is enough for the fleet of 2030 is not proven.
    Second round (2026-12-27, `docs/modules/power.md`, section 6): with recorded schedules and flows over the borders as transit (open data) the hours of redispatch towards Germany of 2023 to 2026 are
    predicted within 13 % a year, but the internal line and the balances of the states failed the test on the same years. Not built; it needs a record by line and the line outages (ENTSO-E token).
    Third round (2026-12-28, section 7): the Energy window shows consumption, sources and balance of the nine states for 2005 to 2025 (record) and the net flow over the six borders by season (passed on unseen years). On; it acts on nothing.
    The states after 2025 failed two tests and are not shown.
    Fourth round (2026-12-30, section 8): the ENTSO-E record names no internal line, so that question is closed on open data. Import and export capacity of the opt-in balance now follow the offered capacities (8,194 and 8,240 MW).
    Large outages and black-start restoration by state, set off by the simulated weather and the stress of the grid, with their effect on water supply and
    economy, two works against them and pages that explain each event (2026-12-23, `docs/modules/outage.md`): opt-in, off.
16. Erosion and sediment (done 2026-11-25, `docs/modules/sediment.md`): daily RUSLE (Richardson erosivity calibrated to
    the Austrian erosivity, EPIC K from SoilGrids, Desmet-Govers LS, C by land-cover group, P), connectivity-based
    delivery (Borselli IC, Vigiak SDR), reach transport with the SWAT simplified Bagnold capacity, excess-shear channel
    erosion and glacial flour, Brune trap efficiency in lakes and reservoirs whose settled sediment fills the reservoirs
    instead of the fixed rate of `lakes.rs`, turbidity through the treatment stages (disinfection shielding, cost
    elasticity), karst spring turbidity after storms, channel supply by the BQART lithology factor, sediment ratings of
    the boundary inflows, the Sediment and turbidity view, inspector rows and charts, season messages, a `sediment` step
    in both pipelines. Split-sample calibration against the eHYD suspended loads of 30 gauges on the calibrated country
    set (2008-2023), since 2026-12-15 with the run-of-river impoundments of the NGP 2021 that fill and then pass the load,
    Brune's trap efficiency applied to the long-term load and the gradient of the main channel: validation half 9 of 15
    within a factor 2 (mean absolute log ratio 0.66 to 0.62), all gauges 22 of 30, median ratio 0.98; national soil
    loss of farmland (`docs/validation.md`). Open: karst against dolomite supply, trapping of run-of-river chains, GKD
    ratings for the German cuts, crop-specific cover.
17. River ecology and habitat (done 2026-11-25, `docs/modules/ecology.md`: a pressure-based estimate of the WFD status
    class per reach, one out all out, with the NGP 2021 survey of barriers, impoundments, residual-flow and peaking reaches
    and fine sediment; per NGP water body on the held-out half 48 % of the length in the same class, 86 % within one,
    weighted kappa 0.34; since 2026-12-15 with a combined pressure index 54 %, 92 % and 0.45, which is agreement with the
    pressure-based assignment of the NGP: on the measured water bodies there is no skill, `docs/validation.md`): a habitat model for the reaches (flow, temperature, sediment and connectivity
    against requirements of indicator fish and macroinvertebrates, or an ecological-status score after the EU
    Water Framework Directive) that replaces the ecology index and the floodplain habitat indicator, so
    environmental flows, residual flow at hydropower, floodplains and pollution act on ecology itself and not only
    through approval.
    Since 2026-12-17 straightened and built rivers can be restored (`docs/modules/river-restoration.md`: prices of the Austrian
    restoration concepts, response over six years), quotes name the status to expect, and the reference script joins river
    works: the ecology index of the Ybbs to 2100 rises from 0.66 to 0.74 (Opponitz) and from 0.62 to 0.73 (Greimpersdorf), almost
    all of it by floodplains and fish passes. Open: impoundments and water rights, a survey of the diked reaches.
18. Sub-daily hydrology (done 2026-11-25, `docs/modules/subdaily.md`): an hourly step nested in the daily model for
    small catchments (upstream area up to 150 km2) and towns with storm-water basins. Daily rain is disaggregated by a
    multiplicative cascade fitted on six GeoSphere hourly stations (held-out stations: annual maximum hour 13 % high,
    99th percentile 5 % high); the hours drive the infiltration excess of the layered soil, the hourly throttle of the
    storm-water basins and an hourly quick-flow reservoir with the lag of the catchment. Annual flood peaks of the Ois at Lunz
    and the Kleine Ybbs at Ybbsitz rise from the daily maximum by 1.5 and 2.2 times (observed 1.6 and 1.9). Flash-flood
    messages, inspector rows and the hydrograph chart. Since 2026-12-15 surface runoff, upper-zone quick flow and karst
    conduits pass the hours with their own time constants, the rivers carry the hours downstream at the celerity of
    their channel, and the units of a headwater catchment share their storms. Since 2026-12-17 the hours of the rain carry an
    areal reduction and the surface runoff the lag of Giandotti. Open: moving storm cells, hourly glacier runoff.
19. Virtual water and food trade (done 2026-11-25, `docs/modules/food-trade.md`; mechanic 7 of section 3.4): water
    embedded in the crops and goods the country produces, imports and exports (FAOSTAT production and trade, CC BY 4.0;
    footprints per tonne of Mekonnen and Hoekstra 2011, CC BY 3.0), with the yields of the simulated rainfed and
    irrigated fields, crop choice, an irrigation programme, domestic sourcing and a food reserve as levers, world food
    price spikes and the relations with the neighbours as the resilience and diplomacy factor, households and farmers
    responding; harvest hindcast and water balance in `docs/validation.md`.
20. Managed aquifer recharge (done 2026-11-25, `docs/modules/managed-recharge.md`): infiltration basins on the river's
    surplus above its mean flow, injection wells for treated wastewater and bank filtration wells as build actions;
    the take carries the nitrate and solids of its source water into the aquifer cell the next day; clogging after
    Bouwer 2002 (basins dried and cleaned when the infiltration has halved), yearly redevelopment of injection wells,
    riverbed colmation scoured by floods; costs from Ross and Hasnain 2018. On the Ybbs at Greimpersdorf basins of 5 %
    of the mean flow in six valley units recharge 26 Mm3 a year, raise their heads by 2.7 m and the outlet low flow by
    7 %; bank wells lower the supply shortage by 18 %. Open: a mound under the basins (one cell per unit), the
    effluent load of injected wastewater.
21. Land levers (done 2026-11-25, `docs/modules/land-levers.md`): riparian buffer strips as a build action (removal of
    sediment, N and P by width after Zhang et al. 2010, shade cooling, riparian ecology element, OEPUL payment), field
    drainage with a national drained share and the drainage-ban law (drain flow and drained nitrate to the river, drains
    failing over their service life, wetland drainage refused), peat soils from GLWD v2 whose rewetting by the wetland
    tool lowers their emissions (IPCC 2013 Wetlands Supplement) and nitrate; inspector rows and a peat emission chart.
    On the Ybbs at Greimpersdorf strips on all field banks lower the outlet nitrate by 5 % and phosphorus by 21 %, and the
    end-of-summer water of the farmland reaches by 0.3 K; field drains change peaks by less than 1 %; rewetting all drained
    peat lowers its emissions by 64 % (`docs/validation.md`). The player's change of the peat emissions enters the
    country's emissions in the climate layer (2026-11-25). Open: a drainage map, bank erosion.
22. River ice and Alpine hazards (done 2026-11-25 at low priority, `docs/modules/hazards.md`): a degree-day river-ice
    model (Stefan growth, freeze-up on the water temperature of the quality chain, dynamic break-up as ice jams) and
    daily triggers of debris flows and avalanches damage the supply works with drawn chances; protection works and a
    siting warning as levers. The Danube freezes in 11 of the winters 1951-2016 (record: about ten), with 1963, 1985 and
    2012 (`docs/validation.md`). Open: hourly rain for torrents, hazard zone plans, river ice and ice jams beyond the
    supply works.
23. Zoning laws (done 2026-12-20, `docs/modules/zoning.md`):
    - **Building ban in flood zones** (HQ30 or HQ100; WRG section 38, WRG-GZPV, the spatial planning laws of the
      Laender). The compliance share of each unit's growth stays out of the zone; units without room send it to
      their neighbours. Flood-zone people, levee quote, analysis measure and flood damage follow.
    - **Groundwater protection zones** (WRG sections 34 and 35). The nitrogen surplus over the recharge area of the
      public wells and springs is capped.
    - **Validation.** Without a ban the HQ100 zone of 2023 holds 1.19 million people (Rechnungshof: 0.96 million)
      and grows 1.2 times as fast as the people. A ban from 1960 lowers it by 18 % and the expected damage by 13 %.
      Protection zones lower the tap nitrate by about 1.5 % (lumped box; `docs/validation.md`).
    - **New building land** after the record: new households (Statistik Austria household sizes to 2050) times
      340 m2 of CORINE built-up land each, allocated by a rule fitted on the CORINE growth 1990-2006 and checked on
      2006-2018 (R2 0.35, against 0.25 by area). **Settlement boundaries** move the share q of it to a strict rule
      (towns, no flood or protection zones); the **land-take cap** (2.5 ha a day at q = 0.917) scales it down, also
      in the record years, and keeps the retention areas free (floodplain works 30 % cheaper, estimate).
    - **Open:** relocation as a project, a per-intake mixing share, the record's protection zones (UBA, CC BY 4.0),
      house prices under the cap, built-up land in the flood zones.
24. Population path after the record (done 2026-12-21, `docs/modules/population-path.md`): the people of every
    unit follow the Bevoelkerungsprognose 2026 of Statistik Austria (Bundesland, main scenario; growth, ageing and
    migration scenarios by a table switch) with the OeROK-Prognose 2021 for the district shares, held after 2080 and
    for foreign headwaters. The record years replay unchanged. Austria grows to 9.54 million (game) in 2050 and falls
    to 9.26 million in 2080; household water +2 % in 2050; the HQ100 building ban from 2025 keeps 27,000 people out of
    the zone by 2050; the land take of the game falls from 15 ha a day in 2024 to nothing after 2051 (household sizes
    of the Haushaltsprognose 2026). The scenario `migration` adds a Bundesland-specific path from the upper migration
    variant: growth through net migration, natural decline through the birth deficit (births minus deaths from
    Bevoelkerungsbewegung 2026), 10.26 million in 2080; the net migration is scaled by GDP growth against the trend
    and debt in years of revenue, so a worse economy lowers immigration (validation entry 2026-12-21-11). GDP stays
    total GDP, unchanged. Open: the settlement map holds 2023. The OeROK district projection is kept with written
    consent obtained 2026-12-21 (CREDITS.md row 51).

25. Economic model improvements (done 2026-12-21, `docs/modules/society.md`, validation 2026-12-21-12):
    - **Population/labour link to GDP.** After the observed and forecast GDP years the potential output is multiplied by
      `(population growth / 0.6 %) ^ 0.5`; GDP per head is reported in `EconomyStep` and the treasury API. The scenario
      `migration` and the other population paths now move total GDP as well as water demand.
    - **Public water capital.** A water-infrastructure stock (1,600 EUR per connected person at the start, 2 %/yr
      depreciation) grows with project construction and municipal eligible investment and raises potential output with
      elasticity 0.10 after the projection start (0 since 2026-12-27, item 26).
    - **Stress tests.** Sector sensitivities and the migration response are swept over bounded ranges in tests and
      `examples/economy_stress.rs`: full-shortage gap 0.325, scaling linearly to 0.1625/0.65 at 0.5x/2x; migration
      factor 0.30 to 1.20 across the growth/debt grid; 2080 population 7.52 to 11.62 million across factor 0 to 1.5.
    - **Budget scope.** Decided 2026-12-21: the budget remains the national water fund's, not the whole state budget;
      the reasons are in `docs/modules/society.md` ("Budget scope").
    The reference campaign scores were measured again on 2026-12-23 (validation entry 2026-12-23-06), the post-2028 GDP
    path included; the scenario targets still hold.

26. Economic model with products, states and firms (core done 2026-12-23, `docs/modules/economy.md`; on by default since 2026-12-25 on packages with its tables): a seeded business cycle driven by the
    euro area and confidence, demand through 64 products in nine states, a weekly solver for seasons with floods and shortages, firms with balance sheets that fail and
    are founded, employment, industrial water and electricity. In the record it is a shadow; from 2028 each coupling has its switch.
    The model does not beat an autoregression in the backtest, so the campaign shows one seeded path and a fan, not a forecast. All open
    choices are values in `regions/common/economy2.toml`. The Economy window (overview, states, industries, firms; `economy.md`, section 8a) shows it in games that run it. The effect of a planned work or law on the economy is in the
    preview, which plays the seasons twice, and is split by cause (2026-12-27, `docs/research/work-economy.md`, `economy.md`, section 8c). Since 2026-12-27 water works raise the output only through the floods and shortages they avoid (no return on the water capital itself), a lasting loss of missing irrigation counts the irrigated farming only, and the minimum-flow law keeps its share of the mean flow (section 8 there). Open: supplier names from procurement notices, equity of real firms from the company register,
    the join with the hourly electricity balance, and new reference campaigns with the model on.
    Supply chains (2026-12-25, `docs/research/supply-chains.md`, validation 2026-12-25-02 to -04): the trade between the states is checked against two published tables and kept
    (switch `split.trade_prior`); imports by product and group of partners can be closed in the solver, seeded closures are built and off (`foreign.events`); a synthetic network of
    1,233 large firms follows the failure of a named firm. It is on for Austria since 2026-12-26 by decision of the owner (`firm_network`, validation 2026-12-25-09 and 2026-12-26-22), with the capacity
    bound and the rated inputs and materials stocks of the solver. It is illustrative, not calibrated: its effect rests on unmeasured shares, and no open source names supplier links of Austrian firms.

27. Simulated news and share market (core and API done 2026-12-25, `docs/modules/news.md`, `docs/modules/market.md`; opt-in, off): the events of a campaign become items with a
    measured decay of attention in the existing newspaper; a real price index, two sectors and the listed firms follow the profits and surprises of the economic model. Neither moves
    the economy: no effect was found in Austrian data, so both couplings are switches, off. The tab "Market" of the Economy window shows the index, the sectors, the listed firms with what moved them, and since
    2026-12-27 the news of a chosen season with their attention. Links between firms are built (`docs/modules/economy.md`, section 6b). Open: the legal check of real names (flag 26 of `CREDITS.md`), at the end of the project.

28. Transport links (`docs/research/transport.md`, validation 2026-12-25-30 to 2026-12-25-33; phase 1 built 2026-12-25, in the economic model): rail, road and Danube
    corridors carry the trade between the states, the foreign trade and the transit; floods, debris flows, avalanches and snow close links. Part of the economic
    model and on by default with it. Phase 1 core, phase 2 hazards, phase 3 views and works of the player (galleries, raised lines, second routes). The real
    road network in place of the corridors: plan with measured sizes in section 17 of the research page, not built; recommended only together with works on single sections.
    Works of the player on the lines (phase 3): **tested and not built** (section 22 of the research page, validation 2026-12-27-13). A line closes as a whole, so a gallery on a short place removes no closure;
    the one project with closures before and after (dams of the March, Northern Railway) failed its test; and no work pays through the freight. Needed first: closures by section and a closure log of the railway or the state roads.
    Second try with closures by section (section 23, validation 2026-12-27-21): **failed, not built**. New records: 73,920 slides on Norwegian roads (open licence) and the closures by stretch in Vorarlberg 2005 to 2013. After 108 real works never used before
    there was 1 closure where 59 were expected, so works do act, far more than the frozen 40 %; but the rule by weather unit does not tell which stretch closes (rank correlation 0), and the closed days were 2.9 times the record. Needed: the closure database of the state road department of Vorarlberg (the owner can ask, freedom of information act).
    Works never pay through the freight, in reality neither: a later game has to value the safety of travellers and places that are not cut off.
    Third try with the effect by kind, the place from the terrain and the value by the Austrian guideline (section 24, validation 2026-12-27-22): **failed, not built** (6 of 16 rows of the table). The effect by kind held on 51 unseen Norwegian sites (14 closures, 17 expected with the works, 106 without) and the closed days
    held in British Columbia, but the terrain does not tell which stretch closes (rank correlation 0.23 in British Columbia, 0.20 in South Tyrol, 0.5 required), and a work that protects a road alone pays on 12 % of the secured sections. The record of earlier years does tell the place (0.75 to 0.83, seen after the test), so a
    fourth try needs a record of closures or avalanche outlines in Austria, and the houses below the same path in the value.
    Fourth try with the place from the record of earlier events and the houses below the path in the value (section 25, validation 2026-12-28-03): **failed, not built**. On unseen years the event registers do not tell the stretch (rank correlation 0.30 for avalanches and 0.22 for torrents in Austria, 0.12 in South Tyrol, below 0 in Norway; 0.5 required), and one of
    11 real avalanche projects pays by the guideline. The rules on closures hold in British Columbia once the messages of one form are used alone, but on years already seen. Needed: the closure log of a state road department and the benefit-cost sheets of real projects; only the owner can ask for them.
    Fifth try with another question, renewal works on the lines in use (section 26, validation 2026-12-28-10): **failed, not built** (3 of 14 rows). On unseen contracts of 2022 to 2026 the number, the size, the order of size, the days and the place of the motorway works held; the railway works by state did not
    (overlap 0.793, 0.80 required), nor did the payer (79.2 % of 653 tender notices, 66 % for railways, 58 % for state roads, 80 % required). Galleries and dams against closures stay failed. Next: a railway law with more than km on records not yet read, and a payer test by line.
    Sixth try, motorways and railways judged apart on the records not yet read (section 27, validation 2026-12-28-16): **both failed one rule of eight, not built**. Place, number, size, order of size and days held for both, the railway now by train kilometres. Motorways had 14 usable
    tender notices for the payer (all right, 20 required); on the railway one framework contract of 2.4 billion EUR made the money a year 2.6 times that of the model. Next: a payer test for motorways on the older notices, with a protocol of its own; the railway waits for records of 2027.
    Seventh try, the payer rule for motorways alone on calls for tender of 2017 to 2023 (section 28, validation 2026-12-28-17): **not run, not built**. Only 15 families had not been read in an earlier round, 20 were required. Next: at least five more from calls of 2027;
    section 28 also fixes how contracts over several years count on the railway in that round.
    Next step after the corridor graph: the real network. Data: the GIP main network (115,885 nodes, CC BY 4.0, attribution "Datenquelle: gip.gv.at"), which
    ends at the border; roads abroad would need OpenStreetMap (ODbL, a file of its own) or stay corridors. Also needed: origins and destinations below
    the states, lorry counts by section (no open source found). Cost: 182 ms per routing of 60 origins on one core, about 3 s per set of closures with 16 cost draws, so
    it needs contraction to junctions and routes computed ahead.

29. Avalanches from a layered snowpack and wind drift (`docs/research/avalanche.md`, `docs/modules/avalanche.md`, validation 2026-12-25-50 to -58, 2026-12-26-01 and 2026-12-27-01, -02, -08 and -23), split in two by the owner on 2026-12-25. The **danger level** (snow layers per unit, band and aspect beside the
    present snow store, drift, level 1 to 4 by warning region, main problem) is **on**, for display only. **Release and closures** (regional clusters, reach onto transport links) are built and **off**: the release law failed the test of the great winters twice (2 of 7, 5 required) and is no better than plain
    snowfall on a Swiss record; closures follow the snow rule. A **new release law** (small trees beside a log-linear law) passed on a register never used before, South Tyrol 2007/08 to 2025/26, but only under a protocol amended before the test: the count of the great winters is still too low (1 of 7 within a factor of 2, now reported and not decisive). It draws avalanches by unit and day **for information** (switch `events`, **on**). With it closures failed by one false alarm (19 against 18), damages and a new law of the level failed in South Tyrol; all three stay as they were (sections 28 to 31, validation 2026-12-27-23). A second register never used before, Norway 1993/94 to 2025/26, confirmed the release law; no change of its form raises the great winters, whose low median is mostly an effect of choosing them by their record. On roads of British Columbia it finds far more closures than the snowfall (53 against 36 %) but misses the figures asked for, and as a trigger of damages it failed in Norway; both stay off (sections 32 and 33, validation of 2026-12-28). Two tests on winters never used before (January to April 2024 and winter 2024/25, validation 2026-12-26-36 and 2026-12-27-01) found the same level on 55 and 58 % of the region days, level 4 about as often as in the bulletins (0.5 against 0.5 %, 0.6 against 0.5 %) but often on the wrong days (24 of 81 and 41 of 87 found), and **level 3 too frequent** in nearly every state (level 3 or 4 on 25 against 15 % and 21 against 11 %); a refit on Tyrol did not correct it, and the law is unchanged. The cause is known in part (section 26 of the research: 5 to 20 mm of new snow in three days raise the level too often). A law with less weight on small snowfalls gained nothing in Tyrol and was given up. A level 2 or 3 near the limit between them is **shown as "2 to 3"**: tested once on the winter 2025/26, where the bulletin lies in the shown range on 64 instead of 58 % of the region days; in that winter level 3 was not too frequent (24 against 25 %) and level 4 too rare (1.5 against 2.8 %) (section 27, validation 2026-12-27-08). Open: level 4 in periods with repeated storms, a next unseen winter only from 2026/27 on, the frozen refit on the record of the canton of Bern, settlements, power lines, intakes, works of the player.
    **Round of 2026-12-28** (sections 34 to 39): the old criteria for closures could not have been met by a right law, so new ones with stated power and new records were set. The **days with damages** now come from a law fitted to Norwegian roads, tested on unseen ones (37.0 against 27.8 % of the damages found with as many alarms): switch `damage`, **on**. The **danger level** comes from forests of trees with 30 days of weather and the regions around, 62.5 against 58.6 % the same as the bulletins on unseen days in Austria and 61.8 % in Norway: switch `level`, **on**; level 4 is still not found reliably (27 of 106 days). **Closures** failed again, by one criterion each in Norway (valleys) and British Columbia (spread of the winters), and stay **off**. Open: a record of closures with many further winters (list of sources in section 39).
    Later, only if discharge is matched as well: the layered snow in place of the snow store.
30. National ticket for all public transport (`docs/research/klimaticket.md`, `docs/modules/economy.md`, section 5e; validation 2026-12-27-03 to -05; built 2026-12-27, holders **on** since the ninth round, travel **off** with the coupling `passengers`): a law with a price from 0 to
    2,500 EUR a year. The recorded ticket is its default, and the player can pass it earlier, change its price or repeal it. The prediction for the price rises of 2025 and 2026 passed for the number of holders (-9.0 % against -10.4 %). **The effect on railway
    travel is not proven** (range 0 to 18 %), and with the ticket railway travel grows too fast from 2019 to 2024. The tickets of the nine states (validation 2026-12-27-09 to -11) are built as laws of their own and **off** as well:
    the response of Vienna 2012 to the price does not carry over to the other states (test on Vorarlberg 2014 failed, +508 % against +237 %), and the effect on travel in Vienna is not proven (range -2.4 to +5.6 %). The view stands in the tab "Travel this season" and in the Law window (`docs/modules/economy.md`, section 5e). Open: a response for the states outside Vienna with a new test, Vienna 2026 (no open number of passes yet), the test on railway travel in 2026 (no open figures by quarter), railway travel after the price rises has no open figures yet. Trains by line were evaluated and failed (`docs/research/mobility-model.md`, section 16.1). **Third round** (`docs/research/klimaticket.md`, section 14; validation of 2026-12-27): a model with the reach of public transport, a slow build-up and the pandemic as a recorded shock meets Geneva, Prague and the growth from 2019 to 2024, but fails on the Deutschlandticket, on 2015 to 2019 and on the size of the effect (+8.5 %, at most 8.0). By its protocol **everything stays off**; the model is parked on the branch `game/ticket-travel-3-model`, and section 14.10 says what a fourth round needs. **Fourth round** (section 15; validation 2026-12-27-22): the size of the effect (+7.5 % of the railway), the Deutschlandticket and the railway of 2025 are met, but the holders of five cities and states not used before scatter by a factor of two to both sides, and the railway from 2015 to 2019 misses its limit by a hair (0.72 against 0.70 points a year). **All stays off;** the model is parked on `game/ticket-travel-4-model`. **Fifth round** (section 16; validation 2026-12-27-24): the holders of a recorded ticket follow their counts, the model moves them only by a price or date of the player, and a ticket before its record is a range from half to twice, drawn by the seed; the views say which of these a figure is. The railway from 2015 to 2019 grows by 8.7 % against a record of 9.5 % (passed; the record before had a break). It fails on fares abroad (direction right in 10 of 14 steps, 11 needed) and on the rule that the effect must not depend on the calendar, which holders that follow counts cannot meet. The three unseen tests have too few usable cases and stay open; the one case for the range lies just outside it (Berlin 2019, 2.04 times). **All stays off.** **Sixth round** (section 17; the frozen model on new cases, no refit): a ticket without a record lies within half to twice in 2 of 8 cases, free cards far above the model and paid passes below it; fares abroad have the right direction in 32 of 57 steps (45 needed); the railway of five new countries misses by 1.7 points a year (0.7 allowed); the response to a price has one usable case and stays open. The rule on the calendar now holds for the time before the record and passes. **All stays off.** **Seventh round** (section 18; validation 2026-12-28-05; the last one on open data, all tests on unseen cases): a law for free cards (0.585 of those entitled) holds in 3 of 3 cases, the one for paid passes in 2 of 4, together 5 of 7 (6 needed); a response to fares that takes two years for its half has the right direction in 30 of 45 steps (36 needed); passes of nine Japanese railways answer to their price in the right direction in 4 of 9; the railway of three new countries misses by 1.4 points a year. **All stays off.** **Built instead, and on in every game without the model** (section 18.7, 2026-12-28): the recorded tickets as history in the tab "Travel this season", with start, prices, counted holders and sources up to the date of the game, and no effect on travel. **Eighth round** (section 19; validation of 2026-12-28, tables never used before, power computed first): rides that become free raise trips by 28 % in 21 unseen American events (predicted 32 %, passed) but by more than 100 % in three of four French towns (failed); the price of a pass is met for work and school passes together and missed for school passes alone (0.163, limit 0.15); fares and service pass. **All stays off;** section 19.10 lists the series that the owner would have to obtain. **Ninth round** (section 20; validation of 2026-12-28): travel and holders are judged apart. No property of a town that open data carry explains why free rides bring a third more passengers in the United States and twice as many in some French towns, so the test on the place has no power, 23 unseen towns stay sealed and **the travel stays off**. The rule for the holders met four unseen passes (Lisbon, Porto, Reutlingen, Budapest; mean error 0.00, 0.15 allowed): **the tickets are in the game as laws with their holders and what they pay**, without any effect on travel, and only from the begin of their record. A ticket moves nobody's approval, because the game has no federal or state budget that pays it.
31. Voters and elections with the real parties (`docs/modules/politics-voters.md`, `docs/research/politics.md`; validation 2026-12-27-14 and -17; shadow built 2026-12-27, **off**): support by state and size of the municipality, elections with turnout and seats,
    the parts of every move, a fan. The first model failed its test. A **second model**, chosen on 22 countries, was tested once on 12 countries never used before: it beats the last result by 5 percent (passed), but its 80 percent range holds only 62 percent (**failed**, 70 required). By the protocol it is
    **not switched on**, and the elections of the game stay a single draw. A **third round** (validation 2026-12-27-18-voter) adds a rule for camps that enter or vanish; its one test on 25 elections since November 2023 (validation 2026-12-28-13-voter) **failed one of four criteria**: the error is 0.971 of the better naive rule and 0.97 was the limit; ranges, entries and exits held. On 2026-12-28 the owner first decided to switch the coupling on all the same, then, after long campaigns had shown camps outside the range of the record, **to keep it off until a model passes the long-run criterion K6** (sections 21 and 22). Both the tested model and that of the fourth round fail K6; a **fifth round** (section 23, 2026-12-29) with a pull to the level of the family ends the drift but does not bring the third camp and the Greens into the band, so nothing is frozen. A **sixth round** (section 24, 2026-12-29) judges long changes (K8), early elections (K9) and coalitions (K10): the best candidate passes K7 and fails K8, both rules fail one of their two conditions, so nothing is frozen or built. A **seventh round** (section 25, 2026-12-29) with a moving level of the families fails the corrected K8; the rules for early elections and coalitions pass and wait for a model. The voter work is parked. What a player could do in opposition is proposed in `docs/design/opposition-play.md` (no code). A further model round (section 15.9) has its protocol; its test needs elections that the project has not used. **Built behind a switch that is off** (sections 16 and 17):
    the coupling with seats, partners, state elections and the Federal President, the player's party (lead, split, found), the table of persons and its rule, the choice at the start and the result in the window Politics. In six campaigns the player loses the lead in 60 instead of 24 percent of the elections (validation 2026-12-27-19-voter). **Fourth round** (2026-12-27, also behind the switch; sections 18 to 20, validation 2026-12-27-25-play and -24-historic): the parties have the names of their time, the window Politics shows the state elections with their spread, and the water administration goes with the office: out of government the player proposes laws, on which the parties vote, and campaigns, while the government builds from a default policy that explains itself. Open: the next test; whether the scores still fit when the switch is on (owner); Upper Austria and Tyrol in 2027, for which three fans are committed; the upward drift of small camps, to be corrected at the next freeze (section 19); river works, treaties and enforcement of a government without the player; positions of the parties by date (no source with a usable licence); the legal check of the names (flag 33).

Roadmap note: Soil ice store (frozen soil with ice content, permeability impedance and thaw delay; VIC Cherkauer and Lettenmaier 1999, HYPE Lindstroem et al. 2010, Noah-MP): required before adding cold-region countries (Scandinavia, Canada, Russia, Mongolia, northern US); validate against Nordic frost-depth networks (SYKE, NVE) and discharge. Not needed for Austria.

Rule: anything that changes simulation results is Rust with tests; Python only downloads
and converts formats. Bias correction moves to Rust with module 9.

## 10. Open points (2026-12-15)

The seven proposed next steps of draft 4 (repository, paper prototype, first-basin pipeline, simulation crate v0, climate
layer, quality module, front end) are done; section 9 holds their results. What is open now:

**Release**

1. Licence of the game: not chosen, an owner decision. `UNLICENSED` stays in `Cargo.toml` until then. `CREDITS.md` lists the
   data sources, fonts, pictures and Rust crates that a release ships, with their licences and required attribution texts, and
   flags what forbids or restricts shipping a package publicly (the flags must be settled before any public upload).
2. A first public release: `scripts/release.sh` builds the Linux x86_64 archive (Ybbs at Opponitz about 49 MB); nothing is
   published. Open: the flags of `CREDITS.md`, the country package (about 1.1 GB of data, about 1.0 GB as an archive), a run of
   the Windows build (`scripts/release.sh --platform windows` cross-compiles and exports it; it was never run) and a macOS
   build.
3. Music and sounds: the owner listened to all recordings and kept them (2026-12-17). Open: the levels and the timing of the rests
   between the sets (`docs/modules/audio.md`), which were measured only.

**Model (the "Open" notes of section 9)**

4. Climate: the weather generator fit and the climate patterns of the country box; land-use kernels and an ENSO state;
   a soil ice store before cold-region countries are added.
5. Land and water: wetland drainage and restoration in the moisture feedback, the neighbours' land use, the preview ensembles
   without the land-use adjustment, a verified urban temperature value; land subsidence (low relevance for Austria).
6. Sediment and rivers: karst against dolomite supply (the Steyr carries a fifth of the simulated load), trapping in chains of
   run-of-river plants, ratings for the German cuts,
   crop-specific cover, bank erosion; a drainage map for field drains.
7. Floods and hazards: storm cells across units and hourly routing between units, hourly rain for torrents, hazard zone
   plans, ice jams beyond the supply works; glaciers, sediment and ecology are being worked on in separate branches. Flood
   peaks: rain corrected by gauges, faster local stores and one rule for the parameter sets raise the hit rate at the ten-year flood
   from 0.43 to 0.53 on held-out gauges, but missed one limit (median KGE 1963-1992 by 0.0015), so they are off
   (`docs/research/flood-peaks.md`, 2026-12-28). A second round with the sets fitted again went from 0.38 to 0.48 on 93 unseen, mostly
   small gauges against a limit of 0.50 and missed the low flow of 1993-2023 as well; it stays off too. Better rain between the stations comes first.
8. Managed recharge: a groundwater mound under basins (one cell per unit) and the effluent load of injected wastewater.

**Research gaps (section 8)**: data licences still to confirm (see `docs/verification.md` and `CREDITS.md`), constants without a
primary source (`docs/verification.md` section 7.3), springs without a global database, benchmarks of Rust land columns
against MODFLOW 6.

## 11. Feature classes and design rounds (2026-12-28)

The owner allows three classes of features since 2026-12-28. Class A is a mechanism that passed a test on unseen data; it acts on the game.
Class B is a record that is shown without a model. Class C is a range from comparable documented cases, labelled in the game as untested and
acting only inside that range; it is open only where class A failed for lack of data, and never without the label. The rule, decided 2026-12-28 by the
coordinator on the owner's mandate, stands in [design/feature-classes.md](design/feature-classes.md).

Every feature of class B and C has a row in `regions/common/feature_classes.toml` and a mark in the game ("From the record", "Untested range"; `frontend/scripts/class_mark.gd`). Rules that were in the game before
and rest on fewer than five cases or failed a test keep acting, with marks of their own ("Estimate, fewer than five cases", "Failed its test"); no new feature may enter that way. Sections 13 and 15 of the rule list them.

Before such a feature is built, a design document sets out the options. The owner left the open questions of these documents to the coordinator; each document
now lists its decisions with the reasons.

| Topic | Document | Decided |
|---|---|---|
| Tickets for public transport | [design/tickets.md](design/tickets.md) | record and holders, with the recorded payments of the federation as text (built) |
| Electricity by state | [design/power-states.md](design/power-states.md) | no model of the states; the Salzburg line and congestion as quoted text (built); cooling water limits next, as class A |
| Closures by avalanche danger | [design/avalanche-closures.md](design/avalanche-closures.md) | a risk by valley and winter, class C, not built; the present 95 mm rule is labelled (built) |
| World food price spikes | [design/food-price-spikes.md](design/food-price-spikes.md) | a labelled scenario card with the recorded frequency, in `game/water-demand-links-2` |
| Works on motorways | [design/feature-classes.md](design/feature-classes.md), section 14 | shown as class C, acting on nothing (built) |
