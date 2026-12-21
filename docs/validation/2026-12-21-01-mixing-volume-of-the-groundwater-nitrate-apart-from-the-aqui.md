# 2026-12-21: Mixing volume of the groundwater nitrate, apart from the aquifer storage

Question: the nitrate of an aquifer cell was a mixed box over the saturated volume of the hydrology, a storage that
discharge does not identify (entry 2026-12-20-01): the flood-peak sets raised the foreland groundwater to 40 to 60 mg
NO3/L and lowered the safe water. Does a mixing volume of its own per rock type, with the fluxes still from the
hydrology, make the nitrate independent of the set and admit a set family with a better discharge?

**Outcome: negative result; the mixing volume is an opt-in tool, off for Austria.** The first rule (below) adopted main's
sets with the mixing volume (GZUEV 0.465 / 0.459, safe water in 1960 0.913). Its Ybbs Molasse taps rose to 35.6 against
27.0 mg NO3/L, and the refit of the reduced shares that followed did not meet its rule (section "Refit of the reduced
shares"), so the user kept main's behaviour: switch `[groundwater.mixing_volume]` in `regions/austria/quality.toml`,
default 0 (the saturated volume of the hydrology, as before); the fitted and literature values stay in the table for the
tool. With the switch off the passive campaigns (Austria and Ybbs at Greimpersdorf, seed 1) equal main's runs in every
score, and `scenarios.toml` and `docs/modules/modes.md` keep main's values. The mixing volume does not rescue the
flood-peak sets: their foreland recharge is too low (unit 130 of the Bohemian Massif 23 against 121 mm a year on main),
so their nitrate stays high whatever the volume.

Mechanism (`docs/modules/quality.md`, section 9; `docs/modules/groundwater.md`, 1.3): the box of a cell holds its nitrate
and solids in `area outside karst x mixing depth x effective porosity` of the unit's dominant rock type; recharge,
drain, pumping and lateral flow are those of the hydrology. At steady state `C = L / (Q + k V)`: with denitrification
(Molasse, reduced share 0.05; Flysch 0.18) the volume sets the concentration, for oxic rock (`k = 0`) only the response
time. Values from the literature (table in quality.md: Quaternary 7.5 m x 0.20, Flysch and carbonate 30 m x 0.02,
other 50 m x 0.02). The Molasse depth is the only value fitted: it is the only type with denitrification and many
bodies (Flysch has one body in half 0, Suedliche Flyschzone [DBJ]); oxic types are not identified at steady state
(all of them x 0.25 or x 4 move half 0 by less than 0.03, driven by the Molasse).

Fit: Molasse depth on the GZUEV comparison of entry 2026-12-17-02, half 0, check on half 1 (mean absolute log ratio,
share within a factor 2; 38 / 36 bodies, 10 km package, `river_quality PACKAGE 2013 2015 2019`), once per set family on
its own flows (package of the family's sets, rebuilt with this code). Range: a mean residence time of 5 to 25 years at the
median recharge of the family's Molasse cells (Neogene age classes of Brielmann et al. 2022: Huegelland zwischen Mur
und Raab 3 of 13 sites below 5 years, 3 at 11 to 25; Lafnitztal 8 of 17 below 5): main 160 mm, 16 to 80 m; flood-peak
128 mm, 13 to 64 m; clamp-200 142 mm, 14 to 71 m. A first grid of 10 to 60 m used the precipitation surplus (110 mm)
instead of the model recharge; the bound was set to the model recharge, which is the flux of the box, after the main
grid and the safe water of 10 m were known (see "Choice of the bound" below).

| Molasse depth m | main h0 / h1 | flood-peak h0 / h1 | clamp-200 h0 / h1 |
|---|---|---|---|
| no mixing volume | 0.488 / 0.502 | 0.515 / 0.484 | 0.484 / 0.444 |
| 10 | 0.463 / 0.459 | 0.525 / 0.486 | 0.468 / 0.438 |
| 15 | 0.465 / 0.459 | 0.524 / 0.484 | 0.468 / 0.438 |
| 20 | 0.467 / 0.459 | 0.523 / 0.482 | 0.469 / 0.438 |
| 40 (literature) | 0.475 / 0.459 | 0.518 / 0.478 | 0.473 / 0.439 |
| 60 | 0.482 / 0.462 | 0.515 / 0.476 | 0.478 / 0.445 |

Half 0 falls towards less denitrification for main and clamp-200 and towards more for the flood-peak sets: each fit
lands on a bound (main 16 m, clamp-200 14.2 m, flood-peak 64 m).

**Hydrology.** The country CLI does not use the quality chain, and the game hydrology does not read the box: test
`basin::mixing_volume_leaves_the_hydrology_unchanged` (outflow, runoff and every aquifer flow equal each day with and
without mixing volumes). On the 10 km map validate gave a byte-identical `validation.csv` and simulated series with the
code before and after the change.

**Results**, decision rule fixed by the coordinator before the runs: among main, flood-peak and clamp-200, each with
its fitted mixing volume, adopt the highest 10 km median KGE 1993-2023 among those with nitrate error not above
0.49 / 0.50 (halves 0 / 1) and a passive campaign safe water in 1960 of at least 0.913 (`modes_run campaign:1960 passive
1`, `UPSTREAM_RUNS_EVERY=4`); else main's sets with the mixing volume if it lowers main's error in both halves. KGE:
validate, median of the gauges with 10 years or more, 1963-1992 / 1993-2023. Peaks: mean annual hourly maximum over eHYD
1993-2023, sim/obs median by size 0-150 / 150-400 / 400-1,000 / 1,000-10,000 / above 10,000 km2 (`diag.py`, 10 km hourly
runs with the channel routing). SE hills: Huegelland Raab West (4.8 mg NO3/L) / Huegelland zwischen Mur und Raab (7.7).

| Variant | KGE 10 km | KGE 5 km | Peaks | Nitrate h0 / h1 | Within x2 | SE hills | Safe 1951 / 1960 | Rule |
|---|---|---|---|---|---|---|---|---|
| main, no mixing | 0.775 / 0.749 | 0.780 / 0.752 | 0.82 0.78 0.87 0.87 1.06 | 0.488 / 0.502 | 0.76 / 0.72 | 16.3 / 19.8 | 0.912 / 0.923 | reference |
| main, 16 m | same | same | same | 0.465 / 0.459 | 0.76 / 0.81 | 16.7 / 19.9 | 0.893 / 0.913 | adopted, then withdrawn |
| flood-peak, 64 m | 0.791 / 0.758 | 0.797 / 0.760 | 0.90 0.87 0.85 0.90 0.96 | 0.515 / 0.475 | 0.66 / 0.78 | 15.9 / 18.9 | 0.876 / 0.876 | fails both |
| clamp-200, 14.2 m | 0.782 / 0.745 | 0.785 / 0.747 | 0.96 0.88 0.85 0.91 0.98 | 0.468 / 0.438 | 0.74 / 0.86 | 17.0 / 19.4 | 0.878 / 0.902 | fails safe water |

Safe water is read at three digits, as in entry 2026-12-20-01: main with 16 m meets 0.913 exactly. Main with 10 m (0.463 /
0.459) gives 0.891 / 0.909 and would fail; the fallback of the rule would then adopt it.

**Groundwater bodies**, mg NO3/L (no mixing / with the fitted mixing volume):

| Body | GZUEV | main | flood-peak | clamp-200 |
|---|---:|---:|---:|---:|
| Boehmische Masse [MAR] | 29.7 | 32.8 / 33.7 | 127.1 / 120.5 | 31.5 / 31.2 |
| Schlierhuegelland [DUJ] | 15.9 | 13.0 / 22.0 | 49.7 / 39.8 | 28.1 / 30.1 |
| Schlierhuegelland [DBJ] | 21.3 | 15.6 / 26.7 | 57.2 / 45.9 | 32.9 / 38.8 |
| NOe Alpenvorland [DUJ] | 27.0 | 22.6 / 28.6 | 41.5 / 35.9 | 25.5 / 28.4 |
| Welser Heide [DUJ] | 26.9 | 11.5 / 16.9 | 36.0 / 31.9 | 26.1 / 26.5 |
| Unteres Ennstal (NOe, OOe) [DUJ] | 29.5 | 7.4 / 16.0 | 27.8 / 25.6 | 21.2 / 21.9 |
| Flyschzone [DUJ] | 8.1 | 9.9 / 14.3 | 16.6 / 16.4 | 12.6 / 13.7 |
| Huegelland Raab West [LRR] | 4.8 | 16.3 / 16.7 | 16.4 / 15.9 | 16.1 / 17.0 |
| Huegelland zwischen Mur und Raab | 7.7 | 19.8 / 19.9 | 19.0 / 18.9 | 19.9 / 19.4 |

The mixing volume does not bring the flood-peak sets back. Their foreland nitrate is driven by the flux, not the
storage: with the same leaching the flood-peak sets give the Bohemian Massif cells a fifth of main's recharge (unit 130:
23 against 121 mm a year), so the leaching, which goes to the aquifer whatever the recharge, arrives at five times the
concentration (37.5 against 7.1 mg N/L). On main the shorter Molasse residence (5 instead of 25 to 40 years) means less
denitrification: the foreland rises towards the means (Schlierhuegelland, NOe Alpenvorland, Unteres Ennstal) and the safe
water falls by 0.01 to 0.02. The south-eastern hills (not tuned) stay at two to four times the GZUEV means in every
variant: their recharge and leaching, not the volume, set them.

**Game catchments** (packages rebuilt; tap-water test `measure_tap_water_nitrate_on_the_packages`, ignored): Ybbs at
Greimpersdorf Molasse units 35.6 mg NO3/L against 27.0 (NOe Alpenvorland; 29.2 without mixing volume), so the test fails
on the Molasse; without the mixing volume it fails already on the Flysch units (10.0 against 8.1, within a fifth). The
reduced shares 0.05 and 0.18 were tuned with the hydrology's volume (with the mixing volume the Ybbs Flysch units give
14.5 mg NO3/L).

**Refit of the reduced shares (negative result, 2026-12-21).** Rule fixed by the user before the runs: the refitted
shares go forward if the GZUEV error stays at or below 0.465 / 0.459 in both halves and the tap-water test passes, or at
least each tap comparison on the Ybbs at Greimpersdorf is closer to its GZUEV mean than on main (Molasse 29.2 against
27.0, Flysch 10.0 against 8.1). Range stated before the fit, for both shares 0.05 to 0.5: the effective half-life of the
mixing volume is 2.5 a / s, and the classes of the nitrate reduction capacity of Kunkel and Wendland (FZ Juelich,
"Modellierung der Verweil- und Fliesszeiten sowie des Nitratabbaus im Grundwasser in NRW", GROWA+ NRW 2021, 2019-12-12;
after Boettcher et al. 1989, Wendland et al. 2014 and others) give 50, 10 and 5 years, s = 0.05, 0.25 and 0.5. For the
Molasse the low class is supported by Wild, Mayer and Einsiedl (2018, Water Resources Research 54, doi
10.1029/2018WR023396: Lower Bavarian Molasse, O2 reduction 0.015 per year, denitrification lag about 114 years); no
Flysch data were found. Grid 6 x 6 (Molasse 0.05 to 0.5, Flysch 0.05 to 0.5) on half 0:

| Molasse \ Flysch | 0.05 | 0.18 | 0.5 |
|---|---|---|---|
| 0.05 | 0.469 / 0.461 | 0.465 / 0.459 | 0.459 / 0.456 |
| 0.15 | 0.490 / 0.463 | 0.486 / 0.463 | 0.480 / 0.461 |
| 0.25 | 0.506 / 0.477 | 0.502 / 0.476 | 0.496 / 0.475 |
| 0.5 | 0.543 / 0.505 | 0.540 / 0.504 | 0.533 / 0.503 |

The fit lands on two bounds, Molasse 0.05 and Flysch 0.5 (0.459 / 0.456): the country bodies want less Molasse
denitrification, the one Flysch body of half 0 (Suedliche Flyschzone [DBJ]) more. On the Ybbs at Greimpersdorf this
gives Molasse 35.5 and Flysch 12.7 mg NO3/L, both farther from the means than on main; the test fails. The Ybbs Molasse
would need about 0.35 (28.2), which raises half 0 to 0.51 to 0.52; the Flysch stays at 12.7 even at the upper bound. The
country bodies and the three Molasse units of the Ybbs disagree, so the round does not go forward: the shares stay
0.05 and 0.18 (`regions/common/quality.toml`), and the mixing volume is switched off.

**Campaigns and scenarios with the tool on** (record of what it would do; not adopted) (`modes_run`, seeds 1 to 3, every reference campaign and scenario on Austria and both Ybbs
packages, after merging main 1e0358d with the population path; baseline: the same runs on main,
`data/logs/archive-1221-pop/pop`, within 0.2 points of r11). Points, means of the seeds, baseline / with mixing volume:

| Package | Run | 2000 | 2050 | 2100 | Mean safe water |
|---|---|---|---|---|---|
| Austria | passive | 46.3 / 41.2 | 49.0 / 44.6 | 49.3 / 46.7 | 0.956 / 0.948 |
| | scripted | 51.0 / 47.8 | 58.5 / 56.0 | 60.4 / 59.0 | 0.969 / 0.965 |
| Ybbs at Greimpersdorf | passive | 61.9 / 56.9 | 64.5 / 61.9 | 63.0 / 61.3 | 0.977 / 0.967 |
| | scripted | 70.3 / 67.4 | 73.4 / 72.0 | 73.8 / 72.8 | 0.984 / 0.977 |
| Ybbs at Opponitz | both | unchanged | | | 0.984 |

Only the safe-water part of the score moves; elections, ecology, debt and standing are the same in every seed. Every
scenario keeps its outcome: the scripted runs meet their targets, the passive runs fail as before. The safe water of the
recovery in Austria falls from 0.938 to 0.928 (passive) and from 0.939 to 0.931 (scripted), above the target of 0.915;
the ecology of the dry years from 0.5394 to 0.5389 (target 0.538), all else equal to the fourth digit. On the pre-merge
code (r11 against the same runs with the mixing volume, `data/logs/mix/r12`) the changes agree within 0.2 points.
These references were not adopted: `scenarios.toml` and `docs/modules/modes.md` keep main's values (1e0358d).

**Switch off (the state of the branch).** Packages rebuilt with the switch at 0; passive campaigns seed 1 on Austria and
the Ybbs at Greimpersdorf equal `archive-1221-pop/pop` in every score, the 150 yearly DJF lines and the summary:
Austria 48.6 points (means safe 0.9555, eco 0.526, debt/gdp 0.00004, standing 44.3, approval 59.9), Ybbs at
Greimpersdorf 63.0 points (means safe 0.9766, eco 0.602, debt/gdp -0.00550, standing 44.3, approval 72.2).

**Choice of the bound.** The range of the Molasse depth was first derived from the precipitation surplus (10 to 60 m);
the model's own recharge of the Molasse cells is larger (160 mm on main), and the residence time of the box is its volume
over that recharge, so 5 to 25 years mean 16 to 80 m. The change was made after the 10 m grid point and its safe water
(0.909) were known. Both bounds give the same adopted family (main's sets with the mixing volume); they differ in the
Molasse depth (10 or 16 m), the nitrate error (0.463 or 0.465 in half 0) and the safe water in 1960 (0.909 or 0.913).

Reproduce: `data/logs/mix/variant.sh <variant>` (sets, regionalise, validate both maps, hourly run, package),
`river_quality PACKAGE 2013 2015 2019` with `UPSTREAM_MIXING_DEPTHS=molasse=<m>` on a package whose
`landscape/quality/quality-region.toml` carries the table, `modes_run PACKAGE campaign:1960 passive 1` with
`UPSTREAM_RUNS_EVERY=4`, `data/logs/mix/rebuild.sh`, `data/logs/mix/r13.sh` (r12: before the merge).
