# 2026-11-23: water-quality chain (Ybbs at Opponitz and Greimpersdorf)

`upstream-cli quality` (docs/modules/quality.md section 11) on the calibrated 5 km networks
(23 and 38 units), 2000-2023 scored after a three-year spin-up, hydrology parameters
`params-basin-karst.txt` unchanged. Inputs: HydroWASTE plants (4 inside the Opponitz network, 7
inside Greimpersdorf), WorldCover land use (Opponitz: 85 % forest, 14 % grassland, 0.1 % cropland;
Greimpersdorf 83 % and 16 %, 0.1 %), Eurostat national nutrient balance, deposition 12 kg N/ha/yr,
road salt from a built-up-area proxy (the OSM table could not be built: the disk was full), all
coefficients estimated (`regions/*/quality.toml`).

**River temperature** against the eHYD monthly means (`WT-Monatsmittel`), months with at least
25 simulated days. Two parameters were fitted on the Opponitz-catchment gauges (seasonal damping
of the local inflow temperature 0.35 and equilibrium-temperature offset 3 K, scanned over 0 to 5);
Ybbsitz and Greimpersdorf were not used for the fit.

| Gauge (river) | Months | Obs mean C | Sim mean C | Bias K | Monthly RMSE K | r |
|---|---|---|---|---|---|---|
| Lunz am See (Ois), fitted | 280 | 7.43 | 7.78 | 0.35 | 0.96 | 0.967 |
| Opponitz (Ybbs), fitted | 277 | 8.53 | 8.33 | -0.20 | 0.95 | 0.979 |
| Ybbsitz (Kleine Ybbs), independent | 212 | 8.90 | 9.17 | 0.27 | 1.20 | 0.962 |
| Greimpersdorf (Ybbs), independent | 288 | 10.36 | 9.12 | -1.24 | 2.49 | 0.976 |

Without the damping (local inflow at a constant temperature) the seasonal amplitude was too small
(Opponitz January 6.0 C against 3.5 C observed, July 10.7 against 13.9 C; monthly RMSE 2.2 K). The
lowland gauge Greimpersdorf is 1.2 K too cold: its reach and the lowland heating are not
represented (a single mixed box per 5 km unit, no shading or urban inflow). Karst spring
temperature: the local inflow of the unit holding the springs is 8.0 and 8.3 C against 7.1 and 7.4 C
observed at Reithbachquelle and Steinbachquelle (recharge area higher than the unit mean).

**Nitrate and other constituents.** No open station time series was found (EEA Waterbase
discodata returned gateway errors on 2026-11-23; the Austrian GZUEV chemistry is published in
reports). Comparison with published values:

| Quantity | Simulated | Published | Note |
|---|---|---|---|
| Greimpersdorf outlet, total N, mean 2015-2019 | 3.2 mg NO3/L (0.73 mg N/L) | Ybbs at Amstetten 8.28 mg NO3/L (winter 9.02, max 21.7), BML Nitratbericht 2024 | station 20 km below the outlet, in the intensively farmed Mostviertel, where WorldCover shows more cropland than in the catchment above; factor 2.6 low, as expected for the upstream point |
| Opponitz outlet, mean 2000-2023 | 1.8 mg NO3/L | no station value retrieved | Alpine karst rivers typically 1 to 3 mg/L (magnitude only) |
| Karst store nitrate, area weighted | 1.0 to 1.4 mg NO3/L | southern Flysch zone groundwater body 0.8 mg/L; karst springs typically 1 to 4 mg/L | magnitude |
| Aquifer cells (Greimpersdorf, area weighted over non-karst area) | 6.6 mg NO3/L | Ybbstal / Ybbser Scheibe 26.9 mg/L (valley fill below the catchment) | magnitude, lower than a lowland aquifer as there is almost no cropland |
| Dissolved solids at the outlet | 194 mg/L (Opponitz) | spring conductivity 292 uS/cm times 0.65 = 190 mg/L | recharge TDS is derived from the same springs, so this is not independent; road salt adds 130 to 230 t per year |
| Domestic load share of N at the outlet (Opponitz) | 7 % (14 to 19 t N/yr of 250), groundwater (leaching) 83 %, surface delivery 10 % | none | assumption-dependent |

Annual budget, Opponitz network 2015: domestic N 15.4 t, domestic P 1.7 t, diffuse surface N 23 t,
groundwater N 182 t (deposition leaching dominates, 12 kg N/ha/yr), outlet N 216 t, outlet P 3.8 t.
Faecal coliforms at the outlet 72 (Opponitz) and 400 (Greimpersdorf) per 100 mL on average, TP 9.5 and
17 ug/L (no observations compared).

**Drinking-water chain** (Greimpersdorf, demand year 2023, 38 nodes, last season 2023 SON): 6119
cases, treatment cost 13.5 thousand USD, worst tap nitrate 31.8 mg NO3/L (below 50), no day failing
the microbial guideline after UV or chlorination of spring and river water; Opponitz: 630 cases,
worst nitrate 4.6 mg/L. These are model outputs without a reference (the baseline incidence is a
placeholder), shown to demonstrate the chain.

Tests: conservation (lake budgets for BOD, FC, TDS, N, P; groundwater N budget closing leaching,
river mass, denitrification and storage change; TDS through the basin with a lake), analytical
(lake retention equals 1 / (1 + 1/sqrt(tau)) of Vollenweider; conservative lake steady state;
spun-up store in steady state), behaviour (road salt only below the threshold, treatment level
lowers loads, bypass raises FC, nitrate delay of 2 years then fall after 80, heavy rain degrades
spring water and raises cases, high nitrate fails the guideline, mixing by allocation share).
