# 2026-12-23: Economic model: water per unit of industrial output

Command: `cargo run --release -p upstream-game --example economy2_water -- data/processed/austria/economy/inputs`. Water use of manufacturing (public and own supply, Eurostat `env_wat_ind`) over real value added (`nama_10_a64`), 2000 to 2024. "West" are Belgium, Germany, Denmark, Spain, Finland, the Netherlands and Sweden, "east" Bulgaria, Croatia, Poland, Serbia, Slovenia and Czechia. Trends are medians of the countries; the test takes the trend up to 2012 and compares the years after it.

- All manufacturing, west: -2.6 % a year (spread 1.0). Out of sample the median error of the logarithm is 0.09, with -1 % 0.11, without a trend 0.18. **Adopted** in place of the assumed -1 %.
- By branch: food -0.8, textiles -3.1, paper -4.1, chemicals and refining -3.3, metals -2.4. Out of sample the branch trends beat no trend for textiles, chemicals and metals, not for food and paper (0.22 against 0.20). The differences between the branches are smaller than those between the countries: weak evidence, used because no better number exists.
- The trend after 2012 is not weaker than before (-3.0 against -1.7 in the west, -4.8 against -6.6 in the east). The fading of the trend in the game is therefore a **design choice**, towards the 1 % a year of the literature (Water Futures and Solutions, IIASA IR-15-014, Table 3, scenario SSP2).
- The choice of the western countries for Austria is a judgement made after the first look at the panel (the eastern ones replaced old plants after 1990). All countries together give -3.5 %.

**Austria.** No split by branch is published. Abstraction of industry (`env_wat_abs`) fell from 1,560 million m3 in 1980 to 1,220 in 2002, -1.1 % a year; from 1995 to 2002 -0.7 % a year at +2.7 % real value added, so -3.4 % a year per unit, in line with the panel. The value of 2008 (1,657) comes from another method.
"Wasserschatz Oesterreichs" (BMLRT 2021, background document, sections 6.3 and 9.5): 2,210 million m3 a year today for industry with energy supply, 2,237 in 2050, by expert judgement, "about constant" without structural change. The model: 0.87 of the start in 2050 (0.59 to 1.18), 0.81 in 2099 (0.57 to 1.15), 20 seeds. The report's 1.01 lies inside the range, above the median.

**Works of the map** (`regions/austria/industry_history.csv`): 99 in operation in 1961, 84 in 1995, 62 in 2020; textiles 22, 13 and 4, paper 15, 15 and 14, steel 7 throughout. Closures explain textiles only; in paper and steel the works stayed, so the fall of the water use there came from less water per tonne.

**The demand tables** (`docs/modules/water-use.md`) hold the use of 2023 for self-supplied industry; the factor of the model acts on this value.

```
branch, group: trend 2000-2024 % a year, spread, countries | to 2012 | from 2012 | error after 2012 with no trend, -1 %, trend to 2012, half of it (n)
C, west: -2.6, 1.0, 6 | -1.7 | -3.0 | 0.18 0.11 0.09 0.12 (57)
C, east: -5.3, 1.3, 5 | -6.6 | -4.8 | 0.25 0.19 0.20 0.08 (48)
C, all: -3.5, 2.5, 11 | -3.3 | -3.7 | 0.19 0.13 0.06 0.10 (105)
C10_C11, west: -0.8, 1.0, 7 | -0.4 | -1.4 | 0.11 0.12 0.11 0.11 (57)
C10_C11, east: -3.0, 1.8, 5 | -5.9 | -0.4 | 0.21 0.19 0.33 0.14 (60)
C10_C11, all: -1.2, 1.7, 12 | -1.7 | -0.9 | 0.15 0.15 0.14 0.14 (117)
C13-C15, west: -3.1, 3.4, 7 | -6.6 | -3.1 | 0.33 0.29 0.19 0.25 (57)
C13-C15, east: -4.0, 4.3, 5 | -13.3 | -2.1 | 0.24 0.21 1.09 0.52 (58)
C13-C15, all: -3.6, 3.1, 12 | -9.7 | -2.6 | 0.28 0.26 0.54 0.29 (115)
C17, west: -4.1, 5.1, 7 | -4.8 | -2.6 | 0.20 0.19 0.22 0.18 (57)
C17, east: -3.9, 2.3, 5 | -3.0 | -2.4 | 0.21 0.16 0.12 0.15 (60)
C17, all: -4.0, 4.9, 12 | -4.7 | -2.5 | 0.20 0.17 0.22 0.16 (117)
C19-C21, west: -3.3, 1.8, 6 | -2.4 | -4.3 | 0.33 0.26 0.18 0.25 (49)
C19-C21, east: -5.8, 5.5, 5 | 0.3 | -3.9 | 0.23 0.21 0.25 0.24 (58)
C19-C21, all: -3.6, 4.4, 11 | -2.4 | -3.9 | 0.29 0.24 0.19 0.24 (107)
C24, west: -2.4, 1.3, 6 | -0.6 | -2.0 | 0.29 0.24 0.26 0.28 (57)
C24, east: -5.2, 2.4, 5 | -8.3 | -3.9 | 0.28 0.24 0.28 0.15 (60)
C24, all: -3.3, 2.8, 11 | -5.3 | -2.7 | 0.29 0.24 0.16 0.18 (117)
C29_C30, west: 0.3, 4.2, 5 | -1.6 | -2.1 | 0.16 0.14 0.15 0.14 (47)
C29_C30, east: -9.7, 2.1, 5 | -7.2 | -5.9 | 0.93 0.84 0.49 0.66 (60)
C29_C30, all: -5.2, 7.6, 10 | -2.9 | -3.4 | 0.38 0.39 0.36 0.41 (107)
```
