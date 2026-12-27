# 2026-12-25: Economic model: slower change of suppliers on the links of a failed firm


Command: `cargo run --release -p upstream-game --example economy2_chains -- regions/austria regions/common <package> [seed]`, section "The same with the speed of the links". Code `economy2/chains.rs` (`Network::expand`), `economy2/shock.rs` (`Baseline::change`), rules `chains.slow_links` and `chains.link_change_per_week`. Logs `data/logs/chains/switching-1.log` to `-3.log` (seeds 1 to 3), `switching-stock.log`. Test `customers_of_a_failed_firm_change_suppliers_at_their_own_speed`.

**Question.** Entry 2026-12-25-04 found that the failure of one large firm costs what the same closure of its cell costs while its customers buy less than about four fifths of an input from it, and far more above that share. Buyers on the table of the states move 10 % of their orders a week away from a supplier that does not deliver (`shocks.supplier_change_per_week`, game design). Between two firms that is fast. Does a speed from the literature give a loss above the average of the sector, and does it take the result away from the edge at a share of 0.85?

**Speed from the literature** (chosen before the runs; none was fitted to the factor of Diem et al.):

| Source | Finding | Share of a link moved in a week |
|---|---|---|
| Reisch, Borsos and Thurner (2026, PNAS Nexus 5(4), pgag091; arXiv:2503.20594; abstract and results read), value added tax records of Hungary 2014 to 2022 | Half of the supply links are gone after 13 months; 55 % of the links of a year are not present in the next | 0.0122 (rule) |
| the same, fitted monthly rate of removal 0.021 | | 0.0048 |
| Monarch (2022, Review of Economics and Statistics 104; abstract read), U.S. importers and their Chinese suppliers 2003 to 2008 | 45 % of the importers keep their supplier from one year to the next | 0.0154 |
| Survey of a procurement software vendor (Ivalua 2026, press coverage read; sample and method not stated) | 25 days on average to find and take on a replacement after a failure | 0.28 |

The first three are the turnover of links in normal times and therefore a lower bound of the speed after a failure; the last is the only figure for a forced change and is not a study. The rule takes the first. Nothing was found in a reviewed source on the time to replace a supplier that has failed.

**Mechanism.** On the larger table of a failure (`Network::expand`) the customers with a link to the failed firm move orders away from a supplier that delivers less at `chains.link_change_per_week`; every other buyer keeps the speed of the states, and so does the return to a supplier that delivers again. With `chains.slow_links` off the table carries no speed of its own and the solver is unchanged; with the speed of the states on the links the loss is the same to the last bit (test).

**Result.** Total loss over four seasons of one firm closed for a season, over the loss of the same closure spread over its cell: mean (median; largest) of the 40 largest named firms with customers, seed 1.

| Share of an input from the main supplier | Speed of the states 0.1 (entry -04) | 0.28 | 0.05 | 0.0154 | 0.0122 (rule) | 0.0048 | 0 |
|---|---|---|---|---|---|---|---|
| 0.25 | 0.99 (1.00; 1.04) | 0.98 (1.00; 1.04) | 0.99 (1.00; 1.04) | 0.99 (1.00; 1.04) | 0.99 (1.00; 1.04) | 0.99 (1.00; 1.05) | 0.99 (1.00; 1.05) |
| 0.5 (rule) | 0.99 (1.00; 1.04) | 0.98 (0.99; 1.04) | 0.99 (1.00; 1.05) | 0.99 (1.00; 1.06) | 0.99 (1.00; 1.06) | 0.99 (1.00; 1.07) | 0.99 (1.00; 1.07) |
| 0.6 | 0.99 (1.00; 1.05) | 0.98 (0.99; 1.05) | 0.99 (1.00; 1.06) | 0.99 (1.00; 1.07) | 0.99 (1.00; 1.08) | 0.99 (1.00; 1.08) | 0.99 (1.00; 1.08) |
| 0.65 | 0.99 (1.00; 1.05) | 0.98 (0.99; 1.05) | 0.99 (1.00; 1.07) | 0.99 (1.00; 1.08) | 0.99 (1.00; 1.08) | 0.99 (1.00; 1.08) | 1.00 (1.00; 1.09) |
| 0.7 | 0.99 (1.00; 1.06) | 0.98 (0.99; 1.05) | 0.99 (1.00; 1.08) | 1.05 (1.02; 1.80) | 1.09 (1.04; 2.12) | 1.17 (1.09; 2.86) | 1.22 (1.12; 3.35) |
| 0.75 | 0.99 (1.00; 1.07) | 0.98 (0.99; 1.05) | 1.01 (1.00; 1.28) | 1.40 (1.20; 4.98) | 1.43 (1.22; 5.31) | 1.51 (1.27; 6.07) | 1.57 (1.29; 6.55) |
| 0.8 | 0.99 (1.00; 1.08) | 0.98 (0.99; 1.05) | 1.39 (1.20; 5.03) | 1.77 (1.40; 8.65) | 1.80 (1.41; 8.96) | 1.87 (1.45; 9.65) | 1.92 (1.47; 10.1) |
| 0.85 | 1.26 (1.13; 3.84) | 0.98 (0.99; 1.05) | 1.85 (1.42; 9.50) | 2.18 (1.58; 12.6) | 2.20 (1.59; 12.9) | 2.26 (1.62; 13.5) | 2.30 (1.64; 13.8) |
| 0.9 | 1.89 (1.43; 9.90) | 0.98 (1.00; 1.05) | 2.37 (1.67; 14.5) | 2.61 (1.79; 16.9) | 2.63 (1.80; 17.1) | 2.68 (1.82; 17.5) | 2.70 (1.83; 17.8) |
| 0.95 | 2.63 (1.79; 17.2) | 1.07 (1.03; 1.88) | 2.92 (1.95; 20.1) | 3.05 (2.02; 21.4) | 3.06 (2.03; 21.5) | 3.09 (2.04; 21.7) | 3.10 (2.05; 21.9) |
| 1.0 | 3.53 (2.28; 26.1) | 3.53 | 3.53 | 3.53 | 3.53 | 3.53 | 3.53 |

Seeds 2 and 3 give the same pattern: at the rule's speed the mean is 0.99 up to a share of 0.65, then 1.13 and 1.09 at 0.7, 1.58 and 1.45 at 0.75, 2.65 and 2.30 at 0.85. At a share of 1.0 the speed has no effect: the customer has no other supplier of the input on the table to move to.

**What sets the edge** (seed 1, speed 0.0122, the stocks of all goods changed for the check only):

| `shocks.stock_days` | Mean factor at a share of 0.25 | 0.5 | 0.6 | 0.7 | 0.85 | 0.95 |
|---|---|---|---|---|---|---|
| 15 | 0.97 | 1.89 | 2.54 | 3.13 | 4.02 | 4.68 |
| 30 (rule) | 0.99 | 0.99 | 0.99 | 1.09 | 2.20 | 3.06 |
| 60 | 0.99 | 0.99 | 0.99 | 0.99 | 1.00 | 1.00 |

**Reading.** Negative for both parts of the question.

1. With the share of the rule (0.5) the factor stays at 0.99 at every speed, also when the customers never leave the failed firm. A loss above the average of the sector appears only above a share of about 0.65.
2. The edge does not go away; it moves from between 0.8 and 0.85 down to between 0.65 and 0.7 and is as steep as before (0.99 at 0.65, 1.43 at 0.75, 2.20 at 0.85 with the rule's speed). The result at a share of 0.85 is now far above the edge, but the model is no less sensitive to the share, only at another place.
3. The edge is the point where the stock of the input no longer covers the season of the closure: half the stock moves it below a share of 0.5, twice the stock removes it up to 0.95. The speed of the change of suppliers decides only how much of the missing share the other suppliers take over before the stock is empty. The stock is one estimated value for all goods (30 days).
4. The literature does not fix the speed after a failure: its range, from 0.0048 to 0.28 a week, covers a factor of 0.98 to 2.26 at a share of 0.85.

Diem et al. (2024, PNAS Nexus 3) find a factor of 1.24 for Hungary (11.9 % against 9.6 % of output), kept apart as a comparison. With the rule's speed the mean passes that value between the shares 0.7 and 0.75 (seeds 1 to 3: 1.09 to 1.13, then 1.43 to 1.58). That is no agreement: the share is not measured, and a tenth more or less of it gives 0.99 or 1.8. Their model has neither stocks nor a change of suppliers.

**Decision.** The rule is built and `chains.slow_links` is **off**; `chains.enabled` stays off. A single share and a single stock for every link make the result a step; the published factor is an average over links with very different shares and stocks. The next step that could give a smooth and checked result is a share that differs by link, from a published distribution of the concentration of purchases, not a slower change of suppliers.

**Not checked.** Speeds by product or by size of the link (Reisch et al.: links with a larger volume last longer, monthly survival 0.988 against 0.979). A slower return to a supplier that delivers again. The campaign with `chains.slow_links` on beyond the saved-state check. The survey figure against its source.
