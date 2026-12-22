# 2026-12-22: Loss law and mapped deposition on for Austria: reference campaigns measured again

Decision of the user: the candidate of entry 2026-12-22-04 is on for Austria (`deposition = "emep"`,
`nutrients.deposition_on_farmland = 0`, `subsurface_seepage_share = 0.1`, `subsurface_seepage_slope_pct = 5`). The Molasse units of
the Ybbs may miss their GZUEV mean by a quarter in the tap-water check (21.5 against 27.0 mg/L); the Flysch keeps a fifth.
All packages and flood caches were rebuilt.

Measurement: the set of 2026-12-20 (campaigns to 2100 and every scenario, passive and scripted, seeds 1 to 3, elections held).

| Package | To | Passive, before | Passive, now | Scripted, before | Scripted, now |
|---|---|---:|---:|---:|---:|
| Austria | 2000 | 46.3 | 42.3 | 51.0 | 46.2 |
| | 2050 | 48.9 | 41.1 | 58.5 | 48.8 |
| | 2100 | 49.3 | 38.8 | 60.6 | 48.1 |

The Ybbs packages stay within 0.2 points. **Every scenario target holds**: with each seed the scripted run meets all of them and
the passive run misses at least one, so none was changed.

**Control** (Austria, seed 1, same binary, the tables of `5f2384c` without the two switches), points to 2100:

| | Without the law | With the law | Mean safe share |
|---|---:|---:|---|
| Passive | 52.3 | 38.2 | 0.966 to 0.926 |
| Scripted | 62.0 | 48.4 | 0.973 to 0.934 |

Ecology, debt, standing, approval and the number of laws are the same, so the law acts on the safe water alone. The score
spreads safe shares of 0.90 to 1.00 over 35 points.

**Where**: Austrian residents over cell groundwater above 50 mg NO3/L (2015-2019, `river_quality`) rise from 239,000 to
568,000, although the cells above the limit fall from 128 to 92 on the whole map. One unit decides: 392 (eastern Vienna and Marchfeld,
293,000 people) goes from 45.1 to 57.9 mg/L. That is 3.2 % of the residents, about the size of the loss. The spring mains and
waterworks of Vienna in `regions/austria/supply.toml` serve the units 389 and 430 to 432 but not 392, so its people drink local
groundwater in the model. The real network of Vienna is fed mostly by the Alpine springs. The law exposes this gap; it was not fixed
here, and a run with the unit on the mains was not made. The Austrian references are therefore likely too low.

Logs: `data/logs/audit-1222/meas/`, `data/logs/audit-1222/ctl/`.
