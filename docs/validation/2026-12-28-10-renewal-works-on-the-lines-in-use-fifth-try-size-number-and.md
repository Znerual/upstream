# 2026-12-28: Renewal works on the lines in use, fifth try: size, number and motorways pass, railways by state and the payer fail

Roadmap item 28, phase 3, fifth try after entry 2026-12-28-03. Protocol, power of the older rules, freeze, result and diagnosis: `docs/research/transport.md`, section 26. The protocol was committed before the fit (18680649), the numbers were frozen before an unseen record was read (d9d26b32), the test ran once. No limit was changed.

- **Another question.** The older tries asked where a gallery or dam removes closures. This one asks whether renewal works on the lines in use appear in the right regions, in the right order of size and cost, and are paid by the right body. A pass would not have passed the older question, which stays failed.
- **Model.** Contracts at a constant rate per km of each body (ASFINAG, ÖBB-Infrastruktur, the states), size lognormal above a least value, median of the days by body, the payer is the body that keeps the line.
- **Records.** Core data of public contracts (CC BY 4.0, data.gv.at): 2019 to 2021 for the fit, 2022 to 2026 unseen. TED notices of 2016 to 2026 for the payer, unseen.
- **Power, before the fit.** The law passes all rules but W1 in 85 % of the drawn records, with roads as uneven as the open record in 78 %, five false laws in 0 %.

| Rule | limit | result | |
|---|---|---|---|
| P1 motorway contracts by road, 229 with a road | at least 0.65 | 0.75 | passed |
| P2 km against all roads alike, deviance | smaller | 96 against 276 | passed |
| P3 railway contracts by state, 139 with a place | at least 0.80 | 0.793 | **failed** |
| N1 contracts a year, model over record, ASFINAG; ÖBB | 0.67 to 1.5 | 1.08; 1.01 | passed |
| S1 ASFINAG, model over record at 25, 50, 75 and 90 % | within 1.6; 90 % within 2 | 1.03, 1.02, 0.81, 0.61 | passed |
| S1 ÖBB | the same | 1.07, 1.01, 0.88, 0.74 | passed |
| S1 state roads of Lower Austria | the same | 0.99, 1.07, 1.39, 1.71 | passed |
| S2 median of the state roads over ASFINAG; ÖBB | below 0.25 | 0.07; 0.09 | passed |
| S3 money a year, model over record, ASFINAG; ÖBB | within 2 | 0.72; 0.79 | passed |
| D1 median days, ASFINAG; ÖBB | within 1.6 | 0.77; 0.71 | passed |
| W1 right buyer, all 653 notices | at least 80 % | 79.2 % | **failed** |
| W1 motorway, 274 | at least 80 % | 98 % | passed |
| W1 railway, 348; state road, 31 | at least 80 % each | 66 %; 58 % | **failed** |
| W2 notices | at least 50 | 653 | passed |

**Verdict: failed. Nothing changes in the game.**

- The railway works by state differ from the km for real: a true law falls below 0.80 in 0.01 % of the draws. Lower Austria has more, Styria and Carinthia fewer.
- The payer test counted regional railways, repeated calls from one framework, a building named B15 and level crossings let by ÖBB. That explains the miss; it does not turn it into a pass.
- Money a year is low, 0.72 and 0.79 of the record, because the largest contracts are too small in the law.
