# 2026-12-28: Tickets and railway travel, eighth round: free rides and pass prices abroad, two of six tests fail; stays off

Test data reserved in `9382e47f` and protocol in `0c7c19f9` before any fit; four amendments before any test outcome was read, one of which took back an earlier one (section 19.7); freeze in `356145af`; then each outcome was read once. Method, cases, sources and limits: `docs/research/klimaticket.md`, section 19. Programs and data: `data/logs/ticket-travel-8` (not in the repository).

New is one constant: rides that become free raise trips by `ln` +0.278 (+32 %), at once, fitted to 20 documented American events. All others are the frozen ones of rounds 5 to 7. Power before the test: a true law passes each criterion in 83 % or more of the draws, a wrong one in 9 % or less.

| Test, unseen cases | Limit | Result |
|---|---|---|
| F1 rides free, United States, 21 events | 0.75 to 1.25 of the prediction | passed, 0.89 [0.44, 1.38] |
| F2 rides free, France, 4 events | 0.5 to 1.5 | **failed**, 2.68 [1.06, 2.93] |
| F3 ordinary fares, 14 Japanese and 15 American steps | elasticity within 0.15 | passed, -0.12; Japan alone -0.33 |
| P1 price of a pass, Japan, 26 steps | elasticity within 0.15 | passed, 0.00, because two errors cancel |
| P1 for school passes alone, 14 steps | the same | **failed**, 0.163 |
| B1 service, United States and France | elasticity within 0.1 of 0.525 | passed, 0.44 |

Places with an event scatter more than the frozen power runs assumed: from the cases themselves a true law passes F1 in 66 % and the school passes in 55 %. Those two results say little either way; F2 misses by far more than its limit.

`passengers`, `tickets.enabled` and `state_tickets.enabled` stay off; no code changed, so campaigns, references, scenario targets and old saves do not change.
