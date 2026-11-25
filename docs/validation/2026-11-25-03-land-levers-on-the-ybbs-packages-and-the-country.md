# 2026-11-25: Land levers on the Ybbs packages and the country

Branch `sim/land-levers`, roadmap item 21 (`docs/modules/land-levers.md`). Effect of buffer strips, field drainage and
peat rewetting on nitrate, sediment, peak flow, water temperature and ecological status, on the two Ybbs game packages
(re-exported in this branch with the peat table and the stream geometry) and on the calibrated country set.

### 1. Ybbs packages (game loop)

`UPSTREAM_DEV_KEEP_OFFICE=1 cargo test --release -p upstream-godot measure_land_levers -- --include-ignored --nocapture`
(`actions/land_levers_tests.rs`): 48 seasons from 1950 with the package weather, measured from season 9 (40 seasons, 10
years). Scenarios: no lever; buffer strips ordered on every unit with field banks (working from the third season); no
field drains (the drained share held at 0, the end state of a drainage ban after decades); every drained peat soil
rewetted by wetland orders. Nitrate-N and phosphorus are season means at the outlet; sediment the load leaving the outlet;
peak the mean annual maximum of the daily outlet flow; water temperature the warmest end-of-season temperature of the
farmland reaches (end of August); ecology the share of reaches in good or high status at the end; peat the emissions of
the drained and rewetted peat.

| Package | Scenario | Nitrate-N mg/L | P mg/L | Sediment t/yr | Peak m3/s | Water temp. C | Good or high | Peat t CO2e/yr |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Ybbs at Opponitz | no lever | 0.616 | 0.0243 | 173,957 | 124.4 | 13.78 | 100 % | 2,121 |
| | buffer strips | 0.596 (-3.2 %) | 0.0196 (-19 %) | 173,952 | 124.4 | 13.72 | 100 % | 2,121 |
| | no field drains | 0.614 (-0.3 %) | 0.0243 | 173,957 | 124.4 | 13.78 | 100 % | 2,121 |
| | peat rewetted | 0.613 (-0.5 %) | 0.0243 | 173,497 | 124.5 | 13.71 | 100 % | 775 (-63 %) |
| Ybbs at Greimpersdorf | no lever | 1.263 | 0.0898 | 502,661 | 189.9 | 14.74 | 81.6 % | 2,859 |
| | buffer strips | 1.202 (-4.8 %) | 0.0706 (-21 %) | 501,672 (-0.2 %) | 189.9 | 14.42 (-0.32 K) | 81.6 % | 2,859 |
| | no field drains | 1.254 (-0.7 %) | 0.0898 | 502,790 | 189.9 | 14.74 | 81.6 % | 2,859 |
| | peat rewetted | 1.259 (-0.3 %) | 0.0897 | 502,513 | 190.2 (+0.2 %) | 14.74 | 81.6 % | 1,018 (-64 %) |

- **Strips** act on the surface delivery of the fields: phosphorus falls by a fifth, nitrate by 3 to 5 % (most of the
  nitrate comes through the groundwater, which strips do not touch). The sediment of these rivers comes from the channels
  (`sediment.md`), so strips change it by 0.2 %; the hillslope delivery of the farmland units falls by the 89 % of the curve.
  The ecological status does not change in ten years: the riparian zone decides between high and good only, and the
  reaches that miss good are limited by other elements (flow regime, continuity, temperature of the fish region).
- **Drains** at the national 7.5 % of the farmland change nitrate by less than 1 % and the peaks not at all at the daily
  step; their effect is local (a unit with many drained fields) and would need a drainage map.
- **Peat rewetting** lowers the emissions of the drained peat by about two thirds (nutrient-rich peat keeps emitting
  methane after rewetting, IPCC) and its nitrate by 26 kg N per ha; the Ybbs packages hold little drained peat under
  farmland (about 72 ha at Opponitz and about 95 ha at Greimpersdorf after the farmland rule).

### 2. Country (country run)

`country run` on the calibrated set with the sediment layer (`docs/validation/` entry 2026-11-25-02) and the lever options
`--levers regions/common/land_levers.toml --drained-share D --buffer-share S` on every unit; 1993-2023 peaks, 2008-2023
sediment. The country runs have no quality chain, so nitrate and ecology are not measured here.

| Scenario | Main outlet mean annual peak m3/s | Sum of the gauges' mean annual peaks m3/s | Hillslope sediment to the reaches Mt/yr | Sediment leaving the domain Mt/yr | Gauges within x2 |
|---|---:|---:|---:|---:|---:|
| 7.5 % of the farmland drained (baseline) | 6233.9 | 78,081 | 1.43 | 15.63 | 21 |
| no field drains | 6221.0 (-0.2 %) | 77,962 (-0.15 %) | 1.43 | 15.60 | 22 |
| drained, strips on every field bank | 6233.9 | 78,081 | 0.71 (-50 %) | 15.04 (-3.8 %) | 22 |

Discharge KGE median 0.662 / 0.609 in all three runs.

### 3. Sediment open points (not done)

Limestone against dolomite: no open map separates them (the GeoSphere 1:500,000 map has one class "carbonatic rock").
Run-of-river chains: no impoundment volumes and no published trap function for residence times of hours. Both stay open in
`sediment.md`.
