# 2026-12-16: Response of the glaciers to warming: geometry that keeps its tongues, ice thickness of the Alps, futures against published projections

Question: the area of 2015 fits (339 km2 modelled), but the country's glaciers lose mass too slowly in warm years with every donor set,
so the ice of the future is doubtful. Which part of the model is wrong, and does a change that corrects the response keep the areas
and the discharge?

**Data.** Annual balances of the WGMS (Fluctuations of Glaciers 2026-02-10), geodetic balances of Hugonnet et al. (2021, Nature
592, 726-731; same archive, density 850 kg m-3), Austrian Glacier Inventories. Two choices of reference matter:

- The model holds no ice outside the outlines of 1969, so the later inventories are cut to them: 450 (1998), 399 (2006), 310 (2015)
  and 278 km2 (2021 to 2023). The total of 329 km2 in 2015 is not the reference: the model is 29 km2 too large in 2015, not 10.
- GI 4 (2015) lies low between its neighbours (loss of 9.9 km2 a year before and 4.6 km2 a year after it, while the mass
  loss accelerated), which suggests a difference of method; 2022 is the firmer check.

**Split.** Fixed before the first run: calibration on Hintereisferner, Vernagtferner, Stubacher Sonnblickkees and Goldbergkees;
judged on the others (seven with at least 15 years: Kesselwandferner, Wurtenkees, Pasterze, Jamtalferner, Kleinfleisskees,
Hallstaetter Gletscher, Mullwitzkees), on the areas after 1998 and on the geodetic balances. The precipitation factors are fitted
again to the area of 1998 for every variant.

**Finding 1: forcing and melt are right, the geometry is wrong.** The forcing warms like the stations (Sonnblick +3.3 K, model +3.0 K in
summer from 1953-1969 to 2016-2023). With the geometry held at the inventories of 2006 and 2015 and nothing else changed, the
balances are right (mm w.e. per year, observed in brackets): Hintereisferner -990 (-1034) in 1999-2015 and -1576 (-1610) from 2016,
Pasterze -1063 (-1109) and -1589 (-1366). With its own geometry the model had no ice of the Hintereisferner below 2,800 m in 2015
(observed 1.0 km2) and no tongue of the Pasterze (2.2 km2 below 2,400 m), and 191 km2 above 3,000 m (observed 141).

**Finding 2: the start ice was distributed the wrong way round.** Volumes against Helfricht et al. (2019, Front. Earth Sci. 7, 68):

| km3 | 1969 | 1998 | 2006 |
|---|---|---|---|
| Published | 22.3 | 19.7 | 15.9 |
| Before (Bahr et al. 1997) | 26.9 | 22.9 | 20.7 |
| New (Chen and Ohmura 1990, mapped profile, narrowing bands) | 22.0 | 19.4 | 17.2 |

The mapped ice is thinnest at the top and thickest at three quarters of the way down; the model had it the other way round.

**Candidates.** Changes and sensitivities in mm w.e. per year and per K of the summer temperature; "J" is the score on the four
calibration glaciers (mean absolute annual error, plus the mean absolute error of the change after 1998 and after 2010, plus that of
the sensitivity; lower is better).

| Variant | J | Change after 1998, calibration / held out | Sensitivity, calibration / held out | Annual error, calibration / held out | Area 2006 / 2015 / 2022 |
|---|---|---|---|---|---|
| Observed | | -763 / -506 | -511 / -446 | | 399 / 310 / 278 |
| Before | 445 | -736 / -287 | -502 / -406 | 310 / 365 | 400 / 339 / 291 |
| New thickness, bands keep their area (p = 0) | 485 | -692 / -158 | -485 / -354 | 330 / 381 | 387 / 312 / 254 |
| New thickness, p = 1/3 | 420 | -744 / -312 | -501 / -394 | 320 / 356 | 396 / 330 / 275 |
| **New thickness, p = 1/2 (adopted)** | **408** | -777 / -398 | -513 / -419 | 326 / 346 | 399 / 337 / 284 |
| New thickness, p = 0.6 | 418 | -789 / -435 | -518 / -430 | 335 / 343 | 400 / 340 / 288 |
| New thickness, p = 0.73 | 432 | -795 / -465 | -520 / -439 | 346 / 343 | 401 / 342 / 291 |
| p = 1/2, even thinning 0.2 | 438 | -817 / -459 | -526 / -432 | 333 / 346 | 398 / 335 / 278 |
| p = 1/2, even thinning 0.35 | 492 | -857 / -515 | -539 / -446 | 342 / 356 | 398 / 332 / 273 |

One at a time on the adopted geometry:

| Candidate | J | Change after 1998, held out | Sensitivity, held out | Area 2022 |
|---|---|---|---|---|
| Adopted | 408 | -398 | -419 | 284 |
| Firn off | 408 | -398 | -419 | 284 |
| Melt threshold 0 / 2 degrees C (1.1) | 442 / 441 | -361 / -390 | -397 / -431 | 275 / 292 |
| Precipitation gradient 0 / 5 % per 100 m (1) | 411 / 411 | -407 / -369 | -421 / -412 | 281 / 295 |
| Lapse rate 5.5 / 7.5 K per km (6.5) | 487 / 426 | -438 / -358 | -425 / -405 | 269 / 302 |
| Ice melt factor 6.5 (5.3; ratio to snow 1.25) | 570 | -407 | -470 | 277 |
| Snow melt factor 4.0 (5.2; ratio 1.34) | 427 | -375 | -397 | 291 |
| Both melt factors 4.5 | 511 | -374 | -366 | 294 |
| Snow and rain limits 1 K lower / higher | 419 / 400 | -400 / -393 | -401 / -436 | 281 / 287 |

These runs (like the table above, except the even thinning) precede the correction of the factor for unchanged outlines, which concerns two
glaciers without a balance series. No melt, phase or gradient parameter lowers J by more than 8, so the donor's values stay.
The albedo and energy-balance variants were judged in earlier entries (2026-11-24, 2026-12-15) and not run again: the finding above
leaves no deficit of the melt for them to fill. Factors fitted to the measured balances of 2000 to 2019 instead of the area of 1998
(six geometries, 13 further melt sets) do not improve the annual errors (held out, glaciers with at least 5 years: 341 to 390 for the six
geometries, adopted 322) and lose area (406 to 446 km2 in 1998), so the area stays the target.

**Result.** Adopted: thickness of the region, `p = 1/2`, and the smallest factor for an unchanged outline (two glaciers had grown with the
bound of 2.0). The choice of `p` was made by J alone. On the held-out glaciers the change after 1998 rises from 57 to 79 % of the observed one,
the sensitivity from 91 to 94 %, the trend over the record from -225 to -249 mm w.e. per decade (observed -365), the annual error
falls from 365 to 346. The balances of all glaciers, in mm w.e. per year against Hugonnet et al.:

| | 2000-2004 | 2005-2009 | 2010-2014 | 2015-2019 |
|---|---|---|---|---|
| Measured | -715 | -692 | -757 | -898 |
| Before | -617 | -772 | -569 | -1045 |
| New | -609 | -804 | -601 | -1076 |

Not better: the annual error of the calibration glaciers (310 to 326; Goldbergkees 389 to 456), and the level of single glaciers, which the area of
1998 fixes only loosely (over the 80 glaciers above 1 km2 the modelled balance of 2000 to 2019 differs from the measured one with a standard
deviation of 321 mm w.e. per year, before 468, and a mean of -129, before -81). Held out from 2016 on, the balance is still 301 mm w.e. per year too positive (before 304). The even
thinning would bring the held-out change closer (91 to 102 %), and measured elevation changes support a share of 0.2 to 0.4, but the calibration
glaciers get worse with it. It is an option, off, and not chosen because only the held-out glaciers ask for it.

**Futures.** Years of 1994 to 2023 in random order, warmed month by month with the country's climate patterns to a global mean of 1.5, 2 and 3 K in
2100 (`--future`). Oetztal and Stubai Alps (groups 1, 2, 3, 7 and 14 of the inventory), ice of 2017 = 100 %:

| | Ice 2017 | 1.5 K: 2050 / 2100 | 2 K: 2050 / 2100 | 3 K: 2050 / 2100 |
|---|---|---|---|---|
| Hartl et al. 2025 (The Cryosphere 19, 1431) | 6.6 km3, 152 km2 | 20.7 / 2.7 % | 14.9 / 0.4 % | 11.2 / below 1 % |
| Before | 7.95 km3, 153 km2 | 51.1 / 22.3 % | 47.9 / 14.1 % | 47.9 / 9.1 % |
| New | 6.38 km3, 151 km2 | 43.7 / 16.8 % | 40.0 / 9.1 % | 40.1 / 5.1 % |
| New, with even thinning 0.2 | 6.10 km3, 150 km2 | 37.9 / 11.8 % | 34.3 / 5.9 % | 34.4 / 3.1 % |

For all glaciers of the country 28.7, 19.0 and 13.5 % of the ice of 2017 are left in 2100 (before 38.0, 27.9 and 21.4 %). The start of the future
now agrees with the published one in area and volume, and the surplus over Hartl et al. in 2100 shrinks by 28, 36 and 47 %. The model still keeps
several times as much ice as that study. The present balance does not explain it: the region loses 754 mm w.e. per year in 2007 to 2017, the
study 0.92 m of ice a year in 2006 to 2017 (about 780 mm w.e.). Their result is the low end of the published ones, and they list models that keep
more (for example Cook et al. with 4.6 km3 in 2050). What remains was not separated; one known difference is the warming, which here
follows the smoothed global mean of the game (2.8 K reached in 2100 in the 3 K case). A few small glaciers above 3,000 m that
share the factor of their group still gain ice in the model. The scenario "The last of the ice" cites the figures of Hartl et al.; the game will show more ice.

**Discharge.** `country run`, KGE 1963-1992 / 1993-2023, before and after (the run before gives the values of the entry on the glacier donor):

| Gauge | 10 km before | 10 km after | 5 km before | 5 km after |
|---|---|---|---|---|
| Tumpen | 0.840 / 0.864 | 0.837 / 0.855 | 0.899 / 0.920 | open |
| Huben | 0.826 / 0.850 | 0.827 / 0.852 | 0.850 / 0.869 | open |
| Brunau | 0.897 / 0.919 | 0.897 / 0.924 | 0.891 / 0.910 | open |
| Magerbach | 0.829 / 0.923 | 0.827 / 0.920 | 0.855 / 0.942 | open |
| Innsbruck | 0.850 / 0.906 | 0.849 / 0.903 | 0.884 / 0.933 | open |
| Mittersill | 0.866 / 0.812 | 0.867 / 0.821 | 0.891 / 0.831 | open |
| Median of all gauges | 0.665 / 0.609 | 0.664 / 0.609 | | open |

Tumpen is scored at the outlet of Brunau on the 10 km map (882 instead of 786 km2, entry on the glacier donor). No gauge with a
positive KGE changes by more than 0.01 on the 10 km map.

**5 km map.** The factors are fitted on its own units: area 447 (1998), 399 (2006), 340 (2015) and 289 km2 (2022). The Pasterze stays at the bound
of 2.0, as before, and its area of 1998 comes to 17.9 of 18.4 km2 (before 17.2).

Not changed: the Oetztal catchment package (its own parameters and band table; exponent 0), scores, grades and scenario targets.

Reproduce: delete or `--force` the tables `glaciers/inventory-1969-surface*/units-*/glacier-bands.csv`, then `build_country.py
regions/austria/country.toml --steps glaciers,glacier_balance,validate` (the same with `country-5km.toml`); variants and futures with
`upstream-cli country glaciers --variants FILE --variants-out DIR [--future CSV]`, comparison with `pipeline/glacier_response.py`.

**State of the work (stopped early on 2026-12-16).** Measured: everything above. Open: the discharge on the 5 km map after the change (the
run was stopped); the workspace tests (only the glacier tests of `upstream-sim` and the tests of the new Python ran, all passed),
`frontend/check.sh` and `scripts/check_pipeline.sh`; the export of both country packages with the new tables; the scenario "The last of
the ice" with the new ice.
