# Reproducing the setup on another machine

This guide takes a fresh clone of <https://github.com/Znerual/upstream> to the built game, the two Ybbs game packages and
the country model, from public sources only. One driver does it: `scripts/setup.sh` (toolchains), then
`pipeline/reproduce.py` (build, data, pipelines, packages, checks). Every step is resumable.

## 1. Quick start

```sh
git clone https://github.com/Znerual/upstream.git && cd upstream
scripts/setup.sh --install --list        # installs what is missing, prints the steps with disk and time estimates
scripts/setup.sh                         # everything (see the estimates: about 60 GB and a day)
scripts/setup.sh --game-only             # the two game packages only (about 25 GB, half a day)
```

With a data folder of another checkout at hand (holding `raw/`, `processed/` and `export/`), the quick path builds and
checks without downloading anything:

```sh
UPSTREAM_DATA_CACHE=/path/to/other/checkout/data scripts/setup.sh --quick
```

It links `data/raw` to the cache (read only), copies the two small game packages from `export/`, copies the committed
parameter sets into place, builds and runs `frontend/check.sh`. Nothing is written into the cache.

## 2. Toolchains (`scripts/setup.sh`)

| Tool | Version | Installed by `--install` into | Needed for |
|---|---|---|---|
| Rust (rustup, cargo) | stable, edition 2024 | `~/.rustup`, `~/.cargo` | the simulation, the command line, the game library |
| uv | current | `~/.local/bin` | Python 3.11+ and the pipeline environment (`pipeline/pyproject.toml`, `uv.lock`) |
| Godot | 4.7.2 stable, Linux x86_64 | `.tools/godot-4.7.2/` of the repository (git-ignored) | the game and `frontend/check.sh` |

Nothing is installed system-wide. Without `--install` the script names what is missing and how to install it. System
packages it only reports: a C toolchain (`cc`, for crates with C code), `unzip`, `xvfb-run` (headless game start of
`frontend/check.sh`), `7z` (the geology map package; a `py7zr` fallback runs through uv without it) and `pdftotext`
(poppler-utils; two scanned sources of the country population and the nitrate report). `GODOT=/path/to/godot` overrides
the Godot binary.

## 3. Steps (`pipeline/reproduce.py`)

`--list` prints them; `--steps a,b` runs a selection, `--from STEP` resumes, `--force STEP` reruns a finished step. A
finished step leaves `data/.reproduce/<step>.done`; the build scripts it calls keep their own outputs as well.

| Step | Disk | Time | What |
|---|---:|---:|---|
| tools | 0 | - | checks cargo, uv, Godot (setup.sh installs them) |
| build | 4 GB | 20 min | `cargo build --release` of the command line and the game library, `frontend/build.sh` |
| cache | 50 MB | - | `--quick` only: `data/raw` linked to `UPSTREAM_DATA_CACHE`, game packages copied |
| params | <1 MB | - | the committed parameter sets copied to `data/processed/` |
| downloads | 2.5 GB | 30 min | `pipeline/raw_fetch.py`: the sources no build step fetches (section 4) |
| catchments | 20 GB | 4 h + CDS queue | `build_region.py` for `ybbs-greimpersdorf` and `ybbs-opponitz`, all steps but `calibrate` |
| country | 35 GB | 12 h | `build_country.py` for `regions/austria/country.toml`, all steps but `zones` and `seeds` |
| country_5km | 10 GB | 6 h | `build_country.py` for `regions/austria/country-5km.toml` (the finer map, package `austria-5km`), the country steps but `terrain`; after `country` |
| packages | 100 MB | 10 min | the display step: `data/export/ybbs-opponitz/`, `data/export/ybbs-greimpersdorf/` |
| check | 0 | 10 min | `frontend/check.sh` |

Times are for 8 cores; downloads depend on the servers (the Copernicus CDS queue for ERA5-Land can take hours).
`--game-only` skips the country model and its data; `--experiments` also fetches the sources of validations and table
scripts (group `exp`). `--threads N` sets the thread budget of the pipeline steps.

## 4. Data sources

`pipeline/raw_sources.toml` lists every folder of `data/raw/` with how a fresh machine obtains it, its licence and the
consumers; `uv run --project pipeline python -I pipeline/raw_fetch.py --list` prints it, `--check` compares a data folder
with it. Five ways:

- **Build steps** download their own inputs when they run: eHYD gauges, SPARTACUS, ERA5-Land, RGI 7, the Austrian glacier
  inventories, CORINE, HILDA+, WorldCover, GLHYMPS, UTrack, HydroWASTE, OSM, Eurostat, population (GHSL, Statistik
  Austria), INVEKOS, GLWD v2, CMIP6 (Pangeo), EURO-CORDEX (ESGF), RCMIP and PRIMAP-hist, and for the country Copernicus
  GLO-90, HYRAS-DE, GeoNames and GHSL built-up.
- **Economic model**: the folders `economy-*` come from `pipeline/economy_download.py` (standalone, about 1.5 GB). Without `economy-eurostat` the
  country package is built without the tables of the model, says so, and the game runs without it.
- **`pipeline/raw_fetch.py`** (step `downloads`): the EEA Industrial Reporting v16 tables (Zenodo copy), the geology map of Austria (GeoSphere), Global Dam Watch, HydroLAKES,
  GLOBathy, Natural Earth, the hydropower plant lists (JRC, OPSD, WRI), the NGP 2021 river layers (Umweltbundesamt), the river biology and
  chemistry of Upper Austria and Carinthia (validation), and
  for the country population abroad BKG VG250, CUZK RUIAN, CZSO censuses, UN WPP 2024 and the Bavarian Heft 451.
- **Standalone scripts** for experiments: `geosphere_hourly_download.py` (the rain cascade), `gdp_series.py`, the
  satellite albedo, soil temperature and ISIMIP scripts.
- **By hand**, with instructions in the manifest: the Bavarian gauges (GKD; its `robots.txt` closes the download to programs, `docs/modules/country.md`), the Bavarian municipal population table (GENESIS-Online needs a browser
  session; country only), and a few validation sources (E-Control balances, GZUEV station layer, mire inventories, the
  text sources of the water-use table).

**Ice thickness of the Austrian glaciers**: the step `glaciers` of the country reads `regions/austria/glacier_thickness.csv`, ten
averages made from the dataset of Helfricht, Huss, Fischer and Otto (2019), PANGAEA, doi:10.1594/PANGAEA.898651, CC BY-SA 4.0. The
file is committed and itself under CC BY-SA 4.0 (its header); the dataset is not downloaded by any step. To repeat the averages, take the
thickness raster of that record and average the thickness over ten classes of normalised elevation per glacier, then over the glaciers.

**E-PRTR / EEA industrial releases**: the EEA hosts were unreachable in November 2026; `raw_fetch.py` fetches the
unchanged v16 tables as one DuckDB file from Zenodo (DOI 10.5281/zenodo.19151109, CC BY 4.0, 283 MB, folder
`industry`), and the `loads` step exports and converts the country's rows (`eprtr_duckdb_export.py`, uv `--with duckdb`).
Without the file the `loads` step reports that factories carry no load and goes on.

### Accounts and credentials

Only the **Copernicus Climate Data Store** needs an account (free): ERA5-Land time series (`era5land_points.py`,
catchment and country forcing), RGI 7 (`rgi_download.py`, step `glaciers`) and the ERA5-Land soil points (experiment).

1. Register at <https://cds.climate.copernicus.eu>, accept the licences of `reanalysis-era5-land-timeseries` and
   `insitu-glaciers-extent` once on their dataset pages.
2. Put the API key into `~/.cdsapirc` (`url: https://cds.climate.copernicus.eu/api` and `key: <your key>`), `chmod 600`
   it, or set `CDSAPI_URL` and `CDSAPI_KEY` in the environment. The `cdsapi` client reads them; no pipeline script does,
   and nothing of it belongs in the repository.

ESGF (EURO-CORDEX; `cordex_download.py` falls back from the DKRZ index to those of LIU, NCI and CEDA), the Copernicus DEM (AWS open data), PANGAEA, figshare, GeoSphere, eHYD and the others need no login.

## 5. Calibrations: committed, not rerun

Calibrations are hours to days of compute and their results are small, so the selected parameter sets are committed under
`regions/austria/params/` and the step `params` copies them to where the pipeline reads them. The step runs on every
call. A file that is already there with another content is updated, its old content kept beside it as
`<name>.replaced` and the update printed; a file behind a link into a data cache is never written: the step then stops
and names the files (with `--quick` it prints a warning and goes on). Sets:

| Set | Committed | Selection |
|---|---|---|
| Game catchments `catchments/<name>/params-basin-karst.txt` | with `soil/layered-s1..s3/params.txt` | best calibration objective of three DDS seeds of the layered soil (`params-source.txt`) |
| Country donors `donor-calibration/<catchment>/params.txt` (12) | with `seed-*/params.txt` | best of calibration objective and calibration-period KGE of the served gauges (`params-source.txt`) |
| Country zones `zone-calibration/<zone>/params.txt` (5) | with `seed-*/params.txt` | as the donors |
| Regional tables `regional/sets-<map>.csv`, `regional/precipitation-<map>.csv` | parameter set and precipitation factor of every unit | by the gauges in 1963-1992 (`docs/modules/country.md`, 1.3; step `sets`, read in place) |

`--recalibrate` reruns them instead: the catchments with `build_region.py <config> --steps calibrate --variant-root soil
--variant layered --seeds 1,2,3 --batch 4` (the DDS batch fixes the result independently of the thread count,
`docs/modules/calibration.md`), the country with `build_country.py --steps zones,seeds,sets` after `regionalise`; the seed
choice then follows the rules quoted in each `params-source.txt`. Everything else (zones and units, forcing, the trained
weather generator, the climate patterns, the cascade table `regions/austria/rain_cascade.toml`) is either committed under
`regions/` or regenerated deterministically by the steps.

## 6. Checks and known issues

- `frontend/check.sh` builds the library, checks every script, the package manifests against the checkout, the smoke tests
  of both packages and the headless game start (`xvfb-run`). A package exported by other code fails the manifest check;
  rerun the step `packages`.
- Godot runs from the driver and `frontend/check.sh` are headless or under `xvfb-run` with the x11 driver, with
  `WAYLAND_DISPLAY` unset, one at a time and inside `timeout`: no window opens on the desktop. Do the same for manual
  screenshot runs (`env -u WAYLAND_DISPLAY timeout 600 xvfb-run -a ... --display-driver x11`).
- The first `godot --import` of a fresh clone builds the import cache of fonts and textures (`frontend/.godot/`, git
  ignored); `frontend/check.sh` runs it before every other Godot call.
- The fresh-clone test of 2026-11-25 is recorded in `docs/validation/` ("Reproducible setup: fresh clone").
