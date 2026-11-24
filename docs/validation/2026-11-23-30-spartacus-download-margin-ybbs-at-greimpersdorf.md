# 2026-11-23: SPARTACUS download margin (Ybbs at Greimpersdorf)

The SPARTACUS window was the catchment bbox, so the western and southern edge of the terrain grid had no cell (finding 4 of
the forcing audit below). `pipeline/spartacus_download.py --margin-deg` and `build_region.py` (`[climate]
spartacus_margin_deg`, default 0.05 degrees for every region, raw folder `data/raw/spartacus/<name>-margin<m>`) widen it.
Rebuilt into new folders only (`data/processed/ybbs-greimpersdorf/margin0.05/`: `spartacus-raw/`, `units-40-forcing/`,
`units-200-forcing/`); the forcing and parameter files of the catchment are unchanged.

- Window 47.60-48.25 N, 14.55-15.35 E (before 47.65-48.20 N, 14.60-15.30 E): 73 x 62 cells instead of 63 x 54, 100 % of the
  terrain cells mapped.
- **units-40 builds**: all 950 units at 100 % gridded and reanalysis coverage (before: unit 201 at 0 %, seven more between 11 and
  46 %, the guard stopped the build).
- **units-200**, forcing difference (1961-2023, the gridded period; before 1961 the scaled reanalysis follows the same change):
  only units 3, 5 and 8 change. Unit 5 (80 % covered before): precipitation 957.9 -> 965.6 mm/yr (+0.81 %, daily r 0.9999,
  largest daily change 1.6 mm), t_min -0.03 K, t_max -0.04 K. Unit 3: +0.21 %; unit 8: -0.05 %. Catchment mean precipitation
  1366.1 -> 1366.4 mm/yr (+0.02 %).
- Simulation with the default parameters (`units-200/params-basin-karst.txt`) on the new forcing: calibration 1979-2000 KGE 0.854
  (unchanged), validation 2001-2023 KGE 0.886 (0.887 on the old forcing), NSE 0.772 (unchanged), MAM7 validation 9.06 against 9.05
  m3/s (observed 9.65).
- Recalibration with the configured objective (`kge-logkge-mam7`), 3000 evaluations and the default seed, on the new forcing
  (`margin0.05/calibration/`) and, as a control, on the old forcing (`margin0.05/control-old-forcing/`), 369 s each:

| run | cal. KGE | val. KGE | val. NSE | val. KGE(log) | val. MAM7 sim/obs m3/s | val. Jul-Sep KGE |
|---|---|---|---|---|---|---|
| default parameters, old forcing | 0.854 | 0.887 | 0.772 | 0.881 | 9.05 / 9.65 | 0.873 |
| default parameters, new forcing | 0.854 | 0.886 | 0.772 | 0.881 | 9.06 / 9.65 | 0.873 |
| recalibrated, old forcing (control) | 0.850 | 0.875 | 0.754 | 0.871 | 9.29 / 9.65 | 0.775 |
| recalibrated, new forcing | 0.847 | 0.885 | 0.770 | 0.865 | 8.55 / 9.65 | 0.812 |

  The two recalibrations differ by as much from each other as from the default (the DDS optimum of 3000 evaluations moves
  between equally good parameter sets), and neither beats the default parameters, which keep their scores on the new forcing.

Proposal: switch ybbs-greimpersdorf (and ybbs-greimpersdorf-below-opponitz, same grid and window) to the margin forcing and keep the
current parameters; no recalibration is needed. Steps for the switch: `build_region.py <toml> --steps climate --force` (downloads into
the margin folder and rebuilds `spartacus-raw/` and both forcing packages; `--force` also redoes the other outputs of that step),
or copy the three folders of `margin0.05/` into place. Until then `build_region.py` warns that `spartacus-raw/` was converted from a
download without the margin.

Switched on 2026-11-24: ybbs-greimpersdorf uses the three folders of `margin0.05/` (old ones in `pre-margin-backup/`), and
ybbs-greimpersdorf-below-opponitz was rebuilt with `--steps climate` from the same margin download (all 19 and 497 units at 100 %
gridded coverage). The calibrated parameters are kept.
