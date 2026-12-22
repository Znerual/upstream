# 2026-12-22: Mapped deposition and the Austrian MONERIS loss law: a better nitrate candidate

Question: the candidate of entry 2026-12-22-02 was too weak. Is there a published value for the nitrogen lost underground in
the south-eastern hills, and a better candidate? Austria 10 km, campaigns from 1961, means 2015-2019, mean absolute log
ratio, halves 0 / 1. **Both parts below are in the code as opt-in, off for Austria; the switch waits for a decision.**

## What was wrong

1. **Deposition is counted twice on farmland.** The model leaches 12 kg N/ha of deposition from all land. The Austrian
   balance (Eurostat aei_pr_gnb) already has it as an input (item I_OTH_DEP, 15 kg N/ha in the series used), as the Austrian
   Environment Agency confirms (report REP-1003, section 10).
2. **Deposition is not uniform.** EMEP MSC-W on 0.1 degrees gives forests 8 to 29 and open land 6 to 20 kg N/ha (10th to 90th
   percentile of the units, 2015-2019), high on the northern rim of the Alps and low in the inner and southern Alps.
3. **The dry east gets too small a leaching share, the hills too small a loss.** The Austrian adaptation of MONERIS
   (STOBIMO Naehrstoffe, final report 2011, sections 4.2.4.3 and 4.3, tables 12 and 16) has no dryness factor and a loss that
   depends on the water and the rock. For weakly permeable loose rock it gives Raab West 1.2 and Mur-Raab 1.9 mg N/L in the base
   flow (measured 1.1 and 1.7), and in the seepage Parndorfer Platte 14.9 and Wulkatal 15.6 (20.6 and 14.3).

No value specific to the Neogene of the south-east was found. The assignment of rock types to the four classes of the report is
ours; its coefficients were fitted to Austrian river loads, so the rivers here are not fully independent of them.

## Results (direct runs)

| | Groundwater | Within factor 2 | Rivers | Within factor 2 |
|---|---|---|---|---|
| Current model | 0.499 / 0.502 | 0.71 / 0.69 | 0.325 / 0.332 | 0.91 / 0.95 |
| EMEP deposition outside the farms, leaching 0.25 as before | 0.491 / 0.491 | 0.74 / 0.78 | 0.329 / 0.302 | 0.89 / 0.93 |
| the same with the mixing volume | 0.480 / 0.451 | 0.76 / 0.81 | 0.309 / 0.292 | 0.91 / 0.93 |
| Loss law, seepage share 0.2 everywhere | 0.559 / 0.403 | 0.71 / 0.86 | 0.233 / 0.250 | 0.96 / 0.90 |
| Loss law, 0.3 everywhere | 0.545 / 0.421 | 0.68 / 0.81 | 0.233 / 0.263 | 1.00 / 0.88 |
| **Loss law, 1 on flat land to 0.1 at 5 % slope** | **0.469 / 0.410** | 0.71 / 0.81 | **0.255 / 0.257** | 0.93 / 0.90 |

The loss law includes the EMEP deposition. The two numbers of the last row were chosen on half 0 (lowest sum of the
groundwater and river error); neighbours (0 to 0.15, 5 to 7 %) stay below the current model in all four scores. The mixing
volume adds nothing to it (0.462 / 0.412).

Change against the current model, 95 % of a paired bootstrap: rivers -0.072 [-0.130, -0.013], groundwater -0.060 [-0.136,
+0.016]. The river gain is significant; the groundwater gain is not on its own.

**Ybbs check** (not used for the choice), mg NO3/L:

| | Measured | Current | Loss law |
|---|---|---|---|
| Molasse | 27.0 | 24.9 | 21.6 (limit 21.6, missed by the second digit) |
| Flysch | 8.1 | 7.4 | 7.8 |
| Quaternary | 26.9 | 28.1 | 26.1 |
| Limestone, Greimpersdorf / Opponitz | 4.5 | 2.3 / 1.8 | 4.7 / 4.1 |

**Bodies**, model over measured, current to loss law: Parndorfer Platte 0.34 to 0.77, Wulkatal 0.33 to 0.40, Wiener
Becken-Ostrand 0.31 to 0.36, Raab West 4.24 to 2.75, Mur-Raab 2.77 to 2.07, Marchfeld 0.87 to 1.31. Worse: Heideboden 3.5,
Seewinkel 2.6, Karawanken 2.6. Bodies above 50 mg NO3/L: 4 measured, 2 now, 4 with the law.

**Game**, passive to 2000: Austria 48.7 to 41.2 points (safe water in 1960 0.936 to 0.922, in 2000 0.965 to 0.932); Ybbs at
Greimpersdorf 61.9 both. If adopted, the reference campaigns, grades and scenario targets must be measured again.

## Limits

- The seepage share by slope is a fit without a source; the report only says that measured groundwater lies between the
  seepage and the base flow.
- The river nitrate takes the concentration of the cell; MONERIS lets base flow lose more on the last stretch.
- The deposition is constant in time; EMEP gives about 45 % more in 1990 than in 2015-2019.
- The law is not linear in the surplus, so a cut of the fertiliser lowers the nitrate by less than its share. The intake factor
  of the protection zones still assumes a linear answer.

Reproduce: region source `deposition = "emep"`, `nutrients.deposition_on_farmland = 0`, `nutrients.subsurface_seepage_share =
0.1`, `nutrients.subsurface_seepage_slope_pct = 5`. Without them the output is identical to before (checked byte by byte on
Austria). Scripts: `data/logs/audit-1222/` (`screen.py`, `stob.py`, `emul.py`, `mk.py`).
