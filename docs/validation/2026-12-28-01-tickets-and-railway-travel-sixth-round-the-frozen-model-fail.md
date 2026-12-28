# 2026-12-28: Tickets and railway travel, sixth round: the frozen model fails on new cases; stays off

Model frozen at `2469e9af`, no refit. Amendment with the rules, cases, inputs and predictions `9b8ad4bf`, committed before the new outcomes were read once. Method, cases, sources and limits: `docs/research/klimaticket.md`, section 17. Programs and outcomes: `data/logs/mobility/ticket6` (not in the repository). Commands for the known tests: `economy2_passengers tickets|history|next|counterfactual` and `economy2_state_tickets`.

| Test | Criterion | Result |
|---|---|---|
| (a) ticket without a record, 8 new cases | within half to twice in 80 % | **failed**, 2 of 8: free cards 1.1 to 4.1 times the model, paid passes 0.29 to 0.52 times |
| (b) price change of an existing pass | five cases | **open**, one case: Madrid 2009 -10.6 % against -2.5 % |
| (c) railway abroad over five years | mean error 0.7 points a year, three countries | **failed**, 1.71 over Israel, Serbia, South Korea, Taiwan and Amtrak (people alone 2.34) |
| R1 railway 2025 against 2024 (known) | within 2 points | passed, +1.8 against +0.9 % |
| R2 railway 2008 to 2015, 2015 to 2019 (known) | 0.7 points a year | passed, -0.44 and -0.18 |
| R3 railway 2019 to 2023, to 2024 (known) | record inside the range, middle within 5 points | passed, +6.6 and +12.6 against +8.9 and +12.0 % |
| R4 effect of the national ticket (known) | at most +8.0 % | passed, +7.5 % |
| R5 fares abroad, 57 events, 43 of them new | 45 right signs; slope 0.5 to 2, lower end above zero | **failed**, 32 signs; slope 0.54 [0.20, 0.91]. New events alone 22 of 43, slope 0.34 |
| R6, T2c and S8 for the time before the record | same curve | passed |

All 43 new events of R5 are rises of the fare. The Netherlands dropped out of (c), because Eurostat has no person-km for 2014; two other sources disagree on the direction, and the test fails with either.

`passengers`, `tickets.enabled` and `state_tickets.enabled` stay off; no code changed, so the campaigns do not change.
