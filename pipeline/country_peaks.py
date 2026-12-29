"""The flood form of a country model (`[peaks]` of the country table, docs/research/flood-peaks.md, section 19).

Switched on (`enabled = true`) it changes four things of the country network, and `enabled = false` takes all of them back:

- rain: `units-<n>/forcing` is the gridded forcing corrected by the rain gauges (`rain_from_gauges.py`); the forcing without them
  stays beside it in `units-<n>/forcing-grid`;
- parameter sets: every calibrated set comes in the versions of `[peaks.version.<name>]` (faster runoff, a wider range of the snow
  line), written to `peaks/params/<set>+<version>.txt`; the set of the glacier layer stays as it is;
- the choice of the sets and the precipitation factors: tables of their own (`flood_sets.py`, `precipitation_factors.py`);
- structure: height bands for snow and rain (`height_bands.py`) and local stores that run faster with more water.
"""
import csv
import json
import os
import pathlib
import re

import build_region as br

ROOT = pathlib.Path(__file__).resolve().parent.parent
MARK = "rain_gauges"


def settings(config: dict) -> dict | None:
    table = config.get("peaks", {})
    return table if table.get("enabled") else None


# --- rain -----------------------------------------------------------------------------------------------------------

def corrected(folder: pathlib.Path) -> bool:
    about = folder / "forcing.json"
    return about.exists() and MARK in json.loads(about.read_text())


def grid_forcing(units: pathlib.Path) -> pathlib.Path:
    """The folder of the forcing without the gauges, into which the steps climate and homogenise write. Moves it out of
    `forcing` (or back) when the switch has changed; the caller says which by `rain`."""
    return units / "forcing-grid"


def arrange_forcing(units: pathlib.Path, on: bool) -> pathlib.Path:
    """The forcing without the gauges: `forcing-grid` when switched on, `forcing` when off."""
    used, grid = units / "forcing", grid_forcing(units)
    if on:
        if used.exists() and not corrected(used):
            if grid.exists():
                raise SystemExit(f"{used} and {grid} both hold the forcing without the rain gauges: remove the older one")
            used.rename(grid)
        return grid
    if grid.exists():
        if used.exists():
            if not corrected(used):
                return used
            br.shutil.rmtree(used)
        grid.rename(used)
    return used


def rain(country, table: dict) -> None:
    """`forcing` from `forcing-grid` and the rain gauges of eHYD, when the grid forcing is newer."""
    units, source = country.units(), grid_forcing(country.units())
    used = units / "forcing"
    if (corrected(used) and not country.force
            and (used / "forcing.bin").stat().st_mtime >= (source / "forcing.bin").stat().st_mtime):
        return
    stations = ROOT / table["rain"]["stations"]
    if not stations.exists():
        part = stations.with_suffix(".part")
        br.run("curl", "-sSLf", "-m", "1800", "-o", part, br.EHYD_URL.format(cat="nlv"))
        part.rename(stations)
    fresh = units / "forcing-new"
    br.python("rain_from_gauges.py", units, country.dir / "spartacus-raw", stations, source, fresh,
              "--correlation-km", table["rain"]["correlation_km"], "--error-share", table["rain"]["error_share"])
    if used.exists():
        br.shutil.rmtree(used)
    fresh.rename(used)


# --- parameter sets -------------------------------------------------------------------------------------------------

def changed(text: str, changes: dict) -> str:
    """A parameter file with changes `name = "*1.2"`, `"+1.5"`, `"<10"` (at most) or `"=0.25"` (also when absent)."""
    lines = text.rstrip("\n").split("\n")
    for name, change in changes.items():
        op, x, found = change[0], float(change[1:]), False
        for k, line in enumerate(lines):
            if re.match(rf"{name}\s*=", line):
                y, found = float(line.split("=")[1]), True
                y = {"*": y * x, "+": y + x, "<": min(x, y), "=": x}[op]
                lines[k] = f"{name} = {y}"
        if not found:
            if op != "=":
                raise SystemExit(f"no parameter {name} to change by {change}")
            lines.append(f"{name} = {x}")
    return "\n".join(lines) + "\n"


def versions(country, table: dict, rows: list, final: bool = True, only: set | None = None) -> list:
    """Rows of donors.csv for every version of every set. `final`: with the changes made after the choice
    (`[peaks.after_choice]`); the runs of the step `sets` go without them. `only`: the names wanted (those of the chosen table)."""
    out, folder = [], country.dir / "peaks" / ("params" if final else "params-choice")
    folder.mkdir(parents=True, exist_ok=True)
    for r in rows:
        if r["name"] not in table["pool"]:
            continue
        source = pathlib.Path(r["params"])
        text = (source if source.is_absolute() else ROOT / source).read_text()
        for version, changes in table["version"].items():
            if only is not None and f"{r['name']}+{version}" not in only:
                continue
            new = changed(text, changes)
            if final:
                new = changed(new, table.get("after_choice", {}))
            path = folder / f"{r['name']}+{version}.txt"
            if not path.exists() or path.read_text() != new:
                path.write_text(new)
            # The reference area of the velocity is that of the calibration: the file's, else the gauge's catchment.
            reference = r.get("velocity_reference_km2") or ("" if "velocity_reference_km2" in text else r["area_km2"])
            out.append({"name": path.stem, "row": "", "col": "", "area_km2": "", "minus": "",
                        "params": os.path.relpath(path, ROOT) if path.is_relative_to(ROOT) else path,
                        "pet": r["pet"], "velocity_reference_km2": reference, "kind": "set"})
    return out


# --- structure ------------------------------------------------------------------------------------------------------

def bands_table(country, table: dict) -> pathlib.Path:
    b, out = table["height_bands"], country.dir / "peaks/height_bands.csv"
    out.parent.mkdir(parents=True, exist_ok=True)
    newer = [country.units() / "labels.bin", country.dir / "grid/dem.bin"]
    if country.force or not out.exists() or any(out.stat().st_mtime < f.stat().st_mtime for f in newer):
        br.python("height_bands.py", country.units(), country.dir / "grid/dem.bin", out, "--bands", b["count"],
                  "--lapse", b["lapse_k_per_km"], "--gradient", b["rain_per_km"])
    return out


def run_args(country, table: dict) -> list:
    """Options of `country run` alone; the exponent also goes to `country regionalise`, which writes it to the package."""
    return ["--height-bands", bands_table(country, table)]


# --- choice of the sets ---------------------------------------------------------------------------------------------

def choose_sets(country, table: dict, command, rows: list, similar: pathlib.Path, exclude: str, target: pathlib.Path) -> None:
    """One run per version of every set of the pool, their measures at the gauges, the choice (`flood_sets.py`)."""
    work = country.dir / "peaks/runs"
    work.mkdir(parents=True, exist_ok=True)
    offered = versions(country, table, rows, final=False)
    # The set of the glacier layer goes with every run.
    donors = work / "donors.csv"
    with open(donors, "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=list(rows[0]), restval="")
        writer.writeheader()
        writer.writerows([*rows, *offered])
    units = [r["unit"] for r in csv.DictReader(similar.open(newline=""))]
    gauges, discharge = ROOT / table["choice"]["gauges"], ROOT / table["choice"]["discharge"]
    names = [r["name"] for r in offered]
    for name in names:
        out = work / name
        if (out / "measures.npy").exists() and not country.force:
            continue
        out.mkdir(exist_ok=True)
        with open(out / "unit_donors.csv", "w", newline="") as handle:
            csv.writer(handle).writerows([["unit", "donor"], *([u, name] for u in units)])
        br.run(*command(donors, out / "unit_donors.csv", out, "--unit-days-out", out / "days"))
        br.python("flood_sets.py", "measure", country.units(), "--gauges", gauges, "--discharge", discharge, "--days",
                  country.units() / "forcing/dates.txt", "--outflow", out / "days/outflow.f32", "--out", out / "measures.npy")
        br.shutil.rmtree(out / "days")
        for f in out.glob("*.f32"):
            f.unlink()
    weights = ",".join(f"{k}={v}" for k, v in table["choice"]["weights"].items())
    br.python("flood_sets.py", "choose", country.units(), "--gauges", gauges, "--runs", work, "--sets", ",".join(names),
              "--similar", similar, "--weights", weights, "--exclude", exclude, "--out", target)
