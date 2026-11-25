# River ecology and habitat (roadmap item 17)

Code: `sim/upstream-sim/src/ecology.rs` (elements, classes, one-out-all-out), `sim/upstream-godot/src/game.rs`
(natural reference run, season statistics of temperature and nutrients), `ecology_game.rs` (status per reach and season,
national shares), `actions/ecology.rs` (inputs of a season, barriers, fish passes, approval), `ecology_views.rs` (Ecology
view and inspector), `ecology_api.rs` (`UpstreamActions.ecology_status`), `frontend/scripts/energy.gd` (Rivers section of
the Energy window, season-report briefs). Data: `regions/common/ecology.toml`, the hydromorphological survey
`pipeline/ecology_reaches.py` (per unit for the package, per water body with the reported status for the validation).
Validation: `docs/validation/` (ecological status against the NGP 2021; the second entry per water body).

## 1. What it is

A **pressure-based estimate of the ecological status class** of the EU Water Framework Directive (high, good, moderate,
poor, bad) for the reach of every unit. The model has no fish, invertebrates or algae; it scores the supporting elements
that the simulation computes against published thresholds and combines them one out, all out: the worst element sets the
class (WFD Annex V 1.4.2; CIS Guidance No. 13, 2005). It replaces the flow-based ecology index of the society crate and the
floodplain habitat indicator. The class is a model estimate, not a survey, and the view says so.

| Element | Measure | Classes | Source |
|---|---|---|---|
| Flow regime | four paired indices of the season's daily flow against the natural reference of the same days: mean flow, 7-day minimum, 1-day maximum, mean daily change; each `min(a, n) / max(a, n)`; their mean is the EQR | EQR 0.8 / 0.6 / 0.4 / 0.2 | IAHRIS partial indices (Martinez Santa-Maria and Fernandez Yuste; Martinez et al. 2008, read: high 0.8-1, good 0.6-0.8, moderate 0.4-0.6, poor 0.2-0.4, bad below) |
| Residual flow | at a diversion: the residual flow (`hydro.rs`) against the natural flow at the intake | high: at most 20 % of the flow taken (QZV section 12 (2) 1); good: the natural lowest flow kept (section 13 (2)); moderate at least a third of it, poor a tenth, bad less (estimates) | QZV Oekologie OG 2010, RIS, read |
| Hydropeaking | mean peak-to-base ratio below storage plants (`hydropower.rs`) | 1:1.5, 1:3 (good, section 13 (3)), 1:5, 1:10 | QZV read; 1:1.5 and 1:5 search summaries; 1:10 estimate |
| Water temperature | season maximum of the daily water temperature of the quality chain against the limits of the fish region (the NGP 2021 typology region of the reach where the survey has it, else from the mean elevation) | high and good limits of QZV Anlage H1 (98th percentile; epirhithral 15/20, metarhithral 17/20, hyporhithral 19/21.5, epipotamal 22/26, metapotamal 25/28 degrees C); above good moderate (the general physico-chemical elements set high, good or moderate only: WFD Annex V 1.2, CIS Guidance No. 13) | QZV read; the brooks of the lowland and the epipotamal subtypes take the epipotamal values (estimate) |
| Nutrients | season means of nitrate-N and total P | 0.5 and 1 times 5.5 mg N/L and 0.1 mg P/L for high and good (estimates), above moderate (as temperature) | estimates |
| Fine sediment | annual mean suspended sediment of the sediment layer (`sediment.md`) above the reference run, whose fields are under the grassland cover factor | 5 (CCME 1999), 25 (EIFAC 1964; EU Freshwater Fish Directive guide value), 80, 400 mg/L (EIFAC 1964) for high, good, moderate, poor | search summaries of CCME and the FAO copy of EIFAC Technical Paper 1 |
| Continuity | with the survey of the package (`landscape/ecology/barriers.csv`, NGP 2021 transverse structures, CC BY 4.0): the impassable barriers in the fish regions, each weighted by its region (`barrier_weight`: headwater and lowland brooks against the larger rivers of the medium-distance migrants), less the player's fish passes (heaviest first), per km of fish river; barriers outside the fish regions do not count. Without the survey the weirs of the plants and the reservoir dams | none in the fish regions high, all passable good (section 13 (5)); survey: the weighted density limits of `[continuity]`; without survey one open barrier moderate, two poor, four bad (estimates) | QZV read; weights and density limits set on the training half of the water bodies (validation); fish-pass passage 41.7 % (Noonan et al. 2012, search summary), quoted with the fish pass, not scored |
| Impoundment | share of the fish river impounded longer than the NGP significance length (100 m in the network above 10 km2, 500 m above 100 km2; `stau.gpkg`) | none high; the share limits of `[impoundment]` (set on the training half) | NGP 2021 criterion; QZV section 12 (high status has no impoundment) |
| Residual flow and hydropeaking, surveyed | the NGP 2021 residual-flow reaches (RW_TYP: ecological minimum flow good, base flow for fish passage moderate, minimal base flow poor, drying up bad, unknown moderate) and hydropeaking reaches (below 1:3 good, 1:3 to 1:5 moderate, above 1:5 poor), counted when they cover `[survey] min_share` of the river length; the worse of survey and simulation | as left | QZV section 13 (2) and (3) terms of the layers; the classes per term are an assignment (`pipeline/ecology_reaches.py`) |
| Floodplain | share of the restorable floodplain reconnected (`floodplains.md`) | EQR 0.6 diked to 1 reconnected: a hydromorphological element decides between high and good only (WFD Annex V 1.2) | estimate within the WFD rule |
| Riparian zone | share of the field banks of the unit's streams with a buffer strip (`land-levers.md`), shown only where strips exist | EQR 0.6 bare to 1 planted; does not cap the class (decided on the water bodies: the rule capping every reach with field banks at good fitted worse, weighted kappa 0.30 against 0.36 on the training half) | validation entry "riparian rule" |

The **survey** (`pipeline/ecology_reaches.py`) samples the NGP 2021 layers every 100 m onto the units (and, for the
validation, onto the water bodies): the typology network with its fish regions, the barriers snapped to it (their fish
region), the impounded, residual-flow and hydropeaking reaches. The fish-region codes of the typology are not published
with the layer; their names in `ecology.toml` follow the order of the QZV fish-region types and known rivers (inferred).
The laws act on the survey: the residual-flow and peaking levels of the player move that share of the surveyed reaches
below good to good on the player's units (the existing plants meet the QZV values), and the player's new run-of-river
plants add a barrier of the unit's fish region.

The **natural reference** (`Game::attach_natural_reference`) is a copy of the basin without water use, quality chain and
reservoirs (lakes stay), with the fields under the grassland cover factor in its sediment layer, started at the campaign start and stepped with the package weather in lockstep with the game
(about the cost of the hydrology alone, a few tens of milliseconds a season). It keeps the land cover of the start, so a
land-use change of the player counts as an alteration of the flow regime.

The **status** of a reach is the class of its elements averaged over the last four seasons (flow and floodplain: the mean
EQR; peaking and fine sediment: the mean value; temperature, nutrients, residual flow, continuity and impoundment: the
worst season). An element without
the pressure on the reach (no plant, no barrier, no floodplain, no quality chain) is left out.

## 2. In the game

- **Ecology view** (`ecology` in `views.toml`): every unit washed by its class (the ink ramps of the design instead of the
  WFD map colours, so the alert red stays reserved: dark and light water blue for high and good, paper for moderate, ochre
  and brown for poor and bad). The inspector names the element that sets the class and why (the flow index furthest from
  natural, the fish region and its limit, the barriers and passes) and lists the other elements.
- **Society**: the ecology index of the season summary is the length-weighted mean class score of the player's reaches (1
  high, 0.75 good, 0.5 moderate, 0.25 poor, 0 bad); it drives the environmental groups and households as before. In
  addition the environmental groups (0.6 points) and the anglers of the rural communities (0.3 points) shift their target
  approval per percentage point of river length in good or better status gained or lost since the first year
  (`[ecology]` of `actions.toml`).
- **Levers**: fish passes (build tool, project `fish_pass`, 1.5 MEUR a barrier, estimate), the residual-flow law and the
  peaking limit (`hydropower.md`; with the survey they also bring the surveyed reaches of the small plants to good),
  reconnected floodplains (`floodplains.md`), less water use and fewer new plants, the nutrient laws through the quality
  chain, the land levers of the sediment layer (land use, soil care, wetlands), and buffer strips along the rivers (build
  tool, `land-levers.md`): the riparian zone, shade and nutrient retention.
- **Season report**: a brief only when reaches changed their class in the season (up or down, with the units on the map).
- **Energy window, section Rivers**: the share of the river length good or better, moderate and poor or bad over the
  seasons (`chart.gd`), and the change since the first year.

## 3. Tests

`ecology.rs`: class boundaries, natural flow high and a dry river bad, one out all out, peaking, continuity and fish pass,
floodplain cap, temperature by fish region (QZV values), residual flow rules, seasonal averaging, the surveyed continuity
(fish regions only, weights, fish passes on the heaviest barriers), impoundment, surveyed residual flow and peaking, fine
sediment classes, temperature by typology region. `ecology_game.rs`: the survey tables, year averaging, changes, foreign
units. `ecology_views.rs`: element texts. Real-package tests (ignored):
`real_campaign_ecology_status` (every reach classed, shares add up, a fish pass enters the model) and
`real_country_ecology_against_the_reported_status` (the validation).

## 4. Validation

Per NGP 2021 water body on the calibrated country set with the quality chain, sediment and survey, thresholds set on
one half of the rivers and reported on the other (entry 2026-11-25-04): the same class on 48 % of the length of the
validation half (29 % before this round; 42 % for calling everything moderate), within one class 86 %, objective met or
missed in both 73 %, weighted kappa 0.34 (0.07 before). Poor and bad are rarely hit: the morphology of the lowland
streams is missing.

## 5. Open points

- Biological elements are not modelled; the status is predicted from pressures (the approach of a pressure-impact
  analysis, not of the WFD monitoring).
- Morphology (bank and bed works): the NGP 2021 morphological pressure layer is not published as open data for the whole
  country (data.gv.at has the Tyrol, Salzburg and Upper Austria layers only); without it the model misses the main
  pressure of many lowland water bodies.
- A unit holds one simulated river: side streams share its nutrients and sediment but not its flow and temperature
  (the validation scores them so); the game scores the main river of every unit.
- The code table of the typology fish regions is inferred; the barrier position enters through the region weight and the
  density per km of fish river (the inverse of the mean free-flowing distance), not through the distance to the next
  barrier along the network or the habitat upstream.
