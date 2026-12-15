"""Run-of-river impoundments per unit for the sediment model (format conversion, spatial join).

Input: `stau.gpkg` of the NGP 2021 pressure survey (Umweltbundesamt / BMLUK, data.gv.at, CC BY 4.0;
data/raw/wisa-pressures-ngp2021/SOURCE.txt), the impounded reaches with their type STAU_TYP. Only the impoundments above
the significance length of the NGP count (longer than 100 m in the network above 10 km2, longer than 500 m above 100 km2),
as in the ecology model (pipeline/ecology_reaches.py). Every impoundment is sampled every `--step` metres; its length goes
to the units of its samples on the label grid, and it counts as one impoundment of the unit holding most of it.

Writes OUT.csv: unit,impounded_km,impoundments,published_km,published_m3 (units without impoundments are left out).
`published_km` and `published_m3` are the length and
the volume of the impoundments with a published volume (`--volumes`, regions/<country>/impoundment_volumes.csv), split
over the units by length. The volumes and the trapping
are computed in the simulation (`upstream-cli sediment prepare --impoundments`, docs/modules/sediment.md).

Usage: uv run --project pipeline python -I pipeline/impoundments_units.py STAU_GPKG UNITS_DIR OUT.csv [--volumes CSV] [--step 100]
"""

import argparse
import collections
import csv
import json
import pathlib

import geopandas as gpd
import numpy as np
import pyogrio

MAX_DAM_DISTANCE_M = 1000.0


def published_volumes(table: pathlib.Path | None, reaches: gpd.GeoDataFrame) -> dict:
    """Published volume, m3, per row of `reaches`: every dam site goes to the nearest impounded reach."""
    if table is None:
        return {}
    out = {}
    with table.open(newline="") as handle:
        for row in csv.DictReader(line for line in handle if not line.startswith("#")):
            site = gpd.GeoSeries(gpd.points_from_xy([float(row["lon"])], [float(row["lat"])]), crs=4326)
            distance = reaches.distance(site.to_crs(reaches.crs).iloc[0])
            index = distance.idxmin()
            if distance[index] > MAX_DAM_DISTANCE_M:
                raise SystemExit(f"{row['name']}: no impounded reach within {MAX_DAM_DISTANCE_M:.0f} m")
            out[index] = float(row["volume_m3"])
            print(f"{row['name']}: {out[index] / 1e6:.1f} million m3 on {reaches.geometry[index].length / 1000:.1f} km")
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("stau", type=pathlib.Path)
    parser.add_argument("units", type=pathlib.Path, help="unit folder with labels.bin/json")
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--volumes", type=pathlib.Path, help="published volumes: name, lon, lat, volume_m3")
    parser.add_argument("--step", type=float, default=100.0)
    args = parser.parse_args()

    meta = json.loads((args.units / "labels.json").read_text())
    labels = np.fromfile(args.units / "labels.bin", dtype="<u4").reshape(meta["rows"], meta["cols"])
    x0, dx, _, y0, _, dy = meta["transform"]
    df = pyogrio.read_dataframe(args.stau).to_crs(meta["crs"])
    df = df[df.STAU_TYP.astype(str).str.contains("> 100m")]
    length_km = collections.defaultdict(float)
    count = collections.Counter()
    volume = published_volumes(args.volumes, df)
    published = collections.defaultdict(lambda: [0.0, 0.0])
    for index, geom in df.geometry.items():
        if geom is None or geom.is_empty:
            continue
        total = geom.length
        n = max(int(total // args.step), 1)
        share = collections.Counter()
        for k in range(n):
            p = geom.interpolate((k + 0.5) * total / n)
            r, c = int((p.y - y0) / dy), int((p.x - x0) / dx)
            if 0 <= r < labels.shape[0] and 0 <= c < labels.shape[1]:
                u = int(labels[r, c])
                if u != meta["nodata"]:
                    share[u] += 1
        if not share:
            continue
        for u, m in share.items():
            length_km[u] += total / 1000.0 * m / n
            if index in volume:
                published[u][0] += total / 1000.0 * m / n
                published[u][1] += volume[index] * m / n
        count[share.most_common(1)[0][0]] += 1
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["unit", "impounded_km", "impoundments", "published_km", "published_m3"])
        for u in sorted(length_km):
            km, m3 = published.get(u, (0.0, 0.0))
            writer.writerow([u, f"{length_km[u]:.3f}", count.get(u, 0), f"{km:.3f}", f"{m3:.0f}"])
    print(f"{len(df)} impoundments above the significance length, {sum(length_km.values()):.0f} km in "
          f"{len(length_km)} units")


if __name__ == "__main__":
    main()
