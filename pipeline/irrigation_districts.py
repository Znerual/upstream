"""Irrigated share of every unit from the irrigated area of its districts.

The class table of a region (`regions/<region>/irrigation.toml`) says which share of each crop is irrigated inside an
irrigation district. This step scales those shares district by district so that the irrigated area of a district is the one
of the record (`irrigation_districts.csv`), and writes the scale of every unit: `OUT.csv` with `unit,scale`, read by
`upstream-cli irrigation units --irrigable` and, through the package, by the game. A share never passes 1, so the scale of a
district is found by bisection. Cells outside the districts (abroad) keep `default_unit_scale`.

Usage: uv run --project pipeline python -I pipeline/irrigation_districts.py DISTRICTS.csv IRRIGATION.toml CROPS_PREFIX
       ZONES.bin LABELS.bin OUT.csv
"""

import argparse
import csv
import json
import pathlib
import tomllib

import numpy as np

# Municipality codes of the country have five digits; the zones abroad are numbered above.
MAX_CODE = 99_999


def district_of(codes: np.ndarray, prefixes: list[list[str]]) -> np.ndarray:
    """Index of the district of every municipality code (-1 = none): the longest matching prefix wins."""
    out = np.full(len(codes), -1)
    for i, code in enumerate(codes):
        if not 0 < code <= MAX_CODE:
            continue
        text = f"{code:05d}"
        length = 0
        for d, zone in enumerate(prefixes):
            for p in zone:
                if text.startswith(p) and len(p) > length:
                    out[i], length = d, len(p)
    return out


def scale_for(area: np.ndarray, share: np.ndarray, target: float) -> float:
    """Scale s with sum(area * min(1, s * share)) = target; raises when the crops of the district cannot carry it."""
    def irrigated(s: float) -> float:
        return float(np.sum(area * np.minimum(1.0, s * share)))

    low, high = 0.0, 1.0
    while irrigated(high) < target:
        high *= 2.0
        if high > 1e6:
            raise SystemExit(f"the crops of a district cannot carry {target:.0f} ha of irrigation")
    for _ in range(60):
        mid = 0.5 * (low + high)
        low, high = (mid, high) if irrigated(mid) < target else (low, mid)
    return high


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("districts", "table", "crops", "zones", "labels", "out"):
        parser.add_argument(name, type=pathlib.Path)
    args = parser.parse_args()

    with args.districts.open(encoding="utf-8") as f:
        rows = list(csv.DictReader(line for line in f if not line.startswith("#")))
    table = tomllib.loads(args.table.read_text(encoding="utf-8"))
    shares = {c["name"]: float(c.get("irrigated_share", 0.0)) for c in table["class"]}
    default = float(table["model"]["default_unit_scale"])
    header = json.loads(args.crops.with_suffix(".json").read_text(encoding="utf-8"))
    cell_ha = header["transform"][1] ** 2 / 1e4
    share = np.zeros(256)
    for k, name in header["classes"].items():
        share[int(k)] = shares.get(name, 0.0)

    crops = np.fromfile(args.crops.with_suffix(".bin"), "u1")
    zones = np.fromfile(args.zones, "<u4")
    labels = np.fromfile(args.labels, "<u4")
    if not len(crops) == len(zones) == len(labels):
        raise SystemExit("crop raster, zones and unit labels are not on one grid")
    units = int(labels[labels != 0xFFFFFFFF].max()) + 1
    keep = (labels != 0xFFFFFFFF) & (share[crops] > 0.0)
    labels, cell_share = labels[keep], share[crops[keep]]
    codes, inverse = np.unique(zones[keep], return_inverse=True)
    cell_district = district_of(codes, [r["zones"].split(";") for r in rows])[inverse]

    irrigated = default * cell_share
    for d, row in enumerate(rows):
        inside = cell_district == d
        s = scale_for(np.full(inside.sum(), cell_ha), cell_share[inside], float(row["irrigated_ha"]))
        irrigated[inside] = np.minimum(1.0, s * cell_share[inside])
        print(f"{row['district']:<40} {float(row['irrigated_ha']):>8.0f} ha, scale {s:.3f}")
    full = np.bincount(labels, cell_share, units)
    part = np.bincount(labels, irrigated, units)
    scale = np.divide(part, full, out=np.full(units, default), where=full > 0.0)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("w", encoding="utf-8", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["unit", "scale"])
        writer.writerows((u, f"{s:.4f}") for u, s in enumerate(scale))
    print(f"{part.sum() * cell_ha:.0f} ha irrigated in {units} units -> {args.out}")


if __name__ == "__main__":
    main()
