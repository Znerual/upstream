"""Reduced share of the groundwater of every unit, from the groundwater bodies with a record of their redox state.

Writes OUT.csv (`unit,reduced_share`, only units with a share): the share of the body times the part of the unit that lies in
it. The game adds the denitrification of this share to the loss law (sim/upstream-godot/src/supply_quality.rs).

Usage: uv run --project pipeline python -I pipeline/groundwater_redox.py BODIES.csv BODIES.gpkg LABELS_PREFIX OUT.csv
"""

import argparse
import csv
import json
import pathlib

import numpy as np

NO_UNIT = 0xFFFFFFFF


def unit_shares(labels: np.ndarray, cell_share: np.ndarray) -> np.ndarray:
    """Mean of `cell_share` over the cells of every unit."""
    inside = labels != NO_UNIT
    cells = np.bincount(labels[inside])
    return np.bincount(labels[inside], cell_share[inside]) / np.maximum(cells, 1)


def main() -> None:
    import geopandas as gpd
    from rasterio.features import rasterize
    from rasterio.transform import Affine

    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("table", "geometry", "labels", "out"):
        parser.add_argument(name, type=pathlib.Path)
    args = parser.parse_args()
    with args.table.open(encoding="utf-8") as f:
        share = {r["body"]: float(r["reduced_share"]) for r in csv.DictReader(x for x in f if not x.startswith("#"))}
    header = json.loads(args.labels.with_suffix(".json").read_text(encoding="utf-8"))
    bodies = gpd.read_file(args.geometry).to_crs(header["crs"])
    bodies = bodies[bodies["PK"].isin(share)]
    if set(bodies["PK"]) != set(share):
        raise SystemExit(f"groundwater bodies without a geometry: {sorted(set(share) - set(bodies['PK']))}")
    x0, dx, _, y0, _, dy = header["transform"]
    cells = rasterize(((g, share[k]) for g, k in zip(bodies.geometry, bodies["PK"], strict=True)),
                      (header["rows"], header["cols"]), 0.0, transform=Affine(dx, 0, x0, 0, dy, y0), dtype="float32")
    unit = unit_shares(np.fromfile(args.labels.with_suffix(".bin"), "<u4"), cells.ravel())
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("w", encoding="utf-8", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["unit", "reduced_share"])
        writer.writerows((u, f"{s:.4f}") for u, s in enumerate(unit) if s > 0.0)
    print(f"{np.count_nonzero(unit)} units with a reduced share -> {args.out}")


if __name__ == "__main__":
    main()
