# 2026-12-25: Trade of heavy goods between the states follows the tonnes by road

Stone, gravel and ores (B) and glass and cement (C23) now trade between the states by the tonnes on the road (`split.freight`), not by the gravity prior. Eurostat freight by goods group, distance class and region; protocol written first (`docs/research/transport.md`, section 14). No open table gives freight by pair of
states, so this is a constraint, not a measurement.

| Tonnes at home to another state, % | 2016 to 2021 (held out) | 2022 to 2025 | Mark: range below 3 points |
|---|---|---|---|
| Stone, gravel | 11.8 to 12.9 | 11.3 to 12.3 | met (1.6) |
| Glass, cement | 19.8 to 23.6 | 19.6 to 22.6 | **missed (4.0)**; the mark stays at 3 points. Adopted all the same, because the old table gives 42 |

| Sold to other states, % of the domestic supply | Before | After | Least possible with the model's supply and use |
|---|---|---|---|
| B | 45.1 | 37.2 | 28 |
| C23 | 42.0 | 36.2 | 14 |

Only a quarter of the excess in tonnes is gone (80 to 66 million t; distance model 27). The rest comes from where the model places supply and use. A second form of the distance function (exponential of the root) failed the held-out years on the mean haul (9.7 against 9.5 %) and was not adopted.

**Regional tables of Rokicki et al.:** no change (sales 17.0 points, by state 2.7). **Loss propagation of entry 2026-12-25-02:** flood 0.74 to 0.87, unchanged; manufacturing of one state closed unchanged within 0.01, except Tyrol 1.16 to 1.49.

**Campaigns to 2100, seed 1** (passive and steady, Austria): GDP differs by at most 0.01 % in any season, the loss by closed lines (sum EUR 662 M and 684 M) is the same to 0.1 M, the scores are equal (48.5 and 58.9). The states share the inputs of the country's industries differently; the sum hardly moves.
