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
| Turbidity | raw turbidity of surface sources from the suspended sediment (1.5 mg/L per NTU); filtration removes 98 / 90 / 99 %; disinfection loses up to half its log removal between 1 and 5 NTU; coagulation cost elasticity 0.25 (`docs/modules/sediment.md`) | SSC-turbidity verified (van Hamel et al. 2025), elasticity from the working draft of Dearmont et al. 1998, shielding size estimated |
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

The concentration reported for a unit with a lake or reservoir is that of the water that left it (mass out over water
out, `LakeReach::outflow_concentration`), as for a reach. Until 2026-12-16 it was the lake's mass over its volume at the
end of the day: a lake of 0.4 hm3 on the Wuerm, empty at the end of most seasons, showed 212 mg/L nitrate-N in one
season where 9 left it.

For each lake the lake module (roadmap 3) must supply `LakeWater { volume, outflow }` per day
(mean volume and total outflow including withdrawals, spill and release), and the river module
the phosphorus load reaching it: the outflow mass of the upstream reaches from
`ReachDay::p.outflow` plus direct loads. The lake outflow carries `TP` back to the reach below:
local load of that reach = `LakeDay::outflow` (P; other constituents pass or follow the same
box, not modelled in v0). Daily air temperature as for reaches. `LakeParams::new` takes the long-term
mean outflow for the settling rate; the surface area at the current volume enters through
`area_m2` (update per step if the area-volume curve is steep).

### Aquifers (`groundwater.rs`, `karst.rs`)

Per cell and day: `AquiferWater { volume, outflow = drained + pumping + lateral outflow }` from `StepBalance`
(volume: the cell's mixing volume where the quality table turns the opt-in tool of section 9 on, else the saturated volume
`(head - bottom) * area * specific_yield`) (with `link_flow`, the Darcy flow of
every link over the day) and the head vector (karst units: conduit plus matrix
store as volume, spring flow as outflow). Recharge (mm) from `land::step` percolation drives the
leaching: leaching g N = surplus x leaching fraction x area / 365, passed through
`Vadose::step`, whose output goes to `AquiferQuality::step`. Salt: recharge volume x recharge
TDS plus external sources (intrusion from a Ghyben-Herzberg module, irrigation return). The
same per-cell drain water leaves with the cell concentration; the load handed to the river is
`drained volume x concentration` (to be added to that reach's local load by the caller). The
lateral outflow to neighbouring cells carries the cell's nitrate and solids with it
(`GroundwaterQuality::receive_lateral`, upwind, at the end of the day, mass conserved): an upland
cell without a drain hands its leaching down to the valley cells that drain to the river. Without
this transport (until 2026-11-25) such a cell kept all its leaching and lost it only to its wells,
so its nitrate rose to leaching / pumping: 145 to 245 mg NO3/L in the tap water of the lowland
units of the Ybbs at Greimpersdorf (Haag 158 mg/L beside a river of 20 mg/L); test
`coupling::lateral_aquifer_flow_carries_nitrate_downhill`.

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

- **River nitrate against measurements** (validation entry 2026-12-17, nitrogen surplus of the regions; mean 2015-2019, 10 km
  map): 93 to 95 % of the resolved rivers are within a factor 2, median ratio 0.95; on 5 km 90 %, ratio 0.89. The Krems at Ansfelden stays at a fifth of
  the measurement: its catchment shares a unit with a larger area and is not resolved on either map.
- **Judge nitrate on campaigns from 1961** (entry 2026-12-22-01). A run that starts in 2013 scores the start state, not the
  model: its median groundwater ratio was 0.95 where a campaign gave 1.47. With the ramp of 2 to 10 % the campaign gives
  1.19 and errors of 0.499 / 0.503 (halves 0 / 1); the rivers 0.325 / 0.332 with a median ratio of 1.00.
- **Arable east too low**: Suedliches Wiener Becken-Ostrand [DUJ] 0.31 of the measurement, Wulkatal 0.33, Parndorfer Platte
  0.34. The inflow is too dilute and the cells renew in 60 to 110 years. The mixing volume with less deposition helps
  (entry 2026-12-22-02, not adopted).
- **South-eastern Molasse hills too high**: Huegelland Raab West 4.2 times, Huegelland zwischen Mur und Raab 2.8 times.
- **Dry brooks.** Where the hydrology leaves a small stream almost dry (Bavarian Molasse, Weinviertel), the waste water
  of a plant is hardly diluted; five units have less than 0.02 m3/s below a plant.
- Groundwater nitrate against the GZUEV groundwater bodies (2015-2019 means, BML Nitratbericht 2024,
  Zusatzband), Ybbs at Greimpersdorf, with the denitrification of section 9 tuned on two bodies:
  Molasse units 27.4 mg NO3/L (NOe Alpenvorland 27.0, tuned), Flysch units 8.3 (Flyschzone 8.1,
  tuned); not tuned: Quaternary units 16.6 (Ybbstal / Ybbser Scheibe 26.9: low by 38 %, the
  valley cells receive denitrified water from the Molasse and Flysch cells), limestone units 2.8
  and Opponitz 1.7 (Noerdliche Kalkalpen 4.5: low). These are the values of 2026-11-25-05; on the packages of
  2026-12-17 the same parameters gave only 16.1 for Molasse, and the check failed. With the regional surplus, the
  interflow share and the two shares tuned again: Molasse 27.1, Flysch 8.2 (tuned), Quaternary 33.6 (26.9: high by
  25 %), limestone 2.3 and 1.8 (4.5: low), outlet river 4.4 mg NO3/L (Ybbs at Amstetten, 20 km below, 8.28). The leaching
  share of the surplus is 0.45, not tuned: the Austrian inventory's FracLEACH 0.15 of the N inputs (Eder et
  al. 2015, lysimeters, arable about 0.25 and grassland about 0.02; secondary) is about 0.45 of the
  surplus at the national inputs of 129 kg N/ha and surplus of 40 kg N/ha (Eurostat aei_pr_gnb,
  2015-2019); it was 0.30 until 2026-12-17.
  `actions::tap_water_tests::measure_tap_water_nitrate_on_the_packages` (ignored) measures it.
- The mixing volume of section 9 is a negative result and stays off (validation entry 2026-12-21-01). With it the
  error of the GZUEV comparison falls to 0.465 / 0.459 (halves 0 / 1, mean absolute log ratio) from 0.488 / 0.502 with
  the hydrology's volume, and the passive Austria campaign keeps 0.913 safe water in 1960 (0.923 without).
  The south-eastern hills stay high (Huegelland zwischen Mur und Raab 19.9 against 7.7 mg NO3/L, Huegelland Raab West
  16.7 against 4.8), and the Ybbs Molasse units rise to 35.6 mg NO3/L against the NOe Alpenvorland mean of 27.0 (the
  reduced share of 0.05 was tuned on the thick volume of the hydrology): the ignored tap-water test fails there; it
  already failed before on the Flysch units (10.0 against 8.1 within a fifth; 14.5 with the mixing volume). A refit of
  the reduced shares with the mixing volume (2026-12-21, range 0.05 to 0.5 after the half-life classes of Kunkel and
  Wendland 2019) was a negative result: GZUEV half 0 wants Molasse 0.05 and Flysch 0.5 (0.459 / 0.456), the Ybbs
  Molasse about 0.35; neither brings the Ybbs closer than main, so the shares stay 0.05 and 0.18 and the tool stays
  off. Nor does it rescue the flood-peak sets (half 0 0.515 with or without it): their foreland nitrate is set by the
  recharge, a fifth of main's on the Bohemian Massif, not by the storage.
- A nearly dry aquifer cell (saturated volume below `DRY_CELL_M3`, 1e4 m3) keeps at most the
  concentration of the water entering it; the rest is held in the unsaturated zone above it and
  returns when the cell fills (`GroundwaterQuality::held_n_g`; test
  `a_dry_cell_holds_its_nitrate_above_it_until_it_fills`). Before, such cells reached 1e9 mg/L.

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

Reference figures (checked 2026-11 against the sources named; "calc" marks own arithmetic):

| Figure | Value | Source | Status |
|---|---|---|---|
| Diarrhoeal deaths, world | 1.17 million in 2021, 2.93 million in 1990 | GBD 2021 Diarrhoeal Diseases Collaborators, Lancet Infect. Dis. 2025, 25, 519-536 (doi 10.1016/S1473-3099(24)00691-1), abstract | verified |
| All-age death rate, world, 2021 | 14.2 (male) and 15.4 (female) per 100,000 and year | same paper, table "Global, all ages" | verified |
| All-age death rate, high-income super-region, 2021 | 2.3 (male) and 3.2 (female) per 100,000 and year; under 5 years 0.7; 70 years and older 15.5 and 18.3 | same paper, table; text: "less than one death per 100 000 population in children younger than 5 years in the high-income super-region" | verified |
| Trend and cause in high-income countries | the rate rose by about 250 % from 1990 to 2021; "C difficile was the main cause of diarrhoea-related deaths in high-income countries in 2021" | same paper | verified; these deaths are mostly healthcare-associated, not waterborne |
| Austria, all ages | not found: the IHME tool and the Our World in Data chart (non-redistributable GBD data) could not be read, Eurostat (hlth_cd_aro) has only A00-B99, Statistik Austria publishes no A00-A09 line in the 2025 release | - | unverified |
| Milwaukee 1993 | 403,000 people with watery diarrhoea (MacKenzie et al. 1994, NEJM 331, 161, abstract); 1.61 million in the area (Corso et al. 2003, Emerg. Infect. Dis. 9(4), wwwnc.cdc.gov/eid/article/9/4/02-0417); 54 deaths on death certificates in two years against 4 before (Hoxie et al. 1997, Am. J. Public Health 87, 2032), about 69 deaths in Corso et al. 2003, mostly people with AIDS; 4.3 per 100,000 (calc) | as named | verified (69 paraphrased) |
| Walkerton 2000 | about 2,300 seriously ill and 7 deaths (Hrudey et al. 2003, PubMed 12638998); about 5,000 residents (WHO Disease Outbreak News, 30 May 2000); 140 per 100,000 (calc) | as named | verified |

The previous text quoted 16.4 per 100,000 for 2023 (age-standardised, GBD 2023) and 74.1 for 1990;
those were not found in a citable source and are replaced by the GBD 2021 figures above. The model's
water-attributable diarrhoeal deaths in Austria (3.1 per 100,000 and year in 1950, 1.7 in 2023) lie at
the high-income total of all diarrhoeal causes (2.3 to 3.2 per 100,000 and year), most of which is
C. difficile in the elderly and not waterborne; the water-attributable part is therefore probably
too high by a factor of several. It is left unchanged (open issue): the Austrian value and the
waterborne share are not known from a source, and the outbreak event depends on the margin below.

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

Margin of the outbreak event (checked 2026-11). A flood on untreated, faecally contaminated supply
gives about 1.7 deaths per 100,000 in the season against the threshold of 1.5. Outbreak records:
waterborne outbreaks in Europe after heavy rain or by cross-connection have high attack rates but
rarely deaths: Nokia, Finland 2007 (sewage effluent in the network, about 8,450 ill, attack rate 53 %
in the contaminated area; PubMed 20843387), Östersund, Sweden
2010 (Cryptosporidium, about 27,000 ill, 45 % of the inhabitants, no deaths reported; Emerg. Infect. Dis. 20(4),
wwwnc.cdc.gov/eid/article/20/4/12-1415), Askøy, Norway 2019 (Campylobacter after heavy rain through
cracks in a reservoir, 1,573 cases among 6,108 people; PubMed 32885779); deaths in these outbreaks
were not found in the abstracts (not verified either way). Cann et al. 2013 (Epidemiol. Infect. 141,
671) list 87 waterborne outbreaks after extreme weather, heavy rain and flooding most often, 53.7 %
through contamination of the drinking-water supply; their death figures are global and not usable
for Europe. A review of outbreaks after floods in Europe (Euro Surveill. 2020, PubMed 31169886) names
heavy rainfall and cross-connections as the main driver. Treated supplies that failed: Milwaukee 4.3
and Walkerton 140 deaths per 100,000 (table above). So deaths of 1 to 5 per 100,000 in a season occur
only in rare failures with a vulnerable population, and most European flood outbreaks have none:
the failure case of the model (1.7) lies inside that spread and the threshold (1.5) separates it from
a flood on treated water (0.8). No change; the margin stays thin by construction, and the cholera
model, not the incidence model, carries the severe outcomes.

Own wells and the river (2026-11). The smoke test on the Ybbs at Greimpersdorf package failed with
"Disease outbreak: 1.6 deaths per 100,000" in the first season, while Ybbs-Opponitz stayed at 1.3
(the check of the fix of 73744f6 ran on Opponitz only, so the fault is older than the merges
since; at 73744f6 itself the Greimpersdorf package gives the same 1.6). Cause: the allocation gives
a household claim on its own wells every source linked to the node in order, and where the
groundwater source of a unit cannot cover the claim (the smoke game runs at demand stress 3) the
rest comes from the river. The health chain mixed that river water into the raw water the
private households drink: the river carries 2,000 to 3,000 faecal coliforms per 100 mL in the
1950s (little treatment, 20 % sewer connection), the service of those people dropped from basic
to unimproved (relative risk 0.79 to 1.0) and the units of Waidhofen and its valley reached 1.8
deaths per 100,000, the catchment 1.56, above the threshold. Opponitz has few such units. Fix
(`supply::node_day`): the drinking water of households on their own wells is the groundwater
share of the claim (spring and aquifer sources); a node without groundwater link keeps all its
sources. The river top-up is garden, washing and stock water. Result over the first 56 seasons of
the smoke game: Greimpersdorf 1.56 (season 0) to a median of 0.84 and a maximum of 1.38;
Opponitz 0.79 median and 1.32 maximum before, 0.78 and 1.30 after. Test
`own_wells_topped_up_from_the_river_drink_groundwater`. The margin to the threshold (1.5) stays
thin in the worst season by construction (see above); `frontend/check.sh` runs the smoke test on
both packages.

The epidemic loss condition (20 per 100,000 in two seasons) cannot be reached by the incidence
model with high-income fatality; the cholera scenario below supplies a pathogen with its own case
fatality.

### Severe epidemics: cholera (`epidemic.rs`, `supply.rs`)

Purpose: real failure modes produce real epidemics, normal play stays as it was. Cholera needs
introduction and spreads only while the supply or the hygiene fails; the diarrhoea model of the
sections above is unchanged and runs next to it.

**Model.** Per demand node, fractions of its people: susceptible `s`, exposed `e` (infected, in the
incubation, not yet shedding), infected `i` (shedding, with or without symptoms), recovered `r`,
environmental load `w`. Tien and Earn (2010, Bull. Math. Biol. 72, 1506-1533) SIWR model, eq. (1)
of the paper in the non-dimensional form restated in arXiv:1605.06790, with loss of immunity (the
exponential model of the same paper) and an exposed compartment (SEIWR):

```
(1)  s' = omega r - lambda s
(2)  e' = lambda s - kappa e                 kappa = 1 / incubation
(3)  i' = kappa e - gamma i
(4)  r' = gamma i - omega r
(4a) w' = xi (i - w)
```

The water route replaces the bilinear term `beta_W s w` of Tien and Earn by the saturating
dose-response hazard that Codeco (2001, BMC Infect. Dis. 1, 1) uses for the aquatic reservoir,
fed by the concentration in the drinking water of the node:

```
(5)  v = rho phi c / 100                   Vibrio per mL; c = faecal indicator per 100 mL of the water,
                                           phi = share of that indicator from infected people
(6)  d = V v a m                           dose per person and day, V = 2 L, a = acid barrier, m = public-health multiplier
(7)  P = 1 - [1 + d (2^(1/alpha) - 1) / N50]^(-alpha)      beta-Poisson, per person and day
(8)  H = -ln(1 - Pbar),  lambda = H + beta_I i,  new infections n = s (1 - exp(-lambda))
     cases = sigma x onsets (kappa e),        deaths = f(h) cases
(9)  f(h) = f_treated + (f_untreated - f_treated) (1 - h)
(10) R0 = (beta_I + beta_W) / gamma         linearised threshold (Tien and Earn eq. 2 with mu = 0;
                                           the exposed stage does not change R0 without mortality)
```

`c` is the tap water indicator after the treatment train, the heavy-rain loss of log removal
(`treatment.rs`), the intermittent-supply ingress and a sewer cross-connection
(`SupplyParams::cross_connection_share`), so treatment, flood, intermittent supply and a
cross-connection all act through the existing chain; people on their own wells drink the raw
water (`private.bacteria`). `phi` is per source: for river and reservoir sources the routed tracer
below, for springs, aquifers and a cross-connection the node's own load `w` (the local route); the
treatment and ingress act on the infected part like on the indicator. `Pbar` averages (7) over the
public and private people. `beta_I = gamma R_d m h` with `h` the relative risk of the node's
sanitation (sewer 0.53, improved 0.76) and hand washing (0.70, Wolf et al. 2022), so in a sewered,
treated setting `R_d h < 1`. Each transition is exact per day (`new = s(1 - e^(-lambda))`, onsets
`e (1 - e^(-kappa))`, recoveries `i (1 - e^(-gamma))`): compartments stay in [0, 1] and sum to one
(test). With one-day steps the mean delay from infection to onset is a little longer than the
incubation (test `incubation_delays_the_cases`: 1.5 to 2.6 days). Below `min_infectious` infected
persons (`e + i`, country equivalents; the catchment is a sample scaled by the adapter) the node's
infection is set to zero (stochastic fade-out).

**Transport down the rivers** (`basin.rs` `PathogenTransport`, `river.rs`
`RiverQuality::route_tracer`). Every day reach `r` receives the domestic faecal load of its unit
after wastewater treatment (`sources::UnitDay::domestic`) times the infected share `i` of the people
whose wastewater goes to `r` (`Node::return_reach`, `SupplySystem::infected_share_by_reach`). The
tracer is routed through the reach boxes with the faecal-coliform loss rate of the reach (dark
inactivation, sunlight, settling; DynQual eq. 5, `RiverParams::fc_rate`, the same function as the
main step) times `river_decay_factor` (1). A reach with a lake is one box for the tracer (no
separate lake box). The tracer concentration over the indicator concentration of the reach is
`phi` of river and reservoir sources, so a town drinking river water below an infected town is
exposed even without own cases (test `river_transport_infects_a_downstream_town`; balance test
`tracer_is_routed_downstream_and_conserved`). V. cholerae loses 90 % of its culturability in 24
hours after shedding (Nelson et al. 2009, PMC3842031), about 2.3 per day, the same order as the
faecal-coliform rate of shallow reaches.

**Mobility between units** (`epidemic.rs` `Mixing`; Sattenspiel and Dietz 1995, Math. Biosci. 128,
71-91, doi 10.1016/0025-5564(94)00068-B). Residents of node `k` spend the share `M_kj` of their time
in node `j`, meet the infected people present there and drink its water:

```
(11) i~_j = sum_l M_lj N_l i_l / sum_l M_lj N_l          infected share present in j
(12) lambda_k = sum_j M_kj (H_j + beta_I,j i~_j)
```

`M` is a gravity model: a share `away_share` (0.1) of the time is spent on trips, distributed in
proportion to `N_j^0.64 exp(-d_kj / 82 km)` with the home unit included at its internal distance
(Balcan et al. 2009, PNAS 106, 21484, table 1, distances up to 300 km, verified; PMC2793313).
Distances run along the river network between reach midpoints (`network_distances_km`; the roads of
a mountain catchment follow the valleys); within a unit 0.5214 sqrt(A), the mean distance of two
random points in a square. With `M` the identity (12) is the single-node hazard (8). The whole
catchment lies inside the 82 km scale, so the kernel is nearly flat and the trips go mostly to the
larger towns. Prior for `away_share`: 59 % of the employed in Styria work outside their home
municipality (Landesentwicklung Steiermark 2023), about half of the people are employed, a third of
the day at work; the Altona check below.

`Mixing::force` leaves out the origins without infected people and the places without a hazard, whose terms are exact zeros: on
a day without cholera the first sum is not formed at all. The sums keep their order, so the bits are those of
the plain loops (test `force_equals_the_plain_sums_bit_for_bit`). The pool of threads takes part only from 4 million pairs on;
for the 1,216 units of Austria, waking it cost more than the sums.

| Symbol | Value | Source and status |
|---|---|---|
| alpha, N50 | 0.25, 243 cells | Beta-Poisson fit of the Hornick et al. 1971 volunteer data with buffer (Haas, Rose and Gerba 1999), as listed in the QMRA Wiki (experiment 249) and used in a 2024 river QMRA (Discover Water, doi 10.1007/s43832-024-00059-z); partial (QMRA Wiki not re-read) |
| V | 2 L per day | WHO guidelines QMRA default (verified) |
| rho x a | 4.2e-4 (rho 1.4, a 3e-4) | Hamburg 1892 fit (Calibration below); priors: rho 0.2 to 20 from shedding (rice-water stool 1e10 to 1e12 vibrios per litre, asymptomatic 1e3 per gram for a day; Nelson et al. 2009, verified) over 1.3e10 faecal coliforms per person and day; a 1e-4 to 1e-3 (colonisation needs 1e8 to 1e11 cells without buffer, 1e4 to 1e8 with bicarbonate; Nelson et al. 2009 after Cash et al. 1974, verified) |
| sigma | 0.05 | severe, treatment-seeking cases per infection; Nelson et al. 2009: asymptomatic infections "may still represent roughly half of all cases"; the 75 % / 80 % split used before was not found in the paper (estimated); with the Hamburg fit sigma f = 0.013 to 0.015 |
| 1/kappa | 1.8 days | mean of the log-normal of Azman et al. 2013 (J. Infect. 66, 432, PMC3677557): median 1.4 days (1.3 to 1.6), dispersion 1.98, 5th and 95th percentiles 0.5 and 4.4 days (verified) |
| 1/gamma | 5 days | WHO fact sheet: shedding for 1 to 10 days (partial) |
| xi | 0.2 per day | persistence of the local load (estimated) |
| omega | 1 per 5 years | duration of natural immunity (estimated) |
| R_d | 0.8 | direct reproduction number without sanitation or hygiene (estimated); Mukandavire et al. 2011 (PNAS 108, 8767, PMC3102413) attribute 41 to 95 % of transmission in Zimbabwe 2008-09 to the human-to-human route |
| f_treated | 0.01 | WHO: case fatality in treatment centres below 1 % (verified) |
| f_untreated | 0.30 | Nelson et al. 2009 table 1: "untreated: up to 50 %" (verified); Hamburg fit (sigma f = 0.013 to 0.015); the reported 1892 cases (about 17,000, case fatality 0.51) are then about 55 % of the severe cases |
| h (care) | 0.5 without, 0.97 with the node `oral_rehydration` | `rules.toml [cholera]` (estimated) |
| river decay factor | 1 | same kinetics as the faecal coliforms (estimated, see above) |
| away_share, gamma, r | 0.1, 0.64, 82 km | mobility (above) |
| sewage indicator | 1e7 per 100 mL | raw sewage 1e6 to 1e8 (Metcalf and Eddy); only for the cross-connection (estimated) |

All of them are in `regions/common/quality.toml` (`[cholera.*]`, `[mobility.*]`,
`[supply.cross_connection_share]`, `[supply.sewage_fc_per_100ml]`), read in
`supply_quality.rs::supply_params`; the code defaults are the same numbers (test
`cholera_defaults_match_the_common_table`). Game rules (imports, thresholds, care levels) are in
`regions/common/rules.toml [cholera]`.

**Calibration (Hamburg 1892).** Only the product `rho a` of the water route can be constrained by
outbreak data (eq. 5 and 6). Data: Hamburg drank Elbe water that was not adequately filtered,
Altona next to it sand-filtered Elbe water ("während in Altona das Wasser ausreichend gefiltert
wurde, war die Filteranlage in Rothenburgsort unzureichend, das Wasser verunreinigt", Deutsches
Ärzteblatt 2017, "Die Cholera verwandelte Hamburg vor 125 Jahren in eine Todeszone"; verified).
Deaths: Hamburg 8,605 of 640,000 (1,344 per 100,000), Altona 328 of 143,000 (229), Wandsbek 43 of
20,000 (table in a history of sanitation, tekniskkulturarv.dk, OCR of the book page; secondary,
row alignment by inference); about 17,000 cases and 8,600 deaths (Craig 1988, New York Review of
Books; Ärzteblatt 2017). Course: first death on 16 August, more than 7,000 cases by the end of
August, 13,000 by 10 September (Ärzteblatt 2017). Snow's 1854 comparison of the London water
companies (315 against 37 deaths per 10,000 houses in seven weeks, Snow 1855 table IX, reproduced in
the Berkeley Data 8 textbook; secondary) shows the same contrast but has no water quality figures.
Hamburg's tap water is not known; it is estimated from the city's sewage in the Elbe: 640,000 people
x 1.3e10 faecal coliforms per day in a discharge of 200 to 784 m3/s (Neu Darchau, minimum and mean
1965-1988, GRDC 6340110 via compositerunoff.sr.unh.edu) gives 1.2e4 to 4.8e4 per 100 mL fully mixed
below the city; the intake upstream received part of it with the flood tide, so 1e3 to 1e4 (central
3,200; estimated). Fit (test `epidemic::hamburg_and_altona_1892`, scan `hamburg_scan`, ignored):

- R0 of the epidemics of failed urban supplies: Harare 2008-09 1.52 (1.14 to 1.96), provinces of
  Zimbabwe 1.11 to 2.72 (Mukandavire et al. 2011, verified). Altona's death ratio to Hamburg (0.17)
  needs a modest R0 in Hamburg: at R0 = 25 (the previous design value) Altona's residents infected in
  Hamburg give a ratio of 0.9.
- With R0 = 2.5 in Hamburg (direct route 0.42 with sewers and no hand washing, water route 2.1) at
  3,200 per 100 mL: `rho a = 4.2e-4`; the range over the tap-water estimate and R0 1.5 to 3 is
  7e-5 to 1.7e-3, about a factor 5 each way. The water route alone reaches R0 = 1 at about 1,500
  indicator per 100 mL (range 370 to 9,000); it was 65 before.
- Model result: Hamburg 4,570 cases (severe) and 1,372 deaths per 100,000 (observed 1,344 deaths);
  Altona 430, ratio 0.31 (observed 0.17; 0.47 with `away_share` 0.2); 41 % of the cases 27 days
  and 76 % 42 days after the first case (observed about 15 and 25 days). The speed needs a point
  source through the water (in the test 2 % of Hamburg's indicator from cholera patients for a week,
  assumed); with a few infected travellers alone the epidemic would need R0 of 15 to 50 for that
  speed, which the Altona ratio and the Zimbabwe estimates exclude.
- Uncertainty: the tap-water estimate (factor 10), sigma (0.03 to 0.1), the seeding and the
  mobility share; the fit is good to a factor of about 5 in `rho a` and 2 in the Altona ratio.

Thresholds (R0 of eq. 10, hand washing 0.8 of the people, sewer share 0.9): `R_d h` is 0.47 (0.61
in 1950 with 20 % sewered); the water route adds 6.5e-4 per indicator organism per 100 mL. Spring
or well water at 0.1 to 300: R0 below 0.8 (subcritical). Chlorinated river water: subcritical. A
river below sewage outfalls at 3,000 untreated: R0 about 2.4; 20,000 in a flood: 13. A
cross-connection of 1 in 1,000 sewage after chlorination (10,000 per 100 mL): R0 about 7.

**Introduction and the game.** Cholera does nothing without infected people
(`SupplySystem::introduce_cholera`, test `no_introduction_no_epidemic`). The game draws them each
turn (`upstream-game/src/epidemic.rs`): imports from the world (0.05 infected persons per season,
+3 % per year), outbreaks in neighbour countries (`NeighbourDef::health_risk`, 4 % per season at
risk 1, two seasons, two persons per season, reduced by a health-checks treaty with that
neighbour), a Poisson draw with the state's generator. Levers: treatment plants and chlorination
(`Action::Treatment`, train `disinfection`), the public-health law `public_health` (boil-water
notices and hygiene: `m = 1 - 0.8 q_eff`), the research node `oral_rehydration` (care 0.5 to 0.97),
the treaty `health_checks` (border screening of imports), and the node `health_surveillance`. Fog of
knowledge: with surveillance the case counts of the season are known and the epidemic is declared
at 5 cases per 100,000 and season (`Event::EpidemicStart` with cases); without it only the deaths
are seen, one season late (from 0.3 deaths per 100,000, no case count). The generic `Outbreak` event
excludes cholera deaths. `EpidemicEnd` fires below 1 case per 100,000. The loss condition (20 deaths
per 100,000 in two seasons) counts the true deaths of both models. The front end shows all of it in
the Health map view, the Health window and the Law window (`docs/modules/views.md`,
`frontend/README.md`). Development lever: `UPSTREAM_DEV_CHOLERA=persons[:first-last]` adds infected
persons in the given seasons.

**Plausibility tests.**

1. `supply::tests::cholera_scenarios` (10,000 people on a river below sewage outfalls, 3,000
   indicator per 100 mL and 20,000 in a ten-day flood, three infected arrivals two days before it):
   treated supply (coagulation and chlorination): 0.07 cases, no epidemic; untreated: about 260
   severe cases and 400 deaths per 100,000 in the 67 days after the introduction; chlorination alone
   contains it; a cross-connection of 1 in 1,000 defeats chlorination (about 500 cases), a
   boil-water multiplier of 0.02 contains it, full care cuts the deaths by more than ten;
   intermittent supply with ingress (half a log) lets the infection through; river transport
   infects a downstream town without own cases.
2. `epidemic::tests`: beta-Poisson median at N50, case fatality interpolation, conservation of the
   compartments, incubation delay, no epidemic without introduction, threshold at R0 = 1,
   fade-out, gravity rows, network distances, mobility carrying an epidemic, Hamburg and Altona.
3. `real_campaign_health_events_are_rare` (ignored, needs the package): the 1950-2023 Austrian
   campaign (296 seasons, `UPSTREAM_DEV_KEEP_OFFICE=1`): 0 outbreak events, deaths 0.57 per 100,000
   and season on average (worst 1.30); cholera: 151 infected persons imported, 23 neighbour
   outbreaks, worst 0.0010 cases per 100,000 and season (package `ybbs-opponitz-health2`), 0 epidemics.
4. `real_campaign_cholera_failure_scenario` (ignored, package `ybbs-opponitz-cholera-health2`: the
   current Ybbs-Opponitz export with empty source trains and groundwater contaminated by sewage,
   `spring_fc_base` 3,000 and `aquifer_fc_base` 1,000 per 100 mL; at the earlier 300 and 100 the
   calibrated water route stays subcritical and no epidemic starts): 3 infected persons in each of
   eight seasons from season 8, 40 seasons. Untreated: epidemic declared as "suspected" (deaths
   only, no surveillance), up to 3,660 cases per 100,000 and season, 1,225 deaths per 100,000 over
   the run, loss condition reached (Hamburg 1892: 1,344). Disinfection plants in all units: 909
   (26 % less; 65 % of the people drink their own wells). Plants and the public-health law at full
   strictness: contained, no declaration.
5. Game: `turn::tests::cholera_events_lose_condition_and_levers` and `epidemic::tests`.

**Limits.** Households on their own wells drink the groundwater (spring and aquifer sources) the
allocation gave them; the part of their claim that the allocation tops up from the river when the
wells cannot cover it (demand stress, low-yield aquifers) is not drunk raw (see Plausibility of
health events, "Own wells and the river"). Before that rule, households in the frontend smoke game
(demand stress 3) ended up drinking a polluted small river and imported cases kept a smouldering
epidemic going from 1952 that the mobility spreads over the units and that reaches the loss
condition in 1953 (the smoke test keeps office): a failure state of the sandbox, not of a normal
campaign. Mobility leaves the catchment only through the imports. The
tracer has no lake box, no hyperinfectivity of fresh Vibrio and no growth in warm water; no
seasonality of the pathogen, no age structure. The tap water of Hamburg in 1892 is an estimate, so
`rho a` is known to a factor of about 5. Typhoid and the Cryptosporidium class (Milwaukee 1993) are
not implemented (task item 6 skipped): they need a protozoa dose from `tap.protozoa`, and the
existing incidence multiplier already carries a share of it, so adding them needs a recalibration
of the baseline.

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
| Industrial facilities (point sources) | constant daily load per unit from the reported direct releases to water of the EEA Industrial Reporting database (`industry.rs`, below); added to `to_river`, not to `domestic` | table `loads/industry.csv` (unit, facility, pollutant, year, kg_yr, accidental_kg) |
| Combined-sewer bypass | share of the plant load untreated when runoff > ratio x mean runoff (heuristic) | `sewer_overflow.*` |
| Diffuse N and P | surplus (kg/ha/yr) per cropland and grassland x area x delivery, scaled with runoff / mean runoff, clamped (`diffuse_agri_load`; SPARROW, Smith et al. 1997; Global NEWS, Seitzinger et al. 2005) | land use, surplus per class, scaled by year with the Eurostat national series |
| N leaching | (surplus x leaching share + deposition x land x deposition leaching) x water factor / 365 to the vadose zone and aquifer or karst. Water factor (`nutrients.leaching_water`, `sources::LeachingWater`): with "surplus" the MITERRA-Europe step table of the unit's annual precipitation surplus (runoff with groundwater drain, less the river water that leaked into the unit's cell when river leakage is on, `docs/modules/groundwater.md`; a running mean over `nutrients.leaching_surplus_days`, 365, started at the spin-up cycle's mean and taken at every change of year, `sources::running_surplus_mm`; until round 2 of the water accuracy the spin-up cycle alone, the dry year 1950; below 50 mm 0.25, 50 to 100 mm 0.5, 100 to 300 mm 0.75, from 300 mm 1; Velthof et al. 2009), with "ipcc" 1 where P > PET and 0 elsewhere (IPCC 2019 Tier 1), "constant" 1 | `nutrients.*`; Austria "surplus" (round 8, chosen on half of the GZUEV groundwater bodies) |
| Regional N surplus (optional) | national surplus of the land use x (balance of the unit's country / national balance) x (1 - s + s x manure per hectare around the unit / mean of its country); s = `nutrients.crop_livestock_share`, `nutrients.grass_livestock_share` (`sources::regional_surplus_factor`); the farmland-weighted mean of a country keeps its balance | table `loads/nitrogen-units.csv` (`pipeline/loads_nitrogen_units.py`); Austria 0.5 and 1. Without the table or the keys every unit has the national surplus |
| Interflow share (optional) | share of the leached N that goes to the river with the interflow: (1 - recharge / water leaving the soil) x weight of the mean slope, 0 at `nutrients.interflow_slope_from_pct`, 1 at `nutrients.interflow_slope_full_pct` (`sources::interflow_share`), from the spin-up water, scaled over the days like the diffuse load; the rest leaches | `slope_pct` of the same table; Austria 2 and 10 % (entry 2026-12-22-01). Without it all leached N enters the groundwater |
| Natural P export | `p_background` kg/ha/yr on all land | assumed |
| Atmospheric deposition (optional) | `deposition_n` kg N/ha/yr on all land, surface and leaching parts; 0 switches it off (`--deposition`). On for Austria since 2026-12-22: `nutrients.deposition_on_farmland = 0` leaves it off the farmland, whose balance (Eurostat aei_pr_gnb) counts it already, and `deposition-units.csv` (EMEP, `pipeline/loads_deposition_emep.py`, region source `deposition = "emep"`) gives the other land its own value | assumed 12; EMEP 8 to 29 (forest), 6 to 20 (open land) |
| Subsurface loss (on for Austria since 2026-12-22) | `nutrients.subsurface_seepage_share` switches on the Austrian MONERIS law (`sources::SubsurfaceLoss`) in place of the leaching share, the water factor, the slope weight of the interflow and the loss in the cell: seepage S^0.85 x 100/q, base flow (100 S/q)^b / (1 + k1 q^k2) by rock type, S the mean surplus of the unit with deposition, q the running precipitation surplus. The groundwater is a mix: all seepage on flat land, the given share from `nutrients.subsurface_seepage_slope_pct` on | STOBIMO final report 2011, tables 12 and 16; mix fitted (entry 2026-12-22-04) |
| Road salt | on days below `salt_below_c`: salted km (class weights x km) x width x dose, as dissolved solids | road length per class from OSM, `roads.*` |

**Industrial point sources (`quality::industry`).** Source: EEA Industrial Reporting database
(IED and E-PRTR, CC BY 4.0), converted by `pipeline/eprtr_convert.py` and assigned to units by
`pipeline/loads_industry_eprtr.py` (the unit that contains the facility, standing in for the
unit of its outfall). Version 16 (2007-2024) is read from a DuckDB copy of the EEA tables
(`pipeline/eprtr_duckdb_export.py`; the step `loads` builds `data/processed/eprtr/<iso2>-water.csv`
when it is missing). Ids of one re-registered facility (same position or same national id, disjoint
reporting years) are joined by the converter, since the first and last reports are held before and after them.
The national id was added on 2026-12-16: the old record of the Chemiepark Linz lies 37 km from the works, in a side
stream of 30 km2 on 5 km units, where its 518 t of nitrogen a year gave up to 188 mg/L nitrate-N, and the same works
loaded the Danube a second time under its new id. Austria: 52 facilities; E-PRTR lists only releases above its thresholds (50 t N, 5 t P, 50 t TOC a
year), so the table holds about 55 % of the industrial direct discharges of the national inventory
(`docs/validation/`, "Industrial releases to water from the E-PRTR v16 copy"). Kept: releases to water only (the E-PRTR transfers of waste water to an
off-site plant are another table and never read, so water that is treated by a municipal plant
is not counted twice) and no facility whose main activity is urban waste-water treatment (5(f):
the plants of HydroWASTE). Mapping to the model constituents: total nitrogen to `n_g`, total
phosphorus to `p_g`, chloride to `tds_g`; BOD5 = 0.4 x COD (or 1.2 x TOC where only TOC is
reported, COD wins if both are) with the ratios assumed generic ranges, not calibrated; faecal
coliforms are not reported; heavy metals and other pollutants are kept in the table but not
modelled. The accidental part of a row is removed (one-off events, not the standing load).
Years before 2007 and gaps have no report: values between two reports are interpolated, earlier
years hold the first report constant, later years the last (no sector output history is used;
this under-estimates the past of a declining industry); every such value is marked estimated
(`FacilityLoad::estimated`). The load is constant through the year (no seasonality).
`upstream-cli quality` reads `<loads>/industry.csv` if present and adds columns
`industrial_bod_kg, industrial_n_kg, industrial_p_kg` to `quality-loads.csv`; the game package
carries the table as `landscape/quality/industry.csv`. Without the table nothing changes.

The sewage returned by the water-use module (`ReturnKind::Wastewater`) is a water flow only; its
constituent mass is carried here, so nothing is counted twice.

Limits: plant levels are held constant over the years (older plants were less advanced); the
runoff that scales surface delivery is that of the previous day; FC from grazing is not
modelled, so the river FC comes from the plants only.

## 9. Couplings in the basin (`coupling.rs`, `basin.rs`)

`basin::QualityLayer::new(river, loads, local_water_temp_c)` plus the optional parts:

- **Water from outside** (`QualityLayer::boundary`, `quality/boundary.rs`). The boundary inflow of a reach
  (`docs/modules/boundaries.md`) brings nitrogen and phosphorus at the concentration of
  `[boundary_water.<name>]` in the region's `quality.toml`, constant over the run. Austria: nitrate-N and total P
  measured at the cuts in 2018 (German Nitratbericht 2024, eleven of sixteen at or near the cut; the others take the
  nearest station). An inflow without an entry is clean. Until 2026-12-16 all were, and the Danube
  had half of its nitrate. Dissolved solids and BOD of the boundary water are still zero (no source), so the Danube's
  salinity is too low; the concentrations do not follow the years or the neighbour's policy.
- **Lakes** (`QualityLayer::lakes[reach] = Some(LakeReach)`). For a reach with a water body the
  river box holds only the reach's own water; its outflow is the water body's inflow
  (`RiverDay::body_inflow_m3`, new). The lake takes that mass, runs `quality::lake::step` for
  phosphorus, chlorophyll, stratification and oxygen, and mixed boxes for BOD, FC, TDS and N (the
  river's decay rates at the surface temperature, settling over the mean depth; nitrogen with the removal
  velocity of lakes and reservoirs, 4.6 and 9.1 m a year, the medians of 80 lakes and 35 reservoirs in Harrison et al.
  2009, `[lake]`; the streams' 0.1 m/day had applied before). A lake starts with the nitrogen and solids of its steady state
  (`quality/lake_start.rs`, `Basin::spin_up_lake_quality`): the Attersee renews its water in seven years and would
  start almost without nitrate. Release and intake leave with the lake concentration; the mass released flows to the
  downstream reach, with the lake surface temperature
  (`RiverQuality::step_with_outlets`, hook per reach). `BasinDay::lakes` holds the budgets.
- **Aquifers and karst** (`QualityLayer::groundwater`). Per unit the leaching of
  `sources.rs` is split by the karst share: the non-karst part passes the vadose cascade
  (`Vadose`, mean travel time = depth x water content / recharge) into the aquifer cell's mixed
  box; the karst part goes directly into the karst store's box. The leaching moves with the seepage
  water: a day's recharge carries it at most at the unit's mean seepage concentration (leaching over
  the mean recharge of the spin-up, `GroundwaterQuality::carrier_cell_mg_l`, `carrier_karst_mg_l`);
  what the day's water cannot carry waits in the unsaturated zone (`waiting_cell_n_g`,
  `waiting_karst_n_g`) and goes down with later recharge, so the long-term flux is the leaching and
  no thin store takes a unit's leaching in a few cubic metres (round 7; it replaced a fixed bound of
  50 mg/L nitrate-N). Drain mass (cell) and spring mass (karst, minus the part withdrawn at the
  spring) enter the unit's reach with the local load the same day (`BasinDay::groundwater`), in the
  share of the unit's runoff that passes its wetland: the mass of the water a wetland holds back or
  evaporates stays in the wetland (denitrification, uptake, deposition) instead of entering the reach
  without water. In the reach, the local nitrate load (sources and groundwater) goes with the local
  inflow at most at the reach's mean concentration of local load in local inflow (running means over
  about a year, `ReachQuality::mean_local_n_g`, `mean_local_m3`); the rest waits
  (`ReachQuality::waiting_n_g`) for later water, so a frozen or dry headwater whose sources keep
  emitting does not report hundreds of mg/L in a few litres (unit 993 of the country package, 2,600 m,
  697 mg/L in winter). Recharge carries geogenic dissolved solids. Pumping and
  spring intakes leave with the store concentration. Denitrification of the aquifer cells is
  first order (Boettcher et al. 1989): `k = s ln 2 / t_half` with the half-life of nitrate in reduced
  groundwater, 2.5 years (1.4 to 3.5 in the WEKU model of Kunkel and Wendland), times the reduced
  share `s` of the unit's dominant rock (Molasse 0.05 and Flysch 0.18 tuned, Quaternary gravels,
  limestone and other rocks 0: oxic); `SupplyQuality::denitrification_per_day`. With the subsurface loss
  law (section 9, on for Austria) the cells lose nothing more: the law holds that loss already. The lateral flow between aquifer cells
  carries the cell concentration to the cell it enters. `Basin::spin_up_groundwater_quality` fills
  the stores with the steady state for mean flows and the lateral flows of the spin-up heads, cells
  taken by falling head so that every feeding cell comes first (a store without outflow is capped
  at 200 years of residence).
- **Reduced part of a cell** (`coupling::ReducedPart`, package file `landscape/quality/redox-units.csv`, 2026-12-28). A groundwater body
  with oxygen measurements has a share of reduced water (`regions/austria/groundwater_redox.csv`, only the Seewinkel, 0.46). The cell then
  consists of an oxic and a reduced part that exchange no water. Each gets its share of the recharge, the nitrate and the outflow; only the
  reduced part loses nitrate, with the half-life above, also beside the subsurface loss law. At steady state the cell holds `(1 - s) + s / (1 + k T)`
  of the nitrate without decay, `T` being the residence time. One mixed box with the rate `s k` would lose far more, because all its water decays.
- **Mixing volume of the aquifer cells** (`GroundwaterQuality::mixing_m3`, 2026-12-21; opt-in, off for Austria). With
  `[groundwater.mixing_volume]` at 1 in the region's `quality.toml` (or `UPSTREAM_MIXING_VOLUME=1`; default 0) the nitrate
  and dissolved solids of an aquifer cell mix in a volume of their own, `area outside karst x mixing depth x effective porosity`
  (`coupling::mixing_volume_m3`; `SupplyQuality::mixing_volumes_m3` in `supply_quality/mixing.rs`), by the dominant rock
  type of the unit, from `[groundwater.mixing_depth_m_<type>]` and `[groundwater.mixing_porosity_<type>]` of the region's
  `quality.toml`. Recharge, drain, pumping and lateral flow stay those of the hydrology; only the volume of the box
  changes. Before, the box was the saturated volume of the hydrology, which the discharge calibration does not identify
  (`docs/modules/groundwater.md`, section 1.2): with the steady state `C = L / (Q + k V)` the free storage of a set moved the
  denitrification and the tap water. Off, without the entries or with a depth of 0, a cell keeps the hydrology's volume
  exactly as before; a cell with a mixing volume never counts as dry (`cell_has_water`). Austria keeps the tool off: the
  refit of the reduced shares did not meet its rule (section 6). Values for the tool:

  | Type | Depth m | Porosity | Water m | Years at median recharge (10 km) | Status |
  |---|---|---|---|---|---|
  | Quaternary gravel | 7.5 | 0.20 | 1.5 | 8.5 (176 mm) | estimated |
  | Molasse (Tertiary, Neogene) | 16 | 0.05 | 0.8 | 5.0 (160 mm) | calibrated |
  | Flysch | 30 | 0.02 | 0.6 | 3.3 (181 mm) | estimated |
  | Carbonate outside karst | 30 | 0.02 | 0.6 | 3.4 (177 mm) | estimated |
  | Other (crystalline) | 50 | 0.02 | 1.0 | 4.7 (215 mm) | estimated |

  Sources: saturated thickness of the Quaternary bodies 4.5 to 10 m (BML, Grundwasseralter 2019-2021, sections 10.1 to
  10.4), specific yield of gravel and sand (Johnson 1967, USGS Water-Supply Paper 1662-D), fractured-rock porosities
  (Cook 2003, CSIRO, section 5), the weathered and fissured layer of hard rock, about 30 to 50 m with a porosity of 1 to 3 %
  (Lachassagne, Dewandel and Wyns 2021, Hydrogeology Journal 29, 2561-2594, after Dewandel et al. 2006), mean residence
  times of shallow Austrian groundwater (Brielmann et al. 2022, Grundwasseralter in Oesterreich). The Molasse depth is
  fitted on the GZUEV bodies of half 0 (validation entry 2026-12-21-01) within 16 to 80 m, the range that gives the median
  Molasse cell 5 to 25 years; the other types are not identified by the data (one Flysch body in half 0; for oxic rock the
  steady state `L / Q` does not depend on the volume) and keep the literature values. Tests:
  `coupling::mixing_volume_sets_the_nitrate_whatever_the_storage`,
  `coupling::mixing_volume_responds_with_its_residence_time` (Chapra 1997, section 3.1),
  `coupling::without_a_mixing_volume_the_cell_keeps_the_hydrology_volume`,
  `basin::mixing_volume_leaves_the_hydrology_unchanged`,
  `supply_quality::mixing::tests::the_mixing_volume_is_off_unless_the_table_turns_it_on`.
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
| EEA Industrial Reporting database (IED and E-PRTR), European Environment Agency | industrial point sources: facilities, direct releases to water by pollutant and year | CC BY 4.0 (dataset page, 2026-11-23); v16 read from the unchanged copy on Zenodo (DOI 10.5281/zenodo.19151109, CC BY 4.0), since the EEA hosts were unreachable (`docs/verification.md`, section 10) | processed table with attribution (EEA, and the Zenodo copy) |
| EEA UWWTD plant data | alternative plant source | public GIS layers with INSPIRE access limits; downloads need Eionet login; not used | no |
| ESA WorldCover 2021 v200, Zanaga et al. 2022 | land use (cropland, grassland, forest, built-up) | CC BY 4.0 | per-unit areas yes |
| Eurostat aei_pr_gnb (gross nutrient balance, Austria) | surplus level and trend of N and P per ha of agricultural area | Eurostat reuse policy, CC BY 4.0 | series yes |
| Eurostat aei_pr_gnb of CZ, DE, SK, HU, SI, IT and CH | balance and manure of the countries of the units abroad | as above | `nitrogen-units.csv` yes |
| FAO Gridded Livestock of the World 4, reference year 2020 (catalogue record 9d1e149b-d63f-4213-978b-317a8eb42d02) | manure per hectare of farmland around every unit: cattle, pigs, chickens, sheep, goats on about 10 km | CC BY 4.0 (catalogue page, 2026-12-17) | `nitrogen-units.csv` yes, with attribution |
| Statistik Austria, Rinderbestand am 1. Dezember 2025 nach Gemeinde, Bezirk und Bundesland (ODS) | real cattle distribution, tested against the GLW4 pattern in entry 2026-12-21-02 | reuse with the source "STATISTIK AUSTRIA" and a note of edits (Impressum) | no (validation only) |
| Statistik Austria, Agrarstrukturerhebung 2020, Duengung (ODS and PDF SB_1-17_AS2020.pdf) | fertilised area with farmyard and mineral fertiliser, manure volumes and transfers between farms | reuse with the source "STATISTIK AUSTRIA" and a note of edits | no (validation only) |
| Eurostat apro_mt_ls_r (animal populations by NUTS 2, 1977-2025) | real livestock totals by Bundesland for the cattle experiment of entry 2026-12-21-02 | Eurostat reuse policy, CC BY 4.0 | no (validation only) |
| Eurostat aei_fm_usefert (inorganic fertiliser consumption N and P, tonnes, by NUTS 2) | regional mineral fertiliser pattern, tested in entry 2026-12-21-03; Austria 2001-2014 | Eurostat reuse policy, CC BY 4.0 | no (validation only) |
| Umweltbundesamt Wasser-Isotopenkarte Oesterreich (GPKG, 2,188 sites, stable isotopes and tritium) | tritium as residence-time proxy, tested in entry 2026-12-21-04; no chemistry | CC BY 4.0 (data.gv.at) | no (validation only) |
| SoilGrids 2.0 (ISRIC, CC BY 4.0), `data/processed/austria/sediment/soilgrids` | clay, sand, silt, SOC of the farmland units for the soil experiment of entry 2026-12-21-02 | CC BY 4.0 | no (soil erosion uses it) |
| Umweltbundesamt, groundwater bodies of the plan of 2021 (`gwk-ngp`, data.gv.at 071880b2-9790-4e8f-9659-a9fe1e36110e) | place of the groundwater bodies in `quality_groundwater_at.py`; weight of the irrigated land (`irrigation_districts.py`) | CC BY 4.0 | no (the geometry; the weights derived from it are in `unit_scale.csv`) |
| OpenStreetMap via Geofabrik | road length per class and unit | ODbL 1.0 (share-alike) | **offline only**; the per-unit table is not shipped |
| eHYD (BML): WT-Monatsmittel, spring temperature and conductivity | validation, recharge TDS | CC BY 4.0 (as the other eHYD data used) | no (validation only) |
| BML Nitratbericht 2024, Zusatzband | published nitrate values for comparison; three boundary concentrations | publication; values quoted with source | quoted |
| Nitratbericht 2024 of Germany (BMEL and BMUV), appendix B | nitrate and phosphorus of the German boundary inflows | official publication; single values quoted with source | quoted (`[boundary_water]`) |
| Land Oberoesterreich, Amtliches Immissionsmessnetz (`ooe-chemistry`) | nitrate of 96 stations, 37 below 100 km2 | CC BY 4.0 | no (validation only) |

Not found as open data: station time series of river nitrate or phosphorus for the Ybbs (the EEA
Waterbase discodata endpoint returned errors on 2026-11-23, the Austrian GZUEV chemistry data are
published in reports, not as an open download that was located; GEMStat has no Ybbs station
that was checked). Also not found on 2026-12-21: municipality or district mineral fertiliser amounts
(only national Eurostat inputs, NUTS 2 consumption in `aei_fm_usefert` and the 2020 fertilised
areas), farm-level manure transfers, and open groundwater chemistry (O2, Fe, Mn) for a redox map;
the GZUEV station GPKG has metadata only; the Wasser-Isotopenkarte has tritium/stable isotopes
but no chemistry. See validation entries 2026-12-21-02, 2026-12-21-03 and 2026-12-21-04.

## 13. How to add a region

1. `regions/<country>/region.toml`: name the sources under `[sources]`
   (`wastewater_plants`, `landuse`, `roads`, `nutrient_surplus`, `water_temperature`) and fill
   `[quality]` (country codes, URLs, paths of the two tables below). A source that does not exist
   yet is a function in the pipeline step `loads` of `pipeline/build_region.py` that writes the same
   CSV layout (`plants.csv`: unit, name, pop_served, discharge_m3d, level, design_cap, status;
   `landuse-units.csv`: unit, area_ha and `<class>_ha`; `roads-units.csv`: unit, major_km,
   minor_km, local_km; `surplus.csv`: year, n_kg_ha, p_kg_ha, uaa_kha; optional `nitrogen-units.csv` (`livestock = "glw4"`): unit, country,
   manure_kg_ha, country_manure_kg_ha, country_surplus_kg_ha, slope_pct; `quality-obs/stations.csv`).
   HydroWASTE, WorldCover, Eurostat and OSM cover most countries (change the ISO and Eurostat codes).
2. `regions/<country>/quality.toml`: sewer connection series, plant reference year, nutrient
   surplus per class and delivery shares, deposition, road salt, bypass, supply trains and
   microbial baselines, health baseline. Every number carries `status` and `source`; keys left out
   fall back to `regions/common/quality.toml`.
3. `regions/<country>/quality_reference.toml`: published values (nitrate, temperature) to compare with.
4. Demand tables (`upstream-cli demand`) give the population per unit and year; the water-use
   table gives the demand nodes. Nothing in the Rust code names a region.
