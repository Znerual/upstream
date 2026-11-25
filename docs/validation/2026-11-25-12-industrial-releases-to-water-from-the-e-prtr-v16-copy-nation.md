# 2026-11-25: Industrial releases to water from the E-PRTR v16 copy: national totals and the Greimpersdorf loads

Branch `infra/data-sources`. First run of the industrial point sources (`quality::industry`, `docs/modules/quality.md`
section 8) on real data.

### Data and conversion

- Source: EEA Industrial Reporting database v16 (2007-2024), CC BY 4.0, read from the unchanged DuckDB copy on Zenodo
  (DOI 10.5281/zenodo.19151109, CC BY 4.0) because the EEA hosts did not answer (`docs/verification.md` section 10).
- `eprtr_duckdb_export.py` exports the Austrian rows of `2_ProductionFacility` (1,003 facilities) and
  `2f_PollutantRelease` (6,894 rows, all media); `eprtr_convert.py` keeps releases to water of the modelled pollutants
  and drops the 44 urban waste-water plants (5(f)). Kept: 1,207 rows of 53 facilities.
- Column names checked against the real tables: all roles of the converter were found by their aliases except the
  pollutant, whose v16 codes are run together (`TOTALNITROGEN`, `ZNANDCOMPOUNDS`): the converter now reads the pollutant
  name first and knows the v16 codes as well (test `test_version_16_columns_and_codes`). Without the fix only TOC and
  chloride would have been kept.
- Re-registered facilities: 7 works report under one id up to some year and under another id afterwards, at the same
  position (mostly an old `AT.EEA/<national id>` id followed by an `AT.CAED/<GLN>` id): Mondi Kematen (6(a) to 2013,
  6(b) from 2015), Sandoz and Novartis at Kundl, the Theiss and Duernrohr power stations (EVN AG and VERBUND, then EVN
  Waermekraftwerke), AGRANA Tulln, voestalpine Grobblech and Schoeller-Bleckmann. The loads hold a facility's first report
  before it and its last after it, so both ids would have loaded the river in every year (Mondi Kematen: TOC twice,
  about 0.9 instead of 0.46 kt/yr). The converter joins ids within 0.002 degrees whose reporting years do not overlap
  (60 -> 53 facilities; test `test_reregistered_facility_is_joined`).

### National totals against an independent estimate

| Years | Facilities with water releases | Total N, t/yr | Total P, t/yr | TOC, t/yr |
|---|---:|---:|---:|---:|
| 2007 | 37 | 1,229 | 66.3 | 10,517 |
| 2010 | 27 | 470 | 55.7 | 10,090 |
| 2013 | 28 | 718 | 63.9 | 11,003 |
| 2016 | 27 | 780 | 75.4 | 11,120 |
| 2019 | 27 | 831 | 71.4 | 10,789 |
| 2022 | 26 | 924 | 73.7 | 9,044 |
| 2024 | 23 | 620 | 61.7 | 9,104 |
| **Mean 2009-2014, E-PRTR** | | **660** | **54.5** | 10,392 |
| **Mean 2009-2014, STOBIMO (139 industrial direct dischargers of EMREG-OW)** | | **1,246** | **93** | - |

Reference: Amann et al., *STOBIMO Spurenstoffe - Stoffbilanzmodellierung auf Einzugsgebietsebene, Teilbericht
Naehrstoffe*, BMLRT, Wien 2021 (Stand 28.2.2022), Tabelle 3 ("Industrielle Direkteinleiter 1.246 t/a N, 93 t/a P",
of a national emission of 79,169 t/a N and 7,070 t/a P); the same row is in the NGP 2021 Textband. Its inputs are the
EMREG-OW reports of 2009-2014, which cover every industrial direct discharger under the IED / PRTR activities, measured
or, where missing, filled with a substance mean.

The E-PRTR table holds 53 % of that nitrogen and 59 % of that phosphorus. The gap is expected: E-PRTR lists a release
only above its threshold (50 t/yr N, 5 t/yr P, 50 t/yr TOC), so the many smaller dischargers of EMREG-OW are missing;
10 facilities report N and 10 report P, 27 report TOC. The table is therefore a lower bound of the industrial load,
correct in its large sources (pulp and paper, the Linz fertiliser and melamine works, citric acid, pharmaceuticals).
The year-to-year swings of the national N total (470 to 1,229 t) are single works crossing the 50 t threshold.
Not done: a facility-by-facility comparison with EMREG-OW (its web GIS was not queried).

### Effect on the two game catchments

- Upper Ybbs (Opponitz): no E-PRTR facility inside the network; quality outputs unchanged (byte-identical).
- Ybbs at Greimpersdorf: one facility, Mondi Neusiedler at Kematen (pulp and paper, unit 7), which reports TOC only
  (315 to 564 t/yr; N and P below the thresholds). Industrial BOD = 1.2 x TOC: 677 t/yr in 2000 (first report held
  constant before 2007), 518 t/yr in 2020, against a domestic BOD of 146 and 61 t/yr. River BOD at the outlet:
  mean 0.14 -> 1.01 mg/L, 95th percentile 0.25 -> 1.95 mg/L, mean of the 5 % lowest flows 0.23 -> 2.13 mg/L.
  Nitrogen, phosphorus, faecal coliforms, water temperature and the drinking-water chain are unchanged. The earlier
  0.14 mg/L had no industry at all; no measured BOD series of the Ybbs was available to check the new level (open).
- Country: all 53 facilities lie inside the 1,216-unit network (41 units);
  `data/processed/austria/loads-eprtr/industry.csv` of this branch.

Limits: the facility position stands in for the outfall; the ratio BOD/TOC = 1.2 is a generic value (module text);
industry below the E-PRTR thresholds is missing; the years before 2007 hold the first report, which under-estimates
the past of the pulp and paper mills (they emitted far more before biological treatment, from the 1950s to the 1990s).

### Map sites

The display steps had never passed the table to `export_sites --eprtr` and kept a candidate list older than the table;
both fixed. Greimpersdorf package: two E-PRTR factories appear, Mondi Kematen (unit 7, BOD 547 t/yr in 2024, 25,000
population equivalents, size 3) and Mondi Hausmening (unit 4, last report 2009 carried to 2024 and marked estimated,
BOD 632 t/yr). Hausmening lies outside the unit network of the quality model (`loads_industry_eprtr.py` drops it, its
position is below the gauge) but its discharge point snaps to a river of the display terrain, so the map shows a load
that the river model does not carry (open). Both sit 2-3 display cells from the historic sites "Neusiedler Kematen"
and "Neusiedler Hausmening" of `industry_history.csv`, which they do not join (`eprtr_match_m` joins CORINE polygon
sites only): the map shows each works twice (open). Opponitz: unchanged.
