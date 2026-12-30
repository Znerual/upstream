# Economic model: products, states and firms

Status (2026-12-25): **on by default** (decision of the project owner, 2026-12-25; `enabled = true` in `regions/austria/economy2.toml`) in every new run
on a package that has the tables. With the model off no output and no saved state of the game changes. Games that run the model have a window for it (section 8a).

The model replaces the smooth GDP path after the record by a simulated economy: confidence and demand move with the euro area, demand runs
through 64 products in nine states, floods and shortages stop deliveries, and firms fail and are founded. Research and prototype:
`docs/research/economy-model.md`, data: `docs/research/economy-data.md`.

**What it is not.** In the backtest the model does not beat an autoregression of first order, and after 2022 the assumption of no growth beats
both (section 7). A path of a campaign is one of many plausible ones, drawn from the seed of the campaign. It is not a forecast. What happens to a named firm after
the record is simulated and says nothing about the real firm.

Code: `sim/upstream-game/src/economy2/` (`mod.rs` season and couplings, `cycle.rs`, `estimate.rs`, `split.rs`, `shock.rs`, `firms.rs`, `rules.rs`,
`tables.rs`, `trade.rs`, `foreign.rs`, `chains.rs`, `chain_view.rs`), `upstream-cli economy build`, `sim/upstream-godot/src/economy2_api.rs`, `pipeline/economy_tables.py`, `economy_firms.py` and `chains_tables.py`. Tests:
`economy2/tests.rs`, `pipeline/tests/test_economy_tables.py`. Checks: `examples/economy2_check.rs`, `economy2_trade.rs`, `economy2_foreign.rs`, `economy2_chains.rs`.

## 1. When it runs

A new run has the model when all three hold:

1. **Region**: `enabled = true` in `regions/<region>/economy2.toml`. This is the one place of the default.
2. **Player**: the switch "Economic model" of the page New game (campaign, scenario and sandbox), on by default (`RunSetup::economy`). `UPSTREAM_ECONOMY=off` switches it off in automated runs.
3. **Package**: it has the folder `economy/`. Without it the model stays off; the page New game and a notice on the map say so (`economy2::Missing`). Tables that cannot be read
   do the same in a new run, with the error in the log. The packages of the small catchments have no tables.

**What the default turns on**: all eleven couplings of section 8, that is GDP, losses in the supply chains, firms, industrial water, electricity, the levy, the costs of the water fund and of the
player's works, prices, migration and employment, with the trend of the Ageing Report and crises. This is the configuration "economy" of the campaigns of the validation entries 2026-12-23-19 and 2026-12-25-01, with the irrigated farming of entry
2026-12-25-20. `electricity` changes nothing without the hourly balance. Since entry 2026-12-26-22 (evidence: 2026-12-25-09) the default also holds the firm network (`firm_network = true`: `chains.enabled`, `chains.share_by_link`, `chains.slow_links`, `chains.capacity_bound`) and the two tables of the solver,
`shocks.critical_by_rating` and `shocks.stock_by_materials`. **Off** stay the hourly balance, outages, the share market, the news, `foreign.events` and `shocks.stock_by_product` (test `the_default_is_the_measured_configuration`).

**Saves** keep what they were made with: section 8, "Save".

**Tables of a package**:

1. Raw data: `pipeline/economy_download.py` (folders `economy-*`, `pipeline/raw_sources.toml`). The imports by product come with
   `pipeline/chains_download.py --folders economy-regional-trade`; without them the package has no trade with other countries in the tab Trade, and the model computes the same.
2. `pipeline/build_country.py regions/austria/country.toml` writes `economy/` into a country package when the region enables the model and the raw data are there; `--steps economy` adds it to an
   existing package in less than a minute. `[sources] economy` in `region.toml` also gives it to the packages of the catchments. The flood record stays valid, its key leaves `economy/` out.

**Firm network.** `firm_network = true` in the same file of the region turns on the synthetic links between firms (section 6b) as one
set: `chains.enabled`, `chains.share_by_link`, `chains.slow_links` and `chains.capacity_bound`. It is on for Austria (entry 2026-12-26-22), it needs the model, and it is illustrative, not
calibrated. The rules of the solver (`shocks.critical_by_rating`, `shocks.stock_by_materials`, `shocks.stock_by_product`) are not part of it; a `[replace]` table of the region sets them.

| Table | Content | Made by |
|---|---|---|
| `coefficients.csv` | technical coefficients, domestic, 64 x 64 | Eurostat `naio_10_cp1700`, 2022 |
| `cells.csv` | output, value added, employed persons and final demand (consumption, investment, government, exports, other) of 576 cells | `split.rs` |
| `trade.csv` | share of every state in the deliveries to every state, by product | `split.rs` |
| `cycle.csv`, `residuals.csv`, `record.csv` | equations, their residuals and the record as deviations from its means | `estimate.rs` |
| `trend.csv` | growth of potential output and population, Ageing Report 2027 | conversion |
| `firm_ratios.csv` | quartiles of balance-sheet ratios by section, OeNB | conversion |
| `firms.csv` | 378 named firms with cell, share, basis of the size and quality flag | `economy_firms.py` |
| `world_companies.csv` | 3,445 companies above one billion USD of revenue | `economy_firms.py` |
| `builders.csv` (optional) | companies with awards for civil engineering | `pipeline/economy_tables.py` |
| `state_shocks.csv` | growth of the states that their structure does not explain, by year | `regional.rs` |
| `prices.csv` | labour, imported energy, goods and services per output of every product; weights of the consumer price index; unexplained changes of the import prices by quarter. A package without it runs without the price model | `price_fit.rs` from Eurostat |
| `unit_states.csv` | persons and workplaces of every unit by state | `economy_tables.py --units` |

**Named firms.** 52 have a published revenue, 2 only employees, and 324 are subsidiaries of foreign groups whose size is the *mean* turnover of a foreign-controlled firm in their
product (`basis = foreign_mean`). Sources are Wikidata, the US SEC and the GLEIF register only; proprietary rankings are not used. Everything in a cell that no
named firm covers belongs to the synthetic sample (section 6).

**Global companies** follow the output of the euro area (`Report::area_factor`) and nothing else in this phase. The names of
suppliers from procurement notices are not used.

## 2. Regional table (`split.rs`)

National table: `x_i = sum_j a_ij x_j + sum_k d_ik` with domestic coefficients `a_ij = z_ij / x_j`.

- Output of product `i` in state `s`: national output times local employment; where that is secret, the national remainder is spread by the value added of the section. Every
  group of sections is then scaled to the value added of the regional accounts.
- Self-supply: augmented Flegg location quotient, `FLQ = CILQ * lambda`, `lambda = [log2(1 + size_s / size)]^delta`, `delta = 0.3` (Flegg et al.; a usual value, not tested for Austria).
- Trade between states: gravity prior with the distance to the power of -1, fitted to supply and use by RAS (other priors: section 2a).

The largest imbalance of the national table is 0.08 million EUR.

## 2a. Trade between the states against published tables (`trade.rs`)

No measured table of the trade between the states is open to a program (the freight tables of Statistik Austria by state of loading and unloading are in the interactive database only). The estimate was compared with two published estimates
(validation entry "trade between the states against published tables", `examples/economy2_trade.rs`):

| Target | Present method | Best other candidate |
|---|---|---|
| Trade between the NUTS 2 regions of 2013 (PBL; ten groups, from freight statistics): purchases given to another origin | 23.1 % | 9.8 % held out, with exponents fitted by group (delta 0 to 0.4, distance 0.25 to 1.25) |
| Regional tables of the nine states (Rokicki et al. 2021; offline): share of the domestic sales to other states, error by state | 2.7 points (mean 40.3 against 37.6 %) | 17.2 points with those fitted exponents; 5.1 with the radiation model |
| The same tables, share of the domestic inputs from other states, error by state | 3.5 points (39.2 against 35.6 %) | 2.9 with the distance to the power -2 |

- The two targets disagree on the self-supply of a state (80 % in the first, about 63 % in the second). The Austrian tables decide: **delta 0.3 and the distance exponent 1 stay**, now with a check of the level by state.
- By product the estimate is weak in every variant: the sales of a product of a state to the other states correlate with the Austrian tables with 0.2 to 0.3. The model knows how much a state trades with the others, not which product.
- `[split] trade_prior` (`gravity`, `table`, `radiation`) and `exponents` (by product or prefix) choose another prior when the package is built; `table` reads `state_trade.csv` of the inputs. With the table of PBL the loss of a flood in one state is 0.84 to 0.91 times
  the direct loss instead of 0.74 to 0.87, because the other states replace less.

- **Heavy goods follow the tonnes** (`[split] freight`, since 2026-12-25-61): stone, gravel and ores (B) and glass and cement (C23) take the tonnes by road between the states (`state_road.csv` of the inputs, `upstream-cli transport states`) as the
  prior; the fit to supply and use follows as for the others. They sell 37 and 36 % to other states instead of 45 and 42 %. In tonnes it would be 12 and 22 %; the rest comes from the place of supply and use in the model. Without the transport data the gravity prior
  stays (`docs/research/transport.md`, section 14).

## 3. Business cycle (`cycle.rs`, `estimate.rs`)

One step per quarter, deviations from the means of the record, estimated by least squares on 1995Q4 to 2026Q3 without 2020 and 2021:

| Variable | Regressors (lag) and coefficients |
|---|---|
| euro-area GDP | itself (1) 0.573, euro-area confidence (1) -0.011 |
| euro-area industry confidence | itself (1) 0.778, euro-area GDP (0) 0.461 |
| exports | euro-area GDP (0) 2.977, itself (1) -0.015 |
| industry confidence | itself (1) 0.807, euro-area GDP (0) 0.471, GDP (1) 0.020 |
| consumer confidence | itself (1) 0.940, GDP (1) -0.047 |
| consumption | itself (1) -0.227, consumer confidence (1) 0.198, output gap (1) |
| investment | itself (1) -0.272, industry confidence (1) 0.290, GDP (1) 0.788, output gap (1) |
| government | itself (1) -0.436 |
| interest rate (follows only) | itself (1) 0.984, euro-area confidence (0) 0.328 |
| unemployment (follows only) | itself (1) 0.923, GDP (0) -0.108 |

`gdp = 0.344 consumption + 0.153 investment + 0.188 government + 0.315 exports + e` (weights: value added embodied in each component, 2022); `gap_t = gap_(t-1) + gdp_t`.

- **Customers and good times**: investment rises with the confidence of industry and with past growth, consumption with the confidence of households. The link
  from confidence to spending is an association in the data; both may reflect the same news.
- **Gap correction** `cycle.gap_correction = 0.04`: the estimated coefficients of the gap are replaced by it, because the data do not identify them (investment even has the wrong sign).
- **Shocks**: the residuals of one drawn quarter, all equations together.
- **Crises**: with the chance `0.25 / crisis_interval_years` a quarter (a constant hazard, so the waiting time is random and has no rhythm), the residuals of 2008Q4 to 2009Q2 are replayed in their order. They then leave the pool of normal quarters, whose mean is
  set so that `(1 - p) mean + p S = 0`: crises add a tail and no drift.
- **States**: a zero-sum random component of 1.8 points a year. Passing national demand through the table explains the differences between the states only in 2009.

## 3a. Long cycles and the timing of crises (`longrun.rs`)

Data: GDP per head of Austria and 15 countries, Maddison Project Database 2023, 1870 to 2022, without 1914 to 1921 and 1939 to 1951. Method and results: validation entry "long cycles", `examples/economy2_cycles.rs`.

- **No fixed cycle.** The power of growth at 3 to 5, 7 to 11, 15 to 25, 15 to 20 and 40 to 60 years was compared with autoregressions of the same persistence (red noise). Of 22 comparisons the smallest probability of the null is 0.034, which is expected by chance.
  A wave of any band makes the forecast of 1971 to 2019 worse at 1, 3 and 5 years. The model therefore has no built-in cycle; its waves come from persistence and shocks.
- **Crises without memory.** The waits between falls of GDP per head fit a constant hazard (Weibull shape 1 inside the interval, 1870 to 1913 and 1951 to 2019). With the pandemic, which hit all countries in one year, the shape is 1.5 (1.2 to 2.5); a common shock is no evidence of a clock. The drawn event with a constant chance stays.
- **Interval.** 15 years stays, now as a calibrated value: the model then has a fall of 2 % and more once in 54 years, Austria had one or two in 71 years. The mean of the 16 countries is one in 25 years (1981 to 2019), because small open and southern economies fell more often.
- **Distance of the peaks.** In 1995 to 2019 the record has only three peaks, 5.4 years apart; the model gives 5.2 years (90 % of the paths between 3.1 and 10.4). The difference seen in the prototype came from the measure of a peak and is not significant: nothing was corrected.

## 3b. Trade partners and companies of the world (`partners.rs`)

Foreign demand stays the output of the euro area, a variable of the quarterly equations. The package table `partner_growth.csv` holds the growth of four groups of partners against it by year (other Europe, North America, East Asia, others; weighted by the exports of Austria).
In a season every group takes the growth of the year whose quarter was drawn, so that shock, exports and partners belong together; the difference returns with `structure_return`. The groups change nothing at home, because the residuals of the exports already contain them.

`Tables::world` holds the companies above 1 billion USD that the open sources name, with their published revenue (`world_companies.csv`) and the group of their country (`country_groups.csv`). Their revenue index is the output of the group. `economy_world(count)` gives both to the front end. No screen shows them: they explain no decision about water. The tab Trade shows the groups of partners, not these companies.
A split of the export demand by partner and product was tested and not adopted: validation entry "trade partners and companies of the world".

## 3c. Foreign links by partner and product (`foreign.rs`)

The package holds, when the inputs `io_imports.csv`, `partner_imports.csv` and `partner_exports.csv` exist: `import_coefficients.csv`, the imports of every product per unit of output of the using industry (imports
of the input-output table), and `partner_shares.csv`, the shares of the groups of partners in the imports and exports of every product (trade in goods by partner, mean of `foreign.share_years` years; services take the
shares of all goods). A package without them works as before.

- **Input of the solver** (`Disturbance::foreign`, a `foreign::Closure`): the share of the imports of a product from a group that does not arrive, and the share of the export demand of a group that is missing.
  `shocks.foreign_replacement` of what is missing comes from elsewhere. Imported inputs get stocks of their own in the first season with a closure (as many days as the domestic ones). What is closed cannot be ordered. An industry
  whose scarcest critical input is an import produces what that stock allows; the loss has the cause `FOREIGN` ("Missing imports" on the page Why) and `Loss::imports` names the product, and the report of the season keeps the largest ones (`Losses::imports`: cell, product, share of the output of the country) for the line "No imports of: ..." on the page Why and for the tab Trade. When the stocks are full again they are
  dropped. Without a closure nothing changes, to the last bit (test `imports_matter_only_while_some_are_closed`).
- **Seeded closures** (`foreign.events`, off): in the projection a closure starts with a constant chance (`event_interval_years`), for `event_seasons` seasons, of `event_share` of the imports of one good from one group; the
  good is drawn by the value of its imports that industries use, the group by its share. The draws come from a stream of their own. Off, because the record gives neither the frequency nor the size (entry 2026-12-25-03).
- **Exposure**: `economy2_foreign` prints the imported inputs by product and group, the largest imported inputs of an industry and the exports of the states by group. The partner shares are national; no source gives them by state.
- Checked against the gas study of the Complexity Science Hub (2022) and the output of the manufacturing divisions in 2009, 2021 and 2022 to 2023: `docs/validation`, entry 2026-12-25-03.

## 4. From demand to the cells

Final demand of each component moves with its level `L_k` (percent against its trend; it returns slowly to the gap so that the structure of the table holds over 75 years). The value added of cell `c` is

`v_c = sum_k exp(L_k / 100) * w_kc`, `w_k = diag(v / x) (I - T A)^-1 d_k`,

with the regional Leontief inverse as a power series, computed once at the start. The sum is scaled to the gap of the cycle. The value added embodied in final demand equals the value added of the table
(test `propagation_conserves_money`).

## 4a. Differences between the states (`regional.rs`)

Growth of a state minus growth of the country, regional accounts 2001 to 2024 at current prices (volumes by section exist only from 2015), without 2020 to 2022:

- **Structure** (the state's sections grow as in the country) explains 12 % of the variance to 2015 and 16 % over all years, with a weight of 1.8 (error 0.4) instead of 1. Held out, 2016 to 2024: error 2.19 with weight 1, 2.21 with the estimated weight, 2.32 without structure.
  The cells of the model make this part themselves, because every cell follows the demand for its products (section 4); it is no longer drawn a second time.
- **Tourism**: the nights by state add nothing outside the pandemic (0.14, error 0.14). With 2022, the year of reopening, they do (0.25, error 0.07). Not used: the game has no nights.
- **Rest**: 1.5 points a year, uncorrelated from year to year. The game draws a year of the record and gives all states their rests of that year, so that the differences between the states and their common movements stay. Vorarlberg has 3.3 points because of
  single jumps in 2019 to 2023 (-13 points in 2023), the others 0.8 to 1.6.
- The level of a state returns by 3 % a year, so that the states drift apart about as in the record.

`examples/economy2_states.rs` repeats the numbers; the package table is `state_shocks.csv`.

## 5. Seasons with losses (`shock.rs`)

Thirteen weekly steps after Hallegatte (2014) and Pichler et al. (2022, arXiv 2102.09608): orders with refill of stocks, output as the least of capacity, demand and critical inputs, equal rationing, imports for a
part of what is missing, stocks, and a slow change of suppliers. The equations are in the head of the file.

- Input: closed share of every cell. A flood damages a unit; its damage goes to the states of the unit's workplaces, and `rules.flood.output_loss_per_damage` turns it into lost
  output. An unserved share of the water of a state closes `sector sensitivity x unserved share` of the industries of that water sector. Demand below a part in 10^12 of all water (`summary::rounding_m3`) is a rounding residue and no shortage.
- **Farming.** The water of the sector agriculture is irrigation. Its shortage closes only the irrigated part of the farming of a state, `sensitivity x irrigated share x unserved share`; rain-fed fields go on. The shares are in `[irrigated_farming]` of
  `regions/austria/economy2.toml`: 2.3 % of the farmland of the country (published), spread over the states like the irrigated fields of the package, from 0.06 % in Salzburg to 3.8 % in Niederösterreich, 4.9 % in Burgenland and 8.5 % in Wien. They are shares of area:
  irrigated vegetables and potatoes earn more per hectare than grassland, so the loss is rather too small. The law for an irrigation programme does not raise them. Until 2026-12-25 the whole farming of a state closed. A state without a share is an error.
- Stocks by product (`shocks.stock_by_product`, off): the inputs of an industry are held for the days of `shocks.stock_days_by_product`, stocks over turnover by division from the Annual Business Survey of the United Kingdom (the
  measure of Pichler et al. 2022), 0.4 to 57 days. A stock below one week counts as one week: the solver steps in weeks and an industry makes at most what its stock holds at the start of a week, so less would stop it
  with every delivery on time. That was 97 % of the 300-fold growth of the losses of entry 2026-12-25-06; the rest is the next two rules (entry 2026-12-25-09).
- Rated inputs (`shocks.critical_by_rating`, on): a good or energy above `critical_share` stops an industry only where `shocks.input_ratings` rates it critical (ratings of IHS Markit analysts for Pichler et al. 2022, Zenodo 7113762,
  CC BY 4.0; `critical_rating` 0.5 adds the inputs rated important). An industry without ratings keeps the share alone.
- Materials stocks (`shocks.stock_by_materials`, on): a manufacturing industry holds its inputs for the days of `shocks.materials_days_by_product`, inventories of materials over the cost of materials in the Annual Survey of Manufactures of
  the United States, 2018 and 2019: 8 days (C19) to 67 days (C21). It goes before `stock_days_by_product`, whose figures include finished goods. `shocks.stock_days` (30 days) is the figure of all manufacturing (27 to 34 days, 2018 to 2021).
- Goods can be stored (30 days), services cannot; electricity (`D`) and water (`E36`) stop their users in the same week. Users cover a shortage below the spare capacity by saving.
- Stocks and orders carry over to the next season until everything is within 0.1 % of normal.
- Buyers move away from a supplier that delivers less and return to it as far as it delivers again; the share comes from the suppliers above their normal part. The return does not wait for a season without any loss, because outages by weather close a little somewhere in nearly every season
  (test `a_tiny_loss_does_not_hold_up_the_recovery`).
- There is no cap on the total loss (decision of 2026-12-23). With the whole manufacturing of one state closed for 13 weeks the total loss over four seasons is 0.90 to 1.65 times the direct one.
- The solver replaces the national output gaps of floods and shortages (`mandatory::flood_effects`, `economy::output_gap`); the lasting capital losses of `links.rs` stay.
- **Outages** (`shock::Outage`; in the game from `SeasonSummary::power_closed`, the capacity that every cell loses with ride-through and restart hours by `outage.md`, and `power_served`, the weeks in which it is lost): share of the demand for electricity and for water that is served, by state and week. In a week a cell loses `dependence x missing share` of its capacity.
  The dependence comes from ATC-25 (FEMA 224, 1991, table 6-2; expert judgement for the United States, for an extended outage). A caller that knows the lost output of the season by cell gives it in `Outage::closed` (branch
  `energy/blackstart-1`: `EconomyOutage::closed_cells`, `weekly`); it then replaces the dependence. The missing deliveries of the grid are not counted a second time as a missing input. The cost figure of an outage model must not be
  added to the loss of the solver. No code of the game fills the field yet.
- **Causes** (`Report::losses`): the loss of a cell is split into its closed capacity (flood, shortage of water, outage of electricity, outage of water, in proportion to the closures), missing inputs and missing orders, and, with the foreign links and the firm network (sections 3c, 6b), missing imports and failed firms, and with the transport links (section 5d) interrupted transport. The constraint that binds in
  a week takes the loss beyond the closure. A missing input goes to the suppliers of the scarcest input by what each failed to deliver within the refill time of the stocks. The parts add up to the loss (tests `causes_add_up_to_the_loss`). Orders gained from others are negative.
  The report names cells and links above 0.01 % of all losses and keeps the sum of the rest. It is in the turn result and in the save.
- The page Why shows them (`loss`, `loss:cell`, `docs/modules/explain.md`): the season, then an industry in a state, then the supplier that failed, and so on to the flood or shortage. Amounts are in the size of the economy of that year.

## 5a. Prices (`prices.rs`, `price_fit.rs`)

All values are deviations from normal inflation (100 x log). The price side of the input-output table gives the unit cost of product `j`:

`o_j = (sum_(i != j) a_ij dp_i + l_j dw + m_energy de + m_goods dg + m_services ds) / (1 - a_jj)`, `dp_j(t) = sum_k b_k o_j(t - k)`, `k = 0, 1, 2`

The estimates use 2002 to 2020; those with wages (producer prices, wages) begin in 2010, because the wage index begins in 2009.

| Step | Rule | Estimate to 2020 (error) | Held out 2021 to 2023 |
|---|---|---|---|
| Producer prices on cost, long run | food / materials / finished goods | 1.51 (0.18) / 1.11 (0.10) / 0.36 (0.11) | level error 7.6 %, mean of the past 16.0 %, autoregression 15.9 %; full pass-through 8.5 % |
| Food in the consumer prices | on producer and import prices | 0.58 (0.07) | error 0.87 against 1.79 |
| Energy in the consumer prices | on import prices; on electricity and gas | 0.31; electricity not identified before 2021 | 4.26 against 6.11 |
| Goods | on import prices | 0.04 (0.08) | 1.06 against 1.18: **not adopted** |
| Services | on inflation of the past year | 0.28 (0.10) | 0.49 against 0.83 |
| Wages | on inflation of the past year | 0.73 (0.25) | 0.70 against 0.92 |
| Interest rate | inflation of the euro area added to the equation | 0.15 (0.10) | 0.58 against 0.75 without it |
| Confidence of the households | inflation added to the equation | -0.54 (0.18) | 0.88 against 0.62 without it: **not adopted** |
| Consumption | real wage, inflation, relative energy price | none with the expected sign and distinguishable from zero | **not adopted** |

The electricity effect on consumer prices (0.38 in the long run) is estimated with the years to 2026 and therefore has no test out of sample.

- **Drivers**: the electricity price of the game, and import prices of energy and goods. Their unexplained changes come from the quarter of the record that also gives the shocks of the cycle, so the energy prices of 2022 come together with the demand of 2022.
  The level of the energy price returns by 7 % a quarter.
- **Import prices** are those of Germany, because Austria publishes only a few.
- **Effects** (`couplings.prices`): cost that the prices do not cover reduces the profit of the firms (`squeeze`), and inflation raises the interest rate, which acts on the firms with bank debt. No effect on demand passed the test, so real income is computed
  and reported (`Report::prices`) but moves nothing; `consumption_on_real_wage` can be set.
- **Limit**: given the import and electricity prices from 2021 on, the model raises consumer prices by 6.1 % above their trend at the end of 2022; the record has 10.7 %, and 16.0 % at the end of 2025 against 3.6 %. The direction and the timing are right, the size is about half in 2022
  and the lasting rise of goods, services and wages is missing.

`cargo run --release -p upstream-game --example economy2_prices` repeats every number.

## 5b. Costs of the water fund (`costs.rs`)

The recurring costs of the water fund (`society.md`, "Mandatory costs") have unit costs at the prices of 2020. With the coupling `water_costs` they follow what the utilities buy, from the first projection year (2028) on.
All prices are over the price of GDP, because the money of the game is real; the level is 1 in the last year before the projection.

| Level | Rule |
|---|---|
| staff | `exp(p + real wage of the price model)`, `p` = growth of potential output per head since the start (Ageing Report, 0.6 to 1.0 % a year) |
| construction | `exp(0.95 p + price of construction in the price model)` |
| materials | -0.28 % a year, and the price of manufactured goods without food and fuels in the price model |
| electricity | not here: `energy::network_energy_meur` charges it at the price of the energy model, hourly balance included |
| operation (network per km and m3, waterworks, outbreak and drought response) | mean of staff 45, contractors 15 (construction) and materials 25 %, less 0.19 % a year of efficiency |
| offices (administration, gauges, research) | staff 70 %, materials 30 %, no efficiency |

- **Length and renewal of the networks** do not depend on the coupling (`society.md`, "Mandatory costs"): pipes stay when people leave.
- **Renewal**: `max(1.3 %, need by age)` of the value of each network a year. The need comes from the people connected since 1870 (`[networks]` in the table of the region) and lives of 65 years (mains) and 80 years (sewers) with a
  standard deviation of 30 %: mains 1.3 % in 2027, 1.6 % at the end of the century; sewers 0.7 % and 1.3 %. The 1.3 % of `[grants]` is therefore about the need of a grown-up network. It stays the lower bound, because the investment survey of 2026
  plans 6.9 bn EUR of renovation for 2027 to 2033 (about 980 million EUR a year at current prices, about 780 at prices of 2020), more than 1.3 % of the value of the networks of the game (about 670).
- **Grants** are committed at the price of construction of their season and paid over 25 years, so the budget follows late. The water capital of `links.rs` counts what is built, not its price.
- Not covered: flood repair (paid back by the disaster fund). What the player builds and runs follows the same drivers (section 5c).

**Evidence** (`examples/economy2_water_costs.rs`; Eurostat, Austria; estimates 1996 to 2010, test 2011 to 2025). Real growth, percent a year:

| | 1996-2010 | 2010-2025 |
|---|---|---|
| GDP per hour | 1.64 | 0.72 |
| wage per hour | 1.02 | 0.96 |
| construction (price of output) | 0.81 | 1.15 |
| manufactured goods | -0.29 | -0.94 |
| electricity, households | 0.53 | 1.32 |
| price of the output of water supply (E36) | 0.25 | 0.05 |
| consumer price of water | 0.40 | 1.20 |
| consumer price of sewage | 1.64 | -0.21 |

Root mean square error of the level 2011 to 2025, percent, every path set to the record in 2010:

| | constant real price | growth of GDP | drivers | drivers as in the game (only output per hour known) |
|---|---|---|---|---|
| price of water supply (E36) | **1.0** | 12.5 | 5.4 | 4.0 |
| consumer price of water | 11.4 | **3.8** | 8.7 | 8.6 |
| consumer price of sewage | **2.5** | 14.1 | 7.1 | 5.5 |
| both consumer prices | 5.6 | 7.1 | 4.4 | **3.2** |

- **Result**: the drivers beat the growth of GDP on three of the four records, and a constant real price on two. On the price of water supply in the national accounts and on sewage alone the constant price is better. The record does not prove that the unit costs rise in real terms;
  it speaks against costs that grow like GDP; only the consumer price of water after 2010 did.
- **Efficiency** is the uncertain value. On E36 alone it is 1.01 % a year, and the running cost then falls by about 0.4 % a year; on the consumer prices of water 0.91, of sewage -1.35. The table takes the mean of the three records to 2010 (0.19). This choice was made after
  the errors of the years 2011 to 2025 with 1.01 had been seen, so the test is not blind for it.
- The consumer prices also contain capital cost, falling subsidies and the policy of the municipalities; the fund pays only a part of the cost.
- Sources of the shares and lives: `[water_costs]` in `regions/common/economy2.toml`. The price index of civil engineering of Statistik Austria rose more slowly than the price of GDP (1996 to 2025 by 0.6 % a year), the cost index of water supply and sewerage faster
  (2015 to 2025 by 0.7 %); the price of construction output rose faster than both (1.0 % a year above the price of GDP).

## 5c. Prices of the player's works (`work_costs.rs`)

`projects.toml` holds the costs of the works at the prices of 2020. With the coupling `work_costs` (it needs `water_costs`) they follow the levels of section 5b from 2028 on:

| Cost | Rule |
|---|---|
| construction | `(1 - e)` construction `+ e` materials, `e` = share of machines and equipment |
| operation | `(1 - k)` operation `+ k` price index of electricity of the energy model, `k` = share of electricity |
| maintenance | operation (staff, contractors, materials, less the efficiency) |

- The shares are in `[work_costs]` of `regions/common/economy2.toml`, one row a kind of work with its status and source. A kind without a row is building work only: dykes, sewers, reservoirs, basins, river works. Six of the 20 rows are published (waste water plant with both
  shares, hydropower, pumped storage, wind, sun), the others are estimates by analogy, because no source was found.
- A work under construction pays the price of each season; the water capital of `links.rs` counts what is built, not its price. Also at today's prices: the quote, the list of works, the prices of stations and the value of a removed work.
- The price index of electricity is 1 without a carbon price or a changed mix of plants, so this part moves with the policy of the player, not with time.
- Not covered: the investment in research, the cost of new laws and of their enforcement. The learning of wind and solar plants, whose prices fell much faster than those of other goods, is not in the model either; both parks are therefore too dear late in the century.
- **Size** (`examples/work_prices.rs`, Ybbs, seed 1, no decisions; autumn, cost of building against 2020): a dyke +2 % in 2030, +9 % in 2040, +33 % in 2060 and +96 % in 2099; a treatment plant 0, +3, +11 and +38 %; a wind park -1, -1, +1 and +10 %.
  Operation and maintenance: +44 % in 2099 without electricity. Nearly all of it is the growth of output per person, on which the wages rest.
- **For the player**: the quote names the cost at the prices of 2020 and the change since, with a link to the page `price:<kind>` (parts of the cost), which leads to `prices` (wages, prices, the building price of every tenth year, and how much of it comes from
  the output per person). The budget window has the same link and tooltips. `CostState::history` keeps the levels of every year.

## 5d. Transport links (`transport/`)

Corridors of road, railway and Danube, the freight on them, and closures by floods, debris flows and avalanche danger; snow slows the lines until the winter service has cleared them (research page, section 20). With the folder `transport/` of the package (step `transport` of the pipeline) and `couplings.transport` a closed line costs the buyers its
detour, and goods without another way do not arrive (cause 8 of section 5). The weather of the simulation decides where a closure is possible, chance decides whether it happens. A package without the folder gives a note and plays without the links.
The closed lines show as the map layer "Transport" (`views.md`, "Transport links"), in the section "Transport this season" of the tab Trade (`frontend/scripts/trade_transport.gd`: closed lines, freight with a detour and without a way, cost of the detours, lost output, and the slow lines with days, speed and capacity; every line leads to its place on the map), on the page Why `transport` and in a line of the season report. The newspaper tells of seasons whose closures cost much, EUR 5 M in 2028 and more in a larger economy (`events.md`, "Closed transport links"). An industry whose largest cause is interrupted transport names the costliest closed line of the season; the model does not know which line cost which industry how much. An industry that lost most through missing imports names the product that did not come (`imports` of `economy_chain_losses`). The preview of a work says beside the lost output that the closed lines in it are one possible course.

**How sure the closures are** (`feature-classes.md`, marks in the views). The rates of debris flows and of roads and railways blocked by deep snow are ranges of class C: a campaign draws one value of each from the seed of its closures
(`[closures]` and `[winter]` of `regions/common/transport.toml`, `draw = "campaign"`; `transport/closures.rs`). Nothing new is saved, and the preview of a work draws another value, so it does not show the one of the campaign. Closures by floods stay an estimate from
four dated closures of railways. The lengths of closed roads are drawn from recorded events. Cases and sources: `docs/research/closure-cases.md`.

**Works on motorways** (`transport/works.rs`, `regions/austria/transport_works.toml`, class C, shown only). The section "Transport this season" lists the largest works that run on motorways, with section, value, length in days, days left and the payer (ASFINAG). The law
is the one frozen in 97e10d70 (`docs/research/transport.md`, sections 26 to 28). Number, size and length follow from the seed of the campaign and the season, nothing is saved, and nothing reads them: they close no line, slow no traffic and cost no budget.

**Slow lines.** Snow slows roads and railways, heat and cold only railways; the freight pays for the longer time. The page Why shows their cost by what slows them, with the evidence of the values (measured in Finland or Switzerland, literature, estimate). The values stand in `[winter]` of `regions/common/transport.toml`, one class of the day with one source each.

**Owner of each quantity**, so that nothing is booked twice (table in `docs/research/transport.md`, section 21): closures, weather restrictions and the cost of the freight belong here; condition, faults and the repair cost of railways and debris flows belong to the passenger travel; flooded roads stay in the flood damage of the game, class `roads`. The capacity of the lines belongs to the passenger travel too, which hands
the freight the longer time on a line with less capacity (`transport::effect::Crowding`). Without the coupling `passengers` a lower capacity costs nothing.

**A season can gain.** After a season with losses, stocks are filled up and some orders have not gone back, so the loss of a season can be negative, up to 0.008 % of its output in two campaigns. The part of transport never is.

**No works on lines.** Galleries, raised lines and second routes against closures are not building actions: four tests on records failed (`docs/research/transport.md`, sections 22 to 25). Real works do remove closures of their section (Norwegian roads: a tunnel or a moved road about nine in ten, a dam or basin about seven), but neither the terrain nor the event registers tell which section closes, and by the Austrian guideline hardly any of the tested projects pays. Renewal works on the lines in use are not simulated either: number, size and the place on motorways held on unseen contracts, the place of railway works and the payer did not (section 26). A second test by part failed as well, on one rule each (section 27). The missing payer rule for motorways could not be tested on older calls: 15 unseen families of 20 required (section 28). The works on motorways are therefore shown with the mark of class C and act on nothing.

Limits for every text: no tonnes of small passes as facts, no claim that a given storm closes a given line. Method, comparison with the record, limits and run time: `docs/research/transport.md`, sections 9 to 21.

## 5e. Passenger travel (`passengers/`)

Trips by car, railway and other public transport between the nodes of the transport links, on the lines that freight uses. Off (`couplings.passengers`), and it needs the folder `transport/passengers/` of the package
(`pipeline/passenger_tables.py`, called by the step `transport`). Rules and their sources: `regions/common/passengers.toml`. Method, tables, comparison with the record, limits and run time: `docs/research/mobility-model.md`.

| File | Content |
|---|---|
| `network.rs` | lines, ways, time under load, sets of lines closed together |
| `demand.rs` | markets, growth with people, jobs and income, generalised cost, change of mode |
| `condition.rs` | condition of the lines, broken and buckled rails, repair cost |
| `mod.rs` | one season: `Passengers::season(State, Input) -> Report`; `Passengers::crowding` for the freight |
| `view.rs` | read-only: all lines after a season, and why the travel differs from the year before |
| `tickets.rs` | the national ticket: holders, fares and money, and the recorded ticket as the default of the law; only with `[tickets] enabled` |
| `holders.rs` | where the holders come from: counts (`holders.csv`), the response to a price or date of the player, the range of a ticket that was never counted |
| `state_tickets.rs` | the tickets of the nine states inside each state, beside the national ticket; only with `[state_tickets] enabled` |
| `holders_only.rs` | the tickets without the travel of persons, as shipped: `[holders] enabled` |
| `ticket_record.rs` | the recorded tickets as history up to a day, without a model, a coupling or a state ("Tickets of the record" below) |

`Economy2` runs it once a season after the closures of the freight model are known (`Model::travel`). Input: people, jobs and income of the game, closed and slow lines of the freight model, and the warming (`SeasonSummary::line_warming_k`), which moves the number of broken and buckled rails. Output: `Report::passengers`. Nothing in the game depends on it, except output by the reach of a state when `[productivity] enabled` is also set (off as well). `State::passengers` is absent from a save without the coupling.

**Accessors** (`sim/upstream-godot/src/travel_api.rs`), all read-only and empty without the coupling; read once a season:

| Function | Content |
|---|---|
| `economy_travel_on()` | whether there is something to show |
| `economy_travel_lines()` | by line: persons, cars or trains and lorries or goods trains a day, share of the capacity in use, `counted` (load from a count, else filled by a rule), `new` (opened after the base year), time now and in the base year, condition, days closed and slow, hours lost; `link` is the place in `economy_transport()` |
| `economy_travel()` | trips and person-km by car, railway and other public transport, hours lost by cause, trips prevented and changed, value of the loss, goods trains without a path (`without_path`) |
| `economy_travel_change()` | the same season of the year before, and the change of the person-km by cause: people and jobs, income, prices, trains offered, new lines and other times; with `[tickets] enabled` also `tickets`, with `[state_tickets] enabled` also `state_tickets`. Runs a part of the model again, so only for an open page; empty in the first year |
| `economy_tickets()` | the national ticket: price in force, holders at the full and at the reduced price, their km, revenue, lost fares, compensation and cost of sales (reported, not booked), railway travel gained and car travel avoided as `low` and `high`, crowded and full lines, `beyond_evidence`; `basis` (`record`: counted; `after`: the last count, moved by recorded prices; `response`: the count, moved by the model for a price or date of the player; `range`: never counted then), `recorded_k` (holders with the recorded prices and dates) and, only for `range`, `holders_range`. Empty without the switch and without a valid ticket |
| `economy_state_tickets()` | one row by state: `state` (code), `law` (id in `policies`), `price` (EUR a year, -1 without the law), `before` (old yearly pass that is sold without the law, -1 where there was none), `holders_k`, `national_k` (thousand persons; nobody is in both), `rail_km`, `transit_km` (bn person-km), `revenue_meur`, `lost_fares_meur`, `compensation_meur` (season, prices of 2020, reported, not booked), `public_gained` and `car_avoided` (bn person-km, each `low` and `high`), `beyond_evidence`, and `basis`, `recorded_k`, `holders_range` as above. Empty without the switch. |
| `economy_tickets_on()`, `economy_state_tickets_on()` | whether the game runs the model of the national ticket, and that of the tickets of the states (`sim/upstream-godot/src/ticket_api.rs`, also the next three) |
| `economy_ticket_list()` | one entry for each ticket, the national one first: `economy_tickets()` with the name of the law, the year of the decision and the season from which it acts (the player's decision, else the recorded introduction), `evidence_from`, and the travel gained and saved in percent of the travel without the ticket (`low`, `high`). Then `economy_state_tickets()` in the same way, without the percent: for the laws in force, and for those that the player repealed |
| `economy_ticket_history()` | the recorded tickets up to the date of the game, only **without** the travel of persons (`sim/upstream-godot/src/ticket_history_api.rs`): by ticket the prices by year (`since`, `nominal`, `real`), the counts (`date`, `holders_k`, `reduced_k`) and `last_count`; the `expense` of the national ticket by finished year; `source` and `marks` with every figure |
| `economy_ticket_lines()` | the railway lines at home by the share of their seats taken on a mean day, the fullest first. It does not say which part a ticket brought |
| `economy_ticket_preview(id, price)` | for the national ticket and those of the states: the laws as they are (`now`) and with this one at a price (`then`; the default of the law or more is no ticket, or the old pass of a state, `before`): holders, money, ranges and crowded lines of the third year from now. It plays the travel alone on a copy of its state, with the people, jobs and income of today and without closed or slow lines; the law acts at once. `states_k` and `national_k` are the holders of the other kind of ticket. For a ticket that was never counted, `spread` holds the factors to the ends of its range; the preview never shows where the campaign draws. After a repeal a part of the travel stays for some years, because people keep their habits. Runs 24 seasons of the travel, so only on a click |

A view must say:

- Travellers from abroad are missing: links to the border hold 0 to 20 % of the persons of their counts.
- A load with `counted` false is a rule and probably too high.
- The travel of the years before 2024 grows too slowly against the record.
- A fault on a single line is drawn, not predicted.
- A line that opened after the base year has no single number of persons: one of the two tests on new lines failed.
- Railway travel grows by 8.7 % from 2015 to 2019 (record 9.5 %) and by 13.2 % from 2008 to 2015 (16.8 %). The test on fares abroad failed: direction right in 10 of 14 steps, 11 needed, and on a wider set in 32 of 57, 45 needed (`klimaticket.md`, sections 16 and 17). In five countries that were never used for a fit the railway misses the record by 1.7 points a year on average (0.7 allowed), in three more by 1.4. The last round (section 18, validation 2026-12-28-05) found a slower response to fares (half after two years instead of one; 30 of 45 unseen steps with the right direction, 36 needed) and did not build it; everything here stays off.

**Tickets without the travel** (`holders_only.rs`, `[holders]` in `passengers.toml`, **on** where the coupling `passengers` is off; `docs/research/klimaticket.md`, section 20). The laws on the national ticket and those of the nine states, their holders and what they pay. The rule for the holders passed its test on four unseen passes; none for the travel did.

- Record, response and laws are those of the two paragraphs below. No fare, train or road reacts, and no purse pays: `economy_tickets()` and its neighbours then have `travel` false and no field on travel, fares lost or compensation. A view must say so.
- The response to a price below the recorded one has the spread 0.601 for both kinds of ticket (`cut_spread`), above it 2.99. No national ticket is among the tested cuts.
- A ticket cannot be passed before its record begins (`tickets::refused`, with and without the travel), so the range of a ticket without a count does not appear in a game any more.
- The laws are offered only if the package has the record (`Config::offer_tickets` after `Economy2::attach`). A save from before them gets them at the recorded price with its next season.
- `approval = false` in the ten laws (`PolicyDef::approval`): the groups take sides when the law is made (votes, camps, political capital), but a ticket in force moves nobody's approval, because no budget of the game pays it. The water fund pays no staff for it either (`mandatory::laws_in_force`).

**National ticket** (`[tickets]` in `passengers.toml`, **off**, needs the coupling; method, tests and limits: `docs/research/klimaticket.md`). The law `national_ticket` has its price as level, 0 to 2,500 EUR a year in prices of 2020; 2,510 means no ticket.
It is offered only with the switch (law window, "Public transport"). The recorded ticket comes into force by itself in winter 2022 and follows the recorded prices until the player changes it; a campaign that begins later has it from the start. The other camps neither propose nor repeal it.
Run time: 1.3 ms a season against 0.9 without it. A view must say: the record does not prove an effect on travel, so it shows the range from `low` to `high` and no single figure; below the lowest recorded price of the national ticket (885 EUR of 2020) no Austrian evidence stands behind the result.

**Holders** (`holders.rs`, both kinds of ticket): up to the last count they are the counted ones (`regions/austria/passengers/holders.csv`, linear between two dates). A price or date of the player moves them by the ratio of two stocks, one under the law in force and one under the recorded law; without a change the result is the count itself. A ticket in force before its record has no count: the model's figure times a factor between a half and two, drawn once by the seed of the campaign. A view must name the basis, and show the preview of such a ticket as a range.

**State tickets** (`[state_tickets]` in `passengers.toml`, **off**, needs `tickets.enabled`; method, tests and limits: `docs/research/klimaticket.md`, sections 12 and 13). Nine laws in `regions/austria/state_tickets.toml` (`state_ticket_<state>`, kind `StateTicket`, field `state`), each with its price as level like the national ticket. They exist only with the switch.
Each comes into force by itself in the season of the record (Vienna summer 2012, the first whole season after 1 May; the others from 2021 on) and follows the recorded prices until the player changes it. Without the law the old yearly pass of the state is sold, where there was one. A ticket counts only on journeys that begin and end in the state.
**Nobody counts twice:** the share of adults who want any ticket valid in the whole state contains the holders of the national ticket; the state sells the rest.
A view must say: the record of Vienna does not prove an effect on travel (range 0 to 5.6 %, no single figure); the response to a lower price is fitted to eight cities and states and passed a test on four unseen passes abroad (section 20); the only unseen case for the range (Berlin 2019) lies just outside it; below the lowest recorded price of a state ticket (284.8 EUR of 2020) no Austrian evidence stands behind the result. Left out: the joint ticket of Vienna, Lower Austria and Burgenland, and free tickets.

**Views** (off with the coupling: each says so in one line): the tab "Travel this season" (`frontend/scripts/travel.gd`), the readings "Traffic load" and "Condition" of the map layer "Transport" (`frontend/scripts/travel_map.gd`; `views.md`, "Transport links"), the page Why `travel`, a line of the season report and a story for a new line (`sim/upstream-godot/src/actions/travel_news.rs`; `events.md`). Checks: `frontend/scripts/travel_window_checks.gd`, without the travel and with it.

**Tickets of the record** (`frontend/scripts/ticket_history.gd`; proposal 18.7 of `docs/research/klimaticket.md`): what a game shows without the travel of persons, which is the default. A part of the tab "Travel this season", below the line that the travel is not simulated.
The tab is there as soon as the window opens (with the record of the quarterly accounts), although the other tables by state begin in 2022.

- One row for the national ticket and each state: start, last price as sold and in prices of 2020, last count with its date. A click unfolds the prices by year and all counts, each with its source. For the national ticket also the expense of 2024: 426 million EUR, of which the holders paid 244 and the federal budget 182.
- Nothing from after the date of the game, which is the first day of the coming season: a price of 1 January is seen from March on. After the last count the row says "no later count"; nothing is carried forward.
- Marks, explained below the table when they are in sight: "press", "estimate", "mean price" (variants in Upper Austria), "shared count" (Burgenland and Lower Austria, divided by their people), "doubtful" (Styria 2021 and 2022: tickets sold until then, hardly the same kind of count as the later ones).
- One sentence says that the game does not simulate an effect on travel, and "Why?" opens the page `ticket_history` with the results of the last tests. The laws, the preview and the holders at a price of the player stand in the part above it.
- From 2026 on: the interval of the travel effect in one sentence, the payments of the federal budget 2024 to 2026 and the difference to the Court of Audit (`docs/design/tickets.md`, sections 3 and 8). They are quoted text and no table. The part carries the mark "From the record".
- Data: `tickets.csv`, `state_tickets.csv`, `holders.csv` (columns `from` and `mark`) and `expense.csv` of `regions/austria/passengers/`, copied by `passenger_tables.py package`. In a package without `expense.csv` the part is absent. A new price or count goes into `pipeline/passenger_tables.py` with its date and source.
- Checks: the tests in `ticket_record.rs`, and `ticket_history_checks.gd` and `ticket_history_language_checks.gd` in a game from 2021 to 2027 (`frontend/tools/ticket_fixture.py OUT history`).

**View of the tickets** (`frontend/scripts/tickets.gd`; with `[tickets] enabled`, and shorter with `[holders] enabled`: price, holders, where they are known from, what they pay). It has three places:

- The part "Flat-rate tickets" of the tab "Travel this season": a table on the national ticket (price at prices of 2020, year of the decision, holders, where their number is known from, railway travel gained and car travel saved as ranges), a second one with the money, the number of crowded lines, and the fullest trains in a fold. Sentences under the tables say that the effect on travel is not proven, that no purse pays the money, where the holders come from and which test passed.
  With `[state_tickets] enabled` the part "Tickets of the states" follows, one row for each state, with the gain of all public transport inside it and the money in a fold. It says that the record of Vienna 2012 does not prove an effect (+1.4 %, -2.4 to +5.6), and that the one unseen case for the range lay just outside it.
- The preview of a law in the Law window ("Public transport", button "Preview effect") shows both states side by side instead of the water of the season, which a ticket does not touch; the table of the economy (section 8c) stands below it. The right end of the slider previews the repeal. In opposition it shows the compromise that would pass. The preview of every law opens under its button, because the section has ten laws.
- The pages Why `ticket` and `state_tickets` (`explain.md`).

Below `evidence_from` the row and the preview carry the mark "outside evidence" with a sentence that names the value. It is the lowest price of a yearly ticket in the record, in prices of 2020, separately for the national ticket (`Tickets::evidence_from`, 885 EUR) and the tickets of the states (`StateTickets::evidence_from`, 284.8 EUR), computed from the price tables (`tickets::cheapest`, the one place). A recorded price is therefore never marked. Checks: `ticket_checks.gd` and `ticket_language_checks.gd` with the cases in `ticket_window_checks.gd`, in a game from 2023 (`frontend/tools/ticket_fixture.py`), once without and once with the tickets of the states.


## 6. Firms (`firms.rs`)

Every state and section with balance-sheet data (C, F, G, H, I, J, L, M, N) has 40 sample firms, plus the named ones. In percent of the balance sheet and per quarter:

`profit = (margin + 100 c T d - B (r0 + dr) - e) / 4`

with contribution margin `c = clamp(1 - material - labour that adjusts)`, turnover `T`, demand deviation `d`, bank debt `B`, interest `dr` against normal and cost not covered by prices `e` (section 5a; without the price model half of the rise of the electricity cost). The
margin moves around the quartiles of the section with a persistence of 0.7 a year. Above its target a firm pays out, below it owners and banks restore a share per quarter.

- **Failure**: cash below -10 or equity below -30 percent of the balance sheet, after the model SIMA of the OeNB (Puhr and Schneider 2021).
- **Entry**: +0.05 points of the birth rate per point of GDP growth (estimate, not significant without 2020) and per point of margin (design).
- **Feedback**: a failure takes the share of the firm out of its group; competitors take over 70 % at once and 15 % of the rest each quarter. Only failures above the normal rate count, because the normal ones are part of the trend.
- **Named firms** cannot fail before the end of the record. The place of a failed firm goes to a successor with a generated name, flagged `fictional`. `firms.names = "generated"` replaces all real names.
  Their balance sheets are not known, so they start at the median of the section or above (`named_sound_start`) and the interface shows no equity of a real firm. This gives about 55 failures of
  named firms per campaign to 2100; with a start from the whole distribution it would be about 260.
- The interest rate and prices act only here; an effect on demand was not significant in Austria.
- Sections without ratios (such as A, B, D, E, K, O to S) or without demography in `economy2.toml` have no failing firms; named firms there follow their cell.

**Employment** follows the output of the cell: elasticity 0.17, 59 % of the way in a quarter (own regression on the quarterly accounts 1995 to 2026).

**Builders** (`Model::builder`): the list of works names the company that builds, "(simulated)". It is drawn once for a work from `builders.csv`: companies with at least two awards for civil engineering (procurement codes 4511, 4512, 4522, 4523, 4524) in the sample of open award
notices, weighted by the number of awards. The table is small (the sample has about 1,770 awards) and not a market share. The choice has no effect on cost, time or the firm. Only names with the legal form of a corporation are used, so that no person is named; the switch to
generated names applies here too. Other open links between firms are not used.

## 6b. Links between firms (`chains.rs`)

A **synthetic** network of the large firms, drawn from the seed of the campaign; no open source names the suppliers of Austrian firms (entry 2026-12-25-04). It is not saved.

- **Nodes**: the named firms, and for every product the enterprises with 250 and more persons that the named ones leave (`firm_sizes.csv` from Eurostat `sbs_sc_ovw`), with sizes by rank (`chains.size_exponent`) and a state drawn by the
  output of the product. Their names are generated. All other firms are the rest of their cell.
- **Links**: a node buys `chains.supplier_share` of every critical input that can be stored from one main supplier, drawn by the trade share of the supplier's state and its size (`chains.degree_on_size`). A supplier sells to its
  customers no more than its part of the sales of its cell to their state. Electricity and water have no links.
- **A failure** (`Network::expand`): the failed firm becomes a state of its own with its part of the cell, its customers likewise; the customers buy the share of the link from it and all others what is left of its sales. Every sum
  of the regional table stays, so with nobody closed the solver loses nothing. `shock.rs` then runs on the larger table with all its rules, and `Expansion::collapse` adds the result up to the cells: cause `FIRM` for the firm's
  own closed capacity, `Loss::firms` for the deliveries that its customers miss ("Of these, from the failed firm ..." on the page Why).
- **In the campaign** (`chains.enabled`, on with the firm network): a named firm that fails in the firm layer is closed by `1 - takeover_share`, opens with `recovery_per_quarter` and is followed while `least_closure` of it is closed; at most
  `firms_at_once` firms, one per product. Its own lost output stays with the firm layer. Without a failed named firm the solver of the cells runs, to the last bit.
- **For a stock market**: `Model::network(seed)`, `Network::sales(node)` and `purchases(node)` (counterparts with million EUR a year), `chains::failure` (loss by cell and cause of a closure of a firm, and the share of a season that every
  customer loses), `Model::node_name`. The switch `firms.names = "generated"` covers the named firms here as everywhere.
- **Result**: with the stocks and the change of suppliers of the solver the failure of a firm costs what the same closure of its cell costs while its customers buy less than about four fifths of an input from it; above that the loss
  rises steeply (factor 1.3 at 0.85, 3.5 at 1.0; Diem et al. 2024 find 1.24). The share is not measured; the coupling is on all the same by the decision of the owner (entry 2026-12-26-22).
- **Speed of the links** (`chains.slow_links`, on with the firm network): the customers with a link to the failed firm move orders away from it at `chains.link_change_per_week` (0.0122: half of the supply links between firms are gone after 13 months,
  Reisch et al. 2026) and not at `shocks.supplier_change_per_week`; all other buyers and the return to a supplier keep the speed of the states (`Baseline::change`, empty on the table of the states). Result (entry 2026-12-25-05):
  the factor stays 0.99 up to a share of 0.65 at every speed; the steep rise only moves from a share of about 0.8 to about 0.7 (1.09 at 0.7, 1.43 at 0.75, 2.20 at 0.85). Its place is set by the stock of the input
  (`shocks.stock_days`): with 15 days it lies below a share of 0.5, with 60 days above 0.95. A single share and a single stock for all links make the result a step; with shares by link (below) it is smooth.
- **Shares by link** (`chains.share_by_link`, on with the firm network): every link draws its share from a beta distribution with the median 0.028 and the mean 0.22 of the share of a supplier in its buyer's purchases from the supplier's sector
  (`chains.share_alpha`, `share_beta`; Dhyne, Kikkawa and Magerman 2022, Belgium). On the table of a failure the customers of a state are followed in `chains.share_classes` groups by share. Result (entry 2026-12-25-06, seeds 1 to
  5): the factor is a smooth function of the mean share; at the published values the 40 largest firms cost 1.10 to 1.18 times the same closure of their cells in sum (1.15 to 1.25 with `slow_links`), 1.21 (1.34) in the mean
  of the firms, 1.01 to 1.06 for the median firm and up to 6.6 for single ones. Diem et al. (2024) find 1.24, which was not used. The factor still moves with `shocks.stock_days`: 1.4 at 20 days, 1.0 at 45.
- **As one set** (`firm_network = true` in the table of the region, section 1): `enabled`, `share_by_link`, `slow_links` and `capacity_bound`. Without the capacity bound, in twelve campaigns of Austria to 2100 (entry 2026-12-25-07) the set changes almost nothing:
  a failed firm is closed by 0.3 in the solver, and with stocks of 30 days none of the 40 largest firms then lets a customer miss deliveries in twelve seasons, on any of three seeds. `takeover_share` (0.7) is game design, so
  the takeover at once is what removes the effect, not a measurement.
- **Capacity bound** (`chains.capacity_bound`, on with the firm network): a failed named firm is either continued or closed as a whole (`chains::liquidated`, a draw by campaign, firm and generation; `1 - takeover_share` of the failures close). A continued
  firm closes nothing in the solver. A closed one opens again at `recovery_per_quarter`, and its competitors take over what `shocks.spare_capacity` and the speed of the links allow. The firm layer books the same case (`Firms::step_with`): the group of a closed firm loses the value added of the firm (`Firms::named_value`), the group of a continued one
  nothing; the failures of the sample keep the mean `1 - takeover_share`. The solver leaves the closed capacity of the firm itself out and adds what its customers lose and its competitors take over. With a firm closed as a whole 22 to 25 of the 40 largest firms let customers miss deliveries, and the country loses 4.8 to 4.9 times the value added of the firm in a season
  over three years (1.16 with the closure by 0.3), at most 0.19 % of the value added of a year in the first year (example, section "A failure followed for twelve seasons"). The share that closes is not calibrated: about three
  quarters of bankrupt Swedish firms were sold as going concerns (Thorburn 2000), which is close to `takeover_share`, a value of game design.
- **Cost with every switch on**: a loss season with one failed firm followed 4.1 to 5.0 ms (9.7 ms at most), with two 6.9 to 8.1 ms (14.5 ms at most); a season without a loss does not change.

## 6a. Industrial water (`water.rs`)

Water per unit of output changes by `trend` percent a year at the start of the projection and fades to `long_run_trend`: `ln w(t) = L t + (T + z S - L)(1 - e^(-k t)) / k`, `k = ln 2 / half_life_years`; `z` is drawn once for a campaign.

| Parameter | Value | Status |
|---|---|---|
| trend, % a year | food -0.8, textiles -3.1, paper -4.1, chemicals, refining and pharmaceuticals -3.3, metals -2.4, others -2.6 | measured: median of 5 to 7 countries, 2000 to 2024 |
| spread between campaigns `S` | 1.0 points | measured: spread of the countries |
| long-run trend `L` | -1.0 | published: Water Futures and Solutions, rich countries, scenario SSP2 (range 0.3 to 1.2) |
| half life | 20 years | game design; the record shows no fading yet |

Result: 0.87 of today's industrial water in 2050 (0.59 to 1.18). "Wasserschatz Oesterreichs" expects an about constant use (1.01). Test and comparison with the Austrian series: validation entry "water per unit of industrial output".
This factor acts on the public supply of services and small industry. The large volume, the own water of the works, has its own table
(`water-use.md`, Works); an earlier entry (2026-12-23-14) said the demand tables hold it, but they held zero.

## 7. Validation

Entry: `docs/validation.md`, 2026-12-23, "Economic model in Rust". The backtest repeats the prototype; the shadow follows the record with the growth of the euro area given, so it is a test of the domestic equations and not a forecast.

Reference campaigns of Austria with the model on, the hourly balance and outages: entries of 2026-12-23, "reference campaigns with the model on", "costs of the water fund follow wages, building prices and the age of the networks" and "causes of losses and outages of electricity and water". The score references of the grades, measured with the default configuration, are in `modes.md`, "Grades" (entry 2026-12-27-22).

## 8. Couplings and record

Until the last recorded quarter (2026Q3) the euro area follows the record and nothing is drawn. In the record and in the official forecast to 2027 the model is a **shadow**: computed, reported and saved, but no result of the
game changes (test `shadow_changes_nothing_on_the_record`). From the first projection year of `gdp.csv` (2028) these switches of `[couplings]` apply:

| Switch | Effect |
|---|---|
| `gdp` | GDP = series x population and capital links x trend factor x exp(gap - offset) x (1 - loss) x (1 + firms). The offset is the gap at the start of the projection, which the official forecast already contains; it fades with the correction |
| `shocks` | the solver replaces the national output gaps |
| `firms` | failures and entry move GDP |
| `industrial_water` | industrial demand x output of the water-using industries x their water per unit (section 6a), weights by product from German data |
| `works_water` | **off**: the own water of industry and power stations would follow output and thermal generation (`economy2/works.rs`); the link failed its test on held-out years (`docs/research/industrial-water.md`), so it is a shadow in the supply window |
| `electricity` | the hourly electricity balance, when it runs, takes `electricity_gwh`: demand of the energy step x output index of the using cells and consumption; without that balance the figure is only reported |
| `prices` | cost not covered by prices acts on the firms, inflation on the interest rate |
| `water_fund` | the levy follows the simulated GDP |
| `water_costs` | the unit costs of the water fund follow wages and prices (section 5b) |
| `work_costs` | the player's own works follow the same prices (section 5c; needs `water_costs`) |
| `migration`, `employment` | the net migration (`population_path.rs`) follows the growth over four seasons, or jobs |
| `transport` | closed roads, railways and river sections (section 5d) |
| `passengers` | travel of people on the same lines (section 5e); **off** |

**Electricity.** The energy step runs before this model, which needs its price. `SeasonDrivers::demand_gwh` is therefore the consumption of the season times the output index of the season before (`economy2::electricity_factor`).
The balance without the levers of the player uses the same demand, so the emission change that the climate layer sees remains that of the levers. With either model off nothing changes.

**Trend.** `trend_source = "gdp_series"` keeps the 1.24 % a year of `gdp.csv`. `"ageing_report"`, the default, takes the potential growth of the Ageing Report 2027 (0.66 % in 2026, 0.86 % in 2080); the fall of the population that the report already contains is then not counted a second time
in the population link.

**API**: `treasury()["economy"]`, `economy_detail()`, `economy_firms()`, `economy_world(count)`, `economy_fan(years)` (`economy2_api.rs`) and the views of the window, `economy_on()`, `economy_season()`, `economy_places()`, `economy_unit_states()`, `economy_exposure(units)` (`economy2_view_api.rs`, from `economy2/view.rs`); all empty with the model off. The fan shows 200 paths from the present state with seeds of their own and changes nothing of the campaign.

**Save**: `CountryState::economy2` holds the cycle, levels, cost levels, stocks, firms and the stream of random numbers; a loaded campaign continues bit for bit. The field is absent with the model off. The closed lines (`State::transport`) are in it. Losses with fewer causes, from older saves, are read.
`RunSetup::economy` says whether the run has the model. It is written only when it has, so a save without the entry, such as every save made before 2026-12-25 without the model, goes on without it (`save.md`, section 1).

## 8a. Window

`frontend/scripts/economy.gd`, opened by **Economy** in the tray World. It reads; it has no lever and changes nothing in the campaign.

**When it shows.** Only in a game that runs the model, and only for years that its data cover:

- **From 1995 (Austria), the first quarterly accounts** (`cycle_from`): the window opens with the overview: output, output gap, inflation, confidence, demand. Before that the entry in the tray World is grey and its tooltip says why.
- **From 2022, the year of the accounts behind the tables** (`structure_year` in `regions/<region>/economy2.toml`): jobs, losses, the tabs States, Industries, Trade and Firms, the lines on the economy in the build panel and the Supply window, and the
  pages `loss`. The model computes them for earlier years too, with the industries of 2022 scaled to the output of the year; as figures of 1950 they would be wrong (4.7 million jobs).
- Trade keeps the deliveries of 2022 in every later year and says so.

**On the record.** From 1995 to 2027 the swings are an estimate beside the
record; the first line says that they change nothing in the game. From 2028 on it says that the economy is simulated.

| Tab | Content | Source |
|---|---|---|
| Overview | State in one line, economic output, output gap, jobs, inflation, lost output with its causes; charts of the output gap with the fan, confidence and demand; folded: inflation, wages, interest and unemployment, jobs | `economy_season()` once a season, `economy_fan(15)` from 2027 on |
| States | Sortable table: value added, jobs, output against its trend, loss with main cause and Why; colours for the map; a click on a state opens its industries | `economy_places()`, `economy_unit_states()` |
| Industries | Largest losses with Why (`loss:<cell>`), table by section with its industries, share of the industrial water | `economy_places()` |
| Trade | Map and table of the deliveries between the states and with the groups of partners abroad, for all products or one section; who lost output and through which cause; the largest suppliers and buyers of an industry with their losses; links of single firms, only with `chains.enabled` (`trade.gd`, `trade_map.gd`) | `economy_trade()`, `economy_links()`, `economy_chain_losses()`, `economy_firm_links()` |
| Travel this season | Journeys and person-km by car, railway and other public transport against the same season a year before; hours lost by dense roads, closed lines, slow lines and broken rails in one bar; the five lines with the largest loss, each leading to its place on the map (`frontend/scripts/travel.gd`, section 5e); in a game with the flat-rate tickets also those (`tickets.gd`). Without the coupling `passengers` one line says that the game does not simulate it. Without the model of the tickets the recorded ones follow as history (`ticket_history.gd`) | `economy_travel()`, `economy_travel_lines()`, `economy_travel_change()`, `economy_ticket_history()` |
| Firms | Failed firms of the season and before, insolvency and birth rates by section, named firms with search and filters | `economy_firms()`, `economy_detail()` |
| Market | Only with the share market (`market.md`, section 5): index with its record and the fan, what moved it, the news of a chosen season with their attention, valuation, dividends, sectors, listed firms with what moved each and a link to the tab Firms | `market_season()`, `market_history()`, `market_firms()`, `market_fan(15)`, `market_news(ago)` |

- **History.** The front end keeps `economy_season()` and the failed firms of every season and saves them in its part of the save, only with the model on. A campaign that is loaded from an older save starts its history anew.
- **Cost.** Each result is read once a season and kept. The fan is computed only when the overview is opened.
- **Fan.** 200 paths from today on, as a band of 9 in 10 and one of half of the paths. The text beside it says that it is a spread and that decisions, floods and shortages of the player are not in it.
- **Losses.** The model names no cell with a very small loss, and firms elsewhere can gain orders. The tables name that rest in a line, so that the sum is the loss of the country.
- **Jobs** are those of 2022 moved with the output (section 10); the tooltip says so.
- **Real firms** always carry "(simulated)", a note above the list says that their fate is drawn, and no equity or cash of a real firm is shown (the API does not give them). Invented firms show both in the tooltip.
- **Map.** Value added, jobs and loss by state through `views.set_find`, as in a search for regions. A unit belongs to the state with most of its workplaces. The last one to colour the map wins: a search ends the colours of the window and the other way round.

**Tab Trade.**

- **Years.** The deliveries are the table of 2022 in every year, and the figures say so; value added and losses of a season are at the level of the year of the game.
- **The two losses.** The headline gives the lost output of the country through all causes and the part of it that the supply chains passed on (missing deliveries, imports and orders). The red figures on the map are the first one by state.
- **What the bands are.** Deliveries of the undisturbed year of the table in million EUR a year, as wide as their value, with the head at the buyer. They do not change with the season; the losses are those of the season. For all states together the map draws the
  largest flows only and says which share that is; a click on a state draws all of its own. States stand at the middle of their units when the package has units in all of them (the whole country), otherwise on a circle.
- **Honesty.** One line says that nobody measures the trade between the states and that two published estimates disagree (section 2a: 80 % and about 63 % from the own state), beside the value of the game (60 %). Another one says that the imports of final demand are in no table.
- **Causes.** A missing delivery names the supplier with the largest part of it; when a failed firm carries at least half of that part, the cell says "Supplier ... (simulated) failed". With the present takeover of 70 % this hardly ever happens (entry 2026-12-25-23). Why opens `loss:<cell>` where the page exists.
- **Firms.** The links are synthetic (section 6b), so the part appears only when failures pass through them, under "(simulated)" and a note. A linked firm has its name of today, a failed one the name before its successor; the switch `firms.names` holds here too.

**Water decisions.** The build panel names what is at stake where a work is planned (`economy_exposure`): the output that a missing percent of water stops in the state in a season, its three most exposed industries, what missing water or floods cost there last season, and for flood works the output lost per flood damage.
This is the rule of the loss model (section 5), not the effect of the work. That effect is in the preview, which plays the next four seasons with and without the work and shows lost output and value added of the state and of the country (`actions.md`, "With and without the work"; section 8c). The Supply window says what missing water cost, with links to the causes and the states.

**Room for more.** `TABS` in `economy.gd` takes further tabs. The tab "Market" exists only when the game also runs the share market and its record has begun (`tabs()`); it is described in `market.md`, section 5. A step of the guided tour would come after the one about the Supply window: open World, Economy, and read the line on lost output.

Checks: `economy_checks.gd` (package without tables, refused by the player, on) and `economy_language_checks.gd` with the cases in `economy_window_checks.gd`, without and with the share market (`UPSTREAM_MARKET_CHECK=on`, after `market_fixture.py`), on the invented tables of `frontend/tools/economy_fixture.py`.

## 8b. Views of the supply chains (`chain_view.rs`, `trade_view.rs`)

Read-only accessors. The tab Trade reads `product_sections`, `state_flows`, `partner_groups`, `foreign_flows`, `suppliers_of`, `buyers_of` and `firm_links` through
`sim/upstream-godot/src/economy2_trade_api.rs`; the share market reads `link_losses`. The others have no screen yet.

| Accessor | Content |
|---|---|
| `Model::product_sections`, `state_flows(section)` | Deliveries between the states in the table, million EUR a year, `[from * states + to]`, for one section of products or all |
| `Model::partner_groups`, `import_dependence` | Imports that industries use by product: million EUR, share of all inputs of the product, critical or not, shares of the groups of partners |
| `Model::export_shares` | Share of the exports of a product by group of partners |
| `Model::firm_links(state, firm)` | Customers and main suppliers of a named firm in the network of the campaign: node, name, whether the name is generated, cell, million EUR a year. Every link is synthetic |
| `Model::link_losses(report)` | For the share market (`market::step`, `LinkLoss`): what the failure of a counterpart costs a named firm in the season, log points; empty with the firm network off |
| `Model::failed_counterpart(state, firm)` | A failed supplier or customer of a named firm that is still closed, for the cause of an insolvency in the news (`news::Cause`); `None` with the firm network off |
| `Model::lost_orders(state, firm, customer)` | Share of the output of a firm that the closed part of a customer bought over a link |
| `Model::followed(state)` | The failed firms that are closed in the network: node, closed share, output of the firm over that of the country |
| `Model::loss_without(state, firm, supplier)` | Share of the output of a season that the firm loses when the supplier is closed for it |

| `Model::foreign_flows(section)` | Imports that the industries of a state use by group of partners, and exports by state and group, million EUR a year |
| `Model::suppliers_of(state, product)`, `buyers_of(state, product)` | Every supplier and buyer of an industry of a state or of all states: an industry of a state, a product or a sale abroad by group of partners, final demand of a state; million EUR a year, and for a supplier whether the industry stops without it |

The losses by cell, supplier and failed firm are in `Report::losses` (`Losses::links`, `Losses::firms`) and `view.rs`.

## 8c. The effect of a planned work or law (`effect.rs`)

The preview "with and without the work" (`actions.md`) is the second run of the seasons. Method, sizes, noise, limits and decisions: `docs/research/work-economy.md`.

| Accessor | Content |
|---|---|
| `start_trial(kind, params)` | The preview of a work as finished; with `as_ordered` true in `params` as ordered now, with its building time and cost |
| `start_law_trial(id, level, choice)` | The same for a law, in force and obeyed from the first day; rows of the country only |
| `trial_state()["law"]` | Whether the preview is about a law. There is one preview at a time |
| `trial_state()["gdp_parts"]` | Only with the economic model: difference of the output of the country, million EUR a year, one value per course of the weather. `total` = `capital` (the building itself as public water capital) + `season` (losses of the seasons played) + `aftermath` (lasting losses of floods and shortages) + `other`. All zero before the projection |
| `effect::Factors`, `effect::Parts` | The factors of the output of a season and the split of a difference, in Rust; `trial::Outcome::gdp_parts` holds it by course and season |

The build panel shows the output of the country when the work moves it by 0.1 million EUR a year, and under it the part `capital`. The window of the laws shows the same table under the water preview, only in games with the model. The other parts have no row yet.

## 9. Parameters

Every value is in `regions/common/economy2.toml` with its status (`measured`, `published`, `estimated`, `game design`) and source; `[replace]` in the table of the region changes any of them. The status of the most important ones:

| Value | Status |
|---|---|
| coefficients, GDP weights, residuals, regional accounts, employment elasticity, water weights and trends by product, pass-through, consumer prices and wages (section 5a), prices of construction and materials for the water fund (section 5b) | measured |
| insolvency thresholds in kind, class of inputs that cannot be stored | published |
| location quotient, refill of capital, thresholds in size, quality loadings, stocks, spare capacity, effect of growth on entry, efficiency of the water utilities | estimated |
| gap correction, crisis interval, trend source, takeover, entrant size, start of named firms, fading of the water trend, import replacement, change of suppliers | game design |

## 10. Limits

- The trade between the states is checked against two published estimates that disagree, not against a measurement; by product it is weak (section 2a). The sizes of most foreign subsidiaries and the behaviour of named firms have no check against data.
- The structure of 2022 holds to 2100: no technical change, no new industries. The number of jobs is the employment of 2022 times its deviation from the trend in every year.
- A slump like 2020 is not among the shocks.
- Named real firms can fail in the simulation, for example Österreichische Post in 2068 in a campaign with seed 1. The interface marks every real name "(simulated)" and gives no reason for the failure, but the sentence still names a real company. This belongs to flag 26 of
  `CREDITS.md`: before a public release the owner decides between real and generated names (`firms.names = "generated"`).
- A closure of imports hits every user of the product alike and after the stocks at once; the record of 2021 (vehicles down, electronics up) is not reproduced, and the size and frequency of closures are not estimated (section 3c). Imports for final demand do not fall with a closure. The partner shares of imports and exports are those of the country in every state.
- Firm-to-firm links are synthetic (section 6b; on for Austria since entry 2026-12-26-22): no open source holds supplier links of Austrian firms, and the share of an input that a firm buys from one supplier, on which the effect of a single failure depends, is not measured. A table by sector understates that effect (Diem et al. 2022, 2024); the solver with stocks and a change of suppliers shows it only above a share of about four fifths, and with a change of suppliers as slow as the turnover of links between firms above about two thirds (`chains.slow_links`). The time a firm needs to replace a failed supplier has no reviewed source, and the stock of an input is one value for all goods: stocks by industry exist (`shocks.stock_by_product`) but cannot be used without knowing which inputs stop an industry, and with shares by link the factor of a single failure runs from 1.4 to 1.0 between 20 and 45 days of stock. One failed firm per product is followed.

## 11. Decisions of 2026-12-23 and phase 2

Built in phase 1: one seeded path per campaign with a fan of 200 paths; the trend of the Ageing Report as the default of the model; a gap correction of 4 % a quarter; crises with a random waiting time; no cap on
losses; real names that may fail, labelled as simulated, with the switch to generated names. The measured weak effect of consumer confidence stays as it is.

Open for phase 2:

1. **Crises and cycles.** Done, section 3a: no fixed cycle, waits without memory.
2. **Prices.** Done, section 5a; no effect on demand passed the test.
3. **States.** Done, section 4a. Not used: monthly employment by state, construction and exports by state.
4. **Attribution of losses.** Done, section 5.
5. **Electricity and water shortages.** The solver takes them (section 5). Large outages of the grid arrive through `SeasonSummary::power_closed` (`outage.md`), with ride-through and restart hours by industry; a failure of the water supply arrives as a shortage of the units.
6. **Firmenbuch.** Fetcher done (`pipeline/economy_download.py`, folder `economy-firmenbuch`), not yet run: it needs the key of JustizOnline in the environment variable `UPSTREAM_FIRMENBUCH_KEY` and is skipped without it. Address, header
   (`X-API-KEY`) and messages follow the interface description 1.3 of the Ministry of Justice (public at JustizOnline, "Informationsweiterverwendung", API documentation). It keeps the figures of the newest annual accounts in XML of the named firms and drops everything
   about persons. Which figures the accounts name is known only after the first run; the model does not read them yet.
7. **Links between firms.** Done for the player's projects, section 6.
8. **Industrial water.** Done, section 6a.
9. **Foreign demand by partner.** Done, section 3b: groups of partners and companies of the world; no split of the exports by partner. The OECD tables stay offline, for validation only.
10. **Balance.** Measured twice (validation entries "reference campaigns with the model on" and "costs of the water fund follow wages, building prices and the age of the networks"): the scores hardly change. The mandatory costs now follow their drivers (section 5b); a passive player still gains a surplus. Open: the efficiency of the utilities, and the prices of the player's own works. The score references were measured with the default, model on, on 2026-12-27 (entry 2026-12-27-22); a run with the model off is graded against them as well, and was not measured.
