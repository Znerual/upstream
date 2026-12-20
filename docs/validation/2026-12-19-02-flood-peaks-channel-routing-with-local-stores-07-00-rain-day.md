# 2026-12-19: Flood peaks: channel routing with local stores, 07:00 rain day and the peak objective


Question: the country model reached only 0.77 to 0.83 of the observed mean annual hourly maxima of rivers of 150 to 1,000 km2
(1993-2023), and its daily flows reacted one day early. Do routing at channel speed, the 07:00 rain day of the gridded forcing
and a flood term in the calibration objective raise the peaks without costing the held-out fit?

Changes (`docs/modules/country.md`, 1.3 and 1.4; `docs/modules/calibration.md`, "Flood-peak round"):

- Forcing: the part of a SPARTACUS or HYRAS-DE day (07:00 to 07:00) that fell after midnight moves to the next day, by the
  hourly ERA5-Land shares of the unit's nodes. Alone, without recalibration: country median KGE 0.776 / 0.742 to 0.775 / 0.752
  (1963-1992 / 1993-2023), the one-day early reaction gone.
- Routing: Muskingum-Cunge on every reach (`channel_routing_km2 = 1`, before 2500 km2) and a local store per unit with the
  set's velocity (`local_store`).
- Calibration: objective `kge-logkge-mam7-peak` (flood term `1 - |ln(sim / obs)|` of the mean annual daily maxima of the
  calibration years); all twelve donors and five zones, three seeds each; seed choice, parameter sets and precipitation
  factors fitted again on 1963-1992 on both maps.

Country, 10 km map, hourly step, same gauges (`data/logs/fp/base` on main against `fp/peaks3` on the branch):

| | before | after |
|---|---:|---:|
| Median KGE 1963-1992 (187 gauges) | 0.776 | 0.794 |
| Median KGE 1993-2023 (235 gauges) | 0.742 | 0.759 |
| Share of gauges above KGE 0.5, 1993-2023 | 84 % | 86 % |

Mean annual maximum, simulated over eHYD, median of the gauges by catchment size (hourly maximum over the instantaneous
monthly maxima; daily maximum over the daily means):

| Size class | n | 1976-1992 hourly before / after | 1993-2023 hourly before / after | 1993-2023 daily before / after |
|---|---:|---:|---:|---:|
| 0-150 km2 | 15 / 23 | 0.93 / 0.95 | 1.02 / 0.89 | 1.02 / 1.05 |
| 150-400 km2 | 65 / 77 | 0.82 / 0.89 | 0.77 / 0.94 | 0.83 / 0.87 |
| 400-1,000 km2 | 38 / 50 | 0.86 / 0.84 | 0.83 / 0.83 | 0.84 / 0.90 |
| 1,000-10,000 km2 | 39 / 51 | 0.84 / 0.87 | 0.79 / 0.88 | 0.83 / 0.91 |
| above 10,000 km2 | 6 / 11 | 1.05 / 1.01 | 0.99 / 0.96 | 1.01 / 0.99 |

The ratio of hourly to daily maximum, observed 1.71 / 1.62 / 1.48 / 1.29 in 1993-2023, is now 1.77 / 1.60 / 1.38 / 1.22 (before
2.11 / 1.63 / 1.54 / 1.27): the small catchments no longer overshoot, the rivers of 400 to 10,000 km2 are now too smooth within
the day.

5 km map, same gauges: median KGE 0.765 / 0.737 to 0.796 / 0.760.

Catchment fits. Every new donor seed scores higher under the new objective than the old set, and the flood term of the
calibration years comes out at 0.0 % for most of them, a sign that it fits those years. The held-out KGE of the catchment
fits is often lower than with the old values under the same forcing and routing:

| Catchment (held-out period) | old values | new seeds | annual maximum, old / best new seed |
|---|---:|---:|---:|
| Ybbs at Opponitz (1993-2023) | 0.858 | 0.608 / 0.688 / 0.762 | -19.5 % / -2.1 % |
| Ybbs at Greimpersdorf (2001-2023) | 0.858 | 0.832 / 0.795 / 0.793 | -11.4 % / -4.9 % |
| Oetztaler Ache at Tumpen (1993-2023) | 0.954 | 0.828 / 0.888 / 0.928 | +1.5 % / -1.6 % |

Decision: the country maps take the new donors, zones and tables, because the country validation improves in both periods
and in most peak classes; the weight of the peak term stays. The three game catchments keep their stored values with the new
routing settings, because their held-out KGE is higher than that of every new seed; their peaks stay low at the Ybbs.

Open: the hourly-to-daily ratio of 400 to 10,000 km2; the low Ybbs peaks; moving storms (branch `sim/storms-1`) to be judged
on the new sets.

Follow-up (2026-12-20): these sets carry aquifer storages that discharge does not identify, and the groundwater nitrate
and the safe-water share of the passive campaign moved with them. Entry 2026-12-20-01 bounds the storage, calibrates two
variants again and applies a decision rule fixed beforehand: none of the set families qualified, so the maps run main's
donor, zone and regional sets with this round's routing, local stores and rain day (10 km median KGE 0.773 / 0.751).
