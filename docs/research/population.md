# Population and water-demand inputs (Austria)

Status: pipeline and `upstream-cli demand` implemented; checked on the Ybbs catchments (Opponitz,
Greimpersdorf). Licences were read on the provider pages on 2026-11-23.

## Sources and licences

| Source | Use | Licence | Status |
|---|---|---|---|
| GHSL GHS-POP R2023A, 100 m Mollweide (ESRI:54009), epochs 1975-2030 (JRC, European Commission), `jeodpp.jrc.ec.europa.eu/ftp/jrc-opendata/GHSL/GHS_POP_GLOBE_R2023A/` | spatial pattern of the population per epoch 1975-2020 (2025 and 2030 are projections and not downloaded) | CC BY 4.0, stated in the `copyright.txt` beside the data (Commission Decision 2011/833/EU reuse policy); credit and indicate changes. Citation: Schiavina, Freire, Carioli, MacManus (2023), doi:10.2905/2FF68A52-5B5B-4A22-8F40-C41DA8332CFE | verified |
| Statistik Austria open data `OGD_f0743_VZ_HIS_GEM_3`: municipal population from the censuses since 1869, current municipality borders | municipal totals 1951, 1961, 1971, 1981, 1991, 2001 | CC BY 4.0 (metadata page `data.statistik.gv.at/web/meta.jsp?dataset=OGD_f0743_VZ_HIS_GEM_3`) | verified |
| Statistik Austria open data `OGD_bevstandjbab2002_BevStand_<year>`: population by municipality, sex and age, 2002 onwards (1 January stock; 2023 total 9,104,772) | municipal totals 2002-2025 (summed over sex and age) | CC BY 4.0 (metadata page of the 2023 dataset) | verified |
| Statistik Austria municipality boundaries (WFS `GEODATA:STATISTIK_AUSTRIA_GEM_20260101`, MGI Lambert) | municipality raster, zone totals | CC BY 4.0 (`OGDEXT_REG_SRV_1` metadata) | verified |
| Statistik Austria regional statistical grid `OGDEXT_RASTER_1` (250 m to 100 km) | not used: the GeoPackage holds cell geometry and codes only, no population values | CC BY 4.0 | verified; no counts |
| Eurostat Census grid 2021 (1 km, from the national censuses), `gisco-services.ec.europa.eu/census/2021/` | not used (590 MB for all of Europe; GHS-POP is finer); possible check of the 2021 pattern | Eurostat free reuse; terms not read | not verified |

Statistik Austria publishes recent grid population counts only through STATcube (account and
API key), not as an open download, so the "recent detail" role of the 250 m grid is taken by
the register-based municipal totals (annual, 2002 onwards) applied to the GHS-POP pattern of
2020.

## Method

Pipeline (`pipeline/population_download.py`, `pipeline/export_population.py`, step `population`
of `pipeline/build_region.py`; Python only downloads and converts): per catchment the folder
`data/processed/<catchment>/population/` receives

- `ghsl-<epoch>.bin`: float32 persons per terrain cell (25 m). The 100 m source value is divided
  by 16 (the cells are equal-area) and sampled by cell centre, so block sums equal the source value.
- `zones.bin`, `zones.csv`: municipality code of every terrain cell, names, cells, whole area.
- `zone_epoch_totals.csv`: whole-municipality GHS-POP sum per epoch (also outside the terrain grid).
- `zone_population.csv`: municipal population at census dates (decimal year) and on 1 January from 2002.
- `population.json`: grid and epoch header.

Rust (`sim/upstream-sim/src/population.rs`, no region names): linear blend of the two epoch
grids around the time `t`, nearest epoch outside 1975-2020; the zone total of that blend is the
same blend of the epoch totals; every zone is scaled by observed population over blended total
(observed population by linear interpolation in time, constant before the first observation).
Zone sums equal the observed population exactly for municipalities inside the grid; the spatial
pattern follows GHS-POP. `unit_sum` adds cells per unit. Tests: interpolation exact at nodes,
blend exact at epochs, zone totals preserved, pattern kept, scenario extension.

Years before 1975 use the 1975 pattern, so growth of settlements inside a municipality before
1975 is not represented; only the municipal totals change. Census dates are not 1 January
(1951-06-01 and so on) and are kept as decimal years; the CLI evaluates the population at
mid-year by default (`--time` overrides).

Future: for times after the last observation, `--scenario FILE` (CSV `year,index`) scales the last
observed municipal population by `index(t)/index(t_last)`; without it the last value is held.
Nothing in the code forecasts.

## Results (Ybbs, persons in the unit network, mid-year)

| Catchment | 1951 | 1971 | 1991 | 2011 | 2023 |
|---|---|---|---|---|---|
| ybbs-opponitz (506.8 km2) | 8,941 | 8,917 | 8,434 | 7,648 | 7,250 |
| ybbs-greimpersdorf (1,061 km2) | 60,094 | 67,118 | 67,809 | 69,531 | 71,174 |

Plausibility: municipalities lying almost entirely inside the Greimpersdorf catchment (10 with more
than 97 % of their area) hold 99.6 % of their observed population in the network in every year
(for example 2023: 24,101 of 24,200), the remainder being boundary cells. An independent estimate
that multiplies every municipal population by its area share inside the catchment gives, for
Opponitz, 9,218 / 9,172 / 8,710 / 7,889 / 7,444 (the model is 2.6 to 3.2 % lower, because GHS-POP
puts less population in the unsettled mountain part of the border municipalities than area
weighting does) and, for Greimpersdorf, 56,560 / 62,712 / 63,388 / 64,528 / 65,891 (the model is 6 to
8 % higher, because Waidhofen an der Ybbs and the valley towns are concentrated inside the
catchment). Raw unscaled GHS-POP 2020 inside the catchments: 7,488 and 70,368 persons.

## Water-use parameters

`regions/austria/water_use.toml`; every entry has `status` (verified, derived, estimated) and
`source`; a test checks that none lacks them. Summary:

| Parameter | Value | Status | Source |
|---|---|---|---|
| Household demand, l/person/day | 50 (1951), 95 (1971), 140 (1991), 135 (2011), 130 (2023) | 2011 and 2023 verified, earlier estimated | BML 2011 household study (135 l/Ed); BMLUK page (about 130) |
| Seasonal amplitude | 0.111 (winter 120, summer 150, mean 135) | derived | BML 2011 study, Abbildung 2 |
| Peak day | 200 | estimated | |
| Connection to public supply | 0.35 (1951), 0.65 (1971), 0.86 (1991), 0.90 (2018), 0.93 (2023) | 2018 and 2023 verified, earlier estimated | BMF Spending Review 2019; BMLUK |
| Real network loss, share of network input | 0.30 (1951), 0.20 (1991), 0.138 (2016) | 2016 derived (32 of 232 l/(household*day)), earlier estimated | BOKU 2021, Tabelle 2 |
| Treatment loss | 0.01 | derived | BOKU 2021 (2 of 234) |
| Services and public, ratio to household use | 0.238 | derived | BOKU 2021 (30 of 126 l/(household*day)) |
| Industry and manufacturing on public supply | 0.159 | derived | BOKU 2021 (20 of 126) |
| Agriculture on public supply | 0.024 | derived | BOKU 2021 (3 of 126) |
| Household consumptive fraction | 0.14 | derived | BMLUK: outdoor use 14 % |
| Self-supplied industry, cooling water, irrigated area | 0 | estimated | no large users or thermal plants known in the catchments; not checked against a register |
| Livestock l/head/day | dairy cow 110, other cattle 40, sheep 7, pig 25, poultry 0.15 | estimated (ranges verified) | extension-service ranges in `docs/modules/water-use.md` |

BOKU 2021: Neunteufel et al., Trinkwasserbedarf in Oesterreich, Endbericht 03-2021, BML (average
2014-2018: 234 l per main residence and day withdrawal, 179 of it consumer use).

## CLI

```sh
uv run --project pipeline python -I pipeline/build_region.py regions/austria/catchments/ybbs-opponitz.toml --steps population
cargo run --release -p upstream-cli -- demand data/processed/ybbs-opponitz/units-200 \
  --population data/processed/ybbs-opponitz/population --water-use regions/austria/water_use.toml \
  --year 2023 [--out DIR] [--scenario FILE] [--livestock FILE]
```

Writes `demand-<year>.csv` (per unit: population, connected population, household mean and peak,
household self-supply, services, industry and agriculture on public supply, self-supplied industry,
livestock, network loss, public withdrawal, all in m3/day) and `population-zones-<year>.csv`.

## Open issues

- Historic connection rates and per-capita use before 2011 are estimates; a national series
  (Statistik Austria housing census "Wasserentnahme in der Wohnung", OeVGW statistics) would replace them.
- The connection rate is national; Alpine municipalities with many farms and springs are likely lower.
- No municipal livestock, irrigation or industrial withdrawal data were found as open data; they are
  inputs (`--livestock`, table entries). Wasserbuch and INVEKOS data could fill them.
- GHS-POP is a modelled disaggregation of census data (not a count); its pattern before 1975 is
  assumed equal to 1975.
- Zone totals are summed in Python (whole-municipality sum of source cells); moving that sum into
  Rust would need the source raster in the data folder.
- Statistik Austria grid counts (STATcube) and the Eurostat 2021 census grid could validate the 2021 pattern.
