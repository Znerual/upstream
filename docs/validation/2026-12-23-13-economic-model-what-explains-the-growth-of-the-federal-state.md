# 2026-12-23: Economic model: what explains the growth of the federal states

Command: `cargo run --release -p upstream-game --example economy2_states -- data/processed/austria/economy/inputs`. Growth of the value added of a state minus that of the country, current prices, 2001 to 2024 (Eurostat `nama_10r_3gva`), nights in tourist accommodation (`tour_occ_nin2`). Errors robust to correlation between the states and to the next year; the explained parts are estimated up to 2015 and tested on 2016 to 2024.

- The structure of the state explains 12 % (to 2015) to 16 % of the variance and lowers the error out of sample from 2.32 to 2.19 points (weight 1) or 2.21 (estimated weight 1.8). Adopted with weight 1, which is what the cells of the model do.
- Tourism adds nothing outside the pandemic: **not adopted**.
- The rest of 1.5 points a year is not explained. It is drawn from the record, all states together. The correlation with the year before is -0.25, mostly the jump of Vorarlberg and its return.
- The spread between the states before this change was drawn with 1.8 points on top of the structure of the cells: too much by the part that the structure explains.
- Campaigns, 20 seeds: named firms failed 64.5 per campaign (54.5 before), because the states drift further apart (return 3 % instead of 10 % a year); industrial water in 2099 1.24 of the start (0.94 to 1.55; before 1.17, 0.99 to 1.35). GDP in 2099 between 651,281 and 798,494 million EUR (658,986 to 758,039 before).

```
## without 2020 to 2022
structure, to 2015: 1.81 (0.41), R2 0.12, n 135
    2016 to 2024, error: this 2.21, no difference 2.32, structure with weight 1 2.19 (54)
structure, all years: 2.40 (0.67), R2 0.16, n 189
structure, tourism, to 2015: 1.88 (0.43), 0.14 (0.14), R2 0.13, n 135
    2016 to 2024, error: this 2.21, no difference 2.32, structure with weight 1 2.19 (54)
structure, tourism, all years: 2.38 (0.64), -0.08 (0.22), R2 0.16, n 189
standard deviation: difference 1.62, rest 1.51
correlation with the year before -0.25
state 1: rest 1.55
state 2: rest 1.36
state 3: rest 0.89
state 4: rest 0.91
state 5: rest 0.96
state 6: rest 0.89
state 7: rest 1.14
state 8: rest 3.32
state 9: rest 0.83
## without 2020 and 2021
structure, to 2015: 1.81 (0.41), R2 0.12, n 135
    2016 to 2024, error: this 2.27, no difference 2.50, structure with weight 1 2.33 (63)
structure, all years: 2.70 (0.62), R2 0.21, n 198
structure, tourism, to 2015: 1.88 (0.43), 0.14 (0.14), R2 0.13, n 135
    2016 to 2024, error: this 2.22, no difference 2.50, structure with weight 1 2.33 (63)
structure, tourism, all years: 2.81 (0.65), 0.25 (0.07), R2 0.24, n 198
standard deviation: difference 1.74, rest 1.60
correlation with the year before -0.29
state 1: rest 1.54
state 2: rest 1.41
state 3: rest 0.93
state 4: rest 0.96
state 5: rest 1.33
state 6: rest 0.87
state 7: rest 1.47
state 8: rest 3.39
state 9: rest 0.92
rests added up over 2001 to 2024 by state: [3.8, -1.5, -0.2, 3.9, 9.1, 1.6, 10.0, 6.5, -10.4], standard deviation 6.4
```
