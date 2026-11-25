"""Run-of-river impoundments per unit for the sediment model (format conversion, spatial join).

Input: `stau.gpkg` of the NGP 2021 pressure survey (Umweltbundesamt / BMLUK, data.gv.at, CC BY 4.0;
data/raw/wisa-pressures-ngp2021/SOURCE.txt), the impounded reaches with their type STAU_TYP. Only the impoundments above
the significance length of the NGP count (longer than 100 m in the network above 10 km2, longer than 500 m above 100 km2),
as in the ecology model (pipeline/ecology_reaches.py). Every impoundment is sampled every `--step` metres; its length goes
to the units of its samples on the label grid, and it counts as one impoundment of the unit holding most of it.

Writes OUT.csv: unit,impounded_km,impoundments (units without impoundments are left out). The volumes and the trapping
are computed in the simulation (`upstream-cli sediment prepare --impoundments`, docs/modules/sediment.md).

Usage: uv run --project pipeline python -I pipeline/impoundments_units.py STAU_GPKG UNITS_DIR OUT.csv [--step 100]
"""

import argparse
import collections
import csv
import json
import pathlib

import numpy as np
import pyogrio


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("stau", type=pathlib.Path)
    parser.add_argument("units", type=pathlib.Path, help="unit folder with labels.bin/json")
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--step", type=float, default=100.0)
    args = parser.parse_args()

    meta = json.loads((args.units / "labels.json").read_text())
    labels = np.fromfile(args.units / "labels.bin", dtype="<u4").reshape(meta["rows"], meta["cols"])
    x0, dx, _, y0, _, dy = meta["transform"]
    df = pyogrio.read_dataframe(args.stau).to_crs(meta["crs"])
    df = df[df.STAU_TYP.astype(str).str.contains("> 100m")]
    length_km = collections.defaultdict(float)
    count = collections.Counter()
    for geom in df.geometry:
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
        count[share.most_common(1)[0][0]] += 1
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(["unit", "impounded_km", "impoundments"])
        for u in sorted(length_km):
            writer.writerow([u, f"{length_km[u]:.3f}", count.get(u, 0)])
    print(f"{len(df)} impoundments above the significance length, {sum(length_km.values()):.0f} km in "
          f"{len(length_km)} units")


if __name__ == "__main__":
    main()
