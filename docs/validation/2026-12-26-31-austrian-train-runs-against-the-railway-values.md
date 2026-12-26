# 2026-12-26: Austrian train runs and timetable against the railway values

Protocol written before the download: `docs/research/mobility-model.md`, section 10; result in 10.1. 2.06 M passenger train runs in 371 days.

| | Result | Outcome |
|---|---|---|
| D1: longer time by load, 0.02 in use | -0.0005 to 0.0013 by the matching of trains to lines, not to be told from zero | 0.02 **refuted**; no usable replacement |
| D2: snow to 30 cm, heat, cold | loss of speed a tenth to a half of the values in use, in the cold equal; speed misses in 6 of 8 tested classes | **failed**: values too strong for passenger trains |
| D3: later than 5.5 minutes, long distance / local | 25.0 / 8.0 % at the last point against 17.7 / 5.2 % in the report | long distance **failed** |
| D4: time by line within 10 % | 17 of 45 lines (2027), 16 of 48 (2024); the sum fits within 3 % | **failed** |

**Decision.** No value was changed. Proposed: times of the base year from the timetable of 2024; 0.002 for the load. The snow and heat values belong to the freight model. More than 30 cm of snow, less than -20 °C and goods trains could not be tested.
