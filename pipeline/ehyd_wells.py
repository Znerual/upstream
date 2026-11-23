"""Select eHYD groundwater monitoring wells near a catchment and convert their monthly heads.

Format and coordinate conversion plus a spatial selection, no values change. Reads the
station list `messstellen_gw.csv` (MGI / Austria Lambert, EPSG:31287) and the monthly mean
groundwater levels (`Grundwasserstand-Monatsmittel`, m above Adriatic) of a bundle from
`build_region.py`. A well is kept when its cell on the terrain grid lies at most
--buffer-m metres from the catchment (cells with a unit label) and its monthly record has at
least --min-years years of values.

Output: OUT/wells.csv with `hzb,name,row,col,ground_m,first,last,months,csv` (row and column on
the terrain grid) and OUT/series/<hzb>.csv with `date,head_m`.

Usage: uv run --project pipeline python -I pipeline/ehyd_wells.py GW_BUNDLE TERRAIN_PREFIX
       LABELS_PREFIX OUT [--buffer-m 3000] [--min-years 15]
"""

import argparse
import csv
import datetime as dt
import json
import pathlib

import numpy as np
from pyproj import Transformer


def number(text: str) -> float:
    return float(text.replace(",", "."))


def read_series(path: pathlib.Path) -> list[tuple[str, float]]:
    lines = path.read_text(encoding="latin-1").splitlines()
    start = next(i for i, line in enumerate(lines) if line.startswith("Werte:")) + 1
    rows = []
    for line in lines[start:]:
        stamp, _, value = line.partition(";")
        try:
            v = number(value.split(";")[0].strip())
        except ValueError:
            continue
        rows.append((dt.datetime.strptime(stamp.strip(), "%d.%m.%Y %H:%M:%S").date().isoformat(), v))
    return rows


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("bundle", type=pathlib.Path)
    parser.add_argument("terrain", type=pathlib.Path)
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--buffer-m", type=float, default=3000.0)
    parser.add_argument("--min-years", type=float, default=15.0)
    args = parser.parse_args()

    grid = json.loads(args.terrain.with_suffix(".json").read_text())
    x0, dx, _, y0, _, dy = grid["transform"]
    rows, cols = grid["rows"], grid["cols"]
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(rows, cols)
    inside = labels != 0xFFFFFFFF
    buffer_cells = int(np.ceil(args.buffer_m / abs(dx)))
    to_grid = Transformer.from_crs(31287, grid["crs"], always_xy=True)

    stations = csv.DictReader(
        (args.bundle / "messstellen_gw.csv").read_text(encoding="latin-1").splitlines(), delimiter=";"
    )
    (args.out / "series").mkdir(parents=True, exist_ok=True)
    kept = []
    for s in stations:
        hzb = s["hzbnr01"].strip()
        try:
            gx, gy = to_grid.transform(number(s["xrkko09"]), number(s["yhkko10"]))
            ground = number(s["gokmua05"])
        except ValueError:
            continue
        col, row = int((gx - x0) / dx), int((gy - y0) / dy)
        if not (0 <= row < rows and 0 <= col < cols):
            continue
        r0, r1 = max(row - buffer_cells, 0), min(row + buffer_cells + 1, rows)
        c0, c1 = max(col - buffer_cells, 0), min(col + buffer_cells + 1, cols)
        window = inside[r0:r1, c0:c1]
        if not window.any():
            continue
        rr, cc = np.nonzero(window)
        distance = np.hypot((rr + r0 - row) * dy, (cc + c0 - col) * dx).min()
        if distance > args.buffer_m:
            continue
        file = args.bundle / "Grundwasserstand-Monatsmittel" / f"Grundwasserstand-Monatsmittel-{hzb}.csv"
        if not file.exists():
            continue
        series = read_series(file)
        if len(series) < args.min_years * 12:
            continue
        with open(args.out / "series" / f"{hzb}.csv", "w", newline="") as handle:
            writer = csv.writer(handle)
            writer.writerow(["date", "head_m"])
            writer.writerows(series)
        kept.append(
            {
                "hzb": hzb,
                "name": s["mstnam02"].strip(),
                "row": row,
                "col": col,
                "ground_m": ground,
                "first": series[0][0],
                "last": series[-1][0],
                "months": len(series),
                "csv": f"series/{hzb}.csv",
            }
        )
    with open(args.out / "wells.csv", "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=list(kept[0]) if kept else ["hzb"])
        writer.writeheader()
        writer.writerows(kept)
    print(f"{len(kept)} wells within {args.buffer_m:.0f} m of the catchment written to {args.out}")


if __name__ == "__main__":
    main()
