# 2026-11-23: lake outflow, Traun at Steeg (Seeausfluss) below the Hallstaetter See

Catchment `traun-steeg` (eHYD HZB 205146, 615.2 km2, daily discharge 1951-2023, DEM catchment
615.2 km2, 25 units of 5 km). Water bodies (`waterbodies` step, HydroLAKES + GDW + GLOBathy), four
placed on the network: Hallstaetter See (unit 9 = outlet unit, source catchment 588 km2, snapped
593.3 km2, snapped 71 m), Grundlsee, Altausseer See and the Gosausee reservoir (1911, hydropower
rule curve; 25.5 Mm3). Wolfgangsee and two small lakes lie outside the catchment. Calibration
1963-1992, validation 1993-2023, 3000 DDS evaluations, objective KGE + log-KGE + MAM7, aquifer and
karst, Penman-Monteith:

| Run | Cal. KGE | Val. KGE | Val. NSE | MAM7 sim/obs (val.) | velocity | log10 K (m/s) |
|---|---|---|---|---|---|---|
| With water bodies, calibrated | 0.905 | 0.885 | 0.781 | 6.72/7.22 | 2.93 m/s | -5.37 |
| Without water bodies, same parameters | 0.794 | 0.734 | 0.520 | 5.49/7.22 | | |
| Without water bodies, recalibrated | 0.903 | 0.883 | 0.775 | 6.54/7.22 | 0.46 m/s | -2.49 |

Outflow dynamics 1963-2023 (same parameters, with and without the lakes; observed in the first
row): mean annual maximum 202 m3/s (observed), 185 (with), 249 (without); day-to-day
autocorrelation 0.917, 0.962, 0.891; coefficient of variation 0.93, 0.91, 1.07. The lakes cut the
mean annual flood peak by 26 % and bring the variability back to the observed value; the water
body is the only change between the two runs, and without it the KGE drops by 0.11 to 0.15.
Findings:

- A recalibration without the lake reaches the same KGE, but only by moving two river and aquifer
  parameters to implausible values: the flow velocity falls from 2.9 to 0.46 m/s and the
  hydraulic conductivity of the aquifer rises by three orders of magnitude, so the calibration
  imitates the lake's damping with the river and the aquifer. With the lake the parameters stay
  where the Ybbs catchments put them (karst conduit and matrix constants of the same order).
- Lake level (eHYD water level at the Seeausfluss gauge, 1977-2016 with 14,426 days; compared as
  levels above the lowest point against the gauge in cm, no level was calibrated): correlation of
  daily levels 0.91; standard deviation 0.41 m simulated against 0.35 m observed; 5-95 % range
  1.26 against 1.06 m (regression slope 0.76); monthly mean anomalies follow the observed seasonal
  cycle to within 0.07 m (lowest in winter -0.35 against -0.28 m, highest in May +0.43 against
  +0.45 m). The weir is derived from the HydroLAKES mean outflow and a 0.5 m design head, with no
  data of the real outlet.
- HydroLAKES volume of the Hallstaetter See (263 Mm3, mean depth 34 m) is much lower than lake
  surveys give; the flattest allowed storage-area shape is used because GLOBathy's maximum depth
  is below that mean depth. The level amplitude depends on the area (7.8 km2), not the volume.
- Reservoir path: the Gosausee follows its rule curve (hydropower: full in autumn, drawn down in
  winter) and the dams of other regions use the same code (tests for balance, placement in the
  construction year, run-of-river detection). The Ybbs catchments hold no dam of the data sets
  (only the Danube dam at the mouth).
