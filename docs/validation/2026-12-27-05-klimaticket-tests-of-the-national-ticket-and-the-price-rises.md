# 2026-12-27: Klimaticket: tests of the national ticket and the price rises of 2025 and 2026

Commands: `economy2_passengers tickets`, `economy2_passengers prediction`. Tables: `docs/research/klimaticket.md`, sections 11.2 to 11.5. Switch `tickets.enabled`, **off**. No change of the default game.

**Prediction** in commit `46706d76`, before any figure after July 2025 was read. **Record:** answer 6816/AB of the ministry to Parliament, 23 December 2026. Tickets in force on 31 July 2026 against 31 July 2025, at equal population, after price rises of 10 % and 8 %:

| | Record | Prediction | Passes between | |
|---|---|---|---|---|
| U1 full price | -9.0 % | -10.4 % (-13.2 to -10.2) | -5.2 and -20.7 % | passed |
| U2 reduced price | -6.1 % | -9.8 % (-12.5 to -9.6) | -4.9 and -19.6 % | passed, near the limit |
| U3 railway person-km, first half of 2026 | not published | -0.5 to +1.1 % | | open |

Both records lie outside the predicted range itself. U2 is a sum of opposite changes: youth tickets -13 %, senior tickets +7 %. The number of holders in July 2025 is 21 % too low in the model. The test covers who buys a ticket, not what the ticket does to travel.

**Tests on known years:** T1a to T1c and T2a to T2e passed, most of them by construction.

- **T1d failed:** with the ticket railway travel grows by 14.9 to 26.6 % from 2019 to 2024, the record by 12.0 to 12.8 %. The model without any ticket already grows as fast as the record.
- **The check of the holders of 2024 failed:** 84 % of the record, 85 to 100 % asked for.

Effect of the ticket in the model at the price of 2024: railway +8.3 %, inside the range of the record (0 to 18 %).
