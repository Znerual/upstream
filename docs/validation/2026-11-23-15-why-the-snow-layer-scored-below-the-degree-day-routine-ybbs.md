# 2026-11-23: why the snow layer scored below the degree-day routine (Ybbs at Opponitz)

Question: with calibrated melt factors the snow layer (Pellicciotti, KGE 0.775 calibration,
0.804 validation) stayed clearly below the degree-day routine (0.834 / 0.839) although it has
more free parameters. Same set-up as below (units-200, aquifer, karst, objective KGE +
KGE(log), 5000 DDS runs, runs in `data/processed/ybbs-opponitz/snowdiag/`).

Findings, ranked by effect:

1. **Bug: the calibrated melt factors were never used.** `simulate_basin` built the snow layer
   from the undecoded base parameters; `decode_snow` was called only for the spring series.
   All earlier `--snow` calibrations therefore simulated the published hourly constants
   converted to daily units (Pellicciotti TF 1.2, SRF 2.6, TT 1 C) while DDS moved only the
   land parameters; the "calibrated" melt factors in `params-basin-karst-snow.txt` were
   random-walk values that influenced only the spring comparison. Fixed (test:
   `snow_melt_parameters_in_the_vector_reach_the_simulation`). This explains the whole gap
   to the degree-day run and also the earlier statement that the radiation models "need
   calibrated melt factors": they were calibrated only on paper.
2. **Bug: precipitation correction before the partition.** The layer multiplied precipitation by
   a rain-fraction-weighted correction and then split the result into rain and snow again,
   so the rain fraction entered twice inside the transition band (-3 to 1.9 C). `SnowParams`
   now has `rain_correction` and `snow_correction`, applied after the partition (as in the
   land routine); `Basin::with_snow` copies them with the thresholds. Effect on its own is
   small; it is needed for the equivalence below.
3. **Liquid holding and refreezing are not neutral.** The layer defaults to holding 5 % of the
   solid water and refreeze factor 0.05, uncalibrated. Degree-day melt in the layer
   (`--snow degree-day-layer`, factor and threshold from the land vector) with holding and
   refreezing zero reproduces the land routine exactly (calibration KGE 0.834, validation
   0.838, identical to the land path; basin test
   `degree_day_snow_layer_reproduces_the_land_routine`). With the defaults, the same
   parameters score 0.826 / 0.827 and, recalibrated, 0.828 / 0.836: holding costs about 0.007
   calibration KGE and 0.025 NSE(log). A daily lumped model with a soil store does not
   benefit from a pack holding water.
4. **The data do not support a radiation term here.** After the fix and with holding and
   refreezing off, the calibrated Pellicciotti shortwave factor is 0.002 to 0.005 mm per MJ
   (published daily conversion 2.6, bound 0 to 4), the Hock radiation factor 0.0002 (bound
   0 to 0.05), threshold 0.01 to 0.03 C: the optimum is temperature-index melt with
   TF 1.7 mm per K and day (land degree-day factor 1.87, threshold 0.35). Parameters are
   interior, not at bounds; more DDS evaluations do not change this (15,000 runs: degree-day
   0.836 / 0.832, Pellicciotti 0.837 / 0.829 calibration / validation KGE). Plausible
   reasons: units are 20 to 30 km2 at one mean elevation with ERA5-Land radiation (9 km, no
   slope, aspect, shading or forest canopy; terrain factor 1), and daily discharge of a
   karst catchment smooths melt timing.
5. **Energy balance has too much melt and sublimation.** Uncalibrated, it melts early (March
   melt 133 mm versus 99 mm for degree-day, May 18 versus 45 mm; discharge bias May -26 %,
   January -11 %), sublimates about 34 mm per year (ET 635 versus 601 mm) and scored 0.798 /
   0.832 (calibration / validation KGE). With roughness length and fresh and aged albedo
   calibrated (`snow_roughness_m`, `snow_albedo_fresh`, `snow_albedo_aged`; new) it reaches
   0.828 / 0.839; the optimum wants an almost constant albedo of 0.82 to 0.85 (aged albedo at
   the upper bound 0.85), roughness 3.8 mm: it suppresses shortwave and turbulent melt, i.e.
   the same message as 4.
6. **No error in forcing or units.** ERA5-Land radiation is in MJ m-2 day-1 (mean 11.9, April to
   August 16.5 to 19.4), vapour pressure kPa, wind 1.3 m s-1, pressure from elevation, day
   of year and latitude per unit correct; temperature is the mean of tmin and tmax on both
   paths. Calibration setup: the land degree-day factor and threshold stay in the DDS vector
   on the snow path and are searched without effect (two wasted dimensions of 22 to 25).

Results, calibration 1963-1992 / validation 1993-2023 (KGE / NSE / NSE(log)); springs are the
normalised KGE of Reithbachquelle / Steinbachquelle:

| Snow model | Calibration | Validation | Springs |
|---|---|---|---|
| Degree-day, land routine | 0.835 / 0.70 / 0.73 | 0.836 / 0.72 / 0.71 | 0.71 / 0.67 |
| Degree-day layer, holding 0.05, refreezing 0.05 | 0.828 / 0.69 / 0.71 | 0.836 / 0.71 / 0.70 | 0.67 / 0.67 |
| Pellicciotti, holding 0.05, refreezing 0.05 | 0.827 / 0.69 / 0.70 | 0.833 / 0.71 / 0.69 | 0.71 / 0.66 |
| Pellicciotti, no holding or refreezing | 0.838 / 0.69 / 0.73 | 0.818 / 0.70 / 0.70 | 0.65 / 0.69 |
| Pellicciotti, no holding, 15,000 runs | 0.837 / 0.70 / 0.73 | 0.829 / 0.71 / 0.71 | 0.68 / 0.68 |
| Hock, no holding or refreezing | 0.837 / 0.69 / 0.72 | 0.829 / 0.71 / 0.71 | 0.66 / 0.69 |
| Energy balance, uncalibrated, holding 0.05 | 0.798 / 0.61 / 0.61 | 0.832 / 0.69 / 0.63 | 0.69 / 0.62 |
| Energy balance, calibrated albedo and roughness, no holding | 0.828 / 0.66 / 0.68 | 0.839 / 0.71 / 0.67 | 0.70 / 0.63 |

Seasonal bias of mean discharge, 1963-2023 (degree-day / Pellicciotti without holding):
March +10.8 / +8.8 %, April +5.7 / +3.6 %, May -12.6 / -13.0 %, September to November
+17 to +25 / +16 to +23 %: the May deficit and the autumn excess are common to every melt
model and come from the groundwater and soil side, not from snow.

Conclusion: with the bugs fixed, the radiation-aware snow layer matches the degree-day
routine in calibration and is about 0.01 below it in validation for Pellicciotti and Hock
(0.818 to 0.829 versus 0.836; the extra radiation term fits noise), and the calibrated energy
balance equals it in KGE (0.839) with lower NSE(log). Nothing in this catchment favours the
radiation models, so the land degree-day routine stays the default. Use the snow layer when a
process the degree-day routine lacks is needed (sublimation, albedo, climate-change
response to radiation) and then with `--snow-holding 0 --snow-refreeze 0` until those two are
calibrated or justified. Radiation melt needs slope, aspect and canopy corrections of the
forcing before it can pay off. New CLI options: `--snow degree-day-layer`, `--snow-holding`,
`--snow-refreeze`, `--water-series FILE` (basin-mean snow, rain, snowfall, melt, ET and runoff
per day).
