# 2026-12-27: Klimaticket: effect on railway travel by a counterfactual

Command: `cargo run --release -p upstream-game --example economy2_passengers -- counterfactual TRANSPORT RECORD`. Protocol, donors and bounds: `docs/research/klimaticket.md`, sections 10 and 11.1; protocol committed before in `7bf2336b`. **No change of the default game.**

Question: how much railway travel did the national and state tickets add? Record over a run of the model without tickets, times the after-effect of the pandemic in ten countries without such a ticket.

| | Record against 2019 | Model without tickets | Effect, middle | Range |
|---|---|---|---|---|
| 2022 | -3.1 % | +8.1 % | +4.3 % | -8.7 to +12.2 % |
| 2023 | +9.5 % | +11.5 % | +4.1 % | -8.9 to +18.2 % |
| 2024 | +12.4 % | +14.3 % | -0.8 % | -9.3 to +15.8 % |

**The range contains zero in every year: the record does not prove an effect.** Without the after-effect of the pandemic the middle of 2023 would be -1.8 %. The game shows 0 to 18 % and no single figure. This estimates the effect; it is no test of the model.
