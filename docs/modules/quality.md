# Water quality module (roadmap module 6)

Code: `sim/upstream-sim/src/quality/` (`mod.rs`, `loads.rs`, `river.rs`, `lake.rs`,
`aquifer.rs`, `treatment.rs`, `health.rs`, and the chain: `sources.rs`, `coupling.rs`,
`supply.rs`). Design context: `docs/design.md` sections 3.4, 5.4, 9; proposal and sources:
`docs/research/quality.md` section 7. The chain (sections 8 to 12 below) is wired into
`basin.rs` (`QualityLayer`) and run by `upstream-cli quality`.

The module owns no water balance. It takes the flows and volumes of the hydrology (rivers,
lakes, aquifers) and advances constituent masses one day at a time. Section 4 is the original
proposal of what the hydrology had to expose; section 9 describes what is implemented.

Units everywhere: concentrations in mg/L (= g/m3; faecal coliforms in CFU per 100 mL, lake
phosphorus and chlorophyll in ug/L), masses in g (CFU), volumes in m3, flows in m3 per day,
temperatures in degrees C, time in days. Nitrate is tracked as nitrogen (g N) and converted to
nitrate (x 4.43) for guideline checks.

## 1. Core: the mixed box

`mixed_box_step(m0, load, volume, outflow, k, dt)` solves dM/dt = L - (q/V + k) M exactly
(completely mixed reactor, Chapra 1997; the per-day exponential solution is also used by
DynQual, Jones et al. 2023). It returns the new mass, the mass leaving with the outflow and the
mass lost by decay, and the balance `m1 = m0 + load - out - decay` holds to rounding. Every
reach, lake and aquifer cell is such a box. The concentration is mass over (mean) volume, which
is the "upstream load plus local load minus decay, divided by flow" arithmetic of WorldQual and
DynQual with the reach residence time included.

## 2. Components and equations

| Component | Equation, source | Status |
|---|---|---|
| Reach temperature | dT/dt = (Qin/V)(Tin - T) + K/(rho cp H)(Te - T), Te = air temperature + offset; equilibrium-temperature heat exchange (Edinger, Brady and Geyer 1974); K = 30 W/m2/K | structure standard, K assumed |
| BOD | k = k20 theta^(T-20), k20 = 0.35 1/d, theta = 1.047 (DynQual, Jones et al. 2023, GMD 16, 4481, eq. 4, citing Van Vliet et al. 2021 and Wen et al. 2017) | verified in the DynQual text (page 4486) |
| Faecal coliforms | k = kd theta^(T-20) + ks I (1-e^(-ke H))/(ke H) + v/H (DynQual eq. 5; Mancini 1978; Auer and Niehaus 1993; Reder et al. 2015) | **corrected**: DynQual table 1 values kd = 0.82 1/d, theta = 1.07, ks = 0.0068 m2/W, ke = 0.0931 TSS + 0.881 1/m (default TSS 0), v = 1.656 m/d replace the assumed 0.7, 1.07, 0.005, 1, 0.1; verified |
| TDS, chloride | conservative (DynQual) | verified |
| N, P in streams | net removal k = v/H, v_N = 0.1, v_P = 0.02 m/day; N removal with theta = 1.07 | assumed, calibrate. Alexander et al. 2000 (Nature 403, 758, table 1) give first-order N loss rates by flow class (0.455, 0.118, 0.051, 0.005 1/d for Q below 28.3, to 283, to 850 and above 850 m3/s), not settling velocities, and nothing for P; the velocities are therefore not sourced |
| Loads | people x emission x (1 - removal); emission 60 g BOD, 11 g N, 1.8 g P, 1.3e10 CFU per person and day | BOD 60 g verified (Directive 91/271/EEC; DynQual table S1 row 60 g); FC **corrected** to 1.3e10 from DynQual table S1 (range 4.7e9 to 1.9e10; was an unverified 2e9); N 11 g (TKN) confirmed through a course sheet quoting ATV-A 131 (2000) table 1, P 1.8 g only in a secondary entry, an Austrian source gives 8.8 g N and 1.5 g P per EW60; standard not opened, partly verified |
| Diffuse load | surplus x area x delivery x runoff / mean runoff (clamped), cf. SPARROW (Smith et al. 1997) and Global NEWS (Seitzinger et al. 2005) | form standard |
| Lake phosphorus | steady state TP = L/(q_s(1+sqrt tau)) (Vollenweider 1976) run dynamically with sigma = 1/sqrt(tau) per year | identity shown in a test |
| Chlorophyll | log10 Chl = 0.91 log10 TP - 0.435 (OECD, Vollenweider and Kerekes 1982), times 1.07^(T-15) heuristic | **not found in a primary source**; the comparison table of Phillips et al. 2008 (Aquat. Ecol. 42, table 2) lists slope 0.910 and constant -0.432 for Vollenweider (1976) and slope 0.79, constant -0.432 for OECD (1982), so the pair is at best an approximation of one of them; the OECD report itself was not retrievable |
| Bloom risk | logistic in chlorophyll (WHO alert level 1: 10 ug/L), epilimnion temperature (about 20 C), stratification | thresholds verified (secondary), shape heuristic |
| Internal load | anoxic release 10 mg P/m2/day (Nuernberg 1997 via a 2020 lake study: 6.1 meso, 10.8 eutrophic, 25.6 hypertrophic, none oligotrophic) from a mobile sediment store | second-hand, flagged; Nuernberg 1988 is Can. J. Fish. Aquat. Sci. 45, 453 (the L&O 33, 1190 citation could not be matched) |
| Hypolimnetic oxygen | AHOD = 0.2 + 0.05 Chl g O2/m2/day (anchored on the Mortimer 1941 limits 0.25 and 0.55) | heuristic |
| Vadose nitrate delay | cascade of n linear reservoirs, tau = depth x theta / recharge (Ascott et al. 2017) | form standard |
| Aquifer nitrate, salinity | mixed box with denitrification rate and conservative salt | standard |
| Geogenic As, F | static probability and concentration maps (Podgorski and Berg 2020, 2022) compared with guidelines; well drawn from caller-supplied uniform numbers | inputs |
| Treatment | log removal per stage, additive; chemical removal fractions multiplicative; rain and bloom multipliers (0.5 for coagulation-filtration, 0.7 for UV) | log ranges from WHO/Health Canada/Norwegian table (search summaries), chemical removals assumed |
| Distribution | intermittent-supply recontamination share | heuristic |
| Health | cases = pop x baseline x RR(water, sanitation, handwashing, filter) x flood x days/365; Wolf et al. 2022 (Lancet 400, 48-59) | RRs 0.70, 0.50, 0.76, 0.53, 0.48 verified (abstract and table 1); limited 0.81 and basic 0.79 now taken from table 1 (improved source not on / on premises, 0.79 has CI 0.60-1.03), as a mapping onto the JMP rungs; Wolf et al. 2023 (Lancet burden analysis) gives only 0.48, 0.53 and 0.70 in its main text |

Guideline values (`aquifer::Guidelines`), verified in the WHO Guidelines for drinking-water quality,
4th edition incorporating the 1st addendum (2017), chemical fact sheet table: nitrate 50 mg/L as NO3
("based on short-term effects"), arsenic 10 ug/L (A, T: provisional), fluoride 1.5 mg/L,
microcystin-LR 1 ug/L (P: provisional). The 2020 WHO background document "Cyanobacterial toxins:
microcystins" (section 8.1) keeps the provisional lifetime guideline value of 1 ug/L and adds a
short-term value of 12 ug/L (about two weeks) and a recreational value of 24 ug/L; none replaces 1.

## 3. API summary

- `quality::river::RiverQuality::new(downstream, depth_m, RiverParams)`; per day
  `step(&[ReachWater], &[ReachWeather], &[Loads]) -> Vec<ReachDay>`; state per reach
  `ReachQuality { temp_c, mass: Loads }`; `concentration(i, storage_m3)`.
- `quality::loads`: `Loads`, `Emission`, `Removal` (presets none, primary, secondary, tertiary),
  `domestic_load`, `diffuse_agri_load`. Road salt enters as `Loads::tds_g` of the winter.
- `quality::lake`: `LakeParams::new(area, volume, mean_outflow)`, `LakeState`, `LakeWater`,
  `step(&params, &mut state, &water, load_p_g, air_temp_c) -> LakeDay`,
  `who_alert_level`, `chlorophyll_from_tp`.
- `quality::aquifer`: `Vadose::new(n, tau_years).step(leaching_g)`, `AquiferQuality::step`,
  `vadose_travel_time_years`, `GeogenicHazard`, `Guidelines`.
- `quality::treatment`: `Stage` presets, `TreatmentTrain::treat(&raw, &Conditions)`, `tap_water`.
- `quality::health`: `season_outcome`, `effective_service`, `microbial_class`, `ChronicCounter`.

## 4. How the hydrology calls the module

Order per day: hydrology first, then quality with the same day's fluxes; quality never feeds
back into the water balance (a later coupling could add ice or salinity effects).

### Rivers (`basin.rs`, `river.rs`)

`RiverNetwork::step` returns only the outflow in m3/s. Quality needs, per reach and day:

| Field of `ReachWater` | Source |
|---|---|
| `storage_start`, `storage_end` (m3) | `RiverNetwork::storage` before and after the step |
| `outflow` (m3) | `out_volume` inside `RiverNetwork::step` (outflow in m3/s times 86400) |
| `local_inflow` (m3) | `local_runoff_mm * area_km2 * 1000`, including drain flow from the aquifer (already added to `runoff` in `Basin::step`) |

Proposal: add `RiverNetwork::step_detailed(...) -> Vec<ReachWater>` that returns these (or make
`step` fill a scratch struct); `RiverNetwork` already keeps the upstream-first order, and
`RiverQuality::new` builds the same order from the same `downstream` array, so `Basin` can hold a
`RiverQuality` next to its `RiverNetwork` and call
`quality.step(&water, &weather, &loads)` right after `river.step`. Reach depth H comes from
channel geometry (power law in discharge, for example Leopold and Maddock) at the mean flow;
the module takes it as an input per reach.

Per-reach inputs from the forcing: daily air temperature (`ReachWeather::air_temp_c`),
shortwave radiation (W/m2), local inflow temperature (about the groundwater temperature, the
annual mean air temperature of the unit). Loads per reach and day come from data (population,
connection and treatment share, agricultural surplus raster, road-salt policy) through
`loads::*`; `mean_runoff` for `diffuse_agri_load` is a running mean the caller keeps.

Cost per day: five boxes per reach, a few exponentials; negligible next to the land column.

### Lakes

For each lake the lake module (roadmap 3) must supply `LakeWater { volume, outflow }` per day
(mean volume and total outflow including withdrawals, spill and release), and the river module
the phosphorus load reaching it: the outflow mass of the upstream reaches from
`ReachDay::p.outflow` plus direct loads. The lake outflow carries `TP` back to the reach below:
local load of that reach = `LakeDay::outflow` (P; other constituents pass or follow the same
box, not modelled in v0). Daily air temperature as for reaches. `LakeParams::new` takes the long-term
mean outflow for the settling rate; the surface area at the current volume enters through
`area_m2` (update per step if the area-volume curve is steep).

### Aquifers (`groundwater.rs`, `karst.rs`)

Per cell and day: `AquiferWater { volume = (head - bottom) * area * specific_yield, outflow =
drained + pumping }` from `StepBalance` and the head vector (karst units: conduit plus matrix
store as volume, spring flow as outflow). Recharge (mm) from `land::step` percolation drives the
leaching: leaching g N = surplus x leaching fraction x area / 365, passed through
`Vadose::step`, whose output goes to `AquiferQuality::step`. Salt: recharge volume x recharge
TDS plus external sources (intrusion from a Ghyben-Herzberg module, irrigation return). The
same per-cell drain water leaves with the cell concentration; the load handed to the river is
`drained volume x concentration` (to be added to that reach's local load by the caller).

### Drinking water and health (turn level)

Once per season for each city: raw water from the source (river reach mean concentrations,
lake epilimnion, aquifer cell, converted to `treatment::Water`: virus and protozoa as caller-set
multiples of faecal coliforms), `Conditions { heavy_rain, bloom }` from the season's runoff
percentile and the lake `bloom_risk`, then `TreatmentTrain::treat`, `tap_water`,
`health::season_outcome` with the population groups per JMP rung. Treatment cost per m3 is the
sum of the stages.

## 5. Tests (all in the module files)

Mass: `mixed_box_step` balance; reach budgets for BOD, FC, TDS, N, P over a Y network with
changing flows (load in = outlet + decay + storage change); lake P budget including sediment
store, burial and internal load; vadose plus aquifer nitrate budget over 100 years; salt budget.
Analytical: closed reach C = C0 exp(-kt); steady state C = L/(Q + kV); chain of 200 tanks against
plug flow exp(-kT); lake steady state against the Vollenweider formula and the retention
coefficient; OECD chlorophyll at TP = 50 ug/L (12.9 ug/L); oxygen saturation 9.09 mg/L at 20 C;
nitrate guideline 50 mg/L = 11.3 mg N/L. Behaviour: ten times the flow dilutes TDS ten times;
temperature relaxes to air temperature and is damped by flow; productive lake stratifies,
blooms and goes anoxic in summer, is mixed and bloom-free in winter, a low-load lake stays
oxic; halved fertiliser leaves nitrate unchanged for 10 years and lower after 60; heavy rain and
blooms lower log removal; polluted tap water downgrades the service level; flood multiplier 1.4.
Non-negative states are asserted in the long runs.

## 6. Known limits

- Single-box lake phosphorus: the hypolimnetic release enters the whole-lake pool at once.
- Lake thermal scheme is a two-layer heuristic, no ice, constant epilimnion depth; sediment
  area below the thermocline is a fixed fraction of the lake area.
- Daily mixed boxes cannot represent travel through several reaches within a day beyond the
  reach chain itself; short reaches may need sub-daily steps.
- Relative risks of the health model multiply (independence assumed), and limited and basic
  rungs are placeholders; no QMRA dose-response yet.
- N and P in rivers have no particulate fraction or resuspension.
- Treatment: chemical removal fractions and bloom factors are typical values, not measured.

### Plausibility of health events

Finding (2025 audit of the campaign): the event "Disease outbreak" fired in all 296 seasons of a
1950-2023 campaign, at 7.8 deaths per 100,000 and season in the 1950s and 4.3 in 2023. Cause: the
case fatality of `health::HealthParams` (0.0005 deaths per episode) is a low-income value for
children under five, while the incidence of the Austrian table (1.5 episodes per person and year
against unimproved water, 0.27 at the best rung, anchored on the UK IID2 community incidence,
Tam et al. 2012, Gut 61, 69-77) is an all-age value. Their product, applied to everybody, gave
about 3 to 8 deaths per 100,000 per season (12 to 30 per year), 10 to 20 times the order of
magnitude of a high-income country, and the outbreak threshold (2 per 100,000) lay below it.
It was neither a per-year against per-season mix-up (days/365 is applied once) nor a dose-response
error: the relative risks are the Wolf et al. 2022 values and are unchanged.

Reference figures: the age-standardised diarrhoeal death rate of high-income regions is far below
the global 16.4 per 100,000 of 2023 (GBD 2023 enteric infections; global 74.1 in 1990), and IHME
reports under 1 death per 100,000 for children under five in high-income regions (IHME news
release, December 2024). The Austrian all-age value was not read from the IHME tool in this audit
(the Our World in Data chart and the EEA series for children under five list Austria but could
not be fetched); the target of about 1 per 100,000 and year for all diarrhoeal causes, of which
water is a part, is an assumption to be checked. Outbreak scale for failures of treated supply:
Milwaukee 1993 (Cryptosporidium, about 400,000 cases, about 70 deaths among 1.6 million people,
about 4 per 100,000) and Walkerton 2000 (7 deaths among about 5,000 people); these are recalled
figures, not yet checked against the primary reports (MacKenzie et al. 1994, NEJM 331, 161-167;
O'Connor 2002 inquiry report).

Fix: `supply.case_fatality` is a regional input (`regions/austria/quality.toml`, 0.00005 per
episode, a design choice about one tenth of the low-income default; the code default stays the
low-income value for regions that do not set it). The model gives 0.8 deaths per 100,000 in the
first 1950 seasons falling to 0.43 in 2023 (3.1 to 1.7 per year) as the sewer share rises. The
outbreak threshold is 1.5 per 100,000 and season (`regions/common/rules.toml`), so the event fires
for a flood on untreated, faecally contaminated supply (about 1.7) but not for a flood on treated
water (about 0.8) or normal seasons. Outbreak frequency over 1950-2023: 296 of 296 seasons before,
0 of 296 after (test `real_campaign_health_events_are_rare`, ignored, needs the package).
Tests: `supply_quality::health_plausibility_tests` (normal Austrian conditions below the
threshold, flood without treatment above it).

Open: the epidemic loss condition (20 per 100,000 in two seasons) cannot be reached with
high-income fatality; a cholera-class scenario with its own case fatality would be needed. The
margin of the failure case over the threshold is small (1.7 against 1.5), because the model
carries only the incidence multiplier of Wolf et al. and no outbreak-scale pathogen dose
(QMRA dose-response, Haas et al.; not implemented).

## 7. Open questions

1. OECD chlorophyll coefficients (0.91, -0.435) and the OECD P retention: the report is still not retrieved (open).
2. DynQual Table 1 and Table S1: FC constants and per-capita emissions done (2026-11); treatment removal values of DynQual not read.
3. WHO 2020 microcystin background document: done, the provisional lifetime value stays 1 ug/L (short-term 12, recreational 24).
4. N and P loads (11 g, 1.8 g) from ATV-DVWK-A 131 / DWA-A 198 itself (open, partly verified through secondary sources).
5. Wolf et al. 2023 ladder risk ratios for the basic and limited rungs: not in the main text; mapped from Wolf 2022 table 1.
6. Does the game need sub-daily steps or particulate P?

## 8. Loads per unit and day (`sources.rs`)

`unit_day(unit, params, runoff_mm, mean_runoff_mm, air_c)` gives, per unit catchment and day,
the loads entering the reach (`to_river`), the domestic part, and the nitrogen leaching to the
aquifer (`leaching_n_g`).

| Source | Equation | Inputs |
|---|---|---|
| Wastewater plants (point sources) | `domestic_load(persons served x plant_scale, emission, removal of the level)`; removal presets none, primary, secondary, advanced (= tertiary) from `loads.rs` | plant list per unit (persons, level), `plant_scale` = unit population in the year / in the list's reference year |
| Unsewered population | persons x (1 - sewer connection) x emission x (1 - on-site removal) | unit population, sewer connection series, on-site removal (BOD 60 %, FC 1 log, N 20 %, P 30 %, assumed) |
| Combined-sewer bypass | share of the plant load untreated when runoff > ratio x mean runoff (heuristic) | `sewer_overflow.*` |
| Diffuse N and P | surplus (kg/ha/yr) per cropland and grassland x area x delivery, scaled with runoff / mean runoff, clamped (`diffuse_agri_load`; SPARROW, Smith et al. 1997; Global NEWS, Seitzinger et al. 2005) | land use, surplus per class, scaled by year with the Eurostat national series |
| N leaching | (surplus x leaching share + deposition x land x deposition leaching) / 365 to the vadose zone and aquifer or karst | `nutrients.*` |
| Natural P export | `p_background` kg/ha/yr on all land | assumed |
| Atmospheric deposition (optional) | `deposition_n` kg N/ha/yr on all land, surface and leaching parts; 0 switches it off (`--deposition`) | assumed 12 |
| Road salt | on days below `salt_below_c`: salted km (class weights x km) x width x dose, as dissolved solids | road length per class from OSM, `roads.*` |

The sewage returned by the water-use module (`ReturnKind::Wastewater`) is a water flow only; its
constituent mass is carried here, so nothing is counted twice.

Limits: plant levels are held constant over the years (older plants were less advanced); the
runoff that scales surface delivery is that of the previous day; FC from grazing is not
modelled, so the river FC comes from the plants only.

## 9. Couplings in the basin (`coupling.rs`, `basin.rs`)

`basin::QualityLayer::new(river, loads, local_water_temp_c)` plus the optional parts:

- **Lakes** (`QualityLayer::lakes[reach] = Some(LakeReach)`). For a reach with a water body the
  river box holds only the reach's own water; its outflow is the water body's inflow
  (`RiverDay::body_inflow_m3`, new). The lake takes that mass, runs `quality::lake::step` for
  phosphorus, chlorophyll, stratification and oxygen, and mixed boxes for BOD, FC, TDS and N (the
  river's decay rates at the surface temperature, settling and net removal over the mean
  depth). Release and intake leave with the lake concentration; the mass released flows to the
  downstream reach, with the lake surface temperature
  (`RiverQuality::step_with_outlets`, hook per reach). `BasinDay::lakes` holds the budgets.
- **Aquifers and karst** (`QualityLayer::groundwater`). Per unit the leaching of
  `sources.rs` is split by the karst share: the non-karst part passes the vadose cascade
  (`Vadose`, mean travel time = depth x water content / recharge) into the aquifer cell's mixed
  box; the karst part goes directly into the karst store's box. Drain mass (cell) and spring mass
  (karst, minus the part withdrawn at the spring) enter the unit's reach with the local load the
  same day (`BasinDay::groundwater`). Recharge carries geogenic dissolved solids. Pumping and
  spring intakes leave with the store concentration. `Basin::spin_up_groundwater_quality` fills
  the stores with the steady state for mean flows (a store without outflow is capped at 200 years
  of residence).
- **Mass balance.** Tests close the budgets: lake (all constituents, run budget of TDS,
  N, P through the basin), groundwater N (leaching in = river + denitrified + storage change,
  and drain plus spring mass = local load seen by the river).

## 10. Drinking-water chain per demand node (`supply.rs`)

`QualityLayer::supply = Some(SupplySystem)` runs after the allocation of each day:

1. **Raw water**: the public claims of a node name the sources and volumes that supplied them
   (`ClaimResult::withdrawals`); the raw water is the volume-weighted mix of the sources'
   concentrations (river reach, lake box, karst store, aquifer cell; external supplies count as
   clean). Faecal indicator of springs and wells is an input baseline that rises with heavy rain
   (fast conduit flow); virus and protozoa are ratios to it; microcystin follows lake chlorophyll
   in bloom.
2. **Treatment**: a train per source class (`regions/<country>/quality.toml`, stage names of
   `treatment.rs`) is applied to each source before mixing, with the day's heavy-rain and bloom
   conditions; cost per m3 is the sum of the stages.
3. **Tap water**: `tap_water` with the intermittent-supply share. People on their own wells
   (non-public household claims) drink the raw groundwater.
4. **Health**: per day and group (public x sewer or on-site sanitation, private x ...) the service
   level is capped by the tap water (`effective_service`) and `season_outcome` gives cases and
   deaths; they add up over the season.

`Basin::season_report()` returns per node `NodeSeason` (cases, deaths, cost, tap and raw nitrate
mean and maximum, mean indicator count, compliant days, microbial and nitrate failure days, mean
relative risk, person-years above the nitrate guideline) and resets the counters; `BasinDay::supply`
has the daily values (raw, treated, tap, source shares, service level) for the game's panels.

Not wired: arsenic and fluoride (static maps are not part of any region yet; the hazard types
exist), distribution-network ingress beyond the intermittent share.

## 11. Running and validating

```
upstream-cli quality <units_dir> <forcing_dir> <discharge.csv> <latitude_deg> --params FILE \
  --lithology PREFIX --karst-table FILE --aquifer-table FILE --latitude-raster FILE \
  --loads DIR --region regions/<country>/quality.toml --demand-dir DIR \
  [--water-use FILE --supply-year Y] [--obs DIR] [--reference FILE --catchment NAME] \
  [--eval Y0-Y1] [--lake UNIT,AREA_KM2,VOLUME_M3] [--out DIR]
```

or `uv run --project pipeline python -I pipeline/build_region.py <catchment.toml> --steps loads,quality`.
The command prints the outlet means, the annual budget, groundwater nitrate, the river
temperature comparison and the published reference values, and writes `quality-daily.csv`,
`quality-loads.csv`, `quality-wt.csv` and `quality-supply.csv`. Results: `docs/validation.md`.

## 12. Data and licences

| Data | Used for | Licence (checked) | Shipped |
|---|---|---|---|
| HydroWASTE v1.0, Ehalt Macedo et al. 2022, ESSD 14, 559, doi 10.6084/m9.figshare.14847786 | wastewater plants: location, persons served, treatment level | CC BY 4.0 (figshare record, 2026-11) | processed table yes, with attribution |
| EEA UWWTD plant data | alternative plant source | public GIS layers with INSPIRE access limits; downloads need Eionet login; not used | no |
| ESA WorldCover 2021 v200, Zanaga et al. 2022 | land use (cropland, grassland, forest, built-up) | CC BY 4.0 | per-unit areas yes |
| Eurostat aei_pr_gnb (gross nutrient balance, Austria) | surplus level and trend of N and P per ha of agricultural area | Eurostat reuse policy, CC BY 4.0 | series yes |
| OpenStreetMap via Geofabrik | road length per class and unit | ODbL 1.0 (share-alike) | **offline only**; the per-unit table is not shipped |
| eHYD (BML): WT-Monatsmittel, spring temperature and conductivity | validation, recharge TDS | CC BY 4.0 (as the other eHYD data used) | no (validation only) |
| BML Nitratbericht 2024, Zusatzband | published nitrate values for comparison | publication; values quoted with source | quoted |

Not found as open data: station time series of river nitrate or phosphorus for the Ybbs (the EEA
Waterbase discodata endpoint returned errors on 2026-11-23, the Austrian GZUEV chemistry data are
published in reports, not as an open download that was located; GEMStat has no Ybbs station
that was checked).

## 13. How to add a region

1. `regions/<country>/region.toml`: name the sources under `[sources]`
   (`wastewater_plants`, `landuse`, `roads`, `nutrient_surplus`, `water_temperature`) and fill
   `[quality]` (country codes, URLs, paths of the two tables below). A source that does not exist
   yet is a function in the pipeline step `loads` of `pipeline/build_region.py` that writes the same
   CSV layout (`plants.csv`: unit, name, pop_served, discharge_m3d, level, design_cap, status;
   `landuse-units.csv`: unit, area_ha and `<class>_ha`; `roads-units.csv`: unit, major_km,
   minor_km, local_km; `surplus.csv`: year, n_kg_ha, p_kg_ha, uaa_kha; `quality-obs/stations.csv`).
   HydroWASTE, WorldCover, Eurostat and OSM cover most countries (change the ISO and Eurostat codes).
2. `regions/<country>/quality.toml`: sewer connection series, plant reference year, nutrient
   surplus per class and delivery shares, deposition, road salt, bypass, supply trains and
   microbial baselines, health baseline. Every number carries `status` and `source`; keys left out
   fall back to `regions/common/quality.toml`.
3. `regions/<country>/quality_reference.toml`: published values (nitrate, temperature) to compare with.
4. Demand tables (`upstream-cli demand`) give the population per unit and year; the water-use
   table gives the demand nodes. Nothing in the Rust code names a region.
