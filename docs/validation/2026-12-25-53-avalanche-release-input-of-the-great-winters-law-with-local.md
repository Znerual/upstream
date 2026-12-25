# 2026-12-25: Avalanche release: input of the great winters, law with local return periods, second look failed

Protocol: `docs/research/avalanche.md`, section 14, committed before the comparison; full tables in section 15. Scripts and downloads are offline under `data/logs/avalanche/`.

**Question.** The great winters block the avalanche model from being on by default. Is the snowfall of the game too low in them, and does a release law with long sums and extent give the recorded number of avalanches?

| Test | Required | Result | Outcome |
|---|---|---|---|
| Snowfall above 1,500 m, 20 January to 28 February 1999, against SNOWGRID-CL (204, 223, 195 mm by band) | not lower | 265, 284, 277 mm; 207, 221, 216 without the snowfall correction | not too low |
| The same, 25 December 2018 to 20 January 2019 (163, 166, 137 mm) | not lower | 211, 206, 195 mm; 164, 160, 152 | not too low |
| Snowfall at 25 stations against gauges | none set | 1.36 times with the correction, 1.06 without | not too low |
| Held-out great winters, median within a factor of 2 | 5 of 7 | **2 of 7** (phase 0b: 3) | **failed** |
| Twelve held-out winters in the 90 % spread | 10 of 12 | **7 of 12** (phase 0b: 8) | **failed** |
| 1998/99 and 2018/19 when left out of the fit | for information | 155 against 138 and 86 against 192 unit days | in the spread |

**Reading.** The input is not the cause. Local return periods of the sums of 15 and 30 days improve the law on left-out development winters and put 1998/99 right, as Schweizer et al. (2009) let expect. Five of the seven held-out great winters
had no exceptional sum over 30 days in the forcing, and the record is 3 to 6 times the law there. This is not chance: a true law with the same scatter would pass the first line with 70 % and give two or fewer of seven with 2 %.
The completeness of the cadastre changes strongly by decade, which limits any law fitted to it.

**Evidence.** There are 11 great winters in 73 years. All have been seen, four are in the fit. The second look was made once; no further round was made on the same winters.

**Decision.** The gate is not loosened. The model stays switched off.
