# 2026-12-23: Outage model: rates from sixteen recorded restorations, withdrawals and sewage

Follows entry 2026-12-23-09. The model of `docs/modules/outage.md` stays off, so no campaign changes. Tools: `outage_check` (`rates`, `replay`, `portugal`, `cases`, `frequency`), `outage_seasons`. 200 draws per case.

## Rates

Load curves of 16 blackouts, read from inquiry reports (`docs/research/blackout.md`, "Recorded restorations", with method and excluded cases). Error of the logarithm on the held-out half / with one case left out:

| | Constant | Size | Live neighbours | Both | Used |
|---|---|---|---|---|---|
| Pick-up rate, 16 cases | 0.82 / 1.13 | 0.85 / 0.90 | 0.82 / 1.16 | 0.95 / 0.90 | constant 0.145 per hour, spread a factor of 3.0 |
| Hours to 5 % of the load, 10 cases | 0.97 / 1.13 | 1.06 / 1.10 | 0.86 / 0.91 | 0.56 / 0.80 | both |

**Negative result: the records do not support one rate.** They run from 0.033 to 2.56 per hour. A driver had to improve both tests; size improves only one, although its exponent (-0.45, standard error 0.14) differs from zero on all cases.
The model draws the rate once per blackout. For the delay the choice of records was changed once after the first look (records that begin above 10 % are left out), and only 4 of the 10 have no live neighbour.

## Replay

| | Hour | Recorded | Own rate and delay | Drawn, mean | Runs below the record |
|---|---:|---:|---:|---:|---:|
| Italy, share of the load | 6.5 | 0.50 | 0.26 | 0.41 | 58 % |
| | 10 | 0.70 | 0.50 | 0.64 | 43 % |
| | 15 | 0.99 | 0.84 | 0.84 | 100 % |
| Spain, MW | 5.27 | 5,565 | 5,376 | 7,030 | 42 % |
| | 10 | 14,760 | 15,360 | 14,793 | 35 % |
| Portugal, MW | 6.05 | 120 | 1,588 | 1,774 | 8 % |
| | 9.03 | 1,244 | 3,069 | 3,292 | 6 % |
| | 11.82 | 4,237 | 3,838 | 4,012 | 40 % |

These cases are among the 16, so this is no independent test of the laws. The model is too slow for Italy with Italy's own pace, and too fast for Portugal in the first nine hours.

## Austria

Nationwide, 25 / 50 / 99 % of the load: 4.0 / 6.6 / 11.9 h with live neighbours (56 GWh, 384 million EUR), 7.8 / 10.4 / 15.7 h with dark ones (88 GWh, 514 million EUR). Before: 5.0 / 8.0 / 14.2 and 5.3 / 8.5 / 15.1 h.
One collapse in 86 years, 82 % of them nationwide; 99 % is back after 10 h (median) and 30 h (90 %).

## Water and sewage

- Forced collapse in every season of a year: the balance of each season closes within 1e-6 mm. Untreated sewage 50 to 183 t of oxygen demand (BOD) a season. Households lose 31,798 m3, with emergency power in every town 15,260 m3; the rest are private wells,
  which the sets do not reach. Before private wells counted it was 26,534 and 2,542 m3.
- Switch off: saves identical to main byte by byte, with and without the hourly balance. Switch on: a loaded campaign continues identically.

## Together with the economic model

Set-up of entry 2026-12-23-10 (2020 to 2070, passive, one seed, 203 seasons). Loss by electricity in the solver: total loss times the printed share, two digits.

| Season | Missing electricity, before / now | Outage model, before / now | Solver, before / now |
|---|---|---|---|
| 2053 summer | 75 / 21 GWh | 470 / 202 million EUR | about 410 / 190 |
| 2053 autumn | 91 / 104 GWh | 602 / 642 million EUR | about 510 / 610 |

The same two blackouts come (hour 623, and 2,161 in place of 2,165 of the season); their size changes with the pace that was drawn. The outage model stays above the solver, which has no households. Both use the same closed hours, so the join is checked and not the size.

## Weak points

One seed and no player in the long run. Untreated nutrients run downstream without loss. No recorded blackout was found that tests the water or sewage of the model as a whole. Heat, flood depth and the cost of emergency power stay estimates.
