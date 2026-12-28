# 2026-12-28: Tickets and railway travel, seventh round: two laws and a slower response fail on unseen cases; stays off

Test data reserved in `38eeb8ed` and protocol committed in `7526614d` before any fit; constants and predictions frozen in `8adf8d8d`; then each outcome was read once. Twelve model forms, no amendment. Method, cases, sources, limits and a proposal: `docs/research/klimaticket.md`, section 18. Programs and outcomes: `data/logs/mobility/ticket7` (not in the repository).

Model: a free card is held by 0.585 of those entitled; a paid pass by those whose spending at single fares exceeds the price (`k` -8.9, `S` 6.4); travel answers to fares as before in the long run (0.216), with half of it after two years; the railway baseline stays, because none of four other forms was better in 31 countries (2.2 points a year with the country left out).

| Test | Criterion | Result |
|---|---|---|
| (a) tickets without a record, 7 unseen cases | within half to twice in 80 % | **failed**, 5 of 7: free cards 3 of 3, paid passes 2 of 4 |
| (b) price change of an existing pass, 9 unseen Japanese railways | 80 % right signs, slope 0.5 to 2 | **failed**, 4 of 9; slope 0.28 [-0.96, 0.98] |
| (c) railway over five years, Japan, Canada and Hong Kong, unseen | mean error 0.7 points a year | **failed**, 1.42 (Japan 0.41, Canada 1.44, Hong Kong 2.40; people alone 1.59) |
| R5 fares, 45 unseen events | 36 right signs; slope 0.5 to 2, lower end above zero | **failed**, 30 signs; slope 1.29 [-0.16, 3.09]. United States 16 of 20, cities 8 of 10, areas over five years 5 of 13, Japan 1 of 2 |
| R1 to R4 (known) | as before | passed, with both speeds of the response |
| R6 as amended (known) | as before | passed; the model of the game is unchanged |

A fault of the frozen program mixed trips and person-km for three areas; without it R5 has the same 30 signs and a slope of 0.69 [-0.35, 1.53]. Before the freeze the chance to pass was computed for true laws: 3 % for the signs of R5, 5 % for (c).

`passengers`, `tickets.enabled` and `state_tickets.enabled` stay off; no code changed, so the campaigns do not change.
