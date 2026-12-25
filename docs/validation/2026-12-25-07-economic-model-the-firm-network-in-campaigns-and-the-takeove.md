# 2026-12-25: Economic model: the firm network in campaigns and the takeover of a failed firm



Command: `data/logs/chains/camp4/run.sh` (twelve campaigns) and `run-liq.sh` (four), each `modes_run <package> campaign:2100 <passive|steady> <seed>` (example of `upstream-godot`) with `UPSTREAM_RUNS_ECONOMY`, evaluation `uv run --no-project --with pandas python -I data/logs/chains/camp4/eval.py`; `cargo run --release -p upstream-game --example economy2_chains -- regions/austria regions/common <package> [seed]`, section "A failure followed for twelve seasons" (logs `data/logs/chains/followed-1.log` to `-3.log`). Code `economy2/mod.rs` (season), `economy2/chains.rs` (`liquidated`, `ChainState::season_with`), `economy2/chain_view.rs` (`followed`, `lost_orders`), `economy2/rules.rs` (`CountryRules::firm_network`), `news/mod.rs` (`Cause`, `counterpart`). Rules `firm_network` of the region, `chains.capacity_bound`, `firms.takeover_share`, `firms.recovery_per_quarter`. Tests `tables_without_a_source_are_refused`, `the_capacity_bound_closes_a_failed_firm_fully`, `the_views_of_the_chains_keep_the_sums_of_the_table`, `an_insolvency_names_the_failed_supplier`, `the_cause_of_an_insolvency_is_german`, `a_loss_of_the_economy_names_the_supplier_that_failed`.

**Question.** Entries 2026-12-25-04 to -06 measured one firm closed as a whole for a season. What does the opt-in set of the firm network (`chains.enabled`, `chains.share_by_link`, `chains.slow_links`; stocks of 30 days) do in whole campaigns of Austria to 2100: how many failures are followed, how large are they, does any result look implausible, and what does a season cost? A second question came from the tab Trade: with the firm network on, no page Why ever named a failed supplier. Is the takeover of 70 % of a failed firm by its competitors at once measured, and does it remove the mechanism?

**Setting.** Austria, package of main with the tables of entry -04, economic model on, seeds 1 to 3, a passive player and the reference strategy `steady`. `base`: no firm network. `set`: the three switches. `liq`: the set through the new switch `firm_network = true` of the region, with `chains.capacity_bound` (below). The model acts from 2028; 291 seasons count.

CAMPAIGN TABLES

**The takeover at once is game design, and it removes the mechanism.** `firms.takeover_share` = 0.7 and `firms.recovery_per_quarter` = 0.15 have the status "game design" and no source. In the campaign a failed firm was therefore closed by 0.3 in the solver. The example follows the 40 largest named firms with customers, one at a time, for twelve seasons at the rate of recovery of the firm layer (opt-in set, seeds 1 to 3):

| Closed share of the firm at the failure | 0.30 (campaign so far) | 0.50 | 0.75 | 1.00 |
|---|---|---|---|---|
| Firms of 40 that let a customer miss deliveries in any season | 0, 0, 0 | 0, 0, 0 | 14, 14, 12 | 25, 22, 24 |
| Seasons of 480 with such a loss | 0, 0, 0 | 0, 0, 0 | 28, 25, 22 | 76, 67, 69 |
| Loss of the country with the firm itself, in value added of the firm in one season: mean of the firms | 1.16, 1.16, 1.16 | 2.07, 2.06, 2.07 | 3.28, 3.25, 3.29 | 4.89, 4.77, 4.91 |
| most | 1.59, 1.62, 1.62 | 2.70, 2.74, 2.75 | 4.23, 4.20, 5.20 | 8.58, 6.94, 12.45 |
| Of it outside the firm (competitors gain, customers lose): mean | -0.55, -0.56, -0.56 | -0.79, -0.80, -0.79 | -1.01, -1.04, -1.00 | -0.83, -0.95, -0.80 |
| most | -0.13, -0.10, -0.10 | -0.16, -0.12, -0.11 | -0.06, -0.09, 0.92 | 2.86, 1.23, 6.73 |
| Loss in the first year over the value added of the country in a year: mean | 0.008 % | 0.013 % | 0.020 to 0.021 % | 0.030 to 0.031 % |
| most | 0.048 % | 0.082 % | 0.127 % | 0.174 to 0.188 % |

With 0.3 and with 0.5 of the firm closed the stocks of 30 days and the change of suppliers cover every customer of every firm for three years: the mechanism of entries -04 to -06 does not occur. It begins when about three quarters of a firm close. The finding of the tab Trade is confirmed and explained.

**What the literature gives.**

| Source | What was read | Figure |
|---|---|---|
| Carvalho, Nirei, Saito and Tahbaz-Salehi (2021), Supply chain disruptions: evidence from the Great East Japan Earthquake, Quarterly Journal of Economics 136(2), 1255 to 1321 | First six pages of the authors' copy of the published article | In the year after the earthquake the growth of sales of firms with a supplier in the disaster area was 3.8 percentage points lower, of firms with a customer there 3.1 points; the customers of those customers still lost 2.8 points, the suppliers of the suppliers 2.1 |
| Barrot and Sauvagnat (2016), Input specificity and the propagation of idiosyncratic shocks in production networks, Quarterly Journal of Economics 131(3), 1543 to 1592 | Search summary only, not the article | A supplier hit by a natural disaster loses about 5 percentage points of sales growth and its customers about 2, only where the input is specific |
| Thorburn (2000), Bankruptcy auctions: costs, debt recovery, and firm survival, Journal of Financial Economics 58(3), 337 to 368 | Abstract only | About three quarters of the bankrupt Swedish firms were sold as going concerns |
| KSV1870, insolvency statistics of Austria 2024 | Press reports of the statistics, not the tables | 6,587 insolvent firms, of which 4,158 proceedings were opened; the rest was not opened for lack of assets. No share of continued firms was found |
| Hallegatte (2014), Risk Analysis 34(1), 152 to 167 (basis of `shocks.spare_capacity`) | Abstract and the rule text of the game; the parameter table was not reached | Production above normal rises over about a year, bottlenecks dominate the first year |

None of these gives the share of the output of a failed firm that competitors replace within a quarter. They agree on two things: an insolvent firm of some size is more often continued than closed, and when a supplier does stop, its customers lose sales over the following year, so competitors do not fill the gap at once. A mean closure of 0.3 for every failure has the right mean and the wrong shape: it describes no single case.

**Rule proposed and built: `chains.capacity_bound` (off).** A failed named firm is either continued or closed as a whole, by a draw that depends on the campaign, the firm and its generation (`chains::liquidated`); `1 - takeover_share` of the failures close, which keeps the mean of the firm layer. A continued firm closes nothing in the solver. A closed one opens again at `recovery_per_quarter`, and its competitors take over what `shocks.spare_capacity` (0.05 a season) and the speed of the links allow, the capacity bound of the models of Hallegatte. No value was fitted; the share that closes is `takeover_share`, still game design, now with a published figure of the same size beside it (three quarters continued in Sweden). The firm layer is unchanged and counts 0.3 of every failed firm as before, which is the mean of the two cases; the loss of the firm itself in a single case is therefore not exact.

An earlier form of the rule closed every failed firm as a whole and let the solver count 0.7 of the firm's own output. One campaign (passive, seed 1; directory `cap`, binary not in the branch) gives the upper bound: deliveries lost to a failed firm in 16 of 291 seasons, at most 0.033 % of the value added of a season, a customer loses at most 29 % of a season, GDP -0.022 % in the mean.

**News.** The story of an insolvency names a failed supplier or customer only when the firm lost at least 1 % of its output over that link (`news::counterpart`). With the closure by 0.3 this never happens; with the capacity bound it can.

**Limits.** The network is synthetic. Which firm closes is a draw, not a property of the firm: size, debt and the kind of proceeding play no part. The share that closes is game design. At most `firms_at_once` (2) failed firms are followed in the solver, one per product; the others wait. The time of a turn was measured beside other load on the machine and is good to about 0.1 s only; the cost of the solver comes from the example. The campaigns of `liq` ran on one thread, the others on two.
