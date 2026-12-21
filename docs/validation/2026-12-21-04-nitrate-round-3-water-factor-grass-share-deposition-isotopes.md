# 2026-12-21: Nitrate round 3: water factor, grass share, deposition, isotopes and body land-use scaling

Question: after entry 2026-12-21-03, can the remaining nitrate errors be closed by the leaching water factor, the
grass/livestock split, atmospheric deposition, isotope-based residence time, or a body-polygon land-use scaling? All
variants are neutral or negative; main (`462f535`) stays unchanged. Scores: GZUEV bodies with cover >= 0.25, 38 / 36
bodies in halves 0 / 1; main groundwater 0.49 / 0.50, x2 0.76 / 0.72; rivers 0.34 / 0.29, all 0.32, x2 0.95.

| Variant | Groundwater half 0 / half 1 (|log|, x2) | Rivers half 0 / half 1 (all |log|, x2) | Verdict |
|---|---|---|---|
| Leaching water factor constant (no dryness factor) | 0.47 / 0.50, 0.76 / 0.72 | 0.36 / 0.29 (0.33, 0.92) | mixed; not adopted |
| Weaker water factor: 0.5 / 0.65 / 0.8 / 1.0 at 0 / 50 / 100 / 300 mm | 0.48 / 0.50, 0.76 / 0.72 | 0.34 / 0.29 (0.32, 0.94) | neutral; not adopted |
| `grass_livestock_share = 0.5` | 0.48 / 0.49, 0.76 / 0.72 | 0.34 / 0.31 (0.33, 0.93) | neutral, rivers worse |
| `grass_livestock_share = 0.25` | 0.49 / 0.49, 0.76 / 0.75 | 0.34 / 0.33 (0.34, 0.93) | rivers worse |
| `deposition_leaching = 0.1` | 0.52 / 0.57, 0.74 / 0.72 | 0.38 / 0.34 (0.36, 0.82) | worse |
| `deposition_leaching = 0` | 0.68 / 0.76, 0.61 / 0.56 | 0.47 / 0.46 (0.47, 0.78) | much worse |

The constant water factor raises the arable east (Parndorfer 0.25 to 0.34, Marchfeld 0.58 to 0.77, Weinviertel 0.52 to
0.69) but raises the Molasse hills even more (Hügelland zwischen Mur und Raab 2.57 to 2.78, Raab West 3.40 to 4.43); the
weaker factor does the same less strongly. The deposition term is needed: reducing its leaching fraction lowers the
model everywhere and turns the median groundwater ratio from 0.95 to 0.59 (0.1) or 0.59 (0). Grass share 0.5 lowers
the hills slightly (Raab West 3.40 to 3.30, Rheintal 2.61 to 2.31) but rivers get worse.

**Isotopes (Wasser-Isotopenkarte, Umweltbundesamt, CC BY 4.0; GPKG copied to `data/raw/wasser-isotopenkarte`).** 2,188
sites; 3,327 recent (2010-2026) groundwater tritium samples at 1,203 sites; 164 units and 90 resolved bodies have a
recent tritium mean. Correlation of body tritium with log(model/observed): -0.12 overall (half 0 -0.25, half 1 +0.05),
too weak for a residence-time/redox proxy; not used. The file has no chemistry (only stable isotopes and tritium).

**Body land-use scaling (further polygons).** Scaling the unit concentration by the body's crop/grass leaching weight
relative to the unit's (local intensity per cell, from the unit's crop and grass surplus) gives 0.480 overall vs 0.492,
x2 0.757 vs 0.730; half 0 0.481 vs 0.483, half 1 0.478 vs 0.502. The gain is small and needs the groundwater body
polygons as model compartments (validation-only data now); it does not change the main error groups (east low, hills
high). A linear cross-half regression of body log errors on crop/grass share, manure, recharge, slope, clay and SOC
fitted on half 0 did not improve half 1 beyond 0.502 to about 0.495 (clay alone 0.469, likely noise with n = 36).
Not implemented.

Outcome: the remaining errors are local/structural (arable east/gravel bodies and the Molasse hills) rather than a
global water-factor, grass-share or deposition setting; the data blocker of entry 2026-12-21-03 remains. Scripts and
outputs in `data/logs/nitrate2/` (`run_lw.sh`, `run_share.sh`, `run_dep.sh`, `body_polygon_test5.py`, `lw-*`, `gls*`,
`dep*`).
