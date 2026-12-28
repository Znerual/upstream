# 2026-12-28: Renewal works by part, sixth try: motorways miss the number of payer notices, railways the money a year

Roadmap item 28, phase 3, sixth try after entry 2026-12-28-10. Protocol, freeze, result and diagnosis: `docs/research/transport.md`, section 27. The protocol was committed before the fit (bfe4bc4b), the numbers were frozen before an unseen record was opened (97e10d70; a count in its text corrected in 5f829631), the test ran once. No limit was changed.

- **By part.** Motorways, railways and state roads are judged apart; a part must meet all its rules. State roads were left out before the start: no open record is left.
- **Unseen.** The records of ASFINAG and ÖBB of 2022 to 2026 that round 5 had not read (divided by a hash of the record number, shown to be unrelated to size, days, year and place), and calls for tender without a read award. It is a second attempt on the same years.
- **New.** A railway law by train kilometres (Eurostat, 2020) that has to beat km; a payer test by line and by family of notices.

| Rule | limit | motorways | railways |
|---|---|---|---|
| unseen contracts; with a place | | 292; 242 | 624; 498 |
| P1 or P3, overlap of the places | 0.65; 0.80 | 0.739, passed | 0.872, passed |
| P2 or P4, deviance of the law against the simpler one | smaller | 89 against 290, passed | 54 against 92, passed |
| N1 contracts a year, model over record | 0.67 to 1.5 | 0.96, passed | 0.89, passed |
| S1 size at 25, 50, 75 and 90 % | within 1.6; 90 % within 2 | 0.99, 0.93, 0.64, 0.60, passed | 1.04, 0.95, 0.83, 0.70, passed |
| S2 state roads over the part | below 0.25 | 0.067, passed | 0.094, passed |
| S3 money a year, model over record | 0.5 to 2 | 0.67, passed | 0.387, **failed** |
| D1 days, median | within 1.6 | 0.75, passed | 0.71, passed |
| W1 right payer | at least 80 % of at least 20 families | 14 of 14, but 14 families only: **failed** | 26 of 29 (90 %), passed |
| **Part** | all rules | **failed**, 7 of 8 | **failed**, 7 of 8 |

**Verdict: failed, both parts. Nothing changes in the game.**

- Railways: one framework contract of 2,414 MEUR is 40 % of the money of the unread contracts. The stated power of S3 (99 %) had not reckoned with such a contract.
- Motorways: every payer was right, but 133 of the 1,022 calls have no title in the search interface, so 14 families remained of the 20 required.
