"""Road length per unit catchment and road class from OpenStreetMap (Geofabrik extract).

Format conversion and spatial join only; which roads are salted and how much is decided in
Rust (quality/sources.rs, regions/<country>/quality.toml). Source: OpenStreetMap contributors,
Geofabrik country extract, licence ODbL 1.0 (https://www.openstreetmap.org/copyright). The
licence is share-alike for derived databases: this table is for OFFLINE use only and is not
shipped; the game package holds only the derived per-unit salted length if the region owner
accepts the ODbL terms.

Lines are sampled every 25 m (EPSG of the label grid), each sample adds 25 m to the unit
under it. Classes: major (motorway, trunk, primary, secondary and their links), minor
(tertiary and its link), local (unclassified, residential).

Writes OUT.csv: unit, major_km, minor_km, local_km.

Usage: uv run --project pipeline python -I pipeline/loads_roads_osm.py OSM_PBF LABELS_PREFIX OUT.csv
"""

import argparse
import csv
import json
import pathlib

import numpy as np
import pyogrio
from pyproj import Transformer

CLASSES = {
    "major": ("motorway", "motorway_link", "trunk", "trunk_link", "primary", "primary_link", "secondary", "secondary_link"),
    "minor": ("tertiary", "tertiary_link"),
    "local": ("unclassified", "residential"),
}
STEP_M = 25.0


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("pbf", type=pathlib.Path)
    parser.add_argument("labels", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    args = parser.parse_args()

    header = json.loads(args.labels.with_suffix(".json").read_text())
    x0, dx, _, y0, _, dy = header["transform"]
    rows, cols = header["rows"], header["cols"]
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(rows, cols)
    n_units = int(labels[labels != 0xFFFFFFFF].max()) + 1
    to_wgs = Transformer.from_crs(header["crs"], "EPSG:4326", always_xy=True)
    xs = [x0, x0 + dx * cols]
    ys = [y0, y0 + dy * rows]
    lon, lat = to_wgs.transform([xs[0], xs[1], xs[0], xs[1]], [ys[0], ys[0], ys[1], ys[1]])
    bbox = (min(lon), min(lat), max(lon), max(lat))
    wanted = {name for names in CLASSES.values() for name in names}
    quoted = ",".join(f"'{n}'" for n in sorted(wanted))
    frame = pyogrio.read_dataframe(args.pbf, layer="lines", bbox=bbox, where=f"highway IN ({quoted})")
    frame = frame.to_crs(header["crs"])
    km = {name: np.zeros(n_units) for name in CLASSES}
    kind = {h: name for name, hs in CLASSES.items() for h in hs}
    for geom, highway in zip(frame.geometry, frame["highway"]):
        if geom is None or geom.is_empty:
            continue
        n = max(int(geom.length // STEP_M), 1)
        pts = [geom.interpolate((i + 0.5) * geom.length / n) for i in range(n)]
        step = geom.length / n
        for p in pts:
            col, row = int((p.x - x0) / dx), int((p.y - y0) / dy)
            if 0 <= row < rows and 0 <= col < cols and labels[row, col] != 0xFFFFFFFF:
                km[kind[highway]][labels[row, col]] += step / 1000.0
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        w = csv.writer(handle)
        w.writerow(["unit", "major_km", "minor_km", "local_km"])
        for u in range(n_units):
            w.writerow([u] + [f"{km[c][u]:.3f}" for c in CLASSES])
    print("road km in the network:", ", ".join(f"{c} {km[c].sum():.0f}" for c in CLASSES))


if __name__ == "__main__":
    main()
