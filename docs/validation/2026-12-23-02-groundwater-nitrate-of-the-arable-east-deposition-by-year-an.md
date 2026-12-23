# 2026-12-23: Groundwater nitrate of the arable east: deposition by year and a loss in base flow do not help

Question: after the loss law and the mapped deposition (entry 2026-12-22-05) the dry east stays too low (Wulkatal,
Suedliches Wiener Becken-Ostrand) and Raab West, Heideboden and Seewinkel too high. Two ideas were not yet tested:
the deposition of its year (EMEP gives about 45 % more in 1990 than in 2015-2019) and a further loss in the base flow
of the rivers. Austria 10 km, campaigns from 1961, means 2015-2019, mean absolute log ratio, halves 0 / 1.
**Both ideas are rejected; no code and no table changed.**

**Baseline** (`river_quality data/export/austria 1961 2015 2019`), reproduced to the last digit of the scored run of
entry 2026-12-22-04: groundwater 0.469 / 0.410, rivers 0.255 / 0.257. (The 0.499 / 0.503 and 0.325 / 0.332 of earlier
entries are the model before the loss law.)

**Deposition by year.** Upper bound first: the whole deposition table times 1.45 in every year, more than any yearly
path between 1961 and 2019 would give.

| | Groundwater | Median ratio | Rivers | Median ratio |
|---|---|---|---|---|
| Baseline | 0.469 / 0.410 | 1.13 / 1.05 | 0.255 / 0.257 | 0.94 / 1.01 |
| Deposition x 1.45 | 0.516 / 0.445 | 1.32 / 1.21 | 0.262 / 0.298 | 1.05 / 1.16 |

| Body, mg N/L | Measured | Baseline | x 1.45 |
|---|---:|---:|---:|
| Wulkatal | 14.3 | 5.7 | 6.0 |
| Wiener Becken-Ostrand | 19.8 | 7.0 | 7.4 |
| Parndorfer Platte | 20.5 | 15.9 | 16.2 |
| Raab West | 1.1 | 3.0 | 3.2 |
| Heideboden | 4.8 | 16.7 | 17.0 |
| Seewinkel | 7.5 | 19.2 | 19.6 |

All four scores get worse and the eastern bodies hardly move: the added nitrogen falls on the land outside the farms
(the farm balance already holds its deposition of the year), so it raises the Alpine and hill units, not the arable
plains. A yearly series was therefore not built.

**A loss in base flow** acts on the rivers only, so it cannot improve the groundwater, which the rule of the round
asks for. It would not help the rivers either: screened by scaling every river concentration of the baseline, a
factor of 0.95 gives 0.269 / 0.264 and 0.9 gives 0.291 / 0.281 (half 0 worse, median ratio already 0.94 / 1.01).
It would only pay together with a higher groundwater share on steep land, which entry 2026-12-22-04 found worse on
half 0, and the arable bodies lie on flat land, where the share is already 1.

The mixing volume with the loss law (0.462 / 0.412 in entry 2026-12-22-04) still fails the same rule on half 1.

What remains for the east: the seepage of the law (about 15 mg N/L at Parndorf and in the Wulka basin) is near the
measurement, but the cells renew in decades, so a campaign from 1961 holds the low input of its first years.

Logs: `data/logs/water-tune/` (`rq-base.csv`, `dep145.csv`, `score.py`, `riverk.py`).
