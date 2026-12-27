# 2026-12-25: Economy window: tab Trade, deliveries, suppliers and losses along the chain

The view is in `docs/modules/economy.md`, sections 8a and 8b. It computes nothing new about the economy; this entry records what the figures are, that they agree with each other and that opening the tab changes nothing.

**Figures of the tables of 2022, Austrian package** (billion EUR a year): 273 between the states, 410 within a state, 170 imports used by industries, 230 exports. A state buys 60 % of its Austrian goods and services from itself (Burgenland 41 %, Vienna 70 %). The two published estimates are 80 % and about 63 % (entry 2026-12-25-02); the tab names all three in one line, because no source measures the trade. With all states shown the map draws 14 of the 72 flows between them, 49 % of their value, and says so.

**Agreement.** Tests of `trade_view.rs`: the buyers of an industry of a state take its whole output (to 0.1 %); a delivery is the same from both ends; imports and exports by state add up over the industries and over the sections. The check of the window repeats the sums on the invented tables.

**Read only.** Campaign on the Austrian package, summer 1950: the save before and after opening the tab four times is the same byte for byte (18.5 MB).

**Cost** on the Austrian package, once a season: `economy_trade` 0.38 ms, `economy_chain_losses` 0.20, `economy_links` 0.12, `economy_firm_links` below 0.01; the whole tab fills in 11 ms. Opening it again reads nothing.

**Failed suppliers are hardly ever seen.** The cause "Supplier X failed" needs a customer that loses output by the failure. With the firm network on, two campaigns from 2012, seed 1, had none in 230 seasons (shares by link) and in 250 seasons (every share 0.97): competitors take over 70 % of a failed firm in the same season (`firms.takeover_share`), so a customer misses at most 30 % of an input for a season, about what its stock of 30 days covers. With a share of 0.97 and no takeover the first case came in spring 2031, after 77 seasons. What a player does see with the network on is the list of the failed firms and the links of a firm.

**Limits.** The deliveries do not follow the season; they are those of an undisturbed year. Imports of households, investors and the public sector are in no table of the package. By product the trade between the states is weak in every variant (entry 2026-12-25-02), so the map of one section says less than that of all products. Which product is missing when imports are closed is not in the report of a season, so the tab names the cause without the product.

Checks: `economy2::trade_view::tests`, `economy_window_checks.gd` (`_trade`), with the network off and on, in English and German.
