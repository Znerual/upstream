# 2026-12-27: State tickets: model tests and the unseen test on Vorarlberg 2014 (failed)

Command: `cargo run --release -p upstream-game --example economy2_state_tickets -- TRANSPORT [SPREAD]`. Method: `docs/research/klimaticket.md`, sections 12 and 13; protocol `ef7c8bbf`, prediction `38568f26`, both before the outcome was read. **Switch `state_tickets.enabled` off; no change of the default game.**

| Test | Result | |
|---|---|---|
| Passengers in Vienna for the step of 2012 | +1.5 % (record -2.4 to +5.6) | passed |
| Year 2024 unchanged | within 0.04 % | passed |
| Nobody counted twice | failed first by up to 3.3 %, passed after a repair of the renewal | passed |
| Repeal, earlier law, price from 0 to 2,500 EUR | | passed |
| Holders by state, end of 2023 and 2025 (figures seen before) | 7 of 16 off by more than 15 % | **failed** |
| **Unseen: Vorarlberg 2014**, passes for the whole state | +237 % per adult against +508 % (passes from +254 %) | **failed** |
| Unseen: Vienna 2026 | no open number of passes at a date of 2026 | open |

The response of Vienna is too strong for the other states. Nothing was fitted to the failed figures; they are spent.
