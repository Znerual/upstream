# 2026-11-24: layered soil and new donors (recalibration of all donors, country model)

Roadmap item 12 (`docs/modules/soil.md`) and seven new donor catchments for the regions where the country model had no
donor (`regions/austria/catchments/`, see the commit of the catchments for the gauge choice). Every donor was calibrated
once, with the layered soil: the four existing donors with their configured objectives and split-sample periods (Ybbs at
Greimpersdorf 1979-2000 / 2001-2023, the others 1963-1992 / 1993-2023; Oetztal 1500 DDS runs, Hargreaves, glacier balance
term) and the seven new ones with `kge-logkge-mam7`, 3000 runs, 1963-1992 / 1993-2023 (the Kamp record starts in 1976, the
Kainach and the Lafnitz in 1966, the Goellersbach in 1971). Three DDS seeds per catchment (two for the Oetztal); the donor
parameter file is the seed with the best calibration objective (`data/processed/<catchment>/units-200/params-basin-karst.txt`,
`params-source.txt` names the run; all runs in `data/processed/<catchment>/soil/<variant>/`). The new donors take their
forcing like the country units: SPARTACUS cut from the national files and ERA5-Land from the country model's 0.2 x 0.3 degree
lattice. All scores below are evaluations of the stored parameter files with the final code (including the aquifer fix at
the end of this entry).

### Donor calibrations, old against new

Old: the parameter file of the donor before (single soil store), scored with the same code and inputs. KGE / NSE / NSE(log)
per period; MAM7 in m3/s.

| Catchment | Run | Cal. KGE / NSE / NSE(log) | Val. KGE / NSE / NSE(log) | Val. MAM7 sim/obs |
|---|---|---|---|---|
| Ybbs at Opponitz | old | 0.793 / 0.698 / 0.723 | 0.851 / 0.745 / 0.710 | 6.18 / 6.03 |
| Ybbs at Opponitz | new (seed 2) | 0.816 / 0.666 / 0.715 | 0.770 / 0.669 / 0.687 | 6.53 / 6.03 |
| Ybbs at Greimpersdorf | old | 0.854 / 0.729 / 0.773 | 0.886 / 0.772 / 0.760 | 9.06 / 9.65 |
| Ybbs at Greimpersdorf | new (seed 1) | 0.853 / 0.734 / 0.777 | 0.882 / 0.769 / 0.750 | 8.59 / 9.65 |
| Traun at Steeg | old | 0.905 / 0.814 / 0.817 | 0.885 / 0.781 / 0.804 | 6.72 / 7.22 |
| Traun at Steeg | new (seed 2) | 0.906 / 0.813 / 0.828 | 0.881 / 0.770 / 0.785 | 5.76 / 7.22 |
| Oetztaler Ache at Tumpen | old | 0.922 / 0.878 / 0.914 | 0.927 / 0.868 / 0.932 | 4.24 / 3.78 |
| Oetztaler Ache at Tumpen | new (seed 1) | 0.926 / 0.878 / 0.932 | 0.902 / 0.877 / 0.944 | 3.97 / 3.78 |
| Lafnitz at Rohrbach (210997) | new (seed 3) | 0.763 / 0.534 / 0.618 | 0.666 / 0.399 / 0.503 | 1.25 / 1.22 |
| Gurk at Maitratten-Gnesau (212860) | new (seed 1) | 0.867 / 0.738 / 0.817 | 0.834 / 0.684 / 0.735 | 1.26 / 1.10 |
| Liesing at Kammern (211169) | new (seed 3) | 0.859 / 0.717 / 0.773 | 0.675 / 0.329 / 0.596 | 2.84 / 2.69 |
| Kainach at Voitsberg (211334) | new (seed 1) | 0.738 / 0.516 / 0.586 | 0.778 / 0.547 / 0.622 | 0.79 / 0.86 |
| Grosse Rodl at Rottenegg (205088) | new (seed 3) | 0.796 / 0.597 / 0.758 | 0.623 / 0.533 / 0.748 | 0.88 / 0.87 |
| Kamp at Zwettl (207944) | new (seed 1) | 0.815 / 0.628 / 0.645 | 0.796 / 0.685 / 0.719 | 1.48 / 1.44 |
| Goellersbach at Obermallebarn (208058) | new (seed 3) | 0.609 / 0.185 / 0.160 | 0.569 / 0.070 / 0.255 | 0.24 / 0.18 |

Before, the regionalised country model scored these seven gauges at KGE -1.94 (Lafnitz), -1.14 (Gurk), -1.23 (Liesing),
-0.66 (Kainach), 0.19 (Kamp), -0.63 (Goellersbach) in 1993-2023; the Grosse Rodl was not placed.

Seed noise and the soil structure (means over the seeds; validation KGE range; layered = the new soil, bucket = the single
store recalibrated in the same way, same seeds):

| Catchment | Bucket val. KGE (range) | Layered val. KGE (range) | Bucket / layered val. NSE(log) | Best cal. objective bucket / layered |
|---|---|---|---|---|
| Ybbs at Opponitz | 0.799 (0.793-0.805) | 0.811 (0.770-0.854) | 0.681 / 0.619 | 0.895 / 0.892 |
| Ybbs at Greimpersdorf | 0.886 (0.885-0.887) | 0.878 (0.872-0.882) | 0.742 / 0.726 | 0.912 / 0.913 |
| Traun at Steeg | 0.878 (0.871-0.885) | 0.879 (0.876-0.881) | 0.784 / 0.798 | 0.937 / 0.940 |
| Oetztaler Ache at Tumpen | 0.898 (1 seed) | 0.885 (0.867-0.903) | 0.895 / 0.913 | 0.905 / 0.932 |
| Lafnitz | 0.673 (0.665-0.680) | 0.655 (0.643-0.666) | 0.474 / 0.483 | 0.855 / 0.859 |
| Gurk | 0.807 (0.800-0.815) | 0.816 (0.801-0.834) | 0.696 / 0.693 | 0.916 / 0.925 |
| Liesing | 0.673 (0.659-0.687) | 0.663 (0.634-0.679) | 0.593 / 0.575 | 0.910 / 0.915 |
| Kainach | 0.768 (0.756-0.781) | 0.766 (0.750-0.778) | 0.645 / 0.555 | 0.835 / 0.845 |
| Grosse Rodl | 0.605 (0.587-0.624) | 0.619 (0.616-0.623) | 0.689 / 0.722 | 0.885 / 0.891 |
| Kamp | 0.732 (0.730-0.734) | 0.725 (0.647-0.797) | 0.650 / 0.661 | 0.873 / 0.879 |
| Goellersbach | 0.372 (0.130-0.614) | -0.132 (-1.274-0.569) | 0.236 / 0.170 | 0.731 / 0.741 |

Findings on the donors:

1. **The layered soil fits discharge as well as the bucket, not better.** The best calibration objective is higher with
   the layered soil in 10 of 11 catchments (by 0.001 to 0.027), the validation scores are equal within the seed noise
   (the spread of three seeds reaches 0.08 in validation KGE at Opponitz and the Kamp). Daily discharge at a gauge does
   not resolve where the soil water sits; the value of the layers is the game physics (section 4 of `soil.md`).
2. **The infiltration capacity is not identified by daily discharge.** It ends at or near the upper bound (500 mm/day,
   no infiltration excess) in 6 of 11 selected runs; Opponitz 80, Kainach 140, Greimpersdorf 185, Goellersbach 202 and the
   Grosse Rodl 319 mm/day keep some. `topsoil_share` lies between 0.12 (Traun) and 0.57 (Oetztal), `uptake_critical`
   between 0.30 (Kamp, at its bound) and 0.99. The levers stay active in the game: the class factors (cropland 0.6),
   compaction (one order of magnitude) and the dry-topsoil repellency bring even 500 mm/day into the range of summer storms.
3. **Opponitz is worse in validation than the old file** (KGE 0.770 against 0.851, NSE(log) 0.687 against 0.710): the seed
   with the best calibration objective (0.892; the old file reaches 0.882) is the weakest of three in validation (seed 3:
   0.854). The rule (best calibration objective) was kept; the other donors are within 0.02 of their old files.
4. **The new donors** are moderate to good in calibration (KGE 0.74 to 0.87) except the Goellersbach (0.61; an ephemeral
   Weinviertel brook with NSE near 0, beta 1.11 in validation and very unstable seeds: a known weakness of conceptual
   models in semi-arid lowland catchments). Validation drops at the Liesing (0.675, alpha fine, too dry 1993-2023) and the
   Grosse Rodl (0.623, too variable, alpha 1.31).

### Retest of frozen ground, the CO2 term and the glacier albedo

Same set-up, two seeds each, layered soil; families as above (mean validation KGE, range, mean validation NSE(log)).

| Catchment | Layered | Frozen ground (band 16.5 / 43.5) | CO2 term in calibration |
|---|---|---|---|
| Ybbs at Opponitz | 0.811 / 0.619 | 0.807 (0.792-0.822) / 0.661 | 0.796 (0.778-0.815) / 0.675 |
| Ybbs at Greimpersdorf | 0.878 / 0.726 | 0.873 (0.864-0.882) / 0.688 | 0.879 (0.879-0.879) / 0.754 |
| Traun at Steeg | 0.879 / 0.798 | 0.881 (0.876-0.887) / 0.782 | 0.885 (0.884-0.885) / 0.794 |
| Oetztaler Ache at Tumpen | 0.885 / 0.913 | not run | 0.822 (seed 2; layered seed 2: 0.867) / 0.857 |
| Lafnitz | 0.655 / 0.483 | 0.478 (0.466-0.490) / 0.216 | 0.654 (0.649-0.659) / 0.516 |
| Gurk | 0.816 / 0.693 | 0.639 (0.614-0.663) / 0.446 | 0.812 (0.807-0.818) / 0.678 |
| Liesing | 0.663 / 0.575 | 0.577 (0.562-0.592) / 0.397 | 0.671 (0.650-0.693) / 0.595 |
| Kainach | 0.766 / 0.555 | 0.716 (0.713-0.718) / 0.409 | 0.756 (0.751-0.760) / 0.560 |
| Grosse Rodl | 0.619 / 0.722 | 0.577 (0.515-0.638) / 0.526 | 0.641 (0.630-0.651) / 0.720 |
| Kamp | 0.725 / 0.661 | 0.632 (0.587-0.677) / 0.343 | 0.776 (0.718-0.834) / 0.710 |
| Goellersbach | -0.132 / 0.170 | -1.722 / -0.236 | -0.304 / 0.229 |

- **Frozen ground: not adopted.** No catchment improves beyond the seed noise; in the seven new donors, the colder and
  drier crystalline and Bohemian Massif catchments where frozen ground should matter most, the calibration objective drops
  by 0.03 to 0.16 and the validation KGE by 0.04 to 0.18, the Goellersbach by far more (Kamp calibration KGE 0.47 against
  0.81). With the band of the earlier retest the frozen share of rain and melt runs off at the surface and percolation is
  closed on many winter days, which the observed winter flows of these catchments do not show. `soil_frost` stays off
  everywhere.
- **CO2 term in the calibration: not adopted.** Calibrating with the observed CO2 stomatal effect (`[calibration]
  pet_co2`, Yang et al. 2019 against 300 ppm) changes the mean validation KGE by -0.05 to +0.05 with no sign common to the
  catchments (the Goellersbach, whose seeds scatter by more than 1, aside), within the seed noise. The calibrations stay without the term and the game rule stays: the effect counts from
  the CO2 of the replayed weather (`docs/modules/climate-game.md`). Made consistent: the land-cover layer of the game
  applied the observed CO2 against 300 ppm in the record (about 1 % less evapotranspiration in the 2020s than the
  calibrated model); it now uses the same rise as packages without land cover, so every package replays the record as
  calibrated.
- **Glacier albedo variants (Oetztal, with the Hintereisferner calibration): not adopted.**

  | Variant (layered soil) | Cal. / val. KGE | Val. NSE | Jul-Sep val. KGE | HEF cal. / val. (obs -380 / -1137) | VF val. (obs -875) |
  |---|---|---|---|---|---|
  | constant albedo, seed 1 / 2 | 0.926 / 0.903, 0.887 / 0.867 | 0.878, 0.764 | 0.815, 0.668 | -652 / -976, -631 / -952 | -902, -890 |
  | A: ice factor x observed albedo, seed 1 / 2 | 0.916 / 0.926, 0.910 / 0.918 | 0.857, 0.872 | 0.816, 0.783 | -724 / -943, -691 / -975 | -917, -943 |
  | B: radiation model with observed ice albedo, seed 1 / 2 | 0.950 / 0.919, 0.953 / 0.935 | 0.900, 0.904 | 0.890, 0.881 | -645 / -885, -548 / -819 | -820, -784 |
  | C: albedo-dependent snow melt, seed 2 | 0.946 / 0.930 | 0.872 | 0.816 | -613 / -914 | -863 |

  B is the only variant that is better on discharge in both seeds (validation NSE 0.90 against 0.76 to 0.88, July to
  September KGE 0.88 to 0.89) and brings the Hintereisferner calibration balance closer (-548 to -645 against -631 to
  -652), but it loses validation balance on both glaciers (HEF -819 to -885 against -952 to -976, observed -1137;
  Vernagtferner -784 to -820 against -890 to -902, observed -875), so the retreat after 1993 is slower. A loses the HEF
  calibration balance, C the low flows (validation MAM7 3.20 against 3.97, observed 3.78). Moreover the game's and the
  country model's glacier layer is the temperature-index model without observed albedo (`package::parse_params` refuses
  `glacier_radiation`, `glacier_albedo_weight` and `glacier_snow_albedo`, the country model the radiation model), so a
  variant could not be used there. The Oetztal donor keeps the constant albedo (seed 1); B with a validation balance as
  good as the constant albedo would be worth porting the radiation model to the game (open point).

### Country model before and after

`pipeline/build_country.py regions/austria/country.toml --steps regionalise,validate`, the same 909 units, forcing, cut
inflows and 226 placed gauges as in the entry below; every variant rerun with the final code. Median KGE over the gauges
with 10 years or more (167 in 1963-1992, 219 in 1993-2023):

| Variant | Donors | Median KGE 1963-1992 / 1993-2023 | Quartiles 1993-2023 | KGE > 0.5 (1993-2023) |
|---|---|---|---|---|
| before | 4 donors, old parameter files | 0.249 / 0.225 | -0.562 / 0.527 | 28 % |
| layered soil only | 4 donors recalibrated with the layered soil | 0.338 / 0.301 | -0.293 / 0.546 | 30 % |
| new donors, bucket | 11 donors, single store recalibrated | 0.602 / 0.550 | 0.332 / 0.692 | 57 % |
| **after** | 11 donors, layered soil | **0.606 / 0.561** | 0.364 / 0.695 | 61 % |

Donor areas after (share of the 96,184 km2): Grosse Rodl 15.0 %, Gurk 13.3 %, Goellersbach 12.8 %, Traun 10.3 %,
Oetztal 9.5 %, Kainach 9.1 %, Lafnitz 8.5 %, Kamp 7.6 %, Liesing 6.2 %, Opponitz 4.3 %, Greimpersdorf (below Opponitz)
3.3 % (before: Greimpersdorf 66 %).

Median KGE by region (hydrographic service of the gauge in the eHYD master data; Vienna and MA 31 with Lower Austria,
viadonau for the Danube), same gauges before and after:

| Region | Period | n | before | layered soil only | new donors, bucket | after | KGE > 0.5 before / after | median beta before / after | median alpha before / after |
|---|---|---|---|---|---|---|---|---|---|
| Burgenland | 1963-1992 | 8 | -0.03 | 0.09 | 0.52 | 0.53 | 0 / 62 % | 1.07 / 0.91 | 1.77 / 0.66 |
| Burgenland | 1993-2023 | 13 | 0.11 | 0.26 | 0.46 | 0.51 | 15 / 54 % | 0.96 / 1.04 | 1.41 / 0.65 |
| Carinthia | 1963-1992 | 20 | -0.42 | -0.16 | 0.45 | 0.55 | 0 / 60 % | 1.31 / 1.06 | 2.29 / 1.27 |
| Carinthia | 1993-2023 | 28 | -0.88 | -0.44 | 0.37 | 0.47 | 0 / 43 % | 1.34 / 1.15 | 2.78 / 1.42 |
| Lower Austria | 1963-1992 | 32 | 0.33 | 0.34 | 0.44 | 0.48 | 34 / 47 % | 0.97 / 0.96 | 1.26 / 0.96 |
| Lower Austria | 1993-2023 | 43 | 0.22 | 0.11 | 0.42 | 0.47 | 28 / 47 % | 0.96 / 1.01 | 1.09 / 1.00 |
| Upper Austria | 1963-1992 | 29 | 0.38 | 0.42 | 0.62 | 0.65 | 31 / 72 % | 1.02 / 0.95 | 1.57 / 1.16 |
| Upper Austria | 1993-2023 | 31 | 0.26 | 0.40 | 0.59 | 0.62 | 35 / 65 % | 1.06 / 0.95 | 1.68 / 1.23 |
| Salzburg | 1963-1992 | 13 | 0.50 | 0.49 | 0.66 | 0.66 | 54 / 85 % | 1.14 / 0.86 | 1.44 / 1.03 |
| Salzburg | 1993-2023 | 16 | 0.47 | 0.49 | 0.64 | 0.63 | 38 / 81 % | 1.10 / 0.80 | 1.44 / 0.95 |
| Styria | 1963-1992 | 30 | -0.02 | 0.27 | 0.69 | 0.70 | 10 / 90 % | 1.21 / 0.88 | 1.95 / 0.88 |
| Styria | 1993-2023 | 39 | -0.23 | 0.10 | 0.58 | 0.63 | 10 / 82 % | 1.15 / 0.86 | 2.18 / 0.87 |
| Tyrol | 1963-1992 | 26 | 0.35 | 0.42 | 0.49 | 0.51 | 31 / 54 % | 1.17 / 1.05 | 1.61 / 1.45 |
| Tyrol | 1993-2023 | 34 | 0.45 | 0.49 | 0.55 | 0.54 | 47 / 56 % | 1.14 / 1.03 | 1.43 / 1.39 |
| Vorarlberg | 1963-1992 | 5 | 0.57 | 0.56 | 0.63 | 0.51 | 100 / 100 % | 1.20 / 1.13 | 1.26 / 1.36 |
| Vorarlberg | 1993-2023 | 8 | 0.52 | 0.52 | 0.49 | 0.51 | 50 / 50 % | 1.24 / 1.29 | 1.30 / 1.39 |
| Danube (viadonau) | 1963-1992 | 4 | 0.67 | 0.68 | 0.82 | 0.79 | 100 / 100 % | 1.08 / 1.05 | 1.31 / 1.04 |
| Danube (viadonau) | 1993-2023 | 7 | 0.71 | 0.72 | 0.80 | 0.78 | 100 / 100 % | 1.07 / 1.04 | 1.27 / 0.99 |
| all | 1963-1992 | 167 | 0.25 | 0.34 | 0.60 | 0.61 | 28 / 68 % | 1.12 / 0.96 | 1.65 / 1.05 |
| all | 1993-2023 | 219 | 0.23 | 0.30 | 0.55 | 0.56 | 28 / 61 % | 1.11 / 0.99 | 1.60 / 1.07 |

Selected gauges, KGE 1963-1992 / 1993-2023 before -> after: Mur at Graz 0.03 / -0.25 -> 0.71 / 0.63; Gurk at Moelbling
- / -1.01 -> - / 0.75; Lavant at Krottendorf -1.83 / -1.48 -> 0.41 / 0.51; Feistritz at Anger -0.52 / -1.84 -> 0.73 / 0.69;
Lafnitz at Eltendorf -0.04 / 0.18 -> 0.51 / 0.55; Grosse Muehl at Teufelmuehle 0.19 / -0.20 -> 0.71 / 0.55; Kamp at Stiefern
0.52 / 0.43 -> 0.63 / 0.75; Zaya at Niederabsdorf -0.65 / -0.63 -> 0.03 / 0.61; Wulka at Schuetzen -0.01 / -0.16 -> 0.65 /
0.51; Danube at Kienstock 0.68 / 0.71 -> 0.82 / 0.82; the donor gauges Ybbs at Opponitz 0.80 / 0.86 -> 0.82 / 0.77, Ybbs at
Greimpersdorf 0.83 / 0.88 -> 0.84 / 0.87, Traun at Steeg 0.73 / 0.65 -> 0.72 / 0.63, Oetztaler Ache at Tumpen 0.87 / 0.91
-> 0.86 / 0.89. Still poor: the regulated rivers of entry below (Zemmbach -8.7, Malta -2.7 in 1993-2023), the Thaya at
Raabs (0.14, the Czech Thaya outside the domain) and the Pulkau (0.19).

Findings on the country:

1. **The new donors carry the gain** (median 0.23 -> 0.55 in 1993-2023 with the bucket); the recalibration with the
   layered soil alone gives 0.23 -> 0.30 (mostly the four donors' new aquifer and karst values, Styria and Carinthia),
   and the layered soil on top of the new donors adds 0.01 (0.550 -> 0.561, 57 -> 61 % above 0.5), within what a change
   of seeds would give.
2. The too flashy and too wet flows of the south and east are gone: median alpha 1.60 -> 1.07, beta 1.11 -> 0.99;
   Styria 82 % and Carinthia 43 % of the gauges above 0.5 (before 10 % and 0 %). Lower Austria (0.47) and Burgenland
   (0.51) are the weakest regions now: the Weinviertel brooks have one weak donor (Goellersbach), and the Thaya and March
   tributaries are cut by the domain.
3. Vorarlberg and Tyrol change little: their units keep the Oetztal and Traun sets; the Bregenzerach and the Ill would
   need a donor of the flysch and Helvetic nappes of the west.

### Aquifer: mass balance with very permeable aquifers (fix)

The game's season check (`frontend/scripts/smoke.gd`, balance within 1e-6 mm per 100 units) failed with the new
Ybbs parameter files (Opponitz 3.2e-6 mm, Greimpersdorf 1.4 mm in the first season), with or without the layered soil;
the old files gave 1e-10 mm. Two causes in `groundwater.rs`: (1) the conjugate-gradient solve was for the heads, whose
right-hand side is the stored volume (storage coefficient times head above sea level), so its relative tolerance allowed
0.02 m3 per day and cell; it now solves for the head change, whose right-hand side is of the size of the fluxes; (2) with
a very permeable aquifer (Greimpersdorf `log10_conductivity_ms` -2.36, gravel) lateral flow can drain a cell below its base
within one step (lagged transmissivity); the clamp at the base added that water. The water is now taken back from the
neighbours that received it (and from the drains for what they cannot give), test
`a_cell_drained_below_its_base_keeps_the_balance`. All packages now close to 1e-10 mm per season. The calibrations ran
with the earlier aquifer; the scores above are re-evaluations with the fixed one (Greimpersdorf validation MAM7 9.06 ->
8.59 m3/s, the other scores within 0.004).

Open points: Opponitz validation below the old file (more seeds or more DDS runs for the 3 extra parameters); a donor for the
west (Vorarlberg flysch) and a second Pannonian donor; the infiltration capacity needs sub-daily data or a soil map to be
identified; the radiation glacier model in the game (variant B). The re-exported country package
(`data/export/austria`) fails the spin-up of `frontend/scripts/smoke.gd`: the active storage falls by 48 mm in the second
cycle and still 10 mm in the 40th (the old package converged in 4). The new zone aquifers are thick and permeable (Traun set
173 m, specific yield 0.21; Opponitz 157 m; Liesing 108 m; Greimpersdorf log10 K -2.36) and the 10 km units are linked
across drain levels hundreds of metres apart, so the upland cells drain slowly into the valleys below their drain levels
(the CLI runs start in 1950 from the drain levels and carry the same transient). To decide: cap the zone aquifers in the
country model, start the heads from a steady state, or relax the spin-up criterion. The Greimpersdorf and Oetztal packages
fail `smoke.gd` as main's do (a season-0 disease outbreak; the Oetztal package has no demand tables); the Opponitz package
passes `frontend/check.sh`.

Note at the merge (2026-11-24): the scores of this entry were computed on the 909-unit country model, before the
extended domain below was merged. The rerun on the 1,216-unit domain and the decision on the spin-up (steady-state start)
are in the entry "steady-state spin-up, twelve donors and parameter zones" above.
