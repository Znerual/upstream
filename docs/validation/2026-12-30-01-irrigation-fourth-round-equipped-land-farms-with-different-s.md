# 2026-12-30: Irrigation, fourth round: equipped land, farms with different starts, small supplies and reduced groundwater; the swing of the Marchfeld, the Seewinkel closures and the shortage on house wells miss their tests

Branch `game/irrigation-supply-4`. Diagnosis, record, criteria fixed before any change, repairs and the full table are in
`docs/research/irrigation-record.md`, sections 13 to 16.

**What changed.** The table of the districts holds the land with irrigation equipment; the farms on every soil start at two
states of the soil, the lower end being the one fitted number (irrigated areas of 2013 and 2016); the soil water of the
irrigated fields carries over the winter; the pumping of the Seewinkel follows the permitted land of the sub-regions; people
with house wells and springs draw on a store of their own (reserve fitted on the survey of Upper Austria in 2018); the
reduced part of the groundwater of the Seewinkel is separate. Old saves keep their rules.

**Criteria that pass** (of 42): the volumes (1 to 5, 10, 11), the areas and their order (24 to 27, 29, 36), groundwater
levels (8, 17, 18), delivery (6, 7, 15), 13, 14, 21, 22, 31, 34, 40, play time (23, +4.7 % against at most +5 %, single
pairs +3.6 to +5.4 %, load 10 to 13) and memory on the 5 km map (42, 5.8 million kB against at most 6 GB).

**Criteria that are missed.**

| No. | What | Bound | Result |
|---|---|---|---:|
| 12 | Marchfeld, largest over smallest year | 3.1 to 6.9 | 2.33 |
| 16 | People of Lower Austria short of water, summer 2015 | 1 to 9 % | 0.02 % |
| 19, 20 | Seewinkel restricted, September 2022; 2018 to 2020 | 11 to 44 %; at most 5 % | 59 %; 15 % in 2020 |
| 28 | Depth on the irrigated area, 2022 | 53 to 120 mm | 125 mm |
| 30, 32 | Seewinkel closed, end of 2022; other sub-regions | 15 to 58 %; at most 4 of 12 | 67 %; 10 of 12 |
| 33, 41 | Nitrate of the Seewinkel, mg/l | 22 to 50; 24 to 54 and 25 to 56 | 64; 65 and 64 |
| 35 | Short in dry over wet summers | at least 1.5 | 1.2 |
| 37 | Marchfeld per hectare with equipment, largest year | 2003, 2015 or 2017 | 2012 |
| 38 | People on small supplies of Lower Austria short in 2015 | 2.1 to 8.6 % of the state | 0.04 % |
| 39 | Upper Austria, largest year | 2003 (rank correlation passes, 0.74) | 2016 |

**Effects**, seeds 1 to 3 to 2100, against main 4aa0f96c (before the merge of the cooling water and heat rules of main
8cb698ff; the references were not measured again after that merge). Points on Austria to 2000, 2050 and 2100: without any
decision 48.9, 51.3, 50.3 become 48.3, 51.1, 50.2; with the reference script 52.1, 56.5, 57.8 become 51.5, 56.2, 57.5. The
Ybbs does not move. GDP of Austria summed to 2100 -0.003 to -0.015 %. Household water not delivered rises from 0 to 0.026 to 0.028 % of the
demand. All scripted scenario runs win and all runs without a decision lose, targets unchanged. On the 5 km map (one run
without decisions) 49.9 points against 50.2.

**Open.** The limit levels of the Seewinkel: Land Burgenland's feasibility study of December 2021 publishes values for the 18
sub-regions (record, section 13); whether they may be used is the owner's decision, and no value was changed. The two records
of the small supplies cannot both be met by one number.
