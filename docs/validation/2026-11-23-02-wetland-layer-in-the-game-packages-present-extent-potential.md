# 2026-11-23: wetland layer in the game packages (present extent, potential without lakes, sensitivity)

Runs: `upstream-cli basin` with the calibration command of the catchment and fixed parameters (`--params`:
`wetlands/runs/params-off.txt` of the entry above for the Traun and Greimpersdorf, the package parameters
`units-200/params-basin-karst.txt` for the upper Ybbs at Opponitz), outputs in
`data/processed/<catchment>/wetlands/wetgame/runs/`; extent tables in `wetlands/wetgame/units-200/` (the
pipeline step writes the same tables as `wetlands/units-<n>/present.csv` and `potential.csv`). Validation
period, flood peak = mean annual maximum daily flow.

**Present extent (CORINE 1990, classes 411 and 412) at fixed parameters:**

| Catchment | Extent | KGE | NSE | NSE(log) | MAM7 sim (m3/s) | Flood peak (m3/s, bias) |
|---|---|---|---|---|---|---|
| traun-steeg | off | 0.882 | 0.786 | 0.806 | 6.45 | 174.2 (-12.0 %) |
| traun-steeg | CORINE, 1.04 km2 (0.17 %) | 0.882 | 0.786 | 0.807 | 6.45 | 174.2 (-12.0 %) |
| ybbs-greimpersdorf | off | 0.875 | 0.762 | 0.714 | 9.14 | 303.8 (-11.3 %) |
| ybbs-greimpersdorf | CORINE, 0.31 km2 (0.03 %) | 0.875 | 0.762 | 0.714 | 9.14 | 303.8 (-11.3 %) |
| ybbs-opponitz | off | 0.851 | 0.745 | 0.710 | 6.18 | 149.2 (-24.2 %) |
| ybbs-opponitz | CORINE, 0.31 km2 (0.06 %) | 0.851 | 0.745 | 0.709 | 6.18 | 149.2 (-24.2 %) |

In the game (landcover, water bodies, quality, water use and the campaign; test
`real_wetland_layer_keeps_the_discharge_of_the_package`, packages `data/export/ybbs-opponitz-wetgame` against
`ybbs-opponitz`, same seed, 120 seasons from spring 1950): outlet volume -0.022 %, largest season difference 0.17 %,
largest daily difference 0.20 m3/s at a mean of 18.9 m3/s, sum of the yearly maxima +0.025 %. The CORINE layer
changes the discharge by less than the calibration noise, so **the store is active in the game by default** (not only
as storage for restoration). Restoring towards the potential is a player choice and changes the hydrology as below.

**GLWD v2 without modelled lakes (restoration potential).** The GLWD cells of the four modelled lakes of the Traun
(Hallstaetter See, Grundlsee, Altausseer See, Gosausee: 4 of 17 GLWD water bodies in the window) and the Lunzer See
(upper Ybbs) are removed: Traun 21.0 to 17.2 km2 (3.42 to 2.79 %), upper Ybbs 10.3 to 9.9 km2 (2.03 to 1.95 %);
Greimpersdorf has no water-body table and keeps 13.6 km2. Traun at fixed parameters: KGE 0.875 without the lake cells
against 0.873 with them (off 0.882), NSE 0.784 (0.784), NSE(log) 0.814 (0.815), MAM7 6.47 (6.47), flood-peak bias
-12.1 % (-12.1 %). Recalibrated (DDS 1500, seed 1, `log-recal-glwd2-nolakes.txt`): calibration KGE 0.891, validation
KGE 0.873, NSE 0.753, NSE(log) 0.800, MAM7 7.00/7.22, flood-peak bias -2.9 % (with the lake cells: 0.878, 0.767,
0.815, 6.65, -8.5 %; off: 0.882, 0.786, 0.806, 6.45, -12.0 %). Low flows and flood peaks improve, KGE and NSE get
worse: the rule "on only where validation does not worsen" keeps GLWD out of the calibrated hydrology.

**Extents against the open mire inventories of the Umweltbundesamt** (CC BY 4.0, `docs/verification.md` 8.1; the
Moorinventar 2025 itself is not open). Rasterised on the 25 m grid (`wetland_rasters.py mires`):

| Catchment | CORINE 1990 | GLWD v2 without lakes | of which peatland classes 24/25 | Mire cadastre 1911 | Moorschutzkatalog 1992 (points) |
|---|---|---|---|---|---|
| traun-steeg | 1.04 km2 | 17.2 km2 | 13.0 km2 | 1.93 km2 | 123 |
| ybbs-opponitz | 0.31 km2 | 9.9 km2 | 4.9 km2 | 0 | 10 |
| ybbs-greimpersdorf | 0.31 km2 | 13.6 km2 | 5.4 km2 | 0 | 10 |

- Area: GLWD gives 9 times the mapped mires of 1911 in the Traun and 17 to 44 times CORINE. GLWD is a diffuse field
  (wetland percentages above zero on 57 % of the Traun, 34 % of the upper Ybbs): as a restoration potential it is
  an upper bound, not a map of drained mires. The 1911 cadastre lists no mire in the Ybbs catchments.
- Position: 116 of the 123 points of 1992 in the Traun lie within 500 m of a GLWD wetland cell, but 85 % of the
  catchment does (no skill beyond chance); 25 of 123 lie within 500 m of CORINE wetland, which covers 1.1 % of the
  catchment (about 18 times chance). In the upper Ybbs 8 of the 10 points lie within 500 m of CORINE (0.4 % of the
  area). Of the 1911 mire area in the Traun 0.21 km2 is CORINE wetland today and 1.29 km2 lies in cells where GLWD has
  some wetland, but GLWD puts only 0.05 km2 of wetland area on those cells.
- Conclusion: CORINE is the spatially specific but incomplete present extent (most of the 123 small mires of the
  catalogue are below its 25 ha minimum mapping unit); GLWD is an area-generous potential. Both uses stand as
  documented assumptions; a better potential would be the 1911 cadastre where it has mires (Traun) plus peat soils.

**Sensitivity of the store parameters** (one at a time, -50 % / +50 %; `wetlands/wetgame/sens/*.toml`), fixed
parameters, validation period. With the CORINE extent nothing moves in either catchment (largest change: Traun with
the contributing ratio 5, MAM7 +0.2 %, flood peak -0.1 %). With the potential extent (GLWD without lakes), change
against off:

| Variant | Traun KGE | Traun MAM7 | Traun peak | Greimpersdorf KGE | Greimpersdorf MAM7 | Greimpersdorf peak |
|---|---|---|---|---|---|---|
| base (200/600 mm, ratio 10, 10 days) | -0.007 | +0.3 % | -0.1 % | +0.002 | -1.6 % | -0.4 % |
| normal depth 100 / 300 mm | -0.007 / -0.007 | +0.3 / +0.3 % | -0.1 / -0.1 % | +0.003 / +0.001 | -1.5 / -1.8 % | -0.6 / -0.1 % |
| maximum depth 300 / 900 mm | -0.007 / -0.007 | +0.3 / +0.3 % | -0.1 / -0.1 % | -0.001 / +0.004 | -2.2 / -1.0 % | +0.3 / -1.1 % |
| both depths -50 / +50 % | -0.007 / -0.007 | +0.3 / +0.3 % | -0.1 / -0.1 % | +0.000 / +0.004 | -1.9 / -1.1 % | +0.1 / -0.9 % |
| contributing ratio 5 / 15 | -0.010 / -0.007 | +1.2 / +0.3 % | -1.3 / -0.1 % | +0.007 / +0.002 | +1.6 / -1.9 % | -1.6 / -0.3 % |
| release time constant 5 / 15 days | -0.007 / -0.007 | +0.3 / +0.3 % | -0.1 / -0.1 % | +0.002 / +0.002 | -1.9 / -1.6 % | -0.5 / -0.3 % |

- The outlet scores are insensitive to the depths and the release constant: against the base values, +-50 % moves
  KGE by at most 0.003, MAM7 by 0.6 percentage points and the flood peak by 0.7 points. The Traun does not react to them at all at three digits (daily flows
  differ by up to 8 m3/s, but the Hallstaetter See at the outlet smooths the difference). The contributing ratio
  matters most, because with ratio 10 many units already route all their runoff through the wetland (`fr_imp` = 1);
  ratio 5 halves that share.
- Direction of the effect: more wetland lowers the flood peak a little (0.1 to 1.6 %); its effect on the low flows
  depends on the balance of slow release and open-water evaporation (1.05 ET0): the Traun gains (+0.3 to +1.2 %),
  the Ybbs mostly loses (-1 to -2 %). Draining therefore sharpens floods, but does not lower the low flows in the
  model where the wetland evaporates more than it releases; the game's effect texts say so.
- Literature: no SWAT application in an Alpine or Central European catchment with stated wetland depths or `WET_FR`
  was found (`docs/verification.md` 8.1). The values stay design estimates; the uncertainty above (at most 0.01 in
  KGE, 2 % in MAM7, 2 % in the flood peak at the potential extent) is smaller than the calibration noise.
