# 2026-11-24: Hydropower: national generation 1950-2023 against E-Control

Roadmap item 15, branch `sim/hydropower-energy`; model in `docs/modules/hydropower.md`.

### Setup

- Hydrology: the country model on the 1,216-unit domain as in `data/processed/austria` of this branch (an overlay of the
  `pipeline/foreign-population` data: four donors, no parameter zones), `upstream-cli country run` 1950-2023 with the
  spin-up of the game. This data set is not the calibrated one of `docs/modules/country.md` (twelve donors and the
  zones, median KGE 0.65 / 0.62): here the median KGE is 0.34 (1963-1992) and 0.33 (1993-2023), the Austrian Danube
  carries 24 to 36 % too much water (beta 1.24 at Kienstock, 1.36 at Aschach), the Inn 0.94 to 0.98 (1.51 at Schaerding),
  the Enns 0.93, the Drau 1.08, the Mur 1.11 to 1.21. Run-of-river plants saturate at their design flow, so a volume
  bias moves their output by less than its own size.
- Plants: 169 plants of 1 MW and more of the JRC Hydro-power plants database (CC BY 4.0), years from WRI GPPD v1.3.0
  and OPSD (CC BY 4.0), the national fact table `regions/austria/hydropower.csv` (95 large plants: kind, diversion, year,
  head, capacity, border share, one operator page per row), snapped by `upstream-cli hydropower` (run-of-river plants
  with a head on the cell whose upstream area carries their design flow), 12.7 GW in 2023 counted with the Austrian
  share of the border plants. 13 plants (about 0.75 GW, the largest Oschenik 81 MW and Wurten 66 MW of the Fragant
  group) have no year in any source and run from 1950.
- Small hydropower (plants not listed one by one): `[small_hydro]` of `regions/austria/hydropower_defaults.toml`, 6.5 TWh in
  2024 (from about 7 TWh of Kleinwasserkraft Oesterreich, search summary), 5.0 and 2.5 TWh in 1990 and 1950 (estimates, no
  series found), times the simulated capacity factor of the listed run-of-river plants below 30 MW against its seasonal
  mean.
- No residual-flow law and no peaking limit (about 70 % of the Austrian plants have no residual-flow prescription,
  RestStrom final report, BMLUK 2026).
- Observation: E-Control Betriebsstatistik, Gesamte Versorgung (`BStGes-JR1_Bilanz.xlsx`, Datenstand July 2024; no
  licence stated, used offline only, `pipeline/econtrol_national.py`): gross hydro generation less the generation from
  pumping, estimated as `0.87 x 0.90 x pumping consumption` (the pumped-storage efficiencies of the defaults).

The years are calendar years of four whole meteorological seasons (December counts to the next year); the first
winter (from 2 January 1950) is cut and left out. The run also writes `plants_resolved.csv`, the plant table with the
design values of the run, which the country game package takes.

Commands: `build_country.py regions/austria/country.toml --steps hydropower`, then `upstream-cli country run ...
--hydropower data/processed/austria/hydropower/plants.csv --hydropower-defaults regions/common/hydropower.toml,regions/
austria/hydropower_defaults.toml --hydropower-observed data/processed/energy/econtrol_national.csv --hydropower-out
data/processed/austria/hydropower/validation` (tables `annual.csv`, `seasonal.csv`, `plants.csv`, `comparison.csv`).
About 90 s per run.

### National generation

| Period | Observed natural, GWh/yr | Simulated, GWh/yr | Bias | RMSE, GWh | r of the year-to-year changes |
|---|---|---|---|---|---|
| 1951-1969 | 11,248 | 12,506 | +11.2 % | 1,641 | 0.82 |
| 1970-1989 | 26,546 | 27,346 | +3.0 % | 1,324 | 0.91 |
| 1990-2009 | 36,853 | 35,987 | -2.4 % | 1,219 | 0.87 |
| 2010-2023 | 38,748 | 37,858 | -2.3 % | 1,630 | 0.90 |
| 1951-2023 | 27,728 | 27,867 | +0.5 % | 1,449 | 0.87 |

Single years (GWh; simulated = listed run of river + storage + pumped storage natural inflow + small hydropower):

| Year | Observed | Simulated | Ratio | Listed capacity, MW |
|---|---|---|---|---|
| 1960 | 11,297 | 12,891 | 1.14 | 3,994 |
| 1970 | 20,681 | 22,051 | 1.07 | 6,432 |
| 1980 | 28,682 | 29,801 | 1.04 | 8,546 |
| 1990 | 31,376 | 32,112 | 1.02 | 10,708 |
| 2000 | 41,903 | 41,752 | 1.00 | 11,054 |
| 2005 | 37,009 | 34,746 | 0.94 | 11,071 |
| 2010 | 37,992 | 36,281 | 0.95 | 11,736 |
| 2020 | 41,643 | 41,544 | 1.00 | 12,593 |
| 2023 | 40,198 | 38,471 | 0.96 | 12,690 |

The growth from 5 to 40 TWh follows from the commissioning years; the wet and dry years follow from the simulated flow
(r = 0.87 of the year-to-year changes, which removes the growth of the fleet; 2000 and 2020 wet, 2003, 2005 and 2022
dry). The 1950s run 7 to 16 % high (1950 itself is left out: the record starts on 2 January, so its first winter is cut): the plants without a year and the estimated small-hydropower path both count from
1950, and several 1950s plants ran below their later capacity.

Split 1990-2023 (mean GWh/yr): listed run of river 23,360 against 21,544 observed run-of-river generation (all sizes),
listed storage and pumped storage (natural inflow) 6,920 against 7,365 observed storage generation less the pumping
share; small hydropower 5,985 (the observation splits it among both classes).

### Plants

Run-of-river plants against the mean annual generation (Regelarbeitsvermoegen) of the operator pages: Altenwoerth 1.03,
Greifenstein 0.96, Aschach 1.13, Ybbs-Persenbeug 1.06, Wallsee-Mitterkirchen 0.99, Melk 0.92, Ottensheim-Wilhering 0.97,
Freudenau 0.93, Abwinden-Asten 0.99 (simulated mean over the operating years over the reported value). Storage plants
take their inflow from published full-load hours (1,800 h a year), so their level is set by that number and only
their variability by the simulation: Kaunertal 1.06, Gerlos 1.12, Mayrhofen 0.89, Kaprun Hauptstufe 0.85 (0.38 before
the inflow of a store was freed from the area at its powerhouse), Silz 1.72 (the reported value covers only part of the
group); Kopswerk I and Vermuntwerk 0.56 and 0.50, because the outflow of their headwater unit is smaller than the
inflow the full-load hours ask for (their water comes from the Silvretta reservoirs through other units); Hieflau,
Schwarzach and Soelk 0.30 to 0.52 are diversion plants with daily storage on larger rivers, which the JRC lists as
"storage" and which run 3,000 to 6,000 hours a year. Pumped-storage
plants are not comparable plant by plant: the operator figures include the generation from pumping, the model counts
their natural inflow only (600 full-load hours).

### Levers

| Run | Total 1950-2023, GWh/yr | Change |
|---|---|---|
| No law (above) | 27,582 | |
| Residual flow half the mean annual low flow (MJNQ_T) | 27,354 | -0.8 % |
| Residual flow MJNQ_T plus 20 % of the flow above it | 25,967 | -5.9 % |
| Peaking limit 1:3 below storage plants | 27,583 | 0.0 % |

The strict residual flow costs 5.9 % of the hydropower generation (the listed plants 7.4 %; the small-hydropower
aggregate is not reduced in this run), in the range of the RestStrom scenarios (-5.0 % for 20 % of the monthly mean
flow with a floor, -5.9 % for the full MJNQ_T everywhere) and above the NGP 2021 estimate of about 3 %. The peaking
limit keeps the energy (the same volume runs at other hours) and cuts the share of storage-plant days with a
peak-to-base ratio above 1:3 from 97 % to 10 %; its cost is the value of the peak hours, which the energy system of the
game prices.

### Open points

- Rerun on the calibrated country hydrology (twelve donors and zones) when it is merged; the Danube bias of this data set
  is the largest single error of the run-of-river plants.
- Commissioning years for the 13 plants without one; capacity growth of older plants (refits) is not represented.
- The small-hydropower path before 2024 is an estimate.
