# 2026-12-16: Glacier donor on the held 1969 bands with a precipitation factor per glacier: six seeds, the stored donor kept

Question: with the new glacier table (geometry held until 1969, one precipitation factor per glacier, entry "Country glaciers from
1950") the country's ice areas fit, but Tumpen fell from KGE 0.887 / 0.915 to 0.834 / 0.855 (1963-1992 / 1993-2023). Does the
glacier donor have to be calibrated on that table too?

**State before** (main after the surface-runoff merge, `country run`, 1963-1992 / 1993-2023):

| Gauge (area km2) | 10 km | Outlet km2 | 5 km | Outlet km2 |
|---|---|---|---|---|
| Tumpen (785.5) | 0.840 / 0.864 | 881.8 | 0.899 / 0.920 | 784.1 |
| Brunau (890.0) | 0.897 / 0.919 | 881.8 | 0.891 / 0.910 | 881.8 |
| Huben (517.2) | 0.826 / 0.850 | 512.5 | 0.850 / 0.869 | 512.5 |
| Magerbach (5,118.8) | 0.829 / 0.923 | 5,099.6 | 0.855 / 0.942 | 5,117.5 |
| Innsbruck (5,771.6) | 0.850 / 0.906 | 5,788.5 | 0.884 / 0.933 | 5,775.4 |

**Finding 1: most of the loss at Tumpen is the place where the gauge is scored.** The 10 km network has no outlet at Tumpen; the
gauge is compared with the outlet at Brunau, 12 % more area, unscaled. Before, missing glacier water hid the surplus of area;
with the ice right, the volume is 4 and 7 % too high. On the 5 km network the outlet is right and Tumpen has 0.899 / 0.920; on the
10 km network Brunau, 1 % off in area, gained. In the catchment itself (200 m grid, 5 km units, hourly step) the stored
donor loses nothing: 0.922 / 0.918 on the bands it was calibrated on, 0.916 / 0.925 on the new table.

**Recalibration.** The recipe of the donor (docs/modules/calibration.md, "Glacier donor"; 1,500 evaluations, batch 4, seeds 1 to 3)
on the catchment's 1969 bands with the factors of the country's fit (`pipeline/glacier_donor_bands.py`). First round: factors
fitted with the stored donor on the 5 km map, objective unchanged. Second round: factors refitted with seed 1 of the first round,
objective with the change of the balance between the halves of 1963-1992 (`-balance-trend`), because the glaciers respond too
weakly to warming. Catchment, KGE 1963-1992 / 1993-2023, balances in mm w.e. per year of the Vernagtferner (VF, observed -149 /
-875) and the Hintereisferner (HEF, observed -380 / -1,137):

| Set | Objective | KGE | KGE July to September | VF | HEF |
|---|---|---|---|---|---|
| Stored donor | | 0.916 / 0.925 | 0.777 / 0.876 | -272 / -1,005 | -413 / -960 |
| First round, seed 1 | 0.9519 | 0.929 / 0.930 | 0.809 / 0.845 | -144 / -908 | -414 / -912 |
| First round, seed 2 | 0.9601 | 0.930 / 0.910 | 0.799 / 0.791 | -148 / -977 | -389 / -932 |
| First round, seed 3 | 0.9474 | 0.909 / 0.917 | 0.796 / 0.780 | -148 / -1,001 | -384 / -904 |
| Second round, seed 1 | 0.9397 | 0.897 / 0.891 | 0.735 / 0.732 | -149 / -1,009 | -377 / -928 |
| Second round, seed 2 | 0.9537 | 0.930 / 0.941 | 0.793 / 0.842 | -149 / -939 | -384 / -908 |
| Second round, seed 3 | 0.9349 | 0.901 / 0.903 | 0.775 / 0.734 | -148 / -1,134 | -382 / -933 |

**In the country** (10 km map, factors refitted for every set; second round seed 1 left out for its catchment scores). Areas in
km2 (inventories 329 in 2015, 285 in 2022), balances over twelve glaciers with series (three whose outline does not match the
series left out):

| Set | Tumpen | Innsbruck | Median of the gauges the donor serves (13 / 19) | Area 2015 / 2022 | Balance bias / mean absolute 1999-2023 | 2016-2023 |
|---|---|---|---|---|---|---|
| Stored donor | 0.840 / 0.864 | 0.850 / 0.906 | 0.501 / 0.587 | 339 / 291 | +104 / 214 | +234 / 331 |
| First round, seed 1 | 0.855 / 0.872 | 0.856 / 0.912 | 0.469 / 0.583 | 346 / 301 | +145 / 264 | +277 / 407 |
| First round, seed 2 | 0.834 / 0.875 | 0.912 / 0.932 | 0.468 / 0.577 | 359 / 318 | +219 / 281 | +392 / 460 |
| First round, seed 3 | 0.875 / 0.874 | 0.890 / 0.922 | 0.424 / 0.551 | 349 / 303 | +157 / 281 | +280 / 423 |
| Second round, seed 2 | 0.825 / 0.842 | 0.879 / 0.897 | 0.400 / 0.478 | 352 / 307 | +164 / 285 | +311 / 443 |
| Second round, seed 3 | 0.855 / 0.850 | 0.882 / 0.905 | 0.411 / 0.478 | 345 / 298 | +110 / 316 | +226 / 442 |

Medians over all gauges: 0.660 to 0.664 and 0.613 to 0.619 for every set.

**Decision: the stored donor stays.** The trade is the same in all sets: the first round gains 0.01 at Tumpen and 0.01 to 0.03 at
Innsbruck in 1993-2023, and loses 7 to 20 km2 of ice area in 2015, 50 to 67 mm w.e. per year of mean absolute balance
error after 1998, and the other gauges the set serves (median of the calibration years 0.50 to 0.42-0.47, which is also the
term of the recorded seed rule). No set is better on discharge, area and balances together.

**What limits the fit.** The factor of the Vernagtferner lies at the lower bound of 0.8 with every donor: its catch is too large
and no melt parameter cures that. The Hintereisferner loses 757 mm w.e. per year more in 1993-2023 than in 1963-1992, the
model 498 to 551 with every set, and the term for the change inside 1963-1992 does not raise it (551, 524 and 551): the calibration
years hold too little warming. The held-out years are not used to choose.

**Game package of the Oetztal.** Its `infiltration_capacity_mm` was still the daily value (457) although the game runs the
hourly step. Converted to 1,568 (24/7, as in the country donor). Hourly step, KGE 0.948 / 0.933 before and 0.953 / 0.929 after,
equal to the daily calibration (0.953 / 0.929); mean annual maximum of the calibration years +10.1 % before, +3.6 % after.

Files: `regions/austria/params/donor-calibration/oetztaler-ache-tumpen/r10/`.
