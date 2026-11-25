"""Barriers to fish migration and river length per unit (format conversion, spatial join).

Inputs: the NGP 2021 transverse structures (data/raw/wisa-pressures-ngp2021/querbauwerke.gpkg, 71,118 points with
FISCHPASSIERBAR and QE_TYP_TEXT; Umweltbundesamt / BMLUK via data.gv.at, CC BY 4.0) and the NGP 2021 river water bodies
(data/raw/wisa-ecostatus/geometry/OWK_FliessgewNGP21.gpkg, CC BY 4.0) for the river length. Natural obstacles
("Natuerliches Wanderhindernis") are left out. Points and line samples every `--step` metres are put on the unit labels
of a units folder (labels.bin, labels.json).

Output columns: unit,impassable,passable,river_km. Source line in the header comment of the docs
(docs/modules/ecology.md); attribution "Umweltbundesamt, BMLUK: NGP 2021, CC BY 4.0".

Usage: uv run --project pipeline python -I pipeline/barriers_units.py BARRIERS_GPKG RIVERS_GPKG UNITS_DIR OUT.csv [--step 200]
"""

import argparse
import csv
import json
import math
import pathlib

import geopandas as gpd
import numpy as np


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("barriers", type=pathlib.Path)
    p.add_argument("rivers", type=pathlib.Path)
    p.add_argument("units_dir", type=pathlib.Path)
    p.add_argument("out", type=pathlib.Path)
    p.add_argument("--step", type=float, default=200.0)
    args = p.parse_args()
    meta = json.loads((args.units_dir / "labels.json").read_text())
    labels = np.fromfile(args.units_dir / "labels.bin", dtype="<u4").reshape(meta["rows"], meta["cols"])
    x0, dx, _, y0, _, dy = meta["transform"]
    nodata = meta.get("nodata", 4294967295)

    def unit_at(x: float, y: float):
        r, c = int((y - y0) / dy), int((x - x0) / dx)
        if not (0 <= r < meta["rows"] and 0 <= c < meta["cols"]):
            return None
        u = int(labels[r, c])
        return None if u == nodata else u

    rows: dict[int, list[float]] = {}
    pts = gpd.read_file(args.barriers).to_crs(meta["crs"])
    for _, b in pts.iterrows():
        if "nat" in str(b["QE_TYP_TEXT"]).lower():
            continue
        if b.geometry is None:
            continue
        u = unit_at(b.geometry.x, b.geometry.y)
        if u is None:
            continue
        passable = str(b["FISCHPASSIERBAR"]).strip().lower().startswith("fischpassierbar")
        rows.setdefault(u, [0.0, 0.0, 0.0])[1 if passable else 0] += 1
    lines = gpd.read_file(args.rivers).to_crs(meta["crs"])
    for geom in lines.geometry:
        if geom is None or geom.length <= 0:
            continue
        n = max(1, math.ceil(geom.length / args.step))
        for i in range(n):
            pt = geom.interpolate((i + 0.5) * geom.length / n)
            u = unit_at(pt.x, pt.y)
            if u is not None:
                rows.setdefault(u, [0.0, 0.0, 0.0])[2] += geom.length / n / 1000.0
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["unit", "impassable", "passable", "river_km"])
        for u in sorted(rows):
            v = rows[u]
            w.writerow([u, int(v[0]), int(v[1]), f"{v[2]:.2f}"])
    total = [sum(r[k] for r in rows.values()) for k in range(3)]
    print(f"{len(rows)} units: {total[0]:.0f} impassable and {total[1]:.0f} passable barriers on {total[2]:.0f} km -> {args.out}")


if __name__ == "__main__":
    main()
