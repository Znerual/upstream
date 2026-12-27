# 2026-12-26: Snow and heat slow passenger trains less than goods trains

Protocol before the runs: `docs/research/mobility-model.md`, section 11. Loss of time against the values of the freight model; fit on odd, test on even weeks of one year of Austrian train runs.

| | Fit | Test | Squared error with the fit / freight value / no loss | Outcome |
|---|---|---|---|---|
| Snow, 1 to 30 cm | -0.06 [-0.40, 0.48] | 0.27 [-0.19, 0.41] | 0.044 / 0.200 / 0.031 | freight value refuted; fit **failed** against no loss |
| Heat, from 32 °C | 0.067 [0.021, 0.145] | 0.18 [0.08, 0.26] | 0.011 / 0.544 / 0.027 | freight value refuted; the size **did not repeat** |

**Decision.** Snow 0, heat 0.067, both marked as estimated. Lost time on slow lines 3.28 to 3.12 M hours a year. Days, closures and the cold still come from the freight model. Not tested: goods trains, more than 30 cm of snow, below -20 °C; there the freight values stay.
