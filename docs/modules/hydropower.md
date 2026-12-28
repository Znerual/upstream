# Hydropower and the energy system (roadmap item 15)

Code: `sim/upstream-sim/src/hydropower.rs` (plants, residual flow, storage operation, peaking, pumped storage),
`sim/upstream-cli/src/hydropower_cmd.rs` (snapping, the country validation run), `sim/upstream-game/src/energy.rs`
(electricity mix, emissions, prices, budget lines), `sim/upstream-godot/src/hydro.rs` (the plants in the season loop),
`hydro_views.rs` (Hydropower map view), `energy_api.rs` (`UpstreamActions.energy_status`), `frontend/scripts/energy.gd`
(plant symbols, Energy window, season-report briefs). Data: `regions/common/hydropower.toml`, `regions/common/energy.toml`,
`regions/austria/hydropower.csv`, `hydropower_defaults.toml`, `hydropower_national.csv`, `energy_history.csv`; pipeline
`pipeline/hydropower_candidates.py`, `econtrol_national.py`, `statistik_electricity.py`, `energy_history.py`.
States and borders in the Energy window: `docs/modules/power.md`, section 7.
Validation: `docs/validation/2026-11-24-16-hydropower-national-generation-1950-2023-against-e-control.md`.

Units: m3/s, m, MW, MWh and GWh, Mt CO2, EUR at 2020 prices, days and seasons.

## 1. Plants

A plant sits on one unit and reads the unit's simulated daily outflow, scaled by `inflow_share` (upstream area at the
plant over the area at the unit outlet; a plant on a tributary near its mouth inside a larger unit reads the
tributary's unit, scaled up by the area between). Plants do not change the routed flow: run-of-river and diversion
plants return the water within the unit. A storage plant either turbines the outflow of a reservoir of the water-body
table (`waterbody = 1`, `intake_unit` the reservoir's unit: the reservoir's own operating rule of the water-body table
decides the release, nothing here changes it) or keeps its own store (below).

**Schemes** (`upstream-cli hydropower --schemes`, `regions/austria/hydropower_schemes.csv`, validation entry
2026-11-25-15): the plants of the large storage schemes (Kaprun, Malta, Sellrain-Silz, Kaunertal, Zillertal, Obere Ill,
Achensee) are linked by their published layout, from the operators' pages: the reservoir of the water-body table they draw
from, or an intake point with the published usable volume as the plant's own store; and their water, either a published
catchment with the collectors (the plant takes that share of the intake unit's simulated outflow, `Plant::catchment_km2`;
tunnel catchments into the unit count in its area), or the published natural generation (the reported generation less
the pumped part) as full-load hours, not capped at the intake unit's outflow, or none for pump-turbines whose scheme's
water another plant turbines. Every plant is resolved with the mean flow of its own operating years.

**Linking** of the other plants (`upstream-cli hydropower --waterbodies`, `[link]` of `hydropower.toml`): the reservoir the national table
names (`reservoir` column: a water-body id or `none`), else the largest seasonal reservoir (purposes hydropower or
unknown, at least 5 Mm3, not held full all year as a run-of-river pond) on the plant's unit or at most three reaches
upstream. A linked plant takes the volume of its full-load hours from that unit's regulated outflow (a 10 km unit holds
more than the reservoir's own catchment, the tunnels are not resolved). A pumped-storage plant beside a larger plant on
the same reservoir gets no natural inflow (parallel pump-turbines work the same water). A game package without the
reservoir gives the plant its own store back (`hydro.rs`).

| Quantity | Relation | Source |
|---|---|---|
| Power | `P = rho g Q_t H eta`, capped at the installed capacity; energy `24 P` MWh a day | textbook (Giesecke, Heimerl and Mosonyi 2014; ESHA 2004); test: 1 m3/s over 100 m is 981 kW |
| Turbine flow | `Q_t = min(Q_d, Q - Q_r)` when `Q - Q_r >= m Q_d`, else 0; the rest spills | `m` = 0.15 (minimum part load, estimate) |
| Residual flow | `Q_r = min(Q, Q_b + s max(0, Q - Q_b))`, `Q_b = max(f_mean MQ, f_low MJNQ_T)` at diversions only | form of QZV Oekologie OG 2010 section 13 (2) (RIS, read) |
| Net head | `H = H_d - d_d ((Q/Q_d)^0.4 - 1)` above the design flow, `d_d = 0.27 Q_d^0.4` | at-a-station depth exponent 0.40, Leopold and Maddock 1953; coefficient an estimate |
| Design values | head and capacity give `Q_d = P / (rho g H eta)`; without either, `Q_d = 1.4 MQ` and `H` from the capacity | design factor: an estimate (Austrian practice of the flow exceeded on 80 to 100 days; no source found) |
| Mean flow of a unit (sizing) | mean outflow of the unit in the game's own run over the record, seasons of `[normal]` (1961-1990; `explain/normals.rs`, `Normals::mean_outflow_m3s`) | it sizes the plants: design flows and heads derived from a mean flow, residual and low flows, and the share of a unit's outflow that stands for a volume of full-load hours. Until 2026-12-23 the game used the outlet record scaled by area, which made the hydropower of a played campaign 15 % too high (validation entry 2026-12-23-01) |
| Own store | `lakes::Reservoir` with the hydropower rule curve of `hydropower.toml`, base release the mean inflow, hedged below the curve | the store's balance closes exactly (test) |
| Store inflow | `Q = P T / (8760 rho g H eta)` with full-load hours `T` (1,800 h storage, 600 h pumped storage), with the flow pattern of the unit | the powerhouse lies in the valley, the water comes through tunnels: the network does not resolve the catchment |
| Own store moving water (opt-in) | `[store] move_water = true` turns the own stores of the plants on a unit into one synthetic reservoir of the basin at the unit outlet (`Fleet::take_own_stores`), with the plant stores' capacities and current water, the hydropower rule curve and the sum of the plant inflow shares; the plants then turbine the regulated unit outflow | tested in validation entry 2026-12-21-10: neutral/slightly positive on rivers (half 0 0.34 to 0.33), groundwater unchanged; default off |
| Peaking | the daily turbine volume runs at `Q_d` in 6 peak hours, the rest as base flow; ratio `(Q_o + Q_p)/(Q_o + Q_b)` below the plant; a limit `r` gives `Q_p = (24 Q_m + (24-h) Q_o (1 - 1/r)) / (h + (24-h)/r)` with the same daily volume | ratio indicator after Meile et al. 2011 and Greimel et al. 2016 (not opened); thresholds 1:3 (good status, QZV section 13 (3), read) and 1:5 (search summary); 6 peak hours an assumption |
| Pumped storage | energy store with charge and discharge power and efficiencies 0.87 and 0.90 | round trip 0.70 to 0.87 in the literature (search summary) |

The peaking ratio is a **daily stress index built from the turbine volume**, not a simulated hourly hydrograph.

Small hydropower (about 4,100 plants below 10 MW, about 7 TWh in 2024, Kleinwasserkraft Oesterreich, search summary) is
an aggregate (`[small_hydro]` of the region layer) times the simulated capacity factor of the listed run-of-river
plants below 30 MW against its seasonal mean; its path before 2024 is an estimate.

## 2. Data

`pipeline/hydropower_candidates.py` merges the JRC Hydro-power plants database (CC BY 4.0: position, type, capacity,
pumping, reservoir volume and MWh, mean generation), commissioning years from the WRI Global Power Plant Database v1.3.0
(CC BY 4.0, through the JRC link) and OPSD conventional power plants 2020-10-01 (CC BY 4.0, by name), and the national
fact table `regions/austria/hydropower.csv` (95 large plants with kind, diversion, year, head, capacity, border share and
the operator page read for each; values found only in Wikipedia were removed: share-alike). It drops the duplicates and
placeholder positions of the JRC table. `upstream-cli hydropower` snaps the plants (run-of-river plants with a head on
the cell within 7 km whose upstream area carries their design flow at 0.02 m3/s per km2, within a factor 3; the others
on the largest river within 1 km) and writes `plants.csv`. Austria: 169 plants, 12.97 GW, 12.2 GW with a year; 13 plants
(0.75 GW) have no year and run from the start. OSM and Wikipedia were used for nothing that is shipped.

The country run (`upstream-cli country run --hydropower`, with `--waterbodies` the reservoirs of round 5) writes the national annual and seasonal generation, the
comparison with E-Control and `plants_resolved.csv` (the plant table with the design values of the run), which the
country game package takes; `regions/austria/hydropower_national.csv` is its seasonal series.

## 3. The plants in the game (`hydro.rs`)

Every season two fleets run on the same daily flows: the game's (the package's plants, the player's plants, the laws in
force) and the reference (the package's plants without the laws). National hydropower = the package's plants (with the
Austrian share of the border plants) + small hydropower and, in a catchment package that stands for the country, the
rest of the country from the national series less the package's own plants (after the record the mean of its last 20
years for the season). The residual-flow law cuts the rest by the share the strict law cost in the validation run
(7.4 % on the calibrated model with its reservoirs). The difference of the fleets gives the generation the laws cost, the peak energy the limit moved and the output
of the player's plants. Diversion reaches enter the ecology index of the season (a day counts as good with at least a
tenth of the mean flow left).

Laws (`policies.toml`, section Energy and hydropower of the Law window):

| Law | Level | Effect |
|---|---|---|
| `residual_flow` | 0 to 1 | blend from no residual flow to the strict rule (MJNQ_T plus 20 % of the flow above it; RestStrom S6) |
| `peaking_limit` | 0 to 1 | ratio limit falling geometrically from 1:20 (none, of the order of the 1:30 on the Inn, NGP 2021) to 1:3 |
| `carbon_price` | 0 to 200 EUR/t | fuels switch, thermal generation moves abroad, the rest of the economy cuts its emissions |
| `renewables` | 0 to 1 | wind and solar added each year (2 TWh at full pace); the fund pays half the market premium |

Build tools: Hydropower (a new run-of-river diversion, 5 to 400 MW; the river needs 5 m3/s and the head at 1.4 MQ may not
exceed 200 m; at most three plants a unit), Upgrade (up to half the capacity of the largest plant of the unit) and Pumped
storage (50 to 1,000 MW in units above 900 m). Costs in `projects.toml` (IRENA 2021 installed costs, the
Gemeinschaftskraftwerk Inn, estimates). Plants built stand for a standing approval shift per 100 MW: industry and energy
producers +1.5, environmental groups -3, rural communities and anglers -1.5 (estimates).

## 4. Energy system (`energy.rs`)

The record (`energy_history.csv`, Statistik Austria energy balances 1970-2023, CC BY 4.0) gives per year the
consumption, wind and solar, biomass and waste, the fossil generation by fuel and the net imports. Per season (shares of
`energy.toml`):

- baseline residual `R_b = d_s D - H_ref - w_s W - B/4`, thermal `T_b = theta R_b` with `theta = T / (D - H - W - B)` of
  the record year (so the baseline reproduces the recorded thermal generation when the simulated hydropower equals the
  recorded one; test), net imports the rest; before 1970 the consumption scales with the GDP (elasticity 1.4) and the
  residual is all thermal;
- the player's levers change the supply by `dS = (H - H_ref) + wind and solar of the programme`; thermal takes half of it
  (`thermal_share_of_change`, estimate), imports the rest; peak energy moved by the limit is replaced by gas peak plants
  (0.55 t/MWh), the player's pumped storage replaces peak plants (1,200 full-load hours, round trip 0.78);
- a carbon price `c`: coal and lignite shares times `exp(-c/60)`, oil times `exp(-c/80)`, up to 30 % of the thermal
  generation moves to imports (`1 - exp(-c/100)`), the emissions outside the power sector fall by up to 50 %
  (`1 - exp(-c/150)`); all game design;
- emissions with direct factors (IPCC AR5 WG3 Annex III: coal 0.76, gas combined cycle 0.37 t/MWh; IPCC 2006 fuel factors
  at 36 %: lignite 1.01, oil 0.77); imports count abroad;
- price index `1 + EF c / 60 EUR/MWh`;
- weather (`[weather]` of `energy.toml`, since 2026-12-19): the season's consumption changes by
  `D (h dHDD / HDD_n + c dCDD / CDD_n)` (degree-day method) with the heating share `h = 0.08` and the cooling share
  `c = 0.001` of the annual consumption `D`. Degree days after Eurostat (`nrg_chdd`): `18 - T` on days with a mean
  temperature `T` at most 15 °C, `T - 21` on days of at least 24 °C, per unit and day, weighted by the household demand of
  the units (`sim/upstream-godot/src/weather_links.rs`). `dHDD`, `dCDD` are the season's degree days against the weather the
  consumption belongs to: the observed degree days of the same days while the season lies in the weather record (so the
  record years keep the recorded consumption; only the sandbox warming or the collapse of the Atlantic circulation move
  them), the normal 1991-2020 after it; `HDD_n`, `CDD_n` are the normal annual sums. The shares are derived from Töglhofer,
  Habsburg-Lothringen, Prettenthaler, Rogler and Themessl 2012 (EL.ADAPT, 12. Symposium Energieinnovation, TU Graz, read):
  for 2011-2050 against 1961-1990 (+1.4 to +2.5 K) the temperature-driven heating electricity of Austria falls by 7 to
  14 %, the cooling electricity rises by 37 to 144 %, the net change is -0.5 to -1.2 % of the consumption and the fall of
  heating is 4 to 20 times the rise of cooling. At the middle of the ranges the heating part is about 0.97 % of the
  consumption over a change of 10.5 %, a heating-sensitive share of 0.09, times about 0.85 for the response of heating
  electricity to the degree days (their change for that warming is about 9 to 16 %): 0.08. Cooling: 0.12 % of the
  consumption over a change of about 90 %, times about 0.6: 0.001. A winter with a tenth more heating degree days than
  normal raises the year's consumption by 0.8 %; Wenz, Levermann and Auffhammer 2017 (PNAS 114(38), read) also find
  Austria close to neutral under warming. After the record the electricity of the heat pumps added since then
  joins the part that follows the heating degree days (`[weather.heat_pumps]`, since 2026-12-28): a Bass diffusion fitted on the Austrian
  sales, tested five years ahead from 2009, 2014 and 2019 (errors of the stock -13, +8, -15 %;
  `docs/research/food-spikes-heat-pumps.md`), times 5 MWh each (estimate): 1.5 TWh in 2030, 4.9 TWh from 2050. It moves the season's
  consumption by its amount times `dHDD / HDD_n` and does not raise the total, whose growth (`demand_growth`) holds it already.
  Campaigns saved before keep the old response (`EnergyState::heat_pumps`). The hourly balance keeps its load shape.
  Cooling takes `D / 365.25 (0.00998 + 0.0000271 C) dCDD` instead of `cooling_share` (`[weather.cooling_growth]`, since 2026-12-28), with `C` the mean yearly
  cooling degree days of the last ten years (at most 529), both `C` and `dCDD` over the units of the country alone (the old response weights the units abroad too): in a warmer country more people own devices. Today that is the old response (`C` = 51), at `C` = 200 it is
  1.4 times as large. Fitted on the monthly consumption of 20 countries to 2020, tested once on 2021 to 2026 and on Austria's daily load
  (`docs/research/water-demand-round-2.md`, part C); the unseen responses are 1.36 times the law in the mean, so the law is rather low. The rule acts on the anomaly
  of a season only. Campaigns saved before keep `cooling_share` (`EnergyState::cooling_growth`).

Climate: the country's path `bau` (PRIMAP-hist) holds the baseline power sector, so the emissions the climate layer gets
are `bau + (P - P_b) - e(c) (bau - P_b)` over the last four seasons (`EnergyEmissions::multiplier`). This replaces the
energy-transition multiplier; the Paris event of 2015 now eases the carbon-price law.

Interest groups (drivers of `groups.toml`): electricity price (households -40, industry -60, farmers -10, water utilities
-15 points per unit of the index above 1), river stress below the plants (environmental groups -40, rural communities and
anglers -25), hydropower lost to the laws (industry and energy producers -80), import share (industry -20); plus the
stances of the four laws. Budget: the fund keeps half the sales of the plants the player built (wholesale price less 10
EUR/MWh), pays half the premium of the programme, and the electricity part of the network running cost (30 % of the
per-m3 rate) follows the price index.

### Hourly balance (opt-in)

`enabled = true` in `regions/<region>/power_balance.toml` replaces the thermal generation, the exchange, the emissions and the price of the
season's mix by an hourly balance. It is off in every region. It needs `energy/` in the package (`units-energy.csv`, `capacity.csv`,
`wind-shape.bin`, `wind-shape.json`): `build_country.py CONFIG --steps energy --energy osm-boku-eurostat` makes the tables and puts them
into the package (`--out DIR` for another one), with their hashes in the manifest, and ships the flood record again, because its
key covers every package file. A package without `energy/` keeps the seasonal balance and stays byte-identical. Catchments hold only a
part of the national capacity and have no hourly balance.

- **Generation**: wind and solar by hour from the daily weather of every unit (`upstream_sim::power`); run of river and the release of the
  storage plants by day from the simulated flows, with the plants and laws of the player and without.
- **Load**: the season's consumption less 2.1 % losses of pumped storage, by hour from season, day type and temperature.
- **Dispatch** (`upstream_game::power_balance`): reservoirs, pumped storage, thermal plants in merit order, imports at a rising price;
  unserved load only beyond the import capacity.
- **Levers** (`power_balance/season.rs`): the season is balanced with the player's levers and without. The renewables programme scales wind
  and solar, the carbon price counts where it exceeds that of the market, the peaking limit moves its peak energy into a flat
  part, the player's pumped storage adds power and energy. The price index is the ratio of the two mean prices. The outage model computes the first of
  the two ahead of the turn and hands it over (`power.md`, section 0).
- **One node**: the country has no lines. A grid of nine regions was tested against the redispatch record and not built (`power.md`, section 5).
- **Demand input**: `SeasonDrivers::demand_gwh`, one figure per season, which `season_input` turns into the hourly load
  (`power_balance/profile.rs::hourly_load`). A model of the demand by sector replaces this figure in `energy.rs::hourly_mix`.
- **Prices**: constants of 2015 to 2019. `prices_by_year = true` takes fuel and neighbour prices of the year from
  `regions/<region>/energy_prices.csv` (`pipeline/energy_prices.py`: World Bank, Eurostat, Ember) and the carbon price from
  `[market_carbon_price_by_year]`; the plant cost is operation plus fuel price over efficiency. Off, because the yearly thermal
  generation then follows the record less well (entry 2026-12-23-05).
- **Years** before the first thermal capacity of the table (2015) keep the seasonal balance; so do seasons whose series are damaged. After
  the last year of `capacity.csv` and of the thermal table the capacities stay; consumption still grows by 1.2 % a year
  (`energy.toml`). The weather is that of the generator, the wind takes the hours of the most similar record day.

### Wind and solar parks of the player

With the hourly balance on, the player builds wind and solar parks (`Action::PowerPark`, `actions/parks.rs`, projects `wind_park` and
`solar_park`), from the first year of the balance (2015).

- **Site**: a unit of the country below 2,000 m with room on its open land (crop and grass): 5 MW/km2 on 25 % of it for wind, 170 MW/km2 on
  3 % for solar, less the present fleet of the unit and the parks ordered there (`regions/common/power_parks.toml`). Protected
  areas are not in the package and do not count.
- **Expected generation**: the full-load hours of the unit over the last ten years of the wind record, computed when the game loads; the
  order shows them before the player pays. They come from the 0.1 degree reanalysis: a ridge or a sheltered basin inside a unit does not show.
- **Generation**: the power curve and the hours of the country's fleet in the weather of the unit (`PowerModel::supply_with_sites`),
  times the condition of the plant. It enters the balance with the player's levers only, so it lowers the price index, the
  thermal generation, the imports and the emissions against the reference. The neighbours' price does not react.
- **Money**: cost, build time and life in `projects.toml` (Fraunhofer ISE 2024). Sales on the terms of hydropower, at the mean price of the hours
  the parks run (`park_price_ratio`); the fund keeps half.
- No group reacts to a park yet, and a park changes neither the land cover nor the water.

Validation: entries 2026-12-22-07 and 2026-12-23-05. Both were measured with the storage inflow corrected in a copy of the package; the
correction now lives in the sizing of the plants (entry 2026-12-23-01), and no table or code of the balance corrects it a second time.
The balance was not measured again with that sizing.

## 5. Map and windows

Hydropower view (`hydro_views.rs`, one level, region data): units with a plant washed by the state of the river at the
plant in the last season (run of river, storage, residual flow below a tenth of the mean flow on a fifth of the days,
peaking above 1:5 on a fifth of the days, not yet running); ink plant symbols sized by the square root of the capacity
at the lowest cell of the unit, a paper ring for storage plants, the caution colour for a stressed river, the twelve
largest lettered by hand (`energy.gd`); inspector rows per plant. Energy window: the mix of the last season, emissions,
price, the hydropower parts and two shared charts (electricity by source in GWh per season, power-plant emissions in Mt
CO2 per season); the player's parks have rows of their own and classes and symbols in the view. The season report names energy only when the player moved it (carbon price, hydropower laws, own
plants, the programme).

## 6. Tests

`hydropower.rs`: power against the reference value, water balance of run-of-river plants and stores, residual flow kept,
tailwater head loss, design values from the mean flow, peaking volume and limit, energy store with losses, table round
trip, defaults. `energy.rs`: the record year balances and reproduces the recorded thermal generation, levers, carbon
price, programme, peak plants and pumped storage, a turn with group reactions, sales for the fund. `hydro.rs`: laws cost
generation and ease the rivers, a new plant, law levels. `hydro_views.rs`: classes. `actions/tests.rs`
`real_campaign_energy_mix_and_levers` (ignored, needs a package): the mix balances, the history runs forward, a carbon
price and the residual-flow law move the emissions and the output.

## 7. Open points

- Validated on the calibrated country set with its reservoirs and the scheme table (1951-2023 bias -2.3 %, RMSE 1,733 GWh,
  r 0.90; entry 2026-11-25-15; by rule -3.6 %). The plants driven by published generation reproduce it by construction;
  those driven by published catchments get 0.83 to 0.89 of the published volumes. Missing: design flows, collector
  capacities and catchments of the Verbund schemes, the natural share of Rodund, Limberg III and Kuehtai 2.
- Storage plants: inflow from published full-load hours, not from resolved catchments; heads of the smaller storage plants
  are a default; the own store shifts energy, not water by default (the routed flow is unchanged). The opt-in
  `[store] move_water` (default false, validation entry 2026-12-21-10) moves the own stores into synthetic reservoirs
  of the basin; it changes the routed flow on 182 units of the Austria package but was not adopted and has not been
  recalibrated.
- Plant positions and the snapping of plants without a head; 13 plants without a year.
- Peak hours, design factor, tailwater coefficient, the carbon-price responses, the programme and all group weights are
  estimates; the 1950s mix rests on a GDP elasticity derived from E-Control (offline only).
- The plants are sized against the simulated mean flows of the units; the other uses of a unit's mean flow in the
  game (reservoir sizing, ecology, hazards) still take the outlet record scaled by area.
- The pumped-storage plants generate only from their natural inflow; their reported generation includes the pumped part.
- The country game package of the 1,216 units has no water bodies yet; its linked plants run with their own stores
  until it is re-exported with them.
