# 2026-11-23: wetland store (module `wetlands`), Traun at Steeg and Ybbs at Greimpersdorf

Setup: `upstream-cli basin ... --wetlands TABLE` (SWAT wetland store, `docs/modules/wetlands.md`; parameters of
`regions/common/wetlands.toml`, none calibrated), the calibration vector unchanged, DDS 1500 evaluations,
seed 1, objective KGE + log-KGE + MAM7, aquifer and karst, Penman-Monteith, same command as the `calibrate`
step with the water bodies (Traun) or the springs (Ybbs). Years: Traun 1963-1992 calibration, 1993-2023
validation as asked; **Ybbs 1979-2000 and 2001-2023 (its configured years)**, because the Greimpersdorf record
starts in 1977 and has no 1963-1992. Wetland tables: `corine` = CORINE 1990 classes 411 and 412 (remaining
mapped extent: 0.17 % of the Traun catchment, 0.03 % of the Ybbs), `glwd2` = GLWD v2 wetland classes (potential
extent: 3.4 % and 1.3 %); WorldCover class 90 has no cell in either catchment. Outputs are in
`data/processed/<catchment>/wetlands/runs/` (logs, parameters, simulated series).

Recalibrated (every variant calibrated separately), validation period; flood peak = mean annual maximum daily
flow, simulated against observed:

| Catchment | Variant | Cal. KGE | Val. KGE | Val. NSE | Val. NSE(log) | MAM7 sim/obs (val.) | Flood-peak bias (val.) |
|---|---|---|---|---|---|---|---|
| traun-steeg | off | 0.904 | 0.882 | 0.786 | 0.806 | 6.45/7.22 | -12.0 % |
| traun-steeg | CORINE 1990 | 0.903 | 0.880 | 0.770 | 0.794 | 6.49/7.22 | -11.2 % |
| traun-steeg | GLWD v2 | 0.901 | 0.878 | 0.767 | 0.815 | 6.65/7.22 | -8.5 % |
| ybbs-greimpersdorf | off | 0.854 | 0.875 | 0.762 | 0.714 | 9.14/9.65 | -11.3 % |
| ybbs-greimpersdorf | CORINE 1990 | 0.852 | 0.875 | 0.763 | 0.718 | 9.09/9.65 | -12.1 % |
| ybbs-greimpersdorf | GLWD v2 | 0.844 | 0.880 | 0.771 | 0.648 | 8.05/9.65 | -18.2 % |

Same parameters, no recalibration (the parameters of the run without wetlands; the effect of the store alone),
validation period: Traun CORINE identical to off to three digits; Traun GLWD v2: KGE 0.873 (off 0.882), NSE
0.784 (0.786), NSE(log) 0.815 (0.806), MAM7 6.47 (6.45), flood-peak bias -12.1 % (-12.0 %); Ybbs CORINE identical
to off; Ybbs GLWD v2: KGE 0.877 (0.875), NSE 0.762 (0.762), NSE(log) 0.709 (0.714), MAM7 8.99 (9.14), flood-peak
bias -11.6 % (-11.3 %).

Findings:

- The effect of the store on discharge is small. The mapped wetlands (CORINE, 0.03 to 0.17 % of the area)
  change nothing measurable; with the potential extent of GLWD v2 (1.3 to 3.4 %) the same parameters move the
  score by at most 0.01 in KGE, and the flood peak and the low flow hardly at all, because only the share
  `fr_imp = 10 x share` of the runoff passes the wetland (13 to 34 %) and the store holds at most 600 mm over
  3 % of the area. Both catchments are karst-dominated and, for the Traun, lake-dominated, so the lake and the
  karst stores already carry the damping.
- Recalibrated, the differences are the size of the calibration noise at 1500 evaluations (the parameters move
  by several percent), but they do not improve consistently: the Traun gains in NSE(log), MAM7 and flood-peak
  bias with GLWD and loses 0.019 in NSE and 0.004 in KGE; the Ybbs gains 0.005 in KGE and 0.009 in NSE and
  loses 0.066 in NSE(log) and 1.1 m3/s in MAM7 (the wetland evaporation, 1.05 x ET0 over 1.3 % of the area,
  takes water from the low flows, which no parameter of the calibration can give back).
- Decision (rule: enable by default only where validation does not worsen): **wetlands stay off by default** in
  both catchments. CORINE is neutral (no gain, so nothing to enable), GLWD worsens the validation NSE(log),
  MAM7 and flood peak of the Ybbs and the NSE of the Traun. `[wetlands] enabled = true` in a catchment TOML
  switches the optional `wetlands` step and the game package component on; the store is meant for the game
  lever (drain, restore), where the stored depth and the extent are scenarios, not for the discharge fit.
- Caveats: the extents are not validated against a wetland inventory (GLWD includes modelled floodplain and
  forested peatland that may be drained or forest in fact; the GLWD lacustrine classes 08 and 09 border the
  Hallstaetter See and the Gosausee, which are modelled as lakes), the depths and the draining ratio are
  estimates, and no sensitivity run over them was made (both followed up in the entry "wetland layer in the game
  packages" below). The comparison cannot support or reject a wetland
  effect on floods in a catchment with several percent of wetland, which none of the available catchments is.

Game test package: `data/export/ybbs-opponitz-wetlands` (copy of `ybbs-opponitz` with the landscape component
`wetlands` from GLWD v2, 2.0 % of the catchment, written by `export_landscape --wetlands`). Superseded by the default layer of the
next entry (present extent CORINE, GLWD as restoration potential).
