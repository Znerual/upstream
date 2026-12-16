# Water-state game: game loop brainstorm (draft 1)

Working titles: *Headwaters*, *Watershed*, *Wasserhaushalt*, *Day Zero*.

## Core fantasy

You lead a country that shares rivers, aquifers and rain with its neighbours.
Keep every citizen supplied with safe drinking water for 50 to 150 years while the
climate drifts, the population grows and neighbours act in their own interest.
The weather is real (historic data); your decisions and the world's emissions bend it.

## Time structure

| Layer | Length | What happens |
|---|---|---|
| Tick | 1 month (internally daily or 10-day for hydrology) | Rain, snow, evaporation, runoff, recharge, demand, supply |
| Turn | 1 water year | Player decides; 12 ticks animate on the map |
| Term | 4 to 5 turns | Election or legitimacy check, budget plan, treaty renewals |
| Era | Decades | Climate drift, infrastructure ageing, global summits, tech unlocks |

Default campaign: 1960 to 2100. Past years replay observed weather (perturbed by your
changes); future years draw from an emulated climate.

## The annual loop

1. **Water-year briefing.** Stocks (reservoirs, aquifers, snowpack, soil moisture,
   lakes, wetlands), last year's supply reliability per city, and a seasonal outlook
   with probabilities ("62 % chance of a dry winter: El Niño forming").
2. **Decide.** Spend budget and political capital on:
   - laws and rules (water rights, prices, pumping quotas, zoning),
   - projects (dams, wells, pipelines, desalination, reuse plants, wetland restoration,
     reforestation, monitoring stations),
   - diplomacy (treaties, trade, aid, complaints, summit pledges).
   A **preview ghost** shows the expected effect as a fan chart before you commit.
3. **Simulate.** Twelve months play out on the map: rain fronts, rivers swell, lakes
   shrink, groundwater tables fall. Events interrupt (flood, heat wave, contamination,
   protest, neighbour fills a dam).
4. **Consequences and causes.** Year report with a water-balance Sankey per basin and a
   **"why" tracer**: click a dry tap and follow the chain back (city, reservoir, river,
   upstream withdrawals, low rain, El Niño, warmer temperature).

## Meta loop (decades)

- Infrastructure needs 2 to 15 years to build and decays without maintenance.
- Aquifers respond over decades; mistakes made early hit hard later.
- Climate summits every 5 to 10 years: global emissions are a public-goods game with all
  AI countries; your own share is small, your diplomatic weight is not.
- Population, economy and diet shift, which shifts demand.

## Signature mechanics

1. **The weather deck.** Each year is drawn from historic analogue years, conditioned on
   global temperature and ENSO/AMOC state. The deck is visible: warming visibly adds
   extreme cards and removes mild ones. An intuitive picture of climate change, backed
   by real data.
2. **Groundwater as a hidden bank account.** Overdraft is easy and invisible. Consequences
   come late: dry wells, land subsidence, saltwater intrusion, dead springs. Monitoring
   wells and satellite gravimetry (GRACE-style) lift the fog of war. Knowledge is a
   resource you invest in.
3. **Green water vs blue water.** Forests and wetlands raise evaporation (less runoff here)
   but recycle moisture into rain downwind, buffer floods, recharge aquifers and filter
   water. Some benefits land in a neighbour's country. Real trade-offs, real diplomacy.
4. **Upstream/downstream asymmetry.** Upstream holds the tap, downstream holds the army,
   the money or the sea access. Each map gives each side a different lever.
5. **Virtual water.** Importing food imports the water used to grow it. A drought strategy,
   but it ties you to trade partners.
6. **Decisions under uncertainty.** Fill the reservoir for summer or keep space for a
   flood? Seasonal forecasts are probabilistic; better monitoring narrows them.
7. **Laws as rule systems, not buttons.** Each law has parameters, an implementation
   delay, an enforcement level (budget, corruption) and supporters/opponents.

## Player levers (first cut)

- **Water law:** allocation model (riparian, prior appropriation, permit/quota, public
  trust), priority order (drinking > ecology > farms > industry or other), minimum
  environmental flows.
- **Prices and incentives:** tiered tariffs, irrigation subsidies, efficiency grants,
  pumping fees, metering.
- **Land use:** zoning brush on the map (forest, wetland, farmland type, city), drainage
  bans, peatland rewetting, grazing limits.
- **Infrastructure:** dams and reservoirs, wells, pipes and transfers, desalination,
  wastewater reuse, managed aquifer recharge, leak repair, treatment plants.
- **Energy and emissions:** coal/gas/renewables mix (affects GHG and water use of power
  plants), carbon price.
- **Knowledge:** gauges, monitoring wells, weather radar, research (unlocks better
  previews and techs).

## Diplomacy (kept simple)

Per neighbour: relation score, trust, dependency (who is upstream), treaty list.

Actions:
- Propose treaty: minimum flow at the border, joint dam operation, aquifer pumping caps,
  data sharing (improves both forecasts), flood warning.
- Trade: food, energy, water transfers; side payments for upstream restraint.
- Aid and joint projects.
- Pressure: complaint at an international body, tariffs, sanctions.
- Global: summit pledges on emissions; reputation for keeping or breaking them.

Treaties have verification: without shared data, the other side can cheat.

## Meters and fail states

- Drinking-water reliability per city (days without tap water), water quality.
- Health (water-borne disease), food security, budget and debt.
- Approval per interest group: cities, farmers, industry, environmentalists, rural.
- Ecology: river health, wetland area, spring flow, fish.
- International standing.

Fail: Day Zero (taps off in the capital), epidemic, unrest or coup, lost election.
Score: population with safe water over time, ecosystem health, debt, standing.

## Modes

- **Historic challenges:** Cape Town 2015 to 2018, Murray-Darling Millennium Drought,
  Aral Sea 1960, Lake Chad, Colorado River, Nile and GERD, Indus, Mekong, Chennai 2019,
  Danube or Alpine glacier-loss scenario.
- **Campaign:** one country 1960 to 2100.
- **Sandbox / god mode:** change global levers (+3 K, AMOC collapse, Amazon cleared,
  no aerosols) and see the water cycle respond. Educational.
- **Later:** multiplayer, one player per riparian country.

Built so far: `docs/modules/modes.md`.

## Intuitive interaction ideas

- Map overlays: rain anomaly, soil moisture, water table depth, river flow, demand vs supply.
- Trace lens: click a city to light up its catchment, aquifer and precipitationshed
  (where its rain evaporated).
- Time scrubber: replay the last year; compare with "no-policy" ghost world.
- Advisors with conflicting advice (hydrologist, farmers' union, mayor, finance minister).
- Paint brushes for land use instead of menus.

## Simulation stack (first sketch, to be refined by the research)

1. Global: GHG emissions to concentrations to global temperature (reduced-complexity model
   such as FaIR); ENSO oscillator; AMOC box model.
2. Regional climate: historic weather (reanalysis) plus deltas from pattern scaling or an
   ML emulator; moisture-recycling correction for land-use change.
3. Land and water: per cell snow, soil bucket, evapotranspiration, runoff, recharge,
   groundwater store; river routing on a real network; lakes, reservoirs, wetlands.
4. Human water: demand by sector, allocation by law, supply network, quality.
5. Society: approval, economy, health, migration.
