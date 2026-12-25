# 2026-12-25: Economic model: foreign links by partner and product, closed imports against three episodes


Command: `cargo run --release -p upstream-game --example economy2_foreign -- regions/austria regions/common <inputs> <package>`; inputs by `pipeline/chains_tables.py` (`io_imports.csv`, `partner_imports.csv`, `industry_output.csv`). Code `economy2/foreign.rs`, the weekly loop of `shock.rs`, rules `[foreign]` and `shocks.foreign_replacement`. Log `data/logs/chains/foreign.log`.

**What is new.** The package holds the imports of every product per unit of output of the using industry (imports of the input-output table of 2022, Eurostat `naio_10_cp1700`) and the shares of five groups of partners (euro area, other Europe, North America, East Asia, others) in the imports and exports of a product (Comext, mean of the last three years; services take the shares of all goods). A disturbance of `shock.rs` can close a share of the imports of a product from a group and a share of the demand of a group. Imported inputs then have stocks of their own (30 days); an industry whose scarcest critical input is an import is limited by it, and its loss has the cause "missing imports", by imported product.

**Dependence (2022).** Industries use imported inputs of 170 billion EUR against 331 billion EUR of domestic ones. Largest: chemicals (C20) 18.0 billion EUR, 88 % of all chemical inputs, 72 % of them from the euro area; basic metals 15.8 (68 %); mining products (B: crude oil, gas, ores) 12.9, 89 % imported, of which 51 % other Europe, 36 % others, 8 % euro area; machinery 11.0; computers and electronics (C26) 6.5, 88 % imported, 28 % from East Asia. Largest single links, percent of the output of the user: mining products in refineries 48, basic metals in furniture and other goods 28, chemicals in plastics 25, machinery in vehicles 17. Exports of a state to a group, percent of its output: euro area 10 (Vienna, Burgenland) to 19 (Upper Austria), other Europe 4 to 9, North America 1 to 2.5, East Asia 1 to 2. The shares by partner are those of the country for every state; no source gives them by state.

**Check 1: unchanged without a closure.** Test `imports_matter_only_while_some_are_closed`: with the foreign tables and nothing closed abroad the losses of a flood are equal to the last bit to those without the tables; with a closure the parts add up to the loss and the part of the imports is named by product; after it the state of the solver is dropped. The tables of the package that existed before are byte-identical.

**Check 2: a published study.** The Complexity Science Hub (Pichler, Hurt, Reisch, Stangl and Thurner, "Austria without Russian natural gas?", 24 May 2022, table 1) finds for a stop of Russian gas a direct shock to industry of 1.1 % (with European cooperation) and 5.6 % (without) of gross output, and 1.9 % and 9.1 % after two months with their model of 63 industries. The same direct shocks spread evenly over mining, manufacturing, utilities and construction give here 1.12 % and 6.91 % in the season (ratios 1.01 and 1.23 against 1.73 and 1.62 of the study); concentrated on paper, chemicals, minerals and metals 1.13 % and 15.3 %. The solver spreads small shocks less than the study (spare capacity of 5 % and stocks of 30 days absorb them) and a large concentrated one more. As closed imports of mining products from all groups for four seasons: 10 % closed 0.25 % of gross output, 20 % 4.4 %, 30 % 9.7 %, 50 % 21.1 %. The study gives 9.1 % for an aggregate gas shock of 36.6 %; the orders of magnitude agree, the definitions do not (gas there, all mining products here).

**Check 3: three episodes, output of 19 manufacturing divisions** (Eurostat `sts_inpr_q`, annual means, logarithmic change times 100, weighted by value added). Reference is what the model does today: the recorded change of consumption, investment, government and exports passed through the table of 2022. No parameter is fitted on an episode; the size of a closure is not known, so three sizes are shown.

| Episode | Manufacturing, record | Reference | Error of the reference (without the means) | r |
|---|---|---|---|---|
| 2008 to 2009 | -12.9 | -12.2 | 8.9 (8.8) | 0.56 |
| 2019 to 2021 | 2.9 | -1.7 | 10.8 (9.7) | -0.01 |
| 2021 to 2023 | 4.4 | 7.5 | 11.2 (10.8) | 0.17 |

| With imports missing for four seasons | Error (without the means) | r | Watched division: model, record |
|---|---|---|---|
| 2019 to 2021, electronics from East Asia, 30 % | 10.8 (9.7) | -0.01 | vehicles -2.1, -11.5 |
| 50 % | 12.4 (10.2) | -0.24 | -6.1, -11.5 |
| 80 % | 16.1 (11.4) | -0.22 | -12.7, -11.5 |
| 2021 to 2023, mining products from all groups, 10 % | 11.0 (10.6) | 0.27 | chemicals 8.0, -6.4 |
| 20 % | 10.3 (10.1) | 0.44 | 0.3, -6.4 |
| 30 % | 12.4 (9.9) | 0.44 | -8.1, -6.4 |

**Reading.** In 2009 demand through the table explains the level and half of the pattern; no import was closed. In 2021 the closure does not help: up to 30 % missing the stocks carry the year, above it every user of electronics falls together, while the record shows a fall of vehicles (-12) next to a rise of electronics, machinery and metal goods; a table of 64 products cannot tell the chips of vehicles from other electronics. In 2022 and 2023 a closure of 20 % of the mining imports lowers the error from 11.2 to 10.3 and raises the correlation from 0.17 to 0.44, with the size chosen after the fact; the record is a price episode (gas was dear, not rationed), which the price module covers, and the solver hits every user of mining products alike (8.4 % at 20 %).

**Decision.** The closure of imports is an input of `shock.rs` and stays available (`Disturbance::foreign`). The seeded event of the projection (`foreign.events`: chance of 1 in 15 years per year, 30 % of the imports of a drawn good from a drawn group for four seasons) is built, tested (`seeded_closures_come_at_their_rate_and_only_with_the_switch`) and **off**: two episodes give no frequency beyond an order of magnitude, the size cannot be estimated from the record, and in one of the two episodes the closure makes the fit worse. The split of export demand by partner and product is not repeated (entry 2026-12-23-16: no stable gain); the export shares by product and group are in the package for the exposure figures only, and `Closure::demand` lowers the export demand of a group for a scenario.

**Not checked.** Imports by month and partner (Comext monthly; the bulk call ran into a timeout of the service), which would give the size of a closure from the record. Whether the imports of the table that go to final demand should fall with a closure (they do not). Saves made with the model on before this change hold six causes per cell and are not read any more (eight now).
