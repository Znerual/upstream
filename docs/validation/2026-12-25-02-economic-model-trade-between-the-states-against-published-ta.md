# 2026-12-25: Economic model: trade between the states against published tables

Command: `cargo run --release -p upstream-game --example economy2_trade -- regions/austria regions/common <inputs> 2022 <package>`; inputs by `pipeline/chains_tables.py`. Code `economy2/trade.rs`, switch `[split] trade_prior` and `exponents`.

**Targets.** No measured table of the trade between the states can be fetched: the freight tables of Statistik Austria by state of loading and unloading exist only in the interactive database STATcube. Two published estimates were used:
(1) the trade between the NUTS 2 regions of 2013 of PBL (ten groups of industries, built from regional freight statistics; file in Zenodo 7765776, CC BY 4.0 by the record), and (2) regional tables of the nine states (Rokicki, Fritz, Horridge and Hewings 2021, as distributed in the same archive as "ground truth";
56 products, sales to the rest of Austria by product and inputs from the rest of Austria by user; offline only). Whether (2) is the hybrid or the algorithm version of that paper could not be read (the paper is behind a paywall). The two targets disagree: in (1) 80 % of the domestic purchases of a state come from the state itself, in (2) 62 to 64 %.

**Candidates.** Present: location quotient with delta 0.3, gravity with the distance to the power -1, RAS. Fitted: delta and the distance exponent by group on a grid (delta 0 to 0.6, exponent 0.25 to 3). Table: the shares of (1) as the prior of the RAS. Radiation model (Simini et al. 2012).

**Against (1)**, share of the purchases of a state given to another origin, percent, weighted (in brackets the error of the self-supply share, points). Held out: the exponents fitted on the purchases of every other state judge the rest.

| Group | Present | Radiation | Fitted, held out | Fitted on all (delta, exponent) |
|---|---|---|---|---|
| A | 24.3 (23.3) | 28.2 (25.7) | 28.1 (27.9) | 23.3 (0.40, 1.25) |
| B to E | 15.9 (15.3) | 20.2 (15.8) | 10.3 (8.8) | 9.2 (0.15, 1.00) |
| F | 27.3 (27.3) | 29.1 (27.8) | 7.5 (7.3) | 6.4 (0.05, 0.75) |
| G to I | 31.3 (31.3) | 32.7 (31.7) | 8.4 (7.7) | 8.4 (0.00, 0.25) |
| J | 31.1 (30.7) | 32.9 (31.0) | 25.0 (23.7) | 24.8 (0.00, 0.25) |
| K, L | 19.7 (19.5) | 22.9 (20.3) | 4.7 (3.0) | 4.0 (0.10, 0.25) |
| M, N | 26.7 (26.7) | 28.6 (27.5) | 10.7 (9.9) | 9.9 (0.00, 0.50) |
| O to Q | 24.2 (24.2) | 25.8 (24.6) | 6.0 (5.5) | 5.6 (0.05, 0.75) |
| R to U | 27.1 (27.1) | 28.8 (27.9) | 9.4 (7.8) | 8.7 (0.00, 0.50) |
| all | 23.1 (22.9) | 25.9 (23.5) | 9.8 (8.7) | 9.0 (7.9) |

Nearly all of the error of the present method is the self-supply: it gives the own state 16 to 30 points less than (1) (Vienna 16, Burgenland 30). By pair of states, all groups together, the largest differences off the diagonal are Vienna to Burgenland (+20 points), Vienna to Lower Austria (+12) and Tyrol to Vorarlberg (+11); with fitted exponents all are below 5.

**Against (2)**, which no candidate has seen. Share of the domestic sales that goes to other states (by product and state, and by state) and share of the domestic inputs that comes from other states (by user and state, and by state); weighted mean absolute error in points, correlation in brackets.

| Candidate | Sold, mean (tables 37.6) | by product and state | by state | Inputs, mean (tables 35.6) | by user and state | by state |
|---|---|---|---|---|---|---|
| present (0.3, 1) | 40.3 | 17.0 (0.26) | **2.7** (0.74) | 39.2 | 6.8 (0.71) | 3.5 (0.93) |
| fitted to (1) | 20.4 | 21.3 (0.17) | 17.2 (-0.22) | 21.7 | 14.4 (0.67) | 13.9 (0.74) |
| table (1) as prior | 20.9 | 20.3 (0.21) | 16.7 (-0.19) | 22.1 | 13.8 (0.69) | 13.5 (0.67) |
| radiation | 41.0 | 17.8 (0.18) | 5.1 (0.31) | 39.9 | 7.9 (0.66) | 5.3 (0.76) |
| delta 0.2 | 31.6 | 17.0 (0.26) | 6.0 (0.59) | 30.8 | 7.1 (0.68) | 4.8 (0.90) |
| delta 0.4 | 48.5 | 20.1 (0.23) | 10.9 (0.78) | 47.0 | 12.1 (0.71) | 11.3 (0.94) |
| exponent 2 | 39.8 | 17.1 (0.24) | 3.5 (0.70) | 38.5 | 6.6 (0.74) | **2.9** (0.98) |

**Decision.** The present values stay. The candidate that wins against (1) loses against the Austrian tables by 14 points, and (1) is a European estimate whose self-supply contains the short hauls of freight. Delta 0.3 gives the level of the trade between the states of the Austrian tables within 3 points by state; a distance exponent of 2 is equal within the noise
(better for inputs, worse for sales), so 1 stays. By product the method is weak in every variant (correlation 0.2 to 0.3 for the sales of a product to other states): the model knows how much a state trades, not which product. The values fitted to (2) are not used: nothing derived from an offline table ships.

**Road freight** (Eurostat, tonnes loaded and unloaded by state and type of goods, 2022 to 2025, 108 pairs): the surplus of a state `(out - in) / (out + in)` of the cells correlates with that of the tonnes with 0.29, mean absolute difference 21 points. Tonnes of national transport contain the legs of imports and exports and the distribution by wholesale, so this is a weak check of where products are made and used, not of the pairs.

**In the game.** Total over direct loss over four seasons, manufacturing of one state closed for 13 weeks (states in the order of their codes), and a flood that closes a fifth of everything in one state:

| Trade shares | Manufacturing closed | Flood |
|---|---|---|
| present | 0.89 to 1.65 | 0.74 to 0.87 |
| fitted to (1) | 0.91 to 1.86 | 0.88 to 0.93 |
| table (1) as prior | 0.92 to 1.65 | 0.84 to 0.91 |
| radiation | 0.90 to 1.64 | 0.77 to 0.89 |

With more self-supply the other states can replace less, so the loss of a flood stays nearer to the direct loss. The other states gain orders in every variant (0.5 to 1.1 times the direct loss with the present shares, 0.3 to 0.8 with the fitted ones).

**Open.** A measured target: the export of the two STATcube tables by the owner (docs/research/supply-chains.md, section 4). The example then needs a reader for them.
