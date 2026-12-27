# 2026-12-26: Sediment gauges before and after the repair of the settling in lakes

Question: does the repair of 2026-12-26-08 (settling in lakes with little or no outflow) make the fit to the measured suspended loads worse? That entry had not looked.

`country run` on the 10 km network with the inputs of the step `validate`, 30 eHYD gauges, 2008 to 2023, mean annual load on the days with observations. "Before" is `sediment/mod.rs` of main 7ec6b8af, "after" that of main 12e29f6f, all else the same.

| | Before | After |
|---|---:|---:|
| Mean absolute logarithm of simulated over observed | 0.5611 | 0.5612 |
| Median ratio; quartiles | 0.87; 0.46 / 1.17 | 0.87; 0.46 / 1.17 |
| Gauges within a factor of 2 | 21 of 30 | 21 of 30 |
| Largest change at a gauge: Hart im Zillertal (Ziller) | 0.811 | 0.809 |
| Load leaving the country, t a year | 11,093,906 | 11,092,862 |

No other gauge moves by more than 0.1 %. **The repair does not change the fit.** It acts on lakes that let out little water, and little of the load passes them.

**The fit has fallen since 2026-12-16**, when 24 of 30 gauges lay within a factor of 2 and the median was 0.98. The model of the sediment did not change between the two (its constants are the same); the hydrology did (channel routing, rain day, parameter sets of the units). Which of these moved the loads was not traced. The lowest ratios now are the Grossache (0.12), the Brixentaler Ache (0.14), the Enns at Trautenfels (0.24) and the Lech (0.29), the highest the Steyr (3.66).

Reproduce: `upstream-cli country run ... --sediment data/processed/austria/sediment/units-50 --sediment-gauges CSV --sediment-owner AUT` (`docs/modules/sediment.md`, section 4).
