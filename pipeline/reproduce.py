"""Reproduce the setup from a fresh clone (docs/reproduce.md): build, data, catchments, country, packages, checks.

Run through scripts/setup.sh (which checks the toolchains first) or directly:

    uv run --project pipeline python -I pipeline/reproduce.py [--list] [--steps a,b] [--from STEP] [--quick]
                                                              [--threads N] [--force STEP]

Every step is resumable: it records `data/.reproduce/<step>.done` when it finishes and is skipped afterwards (`--force
STEP` reruns it); the steps it calls keep their own outputs (`build_region.py` and `build_country.py` skip existing
files). `--list` prints the steps with their disk and time estimates.

`--quick` reuses an existing data folder instead of downloading: set `UPSTREAM_DATA_CACHE` to a folder holding `raw/`,
`processed/` and `export/` (for example the `data/` of another checkout). The quick path links `data/raw` and every entry
of `data/processed` to the cache (read only), copies the small game packages of `export/` and runs the build and the
checks; it never writes into the cache.

Godot runs only headless or under xvfb, without a Wayland display, one at a time and inside `timeout` (step check).

Calibrations are not rerun by default: the selected parameter sets are committed under `regions/<region>/params/`
(step `params` copies them to where the pipeline expects them). `--recalibrate` runs the recorded calibrations instead
(hours of compute per catchment, a day for the country zones), with the recorded seeds and DDS batch.
"""

import argparse
import dataclasses
import os
import pathlib
import shutil
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
STATE = ROOT / "data" / ".reproduce"
REGION = "austria"
PARAMS = ROOT / "regions" / REGION / "params"
# The game packages and the country (regions/austria/catchments/<name>.toml, regions/austria/country.toml).
# Greimpersdorf first: Opponitz takes its land-cover and irrigation windows and its climate patterns from it
# (`raster_window`, `climate_patterns_from`).
PACKAGES = ["ybbs-greimpersdorf", "ybbs-opponitz", "oetztaler-ache-tumpen"]
COUNTRY = ROOT / "regions" / REGION / "country.toml"
# The finer map (5 km units, package austria-5km): same domain, donors and zones; its own folder and package.
COUNTRY_5KM = ROOT / "regions" / REGION / "country-5km.toml"
# Steps of build_region.py for a game package with committed parameters: the default list without `calibrate`
# (and without the MODFLOW comparison `wells`/`modflow`, a validation), plus the optional `quality`, `weather` and
# `climate_patterns` whose outputs the package carries.
CATCHMENT_STEPS = ["gauges", "terrain", "lithology", "hydrogeology", "network", "glaciers", "population", "landcover",
                   "moisture", "energy", "loads", "climate", "springs", "irrigation", "waterbodies", "hydropower", "ecology",
                   "boundaries", "emissions", "wetlands", "sediment", "quality", "climate_patterns", "weather",
                   "flood", "display"]
# Recorded calibration of the game packages (docs/modules/calibration.md, "Hourly step"): three DDS seeds of the layered
# soil with the hourly step on every unit (`hourly` of the catchment table), batch 4, the best calibration objective
# kept (params-source.txt of regions/austria/params/catchments/<name>). The Oetztal keeps its daily glacier recipe.
CALIBRATION = ["--steps", "calibrate", "--variant-root", "hourly", "--variant", "package", "--seeds", "1,2,3",
               "--batch", "4", "--set", "soil_layers=1"]
# Steps of build_country.py with committed zone and seed selections: without `zones` and `seeds` (`sets` skips itself while the
# committed tables of the regional adjustment exist).
COUNTRY_STEPS = ["terrain", "network", "links", "glaciers", "gauges", "climate", "homogenise", "boundaries", "waterbodies", "supply",
                 "regionalise", "glacier_balance", "sets", "validate", "population", "energy", "landcover", "moisture", "hydropower", "loads",
                 "irrigation", "wetlands", "sediment", "ecology", "climate_patterns", "weather", "flood",
                 "economy", "transport", "avalanche", "display"]


@dataclasses.dataclass
class Step:
    name: str
    doc: str
    disk_gb: float
    hours: float
    quick: bool  # part of the --quick path


def run(*cmd, env=None) -> None:
    printable = " ".join(str(c) for c in cmd)
    print(f"$ {printable}", flush=True)
    result = subprocess.run([str(c) for c in cmd], cwd=ROOT, env=env, check=False)
    if result.returncode != 0:
        raise SystemExit(f"failed: {printable}")


def python(script: str, *args) -> None:
    run("uv", "run", "-q", "--project", "pipeline", "python", "-I", f"pipeline/{script}", *args)


def cache_dir() -> pathlib.Path:
    value = os.environ.get("UPSTREAM_DATA_CACHE", "")
    if not value:
        raise SystemExit("--quick needs UPSTREAM_DATA_CACHE=<folder with raw/, processed/ and export/>")
    path = pathlib.Path(value).expanduser().resolve()
    if not (path / "raw").is_dir():
        raise SystemExit(f"UPSTREAM_DATA_CACHE={path} has no raw/ folder")
    return path


# ----- steps ----------------------------------------------------------------------------------------------------


def step_tools(args) -> None:
    """The toolchains (scripts/setup.sh installs them): cargo, uv, Godot 4.7.2, the optional system tools."""
    missing = [t for t in ("cargo", "uv") if shutil.which(t) is None]
    godot = pathlib.Path(os.environ.get("GODOT", ROOT / ".tools/godot-4.7.2/Godot_v4.7.2-stable_linux.x86_64"))
    if not godot.exists():
        missing.append(f"Godot ({godot})")
    if missing:
        raise SystemExit(f"missing: {', '.join(missing)}; run scripts/setup.sh --install")
    for tool in ("xvfb-run", "unzip"):
        if shutil.which(tool) is None:
            print(f"note: {tool} not found (system package); the steps that need it are skipped or fail")


def step_build(args) -> None:
    """Release builds of the command line and the game library (frontend/build.sh)."""
    run("cargo", "build", "--release", "-p", "upstream-cli", "-p", "upstream-godot")
    run("frontend/build.sh")


def step_cache(args) -> None:
    """--quick: data/raw links to the cache, the game packages are copied from it (nothing is written there)."""
    cache = cache_dir()
    data = ROOT / "data"
    data.mkdir(exist_ok=True)
    raw = data / "raw"
    if not raw.exists():
        raw.symlink_to(cache / "raw", target_is_directory=True)
        print(f"data/raw -> {cache / 'raw'}")
    # Processed data: one link per entry, so that the package check finds the inputs of the packages and new
    # local folders stay local.
    processed = data / "processed"
    processed.mkdir(exist_ok=True)
    linked = 0
    for entry in sorted((cache / "processed").iterdir()) if (cache / "processed").is_dir() else []:
        target = processed / entry.name
        if not target.exists() and not target.is_symlink():
            target.symlink_to(entry, target_is_directory=entry.is_dir())
            linked += 1
    print(f"data/processed: {linked} entries linked to the cache")
    for name in PACKAGES:
        src = cache / "export" / name
        dst = data / "export" / name
        if src.is_dir() and not dst.exists():
            shutil.copytree(src, dst, symlinks=True)
            print(f"copied package {name}")


def step_params(args) -> None:
    """The committed parameter sets (regions/<region>/params/) where the pipeline reads them; files that differ are
    updated."""
    pairs = []
    for kind in ("donor-calibration", "zone-calibration"):
        for src in sorted((PARAMS / kind).rglob("*.txt")):
            pairs.append((src, ROOT / "data/processed" / REGION / kind / src.relative_to(PARAMS / kind)))
    for name in PACKAGES:
        base = PARAMS / "catchments" / name
        units = ROOT / "data/processed" / name / "units-200"
        # The selected set (params-basin-karst.txt, or params-basin-karst-glacier.txt for a glacier catchment) and
        # params-source.txt naming the run it came from.
        for src in sorted(base.glob("params-*.txt")):
            pairs.append((src, units / src.name))
        # The seeds of the calibration variants (soil/, glacier-acc/, ...) next to the catchment's data.
        for src in sorted(p for p in base.rglob("params.txt") if p.parent != base):
            pairs.append((src, ROOT / "data/processed" / name / src.relative_to(base)))
    sync_params(pairs, ROOT, stale_links_ok=args.quick)


def sync_params(pairs: list, root: pathlib.Path, stale_links_ok: bool = False) -> dict:
    """Copies every committed parameter file `src` to `dst` (pairs) unless it is there with the same content. A file
    that differs is replaced and its old content kept beside it as `<name>.replaced` (a local calibration that was
    never committed is not lost). A file behind a link below `root` (the --quick path links data/processed/<entry>
    into a data cache) is never written: the step fails and names the files that are missing or differ there, or
    only prints them with `stale_links_ok`. Returns the counts of `copied`, `updated` and `linked` (stale) files."""
    count = {"copied": 0, "updated": 0, "linked": 0}
    stale = []
    for src, dst in pairs:
        content = src.read_bytes()
        present = dst.exists()
        if present and dst.read_bytes() == content:
            continue
        if behind_link(dst, root):
            stale.append(dst)
            continue
        dst.parent.mkdir(parents=True, exist_ok=True)
        if present:
            shutil.copyfile(dst, dst.with_name(dst.name + ".replaced"))
            print(f"updated {dst.relative_to(root)} (the old file is kept as {dst.name}.replaced)")
        dst.write_bytes(content)
        count["updated" if present else "copied"] += 1
    count["linked"] = len(stale)
    print(f"parameter files: {count['copied']} copied, {count['updated']} updated, of {len(pairs)}")
    if stale:
        text = "\n".join(f"  {p.relative_to(root)}" for p in stale)
        message = (f"{len(stale)} committed parameter files are missing or different behind a link into a data cache, "
                   f"which this step does not write:\n{text}\nRun the step `params` in the checkout that owns the "
                   "cache, or replace the link by a copy of the folder.")
        if not stale_links_ok:
            raise SystemExit(message)
        print(f"warning: {message}")
    return count


def behind_link(path: pathlib.Path, root: pathlib.Path) -> bool:
    """Whether `path` or a folder between it and `root` is a symbolic link."""
    if path.is_symlink():
        return True
    for parent in path.parents:
        if parent == root:
            return False
        if parent.is_symlink():
            return True
    return False


def step_downloads(args) -> None:
    """Public data that no build step fetches itself (pipeline/raw_sources.toml, `how = "fetch"`; the steps of
    build_region.py and build_country.py download their own inputs), and the check of what is still missing."""
    groups = "game,country" if not args.game_only else "game"
    python("raw_fetch.py", "--groups", groups)
    if args.experiments:
        python("raw_fetch.py", "--groups", "exp")
        python("geosphere_hourly_download.py", "data/raw/geosphere-hourly")


def step_catchments(args) -> None:
    """The game catchments (build_region.py), without calibration unless --recalibrate."""
    for name in PACKAGES:
        config = f"regions/{REGION}/catchments/{name}.toml"
        if args.recalibrate:
            python("build_region.py", config, *CALIBRATION, "--threads", str(args.threads))
        python("build_region.py", config, "--steps", ",".join(s for s in CATCHMENT_STEPS if s != "display"))


def step_country(args) -> None:
    """The country model (build_country.py) with the committed zones and seeds unless --recalibrate."""
    if args.game_only:
        print("--game-only: the country model is skipped")
        return
    steps = list(COUNTRY_STEPS)
    if args.recalibrate:
        steps = [*steps[: steps.index("regionalise") + 1], "zones", "seeds", *steps[steps.index("regionalise"):]]
        for table in (ROOT / "regions" / REGION / "params/regional").glob("*.csv"):
            table.unlink()  # the step `sets` fits them to the new sets
    python("build_country.py", str(COUNTRY.relative_to(ROOT)), "--steps", ",".join(steps), "--threads", str(args.threads))


def step_country_5km(args) -> None:
    """The 5 km country model and its package (build_country.py on country-5km.toml): the country steps without
    `terrain` (the grid is shared with the 10 km model), reusing its donors, zones, climate patterns and weather
    generator; needs the country step first."""
    if args.game_only:
        print("--game-only: the 5 km country model is skipped")
        return
    steps = [s for s in COUNTRY_STEPS if s != "terrain"]
    python("build_country.py", str(COUNTRY_5KM.relative_to(ROOT)), "--steps", ",".join(steps), "--threads",
           str(args.threads))


def step_packages(args) -> None:
    """The game packages (the display step) into data/export/<name>/."""
    for name in PACKAGES:
        python("build_region.py", f"regions/{REGION}/catchments/{name}.toml", "--steps", "display")


def godot_env() -> dict:
    """Environment of every Godot run of this driver: no Wayland display (the game must not open a window on the
    desktop; check.sh runs Godot headless or under xvfb with the x11 driver)."""
    env = dict(os.environ)
    env.pop("WAYLAND_DISPLAY", None)
    return env


def step_check(args) -> None:
    """Gates of the front end: the build, the scripts, the package manifests, smoke tests, the headless game start
    (one Godot process at a time, headless or under xvfb, at most an hour)."""
    run("timeout", "3600", "frontend/check.sh", env=godot_env())


STEPS = [
    Step("tools", step_tools.__doc__, 0.0, 0.0, True),
    Step("build", step_build.__doc__, 4.0, 0.3, True),
    Step("cache", step_cache.__doc__, 0.05, 0.0, True),
    Step("params", step_params.__doc__, 0.001, 0.0, True),
    Step("downloads", step_downloads.__doc__, 2.5, 0.5, False),
    # Raw data of the catchment steps (ERA5-Land nodes, GLHYMPS, HILDA+, RGI, CMIP6, OSM, ...) about 10 GB and the
    # processed catchments about 10 GB; the CDS queue of ERA5-Land can add hours.
    Step("catchments", step_catchments.__doc__, 20.0, 4.0, False),
    # SPARTACUS national files 5 GB, HYRAS-DE 7.5 GB, ERA5-Land country lattice 3.5 GB, INVEKOS 5 GB, processed 9 GB.
    Step("country", step_country.__doc__, 35.0, 12.0, False),
    # Processed 5 km folder about 6 GB (grid inputs linked from the 10 km folder), package 3.4 GB; SPARTACUS and HYRAS
    # are exported again for its forcing (37 GB while the step runs).
    Step("country_5km", step_country_5km.__doc__, 10.0, 6.0, False),
    Step("packages", step_packages.__doc__, 0.1, 0.2, False),
    Step("check", step_check.__doc__, 0.0, 0.2, True),
]
# Steps that run every time, finished or not: a pull can change the committed parameter sets.
ALWAYS = ("tools", "params", "check")
FUNCTIONS = {
    "tools": step_tools,
    "build": step_build,
    "cache": step_cache,
    "params": step_params,
    "downloads": step_downloads,
    "catchments": step_catchments,
    "country": step_country,
    "country_5km": step_country_5km,
    "packages": step_packages,
    "check": step_check,
}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--list", action="store_true", help="print the steps with disk and time estimates")
    ap.add_argument("--steps", help="comma-separated steps to run (default: all, or the quick path)")
    ap.add_argument("--from", dest="start", help="start at this step")
    ap.add_argument("--quick", action="store_true", help="reuse UPSTREAM_DATA_CACHE instead of downloading")
    ap.add_argument("--force", action="append", default=[], help="rerun a finished step")
    ap.add_argument("--recalibrate", action="store_true", help="run the recorded calibrations (hours to days)")
    ap.add_argument("--threads", type=int, default=max(1, (os.cpu_count() or 2) // 2))
    ap.add_argument("--game-only", action="store_true", help="only the data and builds of the two game packages")
    ap.add_argument("--experiments", action="store_true",
                    help="also the data of experiments and validations (group exp of raw_sources.toml)")
    args = ap.parse_args()
    if args.list:
        print(f"{'step':<11} {'disk GB':>8} {'hours':>6}  quick  what")
        for s in STEPS:
            first = (s.doc or "").strip().splitlines()[0]
            print(f"{s.name:<11} {s.disk_gb:>8.2f} {s.hours:>6.1f}  {'yes' if s.quick else 'no ':<5}  {first}")
        return
    names = [s.name for s in STEPS if s.quick] if args.quick else [s.name for s in STEPS if s.name != "cache"]
    if args.steps:
        names = [n for n in args.steps.split(",") if n]
    if args.start:
        if args.start not in names:
            raise SystemExit(f"--from {args.start}: not among the steps {names}")
        names = names[names.index(args.start):]
    unknown = [n for n in names if n not in FUNCTIONS]
    if unknown:
        raise SystemExit(f"unknown steps {unknown}; known: {list(FUNCTIONS)}")
    STATE.mkdir(parents=True, exist_ok=True)
    for name in names:
        marker = STATE / f"{name}.done"
        if marker.exists() and name not in args.force and name not in ALWAYS:
            print(f"== {name}: done ({marker.read_text().strip()}), skipped")
            continue
        print(f"== {name}", flush=True)
        t0 = time.time()
        FUNCTIONS[name](args)
        marker.write_text(f"{time.strftime('%Y-%m-%d %H:%M')} in {time.time() - t0:.0f} s\n")
    print("done")


if __name__ == "__main__":
    sys.exit(main())
