# River ecology and habitat (roadmap item 17)

Code: `sim/upstream-sim/src/ecology.rs` (elements, classes, one-out-all-out), `ecology/combined.rs` (combined pressure
index), `sim/upstream-godot/src/game.rs`
(natural reference run, season statistics of temperature and nutrients), `ecology_game.rs` (status per reach and season,
national shares), `actions/ecology.rs` (inputs of a season, barriers, fish passes, approval), `ecology_views.rs` (Ecology
view and inspector), `ecology_api.rs` (`UpstreamActions.ecology_status`), `frontend/scripts/energy.gd` (Rivers section of
the Energy window, season-report briefs). Data: `regions/common/ecology.toml`, the hydromorphological survey
`pipeline/ecology_reaches.py` (per unit for the package, per water body with the reported status for the validation);
`pipeline/ecology_pressure_fit.py` fits the index on the training half.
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
| Morphology | bank and bed modification: where the open regional hydromorphological survey (Tirol, Salzburg: classes 1 natural to 5 piped per 500 m section, the worse of bank and bed; Upper Austria: its very good reaches) covers a quarter of the river, its length-weighted mean class; elsewhere the corridor index = urban share + arable share of the land 100 m from the river (CORINE 2018) + straightened share of the river (sinuosity below 1.05 over 1 km), 0 to 3 | survey: mean class up to 1.25 high, 2.5 good, 4.5 moderate; index up to 0.4 high, 1.0 good, 2.0 moderate, above bad (set on the training half) | land-use proxies of Grizzetti et al. 2017 (Scientific Reports 7, 205; search summary); regional layers CC BY 4.0 (`data/raw/hymo-*`); validation entry 2026-11-25-14 |
| Floodplain | share of the restorable floodplain reconnected (`floodplains.md`), growing in over six years after the works (`river-restoration.md`) | EQR 0.6 diked to 1 reconnected: a hydromorphological element decides between high and good only (WFD Annex V 1.2) | estimate within the WFD rule |
| Riparian zone | share of the field banks of the unit's streams with a buffer strip (`land-levers.md`), shown only where strips exist | EQR 0.6 bare to 1 planted; does not cap the class (decided on the water bodies: the rule capping every reach with field banks at good fitted worse, weighted kappa 0.30 against 0.36 on the training half) | validation entry "riparian rule" |
| Combined pressures (habitat index) | weighted sum of the surveyed pressures (barriers, impounded, residual-flow and peaking reaches, built-up and farmed corridor, straightened length, built banks, cropland of the catchment) | four limits of the index, `[combined.habitat]` | proportional-odds regression (McCullagh 1980) on the training half; see below |
| Catchment pollution (pollution index) | weighted sum of the built-up and cropland share of the corridor and of the whole catchment above the reach | four limits, `[combined.pollution]` | the same regression on the pollution component of the NGP |

**Combined pressure indices** (2026-12-15, two indices since 2026-12-16). One out all out over single pressures misses that
several moderate pressures add up. The NGP reports the status as the worse of two components: fish and habitat
(hydromorphological pressures) and pollution (bed animals, algae, plants, chemistry). Each has its own index
`sum(weight x pressure)` and its own class. Where a reach has a survey they take the place of the surveyed elements
continuity, impoundment, morphology and the surveyed residual-flow and hydropeaking reaches (`ReachScore::deciding`).
Continuity, impoundment and morphology are still shown in the inspector, without a class of their own; the inspector names
the three largest shares of an index. The simulated elements (flow regime, temperature, nutrients, fine sediment, floodplain,
riparian zone, the residual flow and peaking of the simulated plants) stay one out all out beside them. The weights come from a
proportional-odds regression of each component on the surveyed pressures, bounded at zero so that no pressure improves the
status; the limits maximise the weighted kappa of the out-of-fold predictions (five folds by river) within the training
half. Only pressures the survey measures are predictors, not the risk or pressure judgement of the NGP. The reported status
is not independent of them: water bodies without a measurement (types B and C, 72 % of the held-out length) get their
status from the pressures by the rules of the NGP (section 4). Without a survey or a `[combined]` table the single elements
decide as before.

The **land of the catchment** (`pipeline/ecology_catchment.py`: the WorldCover cropland and built-up cells summed down the flow
directions) is the strongest predictor of the pollution component: rank correlation 0.70 on measured bodies. Wastewater people per
km2 added nothing to it and are not in the model. The fertiliser law and the nitrogen retention of the buffer strips scale
the cropland term of the player's units, weighted by cropland upstream (`actions/ecology.rs`, `field_pressure`). The country units
keep their flow directions (`d8.bin`); for a catchment package the ecology step writes them from the terrain grid
(`upstream-cli directions`).

The **survey** (`pipeline/ecology_reaches.py`) samples the NGP 2021 layers every 100 m onto the units (and, for the
validation, onto the water bodies): the typology network with its fish regions, the barriers snapped to it (their fish
region), the impounded, residual-flow and hydropeaking reaches; with `--morphology` (`[ecology] morphology` and `corridor`
of the region table) also the regional morphology sections snapped to the typology, the corridor land cover and the
straightened length of the water body lines (columns `morph_1_km` to `morph_5_km`, `corridor_km`, `urban_km`,
`arable_km`, `sinuosity_km`, `straight_km`; optional for the game). The fish-region codes of the typology are not published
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
worst season, as for the combined index). An element without
the pressure on the reach (no plant, no barrier, no floodplain, no quality chain) is left out.

## 2. In the game

- **Ecology view** (`ecology` in `views.toml`): every unit washed by its class (the ink ramps of the design instead of the
  WFD map colours, so the alert red stays reserved: dark and light water blue for high and good, paper for moderate, ochre
  and brown for poor and bad). The inspector names the element that sets the class and why (the flow index furthest from
  natural, the fish region and its limit, the barriers and passes) and lists the other elements. **Uncertainty:** the row "How
  sure" gives the two likeliest classes of the habitat and pollution regressions together and the chance of failing good
  (`CombinedPressures::probabilities`); the view states how often the map agrees with the plan on held-out rivers and how
  often on rivers with measured biology, against chance (`[agreement]` of `ecology.toml`, from the country run of
  validation entry 2026-12-16-07; without the table the view leaves the sentence out).
- **Society**: the ecology index of the season summary is the length-weighted mean class score of the player's reaches (1
  high, 0.75 good, 0.5 moderate, 0.25 poor, 0 bad); it drives the environmental groups and households as before. In
  addition the environmental groups (0.6 points) and the anglers of the rural communities (0.3 points) shift their target
  approval per percentage point of river length in good or better status gained or lost since the first year
  (`[ecology]` of `actions.toml`).
- **Levers**: fish passes (build tool, project `fish_pass`, 1.5 MEUR a barrier, estimate), the residual-flow law and the
  peaking limit (`hydropower.md`; with the survey they also bring the surveyed reaches of the small plants to good),
  reconnected floodplains (`floodplains.md`), the restoration of straightened and built rivers (`river-restoration.md`, which
  also says what has no lever), less water use and fewer new plants, the nutrient laws through the quality
  chain, the land levers of the sediment layer (land use, soil care, wetlands), and buffer strips along the rivers (build
  tool, `land-levers.md`): the riparian zone, shade and nutrient retention.
- **Season report**: a brief only when reaches changed their class in the season (up or down, with the units on the map).
- **Energy window, section Rivers**: the share of the river length good or better, moderate and poor or bad over the
  seasons (`chart.gd`), and the change since the first year.

## 3. Tests

`ecology.rs`: class boundaries, natural flow high and a dry river bad, one out all out, peaking, continuity and fish pass,
floodplain cap, temperature by fish region (QZV values), residual flow rules, seasonal averaging, the surveyed continuity
(fish regions only, weights, fish passes on the heaviest barriers), impoundment, surveyed residual flow and peaking, fine
sediment classes, temperature by typology region. `ecology/combined.rs`: the terms and weights, every pressure raises the
index, a fish pass lowers it, the index takes the place of the single surveyed pressures, simulated elements still bound the
class. `pipeline/test_ecology_pressure_fit.py`: the fit on synthetic water bodies. `ecology_game.rs`: the survey tables, year averaging, changes, foreign
units. `ecology_views.rs`: element texts. Real-package tests (ignored):
`real_campaign_ecology_status` (every reach classed, shares add up, a fish pass enters the model) and
`real_country_ecology_against_the_reported_status` (the validation).

## 4. Validation

Per NGP 2021 water body on the calibrated country set with the quality chain, sediment and survey, thresholds set on
one half of the rivers and reported on the other (entry 2026-11-25-04): the same class on 48 % of the length of the
validation half (29 % before this round; 42 % for calling everything moderate), within one class 86 %, objective met or
missed in both 73 %, weighted kappa 0.34 (0.07 before). Poor and bad are rarely hit: the morphology of the lowland
streams is missing.

With morphology (entry 2026-11-25-14, round-8 package): validation half same class 48.3 -> 50.6 %, within one 85.4 ->
88.8 %, weighted kappa 0.345 -> 0.384 (training 0.383 -> 0.414). The element pulls reported moderate, poor and bad bodies
with built or farmed banks out of high and good (2,755 -> 1,975 km), but poor and bad stay almost never simulated: neither
the corridor index nor the Alpine survey separates them from moderate. A multiple-pressures rule (poor from N elements at
moderate) did not improve the training half and is not in the model.

With the combined pressure index (entry 2026-12-15 on the combined pressure index, same simulation before and after): validation
half same class 48.1 -> 54.1 %, within one 88.3 -> 92.1 %, weighted kappa 0.367 -> 0.453. **On the measured water bodies
(type A) there is no skill before or after (0.079 and 0.037).** Recall of good falls from 0.46 to 0.19, of poor from 0.08 to
0.02 and of bad from 0.09 to 0.

## 5. Open points

- The status agrees with the pressure-based assignment of the NGP and only weakly with measured biology. The data set a
  ceiling: two surveys of one site in different years agree with a weighted kappa of 0.47 to 0.48. The pollution component is
  predicted about that well; the habitat component (the fish, which set the class of most measured bodies) is not: 0.23 to
  0.27, a random forest on the same pressures 0.35. Fish data are not open (the H2O database is non-commercial).
- Poor and bad are still rarely hit (recall on the held-out half 0.15 and 0).
- Biological elements are not modelled; the status is predicted from pressures (the approach of a pressure-impact
  analysis, not of the WFD monitoring).
- Morphology (bank and bed works): only Tirol and Salzburg publish graded survey layers (Upper Austria its very good
  reaches); elsewhere the corridor index stands in. It describes the land beside the river, not the bed, and does not
  separate poor and bad lowland bodies from moderate ones. No player lever acts on it yet (restoration of banks).
- A unit holds one simulated river: side streams share its nutrients and sediment but not its flow and temperature
  (the validation scores them so); the game scores the main river of every unit.
- The code table of the typology fish regions is inferred; the barrier position enters through the region weight and the
  density per km of fish river (the inverse of the mean free-flowing distance), not through the distance to the next
  barrier along the network or the habitat upstream.
