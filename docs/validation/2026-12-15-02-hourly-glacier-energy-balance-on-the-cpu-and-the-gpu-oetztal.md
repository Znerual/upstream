# 2026-12-15: Hourly glacier energy balance on the CPU and the GPU (Oetztaler Ache at Tumpen, country glaciers)

Question: does an hourly surface energy balance of the glaciers improve mass balance, response to warming and discharge on
years that the calibration does not see? Module page: `docs/modules/snow-glacier.md`, "Hourly energy balance".

**Answer: no, not the hours.** The energy balance raises the held-out discharge KGE from 0.92 to 0.93 to 0.95, and the
calibration now meets both glacier balances. The held-out annual balances are worse on all three glaciers, and the Hintereisferner
responds less to warming than with the degree-day model. The same energy balance without a daily cycle gives the same
discharge and a stronger response. The model stays selectable and is off by default.

**Setup.** Oetztaler Ache at Tumpen, 30 units, 1,819 bands of the 1969 outlines on the surface of 1969, calibration
1963-1992, validation 1993-2023, the objective of the adopted set (KGE, log KGE, low flows, mean balance and balance
variability of Hintereisferner (HEF) and Vernagtferner (VF)), 1,500 DDS evaluations, batch 4, from the same start. Kesselwandferner
(KWF) is in no calibration. Balances: WGMS Fluctuations of Glaciers 2026-02-10. The hours come from the daily forcing; no hourly
observations are used. Models:

- **D**: degree-day with firn (the adopted model), seed 1; "adopted" is the committed set (seed 3 of 2026-11-25).
- **R**: daily radiation model for ice and snow with terrain factor and turbulent flux (wind factor 5.1, ice albedo 0.23), seeds 1
  and 2.
- **E**: hourly energy balance with terrain factor (ice albedo 0.23; fitted wind factor 1.1 and 2.6, albedo of old snow 0.61 and
  0.54), seeds 1 and 2. A third seed was stopped in favour of the control F.
- **F**: control, E with the temperature range set to zero and the radiation spread evenly over the day (a scratch build, not in
  the code), seed 1.

Discharge KGE and mean balance, mm w.e. per year, calibration / validation period:

| | Observed | Adopted | D s1 | R s1 | R s2 | E s1 | E s2 | F s1 |
|---|---|---|---|---|---|---|---|---|
| KGE Tumpen | | 0.953 / 0.929 | 0.953 / 0.924 | 0.934 / 0.904 | 0.920 / 0.929 | 0.954 / **0.950** | 0.957 / **0.950** | 0.949 / 0.947 |
| HEF | -380 / -1137 | -621 / -1044 | -612 / -1049 | -519 / -993 | -506 / -1005 | -381 / -884 | -380 / -951 | -372 / -1050 |
| VF | -149 / -875 | -126 / -982 | -147 / -999 | -142 / -900 | -127 / -934 | -150 / -1057 | -150 / -1128 | -148 / -1220 |
| KWF | 16 / -508 | -121 / -854 | -140 / -887 | -146 / -811 | -134 / -831 | -142 / -867 | -138 / -946 | -143 / -1073 |

Mean absolute error of the annual balances 1993-2023 and correlation with the observed ones:

| | Adopted | D s1 | R s1 | R s2 | E s1 | E s2 | F s1 |
|---|---|---|---|---|---|---|---|
| HEF | 241 (0.87) | 243 (0.87) | 272 (0.88) | 266 (0.88) | 338 (0.89) | 324 (0.87) | 265 (0.89) |
| VF | 267 (0.89) | 267 (0.89) | 220 (0.89) | 231 (0.89) | 356 (0.84) | 398 (0.83) | 418 (0.85) |
| KWF | 389 (0.91) | 429 (0.89) | 371 (0.91) | 376 (0.91) | 403 (0.88) | 463 (0.87) | 568 (0.88) |

Response to warming: slope of the annual balance 1963-2023 on the June to September temperature of the package over the glacier's
units, mm w.e. per K; in brackets 1993-2023 only:

| | Observed | Adopted | D s1 | R s1 | R s2 | E s1 | E s2 | F s1 |
|---|---|---|---|---|---|---|---|---|
| HEF | -506 (-404) | -399 (-422) | -404 (-428) | -358 (-320) | -378 (-343) | -330 (-275) | -373 (-306) | -429 (-359) |
| VF | -473 (-450) | -541 (-519) | -540 (-515) | -461 (-397) | -490 (-426) | -501 (-408) | -546 (-435) | -598 (-490) |
| KWF | -431 (-490) | -501 (-501) | -513 (-523) | -438 (-395) | -458 (-413) | -442 (-393) | -490 (-427) | -546 (-476) |

Ice area in the catchment, km2 (the inventories enter no calibration):

| | Inventories | Adopted | D s1 | R s1 | R s2 | E s1 | E s2 | F s1 |
|---|---|---|---|---|---|---|---|---|
| 1998 | 114 | 92.8 | 92.1 | 94.2 | 95.2 | 117.1 | 114.4 | 108.5 |
| 2006 | 102 | 80.4 | 78.9 | 80.9 | 81.5 | 108.5 | 103.9 | 95.3 |
| 2015 | 82 | 66.7 | 64.1 | 66.0 | 65.7 | 95.7 | 87.8 | 77.1 |

**Reading.**

1. The area and the discharge improve with the energy balance, with the hours (E) and without them (F). It can meet the balances of HEF and VF at once,
   which the degree-day model cannot (HEF 230 to 240 mm w.e. per year too low).
2. The hours make the response to warming weaker: -330 and -373 against -429 mm w.e. per K on the HEF. A likely reason: with a daily
   cycle the surface also melts on days with a mean below 0 C, so the melt depends less on the temperature of the summer.
   With the parameters of E s1 the cycle adds 590 to 700 mm w.e. per year of melt in 1963-1992 (HEF +205 without it, VF +551), and the
   calibration takes it back with a smaller wind factor and a brighter snow.
3. One seed of F is a thin base for the comparison of E and F; the two seeds of E agree in sign on every point above.

**Transfer to the country.** The four sets as glacier donor on `upstream-cli country glaciers` with band tables that have terrain
factors, each with its own precipitation factors fitted to the inventory of 1998 (as in the entry "Country glaciers from 1950").
Areas in km2; balances of the glaciers with series, bias / mean absolute, mm w.e. per year:

| Donor | 1998 | 2006 | 2015 | 2022 | 1951-1998 | 1999-2023 |
|---|---|---|---|---|---|---|
| Inventories | 470 | 413 | 329 | 285 | | |
| Adopted Oetztal set | 451 | 397 | 333 | 284 | -25 / 233 | +36 / 250 |
| R s1 | 426 | 369 | 304 | 257 | -108 / 354 | -87 / 273 |
| E s1 | 467 | 422 | 365 | 320 | -101 / 195 | +198 / 262 |
| E s2 | 461 | 413 | 349 | 303 | -103 / 211 | +122 / 202 |

From the first to the second period the bias of E rises by 225 to 299 mm w.e. per year, that of the adopted set by 61: the same weak
response to warming, and areas 20 to 36 km2 too large in 2015. This run also showed that the tool stepped radiation donors
without weather, so with their temperature-index parameters; it now hands the weather over. The present donor is a
temperature-index set, and its history is byte-identical before and after.

**CPU against GPU.** Test `upstream-gpu/tests/glacier_hourly.rs`: five units, three years with year ends, on NVIDIA RTX PRO 2000, Intel Arc
and llvmpipe: sums of every flux within 2.2e-6 of the runoff, daily runoff within 5.4e-4 of its peak, ice volume within 1.9e-7. Full
run of E s1: KGE equal to three decimals, balances of HEF and VF within 1 mm w.e. per year.

**Run time**, 63 years of the catchment model, one thread, shared machine (load 10 to 20, so single numbers vary; two runs where
two values are given):

| Glacier model | Time |
|---|---|
| Degree-day, CPU | 2.2, 3.6 s |
| Daily radiation, CPU | 3.0, 3.1 s |
| Hourly energy balance, CPU | 90 s |
| Hourly energy balance, NVIDIA | 3.8, 10.2 s |
| Hourly energy balance, Intel integrated | 17, 20 s |

**Not done.** The daily winds and the disaggregated hours are the weak inputs; measured hourly weather (ERA5-Land or stations) was not
tried. The game and the country model run the hourly balance on the CPU only. The model has one cold content per band and no
debris cover. Reproduce: `upstream-cli basin ... --glacier-model energy-balance --glacier-terrain on --glacier-ice-albedo 0.23
--glacier-gpu nvidia` with the band table of `upstream-cli glaciers --surface-later ... --latitude ...`.
