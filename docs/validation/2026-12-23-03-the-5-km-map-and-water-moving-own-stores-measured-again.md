# 2026-12-23: The 5 km map and water-moving own stores measured again

Question: two things earlier rounds left unmeasured. No model, table or default changed.

## The 5 km map after the nitrate changes of 2026-12-22

**KGE** (pipeline step `validate` of `country-5km.toml`, gauges with 10 years or more): median 0.781 on 258 gauges
(1963-1992) and 0.752 on 315 (1993-2023); entry 2026-12-20-01 had 0.780 / 0.752. The 10 km map gives 0.776 / 0.749 on
187 / 235.

**Nitrate** (`river_quality data/export/austria-5km 1961 2015 2019`, the package as exported on main; scored with
`quality_compare.py` and `quality_groundwater_at.py`, mean absolute log ratio, halves 0 / 1):

| | Groundwater | Bodies | Within x2 | Median ratio | Resolved rivers | Number | Within x2 | Median ratio |
|---|---|---|---|---|---|---|---|---|
| 10 km | 0.47 / 0.41 | 38 / 36 | 0.71 / 0.81 | 1.13 / 1.05 | 0.26 / 0.26 | 55 / 40 | 0.93 / 0.90 | 0.94 / 1.01 |
| 5 km | 0.44 / 0.39 | 49 / 48 | 0.76 / 0.83 | 0.98 / 0.99 | 0.29 / 0.29 | 69 / 54 | 0.90 / 0.89 | 0.94 / 0.89 |

The loss law, fitted on the 10 km map, carries over: the groundwater is at least as good on 5 km. The two maps resolve
different bodies and stations, so the columns are not a like-for-like comparison.

## `move_water` with the corrected reservoir area (commit 1a47069)

Austria 10 km, `[store] move_water` true against false; the hydropower sizing of entry 2026-12-23-01 is in both.
Entry 2026-12-21-10 was measured with synthetic reservoirs of 1 m2 per million m3.

**Country run** (`upstream-cli country run` with `--hydropower` and `--reservoir-storage`): 29 synthetic reservoirs,
457 Mm3. Median KGE 0.776 both (1963-1992) and 0.749 to 0.755 (1993-2023). The swing of the monthly storage of the
hydropower reservoirs rises from 408 to 506 Mm3 (lowest in March, highest in October), against about 1,000 Mm3 of
published usable volume (entry 2026-11-25-16: 381).

**Campaigns from 1961** (seed 1, no player action):

| | false | true |
|---|---:|---:|
| Units with another mean flow (2015-2019) | - | 155, at most 0.125 m3/s (2.7 %) |
| River nitrate, halves 0 / 1 | 0.255 / 0.257 | 0.256 / 0.260 |
| Groundwater nitrate, halves 0 / 1 | 0.469 / 0.410 | 0.469 / 0.410 |
| Hydropower 2005-2023, TWh/yr (record 38.87) | 37.83 | 37.89 |
| r / RMSE of the years, TWh | 0.883 / 1.58 | 0.885 / 1.53 |
| Generation DJF / MAM / JJA / SON, GWh (1993-2023) | 7,903 / 9,604 / 11,053 / 8,927 | 7,762 / 9,626 / 11,236 / 8,932 |
| Water in own stores and all reservoirs at the season's end, Mm3 | 2,065 / 2,314 / 2,953 / 2,715 | 2,056 / 2,359 / 2,943 / 2,686 |

**Reading.** The switch moves storage from the plants' own stores into the routed river, but the campaign already had
that storage: the swing of own stores and reservoirs together is about 890 Mm3 between the season ends either way. The
season totals of the generation do not improve: winter falls by 141 GWh and summer rises by 183 GWh, more summer-heavy,
where storage plants move water into winter. No observed monthly generation is in the repository, so the direction is
a judgement, not a score. The gain of the country run (KGE 1993-2023 and the swing of the routed storage) is real and
small. The default stays off.

Logs: `data/logs/water-tune/` (`val-5km.log`, `rq5-base.csv`, `val-mw-*.log`, `res-mw-*.csv`, `h-mw-*.csv`, `rq-mw.csv`,
`swing.py`, `mwcmp.py`, `flow.py`). `hydro_years` writes the storage columns; `UPSTREAM_REGIONS` points `hydro_years`
and `river_quality` at region tables with the switch on.
