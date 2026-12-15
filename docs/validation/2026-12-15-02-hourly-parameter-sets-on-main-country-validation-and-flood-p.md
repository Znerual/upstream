# 2026-12-15: Hourly parameter sets on main: country validation and flood peaks on both computing paths

Merge of `sim/flood-hourly` (7220c5f). The packages were exported from the committed hourly sets of
`regions/austria/params/` (`build_country.py ... --steps regionalise,validate,display`). An earlier rebuild had read the
daily sets still present in `data/processed`, because `reproduce.py --steps params` did not overwrite existing files.

Country validation, gauges with ten years or more, median KGE:

| Model | 1963-1992 | 1993-2023 |
|---|---:|---:|
| 10 km units | 0.659 (170 gauges) | 0.619 (219 gauges) |
| 5 km units | 0.659 (240 gauges) | 0.647 (296 gauges) |

Flood peaks of the 10 km package, passive play, 2006-2019, medians over the gauges:

| Upstream area | Gauges | Peak / eHYD instantaneous | Daily maximum / eHYD daily | Peak-to-daily ratio, simulated | Simulated / observed ratio |
|---|---:|---:|---:|---:|---:|
| up to 150 km2 | 19 | 0.90 | 1.30 | 1.09 | 0.69 |
| 150 to 1,000 km2 | 110 | 0.62 | 0.88 | 1.03 | 0.67 |
| 1,000 to 10,000 km2 | 33 | 0.61 | 0.79 | 1.00 | 0.81 |

The CPU and the GPU path give the same medians. The peaks stay too flat in every class, and the near-correct height of the
small gauges rests on daily maxima that are 30 % too high.

Reproduce: `UPSTREAM_DEV_KEEP_OFFICE=1 UPSTREAM_COMPUTE=cpu target/release/examples/flood_peaks data/export/austria
data/processed/austria/validation/validation.csv data/raw/ehyd/owf out.csv 2006 2019`. Without the first variable a lost
election ends the passive campaign in the spring of 1974 and no gauge is compared.
