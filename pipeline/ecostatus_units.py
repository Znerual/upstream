"""Reported ecological status of the river water bodies per unit of the country model (format conversion, spatial join).

Inputs: the NGP 2021 river water bodies (data/raw/wisa-ecostatus/geometry/OWK_FliessgewNGP21.gpkg, Umweltbundesamt via
data.gv.at, CC BY 4.0) and their ecological status (owk_fg_ngp2021_status_joined.csv, from the BMLUK water body tables
FG-Zustand.pdf; no licence stated, the Impressum allows reprint "ausser zu kommerziellen Zwecken": used offline for
validation only, not shipped). Points every `--step` metres along every water body are put on the unit labels of the
country grid (labels.bin and labels.json of the units folder); per unit the length of each class is summed.

Classes: oez_code 1 to 5 (status); the potential of heavily modified and artificial water bodies is kept apart (22 good or
better, 33 moderate or worse) and counted as good and moderate in the `*_with_potential` columns. Not assessed: left out.

Output columns: unit,length_km,high_km,good_km,moderate_km,poor_km,bad_km,potential_good_km,potential_moderate_km,
class (length-weighted median of the status classes 1 to 5, empty without status), class_with_potential.

Usage: uv run --project pipeline python -I pipeline/ecostatus_units.py GPKG STATUS_CSV UNITS_DIR OUT.csv [--step 200]
"""

import argparse
import csv
import json
import math
import pathlib

import geopandas as gpd
import numpy as np


def median_class(km: list[float]) -> str:
    total = sum(km)
    if total <= 0:
        return ""
    acc = 0.0
    for k, v in enumerate(km):
        acc += v
        if acc >= total / 2:
            return str(k + 1)
    return "5"


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("gpkg", type=pathlib.Path)
    p.add_argument("status", type=pathlib.Path)
    p.add_argument("units_dir", type=pathlib.Path)
    p.add_argument("out", type=pathlib.Path)
    p.add_argument("--step", type=float, default=200.0)
    args = p.parse_args()
    status = {}
    with open(args.status, encoding="utf-8") as f:
        for r in csv.DictReader(f):
            status[r["wb_id"].strip()] = r["oez_code"].strip().rstrip("*")
    meta = json.loads((args.units_dir / "labels.json").read_text())
    labels = np.fromfile(args.units_dir / "labels.bin", dtype="<u4").reshape(meta["rows"], meta["cols"])
    x0, dx, _, y0, _, dy = meta["transform"]
    bodies = gpd.read_file(args.gpkg).to_crs(meta["crs"])
    sums: dict[int, list[float]] = {}
    missing = 0
    for _, b in bodies.iterrows():
        code = status.get(str(b["PK"]).strip())
        if code is None:
            missing += 1
            continue
        col = {"1": 0, "2": 1, "3": 2, "4": 3, "5": 4, "22": 5, "33": 6}.get(code)
        if col is None:
            continue
        geom = b.geometry
        if geom is None or geom.length <= 0:
            continue
        n = max(1, math.ceil(geom.length / args.step))
        piece = geom.length / n / 1000.0
        for i in range(n):
            pt = geom.interpolate((i + 0.5) * geom.length / n)
            r, c = int((pt.y - y0) / dy), int((pt.x - x0) / dx)
            if not (0 <= r < meta["rows"] and 0 <= c < meta["cols"]):
                continue
            u = int(labels[r, c])
            if u == meta.get("nodata", 4294967295):
                continue
            sums.setdefault(u, [0.0] * 7)[col] += piece
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["unit", "length_km", "high_km", "good_km", "moderate_km", "poor_km", "bad_km", "potential_good_km",
                    "potential_moderate_km", "class", "class_with_potential"])
        for u in sorted(sums):
            km = sums[u]
            with_pot = [km[0], km[1] + km[5], km[2] + km[6], km[3], km[4]]
            w.writerow([u, f"{sum(km):.2f}", *(f"{v:.2f}" for v in km), median_class(km[:5]), median_class(with_pot)])
    print(f"{len(bodies)} water bodies ({missing} without status) on {len(sums)} units -> {args.out}")


if __name__ == "__main__":
    main()
