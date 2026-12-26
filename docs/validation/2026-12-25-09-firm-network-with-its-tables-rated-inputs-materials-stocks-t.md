# 2026-12-25: Firm network with its tables: rated inputs, materials stocks, the stock below a week, the autumn of 2084, campaigns

Commands: `cargo run --release -p upstream-game --example economy2_chains -- regions/austria regions/common <package> <seed>` (sections "Rated inputs and materials stocks" and "Loss of the cells by cause and losing industry", seeds 1 to 3); `modes_run <package> campaign:2100 passive|steady <seed>` with `UPSTREAM_RUNS_ECONOMY`, seeds 1 to 3, one thread, three runs at once. Branch `game/chains-5`; the campaigns on its merge with main d777b289.

**Questions.** (1) Entry 2026-12-25-06: with the stocks by industry (`shocks.stock_by_product`) every loss grew about 300 times. Entry 2026-12-25-08 proposed ratings of critical inputs and stocks of materials as the cure. Do they remove the growth, and what was it? (2) Entry 2026-12-25-07: in passive campaigns potential output differed by 0.7 % in the autumn of 2084 although the firm network changed almost nothing. Where does that come from? (3) Does the firm network with these tables hold in campaigns to 2100, and should it be default content of the economic model?

## 1. The 300-fold growth

**Two new rules, both off.** `shocks.critical_by_rating`: a good or energy above `critical_share` stops an industry only where `shocks.input_ratings` rates it critical (232 pairs rated 1, 123 rated 0.5, for 55 industries; ratings of IHS Markit analysts in the reproduction package of Pichler et al. 2022, Zenodo 7113762, CC BY 4.0). `shocks.stock_by_materials`: a manufacturing industry holds its inputs for the days that its stock of materials lasts (`shocks.materials_days_by_product`; U.S. Census Bureau, Annual Survey of Manufactures 2021, years 2018 and 2019, public domain): 8.0 days (C19), 15.6 (C29), 18.8 (C10-12), 28 to 37 (C16, C17, C18, C20, C22, C24, C30), 42 to 58 (C13-15, C23, C25, C26, C27, C28, C31_32), 67.2 (C21). C33 has no manufacturing industry in NAICS and keeps the other rules.

**Result before any other change: the growth was not gone.** Sum of the losses of the cells over the 40 largest firms with customers, each closed in its cell for a season, four seasons, million EUR, seed 1 (seeds 2 and 3 within 0.1 %):

| Rules | Loss | Over the rule of 30 days |
|---|---|---|
| Stock of 30 days for all (the default) | 1,577 | 1 |
| Stocks by product | 468,079 | 297 |
| Stocks by product, rated inputs | 249,486 | 158 |
| Stocks by product, rated inputs, materials stocks | 249,903 | 158 |

The ratings halved the loss, and the materials stocks changed nothing. Of the remaining 249,486 million EUR, 135,484 were lost in health care (Q86), 64,085 in land transport (H49) and 27,868 in residential care (Q87_88): industries with stocks of 1.9 to 4.2 days.

**Cause: the length of the step.** The solver steps in weeks, and an industry makes in a week at most what its stock of a critical input holds at the start of the week (`x = min(capacity, demand, stock x normal output)`, `shock.rs`). A stock of 2.1 days is 0.3 weeks, so health care made 30 % of its output with every delivery on time, in every season in which the solver ran at all. A calm season showed nothing, because the solver does not run without a disturbance. 20 of the 61 industries of `stock_days_by_product` hold less than seven days. The model of Pichler et al., from which the measure comes, steps in days and its smallest stock is 1.2 days, so it has no such case (`code/model_functions.R` of the package: `S_tar = n x Z`, production limited by the stock of the day).

**Fix.** A stock below one week counts as one week (`Baseline::new` and `Baseline::stocks`). An industry with two days of stock then goes on for a week after its deliveries stop, in place of two days: an error of at most one step. The stock of the rule (30 days) is unchanged to the last bit. Test `rated_inputs_and_materials_stocks_narrow_the_rules_of_the_solver`.

**Result with the fix**, the same sums (seeds 1, 2, 3 for the first column of losses; the breakdown is seed 1):

| Rules | Loss of the cells, million EUR | Over the default | Where the loss by missing inputs sits |
|---|---|---|---|
| Stock of 30 days for all (the default) | 1,577 / 1,578 / 1,541 | 1 | none |
| Rated inputs | 1,443 / 1,578 / 1,509 | 0.92 to 1.0 | none |
| Materials stocks | 1,768 / 1,769 / 1,732 | 1.12 | manufacturing with short stocks |
| Materials stocks, rated inputs | 1,634 / 1,769 / 1,700 | 1.04 to 1.12 | the same |
| Stocks by product | 13,140 / 13,186 / 13,010 | 8.3 | Q86 2,247, I 1,185, N80-82 1,020, O 862, P 823 |
| Stocks by product, rated inputs | 3,293 / 3,357 / 3,291 | 2.1 | Q86 1,021, I 376, H49 208, Q87_88 153 |
| Stocks by product, rated inputs, materials stocks | 3,879 / 3,943 / 3,877 | 2.5 | the same and manufacturing |

So the growth of 297 times was to 97 % the step (297 to 8.3), and three quarters of the rest were services that stopped for goods which do not stop them (8.3 to 2.1), as entry 2026-12-25-08 supposed. With the ratings the set of the 40 firms differs slightly, since firms without a critical link to a customer drop out; the direct losses are 1,484 against 1,596 million EUR.

**What remains** with the stocks by product is a loss twice that of the default, most of it in health care with one week of stock. The figure of the Annual Business Survey is days of *turnover* held as stocks, and the solver, like Pichler et al., takes it for days of use of *every input*. For a service whose goods are a small part of its cost this understates the days that its goods last. `stock_by_product` therefore stays off and is not part of the set proposed below; `stock_days_by_product` keeps the status estimated.

**`shocks.stock_days`.** Status now measured: the materials of all manufacturing of the United States lasted 27.4, 29.5, 33.5 and 31.6 days in 2018 to 2021 (entry 2026-12-25-08). It is a figure of another country and of manufacturing, used for all industries.

## 2. The autumn of 2084

In the passive campaigns of entry 2026-12-25-07 potential output with the firm network was 0.69 %, 0.69 % and 0.71 % below the run without it in one autumn (2084 in seeds 1 and 2, 2040 in seed 3), and the difference faded by a factor of 0.65 to 0.70 a season. People, the factor of the economic model on potential output and the output gap were the same in both runs.

The size is that of one rule. A shortage of the water of a sector gives an output gap of `gdp_share x sensitivity x unserved share` (`economy::output_gap`); for agriculture that is 0.10 x 0.7 = 0.07 when the whole demand is unserved. A gap above `shortage_threshold` (0.001) leaves `shortage_scar_share` (0.1) of its excess as a scar on potential output (`links::step_capital`): 0.1 x (0.07 - 0.001) = 0.0069. The scar fades by 95 % in two years, that is by a factor of 0.05^(1/8) = 0.69 a season. Both figures are what the campaigns show. A whole season of irrigation unserved in autumn, when there is almost no irrigation, is the defect that the transport work found: `SeasonSummary::shortage_frac` took a rounding residue of the demand, which no source can serve, for a demand unserved in full (fixed on main in 739e188, entry 2026-12-25-60: demand up to 1e-12 of all water requested, at least a millilitre, is no demand). Whether an autumn has a residue depends on the course of the campaign, so the firm network moved the autumn and did not cause it.

Not a threshold in the water or population coupling of the economic model, and nothing to fix on this branch. The campaigns of section 3 ran on main with the fix (00c2399 and again d777b289): in all six pairs potential output with the firm network stays within 0.009 % of the default in every season, and no season differs by 0.3 % or more.

## 3. Campaigns

Six pairs to 2100 on main d777b289 with the Austria package of main (transport links on, snow on the lines): the default of main against `net`, that is `firm_network = true` (now with `chains.capacity_bound`), `shocks.critical_by_rating` and `shocks.stock_by_materials`. 291 seasons of the economic model each. The same six pairs on main 00c2399 gave the same figures to the digits shown, but for the mean of steady 3 (+0.006 %).

| | passive 1 | passive 2 | passive 3 | steady 1 | steady 2 | steady 3 |
|---|---|---|---|---|---|---|
| Score 2050 and 2100, default and `net` | 48.6, 48.5 both | 50.6, 49.8 both | 49.3, 48.9 both | 57.5, 58.9 both | 57.3, 58.7 both | 57.6, 58.6 both |
| GDP of `net` over the default, mean of the seasons | +0.010 % | +0.013 % | +0.006 % | +0.011 % | +0.011 % | +0.007 % |
| Worst and best season | -0.01 %, +0.18 % | -0.37 %, +0.20 % | -0.11 %, +0.17 % | -0.01 %, +0.18 % | -0.37 %, +0.20 % | -0.10 %, +0.17 % |
| Named firms failed, default and `net` | 65, 65 | 96, 95 | 84, 83 | 67, 67 | 93, 93 | 84, 84 |
| Of them closed as a whole (rises of the closed share) | 13 | 30 | 31 | 14 | 29 | 32 |
| Most closed output of followed firms over that of the country | 0.008 % | 0.73 % | 0.13 % | 0.008 % | 0.73 % | 0.13 % |
| Seasons with deliveries lost to a failed firm | 0 | 3 | 2 | 0 | 3 | 2 |
| Most that a customer loses of a season | 0 | 22.0 % | 10.3 % | 0 | 22.0 % | 10.3 % |
| Sum of these losses over the run, share of one season of the country | 0 | 0.0045 % | 0.0016 % | 0 | 0.0045 % | 0.0016 % |
| Season, mean, default and `net`, ms | 2,661, 2,678 | 3,314, 2,647 | 3,352, 3,315 | 2,358, 2,349 | 2,331, 2,242 | 2,220, 2,220 |

**What a firm case looks like now.** The largest case is a firm with 0.73 % of the output of the country that closes as a whole in spring 2040 (seed 2). Against the default, where the same failure costs its group the mean of 30 %, GDP is 0.37 % lower in that season and 0.30 % in the next, level in the third, and 0.02 to 0.06 % higher for two years after. The firm layer takes the value added of the firm from its group (0.36 % of the value added of the country) and gives it back at `recovery_per_quarter`. In the solver the customers live on their stocks for two seasons; from the third season the competitors deliver more than the firm still misses, 0.24 to 0.26 % of the value added of the country, which is the firm's part and the refill of the stocks of its customers. That the later surplus is the refill is read from the code of the orders (`(stock - store) / refill`), not measured apart. Over the eleven seasons the case costs 0.42 % of the output of a season. A failed firm that is continued costs nothing, where the default books 30 % of it: this is the +0.17 to +0.20 % of the best seasons. Before this branch the firm layer weighed a firm by output; it now takes the value added (`Firms::named_value`), which moved the case by 0.01 points.

**Rated inputs and materials stocks in a campaign.** In the seasons with a direct loss above 0.1 % of output the whole loss is 0.989 to 0.994 times the direct one in the default and 0.992 to 0.999 with the rules: floods and droughts of a season do not exhaust stocks of 8 to 67 days either. The rules matter for the firm cases and for long closures, not for the usual season.

**Run time.** The solver takes 1.35 ms a season without a followed firm and 3.0 or 5.4 ms with one or two (entry 2026-12-25-07). The times of the table are whole seasons with three runs on the machine at once; the two runs of a pair started together but for passive 2, whose default ran beside other runs. The differences, -89 to +17 ms of 2.2 to 3.4 s, are the load and not the network. A campaign to 2100 gains at most about 2 s.

## 4. Recommendation

Make the firm network (`firm_network = true` with `chains.capacity_bound`), `shocks.critical_by_rating` and `shocks.stock_by_materials` default content of the economic model for Austria; leave `shocks.stock_by_product` off.

- Realism. A failed large firm is a case, closed or continued, and no longer 30 % of every failure; the Why page and the news can name it. Which inputs stop an industry comes from published ratings in place of "every good above 0.1 % of the cost", and the stock of a manufacturing industry from a measurement in place of one figure. None of this is tuned to a target; the factor of Diem et al. (1.24) was not used.
- What it is not. The links between the firms are synthetic and their shares are drawn, not measured; the ratings are for the United Kingdom and the stocks for the United States. A customer misses deliveries in 0 to 3 of 291 seasons, so the network shows cases and does not move the country: the mean GDP differs by 0.006 to 0.013 %.
- Scores are unchanged to the first decimal in all six pairs. Run time: about 3 ms of 2.2 to 3.4 s a season.

The default flip is the last commit of the branch; everything before it leaves the default as on main.
