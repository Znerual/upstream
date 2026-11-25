# 2026-11-25: Sub-daily hydrology: rain cascade and flash-flood peaks

Branch `sim/subdaily-hydrology`, roadmap item 18 (`docs/modules/subdaily.md`).

### 1. Daily-to-hourly rain cascade

Data: GeoSphere Austria, Stationsdaten-v2 (1 h), hourly precipitation sums `rr`, 2008-2023, CC BY 4.0
(https://doi.org/10.60669/9bdm-yq93; dataset page read 2026-11-25), 12 stations around the Ybbs downloaded through the
dataset API into `data/raw/geosphere-hourly/` (64 MB, not shipped; `pipeline/geosphere_hourly_download.py` fetches it again). Complete UTC days only.

Split: fit on Lunz am See (7110), Weyer (7002), Lilienfeld-Tarschberg (5625), Kremsmuenster (5012), Windischgarsten
(9919), St. Poelten Landhaus (5609); check on Waidhofen an der Ybbs (101), Amstetten (5316), Mariazell (7221),
Oberndorf an der Melk (5412), Wachtberg bei Steyr (5116), Melk (5413). Commands:

    upstream-cli rain cascade-fit --dir data/raw/geosphere-hourly --stations 7110,7002,5625,5012,9919,5609 --out regions/austria/rain_cascade.toml
    upstream-cli rain cascade-check --dir data/raw/geosphere-hourly --stations 101,5316,7221,5412,5116,5413 --params regions/austria/rain_cascade.toml --realisations 20

The check disaggregates the observed daily totals 20 times and compares statistics of wet days (at least 1 mm):

| Held-out station | Wettest-hour share obs / cascade | Wet hours | Mean annual maximum hour, mm | 99th percentile of wet hours, mm |
|---|---|---|---|---|
| Waidhofen an der Ybbs | 0.401 / 0.406 | 6.93 / 7.60 | 20.9 / 25.0 | 7.00 / 8.06 |
| Amstetten | 0.419 / 0.425 | 6.24 / 6.90 | 20.7 / 21.2 | 7.20 / 7.57 |
| Mariazell | 0.386 / 0.414 | 6.99 / 7.32 | 20.2 / 22.9 | 6.90 / 7.95 |
| Oberndorf an der Melk | 0.422 / 0.423 | 6.24 / 7.08 | 19.8 / 25.4 | 8.40 / 8.89 |
| Wachtberg bei Steyr | 0.416 / 0.425 | 6.31 / 6.91 | 19.6 / 22.1 | 7.40 / 7.75 |
| Melk | 0.473 / 0.455 | 5.25 / 6.15 | 16.5 / 16.6 | 9.20 / 7.71 |
| **Mean relative error** | **+1.4 %** | **+10.8 %** | **+12.8 %** | **+5.0 %** |

On the six fitting stations: +0.5 %, +10.3 %, +20.0 %, +9.0 %. A first version with two volume classes overestimated the
annual maximum hour by 33 % (held out) and the 99th percentile by 26 %, the known tendency of cascades with few
classes; four volume classes (quartiles) brought them to the values above. The cascade puts rain into slightly too many
hours of a wet day (11 %) and makes the largest hours of a year slightly too large (13 %).

### 2. Flash-flood peaks of small catchments

`cargo test --release -p upstream-godot measure_flash_flood -- --ignored --nocapture`
(`actions/subdaily_tests.rs`): the Ybbs at Greimpersdorf package played from 1950 to 2019 with the hourly step on all
units of at most 150 km2 upstream area, annual maxima 2006-2019. Observed: eHYD Q-Monatsmaxima (instantaneous) and
Q-Tagesmittel (CC BY 4.0) of the Ois at Lunz am See (HZB 209551, 117.9 km2) and the Kleine Ybbs at Ybbsitz (HZB
209130, 98.5 km2); the gauges were placed in the package's units by their coordinates (EPSG:31287 to the package's
EPSG:3035 grid): Lunz in unit 21 (114.1 km2 upstream), Ybbsitz in unit 15 (107.6 km2).

| Gauge | Mean annual maximum: hourly peak / observed instantaneous, m3/s | Daily maximum: simulated / observed | Median yearly ratio peak / daily maximum: simulated / observed |
|---|---|---|---|
| Ois at Lunz am See | 76.0 / 96.2 | 48.9 / 61.5 | 1.51 / 1.62 |
| Kleine Ybbs at Ybbsitz | 74.5 / 67.5 | 34.2 / 34.2 | 2.22 / 1.92 |

Nothing was tuned on the peaks: the lag is 0.6 times Kirpich's time of concentration over a Hack's-law stream length,
the quick flow is separated with the literature constant of the Lyne-Hollick filter, and the cascade comes from the
rain stations. The daily step alone gives the daily maximum (ratio 1); with the hourly step the ratio is within 7 %
(Ois) and 16 % (Kleine Ybbs) of the observed. The Ois is low in the daily model already (20 %), the hourly peak too. The
daily maxima change by 1 to 2 % with the nesting (more infiltration excess on convective days), the outlet runoff
2006-2019 by 0.1 % (13,229 against 13,212 mm); the run to 2019 takes 5.6 s instead of 4.6 s.

### 3. Tests

Cascade: volume kept and deterministic, a fit on rain concentrated in one hour or spread evenly is recovered, the table
round-trips. Soil: the hourly excess of even rain below the capacity is zero, of a burst the excess; for exponential
intensities over 24 hours its mean equals the daily formula. Storm-water: the hourly throttle cuts the peak and conserves
water, a small basin spills. Sub-daily layer: Kirpich and the lag, a burst raises the peak and a long lag damps it, the
reservoir conserves water, cascades only for nested units. Basin: nested units shed more runoff on storm days, the
balance closes to 1e-6 mm, an unnested unit is identical to the daily model.

Screenshot: `screenshots/subdaily/greimpersdorf-flash-unit15.png` (Ybbsitz, autumn 1951: the hourly peak row and the
chart of the day). The storm-water throttle could not be shown in a 1950s screenshot: the towns of the package have
almost no sealed area then, so the retention order is refused; the hourly throttle is covered by its tests.
