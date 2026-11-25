# River ecology and habitat (roadmap item 17)

Code: `sim/upstream-sim/src/ecology.rs` (elements, classes, one-out-all-out), `sim/upstream-godot/src/game.rs`
(natural reference run, season statistics of temperature and nutrients), `ecology_game.rs` (status per reach and season,
national shares), `actions/ecology.rs` (inputs of a season, barriers, fish passes, approval), `ecology_views.rs` (Ecology
view and inspector), `ecology_api.rs` (`UpstreamActions.ecology_status`), `frontend/scripts/energy.gd` (Rivers section of
the Energy window, season-report briefs). Data: `regions/common/ecology.toml`, the barrier survey
`pipeline/barriers_units.py`; validation data `pipeline/ecostatus_units.py`. Validation: `docs/validation/` (ecological status against the NGP 2021).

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
| Water temperature | season maximum of the daily water temperature of the quality chain against the limits of the fish region | high and good limits of QZV Anlage H1 (98th percentile; epirhithral 15/20, metarhithral 17/20, hyporhithral 19/21.5, epipotamal 22/26, metapotamal 25/28 degrees C); moderate up to 1 K over, poor up to 3 K, bad above (estimates) | QZV read; the fish region from the mean elevation is an estimate |
| Nutrients | season means of nitrate-N and total P | 0.5, 1, 2, 4 times 5.5 mg N/L and 0.1 mg P/L (estimates) | estimates |
| Continuity | with the barrier survey of the package (`landscape/ecology/barriers.csv`, NGP 2021 transverse structures, CC BY 4.0): the impassable barriers of the unit less the player's fish passes, per km of river; without it the weirs of the plants and the reservoir dams | none high, all passable good (section 13 (5)); survey: open barriers per km up to 0.3 good, 1 moderate, 3 poor, more bad; without survey one open barrier moderate, two poor, four bad (estimates, the densities set after the first comparison with the NGP) | QZV read; fish-pass passage 41.7 % (Noonan et al. 2012, search summary), quoted with the fish pass, not scored |
| Floodplain | share of the restorable floodplain reconnected (`floodplains.md`) | EQR 0.6 diked to 1 reconnected: a hydromorphological element decides between high and good only (WFD Annex V 1.2) | estimate within the WFD rule |
| Riparian zone | share of the field banks of the unit's streams with a buffer strip (`land-levers.md`), on reaches with at least 20 % field banks | EQR 0.6 bare to 1 planted, like the floodplain: decides between high and good only | estimate within the WFD rule |
| Sediment | not yet: an optional element to add from the sediment layer (`sediment.md`) | | |

The **natural reference** (`Game::attach_natural_reference`) is a copy of the basin without water use, quality chain and
reservoirs (lakes stay), started at the campaign start and stepped with the package weather in lockstep with the game
(about the cost of the hydrology alone, a few tens of milliseconds a season). It keeps the land cover of the start, so a
land-use change of the player counts as an alteration of the flow regime.

The **status** of a reach is the class of its elements averaged over the last four seasons (flow and floodplain: the mean
EQR; peaking: the mean ratio; temperature, nutrients, residual flow and continuity: the worst season). An element without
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
  peaking limit (`hydropower.md`), reconnected floodplains (`floodplains.md`), less water use and fewer new plants, the
  nutrient laws through the quality chain. Buffer strips along the rivers (build tool, `land-levers.md`): the riparian zone, shade and nutrient retention.
- **Season report**: a brief only when reaches changed their class in the season (up or down, with the units on the map).
- **Energy window, section Rivers**: the share of the river length good or better, moderate and poor or bad over the
  seasons (`chart.gd`), and the change since the first year.

## 3. Tests

`ecology.rs`: class boundaries, natural flow high and a dry river bad, one out all out, peaking, continuity and fish pass,
floodplain cap, temperature by fish region (QZV values), residual flow rules, seasonal averaging. `ecology_game.rs`:
year averaging, changes, foreign units. `ecology_views.rs`: element texts. Real-package tests (ignored):
`real_campaign_ecology_status` (every reach classed, shares add up, a fish pass enters the model) and
`real_country_ecology_against_the_reported_status` (the validation).

## 4. Open points

- Biological elements are not modelled; the status is predicted from pressures (the approach of a pressure-impact
  analysis, not of the WFD monitoring).
- The fish region per unit from the elevation; the NGP 2021 typology layer (CC BY 4.0, `data/raw/wisa-pressures-ngp2021/`)
  has it per segment and should replace the estimate.
- Morphology (bank and bed constraints) and impoundments (section 13 (4)) of the NGP pressure layers are not used; the
  barriers count by density over all streams, not by their position on the main stem.
- Sediment and turbidity as an element (the sediment layer is merged); buffer strips act through the riparian zone,
  temperature and nutrients (`land-levers.md`).
