# 2026-11-24: country package layers (land cover, lakes, quality, irrigation, supply) against observations

The landscape layers of `docs/modules/country.md` section 6 on the country package (909 units). The quality, water
body and supply numbers come from the game itself, a passive campaign from 1950 (`real_campaign_quality_validation`,
`real_campaign_supply_of_the_largest_units`, `real_campaign_budget_of_a_passive_player` in
`sim/upstream-godot/src/actions/tests.rs`), sampled at the end of every season.

**Land cover** (step `landcover`, area-weighted over the domain): forest 45.5 % in 1950 and 50.8 % in 2018 (conifer
33.8 to 36.8, broadleaf 11.7 to 14.0), grass 30.8 to 26.5 %, crop 17.2 to 15.5 %, built 0.6 to 3.0 %. Austria's forest
share in the national forest inventory is about 48 % (not re-read here); the domain holds Bavarian farmland and the
Alpine foreland.

**Lakes** (step `waterbodies`): 78 lakes and 29 reservoirs kept (8.2 and 1.26 km3). HydroLAKES with GLOBathy against
the lake data of the Land Oberoesterreich (Basisdaten der groessten Seen von Oberoesterreich, read 2026-11-24): Attersee
1,655 against 3,943 Mm3 (-58 %), Wolfgangsee 346 against 619 (-44 %), Irrsee 16 against 53 (-70 %), Traunsee 1,928
against 2,302 (-16 %), Mondsee 461 against 510 (-10 %), Hallstaetter See 263 against 557 (-53 %); greatest depths 30
to 49 m against 32 to 191 m. The five lakes outside the Traun donor take the published volume, area and depth
(`regions/austria/reservoirs.csv`); the Hallstaetter See keeps the GLOBathy volume its donor was calibrated with.
The largest reservoirs (Koelnbrein 205, Gepatsch 140, Schlegeis 129, Zillergruendl 90, Mooserboden 87 Mm3) come from
GDW as before.

**Reservoir filling** (stored over full volume of all placed reservoirs, 1990-2019, end of season): winter 42 %, spring
49 %, summer 67 %, autumn 61 %. The rule curves fill the Alpine storage reservoirs over the melt season and draw them
down in winter, the pattern of Austrian storage hydropower; the spring value is high because it is the end of May,
after the start of the melt (the minimum of the hydropower storages is in April).

**River nitrate** (96 stations of table 1 of the Austrian Nitrate Directive report 2024, mean 2015-2019, placed on the
units with the GZUEV station list, `pipeline/quality_obs_nitrate_at.py`; simulated: mean of the 20 season-end values
2015-2019, nitrogen times 4.43): median observed 6.4, simulated 4.3 mg NO3/L, Spearman rank correlation 0.40, median of
the station ratios 1.37 (quartiles 0.59 and 2.30), 47 % of the stations within a factor of 2. Of the 79 stations whose
snapped upstream area is at least 50 km2: Spearman 0.47, 52 % within a factor of 2. The misfit is the dry east: the
Thaya, Zaya, Pulkau, Wulka and Leitha stations get 80 to 460 mg/L against 10 to 19 observed, where the hydrology has too
little runoff (the poorest KGE of the country validation; no donor for the Pannonian lowland) and the loads are diluted
in too little water; the Thaya above Hohenau also leaves the model at the cut. Without those rivers (57 stations) the
median ratio is 1.22.

**River temperature** (300 eHYD gauges with monthly water temperature, 2000-2019; season-end value against the observed
mean of its month, 15,649 station-seasons): mean simulated 7.6, observed 8.8 degrees C, r 0.86, RMSE 2.95 K.

**Public supply** (2001-2010, domain): before the supply changes only a third of the public demand was delivered
(household 164 of 485, industry 57 of 170 Mm3 per year; Vienna's units 0.09 to 0.25 of their demand), because the
intakes stayed at their 1951 size while the connection rate rose from 35 to 93 %. With the municipal works following the
demand and the two Vienna spring water mains: household 482 of 485, industry 169 of 170 Mm3 per year, Vienna 0.96 to
0.97. Austria's public supply in the statistics is 0.6 to 0.7 bn m3 per year; the domain's public withdrawal of 2011 is
0.74 bn m3 per year, of which about 1.5 million people abroad, so about 0.63 bn m3 for Austria.

**Irrigation** (step `irrigation`: INVEKOS 2024 parcels of the whole country, 2,956,449 parcels in 222 crop uses,
FAO-56 run of the units 1991-2020 with the region table): 18,536 ha irrigated, 19.5 Mm3 per year gross, 105 mm on the
irrigated area. The statistics give 69 Mm3 per year for Austria (BMLRT 2021b, `regions/austria/irrigation.toml`) and
about 20,000 ha irrigated per year in the Marchfeld alone (AREAL): the national scale 0.07 of `default_unit_scale`
spreads the irrigation evenly over all farmland, so the model has a quarter to a third of the national volume.
Open: an irrigable-area table per unit (irrigation districts) instead of the national scale. In the game the farm
wells (10 mm per day over the irrigated area) deliver 22 Mm3 per year in 1950-1951.

**Budget of a passive player** (1950-2020, `UPSTREAM_DEV_KEEP_OFFICE=1`):

| Package | Debt (+) or reserve (-) end of 2020 | Tariff revenue 2020 | Drought response | Grants 2020 |
|---|---|---|---|---|
| main's country package (old supply, no quality layer) | +15.1 bn EUR | 57 MEUR | 100 to 130 MEUR per year | 17 MEUR |
| new supply, no quality layer | -2.1 bn EUR | 181 MEUR | 2 to 23 MEUR per year | 17 MEUR |
| new supply with all layers (this package) | +6.1 bn EUR | 183 MEUR | 0 to 16 MEUR per year | 81 MEUR |

With the quality layer the sewer share of the region's series applies (`CostDrivers::sewer_connected`, 0 without the
layer), so the fund pays the sewer connection grants of the national build-out (65 to 80 MEUR per year more from the
1990s, 1.04 bn EUR outstanding in 2020); the floods of 1965 (512 MEUR repairs), 1975 and 2002 (597 MEUR) are the
largest single costs. The supply changes remove the drought emergency supply and raise the tariff revenue threefold.

**Speed**: a campaign turn of the country package 151 ms before the layers, 1,255 ms with them before tuning (plus
about 1 s from the irrigation fields), about 300 ms after (sparse supply volumes, row-wise mixing, empty tiles skipped,
irrigation efficiency cached, rainfed fields not stepped in the game; `real_campaign_season_time`, 8 seasons; 340 ms
measured at a load average of 25).
