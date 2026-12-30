"""Build a catchment from its configuration: download, convert, delineate, force, calibrate.

Orchestration only: every step calls an existing pipeline script (downloads and format
conversion) or the Rust command line (everything that changes simulation results).
Country-specific data sources are selected by name from the country's region.toml; a new
country adds its source functions here and a regions/<country>/ folder, the code of the
simulation stays unchanged.

Layout: shared raw data in data/raw/ (eHYD bundles, ERA5-Land node cache, geology),
catchment data in data/processed/<catchment name>/.

Usage: uv run --project pipeline python -I pipeline/build_region.py \\
         regions/<country>/catchments/<name>.toml [--steps gauges,terrain,...] [--force] [--out PACKAGE_DIR]
Steps (default all, in this order): gauges terrain lithology hydrogeology network glaciers population landcover
moisture energy loads climate springs irrigation waterbodies boundaries calibrate emissions (world and country emissions tables
in data/processed/emissions/, shared by all catchments, see docs/modules/climate-game.md) display (game package in
data/export/<catchment>/, with the landscape inputs in landscape/) wells modflow (valley aquifer of MODFLOW 6 against groundwater wells: data/processed/<catchment>/modflow/,
docs/modules/modflow.md); `wetlands` (before display: present wetland extent per unit from the region's land-cover
raster and the restoration potential from GLWD v2 without modelled lakes, docs/modules/wetlands.md); the steps
`quality` (water-quality chain and its validation after calibrate), `climate_patterns` (CMIP6 pattern scaling coefficients in <catchment>/climate/patterns.csv and, with `monthly_ensemble`, the 15-model
patterns-monthly.csv that the game package takes in place of it, see
docs/modules/climate-layer.md) and `weather` (trained weather generator in <catchment>/weather/generator.bin, see
docs/modules/weather-generator.md; both feed the climate files of the game package, docs/modules/climate-game.md) are not in the default list. `waterbodies` and `boundaries` act only if the catchment
TOML has [waterbodies] enabled = true or [[boundary]] entries, see docs/modules/lakes.md and docs/modules/boundaries.md
landcover and moisture: docs/modules/landcover.md
energy: share of every unit in the national wind and PV capacity, its federal state and the capacity per year
(<catchment>/energy/, energy_units.py and energy_capacity.py); only with `[sources] energy` in region.toml
(opt-in, the step does nothing without the key).
Existing outputs are kept unless --force is given. The display step records what the package was
made from in <package>/manifest.json (sim/upstream-godot/src/package_manifest.rs); the game compares it
with the checkout at start-up and offers to rerun the display step when it no longer matches.
"""

import argparse
import concurrent.futures as concurrent_futures
import csv
import dataclasses
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time
import tomllib
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
STEPS = ["gauges", "terrain", "lithology", "hydrogeology", "network", "glaciers", "population", "landcover", "moisture",
         "energy", "loads", "climate", "springs", "irrigation", "waterbodies", "hydropower", "ecology", "boundaries", "calibrate", "emissions", "wetlands", "sediment",
         "flood", "display", "wells", "modflow"]
OPTIONAL_STEPS = ["quality", "climate_patterns", "weather"]
CLI = ROOT / "target" / "release" / "upstream-cli"
# MODFLOW 6: official USGS Linux build (public domain, CC0; LICENSE.md of the repository).
MF6_VERSION = "6.8.2"
MF6_URL = "https://github.com/MODFLOW-ORG/modflow6/releases/download/{v}/mf6.{v}_linux.zip"


def run(*cmd, capture=False) -> str:
    """Runs a command from the repository root and returns its standard output."""
    printable = " ".join(str(c) for c in cmd)
    print(f"$ {printable}", flush=True)
    result = subprocess.run([str(c) for c in cmd], cwd=ROOT, text=True, capture_output=True, check=False)
    if result.stdout:
        print(result.stdout, end="", flush=True)
    if result.returncode != 0:
        sys.stderr.write(result.stderr)
        raise SystemExit(f"step failed: {printable}")
    return result.stdout


def python(script: str, *args) -> str:
    return run("uv", "run", "-q", "--project", "pipeline", "python", "-I", f"pipeline/{script}", *args)


def rain_day_start(config: dict, region: dict) -> int:
    """`[climate] rain_day_start` of the catchment or country config, else of the region (region.toml), else 0."""
    return int(config.get("climate", {}).get("rain_day_start", region.get("climate", {}).get("rain_day_start", 0)))


def rain_day_stale(forcing_json: pathlib.Path, start: int) -> bool:
    """True for a forcing package whose precipitation day differs from `start` (forcing.json
    `rain_day_start_cet`; packages without it start at 0)."""
    if not forcing_json.exists():
        return False
    stale = json.loads(forcing_json.read_text()).get("rain_day_start_cet", 0) != start
    if stale:
        print(f"{forcing_json} has another precipitation day than rain_day_start = {start}: rebuilding")
    return stale


@dataclasses.dataclass
class ThreadPlan:
    """How calibration runs share a thread budget: `concurrent` runs at a time, `threads[i]` threads for run i, and
    the DDS batch of every run (docs/modules/calibration.md)."""
    concurrent: int
    threads: list
    batch: int


def thread_plan(budget: int, runs: int, batch: int | None = None) -> ThreadPlan:
    """Splits `budget` threads over `runs` calibrations. With at least one thread per run all runs start at once and
    the threads are dealt out as evenly as possible (8 over 3 runs: 3, 3, 2); otherwise `budget` runs go at a time
    with one thread each. The batch (default: the most threads any run gets) is the same for all runs, so a seed's
    search does not depend on how the budget was split."""
    budget, runs = max(1, budget), max(1, runs)
    if budget >= runs:
        threads = [budget // runs + (1 if i < budget % runs else 0) for i in range(runs)]
        concurrent = runs
    else:
        threads, concurrent = [1] * runs, budget
    return ThreadPlan(concurrent, threads, batch or max(threads))


def run_parallel(commands: list, concurrent: int) -> list:
    """Runs commands (lists of arguments, as for `run`), `concurrent` at a time; returns their standard outputs in
    order. A failed command stops the step after the running ones have finished."""
    if concurrent <= 1 or len(commands) <= 1:
        return [run(*c) for c in commands]
    with concurrent_futures.ThreadPoolExecutor(max_workers=concurrent) as pool:
        futures = [pool.submit(run, *c) for c in commands]
        return [f.result() for f in futures]


def energy_tables(folder: pathlib.Path, units: pathlib.Path, region: dict, force: bool, national: bool,
                  region_name: str = "") -> None:
    """Step `energy` of a catchment or (`national`) country folder: `energy/units-energy.csv` and `energy/capacity.csv`,
    for a country also `wind-shape.bin` and `wind-shape.json` (needs the hourly reanalysis of the step climate).
    Does nothing without `[sources] energy` in region.toml. The unit table needs the step population (its
    unit-zones table of the same units)."""
    source = region["sources"].get("energy")
    if source is None:
        print("energy: no energy source in region.toml, nothing written")
        return
    if source != "osm-boku-eurostat":
        raise SystemExit(f"energy: unknown source {source} (implemented: osm-boku-eurostat)")
    geo = region["quality"]["eurostat_geo"]
    out = folder / "energy"
    if force or not (out / "units-energy.csv").exists():
        tables = sorted((folder / "population" / units.name).glob("unit-zones-*.csv"))
        if not tables:
            raise SystemExit(f"energy: no unit-zones table in {folder / 'population' / units.name} (step population)")
        mask = folder / "grid/country"
        python("energy_units.py", ROOT / "data/raw/energy-osm/wind.json",
               ROOT / "data/raw/energy-pv/PV_panels_AT_2023-21.gpkg", units / "labels", tables[-1],
               out / "units-energy.csv", "--iso2", geo, *(["--national"] if national else []),
               *(["--mask", mask] if mask.with_suffix(".bin").exists() else []))
    if force or not (out / "capacity.csv").exists():
        python("energy_capacity.py", ROOT / "data/raw/eurostat", geo, out / "capacity.csv")
    # The hourly wind of every state (`upstream-cli power shapes`). A catchment holds part of the national capacity only, so
    # the hourly balance of the country cannot run on its package: no shapes.
    if national and (force or not (out / "wind-shape.bin").exists()):
        settings = ROOT / "regions" / region_name / "power_balance.toml"
        offset = tomllib.loads(settings.read_text())["utc_offset_h"]["value"]
        run(CLI, "power", "shapes", folder / "era5land-raw", "--units", units, "--energy", out / "units-energy.csv",
            "--utc-offset", offset, "--out", out)


ENERGY_FILES = ["units-energy.csv", "capacity.csv", "wind-shape.bin", "wind-shape.json"]
ENERGY_CODE = ["pipeline/energy_units.py", "pipeline/energy_capacity.py", "sim/upstream-cli/src/power_cmd.rs",
               "sim/upstream-sim/src/power/shapes.rs"]


def install_energy(out: pathlib.Path, folder: pathlib.Path) -> bool:
    """Copies the energy tables of the country folder into the package as `energy/` and records the section `energy` of the
    manifest. Only for a region that opted in: the callers check that, a package without `energy/` stays as it is. The
    flood record of the package has to be shipped again after it (`ship_flood_record`). Returns whether it copied."""
    source, target = folder / "energy", out / "energy"
    missing = [name for name in ENERGY_FILES if not (source / name).exists()]
    if missing:
        print(f"energy: {source} lacks {', '.join(missing)}; the package gets no energy tables")
        return False
    target.mkdir(parents=True, exist_ok=True)
    for name in ENERGY_FILES:
        shutil.copyfile(source / name, target / name)
    file = out / MANIFEST
    manifest = json.loads(file.read_text()) if file.exists() else {"format": 1, "exporters": {}}
    manifest.setdefault("exporters", {})["energy"] = {
        "code": {c: sha256(ROOT / c) for c in ENERGY_CODE},
        "inputs": {repo_path(source / name): sha256(source / name) for name in ENERGY_FILES},
        "outputs": {f"energy/{name}": sha256(target / name) for name in ENERGY_FILES},
    }
    file.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"energy: {target} ({sum((target / n).stat().st_size for n in ENERGY_FILES) // 1024} KB)")
    return True


# --- eHYD (Austria) -----------------------------------------------------------------------

EHYD_URL = "https://ehyd.gv.at/services/AreaSelection/download?cat={cat}&reg=10"


# EEA Industrial Reporting database v16 (all countries) as one DuckDB file: the copy on Zenodo (DOI
# 10.5281/zenodo.19151109, CC BY 4.0), fetched by raw_fetch.py (folder `industry`), since the EEA hosts were unreachable
# in November 2026 (docs/verification.md section 10).
EPRTR_DB = ROOT / "data/raw/industry/eprtr-v16-zenodo/eprtr.duckdb"


def eprtr_table(quality: dict) -> pathlib.Path:
    """Region table of industrial releases to water made by `eprtr_convert.py` (may not exist). Made here when it is
    missing and the database is on disk: the country's facility and release tables are exported as CSV
    (`eprtr_duckdb_export.py`, data/processed/eprtr/v16-<iso2>/) and converted."""
    iso2 = quality.get("eprtr_iso2", "xx")
    table = ROOT / "data/processed/eprtr" / f"{iso2.lower()}-water.csv"
    if not table.exists() and "eprtr_iso2" in quality and EPRTR_DB.exists():
        tables = table.parent / f"v16-{iso2.lower()}"
        run("uv", "run", "-q", "--project", "pipeline", "--with", "duckdb", "python", "-I",
            "pipeline/eprtr_duckdb_export.py", EPRTR_DB, tables, "--country", iso2)
        python("eprtr_convert.py", "--facilities", tables / "facilities.csv", "--releases", tables / "releases.csv",
               "--country", iso2, table)
    return table


# --- History of the map sites (docs/modules/sites.md, History) ------------------------------

HISTORY_YEARS = [1950, 1955, 1960, 1965, 1970, 1975]  # built-up reconstruction up to the first GHS epoch


def site_history(country: str, catchment: pathlib.Path) -> tuple[list, list]:
    """Arguments of the site history for `industry_download.py` and `export_sites`.

    - the region's tables `regions/<country>/industry_history.csv` (historic works) and
      `wastewater_plant_history.csv` (first operation years of plants), when present;
    - the region's `site_history.toml` (national treatment share that dates the other plants);
    - the built-up history for the back-cast of the settlements: the `history` list of the
      catchment's land-cover manifest (`landcover/landcover.json`, step landcover), else HILDA+
      urban rasters on the population grid written to `sites/built/` once the HILDA+ states file
      is in data/raw/hilda (landcover_hilda_fetch.py); none otherwise (the settlements keep the
      1975 pattern before 1975)."""
    region = ROOT / "regions" / country
    candidates, export = [], []
    for flag, name in (("--history", "industry_history.csv"), ("--plant-dates", "wastewater_plant_history.csv")):
        if (region / name).exists():
            candidates += [flag, region / name]
    if (region / "site_history.toml").exists():
        export += ["--site-history", region / "site_history.toml"]
    landcover = catchment / "landcover/landcover.json"
    built = catchment / "sites/built/landcover.json"
    states = ROOT / "data/raw/hilda/hildaplus_GLOB-1-0-f_states.nc"
    if landcover.exists() and json.loads(landcover.read_text()).get("history"):
        export += ["--built", landcover]
    elif built.exists():
        export += ["--built", built]
    elif states.exists():
        python("landcover_rasters.py", "hilda", catchment / "population/population", built.parent / "hilda-plus",
               states, *HISTORY_YEARS)
        built.write_text(json.dumps({"history": [
            {"year": y, "raster": f"hilda-plus-{y}", "map": "regions/common/landcover_map_hilda-plus.csv"}
            for y in HISTORY_YEARS]}, indent=1))
        export += ["--built", built]
    else:
        print("sites: no built-up history (HILDA+ states file missing); settlements keep the 1975 pattern before 1975")
    return candidates, export


def candidates_current(candidates: pathlib.Path, history_args: list, eprtr: pathlib.Path | None = None) -> bool:
    """Whether an existing candidate list already carries the history columns it needs and is newer than the table
    of reported industrial releases (`eprtr`, when the region uses one and it exists)."""
    if not candidates.exists():
        return False
    if eprtr is not None and eprtr.exists() and eprtr.stat().st_mtime > candidates.stat().st_mtime:
        return False
    header = candidates.read_text().split("\n", 1)[0]
    return not history_args or "opened" in header.split(",")


def eprtr_for_sites(country: dict) -> pathlib.Path | None:
    """The table of reported industrial releases for the map sites, when the region uses one and it exists."""
    if country["sources"].get("industry_releases") != "eea-industrial-reporting":
        return None
    table = eprtr_table(country.get("quality", {}))
    return table if table.exists() else None


def ehyd_bundle(cat: str) -> pathlib.Path:
    """Downloads and unpacks an eHYD bundle (owf surface water, qu springs, gw groundwater)."""
    target = ROOT / "data/raw/ehyd" / cat
    if not target.is_dir():
        archive = target.with_suffix(".zip")
        archive.parent.mkdir(parents=True, exist_ok=True)
        run("curl", "-sSL", "-m", "1800", "-o", archive, EHYD_URL.format(cat=cat))
        with zipfile.ZipFile(archive) as zf:
            zf.extractall(target)
    return target


def ehyd_station(cat: str, hzb: int) -> dict:
    bundle = ehyd_bundle(cat)
    rows = csv.DictReader((bundle / f"messstellen_{cat}.csv").read_text(encoding="latin-1").splitlines(), delimiter=";")
    for row in rows:
        if row["hzbnr01"].strip() == str(hzb):
            return row
    raise SystemExit(f"eHYD station {hzb} not found in {cat}")


def ehyd_series_file(cat: str, folder: str, hzb: int) -> pathlib.Path:
    files = list((ehyd_bundle(cat) / folder).glob(f"*-{hzb}.csv"))
    if not files:
        raise SystemExit(f"no {folder} series for eHYD station {hzb}")
    return files[0]


def outlet_from_ehyd(hzb: int) -> tuple[float, float, int, float]:
    """(x, y, EPSG, published area km2) of an eHYD discharge gauge."""
    s = ehyd_station("owf", hzb)
    def num(v):
        return float(v.replace(",", "."))
    return num(s["xrkko08"]), num(s["yhkko09"]), 31287, num(s["egarea05"])


# --- forcing coverage guard ------------------------------------------------------------------

DEFAULT_MIN_COVERAGE = 0.5


def forcing_coverage_problems(meta: dict, min_coverage: float) -> list[str]:
    """Problems of a forcing package from its forcing.json: no coverage record (built before the
    guard, so possibly with NaN or missing cells), or units below `min_coverage` of valid cells."""
    problems = []
    for key in ("gridded_coverage", "reanalysis_coverage"):
        if key not in meta:
            problems.append(f"no {key} in forcing.json: built before the coverage guard, may hold NaN units")
            continue
        low = {u: c for u, c in enumerate(meta[key]) if not c >= min_coverage}
        if low:
            worst = ", ".join(f"unit {u}: {100 * c:.1f} %" for u, c in sorted(low.items(), key=lambda kv: kv[1])[:10])
            problems.append(f"{key}: {len(low)} units below {100 * min_coverage:.0f} % of valid cells ({worst})")
    return problems


def check_forcing_package(folder: pathlib.Path, min_coverage: float) -> None:
    """Prints the coverage summary of an existing forcing package and stops on a unit below
    the threshold; warns loudly about a package without coverage record."""
    meta = json.loads((folder / "forcing.json").read_text())
    for problem in forcing_coverage_problems(meta, min_coverage):
        banner = "!" * 78
        print(f"{banner}\nFORCING WARNING {folder}: {problem}\n{banner}", flush=True, file=sys.stderr)
        if "below" in problem:
            raise SystemExit(f"forcing coverage too low in {folder}")
    if "gridded_coverage" in meta:
        low = [c for c in meta["gridded_coverage"] if c < 1 - 1e-9]
        print(f"forcing {folder}: gridded coverage minimum {100 * min(meta['gridded_coverage']):.1f} %, "
              f"{len(low)} of {len(meta['gridded_coverage'])} units below 100 %", flush=True)


# --- package manifest -------------------------------------------------------------------------

# Provenance of a game package (format of sim/upstream-godot/src/package_manifest.rs): the Rust
# exporters add their sections, the display step adds the section `display` (the Python display
# terrain: labels_to_catchment.py and terrain_export.py, and the national borders: border_lines.py)
# and the catchment configuration that the game re-exports the package from when the manifest no
# longer matches the checkout.
MANIFEST = "manifest.json"
DISPLAY_CODE = ["pipeline/labels_to_catchment.py", "pipeline/terrain_export.py", "pipeline/border_lines.py"]


def sha256(path: pathlib.Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def repo_path(path: pathlib.Path) -> str:
    """Path relative to the repository root with `/` when it lies under it (without resolving
    links: data/ may be a link into another checkout), else absolute."""
    absolute = pathlib.Path(os.path.normpath(os.path.abspath(path)))
    try:
        return absolute.relative_to(ROOT).as_posix()
    except ValueError:
        return str(absolute)


def files_written_since(folder: pathlib.Path, started: float) -> list[pathlib.Path]:
    """Files under `folder` modified at or after `started` (one second of slack for the coarse
    file system clock), the manifest excepted."""
    return sorted(p for p in folder.rglob("*")
                  if p.is_file() and p.name != MANIFEST and p.stat().st_mtime >= started - 1.0)


def shapefile_parts(shp: pathlib.Path) -> list[pathlib.Path]:
    """The files of a shapefile that decide its geometry, attributes and projection."""
    return [shp.with_suffix(s) for s in (".shp", ".shx", ".dbf", ".prj")]


def display_borders(out: pathlib.Path, region: dict) -> list[pathlib.Path]:
    """National borders of the map (docs/modules/views.md, "National borders"): `<out>/borders.json` from
    Natural Earth and the finer territory of `[border]` in the region table (pipeline/border_lines.py), written
    after the display terrain, whose grid it follows. A region without `[border]` gets a file without lines.
    Returns the files read, for the manifest."""
    border = region.get("border")
    if not border:
        print("display: the region table has no [border], the map gets no national border")
        (out / "borders.json").write_text(json.dumps({"format": 1, "player": "", "sources": [], "lines": []}) + "\n")
        return []
    raw = ROOT / "data/raw/naturalearth"
    args = [out, "--natural-earth", raw, "--iso3", border["iso3"]]
    inputs = shapefile_parts(raw / "ne_10m_admin_0_countries" / "ne_10m_admin_0_countries.shp")
    if "territory" in border:
        territory = ROOT / border["territory"]
        args += ["--territory", territory, "--territory-source", border.get("territory_source", "")]
        inputs += shapefile_parts(territory)
    python("border_lines.py", *args)
    return inputs


def record_display(out: pathlib.Path, config: pathlib.Path, inputs: list[pathlib.Path],
                   outputs: list[pathlib.Path]) -> None:
    """Adds the section `display` and `catchment_toml` to `<out>/manifest.json`."""
    file = out / MANIFEST
    manifest = json.loads(file.read_text()) if file.exists() else {"format": 1, "exporters": {}}
    manifest["catchment_toml"] = repo_path(config)
    manifest.setdefault("exporters", {})["display"] = {
        "code": {c: sha256(ROOT / c) for c in DISPLAY_CODE},
        "inputs": {repo_path(p): sha256(p) if p.is_file() else None for p in inputs},
        "outputs": {p.relative_to(out).as_posix(): sha256(p) for p in outputs if p.is_file()},
    }
    file.write_text(json.dumps(manifest, indent=2) + "\n")


# --- flood maps (docs/modules/flood-maps.md) --------------------------------------------------------

FLOOD_MAPS_FILE = "flood/exposure.csv"
FLOOD_PROTECTION_FILE = "flood/protection.csv"
FLOOD_MAPS_CODE = ["pipeline/flood_hazard_maps.py", "pipeline/flood_protection_maps.py", "sim/upstream-cli/src/flood_cmd.rs"]


def flood_maps_config(country: str) -> dict | None:
    """`regions/<country>/flood_maps.toml`, or None (the packages keep the power law of the flood damage)."""
    path = ROOT / "regions" / country / "flood_maps.toml"
    return tomllib.loads(path.read_text()) if path.exists() else None


def flood_exposure(folder: pathlib.Path, units: pathlib.Path, country: str, force: bool) -> pathlib.Path | None:
    """Flood maps per unit of the catchment or country folder `folder` and the unit folder `units`: the hazard maps cut
    to the terrain grid (`flood/<dataset>/`, pipeline/flood_hazard_maps.py), overlaid in Rust (`upstream-cli flood
    exposure`) on the units, the land use and the population. Writes `flood/<units>/exposure.csv`; returns it (None
    without a flood_maps.toml of the country)."""
    cfg = flood_maps_config(country)
    if cfg is None:
        print(f"flood: regions/{country}/flood_maps.toml is missing, the packages keep the power law")
        return None
    hazard, exposure = cfg["hazard"], cfg["exposure"]
    cut = folder / "flood" / hazard["dataset"]
    years = ",".join(str(y) for y in hazard["return_years"])
    if force or not (cut / "hazard.json").exists():
        python("flood_hazard_maps.py", hazard["dataset"], ROOT / hazard["folder"], folder / "grid/dem", cut, "--years", years)
    table = folder / "flood" / units.name / "exposure.csv"
    population = folder / f"population/ghsl-{exposure['population_epoch']}.bin"
    landuse = folder / "landcover" / exposure["landuse"]
    for need in (population, landuse.with_suffix(".bin"), units / "labels.bin"):
        if not need.exists():
            raise SystemExit(f"flood: {need} is missing (steps population, landcover, network)")
    run(CLI, "flood", "exposure", "--grid", folder / "grid/dem", "--units", units, "--hazard", cut, "--landuse", landuse,
        "--classes", ROOT / exposure["classes"], "--curves", ROOT / exposure["curves"], "--population", population,
        "--out", table)
    flood_protection(folder, units, table, cfg)
    return table


def flood_protection(folder: pathlib.Path, units: pathlib.Path, table: pathlib.Path, cfg: dict) -> None:
    """Protection standard per mapped unit (`[protection]` of flood_maps.toml): the polygons and the dated places
    converted to the terrain grid (pipeline/flood_protection_maps.py), the value per unit chosen in Rust
    (`upstream-cli flood protection`). Writes `protection.csv` beside the exposure table; removes it without
    `[protection]`."""
    out = table.with_name("protection.csv")
    prot = cfg.get("protection")
    if prot is None:
        out.unlink(missing_ok=True)
        return
    work = folder / "flood" / "protection"
    work.mkdir(parents=True, exist_ok=True)
    points = work / "places.json"
    points.write_text(json.dumps(prot.get("place", []), indent=1) + "\n")
    population = folder / f"population/ghsl-{cfg['exposure']['population_epoch']}.bin"
    python("flood_protection_maps.py", ROOT / prot["shapefile"], prot["field"], folder / "grid/dem", points, work)
    run(CLI, "flood", "protection", "--grid", folder / "grid/dem", "--units", units, "--exposure", table,
        "--population", population, "--standard", work / "standard.bin", "--points", work / "points.csv",
        "--source", prot["source_id"], "--out", out)


def install_flood_maps(out: pathlib.Path, table: pathlib.Path, country: str) -> None:
    """Copies the flood maps into the package as `flood/exposure.csv` and records the section `flood_maps` of the
    manifest (package_manifest.rs): the code, the processed table and the tables it was made with."""
    cfg = flood_maps_config(country) or {}
    target = out / FLOOD_MAPS_FILE
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(table, target)
    inputs = [table, ROOT / "regions" / country / "flood_maps.toml"]
    inputs += [ROOT / cfg["exposure"][k] for k in ("classes", "curves") if k in cfg.get("exposure", {})]
    outputs = [FLOOD_MAPS_FILE]
    protection = table.with_name("protection.csv")
    if protection.exists():
        shutil.copyfile(protection, out / FLOOD_PROTECTION_FILE)
        inputs.append(protection)
        outputs.append(FLOOD_PROTECTION_FILE)
    else:
        (out / FLOOD_PROTECTION_FILE).unlink(missing_ok=True)
    file = out / MANIFEST
    manifest = json.loads(file.read_text()) if file.exists() else {"format": 1, "exporters": {}}
    manifest.setdefault("exporters", {})["flood_maps"] = {
        "code": {c: sha256(ROOT / c) for c in FLOOD_MAPS_CODE},
        "inputs": {repo_path(p): sha256(p) for p in inputs},
        "outputs": {o: sha256(out / o) for o in outputs},
    }
    file.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"flood: {target} ({target.stat().st_size // 1024} KB)")


ECONOMY_CODE = ["pipeline/economy_tables.py", "pipeline/chains_tables.py", "pipeline/economy_firms.py", "sim/upstream-cli/src/economy_cmd.rs",
                "sim/upstream-game/src/economy2/tables.rs", "sim/upstream-game/src/economy2/split.rs",
                "sim/upstream-game/src/economy2/estimate.rs", "sim/upstream-game/src/economy2/foreign.rs",
                "sim/upstream-game/src/economy2/partners.rs", "sim/upstream-game/src/economy2/trade.rs", "pipeline/transport_tables.py",
                "sim/upstream-cli/src/transport_cmd.rs", "sim/upstream-game/src/economy2/transport/build.rs"]


def economy_enabled(region: pathlib.Path) -> bool:
    """Whether the rules of a region switch the economic model on (`enabled` in economy2.toml)."""
    rules = region / "economy2.toml"
    return rules.exists() and tomllib.loads(rules.read_text()).get("enabled", False)


def install_economy(out: pathlib.Path, country: str, force: bool = False) -> None:
    """Writes the tables of the economic model (docs/modules/economy.md) into the package as `economy/` and records the
    section `economy` of the manifest. A country package has them when economy2.toml enables the model, the package of a
    catchment only with `[sources] economy`: the callers check that. The flood record stays valid, its key leaves `economy/` out."""
    tables = ROOT / "regions" / country / "economy_tables.toml"
    inputs, target = ROOT / "data/processed" / country / "economy/inputs", out / "economy"
    script = ["uv", "run", "-q", "--project", ROOT / "pipeline", "--with", "openpyxl", "python", "-I",
              ROOT / "pipeline/economy_tables.py", country]
    if force or not (inputs / "firms.csv").exists():
        run(*script)
    # Imports by product and group of partners, and the large firms: the foreign part of the tab Trade and of the firm network.
    trade = [ROOT / "data/raw/economy-regional-trade/compress.zip", ROOT / "data/raw/economy-world/imports-AT.csv"]
    if force or not (inputs / "partner_imports.csv").exists():
        if all(p.exists() for p in trade):
            run(*script[:-2], ROOT / "pipeline/chains_tables.py", country)
        else:
            print("economy: no tables of the imports by product (pipeline/chains_download.py), so the package has no trade with other countries")
    units = ROOT / "data/processed" / country / "economy" / f"units-{out.name}.csv"
    run(*script, "--package", out, "--units", units)
    # Tonnes by road between the states: the trade of the heavy goods (`split.freight` of economy2.toml).
    region, freight = tables.parent, ROOT / "data/processed" / country / "economy/road"
    if (region / "transport.toml").exists() and all((ROOT / f"data/raw/transport-{k}").exists() for k in ("gip", "eurostat", "comext")):
        run("uv", "run", "-q", "--project", ROOT / "pipeline", "python", "-I", ROOT / "pipeline/transport_tables.py", country,
            "--package", out, "--out", freight)
        run(CLI, "transport", "states", freight, inputs / "state_road.csv", "--region", region, "--common", ROOT / "regions/common")
    else:
        (inputs / "state_road.csv").unlink(missing_ok=True)
        print("economy: no data/raw/transport-*, the trade between the states has no tonnes (pipeline/transport_download.py)")
    run(CLI, "economy", "build", inputs, target, "--region", tables.parent, "--common", ROOT / "regions/common",
        "--year", tomllib.loads(tables.read_text())["year"], "--units", units)
    read = [tables, tables.with_name("economy2.toml"), ROOT / "regions/common/economy2.toml", units, *sorted(inputs.glob("*.csv"))]
    read += [p for p in (region / "transport.toml", ROOT / "regions/common/transport.toml") if (inputs / "state_road.csv").exists()]
    file = out / MANIFEST
    manifest = json.loads(file.read_text()) if file.exists() else {"format": 1, "exporters": {}}
    manifest.setdefault("exporters", {})["economy"] = {
        "code": {c: sha256(ROOT / c) for c in ECONOMY_CODE},
        "inputs": {repo_path(p): sha256(p) for p in read},
        "outputs": {f"economy/{p.name}": sha256(p) for p in sorted(target.glob("*.csv"))},
    }
    file.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"economy: {target} ({sum(p.stat().st_size for p in target.glob('*.csv')) // 1024} KB)")


def transport_enabled(region: pathlib.Path) -> bool:
    """Whether a region has rules for the transport links (transport.toml) and the economic model takes them (`couplings.transport`)."""
    rules = region.parent / "common/economy2.toml"
    if not (region / "transport.toml").exists() or not rules.exists():
        return False
    return tomllib.loads(rules.read_text()).get("couplings", {}).get("transport", {}).get("value", False)


def avalanche_enabled(region: pathlib.Path) -> bool:
    """Whether a region computes the danger levels of the avalanche model (`switches.danger` in avalanche.toml)."""
    file = region / "avalanche.toml"
    return file.exists() and tomllib.loads(file.read_text()).get("switches", {}).get("danger", False)


TRANSPORT_CODE = ["pipeline/transport_tables.py", "pipeline/passenger_tables.py", "sim/upstream-cli/src/transport_cmd.rs", "sim/upstream-game/src/economy2/transport/build.rs",
                  "sim/upstream-game/src/economy2/transport/graph.rs"]


def install_transport(out: pathlib.Path, country: str) -> None:
    """Writes the tables of the transport links (docs/research/transport.md) into the package as `transport/` and records the section
    `transport` of the manifest. A country package has them with the economic model, the package of a catchment only with
    `[sources] transport`: the callers check that. Needs
    `economy/` of the package. The flood record stays valid, its key leaves `transport/` out."""
    cells = out / "economy/cells.csv"
    if not cells.exists():
        raise SystemExit(f"transport: {cells} is missing, build the step economy first")
    region, common = ROOT / "regions" / country, ROOT / "regions/common"
    inputs, target = ROOT / "data/processed" / country / "transport/inputs", out / "transport"
    run("uv", "run", "-q", "--project", ROOT / "pipeline", "python", "-I", ROOT / "pipeline/transport_tables.py", country,
        "--package", out, "--out", inputs)
    run(CLI, "transport", "build", inputs, target, "--region", region, "--common", common, "--cells", cells)
    # Passenger travel on the same links (docs/research/mobility-model.md); the game uses it only with its coupling.
    if (region / "passengers").is_dir():
        python("passenger_tables.py", "package", "--region", region, "--package", out)
    read = [region / "transport.toml", common / "transport.toml", cells, *sorted(inputs.glob("*.csv")), *sorted(region.glob("passengers/*.csv"))]
    file = out / MANIFEST
    manifest = json.loads(file.read_text()) if file.exists() else {"format": 1, "exporters": {}}
    manifest.setdefault("exporters", {})["transport"] = {
        "code": {c: sha256(ROOT / c) for c in TRANSPORT_CODE},
        "inputs": {repo_path(p): sha256(p) for p in read},
        "outputs": {p.relative_to(out).as_posix(): sha256(p) for p in sorted(target.rglob("*.csv"))},
    }
    file.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"transport: {target} ({sum(p.stat().st_size for p in target.glob('*.csv')) // 1024} KB)")


AVALANCHE_CODE = ["pipeline/avalanche_tables.py", "pipeline/avalanche_region_lines.py", "sim/upstream-cli/src/avalanche_cmd.rs",
                  "sim/upstream-sim/src/avalanche/terrain.rs", "sim/upstream-sim/src/avalanche/release.rs",
                  "sim/upstream-sim/src/avalanche/events.rs"]


def install_avalanche(out: pathlib.Path, country: str, labels: pathlib.Path, wind: pathlib.Path, work: pathlib.Path) -> None:
    """Writes the tables of the avalanche model (docs/modules/avalanche.md) into the package as `avalanche/` and records the section
    `avalanche` of the manifest. Whether a package gets them, the callers check. The
    flood record stays valid, its key leaves `avalanche/` out. `labels`: folder of the units; `wind`: hourly reanalysis; `work`: rasters.
    With the transport links of the country (install_transport, before this) also the terrain that threatens them."""
    region, common, target = ROOT / "regions" / country, ROOT / "regions/common", out / "avalanche"
    points = ROOT / "data/processed" / country / "transport/inputs/link_points.csv"
    links = points.exists() and (out / "transport").exists()
    run("uv", "run", "-q", "--project", ROOT / "pipeline", "python", "-I", ROOT / "pipeline/avalanche_tables.py", country,
        "--labels", labels, "--out", work, "--terrain", out / "terrain.json", *(["--links", points] if links else []))
    run(CLI, "avalanche", "build", work, target, "--region", region, "--common", common, "--wind", wind)
    for name in ("region_names.csv", "region_lines.json"):
        if (work / name).exists():
            shutil.copyfile(work / name, target / name)
    if links:
        run(CLI, "avalanche", "links", work, target, "--common", common)
        run(CLI, "avalanche", "extremes", out, target, "--region", region, "--common", common)
    read = [region / "avalanche.toml", common / "avalanche.toml", labels / "labels.bin", wind / "era5land.json", *sorted(work.glob("*.csv")),
            *([out / "forcing.f32"] if links else [])]
    file = out / MANIFEST
    manifest = json.loads(file.read_text()) if file.exists() else {"format": 1, "exporters": {}}
    manifest.setdefault("exporters", {})["avalanche"] = {
        "code": {c: sha256(ROOT / c) for c in AVALANCHE_CODE},
        "inputs": {repo_path(p): sha256(p) for p in read},
        "outputs": {f"avalanche/{p.name}": sha256(p) for p in sorted(target.glob("*.*"))},
    }
    file.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"avalanche: {target} ({sum(p.stat().st_size for p in target.glob('*.*')) // 1024} KB)")


def ship_flood_record(out: pathlib.Path, country: str) -> None:
    """The flood record of the package, written last: its key covers every package file (flood_cache.rs)."""
    if (out / "demand").exists():
        run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_flood_cache", "--",
            "--out", out, "--regions", ROOT / "regions", "--region", country)


# --- SPARTACUS download window --------------------------------------------------------------

# Margin around the catchment box for the SPARTACUS download, degrees, for every region; a catchment
# may override it with `[climate] spartacus_margin_deg`. The box touches the catchment boundary, so
# without a margin the 1 km cells of the border are cut off (in ybbs-greimpersdorf a unit of
# units-200 kept 80 % of its area and one of units-40 none). 0.05 degrees are about 5.5 km north
# to south and 3.7 km west to east at 48 degrees north, several cells on every side.
DEFAULT_SPARTACUS_MARGIN_DEG = 0.05


def spartacus_margin(climate: dict) -> float:
    return float(climate.get("spartacus_margin_deg", DEFAULT_SPARTACUS_MARGIN_DEG))


def spartacus_raw_dir(name: str, margin: float) -> pathlib.Path:
    """Raw download folder of a catchment: the old name without a margin, a separate folder per
    margin otherwise (the downloader refuses to mix windows in one folder)."""
    base = ROOT / "data/raw/spartacus"
    return base / name if margin == 0 else base / f"{name}-margin{margin:g}"


def warn_spartacus_window(header: pathlib.Path, raw: pathlib.Path) -> None:
    """Warns when the kept spartacus-raw/ was converted from another download folder than the
    current window's (for example before the margin); it is not rebuilt in place, because the
    forcing packages built from it would change: rerun the climate step with --force to switch."""
    source = json.loads(header.read_text()).get("source")
    if source != str(raw):
        banner = "!" * 78
        print(f"{banner}\nSPARTACUS WARNING {header.parent}: converted from {source or 'a download without margin'}, "
              f"the current window is {raw}; rerun the climate step with --force to switch\n{banner}",
              flush=True, file=sys.stderr)


# --- steps ---------------------------------------------------------------------------------


def mf6_binary() -> pathlib.Path:
    """Downloads the official MODFLOW 6 Linux build into .tools/modflow6/ (no system install)."""
    target = ROOT / ".tools/modflow6"
    binary = target / "mf6"
    if not binary.exists():
        target.mkdir(parents=True, exist_ok=True)
        archive = target / f"mf6.{MF6_VERSION}_linux.zip"
        run("curl", "-sSL", "-m", "1800", "-o", archive, MF6_URL.format(v=MF6_VERSION))
        with zipfile.ZipFile(archive) as zf:
            data = zf.read(f"mf6.{MF6_VERSION}_linux/bin/mf6")
        binary.write_bytes(data)
        binary.chmod(0o755)
        archive.unlink()
    return binary


class Catchment:
    def __init__(self, config_path: pathlib.Path, force: bool):
        self.config_path = config_path
        self.config = tomllib.loads(config_path.read_text())
        # Package directory of the display step (default data/export/<name>, option --out).
        self.out = None
        self.country = tomllib.loads((ROOT / "regions" / self.config["country"] / "region.toml").read_text())
        self.name = self.config["name"]
        self.dir = ROOT / "data/processed" / self.name
        self.force = force
        # Frozen-ground experiments (docs/modules/soil-frost.md): `variant` redirects the
        # calibration outputs to <catchment>/frost/<variant>/; the other two override the config.
        self.variant = None
        self.soil_frost = None
        self.frost_band = None
        self.seed = None
        self.evaluations = None
        # Calibration on several cores (docs/modules/calibration.md): thread budget of the step, DDS batch (default:
        # the threads per run) and seeds run at once.
        self.threads = 1
        self.batch = None
        self.seeds = None
        # Folder of the variant outputs (`--variant-root`, default frost) and overrides of
        # [calibration] keys (`--set key=value`, for example the glacier albedo variants of
        # docs/modules/snow-glacier.md).
        self.variant_root = "frost"
        self.overrides = {}
        self.dir.mkdir(parents=True, exist_ok=True)
        self.state_file = self.dir / "build.json"
        self.state = json.loads(self.state_file.read_text()) if self.state_file.exists() else {}

    def save(self):
        self.state_file.write_text(json.dumps(self.state, indent=2))

    def missing(self, *paths) -> bool:
        return self.force or not all((self.dir / p).exists() for p in paths)

    def forcing_stale(self, path) -> bool:
        """True for a forcing package built before the aggregation skipped missing grid cells: its
        border units can hold NaN, which the models read as no precipitation (forcing.json has no
        `aggregation` key, see docs/validation.md, "glacier fix")."""
        stale = json.loads((self.dir / path).read_text()).get("aggregation") != "skip-missing-cells"
        if stale:
            print(f"{path} predates the missing-cell aggregation: rebuilding")
        return stale

    def bbox(self) -> str:
        return ",".join(str(v) for v in self.config["bbox"])

    def window(self, folder: str, name: str) -> None:
        """Takes the raster `folder/name` from the donor catchment named in `[raster_window]`
        (a larger catchment on the same terrain grid) instead of downloading it again."""
        donor = self.config.get("raster_window", {}).get("donor")
        target = self.dir / folder / name
        source = ROOT / "data/processed" / str(donor) / folder / name
        if donor and not target.with_suffix(".bin").exists() and source.with_suffix(".bin").exists():
            target.parent.mkdir(parents=True, exist_ok=True)
            python("raster_window.py", source, self.dir / "grid/dem", target)

    def gauges(self):
        if self.country["sources"]["gauges"] != "ehyd":
            raise SystemExit("only eHYD gauges are implemented")
        hzb = self.config["outlet"]["hzb"]
        x, y, epsg, area = outlet_from_ehyd(hzb)
        self.state["outlet"] = {"x": x, "y": y, "epsg": epsg, "area_km2": area, "hzb": hzb}
        if self.missing("discharge.csv"):
            python("ehyd_series.py", ehyd_series_file("owf", "Q-Tagesmittel", hzb), self.dir / "discharge.csv",
                   "--value-name", "q_m3s")
        self.save()

    def terrain(self):
        if self.country["sources"]["terrain"] != "bev-als":
            raise SystemExit("only the BEV terrain model is implemented")
        res = self.config["grid"]["resolution_m"]
        if self.missing("dem.tif"):
            python("dem_bev.py", self.dir / "dem.tif", "--bbox", self.bbox(), "--res", res)
        o = self.state["outlet"]
        out = python("export_grid.py", self.dir / "dem.tif", self.dir / "grid/dem", "--latitude",
                     "--point", f"{o['x']},{o['y']},{o['epsg']}")
        row, col = re.search(r"row (\d+) col (\d+)", out).groups()
        self.state["outlet"].update(row=int(row), col=int(col))
        self.save()

    def lithology(self):
        if self.country["sources"]["lithology"] != "geosphere-500k":
            raise SystemExit("only the GeoSphere 1:500,000 geology is implemented")
        gdb = ROOT / "data/raw/geosphere/geology500/commondata/gd500_austria.gdb"
        if not gdb.exists():
            raise SystemExit(f"missing {gdb}: download the map package (see rasterize_lithology.py)")
        if self.missing("grid/lithology.bin"):
            python("rasterize_lithology.py", gdb, self.dir / "grid/dem", self.dir / "grid/lithology")

    def hydrogeology(self):
        """Permeability and porosity rasters from GLHYMPS 2.0 (global; used when the country
        selects aquifer = "glhymps", and kept for comparison otherwise)."""
        archive = ROOT / "data/raw/glhymps/GLHYMPS.zip"
        if not archive.exists():
            archive.parent.mkdir(parents=True, exist_ok=True)
            run("curl", "-sSL", "-m", "14400", "-o", archive, "https://borealisdata.ca/api/access/datafile/71909")
        if self.missing("grid/glhymps_logk.bin"):
            python("rasterize_glhymps.py", archive, self.dir / "grid/dem", self.dir / "grid/glhymps")

    def network(self):
        o = self.state["outlet"]
        points = self.boundary_points()
        for f in self.config["grid"]["unit_blocks"]:
            if self.missing(f"units-{f}/units.csv"):
                extra = []
                if points:  # cut the catchment at the border points (boundary inflows)
                    spec = ";".join(f"{p['name']}:{p['row']},{p['col']},{p['area_km2']}" for p in points)
                    extra = ["--boundary", spec, "--boundary-out", self.dir / f"boundaries/units-{f}"]
                run(CLI, "network", self.dir / "grid/dem", "--row", o["row"], "--col", o["col"],
                    "--area-km2", o["area_km2"], "--factor", f, "--out", self.dir / f"units-{f}", *extra)

    # --- boundary inflows and water bodies (docs/modules/boundaries.md, lakes.md) -----------

    def grid_cell(self, x: float, y: float, epsg: int) -> tuple[int, int]:
        """Row and column of a point (given in `epsg`) on the terrain grid."""
        from pyproj import Transformer
        grid = json.loads((self.dir / "grid/dem.json").read_text())
        gx, gy = Transformer.from_crs(epsg, grid["crs"], always_xy=True).transform(x, y)
        x0, dx, _, y0, _, dy = grid["transform"]
        return int((gy - y0) / dy), int((gx - x0) / dx)

    def boundary_points(self) -> list[dict]:
        """Border points of the [[boundary]] entries: grid cell and upstream area."""
        points = []
        for b in self.config.get("boundary", []):
            if "point_hzb" in b:
                x, y, epsg, area = outlet_from_ehyd(b["point_hzb"])
            else:
                x, y, epsg, area = b["x"], b["y"], b["crs"], b["area_km2"]
            row, col = self.grid_cell(x, y, epsg)
            points.append({"name": b["name"], "row": row, "col": col, "area_km2": area})
        return points

    def waterbodies(self):
        """Candidates from the region's water body sources, snapped to the unit network."""
        wb = self.config.get("waterbodies", {})
        if not wb.get("enabled"):
            return
        out = self.dir / "waterbodies"
        defaults = [ROOT / "regions/common/waterbodies.toml"]
        region_defaults = ROOT / "regions" / self.config["country"] / "waterbodies.toml"
        if region_defaults.exists():
            defaults.append(region_defaults)
        defaults = ",".join(str(d) for d in defaults)
        sources = ",".join(self.country.get("waterbodies", {}).get("sources", ["hydrolakes", "gdw", "globathy"]))
        overrides = ROOT / "regions" / self.config["country"] / "reservoirs.csv"
        args = ["--grid", self.dir / "grid/dem", "--bbox", self.bbox(), "--raw", ROOT / "data/raw",
                "--defaults", defaults, "--sources", sources]
        if overrides.exists():
            args += ["--overrides", overrides]
        python("waterbodies_candidates.py", out / "candidates.csv", *args)
        units = self.dir / f"units-{self.config['calibration']['units']}"
        # Operating rules of single reservoirs where the purpose curve does not fit (docs/modules/lakes.md).
        operation = ROOT / "regions" / self.config["country"] / "reservoir_operation.csv"
        run(CLI, "waterbodies", self.dir / "grid/dem", "--units", units, "--candidates", out / "candidates.csv",
            "--defaults", defaults, *(["--operation", operation] if operation.exists() else []),
            "--out", out / "waterbodies.csv")
        if "level_gauge_hzb" in wb and self.country["sources"]["gauges"] == "ehyd":
            hzb = wb["level_gauge_hzb"]
            python("ehyd_series.py", ehyd_series_file("owf", "W-Tagesmittel", hzb), out / "level_cm.csv",
                   "--value-name", "level_cm")

    def hydropower(self):
        """Hydropower plants of the region's plant databases (`[hydropower]` of region.toml) snapped to the units
        (`upstream-cli hydropower`, docs/modules/hydropower.md). Skipped for a country without `[hydropower]`."""
        hp = self.country.get("hydropower")
        if not hp:
            return
        out = self.dir / "hydropower"
        defaults = [ROOT / "regions/common/hydropower.toml"]
        region_defaults = ROOT / "regions" / self.config["country"] / "hydropower_defaults.toml"
        if region_defaults.exists():
            defaults.append(region_defaults)
        defaults = ",".join(str(d) for d in defaults)
        args = ["--grid", self.dir / "grid/dem", "--raw", ROOT / "data/raw", "--defaults", defaults,
                "--country", hp["country_code"], "--sources", ",".join(hp.get("sources", ["jrc", "wri", "opsd"]))]
        overrides = ROOT / "regions" / self.config["country"] / "hydropower.csv"
        if overrides.exists():
            args += ["--overrides", overrides]
        schemes = ROOT / "regions" / self.config["country"] / "hydropower_schemes.csv"
        if schemes.exists():
            args += ["--schemes", schemes]
        python("hydropower_candidates.py", out / "candidates.csv", *args)
        units = self.dir / f"units-{self.config['calibration']['units']}"
        bodies = self.dir / "waterbodies/waterbodies.csv"
        link = ["--waterbodies", bodies] if bodies.exists() else []
        if schemes.exists():
            link += ["--schemes", out / "schemes.csv"]
            tunnels = self.dir / "supply/diversions.csv"
            if tunnels.exists():
                link += ["--diversions", tunnels]
        run(CLI, "hydropower", self.dir / "grid/dem", "--units", units, "--candidates", out / "candidates.csv",
            "--defaults", defaults, *link, "--out", out / "plants.csv")

    def ecology(self):
        """Hydromorphological survey per unit for the ecology model (`[ecology]` of region.toml: the NGP 2021 typology,
        barriers, impounded, residual-flow and hydropeaking reaches and the river water bodies, pipeline/ecology_reaches.py;
        docs/modules/ecology.md): ecology/reaches.csv and ecology/barriers.csv. Skipped without `[ecology]`."""
        eco = self.country.get("ecology")
        if not eco:
            return
        pressures, rivers = ROOT / eco["pressures"], ROOT / eco["rivers"]
        if not ((pressures / "typologie.gpkg").exists() and rivers.exists()):
            print("ecology: NGP survey layers missing, skipped")
            return
        units = self.dir / f"units-{self.config['calibration']['units']}"
        # The morphology and the corridor land cover are half of the combined pressure index; without their layers the
        # survey has no such columns and the index counts them as no pressure.
        layers = [ROOT / m["path"] for m in eco.get("morphology", [])] + [ROOT / eco[k] for k in ("corridor",) if k in eco]
        morphology = []
        if layers and all(p.exists() for p in layers):
            morphology = ["--morphology", ROOT / "regions" / self.config["country"] / "region.toml"]
        elif layers:
            print("ecology: morphology layers missing (" + ", ".join(str(p) for p in layers if not p.exists()) + "), left out")
        raster = self.dir / "landcover/esa-worldcover-2021.bin"
        catchment = ["--landcover", raster] if raster.exists() else []
        if catchment and not (units / "d8.bin").exists():  # only the country network keeps its flow directions
            (self.dir / "ecology").mkdir(exist_ok=True)
            run(CLI, "directions", self.dir / "grid/dem", "--out", self.dir / "ecology/d8.bin")
            catchment += ["--directions", self.dir / "ecology/d8.bin"]
        if not catchment:
            print(f"ecology: {raster} missing (landcover step), no upstream land cover")
        python("ecology_reaches.py", pressures, rivers, units, self.dir / "ecology", *morphology, *catchment)

    def boundaries(self):
        """Boundary table for the calibration units: reach, kind and the inflow series."""
        entries = self.config.get("boundary", [])
        if not entries:
            return
        k = self.config["calibration"]["units"]
        geometry = {r["name"]: r for r in csv.DictReader((self.dir / f"boundaries/units-{k}/geometry.csv").read_text().splitlines())}
        rows = []
        for b in entries:
            kind = b["kind"]
            if kind == "observed":
                if "point_hzb" not in b:
                    raise SystemExit(f"boundary {b['name']}: observed inflow needs point_hzb (gauge series)")
                target = self.dir / f"boundaries/{b['name']}.csv"
                python("ehyd_series.py", ehyd_series_file("owf", "Q-Tagesmittel", b["point_hzb"]), target,
                       "--value-name", "q_m3s")
                series = target.name
            elif kind == "neighbour":
                series = str(ROOT / "data/processed" / b["catchment"] / f"units-{b.get('units', 200)}/simulated.csv")
            elif kind == "scenario":
                series = str(b["constant_m3s"])
            else:
                raise SystemExit(f"boundary {b['name']}: unknown kind {kind}")
            rows.append([b["name"], kind, geometry[b["name"]]["reach"], b.get("neighbour", ""), series])
        with open(self.dir / "boundaries/boundaries.csv", "w", newline="") as handle:
            writer = csv.writer(handle)
            writer.writerow(["name", "kind", "reach", "neighbour", "series"])
            writer.writerows(rows)

    def glaciers(self):
        """Glacier band tables per unit set: outlines rasterised on the terrain grid (Python), then
        intersected with the unit labels and elevation bands (Rust, `upstream-cli glaciers`).
        Skipped where the region names no glacier source or the catchment holds no ice."""
        source = self.country["sources"].get("glaciers")
        if source is None:
            return
        if source != "rgi7":
            raise SystemExit("only RGI 7.0 glacier outlines are implemented")
        settings = self.country.get("glaciers", {})
        raw = ROOT / "data/raw/rgi7/cds-vector"
        python("rgi_download.py", raw)
        shapefile = next((raw / "shapefile").glob("*.shp"))
        grid = self.dir / "glaciers/glacier-grid"
        if self.missing("glaciers/glacier-grid.bin"):
            python("rasterize_glaciers.py", shapefile, self.dir / "grid/dem", grid)
        for f in self.config["grid"]["unit_blocks"]:
            out = self.dir / f"glaciers/units-{f}"
            if self.missing(f"glaciers/units-{f}/glacier-bands.csv"):
                run(CLI, "glaciers", self.dir / f"units-{f}", "--dem", self.dir / "grid/dem", "--glacier-grid", grid,
                    "--band-m", settings.get("band_m", 50), "--latitude", self.dir / "grid/dem_lat.bin", "--out", out)
            if (out / "glacier-bands.csv").exists():
                (out / "glaciers.json").write_text(json.dumps({
                    "source": source,
                    "hydrological_year_start": settings.get("hydrological_year_start", "10-01"),
                }, indent=1))
        # Dated inventories (Austrian Glacier Inventories, PANGAEA, CC BY 3.0): band tables per inventory
        # under glaciers/inventory-<year>/, to start a run from the geometry of its own period and to
        # check the modelled area (docs/modules/snow-glacier.md, "Start geometry").
        if self.country["sources"].get("glacier_inventories") == "austrian-gi":
            raw_gi = ROOT / "data/raw/austrian-glacier-inventory"
            python("glacier_inventory_download.py", raw_gi)
            for inv in settings["inventories"]:
                folder = raw_gi / inv["name"]
                files = sorted(folder.rglob("*.shp"))
                grid_gi = self.dir / f"glaciers/inventory-{inv['year']}/glacier-grid"
                if self.missing(f"glaciers/inventory-{inv['year']}/glacier-grid.bin"):
                    python("rasterize_glaciers.py", files[0], self.dir / "grid/dem", grid_gi, "--id-column", "nr",
                           "--area-column", "", "--source", f"Austrian Glacier Inventory {inv['year']}, CC BY 3.0",
                           *[a for f in files[1:] for a in ("--more", f)])
                for f in self.config["grid"]["unit_blocks"]:
                    out_gi = self.dir / f"glaciers/inventory-{inv['year']}/units-{f}"
                    if self.missing(f"glaciers/inventory-{inv['year']}/units-{f}/glacier-bands.csv"):
                        # --latitude: band slope and monthly terrain factors of the radiation (slope,
                        # aspect, horizon), docs/modules/snow-glacier.md.
                        run(CLI, "glaciers", self.dir / f"units-{f}", "--dem", self.dir / "grid/dem",
                            "--glacier-grid", grid_gi, "--band-m", settings.get("band_m", 50),
                            "--latitude", self.dir / "grid/dem_lat.bin", "--out", out_gi)
                    if (out_gi / "glacier-bands.csv").exists():
                        (out_gi / "glaciers.json").write_text(json.dumps({
                            "source": inv["name"], "year": inv["year"],
                            "hydrological_year_start": settings.get("hydrological_year_start", "10-01"),
                        }, indent=1))
            # Surface of the inventory date: the terrain model is younger than the older inventories, so their bands
            # are raised by the ice lost until `surface_inventory`, the inventory nearest the terrain model's survey
            # (`upstream-cli glaciers --surface-later`, docs/modules/snow-glacier.md, "Start geometry").
            later = settings.get("surface_inventory")
            for inv in settings["inventories"] if later else []:
                if inv["year"] >= later:
                    continue
                for f in self.config["grid"]["unit_blocks"]:
                    out_s = self.dir / f"glaciers/inventory-{inv['year']}-surface/units-{f}"
                    if self.missing(f"glaciers/inventory-{inv['year']}-surface/units-{f}/glacier-bands.csv"):
                        run(CLI, "glaciers", self.dir / f"units-{f}", "--dem", self.dir / "grid/dem",
                            "--glacier-grid", self.dir / f"glaciers/inventory-{inv['year']}/glacier-grid",
                            "--surface-later", self.dir / f"glaciers/inventory-{later}/glacier-grid",
                            "--band-m", settings.get("band_m", 50), "--out", out_s)
                    if (out_s / "glacier-bands.csv").exists():
                        (out_s / "glaciers.json").write_text(json.dumps({
                            "source": inv["name"], "year": inv["year"], "surface_inventory": later,
                            "hydrological_year_start": settings.get("hydrological_year_start", "10-01"),
                        }, indent=1))
        # Observed glacier mass balance for calibration and validation (PANGAEA, CC BY 3.0, never shipped).
        for series in self.config.get("glacier_balance", []):
            target = self.dir / f"glaciers/validation/{series['name']}-balance.csv"
            if self.missing(f"glaciers/validation/{series['name']}-balance.csv"):
                if "wgms_id" in series:  # WGMS FoG, open access with citation, runs to the present
                    python("wgms_balance.py", target, "--glacier-id", series["wgms_id"])
                elif "table" in series:
                    python("pangaea_balance.py", target, "--table", series["table"])
                else:
                    python("pangaea_balance.py", target, "--yearly", series["first"], series["last"],
                           "--title", series["title"])

    def population(self):
        """Population rasters per epoch, municipality raster and yearly totals (see population.rs)."""
        if self.country["sources"].get("population") != "ghsl-statistik-austria":
            raise SystemExit("only GHS-POP with Statistik Austria municipal totals is implemented")
        raw = ROOT / "data/raw/population"
        python("population_download.py", raw)
        if self.missing("population/population.json"):
            python("export_population.py", raw, self.dir / "grid/dem", self.dir / "population")

    # --- land cover and moisture recycling (data/processed/<catchment>/landcover/) --------------

    def landcover(self):
        """Land-cover rasters of the datasets named in region.toml, then class shares per unit and
        year (Rust: `upstream-cli landcover compose`). Sources: esa-worldcover (present),
        corine-at (surveys 1990-2018, Austria), hilda-plus (reconstruction to 1950)."""
        src, cfg = self.country["sources"], self.country["landcover"]
        out = self.dir / "landcover"
        out.mkdir(exist_ok=True)
        grid = self.dir / "grid/dem"
        raw = ROOT / "data/raw"
        if src["landcover_present"] != "esa-worldcover":
            raise SystemExit("only ESA WorldCover is implemented as present land cover")
        year = cfg["present_year"]
        donor = ROOT / "data/processed" / str(self.config.get("raster_window", {}).get("donor", "")) / "landcover"
        for raster in sorted(donor.glob("*.bin")) if donor.is_dir() else []:
            self.window("landcover", raster.stem)
        if self.missing(f"landcover/esa-worldcover-{year}.bin"):
            python("landcover_rasters.py", "worldcover", grid, out / f"esa-worldcover-{year}", "--year", year)
        manifest = {"table": cfg["table"],
                    "present": {"year": year, "raster": f"esa-worldcover-{year}",
                                "map": "regions/common/landcover_map_esa-worldcover.csv"},
                    "changes": [], "history": [], "refine": None}
        if src.get("landcover_changes") == "corine-at":
            shares = cfg["corine-at"]["shares"]
            for y in cfg["change_years"]:
                folder = raw / "corine-at" / f"x{y}"
                if not folder.is_dir():
                    folder.parent.mkdir(parents=True, exist_ok=True)
                    archive = folder.parent / f"clc{y}.zip"
                    run("curl", "-sSL", "-m", "1800", "-o", archive, cfg["corine-at"]["url"].format(id=shares[str(y)]))
                    with zipfile.ZipFile(archive) as zf:
                        zf.extractall(folder)
                if self.missing(f"landcover/corine-at-{y}.bin"):
                    python("landcover_rasters.py", "corine-at", grid, out / f"corine-at-{y}", next(folder.glob("*.shp")))
                manifest["changes"].append({"year": y, "raster": f"corine-at-{y}",
                                            "map": "regions/common/landcover_map_corine.csv"})
            manifest["refine"] = dict(manifest["changes"][-1])
        elif src.get("landcover_changes"):
            raise SystemExit(f"landcover_changes {src['landcover_changes']!r} is not implemented")
        if src.get("landcover_history") == "hilda-plus":
            states = raw / "hilda/hildaplus_GLOB-1-0-f_states.nc"
            years = cfg["history_years"]
            if self.missing(*[f"landcover/hilda-plus-{y}.bin" for y in years]):
                python("landcover_hilda_fetch.py", raw / "hilda")  # 2.7 GB; delete it afterwards
                python("landcover_rasters.py", "hilda", grid, out / "hilda-plus", states, *years)
            manifest["history"] = [{"year": y, "raster": f"hilda-plus-{y}",
                                    "map": "regions/common/landcover_map_hilda-plus.csv"} for y in years]
        elif src.get("landcover_history"):
            raise SystemExit(f"landcover_history {src['landcover_history']!r} is not implemented")
        (out / "landcover.json").write_text(json.dumps(manifest, indent=2))
        for f in self.config["grid"]["unit_blocks"]:
            (out / f"units-{f}").mkdir(exist_ok=True)
            if self.missing(f"landcover/units-{f}/shares.csv"):
                run(CLI, "landcover", "compose", self.dir / f"units-{f}", out, "--first-year", cfg["first_year"],
                    "--last-year", cfg["last_year"], "--out", out / f"units-{f}/shares.csv")

    def moisture(self):
        """Moisture-recycling links of the region from the UTrack climatology (see
        landcover_moisture.py); one set per unit block."""
        if self.country["sources"].get("moisture") != "utrack":
            raise SystemExit("only the UTrack climatology is implemented as moisture-tracking source")
        for f in self.config["grid"]["unit_blocks"]:
            target = f"landcover/units-{f}/moisture/links.csv"
            (self.dir / f"landcover/units-{f}").mkdir(parents=True, exist_ok=True)
            if self.missing(target):
                python("landcover_moisture.py", self.dir / "grid/dem", self.dir / f"units-{f}/labels",
                       self.dir / f"landcover/units-{f}/moisture", ROOT / "data/raw/utrack")

    def energy(self):
        """Wind and PV per unit and the national capacity (`energy_tables`, opt-in)."""
        units = self.dir / f"units-{self.config['calibration']['units']}"
        energy_tables(self.dir, units, self.country, self.force, national=False)

    def loads(self):
        """Inputs of the constituent sources per unit (quality/sources.rs): plants, land use, road
        length, nutrient surplus, and river-temperature gauges for validation. Each source is chosen
        by name in region.toml; a new country adds a function here. Output: <catchment>/loads/ and
        <catchment>/quality-obs/."""
        src, q = self.country["sources"], self.country.get("quality", {})
        units = self.config["calibration"]["units"]
        labels = self.dir / f"units-{units}/labels"
        out = self.dir / "loads"
        if src.get("wastewater_plants") == "hydrowaste" and self.missing("loads/plants.csv"):
            raw = ROOT / "data/raw/hydrowaste"
            if not (raw / "v10/HydroWASTE_v10.csv").exists():
                raw.mkdir(parents=True, exist_ok=True)
                run("curl", "-sSL", "-o", raw / "HydroWASTE_v10.zip", "https://ndownloader.figshare.com/files/31910714")
                run("unzip", "-oq", raw / "HydroWASTE_v10.zip", "-d", raw / "v10")
            python("loads_plants_hydrowaste.py", raw / "v10/HydroWASTE_v10.csv", labels, out / "plants.csv",
                   "--country", q["hydrowaste_iso3"])
        if src.get("industry_releases") == "eea-industrial-reporting" and self.missing("loads/industry.csv"):
            table = eprtr_table(q)
            if table.exists():
                python("loads_industry_eprtr.py", table, labels, out / "industry.csv")
            else:
                print(f"loads: no industrial releases ({table} missing; see docs/verification.md), "
                      "factories carry no load")
        if src.get("landuse") == "esa-worldcover" and self.missing("loads/landuse-units.csv"):
            python("loads_landuse_worldcover.py", ROOT / "data/raw/worldcover", labels, out / "landuse-units.csv")
        if src.get("nutrient_surplus") == "eurostat-gnb" and self.missing("loads/surplus.csv"):
            python("loads_surplus_eurostat.py", ROOT / "data/raw/eurostat", q["eurostat_geo"], out / "surplus.csv")
        if src.get("livestock") == "glw4" and self.missing("loads/nitrogen-units.csv"):
            # Regional nitrogen surplus: needs the land-cover raster of the landcover step on the grid of the units.
            cover = self.dir / f"landcover/esa-worldcover-{self.country['landcover']['present_year']}"
            borders = ROOT / "data/raw/naturalearth/ne_10m_admin_0_countries/ne_10m_admin_0_countries.shp"
            if cover.with_suffix(".bin").exists() and borders.exists():
                owners = labels.parent / "owners.csv"
                python("loads_nitrogen_units.py", ROOT / "data/raw/glw4", ROOT / "data/raw/eurostat", borders, labels, cover,
                       self.dir / "grid/dem", out / "nitrogen-units.csv", *(["--owners", owners] if owners.exists() else ["--geo", q["eurostat_geo"]]))
            else:
                print("loads: no land cover on the grid or no country borders, every unit keeps the national nitrogen surplus")
        if src.get("deposition") == "emep" and self.missing("loads/deposition-units.csv"):
            python("loads_deposition_emep.py", ROOT / "data/raw/emep", labels, out / "deposition-units.csv")
        # Bodies with reduced water are assigned over the network of the country map; the catchment packages lie outside them.
        if "groundwater_redox" in q and (labels.parent / "upstream_km2.bin").exists() and self.missing("loads/redox-units.csv"):
            python("groundwater_redox.py", ROOT / q["groundwater_redox"], ROOT / q["groundwater_bodies"], labels.parent, out / "redox-units.csv")
        if src.get("roads") == "osm-geofabrik" and self.missing("loads/roads-units.csv"):
            pbf = ROOT / "data/raw/osm" / pathlib.Path(q["geofabrik_url"]).name
            if not pbf.exists():
                pbf.parent.mkdir(parents=True, exist_ok=True)
                run("curl", "-sSL", "-o", pbf, q["geofabrik_url"])
            python("loads_roads_osm.py", pbf, labels, out / "roads-units.csv")
        if src.get("water_temperature") == "ehyd-wt" and self.missing("quality-obs/stations.csv"):
            python("quality_obs_ehyd_wt.py", ehyd_bundle("owf"), labels, self.dir / "quality-obs")

    def quality(self):
        """Water-quality chain with validation (upstream-cli quality); prints the summary."""
        k, q = self.config["calibration"], self.country["quality"]
        units = self.dir / f"units-{k['units']}"
        settings = self.country["lithology_settings"]
        args = [CLI, "quality", units, units / "forcing", self.dir / "discharge.csv", "0",
                "--latitude-raster", self.dir / "grid/dem_lat.bin", "--params", units / "params-basin-karst.txt",
                "--lithology", self.dir / "grid/lithology", "--karst-table", settings["karst_table"],
                "--aquifer-table", settings["aquifer_table"], "--loads", self.dir / "loads",
                "--region", q["table"], "--demand-dir", self.dir / f"population/units-{k['units']}",
                "--water-use", ROOT / "regions" / self.config["country"] / "water_use.toml",
                "--obs", self.dir / "quality-obs", "--reference", q["reference"], "--catchment", self.name,
                "--out", self.dir / "quality"]
        run(*args)

    def climate(self):
        c = self.config["climate"]
        if self.country["sources"]["gridded_climate"] != "spartacus":
            raise SystemExit("only SPARTACUS is implemented as gridded climate")
        y0, y1 = c["gridded_years"]
        margin = spartacus_margin(c)
        raw = spartacus_raw_dir(self.name, margin)
        # `[climate] spartacus_national`: cut the box from the national yearly files (spartacus_download.py
        # --full) instead of asking the dataset API, which limits the request rate.
        national = ["--national", ROOT / c["spartacus_national"]] if "spartacus_national" in c else []
        python("spartacus_download.py", raw, "--bbox", self.bbox(), "--years", f"{y0}-{y1}", "--margin-deg", margin,
               *national)
        if self.missing("spartacus-raw/spartacus.json"):
            python("export_spartacus.py", raw, self.dir / "grid/dem", self.dir / "spartacus-raw")
        else:
            warn_spartacus_window(self.dir / "spartacus-raw/spartacus.json", raw)
        finest = min(self.config["grid"]["unit_blocks"])
        labels = self.dir / f"units-{finest}/labels"
        cache = ROOT / "data/raw/era5land/nodes"
        # `[climate] reanalysis_lattice = [lat, lon]`: the nodes of the country model's coarse lattice
        # (docs/modules/country.md, 1.4) instead of every 0.1 degree node of the catchment.
        lattice = ["--lattice", ",".join(str(v) for v in c["reanalysis_lattice"])] if "reanalysis_lattice" in c else []
        python("era5land_points.py", labels, cache, "--dates", c["reanalysis_dates"], *lattice)
        if self.missing("era5land-raw/era5land.json"):
            python("export_era5land.py", cache, labels, self.dir / "era5land-raw", *lattice)
        o0, o1 = c["overlap_years"]
        # Coverage guard: `upstream-cli forcing` fails if a unit is covered by valid gridded cells
        # below this share and writes the coverage per unit to forcing.json (forcing.rs).
        min_coverage = c.get("min_gridded_coverage", DEFAULT_MIN_COVERAGE)
        rain_day = rain_day_start(self.config, self.country)
        for f in self.config["grid"]["unit_blocks"]:
            path = f"units-{f}/forcing/forcing.json"
            if self.missing(path) or self.forcing_stale(path) or rain_day_stale(self.dir / path, rain_day):
                run(CLI, "forcing", self.dir / f"units-{f}", "--gridded", self.dir / "spartacus-raw",
                    "--reanalysis", self.dir / "era5land-raw", "--out", self.dir / f"units-{f}/forcing",
                    "--overlap", f"{o0}-{o1}", "--min-coverage", min_coverage, "--rain-day-start", rain_day)
            # Also for packages kept from an earlier build: warn if they carry no coverage record.
            check_forcing_package(self.dir / f"units-{f}/forcing", min_coverage)
        # `[climate] homogenise_reference = <GeoSphere station id>`: relative homogenisation of the forcing
        # precipitation against that station (docs/modules/snow-glacier.md, "Homogenised precipitation"), for catchments
        # where the gridded network changed (Oetztal: SPARTACUS lost Vent in 1977 and gained stations in the
        # 1960s and 1970s). Runs on every build; the command starts again from the unadjusted precipitation.
        if "homogenise_reference" in c:
            station = int(c["homogenise_reference"])
            reference_dir = ROOT / "data/raw/geosphere-daily"
            python("geosphere_daily_download.py", reference_dir, "--station", station)
            g0 = c["gridded_years"][0]
            last_break = c.get("homogenise_last_break_year", 1990)
            for f in self.config["grid"]["unit_blocks"]:
                run(CLI, "homogenise", self.dir / f"units-{f}/forcing", "--reference",
                    reference_dir / f"{station}.csv", "--from-year", g0, "--last-break-year", last_break)

    def springs(self):
        rows = []
        for spring in self.config.get("springs", []):
            hzb = spring["hzb"]
            out = python("ehyd_series.py", ehyd_series_file("qu", "Quellschüttung-Tagesmittel", hzb),
                         self.dir / f"springs/{hzb}.csv", "--station-list",
                         ehyd_bundle("qu") / "messstellen_qu.csv", "--terrain", self.dir / "grid/dem")
            name = out.split(" HZB")[0].strip().splitlines()[-1]
            row, col = (int(v) for v in re.search(r"row (-?\d+) col (-?\d+)", out).groups())
            rows.append({"name": name, "row": row, "col": col, "csv": f"data/processed/{self.name}/springs/{hzb}.csv"})
        if rows:
            with open(self.dir / "springs/springs.csv", "w", newline="") as handle:
                writer = csv.DictWriter(handle, fieldnames=["name", "row", "col", "csv"])
                writer.writeheader()
                writer.writerows(rows)

    # --- irrigation step (water-use extensions; delimited block) ---------------------------------
    def irrigation(self):
        """Crop areas per unit from field-parcel data, then the irrigation demand run.

        Needs `sources.crops` in the country's region.toml (only "invekos" is implemented) and an
        `[irrigation_settings]` table (crop table, region table, parcel year, run years). Outputs
        go to data/processed/<catchment>/irrigation/ (see sim upstream-cli `irrigation units`).
        """
        source = self.country["sources"].get("crops")
        if source is None:
            print("no crop source in region.toml: irrigation step skipped")
            return
        if source != "invekos":
            raise SystemExit("only INVEKOS field parcels are implemented as crop source")
        s = self.country["irrigation_settings"]
        out = self.dir / "irrigation"
        self.window("irrigation", "crops")
        parcels = ROOT / f"data/raw/invekos/{self.name}-{s['parcel_year']}.geojson"
        if not parcels.exists() and self.missing("irrigation/crops.bin"):
            python("invekos_download.py", parcels, "--bbox", self.bbox(), "--year", s["parcel_year"])
        if self.missing("irrigation/crops.bin"):
            python("rasterize_crops.py", parcels, self.dir / "grid/dem", out / "crops")
        units = self.dir / f"units-{self.config['calibration']['units']}"
        y0, y1 = s["run_years"]
        run(CLI, "irrigation", "units", units, units / "forcing", self.dir / "discharge.csv", "0",
            "--latitude-raster", self.dir / "grid/dem_lat.bin", "--crops", ROOT / s["crop_table"],
            "--table", ROOT / s["region_table"], "--crop-raster", out / "crops", "--from", y0, "--to", y1,
            "--out", out)

    def glacier_bands(self, k: dict) -> pathlib.Path:
        """Band table of the calibration and the package: `glacier_bands` (path from the repository root, for
        a table built elsewhere), else the start inventory's table (`glacier_start_inventory`), else the RGI one."""
        if "glacier_bands" in k:
            return ROOT / k["glacier_bands"]
        if "glacier_start_inventory" in k:  # geometry of the inventory of that year (glaciers step)
            # On the surface of the inventory date with `glacier_start_surface = true`.
            suffix = "-surface" if k.get("glacier_start_surface") else ""
            return (self.dir / f"glaciers/inventory-{k['glacier_start_inventory']}{suffix}/units-{k['units']}"
                    / "glacier-bands.csv")
        return self.dir / f"glaciers/units-{k['units']}/glacier-bands.csv"

    def package_params(self) -> list:
        """`--params` of export_package: `[calibration] package_params` (path from the repository root) names a
        calibration kept in its own folder; default the calibration output in units-<n>/."""
        path = self.config.get("calibration", {}).get("package_params")
        return ["--params", ROOT / path] if path else []

    def calibrate(self):
        """DDS calibration (`upstream-cli basin --calibrate`). `--seeds` runs several seeds at once, each as variant
        `<variant>-s<seed>`, within the thread budget `--threads` (docs/modules/calibration.md): the seeds share the
        threads, and every run gets the same DDS batch (`--batch`, default the threads per run, rounded up), so a
        seed's result does not depend on how many seeds ran beside it."""
        seeds = self.seeds or [self.seed]
        if len(seeds) > 1 and not self.variant:
            raise SystemExit("--seeds needs --variant (each seed writes to <variant>-s<seed>)")
        plan = thread_plan(self.threads, len(seeds), self.batch)
        jobs = []
        for seed, threads in zip(seeds, plan.threads):
            variant = f"{self.variant}-s{seed}" if self.seeds else self.variant
            jobs.append((self.calibrate_args(seed, variant, threads, plan.batch), variant))
        texts = run_parallel([args for args, _ in jobs], plan.concurrent)
        for (_, variant), text in zip(jobs, texts):
            if variant:
                (self.dir / self.variant_root / variant / "log.txt").write_text(text)

    def calibrate_args(self, seed, variant, threads: int, batch: int) -> list:
        """Command line of one calibration run (seed, variant folder, threads and DDS batch)."""
        k = {**self.config["calibration"], **self.overrides}
        units = self.dir / f"units-{k['units']}"
        (c0, c1), (v0, v1) = k["calibration_years"], k["validation_years"]
        args = [CLI, "basin", units, units / "forcing", self.dir / "discharge.csv", "0",
                "--latitude-raster", self.dir / "grid/dem_lat.bin", "--groundwater", "1",
                "--cal", f"{c0}-{c1}", "--val", f"{v0}-{v1}",
                "--calibrate", k["evaluations"] if self.evaluations is None else self.evaluations,
                "--objective", k.get("objective", "kge")]
        soil_frost = k.get("soil_frost", False) if self.soil_frost is None else self.soil_frost
        if soil_frost:
            args += ["--soil-frost", "1"]
            # Frozen band in degrees C days (default 56 / 83 in the model): `soil_frost_band = [lo, hi]`.
            band = self.frost_band or k.get("soil_frost_band")
            if band:
                args += ["--frost-thresholds", f"{band[0]},{band[1]}"]
        # Layered soil (docs/modules/soil.md): `soil_layers = true` adds its calibrated block.
        if k.get("soil_layers"):
            args += ["--soil-layers", "1"]
            # Fixed share of saturation excess on the contributing area (docs/modules/soil.md), not calibrated.
            if "saturation_runoff_share" in k:
                args += ["--saturation-share", k["saturation_runoff_share"]]
        # River velocity growing with the upstream area above this reference, km2 (docs/modules/country.md, 1.3).
        if "velocity_reference_km2" in k:
            args += ["--velocity-reference-km2", k["velocity_reference_km2"]]
        # Reaches from this upstream area (km2) route by Muskingum-Cunge, and with `local_store` the runoff of a
        # routed reach's own catchment first passes its linear reservoir (docs/modules/river.md, "Channel routing").
        if "channel_routing_km2" in k:
            args += ["--channel-routing-km2", k["channel_routing_km2"]]
        if k.get("local_store"):
            args += ["--local-store", "1"]
        # CO2 stomatal effect on the reference evapotranspiration during calibration (observed series,
        # `pet_co2 = "regions/common/co2_observed.csv"`; docs/modules/climate-game.md).
        if k.get("pet_co2"):
            args += ["--pet-co2", ROOT / k["pet_co2"]]
        # The hourly step on every unit (docs/modules/subdaily.md, the game's model): `hourly` names the region's
        # cascade table; the parameters then fit the model the game runs.
        if k.get("hourly"):
            args += ["--hourly", ROOT / k["hourly"]]
        # Start values from a parameter file (with `--evaluations 0`: score that file unchanged).
        if k.get("params"):
            args += ["--params", ROOT / k["params"]]
        if seed is not None:
            args += ["--seed", seed]
        elif "seed" in k:
            args += ["--seed", k["seed"]]
        if threads > 1 or batch > 1:
            args += ["--threads", threads, "--batch", batch]
        if "pet" in k:  # reference evapotranspiration of the forcing package ("pm" default, or "hargreaves")
            args += ["--pet", k["pet"]]
        if "start_year" in k:  # first model year (the package starts earlier than the glacier start geometry)
            args += ["--from-year", k["start_year"]]
        if (self.dir / "grid/lithology.bin").exists():
            settings = self.country["lithology_settings"]
            args += ["--lithology", self.dir / "grid/lithology", "--karst-table", settings["karst_table"]]
            aquifer = self.country["sources"].get("aquifer", "lithology-table")
            if aquifer == "glhymps":
                args += ["--aquifer-raster", self.dir / "grid/glhymps"]
            elif "aquifer_table" in settings:
                args += ["--aquifer-table", settings["aquifer_table"]]
        if (self.dir / "springs/springs.csv").exists():
            args += ["--springs", self.dir / "springs/springs.csv"]
        bands = self.glacier_bands(k)
        if bands.exists() and k.get("glaciers", True):
            args += ["--glaciers", bands, "--params-out", units / "params-basin-karst-glacier.txt",
                     "--simulated", units / "simulated-glacier.csv"]
            if "glacier_model" in k:  # "radiation" (default) or "degree-day"
                args += ["--glacier-model", k["glacier_model"]]
            if k.get("glacier_firn"):  # surface type feedback (docs/modules/snow-glacier.md)
                args += ["--glacier-firn", "on"]
            # Radiation model options (docs/modules/snow-glacier.md): snow on the glacier melts by the
            # radiation model ("radiation") or a degree-day factor, terrain factor of the radiation per
            # band, initial thickness by slope ("slope") or the plastic profile, constant bare-ice albedo.
            if "glacier_snow_model" in k:
                args += ["--glacier-snow-model", k["glacier_snow_model"]]
            if k.get("glacier_terrain"):
                args += ["--glacier-terrain", "on"]
            if "glacier_thickness" in k:
                args += ["--glacier-thickness", k["glacier_thickness"]]
            if "glacier_ice_albedo" in k:
                args += ["--glacier-ice-albedo", k["glacier_ice_albedo"]]
            # A measured precipitation gradient of the glacier bands (per m), fixed instead of calibrated.
            if "glacier_precip_gradient" in k:
                args += ["--glacier-gradient", k["glacier_precip_gradient"]]
            # Observed bare-ice albedo per outline and year (`upstream-cli glacier albedo`, path
            # relative to the catchment folder) and the albedo-dependent snow melt.
            if k.get("glacier_albedo"):
                args += ["--glacier-albedo", self.dir / k["glacier_albedo"]]
                if "glacier_albedo_before" in k:
                    args += ["--glacier-albedo-before", k["glacier_albedo_before"]]
                if "glacier_albedo_weight" in k:
                    args += ["--glacier-albedo-weight", k["glacier_albedo_weight"]]
            if k.get("glacier_snow_albedo"):
                args += ["--glacier-snow-albedo", k["glacier_snow_albedo"]]
                if "glacier_snow_albedo_days" in k:  # e-folding time of the snow albedo decay
                    args += ["--glacier-snow-albedo-days", k["glacier_snow_albedo_days"]]
            if "glacier_balance" in k:
                names = k["glacier_balance"] if isinstance(k["glacier_balance"], list) else [k["glacier_balance"]]
                args += ["--glacier-balance",
                         ",".join(str(self.dir / f"glaciers/validation/{n}-balance.csv") for n in names)]
                # Compare a series with the outline of its glacier, not with the mean of all glaciers.
                outlines = [f"{s['name']}-balance={s['outline']}" for s in self.config.get("glacier_balance", [])
                            if "outline" in s]
                if outlines:
                    args += ["--balance-outlines", ",".join(outlines)]
        if (self.dir / "waterbodies/waterbodies.csv").exists():
            args += ["--waterbodies", self.dir / "waterbodies/waterbodies.csv",
                     "--waterbody-series", self.dir / "waterbodies/series.csv"]
        if (self.dir / "boundaries/boundaries.csv").exists():
            args += ["--boundaries", self.dir / "boundaries/boundaries.csv"]
        if variant:
            out = self.dir / self.variant_root / variant
            out.mkdir(parents=True, exist_ok=True)
            for flag, name in (("--params-out", "params.txt"), ("--simulated", "simulated.csv"),
                               ("--waterbody-series", "series.csv")):
                if flag in args:
                    args[args.index(flag) + 1] = out / name
                elif flag != "--waterbody-series":
                    args += [flag, out / name]
        return args


    def emissions(self):
        """World baselines and the country's emissions history for the climate of the game.

        Shared by all catchments: `data/processed/emissions/world_<scenario>.csv` for each scenario
        of `[scenario] available` in regions/common/climate_game.toml and `country_<iso3>.csv` for the
        `[emissions] iso3` of the region's region.toml, so another country changes only that code.
        Python downloads the raw files (RCMIP, PRIMAP-hist, checksummed, `emissions_download.py`);
        the splice and the unit conversions are `upstream-cli climate emissions`.
        """
        iso3 = self.country["emissions"]["iso3"]
        game = tomllib.loads((ROOT / "regions/common/climate_game.toml").read_text())
        scenarios = game["scenario"]["available"]
        out = ROOT / "data/processed/emissions"
        wanted = [out / f"world_{s}.csv" for s in scenarios] + [out / f"country_{iso3}.csv"]
        if not self.force and all(p.exists() for p in wanted):
            print(f"emissions: {len(wanted)} tables present in {out}")
            return
        python("emissions_download.py")
        raw = ROOT / "data/raw/emissions"
        run(CLI, "climate", "emissions",
            "--rcmip-emissions", raw / "rcmip/rcmip-emissions-annual-means-v4-0-0.csv",
            "--rcmip-forcing", raw / "rcmip/rcmip-radiative-forcing-annual-means-v4-0-0.csv",
            "--primap", raw / "primap-hist/Guetschow_et_al_2025-PRIMAP-hist_v2.6.1_final_13-Mar-2025.csv",
            "--scenarios", ",".join(scenarios), "--country", iso3, "--out", out)

    def display(self):
        """Game package: display terrain from the unit labels plus the simulation inputs."""
        units = self.config["calibration"]["units"]
        finest = min(self.config["grid"]["unit_blocks"])
        # A package outside data/export/<name> (--out) gets its own display mask folder, so that the
        # shared one of the default package is not rewritten.
        catchment = self.dir / "display" / "catchment" if self.out is None else self.dir / "display" / self.out.name / "catchment"
        python("labels_to_catchment.py", self.dir / "dem.tif", self.dir / f"units-{finest}/labels",
               self.dir / f"units-{units}/units.csv", catchment)
        out = self.out or ROOT / "data/export" / self.name
        out.mkdir(parents=True, exist_ok=True)
        # The manifest is rebuilt from scratch: every exporter adds its section (package_manifest.rs).
        (out / MANIFEST).unlink(missing_ok=True)
        started = time.time()
        python("terrain_export.py", self.dir / "dem.tif", catchment, out)
        border_inputs = display_borders(out, self.country)
        terrain_outputs = files_written_since(out, started)
        display_inputs = [self.config_path, ROOT / "regions" / self.config["country"] / "region.toml",
                          self.dir / "dem.tif", self.dir / f"units-{finest}/labels.bin",
                          self.dir / f"units-{finest}/labels.json", self.dir / f"units-{units}/units.csv",
                          *border_inputs]
        settings = self.country["lithology_settings"]
        extra = ["--aquifer-table", settings["aquifer_table"]] if "aquifer_table" in settings else []
        run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_package", "--",
            "--catchment", self.dir, "--karst-table", settings["karst_table"], *extra,
            "--units", units, "--out", out, *self.package_params())
        water_use = ROOT / "regions" / self.config["country"] / "water_use.toml"
        if water_use.exists() and (self.dir / "population").exists():
            run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_demand", "--",
                "--catchment", self.dir, "--water-use", water_use, "--units", units, "--out", out)
        # Climate of the game (docs/modules/climate-game.md): patterns (the monthly ensemble when the
        # catchment has it), the heavy-day share per unit and month and the land parameters per unit
        # (both derived from the package just written), scenario, weather generator.
        if (self.dir / "climate/patterns.csv").exists():
            run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_climate", "--",
                "--catchment", self.dir, "--regions", ROOT / "regions", "--region", self.config["country"],
                "--emissions", ROOT / "data/processed/emissions",
                "--out", out)
        else:
            print("display: no climate/patterns.csv, the package gets no climate (run the steps climate_patterns and weather)")
        self.display_landscape(units, out)
        self.display_sites(out)
        record_display(out, self.config_path, display_inputs, terrain_outputs)
        table = self.dir / "flood" / f"units-{units}" / "exposure.csv"
        if table.exists():
            install_flood_maps(out, table, self.config["country"])
        if "economy" in self.country["sources"]:
            install_economy(out, self.config["country"])
        if "transport" in self.country["sources"]:
            install_transport(out, self.config["country"])
        if "avalanche" in self.country["sources"]:
            install_avalanche(out, self.config["country"], self.dir / f"units-{units}", self.dir / "era5land-raw", self.dir / "avalanche")
        # The flood record ships with the package, written last: its key covers the size and
        # modification time of every package file (sim/upstream-godot/src/flood_cache.rs). The game
        # only reads it; with another library build it keeps its own record in the user cache.
        if (out / "demand").exists():
            run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_flood_cache", "--",
                "--out", out, "--regions", ROOT / "regions", "--region", self.config["country"])

    def flood(self):
        """Flood maps per unit for the flood damage of the game (docs/modules/flood-maps.md, `flood_exposure`). The
        display step puts the table into the package; when the package exists already, this step puts it there and
        ships the flood record again (its key covers every package file)."""
        units = self.config["calibration"]["units"]
        table = flood_exposure(self.dir, self.dir / f"units-{units}", self.config["country"], self.force)
        out = self.out or ROOT / "data/export" / self.name
        if table is not None and (out / MANIFEST).exists():
            install_flood_maps(out, table, self.config["country"])
            ship_flood_record(out, self.config["country"])

    def wetlands(self):
        """Wetland extent per unit for the wetland layer of the game (docs/modules/wetlands.md).

        Runs for every catchment unless its TOML has `[wetlands] enabled = false`. Writes per unit
        block in `wetlands/units-<n>/`:
        - `present.csv`: the present extent, the cells of the codes `present_codes` of the
          land-cover raster `present_raster` of the country's `[wetlands]` table (Austria: CORINE
          1990 classes 411 and 412); a header-only table when the raster is missing;
        - `potential.csv`: the restoration potential, GLWD v2 wetland classes (`glwd_classes`)
          without the GLWD cells that overlap a modelled lake or reservoir (mask from
          `wetland_rasters.py lakes` when the catchment has water bodies);
        - `glwd2.csv`: GLWD v2 without the lake mask (the table of the validation runs).
        GLWD v2 (CC BY 4.0) is downloaded once to data/raw/wetlands/glwd2/. The shares are
        computed by `upstream-cli wetlands extent` (Rust). Existing tables are kept unless --force.
        """
        cfg = self.config.get("wetlands", {})
        if not cfg.get("enabled", True):
            print("wetlands: disabled for this catchment ([wetlands] enabled = false)")
            return
        if cfg.get("source", "glwd2") != "glwd2":
            raise SystemExit("only source = 'glwd2' is implemented for wetlands")
        c = self.country.get("wetlands")
        if not c:
            print("wetlands: the country has no [wetlands] table, skipped")
            return
        raw = ROOT / "data/raw/wetlands/glwd2"
        archive = raw / "GLWD_v2_0_area_by_class_ha_tif.zip"
        if not archive.exists():
            raw.mkdir(parents=True, exist_ok=True)
            run("curl", "-sSL", "-m", "3600", "-o", archive, c["glwd_url"])
        out = self.dir / "wetlands"
        out.mkdir(exist_ok=True)
        classes = [int(k) for k in c["glwd_classes"]]
        if self.missing(*[f"wetlands/glwd2-class-{k:02d}.bin" for k in classes[:1]]):
            python("wetland_rasters.py", "glwd", self.dir / "grid/dem", out / "glwd2", archive, *classes)
        rasters = ",".join(str(p.with_suffix("")) for p in sorted(out.glob("glwd2-class-*.bin")))
        bodies = self.dir / "waterbodies/waterbodies.csv"
        candidates = self.dir / "waterbodies/candidates.csv"
        exclude = []
        if bodies.exists() and candidates.exists():
            if self.missing("wetlands/glwd2-lakes.bin"):
                python("wetland_rasters.py", "lakes", self.dir / "grid/dem", out / "glwd2", archive, bodies, candidates)
            exclude = ["--exclude", out / "glwd2-lakes"]
        present = self.wetland_present_raster(out)
        for f in self.config["grid"]["unit_blocks"]:
            units = self.dir / f"units-{f}"
            jobs = [("glwd2.csv", ["--pct", rasters]), ("potential.csv", ["--pct", rasters, *exclude])]
            # Peat soils: the GLWD v2 peatland classes (22 to 25: boreal and temperate, forested and not;
            # docs/modules/land-levers.md), in their own folder peat/units-<n>/.
            peat = ",".join(str(out / f"glwd2-class-{k:02d}") for k in (22, 23, 24, 25)
                            if (out / f"glwd2-class-{k:02d}.bin").exists())
            peat_table = self.dir / f"peat/units-{f}/peat.csv"
            if peat and (self.force or not peat_table.exists()):
                peat_table.parent.mkdir(parents=True, exist_ok=True)
                peat_table.unlink(missing_ok=True)
                run(CLI, "wetlands", "extent", units, "--pct", peat, "--out", peat_table)
            if present is not None:
                codes = ",".join(str(k) for k in c["present_codes"])
                jobs.append(("present.csv", ["--code", f"{present}:{codes}"]))
            for name, args in jobs:
                table = out / f"units-{f}/{name}"
                if table.exists() and not self.force:
                    print(f"wetlands: {table} present")
                    continue
                if table.exists():
                    table.unlink()
                run(CLI, "wetlands", "extent", units, *args, "--out", table)
            if present is None:
                table = out / f"units-{f}/present.csv"
                table.parent.mkdir(parents=True, exist_ok=True)
                if not table.exists():
                    table.write_text("unit,share,wetland_km2,source\n")

    def sediment(self):
        """Soil erosion factors (docs/modules/sediment.md): the SoilGrids 2.0 topsoil (CC BY 4.0) on the
        terrain grid (`soilgrids_rasters.py`, format conversion), then per unit block
        `upstream-cli sediment prepare` (K, LS, connectivity and delivery ratio per unit and land-cover
        group, the gradient of the main channel, the lithology supply factor, the run-of-river
        impoundments (`impoundments_units.py`) and the boundary-inflow ratings; Rust)
        with the present land-cover raster of the landcover step (converted into sediment/ if that step
        has not run). The region's `[sediment]` table names the lithology factors and the ratings."""
        if not self.config.get("sediment", {}).get("enabled", True):
            print("sediment: disabled for this catchment ([sediment] enabled = false)")
            return
        settings = self.country.get("sediment", {})
        source = self.country.get("sources", {}).get("landcover_present", "esa-worldcover")
        year = self.country.get("landcover", {}).get("present_year", 2021)
        raster = self.dir / f"landcover/{source}-{year}"
        if not raster.with_suffix(".bin").exists():
            raster = self.dir / f"sediment/landcover/{source}-{year}"
            if not raster.with_suffix(".bin").exists():
                if source != "esa-worldcover":
                    print(f"sediment: no land-cover raster for {source} (run the landcover step), skipped")
                    return
                python("landcover_rasters.py", "worldcover", self.dir / "grid/dem", raster, "--year", year)
        soil = self.dir / "sediment/soilgrids"
        python("soilgrids_rasters.py", self.dir / "grid/dem", soil)
        classes = ROOT / self.country.get("landcover", {}).get("table", "regions/common/landcover.toml")
        params = ROOT / settings.get("table", "regions/common/sediment.toml")
        extra = []
        if "lithology_table" in settings and (self.dir / "grid/lithology.bin").exists():
            extra += ["--lithology", self.dir / "grid/lithology", "--lithology-table", ROOT / settings["lithology_table"]]
        boundaries = self.dir / "boundaries/boundaries.csv"
        if "boundary_ratings" in settings and boundaries.exists():
            extra += ["--boundaries", boundaries, "--boundary-ratings", ROOT / settings["boundary_ratings"]]
        for f in self.config["grid"]["unit_blocks"]:
            out = self.dir / f"sediment/units-{f}"
            if (out / "units.csv").exists() and not self.force:
                print(f"sediment: {out}/units.csv present")
                continue
            impounded = []
            if "impoundments" in settings:
                table = out / "impoundments.csv"
                volumes = ["--volumes", ROOT / settings["impoundment_volumes"]] if "impoundment_volumes" in settings else []
                python("impoundments_units.py", ROOT / settings["impoundments"], self.dir / f"units-{f}", table, *volumes)
                impounded = ["--impoundments", table]
            run(CLI, "sediment", "prepare", "--dem", self.dir / "grid/dem", "--units", self.dir / f"units-{f}",
                "--landcover", raster, "--map", ROOT / f"regions/common/landcover_map_{source}.csv",
                "--classes", classes, "--soil", soil, "--params", params, *extra, *impounded, "--out", out)

    def wetland_present_raster(self, out):
        """Prefix of the land-cover raster of the present wetland extent (`present_raster` of the
        country's [wetlands] table): from the landcover step, else converted into wetlands/ from the
        downloaded survey (CORINE of Austria); None when the country names none or it is missing."""
        name = self.country["wetlands"].get("present_raster")
        if not name:
            return None
        for folder in (self.dir / "landcover", out):
            if (folder / f"{name}.bin").exists():
                return folder / name
        match = re.fullmatch(r"corine-at-(\d{4})", name)
        folder = ROOT / "data/raw/corine-at" / f"x{match.group(1)}" if match else None
        if folder is None or not folder.is_dir():
            print(f"wetlands: no raster {name} (run the landcover step); the present extent is empty")
            return None
        python("landcover_rasters.py", "corine-at", self.dir / "grid/dem", out / name, next(folder.glob("*.shp")))
        return out / name

    def display_sites(self, out):
        """Settlements and industrial sites of the map (docs/modules/sites.md): the candidate list
        of CORINE class 121 polygons (survey years of `[landcover] change_years` when their
        shapefiles are present) and HydroWASTE plants is converted by `industry_download.py`; the
        clustering of the population into settlements and the selection and sizing of the sites is
        `export_sites` (Rust), which writes `landscape/settlements.csv` and `industry.csv`."""
        population = self.dir / "population/population.json"
        if not population.exists():
            print("display: no population/, the package gets no settlements")
            return
        candidates = self.dir / "sites/industry-candidates.csv"
        history_args, history_export = site_history(self.config["country"], self.dir)
        eprtr = eprtr_for_sites(self.country)
        if self.force or not candidates_current(candidates, history_args, eprtr):
            args = [population, candidates, *history_args]
            corine = [ROOT / "data/raw/corine-at" / f"x{y}" for y in self.country.get("landcover", {}).get("change_years", [])]
            corine = [str(c) for c in corine if c.is_dir()]
            if corine:
                args += ["--corine", ",".join(corine)]
            plants = ROOT / "data/raw/hydrowaste/v10/HydroWASTE_v10.csv"
            q = self.country.get("quality", {})
            if self.country["sources"].get("wastewater_plants") == "hydrowaste" and plants.exists():
                args += ["--hydrowaste", plants, "--country", q["hydrowaste_iso3"]]
            if eprtr is not None:
                args += ["--eprtr", eprtr]
            python("industry_download.py", *args)
        # The reported releases give the sites of the facilities their load (sites_export.rs, "Reported releases").
        run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_sites", "--",
            "--catchment", self.dir, "--out", out, "--params", ROOT / "regions/common/sites.toml",
            "--industry", candidates, *history_export, *(["--eprtr", eprtr] if eprtr is not None else []))

    def display_landscape(self, units, out):
        """Landscape and supply inputs of the package (land cover shares per unit and year, water
        bodies with construction years, glacier bands, boundary inflows, quality loads and plants,
        irrigation fields): `export_landscape` copies what the catchment has into `<out>/landscape/`
        and skips the rest. The tables of the region are passed in, nothing is region specific."""
        args = ["--catchment", self.dir, "--units", units, "--out", out]
        k = self.config.get("calibration", {})
        if "glacier_start_inventory" in k or "glacier_bands" in k:
            # the game starts from the geometry the glacier parameters were calibrated on
            bands = self.glacier_bands({**k, "units": units})
            if bands.exists():
                args += ["--glacier-bands", bands]
        landcover = self.country.get("landcover", {})
        if "table" in landcover:
            args += ["--landcover-table", ROOT / landcover["table"]]
        co2 = ROOT / "regions/common/co2_observed.csv"
        if co2.exists():
            args += ["--co2", co2]
        quality = self.country.get("quality", {})
        if "table" in quality:
            args += ["--quality-common", ROOT / "regions/common/quality.toml", "--quality-region", ROOT / quality["table"]]
        irrigation = self.country.get("irrigation_settings", {})
        if "crop_table" in irrigation:
            args += ["--irrigation-crops", ROOT / irrigation["crop_table"],
                     "--irrigation-region", ROOT / irrigation["region_table"]]
        # Wetland layer: present extent and restoration potential of the wetlands step; the package
        # gets the layer when the catchment has any wetland area (export_landscape decides).
        wet = self.dir / f"wetlands/units-{units}"
        if self.config.get("wetlands", {}).get("enabled", True) and (wet / "present.csv").exists():
            args += ["--wetlands", wet / "present.csv", "--wetland-params", ROOT / "regions/common/wetlands.toml"]
            if (wet / "potential.csv").exists():
                args += ["--wetland-potential", wet / "potential.csv"]
            peat = self.dir / f"peat/units-{units}/peat.csv"
            if peat.exists():
                args += ["--wetland-peat", peat]
        # Sediment layer: the factors of the sediment step and the parameter table.
        if (self.dir / f"sediment/units-{units}/units.csv").exists():
            table = self.country.get("sediment", {}).get("table", "regions/common/sediment.toml")
            args += ["--sediment-params", ROOT / table]
        run("cargo", "run", "-q", "--release", "-p", "upstream-godot", "--bin", "export_landscape", "--", *args)

    def climate_patterns(self):
        """Pattern scaling coefficients per month from CMIP6 (climate layer, docs/modules/climate-layer.md).

        The model runs come from the source named in the region's `[climate_patterns]` table
        (`isimip3b`: bias-adjusted, CC0, via the ISIMIP files API, queued on the server, so a run
        may need repeating until all jobs are finished; `cmip6-pangeo`: raw CMIP6 from the Pangeo
        archive). Python only downloads and converts; the fit is `upstream-cli climate patterns`.
        The global temperature record is regions/common/gmt_observed.csv (HadCRUT5).
        """
        cfg = self.country["climate_patterns"]
        s, w, n, e = self.config["bbox"]
        m = cfg["margin_deg"]
        box = f"{s - m},{w - m},{n + m},{e + m}"
        out = self.dir / "climate"
        donor = self.config.get("climate_patterns_from")
        if not self.missing("climate/patterns.csv"):
            if cfg.get("precipitation_source") == "euro-cordex":
                if donor:
                    self.regional_patterns_from_donor(donor, out)
                else:
                    self.climate_patterns_regional(cfg, out)
            return
        if donor:
            # A catchment inside the box of another one (for example the upper Ybbs inside the
            # box of Greimpersdorf) fits its patterns from the same model cut-outs.
            data = ROOT / "data/processed" / donor / "climate/cmip6"
            if not data.is_dir():
                raise SystemExit(f"climate_patterns_from = {donor!r}: run its climate_patterns step first")
            run(CLI, "climate", "patterns", "--data", data, "--out", out / "patterns.csv",
                "--base", cfg.get("baseline_years", "1985-2014"))
            monthly = ROOT / "data/processed" / donor / "climate/patterns-monthly.csv"
            if cfg.get("monthly_ensemble") and monthly.exists() and not (out / "patterns-monthly.csv").exists():
                shutil.copyfile(monthly, out / "patterns-monthly.csv")  # same model cut-outs, same fit
            if cfg.get("precipitation_source", "cmip6") == "euro-cordex":
                self.regional_patterns_from_donor(donor, out)
            return
        gmt = ROOT / "regions/common/gmt_observed.csv"
        if not gmt.exists():
            python("hadcrut_download.py", gmt)
        raw = ROOT / "data/raw" / cfg["source"] / self.name
        if cfg["source"] == "isimip3b":
            python("isimip_download.py", raw, "--bbox", box)
        elif cfg["source"] == "cmip6-pangeo":
            run("uv", "run", "-q", "--project", "pipeline", "--with", "zarr", "--with", "fsspec", "--with", "aiohttp",
                "--with", "requests", "--with", "dask", "--with", "cftime", "python", "-I",
                "pipeline/cmip6_pangeo_download.py", raw, "--bbox", box)
        else:
            raise SystemExit(f"unknown climate_patterns source {cfg['source']!r}")
        run("uv", "run", "-q", "--project", "pipeline", "--with", "cftime", "python", "-I",
            "pipeline/export_climate_patterns.py", raw, out / "cmip6")
        if not (out / "cmip6").is_dir() or not any((out / "cmip6").glob("*/ssp*")):
            raise SystemExit("climate_patterns: model runs not complete yet (downloads queued); rerun later")
        run(CLI, "climate", "patterns", "--data", out / "cmip6", "--out", out / "patterns.csv",
            "--base", cfg.get("baseline_years", "1985-2014"))
        if cfg.get("monthly_ensemble") and (out / "patterns.csv").exists() and not (out / "patterns-monthly.csv").exists():
            # Larger ensemble of monthly CMIP6 output (Pangeo, table Amon): totals, temperatures, humidity,
            # radiation and wind from it, the heavy/light split from the daily models above.
            monthly = ROOT / "data/raw/cmip6-pangeo-monthly" / self.name
            run("uv", "run", "-q", "--project", "pipeline", "--with", "zarr", "--with", "fsspec", "--with", "aiohttp",
                "--with", "requests", "--with", "dask", "--with", "cftime", "python", "-I",
                "pipeline/cmip6_pangeo_monthly.py", monthly, "--bbox", f"{s},{w},{n},{e}")
            run(CLI, "climate", "patterns-monthly", "--data", monthly, "--daily", out / "patterns.csv",
                "--out", out / "patterns-monthly.csv", "--base", cfg.get("baseline_years", "1985-2014"))
        if cfg.get("precipitation_source") == "euro-cordex":
            self.climate_patterns_regional(cfg, out)

    def regional_patterns_from_donor(self, donor, out):
        """Copies the donor catchment's regional-precipitation patterns (`climate_patterns_from`): the
        catchment lies inside the donor's box, so the regional runs and the fit are the same."""
        regional = ROOT / "data/processed" / donor / "climate/patterns-monthly-cordex.csv"
        if not regional.exists():
            raise SystemExit(f"climate_patterns_from = {donor!r}: run its climate_patterns step first "
                             "(patterns-monthly-cordex.csv is missing)")
        if not (out / "patterns-monthly-cordex.csv").exists():
            shutil.copyfile(regional, out / "patterns-monthly-cordex.csv")

    def climate_patterns_regional(self, cfg, out):
        """Precipitation patterns from regional climate models (EURO-CORDEX, EUR-11), `precipitation_source =
        "euro-cordex"` of `[climate_patterns]` (docs/modules/climate-layer.md).

        Downloads monthly precipitation and temperature of the box and the global mean temperature of the
        driving model (`cordex_download.py`, ESGF), converts them (`cordex_convert.py`) and fits the regional
        total-precipitation sensitivity (`upstream-cli climate patterns-regional`), which replaces the global
        models' one in a copy of `patterns-monthly.csv` (`patterns-monthly-cordex.csv`; temperature, humidity,
        radiation and wind stay with the CMIP6 patterns). The CMIP6 files are not touched: the game reads the
        regional file when the region's config asks for it.
        """
        target = out / "patterns-monthly-cordex.csv"
        base = out / "patterns-monthly.csv" if (out / "patterns-monthly.csv").exists() else out / "patterns.csv"
        if target.exists() or not base.exists():
            return
        s, w, n, e = self.config["bbox"]
        box = f"{s},{w},{n},{e}"
        # A country model sets its own folder (`cordex_raw`): the cut-outs hold only the cells of the box they were
        # made for.
        raw = getattr(self, "cordex_raw", ROOT / "data/raw/euro-cordex")
        converted = self.dir / "cordex"
        with_libs = ["uv", "run", "-q", "--project", "pipeline", "--with", "netcdf4", "--with", "cftime", "python", "-I"]
        # The download completes what is missing; when the ESGF does not answer, the fit goes on with the runs on disk
        # (cordex_convert.py takes the complete ones) and the download is repeated another time.
        try:
            run(*with_libs, "pipeline/cordex_download.py", raw, "--bbox", box)
        except SystemExit as failed:
            print(f"climate_patterns: EURO-CORDEX download incomplete ({failed}); fitting the runs on disk", flush=True)
        run(*with_libs, "pipeline/cordex_convert.py", raw, converted, "--bbox", box,
            "--margin", cfg.get("regional_margin_deg", 0.25))
        run(CLI, "climate", "patterns-regional", "--data", converted, "--table", base, "--out", target,
            "--regional-out", out / "patterns-cordex-regional.csv", "--base", cfg.get("baseline_years", "1985-2014"))

    def weather(self):
        """Trains the weather generator on the unit forcing (module 9, docs/modules/weather-generator.md).

        `data/processed/<catchment>/weather/generator.bin` (compact binary form) carries every
        region-specific number of the generator; the game package takes it (`export_climate`) to
        continue the campaign after the end of the record. An older fit's `weather/params.txt`
        (text) is accepted too and converted at export. Training starts in the year of
        `gridded_from` of the forcing package.
        """
        units = self.config["calibration"]["units"]
        if not (self.missing("weather/generator.bin") and self.missing("weather/params.txt")):
            return
        run(CLI, "weather", "fit", self.dir / f"units-{units}/forcing", "--out", self.dir / "weather")

    def wells(self):
        """Groundwater monitoring wells next to the catchment (monthly heads), for the valley aquifer."""
        if self.country["sources"].get("groundwater_wells") != "ehyd":
            raise SystemExit("only eHYD groundwater wells are implemented")
        w = self.config.get("wells", {})
        units = self.config["calibration"]["units"]
        if self.missing("modflow/wells/wells.csv"):
            python("ehyd_wells.py", ehyd_bundle("gw"), self.dir / "grid/dem", self.dir / f"units-{units}/labels",
                   self.dir / "modflow/wells", "--buffer-m", w.get("buffer_m", 3000),
                   "--min-years", w.get("min_years", 15))

    def modflow(self):
        """MODFLOW 6 valley aquifer: calibrate against the wells, then validate year by year."""
        settings = self.country["lithology_settings"]
        m = self.config.get("modflow_run", {})
        mf6_binary()
        config = ROOT / "regions" / self.config["country"] / "catchments" / f"{self.name}.toml"
        base = [CLI, "modflow", self.dir]
        common = ["--units", self.config["calibration"]["units"], "--karst-table", settings["karst_table"],
                  "--aquifer-table", settings["aquifer_table"], "--valley-class", settings["valley_fill_class"],
                  "--settings", f"regions/common/modflow.toml,{config}"]
        c0, c1 = m.get("calibration_years", [1980, 2000])
        v0, v1 = m.get("validation_years", [2001, 2023])
        if m.get("evaluations", 0) and self.missing("modflow/params-modflow.txt"):
            run(*base, "calibrate", *common, "--calibrate", m["evaluations"], "--cal", f"{c0}-{c1}")
        run(*base, "validate", *common, "--cal", f"{c0}-{c1}", "--val", f"{v0}-{v1}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("config", type=pathlib.Path)
    parser.add_argument("--steps", default=",".join(STEPS))
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--variant", help="write calibration outputs to <catchment>/frost/<variant>/")
    parser.add_argument("--soil-frost", type=int, choices=[0, 1], help="override [calibration] soil_frost")
    parser.add_argument("--evaluations", type=int, help="override [calibration] evaluations")
    parser.add_argument("--variant-root", default="frost",
                        help="folder of --variant under the catchment (default frost; albedo/runs for the albedo variants)")
    parser.add_argument("--set", action="append", default=[], metavar="KEY=VALUE",
                        help="override a [calibration] key (TOML value, else a string)")
    parser.add_argument("--seed", type=int, help="override [calibration] seed")
    parser.add_argument("--seeds", help="calibrate: run these seeds at once (comma-separated), each as <variant>-s<seed>")
    parser.add_argument("--threads", type=int, default=1,
                        help="calibrate: threads of the step, shared by the seeds (default 1: sequential DDS)")
    parser.add_argument("--batch", type=int,
                        help="calibrate: DDS candidates in flight per run (default: the threads per run); the result "
                             "depends on the seed and the batch, not on the threads")
    parser.add_argument("--frost-band", help="override [calibration] soil_frost_band, as LO,HI")
    parser.add_argument("--out", type=pathlib.Path,
                        help="package directory of the display step (default data/export/<catchment name>)")
    args = parser.parse_args()
    steps = args.steps.split(",")
    unknown = set(steps) - set(STEPS) - set(OPTIONAL_STEPS)
    if unknown:
        raise SystemExit(f"unknown steps: {sorted(unknown)}")
    run("cargo", "build", "-q", "--release", "-p", "upstream-cli")
    catchment = Catchment(args.config, args.force)
    if args.out:
        catchment.out = pathlib.Path(os.path.abspath(args.out))
    catchment.variant, catchment.soil_frost, catchment.evaluations = args.variant, args.soil_frost, args.evaluations
    catchment.variant_root = args.variant_root
    for item in args.set:
        key, _, value = item.partition("=")
        try:
            catchment.overrides[key] = tomllib.loads(f"v = {value}")["v"]
        except tomllib.TOMLDecodeError:
            catchment.overrides[key] = value
    catchment.seed = args.seed
    catchment.threads, catchment.batch = args.threads, args.batch
    if args.seeds:
        if args.seed is not None:
            raise SystemExit("use either --seed or --seeds")
        catchment.seeds = [int(v) for v in args.seeds.split(",")]
    catchment.frost_band = [float(v) for v in args.frost_band.split(",")] if args.frost_band else None
    # The optional steps feed the display step (patterns, weather generator, quality), so
    # they run before it when both are requested.
    at = STEPS.index("display")
    for step in STEPS[:at] + OPTIONAL_STEPS + STEPS[at:]:
        if step in steps:
            print(f"== {catchment.name}: {step}", flush=True)
            getattr(catchment, step)()


if __name__ == "__main__":
    main()
