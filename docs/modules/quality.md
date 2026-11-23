# Water quality module (roadmap module 6)

Code: `sim/upstream-sim/src/quality/` (`mod.rs`, `loads.rs`, `river.rs`, `lake.rs`,
`aquifer.rs`, `treatment.rs`, `health.rs`). Design context: `docs/design.md` sections 3.4, 5.4, 9;
proposal and sources: `docs/research/quality.md` section 7.

The module owns no water balance. It takes the flows and volumes of the hydrology (rivers,
lakes, aquifers) and advances constituent masses one day at a time. It does not edit
`basin.rs`, `river.rs` or `groundwater.rs`; section 4 says what they have to expose.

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

## 7. Open questions

1. OECD chlorophyll coefficients (0.91, -0.435) and the OECD P retention: the report is still not retrieved (open).
2. DynQual Table 1 and Table S1: FC constants and per-capita emissions done (2026-11); treatment removal values of DynQual not read.
3. WHO 2020 microcystin background document: done, the provisional lifetime value stays 1 ug/L (short-term 12, recreational 24).
4. N and P loads (11 g, 1.8 g) from ATV-DVWK-A 131 / DWA-A 198 itself (open, partly verified through secondary sources).
5. Wolf et al. 2023 ladder risk ratios for the basic and limited rungs: not in the main text; mapped from Wolf 2022 table 1.
6. Does the game need sub-daily steps or particulate P?
