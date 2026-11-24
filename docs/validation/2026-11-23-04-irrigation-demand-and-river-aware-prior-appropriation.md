# 2026-11-23: irrigation demand and river-aware prior appropriation

### Irrigation demand, Marchfeld magnitude check

Setup: one irrigation district. Forcing: SPARTACUS v2 daily precipitation and temperature at
48.33 N, 16.72 E (`pipeline/spartacus_point.py`, 1961-2023, used 1991-2020), Hargreaves ET0.
Areas: INVEKOS Schlaege 2024 (collection 2024_2), bounding box 48.2-48.4 N, 16.4-17.0 E, 35,805
parcels, 60,031 ha, class areas by `pipeline/invekos_class_areas.py`; 49,307 ha fall in classes
of `regions/austria/irrigation.toml`. Crop model: FAO-56 dual coefficient, loam, sprinkler 75 %,
`upstream-cli irrigation point ... --from 1991 --to 2020`. The class shares were set so that about
18,000 ha are irrigated (17,072 ha result), against about 20,000 ha reported; the depth per
hectare is not tuned except through the season cap below.

| Case | Mean annual gross irrigation | Per irrigated ha (gross) | Highest / lowest year |
|---|---|---|---|
| Agronomic requirement (no cap), refill at RAW | 69.7 Mm3 | 408 mm (net about 300 mm) | 91.8 / 47.5 Mm3 |
| With `season_limit_mm = 100` (shipped) | 22.6 Mm3 | 132 mm (net 100 mm) | 22.7 / 19.2 Mm3 |
| Reported | about 25 Mm3 (Deissenberger 2021, 20,000 ha); 26 Mm3 (Neudorfer 2018, 1992-2005, 65,000 ha at 40 mm); Austria 69 Mm3/year (BMLRT 2021b) | about 125 mm gross on irrigated land; 100-120 mm per irrigated field, 200 mm in dry years for field vegetables | 15 to 69 mm over the area (Neudorfer 2018) |

Findings.
- The unconstrained crop model asks for about three times the reported use: farmers irrigate
  below the agronomic requirement (deficit irrigation, pump and quota limits). The cap of 100 mm
  net per season is taken from the reported 100-120 mm and gives 22.6 Mm3, 10 % below the
  reported 25 Mm3. It is a practice parameter, not a validated model result; open issue 8 in
  `docs/modules/water-use.md`.
- With the cap the use is nearly constant between years (19.2 to 22.7 Mm3) because the cap
  binds almost every year; the reported range is 15 to 69 mm over the area, a factor 4.6. Only the
  uncapped run follows the weather (factor 1.9), and still less than the data. A behavioural rule
  is needed for realistic year-to-year variation.
- Yield response: rainfed relative yields in the model are low (winter wheat 0.78, maize 0.63,
  potatoes 0.50) and irrigated at the cap 0.57 to 0.93 (field vegetables 0.58). Hargreaves ET0
  (probably high for the Marchfeld), one loam soil and a 130 mm/m available-water capacity favour
  stress; the yield loss is not validated against Austrian yield statistics and should be read as
  a relative indicator.
- Supplying 50 % of the demand changes nothing with the cap in place (the cap binds first).
- Outputs: `data/processed/marchfeld/irrigation/` (`irrigation-daily.csv`, `irrigation-seasons.csv`,
  summaries).

### Irrigation on the Ybbs units

`upstream-cli irrigation units` on `ybbs-greimpersdorf` (38 units of 5 km, forcing package with
Penman-Monteith ET0, 1991-2020), INVEKOS Schlaege 2024_2 for the bounding box (104,882 parcels,
rasterised on the 25 m grid by `rasterize_crops.py`: 141 classes, 68.9 % of cells without parcel,
mostly forest). 30,984 ha fall in classes of the table (22,200 ha grassland, 4,250 ha maize, 3,560 ha
winter cereals, 590 ha soybeans); 104 raster classes have no table entry.

| Quantity | Value |
|---|---|
| Irrigated area (national `default_unit_scale` 0.07) | 172 ha |
| Mean annual gross irrigation | 0.155 Mm3 (90 mm per irrigated ha), 0.023 to 0.230 Mm3 between years |
| Rainfed relative yield: grassland / winter wheat / maize / soybean | 0.95 / 0.96 / 0.91 / 0.90 |

Findings.
- Irrigation is negligible, as expected for the humid pre-Alps; the demand varies by a factor of 10
  between years (the 100 mm cap rarely binds here, unlike the Marchfeld), so this catchment shows
  the weather sensitivity that the Marchfeld run hides.
- Rainfed yields are plausible here (0.90-0.96), unlike the Marchfeld values: the stress there
  comes from the dry climate, not from a systematic bias of the model alone. Still not validated
  against yield statistics.
- Outputs: `data/processed/ybbs-greimpersdorf/irrigation/` (`irrigation-daily.csv`,
  `irrigation-units.csv`, `irrigation-seasons.csv`, `summary.txt`).

### River-aware prior appropriation demo (Ybbs at Greimpersdorf)

`upstream-cli irrigation call-demo data/processed/ybbs-greimpersdorf/units-200 .../units-200/forcing
.../discharge.csv 47.9 --params .../units-200/params-basin-karst.txt --out .../irrigation/call-demo.csv`.
Basin of 38 units without groundwater coupling (the land parameters and velocity of the calibrated
karst run, lower-zone mode: a stylised model, not the calibrated one). Senior right (rank 1850)
at the outlet unit 2, junior right (1950) at unit 30 upstream; demands are 90 % of the flow
available above the environmental minimum (2 % of the previous year's mean flow) at the 25th
percentile of the baseline flows of the dry window. Drought: precipitation times 0.4 from
2003-04-01 for 120 days (after two years of warm-up).

| Law | Senior delivered | Junior delivered | Call days | Days below env. minimum caused by withdrawals | Lowest flow at senior intake |
|---|---|---|---|---|---|
| Proportional sharing | 81 % | 85 % | 0 | 17 | 0.000 m3/s |
| Seniority, independent stocks (before) | 81 % | 85 % | 0 | 17 | 0.000 m3/s |
| Seniority, river-aware (call) | 98 % | 83 % | 27 | 28 | 0.709 m3/s |

Findings.
- With independent stocks each user sees its own reach's flow, so the senior downstream right is
  not protected: the river runs dry at its intake (0 m3/s) and it receives 81 %. River-aware, the
  junior upstream user is curtailed on 27 days (called by the senior at the outlet reach) and the
  senior receives 98 %. Taken together the river-aware run delivers more (about 165,000 against 146,000 m3/day on average):
  in the independent run a source sees yesterday's outflow, which is already reduced by its own
  diversion, so it under-uses the river and oscillates; the natural-flow reconstruction removes that.
- Proportional and independent seniority coincide here because no single reach is short when
  looked at alone.
- The environmental minimum is breached on 28 days in the river-aware run (17 in the independent
  run, which has other days at zero flow): the allocation of a day uses the previous day's natural
  flow, and on the falling limb of the drought hydrograph the flow is lower than assumed. Counted
  are days on which the flow at the senior intake fell below the minimum or below the baseline flow.
  A forecast or a safety margin on the slack would remove it (open issue 1).
- Conservation: the basin water balance closes with and without the sweep
  (`basin::tests::river_aware_seniority_conserves_water_and_reduces_undelivered_water`).
