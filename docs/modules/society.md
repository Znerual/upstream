# Society, politics and diplomacy (roadmap module 10)

Code: `sim/upstream-game/` (engine-independent, depends on `upstream-sim`, no Godot types).
Data: `regions/common/{groups,policies,projects,treaties,rules}.toml` (defaults for every
country) and `regions/<region>/society.toml` (country values). Money is million EUR at 2020
prices, volumes m3 per season, people in persons, time in seasons (4 per year).

Every table row or rules section has `status` (verified, derived, estimated) and `source`;
`Config::validate` rejects empty sources, unknown group or sector ids, policies with bad ranges
and projects whose central cost lies outside its range or does not equal `unit_size * EUR per
unit / 1e6`. Nearly all balance values are game design and marked `estimated`; the verified or
sourced facts are listed under "Sources and status".

## Modules

| File | Content |
|---|---|
| `data.rs` | serde tables, `Config::load(common_dir, region_dir)`, `validate()`, group shares by year, election interval by year |
| `state.rs` | `CountryState` (everything that persists), `CountryState::new(&cfg, seed)` |
| `summary.rs` | `SeasonSummary` (input from the simulation), `SummaryBuilder` that fills it from `BasinDay::allocation` and `quality::health::Outcome` |
| `groups.rs` | approval update with exact decomposition, delay and enforcement multipliers, political capital gain |
| `policy.rs` | enact, repeal, enforcement, delay, stances, mapping to `SimInputs` |
| `opposition.rs` | after a lost election: motions, their chance and compromise, political capital |
| `projects.rs` | build, operate, maintain, decay, retire; capacity totals |
| `economy.rs` | output gap from shortages, GDP, budget closure |
| `links.rs` | links to the simulation: heat response and use restrictions of the household demand, lasting output losses of floods and chronic shortages (section "Links to the simulation") |
| `mandatory.rs` | mandatory recurring costs of the water fund: network, grants to municipalities, outbreak response, administration and hydrographic service, research staff, flood repair, drought emergency supply |
| `diplomacy.rs` | neighbours, treaties, compliance with observation rules, proposals, complaints, sanctions, AI, summits |
| `turn.rs` | `resolve_turn`, `Decisions`, `Event`, `TurnResult` |
| `world_events.rs` | historic world events: tables, firing by date, effects on approval, output, running cost, laws, research, diplomacy and cholera imports (`docs/modules/events.md`) |

## Interest groups and approval

Six groups (households and cities, farmers, industry and energy, environmentalists, rural,
utilities). Per group `baseline`, `inertia` (share of the gap closed per season), `influence`
(weight in the national mean on top of the population share, which is interpolated by year from
`society.toml`) and a list of `(driver, weight)`.

Target `T = baseline + sum drivers + sum policy stances + shocks`, `a' = a + k (T - a)`, clamped to
0..100. The change splits exactly into `k c_i` per cause, `k (baseline - a)` as "reversion" and a
"clamp" residual; the national mean change is the share-and-influence-weighted sum of the group
parts (tested to 1e-9). `TurnResult::why` carries both: `groups[i].contributions` and
`country` (sorted by magnitude), for the "why" panel.

Shocks come from the turn itself (sanctions, Day Zero countdown) and from the game:
`Decisions::shocks` (label, group or all, target points) are added to the season's shocks. The game
sends there what the society crate cannot see, for example the wetlands drained or restored against
the start (`docs/modules/wetlands.md`); sent every season, such a shock acts like a standing stance.
Historic world events (`docs/modules/events.md`) add their own labelled shocks while they are active.

Energy drivers (`energy.rs`, `docs/modules/hydropower.md`): electricity price index above 1, river stress below the
hydropower plants, share of the hydropower lost to the laws, net import share of the consumption. Food drivers
(`food.rs`, `docs/modules/food-trade.md`): consumer food price index above 1 (households, -150 points per unit) and farm
income index minus 1 (farmers, +60 points per unit), from the last harvest year. Driver unit values: unserved share of household, rural-household, farm (agriculture plus
livestock) and industry (industry plus energy) demand (0 to 1); health = relative risk minus 1
(floor -0.5, cap 3); ecology = ecology index minus 0.5 (since 2026-11-25 the length-weighted mean ecological status class score of the reaches,
`docs/modules/ecology.md`; without the ecology model the share of reach-days with at least a tenth of the mean flow); prosperity = annual GDP growth minus
trend; debt = max(0, debt in years of revenue - 1), cap 5; condition = capex-weighted asset
condition minus 0.7. Weights are target points per unit, e.g. households: -90 per unit unserved
household demand, so 10 % unserved lowers the target by 9 points.

Political capital: gain per season `base_gain * clamp((mean - neutral)/span, 0, 1.5) * (0.5 +
credibility/200)`, capped at 100. Enacting a law costs capital `capital_cost * (1 + opposition
surcharge)`; the surcharge grows with the share of opposed groups, their stance weight and their
discontent, so opinion changes what the player can do. Low national approval (below the
threshold) lengthens law delays by `delay_slope * shortfall share` and raises enforcement cost by
`enforcement_slope * shortfall share`. Protest events fire for groups below 25 with at least 12 %
population share.

Elections (legitimacy checks): every `election_interval(year)` years (Austria: 4 until 2007, 5
from 2008, B-VG art. 27), win probability `logistic((mean - 45)/8)`, drawn with the seeded
generator. A lost election leads into opposition; the next won one brings the player back into government.

### Opposition

Code: `opposition.rs`; values: `[opposition]` of `regions/common/rules.toml` (game design, estimated). State:
`CountryState::opposition_since`.

| | In government | In opposition |
|---|---|---|
| Works, fund, research, treaties, enforcement, climate pledges | player | player (the water administration stays) |
| Laws | the player passes them for political capital | the player tables a motion, the government votes |
| Political capital | gain per season | half of it lost at the defeat, half the gain |

A **motion** costs half the capital of the law, whatever the vote, and is decided at the end of the season:
`chance = 0.7 * logistic((approval + 2 * support - 50) / 10)`. `support` is the change of the mean target approval (groups
weighted by size and influence) that the new law would bring, so a motion the groups want passes more often, and so does
every motion of a player whose water policy is liked. What passes is a compromise: 60 % of the change asked for, with the
usual delay; a choice (allocation) or a repeal passes as asked, a repeal without loss of credibility. Laws that were
passed before the defeat stay in force and pending ones still come into force.

The law and climate windows show the chance and the compromise before the order (`Campaign::quote_motion`), the preview
computes the compromise, and the decision record of the debrief says whether the motion was adopted. This is the whole game of a run with simple elections; the next section adds a
government with a programme and coalitions. With `[coupling] elections` in the `voters.toml` of the region (off by default)
the voter model holds the elections with the real parties instead of the draw (`docs/modules/politics-voters.md`, sections 16 and 17);
the rules of this page for programmes, promises and offers stay. The player then runs the water administration only while the own party governs or holds the water portfolio; out of office a default government builds, proposals of the player go to a vote of all parties, and the player can campaign for the party (`politics/office.rs`, section 20 of that page). The table above holds for simple elections and for the draw. `UPSTREAM_DEV_OPPOSITION=1` starts a run in opposition
(checks, screenshots); `UPSTREAM_DEV_KEEP_OFFICE=1` takes the consequence out of elections.

### Camps, governments and coalitions

Code: `politics/` (`agenda.rs` programme, votes and reactions; `coalition.rs` seats, offers and promises; `text.rs`
sentences; `auto.rs` answers for scripted runs). Values and texts: `regions/common/politics.toml` (all game design,
estimated). State: `CountryState::politics`. Active in campaigns and scenarios with an election before the end; not in the
sandbox, in free play, with "Simple elections" (New game, `RunSetup::simple_elections`), with `UPSTREAM_DEV_KEEP_OFFICE`, or
in saves from before 2026-12-16.

**Camps.** Four fictional camps stand for parts of the interest groups (town, countryside, industry, river) and for no real
party. What a camp wants is the change of the target approval of its groups, weighted by size and influence, from the
stances of `policies.toml`. Their shares of the votes follow from size, influence and discontent of the groups, so the
countryside shrinks and the river camp enters parliament when its group has grown.

**Seats and the chance to win.** The election of the section above is unchanged: one draw `u`, won when
`u < logistic((mean - 45)/8)`. The same draw gives the approval of the day `e = mean - 8 logit(u)`, which is above 45 exactly
when the election is won, and the votes of the player's camp are `0.40 + 0.006 (e - 45)`, between 0.15 and 0.65. A lost
election therefore always has fewer seats than a won one. Every other draw of the module comes from a generator of its own
(`Politics::rng`), so the camps shift no draw of elections, treaties or epidemics. The elections of a run still differ from
those with simple elections once laws or capital differ, because approval differs. A majority is 51 of 100 seats.

| Role | When | Laws | Political capital |
|---|---|---|---|
| alone | won with a majority | player | as before |
| coalition | won, partner chosen | player; a promised law costs half | a kept promise +5, a broken one -12 |
| minority | won, no partner, or the partner left | player, at 1.5 times the cost | as before |
| junior partner | lost narrowly (34 seats or more), offer accepted | own field (tariff, water charge, grants, allocation, environmental flow, pumping quota, public health) at 1.25 times the cost, motions for the rest | half of the loss comes back, 0.75 of the gain |
| opposition | lost | motions | as above |

**Programme.** The largest other camp forms the government with the fewest partners that give a majority (among equals the
one that agrees most). It writes 2 to 4 bills for the term: introduce, tighten, weaken or repeal, ranked by the support
of its camps plus half the support of the country; votes after 4, 7, 10 and 13 seasons. A law that any camp of the
government wants is never cut. A partner that loses more than 3 points blocks a new law. A law that was passed rests for 8
years and a failed one for 4, so nothing swings with every election. Laws have a first year and fund-paid programmes need a
reserve in the water fund (`[introduce]`). The pumping quota is never proposed: it cuts the
permits of every use, towns included. A bill passes with `0.95 logistic((12 + support of the country - pressure)/10)`.

**Means of the opposition.** A motion against a bill (pressure 8 at an approval of 50, 40 % of the law's capital cost), a
campaign in each group that loses by it (3 points plus its weighted loss, 5 capital), or a compromise: the player's votes
make one bill pass for certain and the government gives another one up, with a chance that depends on what it gains and
loses. The chances are shown before the order. Motions of the player count the support of the government's camps with half
the weight.

**Reactions.** After a drought, a flood, an outbreak or high debt (`[react]`) the government withdraws a bill that would
weaken a law against it, or takes such a law up with a vote two seasons later, once per kind of event and term; the message names the reason.

**Coalition.** Every camp that gives a majority offers itself with one or two demands (a law within 8 seasons) and one or two
laws it rules out, known before the choice. A broken promise costs 12 capital and 20 points of target approval among the
partner's groups for two seasons; the partner leaves with a chance of 50 % at the first and for certain at the second break,
and an early election follows two seasons later. In a region with `[grand_coalition]` (Austria until 1966) the run starts in a
coalition with the largest other camp without any promise, a defeat always brings an offer as junior partner, and a
partner asks for one law and rules out one.

**Where it shows.** The window Politics (`frontend/scripts/politics.gd`, under More), one line per law in the Law window on
where the camps stand and what it does to a promise, the messages of the season, the debrief (who governed when, the laws that
fell), the chain of causes and three rules of the advisors (a law that another government gave up, for five years). Not
modelled: a second partner in the player's coalition, votes of single camps on single bills, and an upper house.
`UPSTREAM_DEV_OFFERS=1` starts a run with a partner to choose.

## Policies and laws

Kinds: tariff, allocation, env_flow, pumping_quota, fertiliser_limit, building_code,
road_salt_limit, tax, carbon_price, residual_flow, peaking_limit, renewables, public_health, grants, soil_protection,
flood_zone_ban, groundwater_protection, settlement_boundaries, land_take_cap (the zoning laws,
`docs/modules/zoning.md`). Each has a level range with default (= not in force) or choices
(allocation), capital cost, one-off money cost, enforcement cost per season, delay, voluntary
compliance floor, effect scale, and supporters and opponents with weights (stance at the
maximum level, scaled by position between default and bound).

Player-facing texts (`[policy.display]` of `policies.toml`, `policy_text.rs`): the `unit` of a
policy stays the developer description of the level in model terms; the Law window, the Climate
and Health windows show instead an explanation of the law and a sentence for every level. The
number of a level has one of six formats: `percent` (env_flow: share of the mean flow),
`effect_percent` (strictness laws: the cut at full compliance, `100 effect_scale q` %),
`tariff_eur` (the price ratio times the country's `tariff_ref_eur_m3`) and `gdp_share` (percent of
GDP with the levy in million EUR per year at the current GDP) and `return_years` (flood_zone_ban: the return
period of the banned zone as a bare number, "the {value}-year flood") and `ha_per_day_cap` (land_take_cap: the
cap `effect_scale (1 - level)` in ha a day). A sentence for the default level
(`off`) and named ranges of the level (`steps`, e.g. Light, Moderate, Strict) are optional;
allocation choices carry an `explain` sentence each. `Config::validate` rejects a policy without
these texts.

Sections of the Law window (`frontend/scripts/action_panels.gd`; flags of `UpstreamActions.policies`): the
water laws (allocation, environmental flow, pumping quota, tariff, municipal grants), "Energy and hydropower" (carbon
price, residual flow, peaking limit, wind and solar programme; `docs/modules/hydropower.md`),
"Towns and buildings" (the water-saving building code, the building ban in flood zones, the settlement boundaries,
the land-take cap), "Public health" (public-health
law) and "Land, fields and roads" (soil protection, fertiliser and road-salt limits, groundwater protection zones). Every law row has the explanation and level
sentence of `[policy.display]`, the setting in force and a coming change, the slider with the quote (political
capital, delay, one-off cost, enforcement per year at full enforcement, change of every group's target
approval; `Campaign::policy_effects`), preview, enact, cancel and repeal. The inspector of the water use view
shows the building code for the unit (`landscape_views::building_code_row`, from `Game::facts` which
`Campaign::publish_facts` fills after loading and after every season): the level in force, its compliance and
the cut once the buildings follow, the household demand of the unit after the laws against the demand table,
a coming change, and abroad that the law does not apply.

Compliance `= (1 - corruption) * (floor + (1 - floor) * enforcement)`; the effective level of a
law is `default + compliance * (level - default)`. Allocation rules apply only when compliance is
at least 0.5. Delay: a decision after season s with delay d is in force for season s + 1 + d.
Repeal is immediate, costs half the capital cost and `repeal_credibility_penalty` credibility
(which lowers capital gain); cancelling a pending change is free.

Explicit mappings to the simulation (`policy.rs`, all tested):

| Policy | Simulation input |
|---|---|
| allocation choice | `Law::model` (`Proportional`, `SectorPriority(order)`, `Seniority`) |
| env_flow level f | `EnvFlow::FractionOfMean(f_eff)` (`Off` at 0) of the mean outflow of the unit, which `Campaign::set_season` gives every river source (until 2026-12-27 the mean was 0 and the law kept nothing); range from Tennant 1976 |
| pumping_quota strictness q | `Law::enforce_permits = q_eff > 0`; `SimInputs::permit_scale = 1 - 0.6 q_eff`; permits are 1.2 times the demand of the season before policy, at least those of the start |
| tariff price ratio r | demand multiplier `r^e` per sector, constant elasticity e (rules.toml), closing `adjustment` of the gap per season |
| building_code q | household demand times `1 - 0.15 q_eff` (the player's units only; the demand multiplier closes `adjustment` of the gap to its target each season) |
| fertiliser_limit q | `fertiliser_surplus_multiplier = 1 - 0.5 q_eff` |
| road_salt_limit q | `road_salt_multiplier = 1 - 0.5 q_eff` |
| tax level | revenue `level_eff * GDP / 4` |
| public_health q | `public_health_multiplier = 1 - 0.8 q_eff` on the dose and direct route of waterborne pathogens (boil-water notices, hygiene), `quality::supply::PublicHealth::exposure_multiplier` |
| carbon_price c, renewables q | the energy mix of `energy.rs` (`docs/modules/hydropower.md`): fuel switch, imports, the rest of the economy, the programme; `SimInputs::energy_emissions` for the climate layer |
| residual_flow q, peaking_limit q | `SimInputs::residual_flow_level`, `peaking_limit_level`; the game maps them to the plants' operation (`hydro.rs`) |
| soil_protection q | `compaction_multiplier = 1 - 0.4 q_eff` on the target compaction of the fields of the player's units (`docs/modules/soil.md`, Game levers) |
| flood_zone_ban T | `ZoningInputs::flood_ban_years = T` and `flood_ban_share` = compliance once in force; the adapter keeps that share of the flood-zone part of each unit's growth out of the zone of T (`actions/zoning.rs`, `docs/modules/zoning.md`) |
| settlement_boundaries q | `ZoningInputs::settlement_level = q_eff`; that share of each year's new built-up land follows the strict rule (more weight on the settlement, none in the 100-year zone and the protection zones), the total unchanged (`docs/modules/zoning.md` section 6) |
| land_take_cap q | `ZoningInputs::land_take_cap_ha_day = 30 (1 - q_eff)` for q_eff > 0 and `retention_level = q_eff`; the new built-up land of a year above the cap is scaled down, and floodplain works cost `1 - 0.3 q_eff` of their price |
| groundwater_protection q | `ZoningInputs::protection_level = q_eff`, `protection_cut = 0.4`; the nitrogen surplus of a unit's farmland times `1 - 0.4 q_eff z`, z the share of the unit in the recharge area of its public wells and springs (`docs/modules/zoning.md`) |
| grants (municipal_grants) level g | grant rate = statutory rate of the year + g_eff; pace of the connection programme `1 + 4 (rate - statutory)` (0.5 to 2); the adapter shifts the connected share of the demand rows and the sewer share of the quality chain by the lead (`mandatory.rs`, Mandatory costs) |

## Projects

Reservoir, well, treatment plant, wastewater plant, pipeline (cost per 100 km), monitoring
station, desalination, flood protection (levees and walls of one unit, capacity in protected
persons), and works of kind `landscape` without a capacity total, whose effect the game applies to the basin
(floodplain reconnection, retention polder, storm-water retention, unsealing, sewer separation, soil-care programme;
`regions/common/projects.toml`, `docs/modules/floodplains.md`, `docs/modules/stormwater.md`). Capex is paid over the build time; the
asset works at `units * unit_size * condition`; condition falls by `decay_per_season * (1 -
maintenance_level)`; past its lifetime it is capped at 0.5, decays at twice the rate regardless of
maintenance and retires at 0. Operation costs `capex * opex_frac / 4` per season, maintenance
`capex * upkeep_frac / 4 * level`. Construction stalls (no progress, no cost) when debt exceeds
`debt_limit_years_revenue` years of revenue. `SimInputs::capacity` gives the adapter the
capacities after condition and the sites of operating border stations.

## Economy and budget

Potential GDP follows the region's historic real GDP series (`regions/<region>/gdp.csv`, below) or,
without a table, grows at the trend of `rules.toml`; after the observed and forecast years a population/labour
factor and a public water-capital factor multiply it, and capital lost to floods and chronic shortages lower it for
some years (section "Links to the simulation"); the output gap is `sum_s gdp_share * water_share * sensitivity * unserved
share` (`water_share`: the part of a sector that depends on the water it asks for; 0.023 for farming, whose water is irrigation, else 1) plus sanction hits and the output loss of large floods, approached with `gap_smoothing` per
season, so output recovers after a drought. Budget per season: revenue = water levy + tariff
receipts (`ratio * reference tariff * delivered household and industry volume * (1 -
corruption)`) + electricity sales + the disaster fund; costs = the mandatory recurring costs (next section), project opex, maintenance,
construction, enforcement, research, admin of new laws, side payments, interest. `debt_after =
debt_before - (revenue - costs)` (tested). The budget is the national water fund's: health care is
paid by another ministry and is not in it.

**Population and labour (`economy.rs`, `[economy]`).** After the observed and forecast years of the GDP series
(Austria: from 2028; from the campaign start without a series) potential output is multiplied by a population
factor. Each calendar year it is multiplied by `((population / previous population) / (1 +
reference_population_growth_annual)) ^ population_elasticity`, with `reference_population_growth_annual = 0.006`
(the population growth embedded in the 2004-2024 GDP trend) and `population_elasticity = 0.5` (a labour-share order of
magnitude, estimated). The people are the country's people of the season summary, so the scenario `migration` and the
other population paths now move total GDP: slower population growth lowers total GDP but not proportionally, so GDP
per head rises; faster growth raises total GDP. `CountryState::economy` (`EconomyState`) saves the factor and the last
population; `EconomyStep::gdp_per_head_eur` and the treasury API report GDP per head. Before the projection years the
factor is 1, so the observed and official forecast GDP stays unchanged.

**Public water capital (`economy.rs`, `[water_capital]`).** From the same projection start, the stock of public water
infrastructure is a factor of production: it starts at `initial_eur_per_person = 1600` per connected person (the water
supply stock per person of `[grants]`, network plus production), depreciates by 2 % a year, and grows with the
season's water investment: the player's project construction plus the municipal eligible investment of
`mandatory::step_grants` (new connections, renewal and waterworks). Potential output is multiplied by `(stock / stock
at the start of the projection) ^ elasticity` with `elasticity = 0` since 2026-12-27: the factor is 1, the stock is
counted and has no return of its own. Water works raise output through the floods and shortages they avoid, which the game
simulates; the former 0.10 belongs to the whole public capital, gave 2.4 EUR of output a year for one EUR of works and counted
those benefits a second time (`docs/research/work-economy.md`, section 8.1). A table can still give an elasticity.

**Budget scope (decision 2026-12-21).** The budget stays the national water fund's, not the whole state budget. The
player is the water administration; the water fund's levy, tariffs, grants and debt are the decisions the game is
about, and the score's debt-over-GDP anchor and the approval drivers are calibrated to that fund. A whole-state budget
would dwarf every water decision and break that calibration without adding a water decision. The open question in
"Open design questions" is therefore resolved in favour of the water fund; general taxation, transfers and
counter-cyclical fiscal policy remain outside the model.

**Disaster fund.** The repair of flood and natural-hazard damage that the water fund books (flood repair,
`fund_share` of the damage; repair of supply works after ice jams, debris flows and avalanches) is paid back by
the national disaster fund from the country's `disaster_fund_year` (`regions/<region>/society.toml`; Austria
1966): the revenue line `BudgetReport::disaster_fund` equals those two cost lines, so floods no longer drive the
water fund's debt. Reason: in Austria the Katastrophenfonds compensates flood damage from its own share of the
income and corporate tax (1.07 %, about 600 MEUR a year in 2022 to 2025; 2025 spending 233.7 MEUR prevention,
91.7 municipalities, 81.1 private, 26.3 Laender, BMF), while the water management fund (Wasserwirtschaftsfonds
1959, Umweltfoerderung since 1993) pays only supply and sewer schemes (Rechnungshof Bund 2020/46). Before the
change the fund's 15 % of the flood damage was its largest deficit line on the country package (68 and 82 MEUR a
year in the 1990s and 2000s, 2.9 bn EUR over 1950 to 2025, docs/validation.md, round-7 entry). The flood damage
still costs output and approval, and the player's protection still lowers it; the game does not cap the
reimbursement at the Katastrophenfonds' annual means.

The opt-in economic model (`docs/modules/economy.md`, off by default) puts a simulated cycle, losses in the supply chains and failures of firms on the path of this section after the record.

### Historic GDP series (`gdp.rs`, `regions/<region>/gdp.csv`, optional)

Columns `year, gdp_meur_2020, source, status` (status `observed`, `forecast`, `projection`). Austria:
1960 to 2024 European Commission AMECO `AUT.1.1.0.0.OVGD` (real GDP at 2020 reference levels, ESA 2010),
2025 to 2027 the Commission forecast of the same file (autumn 2025), 1950 to 1959 the growth of the Maddison
Project Database 2023 (GDP per head times population) chained to the AMECO level of 1960, and 2028 to 2100 a
trend projection: the compound growth of 2004 to 2024 (1.24 % a year), constant. The SSP2 GDP path of the IIASA
SSP database was not used: its public data service needs a login that the pipeline does not have; the trend
of the last two decades is the documented replacement (an SSP2 table can be dropped into the same file).
The series is total GDP, not GDP per head: the trend of 2004 to 2024 includes the population growth of those years
(about 0.6 % a year). The series is the base level: after the observed and forecast years the population/labour and
public water-capital links above multiply potential output, and GDP per head is reported as GDP over the people
(`EconomyStep::gdp_per_head_eur`). `pipeline/gdp_series.py` downloads both sources into `data/raw/gdp-at/` and writes the table. 1950 is
46,613 million EUR at 2020 prices (6,750 EUR per head), 1960 83,326, 2000 303,485, 2020 380,318, 2024
414,261 (before: 45,000 flat in 1950, 2 % a year, 174,000 in 2020).

The series is potential output: values are annual means, placed at mid-year and interpolated
geometrically between seasons; the first season starts at the level of the season before it.
The output gap from water shortages, sanctions and floods applies on top. The prosperity driver of
approval is growth minus the series' own growth around the year (ten-year compound rate), so the 1950s
boom is normal and a recession such as 2009 or 2020 still shows as a negative deviation.

Double counting with world events: the observed years already contain the oil crises, the 2008 crisis,
COVID-19, the opening of the East and EU accession. With a series, `output` and `potential` effects
of world events do nothing while the series observes the year (`world_events::output_loss`, `fire`); all other
effects (research, running cost, approval, laws, diplomacy) stay, and the newspaper effect box says
"Economic output: already in the historic record". Without a series the events cut output as before.
The tariff stays at the 1950 price: no long historic real water-price series was found (Eurostat HICP
water supply starts in 1996, ÖVGW tariff statistics were not located), so there is nothing to apply from 1950.
Population is not a game table of its own: the simulation takes it from the region's population
grids scaled to Statistik Austria censuses (`region.toml`), so no population series was added. After 2023 the people
follow the Statistik Austria and OeROK projections (`docs/modules/population-path.md`), and the society's population and
the spending scaled by it (`budget.reference_population`) with them. The scenario `migration` splits the change of every
Bundesland into natural change (births minus deaths, negative in the projection) and net migration; its migration is
scaled by the economy of the last simulated season (`growth_annual - reference_growth` and debt in years of revenue), so
a worse economy lowers immigration and the natural decline then lowers the people.

## Links to the simulation (`links.rs`, `weather_links.rs`, `actions/weather.rs`)

Since 2026-12-19 (branch `game/links-1`) four quantities of the society layer answer the simulated weather, harvest,
shortages and floods instead of following only tables. Each link has its own section in the configuration; removing it
(or setting its coefficient to zero) switches the link off, and with all four off the results are those of before
(the before-and-after measurement ran the same binary with both sets of tables, validation entry of 2026-12-19).

| Link | Section | Equation | Record years |
|---|---|---|---|
| Household water and heat | `[water_weather]`, `rules.toml` | household claims of the season times `1 + b_s (T - T_n,s)`, clamped to 8 % | applies: the demand table holds no weather |
| Use restrictions after shortages | `[water_restrictions]`, `rules.toml` | next season's household multiplier times `1 - S`, `S >= cut min(1, x / x_full)` | applies |
| Electricity demand and degree days | `[weather]`, `energy.toml` | `D (h dHDD / HDD_n + c dCDD / CDD_n)` on the season's consumption | zero: reference is the observed weather of the same days |
| Domestic food price and harvest | `domestic_flexibility`, `domestic_expectation_years`, `food.toml` | farm-gate price change `d = k (1 - A / E)`, `E` mean of the last five harvests | applies; the import price record is untouched |
| Lasting output losses | `[capital_loss]`, `rules.toml` | potential times `1 - L / (K_Y Y) - scar` | zero: both start after the observed GDP years |

**Household water and heat.** `T` is the mean air temperature of the season's days (mean of the daily minimum and
maximum of the package), weighted by the household demand of the units at the start; `T_n,s` is the mean of the same
season over the normal period 1991-2020 (the part the package's record covers). The response per kelvin `b_s` is 0 in
winter, 1 % in spring and autumn and 2 % in summer (garden watering, pools, showers). The game applies the factor in
`Game::advance_season` after the weather of the season exists (record days or the days of the weather generator) and
before the first day, on the household claims of every node, so a hot summer raises the demand of that summer and its
shortage; `Game::last_heat` keeps the anomaly and the factor. Previews do not apply it. No published coefficient was
found (see the sources); the values are estimates bounded by the Austrian end-use study: outdoor use about 10 to 20 L
per person and day in houses with gardens and annual means that differ by at most 3 L per person and day between years
(Neunteufel et al. 2024).

**Use restrictions.** `x` is the share of the player's household demand that went unserved because the water was not
there (dry source, low-flow rule, source shared out: `mandatory::is_drought`; a missing intake or pipe does not count).
The next season's saving is at least `S = 0.23 min(1, x / 0.1)`; of a new saving 65 % persists (habits, replaced
appliances) and fades to 5 % in ten years, the rest returns within a year. The saving multiplies the household demand
multiplier of `SimInputs` (`links::with_conservation`) outside the smoothing of tariff and code, so restrictions act at
once. A new or tighter restriction is the message "Water-use restrictions after the drought ...". Cut and persistence:
Nemati, Tran and Schwabe 2023 (California mandate of 2015-16: -23 % during it, 65 % of the cut still present in the
three years after); the threshold of full restrictions and both time constants are estimates.

**Electricity and degree days.** `energy.rs` and `docs/modules/hydropower.md` section 4. The adapter computes the
Eurostat degree days per unit and day and weights them like the temperature. While a season lies in the weather record
its reference is the observed degree days of the same days, kept as read at the start, so the electricity record of the
years 1970 to the last record year (and the GDP-scaled years before) stays exactly the record; only the sandbox warming
or the collapse of the Atlantic circulation move it there. After the record the reference is the normal 1991-2020: the
warming of the game's climate lowers the heating and raises the cooling consumption. Heating share 0.08 and cooling share
0.001 of the annual consumption are derived from Toeglhofer et al. 2012 (EL.ADAPT, Austria).

**Food price and harvest.** `food.rs` and `docs/modules/food-trade.md`: the simulated national yield anomaly against
the mean of the last five harvests moves the farm-gate price of the domestic produce by `0.2 (1 - A / E)`; the consumer price takes it with the domestic share of the
supply, the farm income with all of the production (a partial natural hedge). The chance and size of world price spikes
after the record are a labelled scenario card (class C, `food-trade.md`) and not linked: no source ties a European harvest to world price spikes, and El Nino and the oil price failed their test
(`docs/research/food-spikes-heat-pumps.md`).

**Lasting output losses.** Flood damage destroys capital; 95 % of it is uninsured in Austria (Rechnungshof 2025). The
uninsured part `L` (`LinksState::lost_capital_meur`) produces nothing until it is rebuilt, 95 % within three years
(exponential): potential output is lower by `L / K_Y` with the capital-output ratio `K_Y = 5.5` (the lost capital has the
average productivity of capital, Hallegatte and Vogt-Schilb 2019; Penn World Table 10.01 for Austria). While the GDP
series observes the year the floods are in the record and add nothing, as for world events. A season's shortage output
gap above 0.1 % of GDP adds a tenth of its excess to a scar of the potential output that fades to 5 % in two years
(Zaveri et al. 2023 for the persistence of drought effects; the size is an estimate). Missing irrigation alone never reaches
the threshold: all of it is 0.014 % of GDP (until 2026-12-27 it counted as all farming at 10 % of GDP, up to 7 %). The scar, too, starts only after
the observed GDP years: the passive replay of the record already has shortage gaps of 1 to 3 % in some seasons (the
model's own stress), and counted in the record they lowered the replayed GDP by 0.6 % on average (Austria, seed 1,
first measurement); the season's output gap of a shortage still acts there. Repeated floods or droughts within the recovery time add up. The factor on the
potential is kept as `LinksState::potential_factor`; without a GDP series the trend grows from the potential before the
losses, so a loss does not shift the trend for ever. Floods that destroy uninsured capital give the message "The floods
destroyed ... million EUR of uninsured homes, firms and roads ...". The short output gap of a flood
(`output_loss_per_damage`, disruption of the season) stays as before and is not the same loss: one is the season's
disruption, the other the missing capital until it is rebuilt.

State: `CountryState::links` (`LinksState`: savings, lost capital, scar, potential factor; saves without it start at
zero). Adapter: `weather_links::WeatherNormals` (normals and observed degree days of the record, built at the first
season), `weather_links::HeatOrder` (ordered in `Campaign::prepare`, applied once in `Game::advance_season`).

## Mandatory costs (`mandatory.rs`)

What the water fund pays every season whether or not the player builds anything. Each is its own
line of `BudgetReport`, of the Budget window and of the season report. Money in million EUR at
2020 prices; persons, volumes and stations at country scale (in a catchment package the catchment
stands for the country, `k = country people / catchment people`, Ybbs at Opponitz: k = 772). The
adapter fills the drivers (`summary::CostDrivers`, `sim/upstream-godot/src/actions/costs.rs`).
Parameters: `regions/common/rules.toml` sections `[network]`, `[grants]`, `[administration]`,
`[research_staff]`, `[outbreak_response]`, `[flood]`, `[drought_response]`; country values in
`regions/<region>/society.toml` (`area_km2`, `flood_protection_years`, `[[grant_rate]]`); flood
statistics in `regions/common/actions.toml [flood]`.

| Line | Formula per season | Size (passive player, Ybbs package) |
|---|---|---|
| Running cost of the network | `(km * 1,130 EUR / 4 + m3 billed * 0.21 EUR) / 1e6`, `km = most persons connected so far * 9.4 m / 1000`, times the oil-price factor of historic events | 45 (1950, three seasons) and 60 MEUR/yr (1951), 108 (1970), 160 (1990), 162 (2020) |
| Municipal waterworks | `works_grown * 9 EUR / 4 / 1e6` with `works_grown` = m3/day that `follow_demand` has added to the town's wells, spring catchments and river intakes since the start (country scale), times the oil-price factor. Plus the treatment of public water from rivers and reservoirs: the season's cost of the treatment trains (USD) times `[network] surface_treatment_eur_per_usd` = 0.876. The works of the start year are not charged (no growth, no cost; they were inside the network line before the split, see below) | 0 in 1950; 8 (1970), 18 (1990), 21 MEUR/yr (2020) on Opponitz; 18 MEUR/yr (2020) on the country package |
| Grants to municipalities | commitment `rate * eligible`, `eligible = (new supply connections * 1,390 + new sewer connections * 4,600 EUR + renewal share (at least 1.3 %) / 4 * network value + capacity added by the municipal works * 300 EUR per m3/day) / 1e6`, paid in equal parts over 25 years | 6 (1955), 48 (1970), 105 (1990), 79 MEUR/yr (2020) (payouts, with the works capacity); 900 to 1,420 MEUR committed and unpaid from 1970 |
| Water administration and gauges | `1.0 EUR * people / 4 + 0.3 MEUR/4 * laws in force * people / 8 M + sum stations * EUR per station type / 4` | 6.9 MEUR/yr without stations and laws; a stream gauge costs 15,000 EUR a year, and one in the Ybbs package stands for 165 in the country (2.5 MEUR/yr) |
| Research staff | sum over owned nodes of `node_meur_year / 4` (0.1 to 4 MEUR/yr per node; oral rehydration 0: health care) | 0 (the passive player owns only the start node); about 20 MEUR/yr with the whole tree |
| Outbreak response | `(waterborne cases * 60 EUR + cholera cases * 5,000 EUR) * detection / 1e6`, waterborne = diarrhoea cases of the nodes times their share of days failing the microbial check; detection 0.7 with the water-quality laboratory, 0.8 with health surveillance | below 0.5 MEUR/yr (the Ybbs supply rarely fails) |
| Flood repairs | sum over units of `fund_share * damage`, see below | 0 in most years; 8 (2002), 282 (autumn 2007, a 280-year peak), 145 MEUR (2009) in the Ybbs package; the country package pays 37 MEUR/yr on average (damage 248 MEUR/yr) |
| Drought emergency supply | `(0.1 * household m3 lost to a drought * 15 EUR + public m3 lost to it * 1 EUR) / 1e6`; drought = source dry, low-flow rule, source run out among its users | 0 (Ybbs shortages of the passive player come from full intakes, which are missing capacity, not drought) |

**Length and renewal of the networks.** Networks never shrink: the running cost and the renewal count the longest network so
far (`GrantState::supply_connected`, `sewer_connected`), because pipes stay when people leave. People who return are no new
connections. The renewal is 1.3 % of the network value a year or the need by the age of the pipes, whichever is larger
(`economy2::costs::renewal_share`, `[networks]` in `regions/<region>/economy2.toml`; `economy.md` section 5b): the need of the
mains passes 1.3 % in 2020 and reaches 1.6 % at the end of the century, that of the sewers passes it in 2061. Until
2026-12-23 the mains shrank with the people connected, and returning people were paid for again.

**Unit costs after the record.** The rates of the table are prices of 2020 and stay constant in real terms. Only the economic
model (on by default, coupling `water_costs`, `economy.md` section 5b) moves them from 2028 on: operation, offices and grants follow
wages, building prices and materials, and so do the works of the player (`work_costs`, section 5c).

**Grants and connection.** The statutory rate is a step function of the country (Austria: 5 % from
1950, Wasserbautenfoerderungsgesetz 1948; 11 % from 1959, Wasserwirtschaftsfonds); the law
`municipal_grants` changes it by -10 to +30 points. The real federal share was about 20 % (40 % with
the Laender); the game's fund collects less than the real federal water budget (levy 0.04 % of the historic GDP,
380 bn EUR in 2020; tariff at the 1950 price), so its statutory share is the balance value: with the historic
series a passive player at 10 % and 20 % (the real share) is bankrupt by 1980 (debt 1.0 bn EUR; 9.6 bn in 2020),
while 5 % and 11 % keep it near balance. The rate sets the pace of the connection
programme: the society crate keeps the lead over the calendar (`GrantState::lead_years`, advanced
by `(pace - 1) / 4` per season), and the adapter takes the connected share of the demand rows at
`year + lead` (household water moves between the network and self-supply, the household demand
stays) and the sewer share of the quality chain at `year + lead`. Faster connection brings more
people onto treated supply and sewers (health, river quality) and more tariff revenue, and costs
more grants for 25 years.

**Municipal waterworks.** The wells, spring catchments
and river intakes of the towns grow with the demand (`WaterModel::follow_demand`, `docs/modules/country.md` section 6); the
capacity added in a season (the farms' own wells excluded) is investment of the municipalities at
`[grants] works_eur_per_m3d` (300 EUR per m3/day, an estimate, `regions/common/rules.toml`), so it enters the eligible
base and the fund pays the statutory rate plus the `municipal_grants` law over 25 years, like a connection. The
operation of that capacity (staff and maintenance, `[network] works_eur_per_m3d_year` = 9 EUR per m3/day and year, 3 % of the
investment, an estimate) is its own line of the budget. The Budget window and the season report show it as the
row "Municipal waterworks", whose tooltip names the grant share. Since 2026-12-28 it also holds the treatment of river and reservoir water (0.11 USD per m3 at 10 NTU, `docs/modules/quality.md`),
so a town that mixes such water into its supply pays for it; groundwater and springs need no treatment beyond the network line. In a catchment package the capacity counts at
country scale (`k`; the operation line uses the current `k` on the capacity added so far). No double counting: the 1,600 EUR per newly connected
person that follow from the whole drinking-water investment (17.3 bn EUR) held the waterworks too. They are split by asset type
(replacement value of the Austrian supply stock from the counts and KPC unit prices of the study "Technische Herausforderungen in der
Siedlungswasserwirtschaft", data of 2011, Tabellen 12 to 17, calculated by us): production (springs, wells, treatment, buildings,
reservoirs, pumps, control) 2.27 bn EUR = 13.2 %, network (mains, house connections, hydrants) 14.98 bn EUR = 86.8 %. `[grants]
supply_eur_per_person` is now the network share, 1,390 EUR; the production share (210 EUR per person) comes through
`works_eur_per_m3d` when the works grow. For the operation the same split is applied to the per-km rate of the network line
(`[network] eur_per_km_year`, 1,300 to 1,130 EUR, staff and maintenance of the pipes only); the per-m3 rate (energy, chemicals,
metering) follows the volume and stays. Consequences: the works of the start year are no longer inside the network line (about 4 MEUR a
year, 6 % of the 1950 value of 60 MEUR, not charged any more), and the renewal base (`renewal_share_year` times the network value)
now holds the pipes only, so the renewal of the works (about 25 MEUR a year of eligible investment) is not counted.

**Floods.** Per unit and season: peak `Q` = highest simulated daily outflow of the unit's reach
(after reservoirs); annual-maximum statistics = GEV fitted by regional L-moments (Hosking and Wallis 1997) to the
annual maxima of a run of the hydrology alone over the record (`Game::simulated_annual_maxima`, up to 80 years,
with the hourly step of the small catchments; the observed gauge record transferred with `Q ~ A^0.75` as
fallback; `costs::unit_flood_statistics`). The shape `k` is pooled over the units of one size class (upstream area
up to 300 km2, 300 to 3,000 km2, larger: the mean L-skewness of the class gives `k`, Hosking, Wallis and Wood
1985), location and scale come from each unit's own first two L-moments. The pooled shape gives the flashy small
units the heavy tail that their own record cannot estimate; the earlier Gumbel fit by moments made single hourly
peaks of small units floods of 1e6 to 1e12 years. A return period above what the record supports is shown as
"a flood beyond the record (more than 300 years)" (`[flood] max_shown_return_years` in `rules.toml`, about four
times the 74-year record, Hosking and Wallis 1997, ch. 7); the damage uses the computed value, whose exposure is
constant beyond 300 years anyway. The annual maxima
ship with the package (`cache/flood_record.bin`, with the usual seasons of `docs/modules/explain.md` in
`cache/season_normals.bin` beside it, written last by the display step through `export_flood_cache`)
under a key of the library sources, the record years, the model and the path, size and modification time of every
package file, so a start reads them instead of simulating the record again (about 12 s of the 909-unit country
package). The game never writes into the package: when the shipped key does not match (another library build, an
edited package) it simulates the record once and keeps it in the user cache (`$XDG_CACHE_HOME/upstream/flood/`,
keyed by the package path; `flood_cache.rs`). The model's daily peaks at the
Ybbs gauge are about 0.6 to 0.7 of the observed ones, so thresholds from the observed record would
never be reached; the game's own record keeps peaks and return periods consistent. Protection flow
`Q_p = Q(T_base) + cover * (Q(100) - Q(T_base))` with `T_base = flood_protection_years` (Austria:
30, estimated) and `cover` = condition-weighted share of the unit's HQ100-zone people protected by
levee projects. No damage when `Q <= Q_p`. Above: depth over the protection `h = 2 m * ((Q /
Q_p)^0.6 - 1)` (Manning, wide channel), damage factor `D(h)` from the JRC depth-damage curve,
people flooded `P * E(T)` with `T` the return period of `Q` and `E` the share of people in the flood
zone of that return period (Austria: 3.0 % HQ30, 10.6 % HQ100, 15.8 % HQ300; log-linear, constant
beyond 300 years), damage `= P * E(T) * 60,000 EUR * D(h)`, fund share 15 %. `P` is the unit's
people times `1 + (k - 1) * 0.2` (a catchment flood stands for a flood in a fifth of the country;
1 for a whole-country package). A large flood shifts all groups' approval by `-4` points per
percent of annual GDP of damage (cap 12) and costs `0.3 * damage / GDP` of the season's output.
Reconnected floodplains, polders and storm-water basins (roadmap item 14) act as a lower `Q`: they lower the simulated
peak of their reach and the reaches below, without changing the damage function.
**Flood maps.** A package with `flood/exposure.csv` (the Austrian packages from 2026-12-19) has the JRC river flood
hazard maps per unit: footprint (area, depth, people, damage-equivalent area per land-use class) by return period and a
protection standard per unit (`docs/modules/flood-maps.md`). They give the flood-zone people of the levee quote and the
levee cover and the analysis measure; the damage stays with the power law above (`[flood] map_damage = false`) because
the maps did not meet the decision rule of 2026-12-19 (2013 at 0.08 times the recorded loss; `docs/validation.md`
2026-12-19-04). With `map_damage = true` the mapped units are valued on the maps.

**How prevention lowers the costs (through the simulation, not by discounts).**

| Cost | Lever | Test |
|---|---|---|
| Flood repair | levees raise `Q_p` to the HQ100 of the unit (same hydrology, lower damage) | `actions::costs::tests::flood_protection_lowers_flood_repair_with_the_same_hydrology`, `mandatory::tests::protection_and_lower_peaks_reduce_flood_damage` |
| Flood repair (flood maps, `map_damage = true`) | levees protect their share of the mapped 100-year zone up to the design flood; lower peaks shrink the footprint | `actions::flood_maps_tests::levees_keep_the_mapped_zone_dry_up_to_the_design_flood`, `mandatory::tests::levees_and_lower_peaks_reduce_the_mapped_damage` |
| Flood repair | a reservoir lowers the simulated peak of its reach | `actions::costs::tests::reservoir_lowers_peaks_and_flood_repair` |
| Flood repair | a reconnected floodplain and a polder lower the peaks of their unit; Greimpersdorf 1954-2023: repair -42 % (all floodplain reconnected), -91 % (polders), `docs/validation.md` | `actions::flood_land_tests::floodplain_and_polder_lower_peaks_and_flood_repair` |
| Flood repair | none below the protection, rising above | `mandatory::tests::no_damage_below_the_protection_and_rising_above_it`, `turn::tests::flood_damage_enters_budget_events_approval_and_output` |
| Outbreak response | treatment and disinfection lower the days failing the microbial check, the public-health law the cases; laboratory and surveillance detect earlier | `mandatory::tests::outbreak_response_scales_with_cases_and_detection_lowers_it` |
| Drought emergency supply | wells, pipelines and storage keep sources from running dry; capacity shortages are not charged | `mandatory::tests::drought_response_counts_water_lost_to_dry_sources_only` |
| Grants | the grants law: faster connection costs more | `mandatory::tests::higher_grants_speed_up_connection_and_cost_more`, `mandatory::tests::grants_follow_new_connections_and_are_paid_over_the_payout_years`, `water::tests::connection_share_moves_household_water_and_keeps_the_total` |
| Network, administration, research | tariffs and building codes lower the billed volume; fewer laws and stations cost less | `mandatory::tests::network_cost_grows_with_connections_and_volume`, `mandatory::tests::administration_grows_with_stations_and_laws`, `mandatory::tests::research_staff_is_paid_per_owned_node` |

**Balance of a passive player** (Ybbs at Opponitz, seed 1, no decisions,
`UPSTREAM_DEV_KEEP_OFFICE=1`, test `real_campaign_budget_of_a_passive_player`; full table in
`docs/validation.md`, 2026-11-24 historic GDP): reserve 89 MEUR at the end of 1957 and 197 MEUR at the end
of 1970, debt 142 MEUR in 2000, 244 MEUR after the autumn-2007 flood and a reserve of 327 MEUR at the end of
2020. Revenue rises from 79 MEUR (1951) to 316 MEUR (2020); outside flood years the mandatory costs take
55 to 105 % of it. The whole-country package (`data/export/austria`) is not balanced: see Scale and open points.

**Scale and open points.** National revenue against national costs: the network, grants,
administration base, outbreak and drought lines scale with people and volumes, so a whole-country
package (k near 1) gets the same per-person sizes; point stations count once each there
(`country area / package area` = 1) and floods use `regional_share` only through `k - 1`. In the
single-catchment package one region stands for a fifth of the country, so the size of a flood is
plausible but its frequency is that of one region: the mean flood repair of the catchment is far below the Austrian mean; the country package resolves this
(mean damage 248 MEUR a year against 240 to 285 expected by the Rechnungshof 2025/35, 2002: 3.6 bn against about 3.2 bn, docs/validation.md). The statutory grant rate, the network
cost rates and the per-station and per-node costs are balance values or estimates (see the sources
in `rules.toml`).

## Diplomacy

Neighbours: relation (-100..100), trust (0..100, decays to a rest value unless data is shared),
dependency (upstream, downstream, shared), trade share, monitoring quality, aggression, water
stress. Treaties (`min_border_flow`, `data_sharing` partial or full, `joint_dam`,
`pollution_limit`) have a threshold, tolerance, duration and utility numbers. Obligations follow
dependency: the upstream neighbour owes flow and quality, the country owes it to downstream
neighbours, shared means both.

Observation: the player's compliance panel (`TurnResult::compliance`) shows the neighbour's side
as `Unknown` unless a working station measures it where the river enters the country (a stream gauge for
the flow, a laboratory for the pollution; `BorderObs::flow_measured`, `quality_measured`) or a data-sharing treaty exists; the truth is in `hidden_violations` (for the
debrief only). Neighbours notice the player's violations with chance `monitoring_quality` per
season, always under data sharing, and then lose trust, complain, and with probability
`aggression * (1 + streak)/4 * (1 - trust/100)` sanction. Hostile neighbours with a flow treaty
may cheat in secret (flow cut by `diversion_max`, visible only through monitoring);
`SimInputs::border_flow_factor` carries the cut (also for hostile upstream neighbours without a
treaty). Actions: propose (with side payment), side payment, complaint (upheld only with
a real violation and proof), sanction, withdraw. Proposal response: utility from relation, trust,
reputation, side payment and the role (obligor cost, beneficiary gain) plus seeded noise.
Health checks at the border (`TreatyKind::HealthChecks`, treaty `health_checks`): the threshold
is the share of imported cholera cases from that neighbour that the checks catch
(`epidemic::screening`); there is nothing to violate. Neighbours with a `health_risk` have
cholera outbreaks (public news, `Event::NeighbourOutbreak`) that raise the imports.
Summits: every `interval_years` from `first_year`; the player pledges an emission cut at the open
summit (no pledge costs reputation); at the next summit the share `r` of the pledged cut `c` that was
achieved sets the reputation change (`pledge_reputation_delta`, values in `[summit]` of `rules.toml`):

`change = reputation_free_rider (1 - A(c)) + reputation_gain A(r c) - shortfall_loss A(c) (1 - r)`, `A(c) = min(c / full_cut, 1)`

`full_cut` is 33 % in five years, the pace of the 1.5 °C path (7.6 % a year, UNEP Emissions Gap Report 2019).
Until 2026-12-16 only `r` counted, so a token pledge of 2 % earned the most.

| Pledge | kept | half kept | missed |
|---|---|---|---|
| stay away | -2 | | |
| 2 % | -1.2 | -1.9 | -2.6 |
| 10 % | +2.2 | -1.4 | -5.0 |
| 33 % | +12 | 0 | -12 |

### The Diplomacy window (`actions/diplomacy.rs`, `actions/borders.rs`, `frontend/scripts/diplomacy.gd`)

The window lists every neighbour with its relation and trust, its place on the rivers, the treaties in force
with what the player can know about them, the treaties that can be proposed with the chance of a yes
(`acceptance_chance`, exact for the uniform noise of the rule) and the reasons (`proposal_motives`), side
payments, a complaint, sanctions and withdrawal with their consequences (the rules run on a copy of the state).
One order per neighbour and kind; payments are carried out first. What a treaty does in the simulation:

| Treaty | Measured with | Effect |
|---|---|---|
| Minimum border flow | season mean flow where rivers cross the border against the natural reference; a country answers only for its own use | a neighbour that keeps it does not hold water back, whatever the relations; one that cheats, or is hostile without the treaty, takes a share out of its last reach before the border (`upstream_sim::border_diversion`) |
| Pollution limit | flow-weighted nitrate and phosphorus over the limits of `[border]` | the neighbour's fields get `agreed_surplus_factor` of their nitrogen surplus and lose as much less phosphorus, and its sewage plants clean one level better |
| Data sharing, partial or full | nothing to break | the neighbour's gauges (full: laboratories too) report as stations that cost nothing; the flow outlook narrows by the neighbour's share of the country's outflow (`outlook_partial`, `outlook_full`); both sides see breaches |
| Health checks | nothing to break | screens the imported cholera cases |
| Joint dam | | not offered: no dam of the simulation is run by two countries |

Treaties about rivers are offered only where a river crosses the border of the map (a package with foreign units); on
a single catchment only the health checks remain, and the window says why. A breach of the neighbour that no station or
shared data shows is told as not known, with what would show it; the debrief reveals it after the run.

### Enforcement, removal of works, orders of the open plan

- Enforcement (`actions/enforcement.rs`): every law in force with a voluntary share below 1 has a slider in the Law
  window with the compliance, the effect at that compliance and the yearly cost. It is an order of its own beside a
  change of the law.
- Removal (`actions/removal.rs`): a work under construction can be stopped (the money spent is lost) and a finished
  one given up at no price and without a refund; its running cost ends. Reservoirs are opened and run off, wells, pipelines, plants, levees,
  floodplains and recharge works leave the basin with the next season, a power plant's weir is taken out, fish passes,
  protection works and stations end. Finished land-use changes, wetlands and sewage plants cannot be removed. A work
  that retires because it has decayed keeps its power plant, fish pass and protection as before.
- Desalination (`actions/desalination.rs`): for units with sea or brackish water in the package's `saline.csv`
  (`unit,kind`; kind `sea` or `brackish`; optional, written by no pipeline step yet); the last source a town draws on, untouched by droughts. Without the file the tool is hidden. Packages of
  Austria have none.
- Reuse of wastewater: only through injection wells (`managed-recharge.md`). Direct reuse has a source kind in the
  allocation but no project, cost or quality model, so it is not offered.
- The Projects page lists every order of the open plan (`actions/orders.rs`) with a button that takes it back; each enters
  the decision record of the debrief (`enforcement`, `removal`, `treaty` or `refused`, `payment`, `complaint`, `sanction`,
  `withdrawal`, `pledge`, `maintenance`).

### Foreign units belong to the AI neighbour

A country package may cover units abroad (river stretches that drain into the country or that its
rivers cross). The package's `owners.csv` (`unit,owner,neighbour`, from the pipeline's country
mask) names for each such unit the neighbour id of `[[neighbour]]` in `society.toml`; the game
refuses an id the configuration lacks. Foreign units are simulated, not governed
(`sim/upstream-godot/src/ownership.rs`): hydrology, demand, towns and the quality chain run, but every
player action there is refused ("unit 812 belongs to Germany: foreign units are simulated, not
governed"), the player's demand multipliers and permit scale do not act on them, and the
`SeasonSummary` (supply, served share, population and country scale, safe water, health, ecology),
the capital and rural roles, the wetland approval balance and the national reports count only the
player's units. Their units, area, people and demand are attributed to the neighbour
(`Campaign::neighbour_shares`, the supply window). Without `owners.csv` every unit is the player's.

#### Rules stop at the border, physics does not

Decision of 2026-11-24: laws, permits, quotas and every other player policy or rule act on the
player's units only; environmental and physical effects cross the border (pollution travels
downstream, climate, land-use weather effects, the river itself). Each lever below is either a
**rule** (Austria only: units abroad behave as with no law of the player in force) or a
**physical** effect (all units). The adapter passes the owner mask on every season
(`Campaign::set_season`, `prepare_landscape`).

| Lever | Kind | What happens abroad | Code |
|---|---|---|---|
| Allocation rule (proportional, sector priority, seniority) | rule | the claims of a unit abroad share its water pro rata in a group of their own (`Node::governed` false) | `water_use::allocate` |
| Prior appropriation along the river (the call) | rule | the call acts between the player's reaches only: a right abroad neither calls nor is called; a call of the player passes through a stretch abroad | `water_use::river_call` (`calling_path`) |
| Environmental flow (env_flow) | rule | not reserved at the river sources of units abroad | `allocate` (`governed_sources`) |
| Permits and the pumping quota (pumping_quota) | rule | claims abroad are not capped; the permit scale does not change their permits | `allocate`, `Campaign::set_season` |
| Tariff and building code (demand multipliers) | rule | demand abroad is that of the table (the inspector row of the building code says so) | `Campaign::set_season`; test `ownership_tests::the_building_code_cuts_household_demand_at_home_only` |
| Fertiliser limit (fertiliser_limit) | rule | the N surplus of farmland abroad is that of no law (`UnitSources::n_surplus_multiplier` 1) | `SupplyQuality::set_governed` |
| Road-salt limit (road_salt_limit) | rule | salted road length abroad unchanged | `SupplyQuality::set_governed` |
| Municipal grants (connection lead) | rule | connection and sewer share abroad follow the calendar year, not `year + lead` | `Campaign::demand_now`, `SupplyQuality` |
| Public-health law (public_health) | rule | exposure multiplier 1 abroad (`SupplySystem::foreign_measures`) | `quality::supply` |
| Care level from research (oral rehydration) | rule (the player's health system) | the base care level of the rules abroad | `prepare_landscape` |
| Cholera imports and the health-checks treaty | rule (they enter the player's country) | no imports seeded abroad; screening acts on the player's imports | `SupplySystem::introduce_cholera` |
| Projects (wells, reservoirs, plants, pipelines, treatment trains, wastewater upgrades, levees, land use, wetlands, stations) | rule (the player builds at home) | refused abroad with the owner's name | `Ownership::guard`, `Campaign::quote` |
| Water tax, budget, debt, mandatory costs, approval, score | rule | count only the player's units | `SeasonSummary`, `costs.rs` |
| Pollution carried downstream (nutrients, bacteria, salt, cholera in the river) | physical | crosses the border both ways with the river | `quality::river`, `quality::coupling` |
| Water taken upstream, released from reservoirs, held by an environmental flow | physical | reaches the units downstream, abroad or at home | `basin` routing |
| Cholera mobility between units (travel) | physical | between all units | `quality::epidemic` |
| Energy transition (emissions multiplier) | rule on the player's emissions, physical effect | the player's emissions change the global climate, which acts on every unit | `climate_game` |
| Climate (pattern scaling, weather generator), land-cover weather effects | physical | all units | `climate_game`, `landcover` |
| Border-flow factor of a neighbour (diplomacy) | the neighbour's behaviour | scales the inflow at the cut into the player's units and diverts water at the neighbour's last reach before the border; not a player rule | `Landscape::set_border_factors`, `Campaign::prepare_borders` |

The effects of a rule still reach units abroad through physics: a fertiliser law at home lowers
the nitrate the river carries into Bavaria, and an environmental flow upstream leaves more water
for the users below the border. Tests: `allocate::tests::the_law_leaves_ungoverned_nodes_as_without_a_law`,
`river_call::tests::the_law_does_not_call_an_ungoverned_user_upstream`,
`an_ungoverned_senior_downstream_does_not_call_a_governed_user`, `the_call_passes_through_a_stretch_abroad`,
`supply::tests::cholera_scenarios::measures_and_imports_skip_ungoverned_nodes`,
`sources::tests::the_n_surplus_multiplier_scales_only_the_farm_nitrogen`, and in the campaign
`ownership_tests::the_allocation_law_skips_foreign_nodes`, `the_connection_lead_skips_foreign_units`,
`landscape_tests::the_rules_of_the_quality_chain_skip_foreign_units` (each compares a unit abroad
with and without the rule and the player's unit with it).

## Cholera: introduction, declaration and fog (`epidemic.rs`)

The transmission model is in `upstream-sim` (`quality/epidemic.rs`, docs/modules/quality.md, Severe
epidemics). The society side adds: introduction (a Poisson draw of the infected persons that enter
in the next season, `SimInputs::cholera_imports`: world imports of `import_per_season` growing with
travel, plus `neighbour_import_persons` per neighbour outbreak, times one minus the health-checks
screening), the healthcare level (`care_base`, or `care_rehydration` with the node
`oral_rehydration`; set by the adapter), and the declaration with the fog of knowledge. With the
node `health_surveillance` the season's case counts are known and the epidemic is declared at
`epidemic_cases_per_100k` (`Event::EpidemicStart` with the cases); without it only deaths are seen,
one season late, declared at `notice_deaths_per_100k` (no case count in the event). It ends below
`end_cases_per_100k` (or a tenth of the notice deaths). The adapter shows cholera figures per node
only with surveillance. The diarrhoea event `Outbreak` excludes cholera deaths.

Front end: the Health window (`frontend/scripts/health.gd`, data from
`sim/upstream-godot/src/actions/health.rs`) shows the epidemic as the player knows it, the
public-health law in force, the care level, the two health research nodes and, per neighbour, its
cholera news and the health-checks treaty with a Propose button (the proposal goes into
`Decisions::diplomacy` at the end of the turn; `TreatySigned` and `TreatyRefused` of this treaty are
shown as health messages). The public-health law is in the Law window (section Public health).

## Lose conditions and score

- Day Zero: the capital's unserved share is at least 50 % and its reserve is empty. The countdown
  `reserve / (deficit per day)` is shown from 180 days (event and a "Day Zero countdown" approval
  shock on all groups).
- Epidemic: deaths (diarrhoea and cholera together, true values) of at least 20 per 100,000 per
  season in two consecutive seasons. The outbreak event fires from 1.5 per 100,000 for
  diarrhoeal deaths alone. With high-income case fatality only a failure of the supply with
  cholera in it reaches the loss condition (docs/modules/quality.md, Severe epidemics).
- Unrest: national approval below 15 for six consecutive seasons.
- A lost election ends no run (since 2026-12-16; opposition, see above).
- Completed: the last season of the campaign or scenario (`modes.md`); the sandbox and free play know no loss.
- Score: safe-water share, ecology index, debt over GDP and standing, mean over the seasons (`modes.md`).

## Sources and status

| Value | Source | Status |
|---|---|---|
| Election interval 4 years until 2007, 5 from 2008 | B-VG art. 27; vienna.at and oesterreich.gv.at pages from a search; the primary RIS text was not opened | verified from search results |
| Water investment about 1.15 to 1.2 billion EUR per year (2023 to 2025), federal grants 168 million EUR approved in 2025, 897.9 million EUR mobilised in water supply and sanitation | bmluk.gv.at (press releases and "Wasserwirtschaft in Oesterreich 2025") via search summaries | verified from search summaries; sets the order of magnitude of the water levy default (0.04 % of GDP) |
| Residential price elasticity | Espey, Espey and Shaw 1997 mean -0.51 (as quoted by Marzano et al. 2018); Dalhuisen et al. 2003 (Land Economics 79(2), 292-308) is the meta-analysis but its pooled mean could not be retrieved | partly verified; household -0.4 and range -0.75 to -0.05 are estimates; the earlier unsourced recollection of "-0.41 (Dalhuisen)" is NOT used |
| Desalination capex 1,000 to 2,500 USD per m3/day, Caldera and Breyer 2017 learning curve (1,580 USD per m3/day projected for 2030) | search summary of the paper's record plus a secondary blog for the range | derived, secondary |
| Wastewater plant 1,450 to 1,850 USD per m3/day (conventional activated sludge) | vendor page waterandwastewater.com 2024, converted by the author (1 MGD = 3,785 m3/day) | estimated, not peer reviewed |
| Drinking-water treatment, reservoir, well, pipeline, monitoring cost | none found | estimated |
| Austria 1950 GDP (45,000 million EUR2020), population 6.9 million, group sizes, sector shares, tariff 0.45 EUR/m3 | order-of-magnitude recollection, no primary source read | estimated |
| Mains 81,240 km (2025), sewers 94,400 km, 93 to 94 % on the public supply, 96 % on sewers | BMLUK Anlagenbestand page; OeWAV Branchenbild Abwasser 2024; OeVGW Benchmarking 2025 | verified (read) |
| Investment in supply and sewerage 1959 to 2025: 71.2 bn EUR (17.3 supply, 53.9 wastewater), constant prices | BMLUK Anlagenbestand page | verified (read); per-person split and renewal rate derived |
| Federal commitment ceiling above 200 MEUR/yr until 2009, 80 in 2019, 100 from 2024; grants paid over about 28 years | OeWAV Branchenbild 2024, BMLUK (read); KPC 2017/18 (search summary) | verified / search summary |
| People in flood zones 270,996 (HQ30), 957,258 (HQ100), 1,419,473 (HQ300); HQ100 design basis; Katastrophenfonds rules | Rechnungshof 2025/35 (read) | verified |
| Flood 2013: 866 MEUR direct damage, more than 134 MEUR federal water-engineering works | Austrian EU Solidarity Fund application, bmi.gv.at (read) | verified |
| Depth-damage curve, maximum damage 750 EUR/m2 | Huizinga, de Moel, Szewczyk 2017, JRC105688 (read; European curve only as a figure, African table used) | derived |
| Flood protection about 230 MEUR/yr federal, 16,000 people protected a year | BMLUK press release 2024 (read) | derived (cost per protected person) |
| Network cost per km and m3, statutory grant rate, station and node running costs, outbreak and tanker costs | none found | estimated (balance values) |
| Neighbour dependency (upstream, downstream, shared) | river geography from general knowledge | estimated; numbers (relation, trust, trade share) are game design |
| Tennant fractions (10 % minimum, 30 % good) used as the env_flow range | Tennant 1975/1976 via docs/modules/water-use.md | verified there |
| All group weights, stances, thresholds, probabilities | game design | estimated |
| Household water use 138 L per person and day, outdoor use about 10 (row houses) to 20 L (detached houses), annual means at most 3 L apart, no correlation with climate indices | Neunteufel, Dafanek, Grunert, Stelzl and Fuchs-Hanusch 2024, Wasserverbrauch in österreichischen Haushalten, BMLRW and ÖVGW (read, sections 3.3.2, 4.1.1) | verified; bounds the heat response, whose values 0 / 1 / 2 / 1 % per K are estimates |
| Restriction cut 23 % (0.261 log points) and 65 % of it persisting over three years | Nemati, Tran and Schwabe 2023, Water Resources Research 59(4), e2022WR032169 (read, Table 1 column 4) | verified for one Californian utility; full-restriction threshold and time constants estimated |
| Heating share 0.08 and cooling share 0.001 of the electricity consumption | derived from Töglhofer et al. 2012, EL.ADAPT, 12. Symposium Energieinnovation, TU Graz (read: -7 to -14 % heating and +37 to +144 % cooling electricity, net -0.5 to -1.2 % for +1.4 to +2.5 K); degree days after Eurostat nrg_chdd | derived |
| Domestic price flexibility 0.2 | Feng et al. 2014, EuroChoices 13(3) (abstract: EU wheat price follows French and German yields); EU wheat -9 % and Matif +17 % in 2018 (press summaries, not read) | estimated |
| Uninsured share of flood damage 95 %, capital-output ratio 5.5, output loss = asset loss times Y/K, only uninsured losses cost output | Rechnungshof press release 10 October 2025 (read); Penn World Table 10.01 (computed); Hallegatte and Vogt-Schilb 2019 (read as WPS 7885, eq. 5); von Peter, von Dahlen and Saxena 2012, BIS WP 394 (read) | verified / derived; reconstruction in three years estimated |
| Persistence of drought output losses about two years | Zaveri, Damania and Engle 2023, World Bank working paper Droughts and Deficits (read) | verified for the time; the size of the scar is estimated |

Before release these need primary sources: BML/BMLUK cost data for Austrian plants, a dam cost
database (for example ICOLD or national data), Statistik Austria series for GDP, population and
sector shares, and the elasticity papers.

## How the adapter calls it, per season

1. Start: `Config::load(regions/common, regions/<region>)`, `CountryState::new(&cfg, seed)`,
   `policy::sim_inputs(&cfg, &state)` for season 0.
2. Before simulating a season apply `SimInputs`: `law` to `WaterSystem::law`; multiply every
   `NodeDemand::demand_m3d` by `demand_multiplier[sector as usize]`; scale `permit_m3d` by
   `permit_scale`; scale the nitrogen surplus and road-salt loads by the two multipliers; scale
   the flow entering from each neighbour by `border_flow_factor`; set reservoir, well, treatment,
   wastewater, pipeline and desalination capacities from `capacity` (condition included).
3. Before the first day of the season, once its weather exists, the game multiplies the household claims by the heat
   factor the campaign ordered (`weather_links::HeatOrder`). Simulate the season. For each day pass `BasinDay::allocation` to
   `SummaryBuilder::add_allocation(&alloc, &roles, 1.0)`, and the health `Outcome` of each exposure
   group to `add_health`. Finish with `finish(served_share, capital_reserve_m3, ecology_index,
   emissions_index, borders)`. The adapter derives `ecology_index` (share of reach-days with flow
   at or above the environmental flow), the capital's reserve, the `BorderObs` per neighbour (flows
   from the border reaches, a pollution index in the unit of the treaty limit) and the emissions
   index from the climate layer.
4. Show the player the previous `TurnResult` (events, `why`, `compliance`, budget), collect
   `Decisions`, then `resolve_turn(&cfg, &state, &summary, &decisions)`. Keep `result.state`, use
   `result.sim_inputs` for the next season, and stop when `state.status` is `Lost`.
5. Seed fixes every random draw (elections, treaty responses, detection, AI); replays with the
   same decisions reproduce the run.

## Needs from `upstream-sim` (not changed here)

- `BasinDay::allocation` is only `Some` when a water system exists; the capital's reserve (reservoir
  plus usable groundwater) needs an accessor on `WaterSystem` or the lakes module.
- Node-to-role mapping (capital, rural) is region data; a `role` or `name` field on `Node` would
  avoid keeping a side table.
- Scaling inputs (`permit_scale`, fertiliser and salt multipliers, border flow factors) need hooks
  where the loads and border inflows are built (`quality::loads`, `Basin::step` external inflow).
- A pollution index at border reaches (from `ReachConcentration`) in a documented unit.
- Treatment capacity and removal as a function of the treatment-plant projects (`quality::treatment`).

## Open design questions

1. Season length and calendar: `season_of_year` is 0 to 3; which calendar season is index 0?
2. Should group sizes also respond to migration and urbanisation inside the game rather than by a
   fixed table by year?
3. ~~Is the national water fund the right scope for the budget, or should the player manage the whole
   state budget with water as one item (then Austria's revenue is far larger and debt matters more)?~~
   Resolved 2026-12-21: the budget remains the national water fund's (section "Economy and budget", "Budget
   scope"); a whole-state budget would dwarf the water decisions and break the debt-over-GDP calibration.
4. Elections stay a draw on the mean approval. Camps and coalitions (2026-12-16) give the result a shape, but the groups
   decide which laws pass only through the camps' support.
5. Sanctions are modelled as GDP hits only; trade in water-intensive goods (virtual water) is
   left to a later module.
6. Treaty obligations are symmetric by dependency; real treaties (Danube, Rhine, Mur) have
   asymmetric clauses that need country data.
7. How much of the neighbour AI should be visible (intentions) versus only outcomes?
