# 2026-11-23: frozen ground (CFGI), optional, off by default

Formulation, constants and sources: `docs/modules/soil-frost.md`. 1500 DDS runs, seed 1, with and without the routine
on the Ybbs at Opponitz and Greimpersdorf and the Traun at Steeg: validation KGE 0.849 / 0.849, 0.875 / 0.872 and
0.882 / 0.882 (off / on), winter flood maxima unchanged within DDS noise (still 20-40 % low), frozen ground on only
1-6 % of the days. No open soil frost or soil temperature record exists for Austria that could validate the index
(GeoSphere ground-state codes are too sparse, TAWES soil temperature starts in 2026). The routine stays off in all
catchment configurations.

### Frozen ground against soil temperature (2026-11-23)

Details, method and tables: `docs/modules/soil-frost.md`, section "Validation against soil temperature". Data: ERA5-Land
soil temperature layers 1-4 and snow depth for the 64 nodes of the catchments, 1950-2023 (CC-BY), and DWD CDC daily soil
temperature at 5, 10 and 20 cm with air temperature and snow depth for 13 Bavarian stations (CC BY 4.0); the licences are
in `docs/verification.md`, section 9. Scored on November to March days, model = CFGI of `upstream-cli basin --soil-frost 1
--frost-units` with the existing calibrations (`frost/off/params.txt`), frozen above 69.5 degrees C days.

| Source | Depth | Hit rate | False alarm rate | HSS | Frozen days per winter obs / model |
|---|---|---|---|---|---|
| DWD, 12 stations | 5 / 10 / 20 cm | 0.18 / 0.24 / 0.33 | 0.006 / 0.007 / 0.014 | 0.25 / 0.33 / 0.41 | 7.9-46 / 0.5-10 (5 cm) |
| ERA5-Land ybbs-opponitz | 0-7 cm | 0.06 | 0.003 | 0.09 | 29.6 / 1.9 |
| ERA5-Land ybbs-greimpersdorf | 0-7 cm | 0.10 | 0.007 | 0.14 | 33.3 / 3.2 |
| ERA5-Land traun-steeg | 0-7 cm | 0.01 | 0.000 | 0.02 | 50.8 / 0.8 |

The literature constants detect little frozen ground. A cut-off at 30 degrees C days (frozen band 16.5 / 43.5 instead of
56 / 83) raises the HSS to 0.48 / 0.49 / 0.37 (DWD 5 / 10 / 20 cm) and 0.32 / 0.39 / 0.08 (ERA5-Land Opponitz /
Greimpersdorf / Traun), with frozen days per winter 27.0 / 35.4 / 9.4 against 29.6 / 33.3 / 50.8 in the three
catchments; leave-one-station-out on DWD 0.43 against 0.31. The snow density 250 kg/m3 and the decay 0.97 are not
contradicted by the data. With the parameters of the off calibration and the proposed band the discharge scores change by
-0.01 (Opponitz NSE(log) 0.691 to 0.690), -0.03 (Greimpersdorf NSE(log) 0.711 to 0.677, mean annual flood maximum
-11.3 % to -8.8 %) and 0 (Traun) in validation. The routine stays off by default and the band stays 56 / 83 until the
calibrations are rerun with the proposal. The Soil frost map view shows the diagnostic index (literature constants).

### Recalibration with the frozen band 16.5 / 43.5 (2026-11-23)

Question: does soil frost with the new band (`band30`: cut-off 30, band 16.5 / 43.5 degrees C days) improve a catchment
enough to become its default? Setting: each catchment's configured objective (`kge-logkge-mam7`), periods (Greimpersdorf
1979-2000 / 2001-2023) and 1500 DDS runs, written to `data/processed/<catchment>/frost/{band30,band30-s2,off-s2}/`
(`build_region.py <toml> --steps calibrate --variant band30 --soil-frost 1 --frost-band 16.5,43.5 --evaluations 1500 [--seed 2]`).
Rows "off" are the existing `frost/off` calibration (seed 1) and a new seed 2; "default" is the catchment's current parameter
file `units-200/params-basin-karst.txt` (3000 runs, seed 1, no frost). Frozen days, correlation, onset, thaw and HSS come from
`upstream-cli frost validate era5` against ERA5-Land layer 1 (0-7 cm); for the off and default rows the index is the diagnostic one
with the literature band (cut-off 69.5), for the band30 rows it is the band of the calibration (cut-off 30). DJF max bias: mean annual
maximum (December to February winter years) of simulated over observed daily flow, minus 1.

ybbs-opponitz

| Run | Cal KGE | Val KGE | Val NSE | Val NSE(log) | Val MAM7 sim/obs | DJF max bias cal / val (%) | Frozen days per winter model / ERA5 | Winter-count correlation | Onset / thaw error (d) | HSS layer 1 |
|---|---|---|---|---|---|---|---|---|---|---|
| default (3000 runs, seed 1) | 0.792 | 0.851 | 0.745 | 0.710 | 6.18/6.03 | -37.9 / -27.8 | 1.8 / 29.6 | 0.310 | +29.2 / -25.0 | 0.087 |
| off, seed 1 | 0.820 | 0.849 | 0.720 | 0.691 | 5.98/6.03 | -30.6 / -21.3 | 1.9 / 29.6 | 0.329 | +30.0 / -30.7 | 0.090 |
| off, seed 2 | 0.812 | 0.802 | 0.698 | 0.672 | 6.24/6.03 | -30.5 / -19.7 | 2.1 / 29.6 | 0.339 | +32.0 / -38.6 | 0.098 |
| band30, seed 1 | 0.815 | 0.813 | 0.691 | 0.664 | 6.36/6.03 | -29.8 / -19.8 | 32.0 / 29.6 | 0.523 | +4.8 / -5.3 | 0.341 |
| band30, seed 2 | 0.809 | 0.830 | 0.712 | 0.663 | 6.30/6.03 | -33.2 / -23.4 | 33.0 / 29.6 | 0.530 | +5.0 / -8.5 | 0.327 |
| off, 3000 runs, seed 2 | 0.831 | 0.793 | 0.665 | 0.685 | 6.08/6.03 | -29.0 / -17.7 | 2.3 / 29.6 | 0.388 | +30.6 / -37.1 | 0.113 |
| band30, 3000 runs, seed 1 | 0.813 | 0.778 | 0.658 | 0.660 | 6.58/6.03 | -29.7 / -18.6 | 35.6 / 29.6 | 0.509 | +4.8 / -5.1 | 0.338 |
| band30, 3000 runs, seed 2 | 0.817 | 0.801 | 0.673 | 0.660 | 6.57/6.03 | -33.6 / -20.8 | 31.2 / 29.6 | 0.522 | +7.5 / -8.3 | 0.330 |

ybbs-greimpersdorf

| Run | Cal KGE | Val KGE | Val NSE | Val NSE(log) | Val MAM7 sim/obs | DJF max bias cal / val (%) | Frozen days per winter model / ERA5 | Winter-count correlation | Onset / thaw error (d) | HSS layer 1 |
|---|---|---|---|---|---|---|---|---|---|---|
| default (3000 runs, seed 1) | 0.853 | 0.886 | 0.772 | 0.759 | 9.10/9.65 | -21.9 / -23.7 | 2.8 / 33.3 | 0.288 | +35.7 / -19.6 | 0.126 |
| off, seed 1 | 0.854 | 0.875 | 0.762 | 0.714 | 9.14/9.65 | -17.5 / -22.1 | 3.2 / 33.3 | 0.322 | +35.9 / -23.2 | 0.136 |
| off, seed 2 | 0.852 | 0.886 | 0.773 | 0.741 | 8.87/9.65 | -19.2 / -23.6 | 3.0 / 33.3 | 0.308 | +36.3 / -23.9 | 0.127 |
| band30, seed 1 | 0.827 | 0.864 | 0.748 | 0.725 | 8.44/9.65 | -15.7 / -23.5 | 28.8 / 33.3 | 0.631 | +9.4 / -7.4 | 0.389 |
| band30, seed 2 | 0.828 | 0.842 | 0.716 | 0.707 | 9.55/9.65 | -12.7 / -20.6 | 39.3 / 33.3 | 0.646 | +7.2 / +2.1 | 0.376 |

traun-steeg

| Run | Cal KGE | Val KGE | Val NSE | Val NSE(log) | Val MAM7 sim/obs | DJF max bias cal / val (%) | Frozen days per winter model / ERA5 | Winter-count correlation | Onset / thaw error (d) | HSS layer 1 |
|---|---|---|---|---|---|---|---|---|---|---|
| default (3000 runs, seed 1) | 0.905 | 0.885 | 0.781 | 0.804 | 6.72/7.22 | -39.0 / -24.7 | 0.8 / 50.8 | 0.225 | +26.0 / -74.0 | 0.018 |
| off, seed 1 | 0.904 | 0.882 | 0.786 | 0.806 | 6.45/7.22 | -42.0 / -25.0 | 0.8 / 50.8 | 0.225 | +26.0 / -75.0 | 0.018 |
| off, seed 2 | 0.858 | 0.833 | 0.722 | 0.771 | 7.91/7.22 | -25.1 / -9.2 | 1.0 / 50.8 | 0.263 | +34.0 / -86.5 | 0.021 |
| band30, seed 1 | 0.865 | 0.841 | 0.758 | 0.754 | 6.74/7.22 | -46.6 / -38.4 | 12.0 / 50.8 | 0.448 | +6.4 / -84.4 | 0.097 |
| band30, seed 2 | 0.856 | 0.853 | 0.775 | 0.776 | 6.84/7.22 | -30.0 / -18.6 | 13.7 / 50.8 | 0.450 | +7.0 / -76.9 | 0.104 |

Opponitz has three more rows: its band30 NSE(log) stayed below every off run, so the comparison was repeated with 3000 runs (the
configured number; band30 seeds 1 and 2, off seed 2; off seed 1 is the default row).

Findings.
- Seed noise is large. Two DDS seeds of the same configuration differ by up to 0.05 in validation KGE (Opponitz off 0.849 and
  0.802; Traun off 0.882 and 0.833) and 0.03 in NSE(log). Single-seed differences below that say nothing.
- Frost timing improves clearly in all three catchments. Frozen days per winter go from 2 to 32-33 at Opponitz (ERA5-Land
  29.6), from 3 to 29-39 at Greimpersdorf (33.3) and from 1 to 12-14 at Traun (50.8); the layer 1 HSS from 0.09-0.11 to 0.33-0.34,
  0.13-0.14 to 0.38-0.39 and 0.02 to 0.10; the onset error from +30 to +5 days (Opponitz) and from +36 to +8 days (Greimpersdorf).
  The recalibrated parameters keep what the off parameters with the band already gave (HSS 0.32 / 0.39 / 0.08).
- Discharge does not follow. Opponitz: validation KGE 0.813 / 0.830 against 0.849 / 0.802 (equal within noise, means 0.822 and
  0.826), but NSE(log) 0.664 / 0.663 against 0.691 / 0.672 and, at 3000 runs, 0.660 / 0.660 against 0.710 / 0.685: lower in all
  four pairs (-0.01 to -0.05), the low flows pay for the winter water. Greimpersdorf: KGE 0.864 / 0.842 against 0.875 / 0.886
  (both seeds worse, mean -0.028), NSE(log) 0.725 / 0.707 against 0.714 / 0.741. Traun: KGE 0.841 / 0.853 against 0.882 / 0.833
  (mean -0.01), NSE(log) 0.754 / 0.776 against 0.806 / 0.771 (mean -0.02); its frost match stays poor (HSS 0.10, 12-14 of 51 days).
- The winter flood bias does not improve consistently. Validation DJF max bias, band30 against off (seed 1 / seed 2): Opponitz
  -19.8 / -23.4 % against -21.3 / -19.7 %, Greimpersdorf -23.5 / -20.6 % against -22.1 / -23.6 %, Traun -38.4 / -18.6 % against
  -25.0 / -9.2 %. Winter flood maxima stay 20-30 % too low even when the frozen days match ERA5-Land, so frozen ground is not what
  the model's winter floods are missing.

Decision: frozen soil is not adopted in any catchment. The rule was validation KGE and NSE(log) not worse within the seed noise, and a
better winter flood bias or frost timing. The frost timing is better everywhere, but Opponitz loses NSE(log) in every pair, Greimpersdorf
loses KGE in both seeds, and Traun loses on both scores in the mean and has no usable frost match. All catchment configurations and
parameter files are unchanged (`soil_frost` and `soil_frost_band` unset). The band stays available, `[calibration] soil_frost = true` with
`soil_frost_band = [16.5, 43.5]`, for experiments and the diagnostic.
