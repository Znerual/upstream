# 2026-12-26: Growth of travel, and the Klimaticket test that now fails

Method and split: `docs/research/mobility-model.md`, section 8; result in 8.1. Recorded input, growth over the period.

| | Model | Record | Outcome |
|---|---|---|---|
| Railway 2008 to 2015 (fit) | +14.8 % | +18.0 % | |
| Railway 2015 to 2019 (test) | +8.9 % | +11.6 % | passed |
| Railway 2019 to 2024 (test) | +18.3 % | +12.8 % | **failed** (mean yearly error) |
| Car 1996 to 2007 (fit) | +12.1 % | +14.2 % | |
| Car 2012 to 2017 (test) | +9.3 % | +10.3 % | passed |
| Car 2017 to 2024 (test) | +3.4 % | -2.1 % | **failed**, wrong sign |
| Klimaticket, railway 2019 to 2023, settled | +21.2 % | +9.0 % | **failed** |

**Decision.** No constant was set on the test periods. The failures stay open; the effect of a cheap ticket is shown as uncertain. The coupling stays off.
