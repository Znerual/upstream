# 2026-12-25: Economic model: shares by link and stocks by product in the firm network


Command: `cargo run --release -p upstream-game --example economy2_chains -- regions/austria regions/common <package> [seed]`, sections "Shares by link and stocks by product" and "Cost of a season". Code `economy2/chains.rs` (`Link::share`, groups of customers in `Network::expand`), `economy2/shock.rs` (`Baseline::stock`), `pipeline/chains_tables.py` (`stock_days.csv`). Rules `chains.share_by_link`, `chains.share_alpha`, `chains.share_beta`, `chains.share_classes`, `shocks.stock_by_product`, `shocks.stock_days_by_product`. Logs `data/logs/chains/shares-1.log` to `-5.log` (seeds 1 to 5), `shares-goods-stocks.log`, `shares-stock-days.log`. Tests `links_with_shares_of_their_own_keep_the_table`, `stocks_by_product_follow_the_industry_that_holds_them`.

**Question.** Entries 2026-12-25-04 and -05: with one share of an input from the main supplier for all links, the loss of a single failed firm over the loss of the same closure of its cell is a step in that share. Does a share that differs by link, from a published distribution, give a smooth result, where does it lie against the factor of Diem et al. (2024), and how wide is the spread? Does a stock that differs by industry change it?

**Parameters, chosen before the runs; none was fitted to the factor of Diem et al.**

| Rule | Value | Source and what was read |
|---|---|---|
| `chains.share_alpha`, `share_beta` | 0.150, 0.531 | Dhyne, Kikkawa and Magerman (2022), Imperfect competition in firm-to-firm trade, Journal of the European Economic Association 20(5), 1933 to 1970, doi 10.1093/jeea/jvac013. Read: sections 1 and 2 of the published version (text of the file of the university repository). Section 2.2: the share of a supplier in the purchases of its buyer from the supplier's two-digit sector has a median of 2.8 % and a mean of 22 % over the pairs of Belgian firms of 2012, with a fat right tail and "a substantial mass" of pairs with a share of 1; the share of a supplier in a buyer is nearly unrelated to its size (median correlation 0.02). The beta distribution with that median and mean has the two parameters of the rule (solved numerically; no other figure of the distribution is published). 14 % of its draws lie above 0.7 and 2 % above 0.99. |
| `shocks.stock_days_by_product` | 0.4 to 56.9 days | Annual Business Survey of the United Kingdom, sections A to S (Office for National Statistics, release of 26 May 2026, Open Government Licence v3.0; table read): 365 times the mean of the stocks at the beginning and the end of the year over the turnover, 2015 to 2019, by division. Measure and source are those of Pichler, Pangallo, del Rio-Chanona, Lafond and Farmer (2022), Journal of Economic Dynamics and Control 144, 104527; read: appendix B of the preprint arXiv:2102.09608, which gives the method and shows the values only as a figure, so the table was built again from the survey. Manufacturing 17.9 to 56.9 days, construction 54.6, trade 20.6 to 47.4, energy 14.5, water 5.4, transport 1.2 to 21.1, other services 0.4 to 19.3; services without figures get the 8.6 days of all services (as in the paper); agriculture keeps `stock_days`. |
| `chains.link_change_per_week` | 0.0122 | Reisch, Borsos and Thurner (2026), PNAS Nexus 5(4), pgag091, doi 10.1093/pnasnexus/pgag091, CC BY. **Confirmed in the full text** of the journal page and of the preprint (results, "Firm- and link-turnover"): "The average link is found to have a half-life time of 13 months" and "On average, 55 % of all links present in one year are not present the next year". The paper does not say how the half-life was computed; its own exponential fit on the persistent part of the network gives a monthly rate of removal of 0.021 (half-life 33 months, rule value 0.0048), so the rule value is the faster of two figures of the same paper. |

**Mechanism.** With `share_by_link` every link draws its share from the beta distribution (a stream of its own, so the partners of a seed stay), and a supplier still sells to its customers no more than its part of the sales of its cell. On the table of a failure the customers of a state are followed in `share_classes` groups by share (0 to 0.25, to 0.5, to 0.75, to 1), each with the mean share of its links by purchases. With `stock_by_product` the inputs of an industry are held for the days of its product. Both switches off: the solver and the network are those of before (example output of seed 1 identical; tests).

The links that come about are not the draws: mean 0.21 and median 0.028 over the 3,785 links of seed 1 (3,677 with one share), but 0.64 by value, since a link with a large share is a large link; 13.6 % of the links lie above 0.7.

**Result 1: shares by link, stock of 30 days for all.** Total loss over four seasons of one firm closed for a season, over the loss of the same closure of its cell; the 40 largest named firms with customers of every network.

| Seed | Speed of the states: mean (median) | Sum of the losses over that of the cells | Speed of the links 0.0122: mean (median) | Sum of the losses over that of the cells |
|---|---|---|---|---|
| 1 | 1.19 (1.02) | 1.10 | 1.28 (1.06) | 1.15 |
| 2 | 1.14 (1.01) | 1.18 | 1.26 (1.03) | 1.25 |
| 3 | 1.23 (1.01) | 1.11 | 1.36 (1.06) | 1.17 |
| 4 | 1.24 (1.02) | 1.11 | 1.36 (1.03) | 1.17 |
| 5 | 1.24 (1.01) | 1.12 | 1.42 (1.05) | 1.18 |
| all | 1.21; 10th to 90th percentile of the firms 0.95 to 1.47; 0.92 to 6.53 | 1.10 to 1.18 | 1.34; 0.97 to 1.70; 0.92 to 6.64 | 1.15 to 1.25 |

With one share of 0.5 the same columns give 0.99 (1.00) and 1.00 for every seed.

**Result 2: a smooth function.** Mean share of the distribution changed, the sum of the two parameters kept, speed of the links 0.0122, mean over the firms (seeds 1 to 5) and the sum of the losses over that of the cells:

| Mean share | 0.05 | 0.1 | 0.22 (rule) | 0.35 | 0.5 | 0.65 | 0.8 | 0.9 |
|---|---|---|---|---|---|---|---|---|
| Mean of the firms, average of the seeds | 1.05 | 1.09 | 1.35 | 1.40 | 1.86 | 2.22 | 3.04 | 3.41 |
| by seed, least to most | 1.01 to 1.15 | 1.07 to 1.12 | 1.28 to 1.42 | 1.18 to 1.67 | 1.48 to 2.09 | 1.87 to 2.64 | 2.63 to 3.43 | 3.05 to 3.83 |
| Sum of the losses, by seed | 1.02 to 1.05 | 1.04 to 1.05 | 1.15 to 1.22 (the parameters differ from the rule in the third digit) | 1.21 to 1.33 | 1.38 to 1.58 | 1.59 to 1.94 | 1.94 to 2.29 | 2.17 to 2.53 |

No step: the factor rises with the mean share over the whole range. The mean of the firms is noisy between seeds (0.35: 1.18 to 1.67), because a few firms carry it (largest single factor 6.6 at the rule, 44.7 at 0.9); the median stays between 1.03 and 1.07 at the rule.

**Result 3: against Diem et al. (2024, PNAS Nexus 3), kept apart.** They find 11.9 % of output lost on the firm network against 9.6 % on the sectors (1.24) for the same shocks, single cases up to 37 % more. Their figure is a ratio of sums, as the columns "sum of the losses" here: 1.10 to 1.18 with the speed of the states and 1.15 to 1.25 with the speed of the links. The published value lies at the upper end of the second range and above the first. The agreement is of the order of size, with these reservations: their shocks are other shocks (the first wave of the pandemic on all firms, not single large firms), their model has no stocks, and the result here moves with the stock (below).

**Result 4: stocks by product. Negative.** With the days of the survey the factor is 1.00 in every case (mean of the firms 0.99 to 1.00, sum 0.99 to 1.00, seeds 1 to 5, with and without shares by link), but for a reason that rules the switch out: the losses themselves grow about 300 times. The 40 closures of seed 1 cost 1,577 million EUR on the cells with 30 days for all and 468,075 million EUR with the stocks of the survey, about 11.7 billion EUR for one firm closed for a season. Services hold stocks of one to nine days of turnover, and the solver stops an industry when any good above 0.1 % of its cost is missing (`shocks.critical_share`), so a closure runs through all services within days, on the cells as on the network. With the survey's days only for mining, manufacturing, energy, water and construction (a check, no rule) the cells still lose 23,601 million EUR, 15 times as much, and the factor is 0.91 to 0.96. Pichler et al. use these stocks together with a rating of every input of every industry as critical or not (a survey of analysts); without such a rating the stocks cannot be used. The measure is also days of turnover, not days of the use of inputs.

**Result 5: the stock still decides.** Shares by link, one stock for all, seed 1, mean of the firms (sum of the losses over the cells):

| `shocks.stock_days` | Speed of the states | Speed of the links 0.0122 |
|---|---|---|
| 20 | 1.36 (0.90; the cells themselves lose 46 % more) | 1.46 (0.94) |
| 30 (rule) | 1.19 (1.10) | 1.28 (1.15) |
| 45 | 1.02 (1.02) | 1.05 (1.03) |

**Cost** (seeds 1 to 5, all switches of the chains and the stocks by product on): a loss season on the cells 1.9 to 2.1 ms (1.15 ms with the rules as they are); with one failed firm followed 4.1 to 5.0 ms in the mean of ten firms and 9.7 ms at most; with two 6.9 to 8.1 ms and 14.5 ms at most. Before: 2.6 and 4.6 ms. A season without a loss does not change. Network 3,785 links against 3,677.

**Reading.**

1. Shares by link make the result smooth in the share, and with published parameters a single large firm costs 1.1 to 1.25 times the same closure of its cell in sum, 1.2 to 1.4 in the mean of the firms and nothing more for the median firm. The loss is concentrated on few firms, as in the literature.
2. Stocks by product from the survey cannot be switched on: they make the solver unstable in the services, not more exact.
3. The result still depends on the one stock of 30 days (estimated): between 20 and 45 days the mean factor runs from 1.4 to 1.0.

**Decision.** Both switches are built and **off**; `chains.enabled` stays off. Proposed set for an opt-in: `chains.enabled`, `chains.share_by_link` and `chains.slow_links` on, `shocks.stock_by_product` off. Every value of it but `shocks.stock_days` and the rule for critical inputs has a published source. Missing for a calibrated statement: the stock of materials in days of their use by industry, together with which inputs stop an industry.

**Not checked.** The distribution of shares beyond its median and mean (the figure of the paper was not digitised). Shares by sector or by size of the buyer. Any Austrian figure for stocks. The campaign to 2100 with the proposed set beyond the saved-state check. The survey figure of 25 days of entry -05.
