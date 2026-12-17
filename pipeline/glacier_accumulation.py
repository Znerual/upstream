"""Relative accumulation by relative elevation of glaciers with measured winter balances (offline; input of the pipeline).

Wind and avalanches take snow from the upper rim of a glacier and leave it lower down; the gridded precipitation does
not know that. For every glacier and year with winter balances per elevation band (WGMS, `mass_balance_band`), the
measured winter balance over its glacier mean is divided by the modelled snow of the same day over its mean
(`upstream-cli country glaciers --variants FILE --variants-out DIR --snow-day MM-DD`, a set without a profile). The
quotients are averaged per glacier over the years, then over the glaciers.

Output: `relative_elevation,factor` (0 at the top, 1 at the terminus), the table of `[glaciers] accumulation_profile`.

Usage: uv run --project pipeline python -I pipeline/glacier_accumulation.py DIR/NAME.snow.csv OUT.csv --country AT
       --grid data/processed/austria/glaciers/inventory-1969/glacier-grid --outlines 2125,2133,5030

Data: WGMS (2026), doi:10.5904/wgms-fog-2026-02-10, open access with citation.
"""

import argparse
import collections
import csv
import json
import pathlib
import sys
import zipfile

import numpy as np
from pyproj import Transformer

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from glacier_geodetic import CACHE, nearest_outline, table

POSITIONS = np.linspace(0, 1, 11)
MIN_BANDS = 5
MIN_MEAN_MM = 200.0


def quotient(measured: np.ndarray, modelled: np.ndarray) -> np.ndarray | None:
    """Measured over modelled relative snow at `POSITIONS` for one glacier and year; None for too few bands or a
    winter balance that is the same on every band (not measured by band). `measured`: elevation m, area, balance mm;
    `modelled`: elevation m, snow mm; both by rising elevation."""
    z, area, snow = measured.T
    if len(z) < MIN_BANDS or snow.std() < 1.0 or np.average(snow, weights=area) < MIN_MEAN_MM:
        return None
    model = np.interp(z, modelled[:, 0], modelled[:, 1])
    ratio = snow / np.average(snow, weights=area) / (model / np.average(model, weights=area))
    position = (z.max() - z) / (z.max() - z.min())
    return np.interp(POSITIONS, position[::-1], ratio[::-1])


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("snow", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--country", required=True, help="country code of the database")
    parser.add_argument("--grid", required=True, help="prefix of the outline raster of the model's start inventory")
    parser.add_argument("--outlines", required=True, help="outline numbers of the glaciers that make the profile, comma-separated")
    args = parser.parse_args()
    meta = json.loads(pathlib.Path(f"{args.grid}.json").read_text())
    grid = np.fromfile(f"{args.grid}.bin", dtype="<u4").reshape(meta["rows"], meta["cols"])
    ids = {g["index"]: g["id"] for g in meta["glaciers"]}
    x0, dx, _, y0, _, dy = meta["transform"]
    to_grid = Transformer.from_crs("EPSG:4326", meta["crs"], always_xy=True)
    chosen = set(args.outlines.split(","))
    modelled: dict[tuple[str, int], list] = collections.defaultdict(list)
    with args.snow.open() as handle:
        for r in csv.DictReader(handle):
            if r["outline"] in chosen:
                modelled[r["outline"], int(r["date"][:4])].append((float(r["elevation_m"]), float(r["snow_mm"])))
    measured: dict[tuple[str, int], list] = collections.defaultdict(list)
    with zipfile.ZipFile(CACHE) as archive:
        rows = [r for r in table(archive, "mass_balance_band.csv", args.country) if r["winter_balance"] and float(r["area"] or 0) > 0]
        wanted = {r["glacier_id"] for r in rows}
        outline = {}
        for r in table(archive, "glacier.csv", args.country):
            if r["id"] in wanted:
                x, y = to_grid.transform(float(r["longitude"]), float(r["latitude"]))
                outline[r["id"]] = ids.get(nearest_outline(grid, int((y - y0) / dy), int((x - x0) / dx), 3))
    for r in rows:
        middle = (float(r["lower_elevation"]) + float(r["upper_elevation"])) / 2
        measured[outline[r["glacier_id"]], int(r["year"])].append((middle, float(r["area"]), 1000 * float(r["winter_balance"])))
    years: dict[str, list] = collections.defaultdict(list)
    for key, bands in measured.items():
        if key in modelled and (q := quotient(np.array(sorted(bands)), np.array(sorted(modelled[key])))) is not None:
            years[key[0]].append(q)
    if set(years) != chosen:
        raise SystemExit(f"no winter balances by band for {sorted(chosen - set(years))}")
    for name, q in years.items():
        print(f"{name}: {len(q)} years, " + " ".join(f"{v:.2f}" for v in np.mean(q, 0)))
    profile = np.mean([np.mean(q, 0) for q in years.values()], 0)
    with args.out.open("w", newline="") as handle:
        handle.write("# Relative accumulation by relative elevation (0 at the top of a glacier, 1 at its terminus): measured winter balance\n"
                     "# per band over the modelled snow of the day, both over their glacier means; pipeline/glacier_accumulation.py.\n"
                     f"# Mean over the outlines {args.outlines} (" + ", ".join(f"{n}: {len(q)} years" for n, q in years.items()) + ").\n"
                     "# Data: WGMS (2026): Fluctuations of Glaciers Database, doi:10.5904/wgms-fog-2026-02-10, open access with citation.\n")
        writer = csv.writer(handle, lineterminator="\n")
        writer.writerow(["relative_elevation", "factor"])
        writer.writerows([f"{p:.1f}", f"{f:.3f}"] for p, f in zip(POSITIONS, profile))
    print(f"wrote {args.out}")


if __name__ == "__main__":
    main()
