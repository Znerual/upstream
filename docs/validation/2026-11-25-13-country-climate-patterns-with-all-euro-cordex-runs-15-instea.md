# 2026-11-25: Country climate patterns with all EURO-CORDEX runs (15 instead of 8)

Branch `infra/data-sources`. Follow-up of `docs/modules/country.md` 6.3: the country package of 2026-11-25 fitted the
regional precipitation sensitivity on the 8 EURO-CORDEX runs that were complete when the ESGF index of DKRZ stopped
answering.

### Download

- ESGF indexes on 2026-11-25: esgf-data.dkrz.de took no connection (10 s connect timeout), esgf.ceda.ac.uk answered
  503, esgf-node.ipsl.upmc.fr took no connection; esg-dn1.nsc.liu.se (LIU) and esgf.nci.org.au (NCI) answered the
  distributed search with the same dataset ids as before. The LLNL and ORNL nodes now run the ESGF 1.5 bridge, which
  refuses the CORDEX facets (`domain`, `driving_model`, `rcm_name`: HTTP 422 "Extra inputs are not permitted").
- Data nodes: esgf1.dkrz.de and esgf.ceda.ac.uk serve the files over HTTP (fileServer, 3-4.5 MB/s); their OPeNDAP
  services do not (DKRZ 404, CEDA 503), as on 2026-11-23.
- `cordex_download.py` now tries the indexes in order (DKRZ, LIU, NCI, CEDA) and takes the first that answers a
  one-row search. It also drops a cached whole file that netCDF cannot open: the 27 files of the first country
  download's cache were truncated, which is why the 8 runs had stayed incomplete.
- New raw folder `data/raw/euro-cordex-austria-r2` (hard links of the 8 complete runs, the rest downloaded; 590 MB),
  all 16 runs of the run list complete. `MOHC-HadGEM2-ES` with `CCLM4-8-17` (v20150320) holds values of +-3e38 at the
  source and is skipped by `cordex_convert.py`, as before: the fit has 15 runs (5 driving models, the driver-balanced
  regional ensemble of `upstream-cli climate patterns-regional`).

### Fit

`cordex_convert.py ... --margin 0.25` into `data/processed/austria/cordex-r2/`, then
`upstream-cli climate patterns-regional --table climate/patterns-monthly.csv --base 1985-2014` into
`data/processed/austria/climate-cordex16/`. The old table is reproduced byte for byte from the old 8-run conversion
with the same command.

Per-run total-precipitation sensitivity (annual, % per K of global warming): CNRM-CM5 with CCLM 2.80, HIRHAM5 2.57,
RACMO22E 4.31, REMO2015 1.92; IPSL-CM5A-MR with HIRHAM5 1.58; HadGEM2-ES with HIRHAM5 1.45, HadREM3 1.56, RACMO22E 3.40;
MPI-ESM-LR with CCLM 1.10, HIRHAM5 1.81, RACMO22E 3.94, REMO2015 0.83; NorESM1-M with HIRHAM5 1.41, RACMO22E 2.19,
REMO2015 1.12.

Precipitation pattern of the package (`patterns-monthly-cordex.csv`, % per K, mean over the members):

| Month | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | Mean |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 8 runs (package) | 5.2 | 5.2 | 2.6 | 3.1 | 0.0 | 0.0 | -1.1 | -0.9 | -0.3 | 2.1 | 4.2 | 2.8 | 1.9 |
| 15 runs | 5.8 | 4.3 | 3.0 | 2.7 | 1.1 | 0.8 | -1.0 | -0.8 | -0.4 | 1.7 | 4.0 | 3.0 | 2.0 |
| Heavy days, 8 runs | 9.6 | 6.7 | 5.2 | 5.9 | 3.4 | 2.9 | 2.5 | 2.3 | 4.9 | 6.9 | 8.8 | 5.6 | |
| Heavy days, 15 runs | 10.2 | 5.8 | 5.6 | 5.6 | 4.5 | 3.8 | 2.6 | 2.4 | 4.7 | 6.5 | 8.6 | 5.8 | |

The added runs change the pattern little: the largest changes are May and June (0 -> +1 %/K) and February
(5.2 -> 4.3 %/K); the summer drying of July to September and the
wet winter stay. The spread between the members falls in most months (sd of January 3.8 -> 3.4, February 4.3 -> 2.9,
October 3.1 -> 2.2 %/K). Temperature, humidity, radiation and wind are not taken from the regional runs and do not
change.

### Rebuild of main's country package

After the merge (the config key `[climate] cordex_raw` points the step at the -r2 folder):

```sh
rm data/processed/austria/climate/patterns-monthly-cordex.csv data/processed/austria/climate/patterns-cordex-regional.csv
rm -r data/processed/austria/cordex
uv run --project pipeline python -I pipeline/build_country.py regions/austria/country.toml --steps climate_patterns,display
```

`climate_patterns` keeps the CMIP6 patterns (they exist), finds all runs on disk (the download only checks the index),
converts and fits; `display` re-exports the package. No campaign was run on the new pattern here.
