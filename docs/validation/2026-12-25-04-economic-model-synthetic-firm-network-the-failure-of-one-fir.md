# 2026-12-25: Economic model: synthetic firm network, the failure of one firm against the closure of its cell


Command: `cargo run --release -p upstream-game --example economy2_chains -- regions/austria regions/common <package> [seed]`; the package needs `firm_sizes.csv` (by `pipeline/chains_tables.py` from Eurostat `sbs_sc_ovw`). Code `economy2/chains.rs`, rules `[chains]`. Log `data/logs/chains/chains.log`. Tests `the_firm_network_keeps_the_table_and_names_the_failed_supplier`, `failed_firms_are_followed_until_they_are_open_again`.

**Named links in open data.** None that can carry a network. CERTH (Zenodo 2561880, CC BY 4.0; 25,938 supplier links of brand companies) has 12 links with an Austrian end and one of the 378 named firms. The award notices on disk (1,777 awards of six Austrian portals, CC BY 4.0) name 37 of the named firms as contractors in 221 awards worth 81 million EUR; the buyers are public bodies, so these are sales to final demand, and two awards have a named firm on both sides. The SEC data on disk are revenues, not customers. GLEIF gives the parent of 326 named firms (already in `firms.csv`), which is ownership and no delivery. Wikidata has no supplier statements for these firms. The company register (key requested by the owner) holds no supplier links either. Nothing of this ships as a link; the network is synthetic and labelled so.

**The network** (seed 1; seeds 2 and 3 within 1 %): 1,233 nodes, the 378 named firms and 855 synthetic large firms from the count of enterprises with 250 and more persons by product (1,293 in 38 products; sizes by rank to the power -1, state drawn by the output of the product). The nodes hold 31.0 % of the output. 3,677 links, one main supplier per critical storable input of a node, carry 6.0 billion EUR a year; 3.0 suppliers per node (most 11), 442 nodes with customers (most 99). 113 kB, built in 0.6 ms, not saved (it follows from the seed).

| Property | Network | Published |
|---|---|---|
| Number of customers on sales, slope of the logarithms | 0.30 (set by `degree_on_size` 0.33) | 0.31 to 0.36 (Bacilieri et al. 2026) |
| Tail exponent of the number of customers, top tenth (Hill) | 2.34 | 1.4 to 1.6 for whole economies |
| Suppliers per firm | 3.0, bounded by the critical inputs of a product | tail 2.4 to 2.7; means far larger in complete data |

The tail of the customers is thinner than published: 1,233 large firms are not an economy of all firms, and a supplier sells to its customers no more than its cell sells to their state.

**Consistency.** With a firm and its customers taken out as states of their own and nobody closed, the solver loses nothing (largest part of a cell 0.00 million EUR; test). The closed capacity of the firm equals that of the same closure of its cell (test, to 1e-9), and the parts of the loss add up. A campaign in which no named firm has failed runs the solver of the cells, to the last bit (test).

**One firm closed for a season, four seasons counted, against the same closure spread over its cell** (the 40 largest named firms with customers):

| Share of an input from the main supplier | Total loss over the cell level, mean (median; range) | Indirect loss, mean | Share of the five cells hit most in the loss of others |
|---|---|---|---|
| 0.25 | 0.99 (1.00; 0.85 to 1.04) | 1.39 | 0.60 against 0.61 |
| 0.5 (rule) | 0.99 (1.00; 0.86 to 1.04) | 1.40 | 0.60 against 0.61 |
| 0.75 | 0.99 (1.00; 0.90 to 1.07) | 1.42 | 0.60 against 0.61 |
| 0.8 | 0.99 (1.00; 0.89 to 1.08) | 1.44 | 0.60 against 0.61 |
| 0.85 | 1.26 (1.13; 1.00 to 3.84) | 4.95 | 0.72 against 0.61 |
| 0.9 | 1.89 (1.43; 1.04 to 9.90) | 14.5 | 0.80 against 0.61 |
| 1.0 | 3.53 (2.28; 1.08 to 26.1) | 40.2 | 0.84 against 0.61 |

Diem et al. (2024, PNAS Nexus 3) find for Hungary that the same shock costs 11.9 % of output on the firm network and 9.6 % on the sectors (factor 1.24), single shocks up to 37 % more; Diem et al. (2022) find 32 firms with a systemic risk index near 0.23. Their model has no stocks and no change of suppliers in the short run.

**Reading.** The required result, a larger and more concentrated loss than the average of the sector, does not appear with the rules of the solver: stocks of 30 days and buyers that move 10 % of their orders a week carry a customer through a season as long as it buys less than about four fifths of the input from the failed firm. Above that the loss rises steeply, and the factor of Diem et al. lies on that edge (between 0.8 and 0.85), so it cannot fix the share. The share is not measured for Austria. With the closure of the firm layer (30 % of the firm, takeover 0.7) the factor is 0.90 (0.70 to 1.00): the rest of the cell takes over orders. For a firm without links and below 5 % of its cell the ratio is 0.60 in the median and between -0.8 and 4.0, because the total is then the small difference between the closed capacity and the orders that others gain, and the split of a cell changes who gains them. The aggregation holds exactly where it must: all firms that are no nodes are the rest of their cell, and their failures act on the cell as before.

**Decision.** The network, the failure of one firm in the solver, the cause "failed firms", the name of the failed supplier on the page Why and the figures for a stock market (`Network::sales`, `Network::purchases`, `chains::failure`) are built. `chains.enabled` is **off**: the result equals that of the cells in the range of the rule, and where it differs it rests on a share nobody measured. With it on, a failed named firm is followed for eleven quarters at 2.8 ms a season (4.8 ms for two) against 1.2 ms for a loss season of the cells; a season without a loss does not change.

**Not checked.** Any real supplier link. Links for services and for electricity and water (left out: the grid delivers whoever sells). More than one failed firm of the same product at a time (the largest is followed). Sizes of the synthetic firms against the size classes below 250 persons.
