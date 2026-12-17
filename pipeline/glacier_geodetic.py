"""Geodetic mass balance per outline of a glacier raster from the WGMS Fluctuations of Glaciers database (offline only).

The database holds the elevation changes of Hugonnet et al. (2021, Nature 592, 726-731) for every glacier of the
Randolph Glacier Inventory, with a point inside the glacier. Every point is given to the outline of the raster
(`rasterize_glaciers.py`) it lies in, else to the nearest one within `--reach` cells; an outline that has split
since its inventory collects all its parts. The balance is the volume change of the parts over their area and the
length of the period, times the density of volume change, 850 kg m-3 (Huss 2013, The Cryosphere 7, 877-887).

Output: `outline,area_km2,balance_mm,uncertainty_mm` (mm w.e. per year), the target of `upstream-cli country glaciers --geodetic`.

Data: WGMS (2026), doi:10.5904/wgms-fog-2026-02-10, open access with citation; the same archive as `wgms_balance.py`.

Usage: uv run --project pipeline python -I pipeline/glacier_geodetic.py OUTLINE_GRID OUT.csv --country AT
       [--periods 1999-12/2019-12[,BEGIN/END ...]] [--reach 3]
"""

import argparse
import csv
import io
import json
import pathlib
import zipfile

import numpy as np
from pyproj import Transformer

ROOT = pathlib.Path(__file__).resolve().parent.parent
CACHE = ROOT / "data/raw/wgms/DOI-WGMS-FoG-2026-02-10.zip"
DENSITY = 850.0


def nearest_outline(grid: np.ndarray, row: int, col: int, reach: int) -> int:
    """Outline index of the cell, else of the nearest cell with one within `reach` cells; 0 without any."""
    best, found = None, 0
    for r in range(max(0, row - reach), min(grid.shape[0], row + reach + 1)):
        for c in range(max(0, col - reach), min(grid.shape[1], col + reach + 1)):
            if grid[r, c]:
                d = (r - row) ** 2 + (c - col) ** 2
                if best is None or d < best:
                    best, found = d, int(grid[r, c])
    return found if best is not None and best <= reach**2 else 0


def balances(parts: list[tuple[str, float, float, float]], years: float) -> dict[str, tuple[float, float, float]]:
    """Area (km2), balance and its uncertainty (mm w.e. per year) per outline from (outline, area km2, elevation change m,
    its uncertainty m); the errors of the parts of an outline count as correlated."""
    total: dict[str, list[float]] = {}
    for outline, area, change, error in parts:
        t = total.setdefault(outline, [0.0, 0.0, 0.0])
        t[0] += area
        t[1] += area * change
        t[2] += area * error
    return {o: (a, v / a / years * DENSITY, e / a / years * DENSITY) for o, (a, v, e) in total.items() if a > 0}


def combine(periods: list[tuple[float, dict[str, tuple[float, float, float]]]]) -> dict[str, tuple[float, float, float]]:
    """Mean over consecutive periods (years, result of `balances`) of the outlines all of them have; independent errors."""
    years = sum(y for y, _ in periods)
    common = set.intersection(*(set(b) for _, b in periods))
    return {o: (periods[0][1][o][0], sum(y * b[o][1] for y, b in periods) / years,
                sum((y * b[o][2]) ** 2 for y, b in periods) ** 0.5 / years) for o in common}


def table(archive: zipfile.ZipFile, name: str, country: str):
    member = next(n for n in archive.namelist() if n.endswith(f"data/{name}"))
    for r in csv.DictReader(io.TextIOWrapper(archive.open(member), encoding="utf-8")):
        if r["country"] == country:
            yield r


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("grid", help="prefix of the outline raster")
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--country", required=True, help="country code of the database")
    parser.add_argument("--periods", default="1999-12/2019-12", help="BEGIN/END of one or more consecutive periods, comma-separated")
    parser.add_argument("--reach", type=int, default=3)
    args = parser.parse_args()
    meta = json.loads(pathlib.Path(f"{args.grid}.json").read_text())
    grid = np.fromfile(f"{args.grid}.bin", dtype="<u4").reshape(meta["rows"], meta["cols"])
    ids = {g["index"]: g["id"] for g in meta["glaciers"]}
    x0, dx, _, y0, _, dy = meta["transform"]
    to_grid = Transformer.from_crs("EPSG:4326", meta["crs"], always_xy=True)
    periods = [tuple(p.split("/")) for p in args.periods.split(",")]
    parts: dict[tuple[str, str], list] = {p: [] for p in periods}
    missed = 0.0
    with zipfile.ZipFile(CACHE) as archive:
        place = {r["id"]: (float(r["longitude"]), float(r["latitude"])) for r in table(archive, "glacier.csv", args.country)}
        for r in table(archive, "change.csv", args.country):
            period = next((p for p in periods if r["begin_date"].startswith(p[0]) and r["end_date"].startswith(p[1])), None)
            if not (period and r["references"].startswith("Hugonnet et al. (2021)") and r["elevation_change"] and r["area"]):
                continue
            x, y = to_grid.transform(*place[r["glacier_id"]])
            outline = nearest_outline(grid, int((y - y0) / dy), int((x - x0) / dx), args.reach)
            area = float(r["area"]) / 1e6
            if outline:
                parts[period].append((ids[outline], area, float(r["elevation_change"]), float(r["elevation_change_unc"] or 0)))
            else:
                missed += area / len(periods)
    if not all(parts.values()):
        raise SystemExit(f"no elevation changes for {args.country} in {args.periods}")

    def length(period: tuple[str, str]) -> float:
        (b_year, b_month), (e_year, e_month) = (map(int, d.split("-")) for d in period)
        return e_year - b_year + (e_month - b_month) / 12

    result = combine([(length(p), balances(v, length(p))) for p, v in parts.items()])
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["outline", "area_km2", "balance_mm", "uncertainty_mm"])
        for outline in sorted(result, key=int):
            writer.writerow([outline, f"{result[outline][0]:.4f}", f"{result[outline][1]:.1f}", f"{result[outline][2]:.1f}"])
    area = sum(a for a, _, _ in result.values())
    mean = sum(a * b for a, b, _ in result.values()) / area
    print(f"{args.out}: {len(result)} outlines, {area:.1f} km2 ({missed:.1f} km2 without an outline), mean {mean:.0f} mm w.e. per year")


if __name__ == "__main__":
    main()
