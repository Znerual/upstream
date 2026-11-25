# 2026-11-25: Oetztal precipitation homogenised against Obergurgl, recalibration and warming sensitivity

Branch `sim/quality-weather-glacier`. Every model of the Oetztaler Ache at Tumpen was far too negative on the
Hintereisferner (HEF) in 1963-1977 (-486 to -723 against -169 mm w.e. per year observed). Question: is the forcing of
the 1960s biased over the glaciers, and if so, what does a correction change?

**Data.** GeoSphere Austria daily station data (Stationsdaten-v2 1 d, `klima-v2-1d`, CC BY 4.0, commercial use with
attribution): Obergurgl (station 66, 1,941 m, combined record 1953 on, the new station 17301 from 1999) and Vent
(17305, 1,908 m, 1940 to 1977). WGMS Fluctuations of Glaciers 2026-02-10 (doi:10.5904/wgms-fog-2026-02-10, open
access with citation): Vernagtferner (VF, 489) winter balance 1966 on; the HEF winter balance starts only in 2013, so
VF is the measured accumulation of the 1960s. The forcing package is that of `units-200` (SPARTACUS 1961 on, scaled
ERA5-Land before); HEF lies in unit 21, VF in 22, Vent in 19, Obergurgl in 20.

**The forcing is too dry before 1979, the temperature is not biased.** Means per period, winter = October to April
(mm), temperature June to September:

| | 1963-1977 | 1978-1992 | 1993-2007 | 2008-2023 |
|---|---:|---:|---:|---:|
| Obergurgl gauge, winter precipitation | 404 | 418 | 460 | 441 |
| Forcing at Obergurgl's unit | 308 | 458 | 511 | 491 |
| Forcing at HEF's unit | 383 | 506 | 538 | 516 |
| Forcing at VF's unit | 308 | 435 | 466 | 449 |
| VF winter balance (m w.e.) | 0.90 | 0.99 | 0.88 | 0.85 |
| Forcing minus Obergurgl, June-September temperature (K) | -4.66 | -4.54 | -4.41 | -4.34 |

The gauge and the measured accumulation stay level while the forcing rises by 30 to 50 %. Year by year, the ratio of
the forcing to the gauge at Obergurgl's unit is about 0.75 from 1957 to 1977 and 1.12 from 1979 on; the ratio of the
forcing to the Vent gauge is constant (1.1 to 1.27 at Obergurgl's unit, 1955 to 1977): the grid followed Vent, whose
own ratio to Obergurgl drifted from 0.6 to 0.85 and which closed in 1977. A network change, not undercatch of a
single gauge (the model's snow and rain corrections apply to every year alike). The temperature difference changes by
0.3 K over sixty years, the lapse rate to the higher unit; no warm bias in the 1960s.

**Correction** (`upstream-cli homogenise`, `upstream_sim::homogenise`, `docs/modules/snow-glacier.md`, "Homogenised
precipitation"): per unit the annual ratio to the Obergurgl gauge from 1961 on, SNHT (Alexandersson 1986) by binary
segmentation, 95 % critical values by simulation, segments of at least five years, breaks before 1990 only; every
segment scaled to the level of the last by the ratio method per half-year. 21 of 30 units are adjusted; units 0 to 8
have no significant break. Breaks and factors (October-March / April-September):

| Unit | Breaks | Factor before the first break | Factor between the breaks |
|---|---|---|---|
| 20 (Obergurgl) | 1968, 1979 | 1.695 / 1.251 | 1.393 / 1.073 |
| 21 (HEF) | 1968, 1980 | 1.436 / 1.170 | 1.203 / 1.024 |
| 22 (VF) | 1973, 1979 | 1.479 / 1.135 | 1.254 / 1.023 |
| 9 to 13 (middle valley) | 1968 to 1973 | 1.18 to 1.35 / 1.10 to 1.14 | - |

After the correction the winter precipitation at HEF is 477, 516, 538 and 516 mm, at VF 414, 440, 466 and 449 mm over
the four periods. Check against the independent VF winter balance (forcing winter precipitation per metre of winter
balance, sums over the years): 1966-1971 312 before and 445 after, 1972-1977 386 and 477, 1979-1990 443 (unchanged),
1991-2005 515, 2006-2023 564; the corrected early years now sit at the level of the 1980s (the later rise is the
warming: more winter melt and rain at the tongue). The one-break version of the test (first attempt) found single
breaks between 1964 and 1979 and spurious ones at the end of the series; binary segmentation and the five-year minimum
remove both. The second break in 1968 to 1973 is real for the grid against Obergurgl but does not appear against Vent:
whether the gauge or the grid moved then cannot be told from these stations; the correction follows the continuous
gauge, which the glacier accumulation supports.

**Recalibration** (once, as recorded for this catchment: layered soil, DDS 1,500 evaluations, batch 4, seeds 1 and 2,
objective `kge-logkge-mam7-balance-var`, calibration 1963-1992, 4 threads, 6 to 7 minutes each; `soil/layered-hom-s1`,
`-s2`). Seed 2 has the best objective and replaces the parameters of `units-200` (`params-source.txt`).

| Run | Objective | KGE cal / val | HEF balance cal / val | VF balance cal / val |
|---|---:|---:|---:|---:|
| Observed | | | -380 / -1137 | -149 / -875 |
| Before: s1 on the original forcing (in use) | 0.9318 | 0.926 / 0.903 | -652 / -976 | -150 / -902 |
| Before: s2 on the original forcing | 0.9155 | 0.887 / 0.867 | -631 / -952 | -138 / -890 |
| s1 parameters on the corrected forcing, not recalibrated | - | 0.875 / 0.886 | -583 / -1007 | -3 / -913 |
| Recalibrated s1 | 0.9300 | 0.929 / 0.911 | -462 / -817 | -133 / -697 |
| **Recalibrated s2 (adopted)** | **0.9349** | **0.927 / 0.930** | **-619 / -971** | **-148 / -918** |

Mean balance per period (mm w.e. per year) and warming sensitivity: least-squares slope of the annual balance
(hydrological years 1963 to 2023) on the June to September forcing temperature over the glacier's units (band-area
weighted, 1969 bands), the same temperature for the observed and the modelled balance (as in the entry "turbulent heat
flux", re-implemented; the previous script's folder no longer exists, the baseline values are reproduced exactly):

| Glacier, years | Observed | Before s1 | Before s2 | s1 on corrected forcing | Recalibrated s1 | **Recalibrated s2** |
|---|---:|---:|---:|---:|---:|---:|
| HEF 1963-1977 | -169 | -664 | -656 | -466 | -348 | **-558** |
| HEF 1978-1992 | -591 | -639 | -604 | -701 | -579 | **-680** |
| HEF 1993-2007 | -924 | -789 | -772 | -834 | -709 | **-820** |
| HEF 2008-2023 | -1337 | -1148 | -1127 | -1168 | -919 | **-1124** |
| HEF change | -1168 | -484 | -471 | -703 | -572 | **-566** |
| **HEF sensitivity, mm w.e. per K** | **-506** (r -0.76) | -387 (r -0.73) | -389 (r -0.71) | -439 (r -0.77) | -309 (r -0.83) | **-360** (r -0.70) |
| VF 1963-1977 | 99 | -100 | -120 | 169 | -12 | **-35** |
| VF 1978-1992 | -365 | -240 | -237 | -207 | -296 | **-317** |
| VF 1993-2007 | -640 | -631 | -634 | -629 | -539 | **-694** |
| VF 2008-2023 | -1096 | -1141 | -1158 | -1180 | -860 | **-1149** |
| VF change | -1196 | -1041 | -1038 | -1349 | -848 | **-1115** |
| **VF sensitivity, mm w.e. per K** | **-473** (r -0.79) | -523 (r -0.85) | -526 (r -0.85) | -584 (r -0.88) | -376 (r -0.89) | **-493** (r -0.85) |

**Findings.**

1. The forcing of the 1960s and 1970s was 25 to 40 % too dry over the upper valley (network change), and the
   correction is justified by the gauge and by the VF accumulation. Temperature is not biased.
2. With the adopted recalibration, VF is close in every period, its change from the first to the last period is
   -1115 against -1196 observed (before -1041) and its warming sensitivity -493 against -473 (before -523). Discharge
   improves in validation (KGE 0.930 against 0.903).
3. HEF gains only about 100 mm w.e. per year in 1963-1977 (-558 against -664; observed -169) and its sensitivity stays
   at -360 against -506 (before -387). The precipitation explains a part of the HEF bias of the 1960s; the rest is
   specific to HEF: with the same forcing correction VF fits and HEF does not, and the calibration cannot satisfy
   both (seed 1 fits HEF better in 1963-1992 with half the ice melt factor and then loses both glaciers after 1993).
   Candidates: the 1969 start geometry of HEF (its long low tongue), the band precipitation gradient (at its bound 0
   in every run), or the representativeness of unit 21. Not pursued here.

**Not changed.** The country model's glacier donor (`regions/austria/params/donor-calibration/oetztaler-ache-tumpen`)
is calibrated on the country forcing, which is not homogenised; the country package is unchanged. The Oetztal
`units-40` forcing and the exported Oetztal package (`data/export/oetztaler-ache-tumpen`) were not rebuilt.

**Reproduce.** `upstream-cli homogenise data/processed/oetztaler-ache-tumpen/units-200/forcing --reference
data/raw/geosphere-daily/66.csv --from-year 1961 --last-break-year 1990` (the pipeline: `build_region.py
regions/austria/catchments/oetztaler-ache-tumpen.toml --steps climate`, which downloads the reference with
`pipeline/geosphere_daily_download.py` and homogenises both unit blocks), then `--steps calibrate --variant-root soil
--variant layered-hom --seeds 1,2 --batch 4 --threads 4 --set soil_layers=1`, the package with `--steps display`.
