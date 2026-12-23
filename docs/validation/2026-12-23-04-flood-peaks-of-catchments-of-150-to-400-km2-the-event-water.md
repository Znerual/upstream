# 2026-12-23: Flood peaks of catchments of 150 to 400 km2: the event water arrives too slowly

Question: since the main parameter sets were kept (entry 2026-12-20-01) the mean annual hourly maximum of catchments of
150 to 400 km2 is 0.77 of the observed. Which process holds it down? **Diagnosis only: no parameter, table or code
changed.**

Method: country model, 10 km map, hourly step, as the pipeline step `validate` runs it, with `--peaks-out`; 1993-2023,
gauges whose unit area is within 20 % of theirs, medians over the gauges. Each variant changes one thing in every set.

**The deficit is in the daily flow, at the scale of one day.** Simulated over observed, 77 gauges:

| Mean annual maximum of | 1 h | 1 day | 3 days | 10 days | 30 days | mean flow |
|---|---:|---:|---:|---:|---:|---:|
| 150 to 400 km2 | 0.78 | 0.81 | 0.98 | 1.07 | 1.06 | 1.01 |
| 400 to 1,000 km2 | 0.87 | 0.89 | 1.02 | 1.11 | 1.11 | 1.04 |

The ratio of hourly to daily maximum is right (1.61 simulated, 1.62 observed), and so is the water of three days. The
event's water is there, but spread over more than one day.

| Variant (150 to 400 km2) | Hourly peak | Daily max | 3-day max | Mean flow | Hourly / daily | KGE 1963-92 / 1993-23, all gauges |
|---|---:|---:|---:|---:|---:|---|
| as now | 0.78 | 0.81 | 0.98 | 1.01 | 1.61 | 0.776 / 0.749 |
| no local store (`--local-store 0`) | 0.90 | 0.93 | 1.04 | 1.01 | 1.62 | 0.771 / 0.753 |
| velocity x 2 (channel and local store) | 0.81 | 0.85 to 0.88 | 1.01 | 1.01 | 1.63 | 0.776 / 0.755 |
| upper-zone `k0` x 0.5 | 0.85 | 0.90 | 1.02 | 1.01 | 1.77 | 0.769 / 0.753 |
| `upper_threshold` x 0.5 | 0.86 | 0.94 to 0.96 | 1.11 | 1.01 | 1.54 | 0.762 / 0.739 |
| `beta` x 0.5 (more runoff from a wet soil) | 0.73 | 0.78 | 0.97 | 1.09 | 1.63 | 0.765 / 0.731 |
| precipitation factors x 1.1 | 0.95 | 1.02 | 1.20 | 1.21 | 1.64 | 0.625 / 0.625 |

(Where two daily values are given, the first is of the gauges with 10 years of daily and hourly maxima, the second of the
3-day sample.)

**Reading.**

- **Not the precipitation**: 3-day maxima and mean flow are right; factors 10 % higher lift the peaks by breaking the
  water balance.
- **Not the runoff share of the soil** (`beta`): more of it lowers the peaks and raises the mean flow.
- **The local store of the routed reaches** is the largest single lever found (entry 2026-12-19-02): without it the
  hourly peak rises from 0.78 to 0.90 and the daily one from 0.81 to 0.93, at the same KGE (-0.005 / +0.004) and the
  same within-day shape. It is a daily linear reservoir with the time `reach length / velocity` on the unit's own runoff,
  fed with the whole day at once, so it carries part of a flood day into the next day, on top of the quick-flow
  reservoirs of the hourly step. 0 to 150 km2 then reach 0.98 (now 0.82).
- The upper zone (`k0`, `upper_threshold`) holds a smaller part; speeding it up costs KGE or overshoots the within-day
  ratio.

A candidate for the coordinator: the local store (off, or its time judged against the hourly quick-flow reservoirs, which
may delay the same water), together with the calibration of the donors, which were fitted with it on. The other peak
classes rise with it as well (400 to 1,000 km2 hourly 0.87 to 0.96; above 10,000 km2 1.06 to 1.07).

Logs: `data/logs/water-tune/fp/` and `variants.py`, `fp.sh`, `diag.py` (of the peak round), `diag2.py`.
