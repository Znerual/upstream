"""Irrigated share of every unit from the irrigated area of its districts.

The class table of a region (`regions/<region>/irrigation.toml`) says which share of each crop is irrigated inside an
irrigation district. This step scales those shares district by district so that the irrigated area of a district is the one
of the record (`irrigation_districts.csv`; the land with equipment, `equipped_ha`, where the table has it), and writes the
scale of every unit: `OUT.csv` with `unit,scale,level_rule,well_share`, read by
`upstream-cli irrigation units --irrigable` and, through the package, by the game. A share never passes 1, so the scale of a
district is found by bisection. Cells outside the districts (abroad) keep `default_unit_scale`.

Inside a district the shares are not even: with `--bodies` the share of a cell is weighted by the irrigation water that its
groundwater body gives per hectare of irrigable crops (`irrigation_bodies.csv`), plus `floor_mm` of the table `[place]` for
water from rivers. The area of the district stays the one of the record.

With `--zones` the land of the districts under a rule by groundwater level is divided into the sub-regions of the authority
(`irrigation_zones.csv`, pipeline/irrigation_zones.py): a cell of the body of the sub-regions belongs to the nearest centre.
`level_zones.csv` beside OUT.csv holds the share of the irrigated land of every unit by sub-region, with the depth of its
limit and warning level; the rest of the unit gets the last row, with an empty name and no levels. With `permitted_ha` in ZONES the
irrigated land of the sub-regions follows their permitted land (`placed_by_permits`).

Usage: uv run --project pipeline python -I pipeline/irrigation_districts.py DISTRICTS.csv IRRIGATION.toml CROPS_PREFIX
       ZONES.bin LABELS.bin OUT.csv [--bodies BODIES.csv --body-map BODIES.gpkg [--zones ZONES.csv]]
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


def body_weight(body: np.ndarray, need_ha: np.ndarray, volume_m3: np.ndarray, floor_mm: float) -> np.ndarray:
    """Weight of every cell, mm: irrigation volume of its body (index into `volume_m3`) over the body's area of irrigable
    crops, `need_ha` (ha of every cell times the share of its crop), plus the floor."""
    total = np.bincount(body, need_ha, len(volume_m3))
    depth = np.divide(volume_m3, 10.0 * total, out=np.zeros(len(volume_m3)), where=total > 0.0)
    return depth[body] + floor_mm


def zone_shares(unit: np.ndarray, zone: np.ndarray, irrigated: np.ndarray) -> list[tuple[int, int, float]]:
    """Share of the irrigated land of every unit by zone (-1 = none), of the units with land in a zone."""
    rows = []
    for u in np.unique(unit[(zone >= 0) & (irrigated > 0.0)]):
        inside = unit == u
        area = np.bincount(zone[inside] + 1, irrigated[inside])
        rows += [(int(u), z - 1, float(a / area.sum())) for z, a in enumerate(area) if a > 0.0]
    return rows


def zones_of_cells(zones: list[dict], header: dict, cells: np.ndarray, body: np.ndarray, codes: list) -> np.ndarray:
    """Index of the zone with the nearest centre for the raster cells `cells`, -1 outside the bodies of the zones."""
    from pyproj import Transformer

    x0, dx, _, y0, _, dy = header["transform"]
    x, y = x0 + dx * (cells % header["cols"] + 0.5), y0 + dy * (cells // header["cols"] + 0.5)
    to_grid = Transformer.from_crs(4326, header["crs"], always_xy=True)
    out, best = np.full(len(cells), -1), np.full(len(cells), np.inf)
    for z, row in enumerate(zones):
        cx, cy = to_grid.transform(float(row["lon"]), float(row["lat"]))
        d = np.where(body == codes.index(row["body"]), np.hypot(x - cx, y - cy), np.inf)
        out, best = np.where(d < best, z, out), np.minimum(d, best)
    return out


def placed_by_permits(irrigated: np.ndarray, zone: np.ndarray, permitted: np.ndarray) -> np.ndarray:
    """Irrigated share of the cells, moved between the zones (`zone` -1: none) so that their irrigated land follows the
    permitted land; inside a zone the shares keep their proportions and stay at most 1. The sum over all zones does not change."""
    out, inside = irrigated.copy(), [np.flatnonzero((zone == z) & (irrigated > 0.0)) for z in range(len(permitted))]
    total = sum(irrigated[c].sum() for c in inside)
    low, high = 0.0, 1.0
    # A zone whose crops cannot carry its part is full; the others take the rest.
    size = [len(c) for c in inside]
    while sum(min(n, high * p) for n, p in zip(size, permitted, strict=True)) < total * (1.0 - 1e-9) and high < 1e12:
        high *= 2.0
    for _ in range(80):
        mid = 0.5 * (low + high)
        low, high = (mid, high) if sum(min(n, mid * p) for n, p in zip(size, permitted, strict=True)) < total else (low, mid)
    for c, p in zip(inside, permitted, strict=True):
        if len(c):
            target = min(len(c) * (1.0 - 1e-9), high * p)
            s = scale_for(np.ones(len(c)), irrigated[c], target)
            out[c] = np.minimum(1.0, s * irrigated[c])
    return out


def bodies_of_cells(table: pathlib.Path, geometry: pathlib.Path, header: dict) -> tuple[np.ndarray, np.ndarray, list]:
    """Body index of every cell of the crop raster (0 = none), the irrigation volume of every index, m3 a year, and its code."""
    import geopandas as gpd
    from rasterio.features import rasterize
    from rasterio.transform import Affine

    with table.open(encoding="utf-8") as f:
        volume = {r["body"]: float(r["irrigation_m3"]) for r in csv.DictReader(x for x in f if not x.startswith("#"))}
    bodies = gpd.read_file(geometry).to_crs(header["crs"])
    missing = set(volume) - set(bodies["PK"])
    if missing:
        raise SystemExit(f"groundwater bodies without a geometry: {sorted(missing)}")
    x0, dx, _, y0, _, dy = header["transform"]
    cells = rasterize(((g, k + 1) for k, g in enumerate(bodies.geometry)), (header["rows"], header["cols"]), 0,
                      transform=Affine(dx, 0, x0, 0, dy, y0), dtype="int32")
    return cells.ravel(), np.array([0.0, *(volume.get(k, 0.0) for k in bodies["PK"])]), ["", *bodies["PK"]]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("districts", "table", "crops", "zones", "labels", "out"):
        parser.add_argument(name, type=pathlib.Path)
    parser.add_argument("--bodies", type=pathlib.Path)
    parser.add_argument("--body-map", type=pathlib.Path)
    parser.add_argument("--zones", dest="zone_table", type=pathlib.Path)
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

    weight, from_wells = np.ones(len(cell_share)), np.ones(len(cell_share))
    if args.bodies is not None:
        body, volume, body_codes = bodies_of_cells(args.bodies, args.body_map, header)
        floor = float(table["place"]["floor_mm"])
        weight = body_weight(body[keep], cell_share * cell_ha, volume, floor)
        from_wells = 1.0 - floor / weight

    irrigated = default * cell_share
    for d, row in enumerate(rows):
        inside = cell_district == d
        placed = cell_share[inside] * weight[inside] / weight[inside].max()
        target = float(row.get("equipped_ha") or row["irrigated_ha"])
        s = scale_for(np.full(inside.sum(), cell_ha), placed, target)
        irrigated[inside] = np.minimum(1.0, s * placed)
        print(f"{row['district']:<40} {target:>8.0f} ha, scale {s:.3f}")
    ruled = district_of(codes, [table.get("restriction", {}).get("districts", [])])[inverse] == 0
    zone = None
    if args.zone_table is not None and args.bodies is not None:
        with args.zone_table.open(encoding="utf-8") as f:
            zone_rows = list(csv.DictReader(line for line in f if not line.startswith("#")))
        zone = np.where(ruled, zones_of_cells(zone_rows, header, np.flatnonzero(keep), body[keep], body_codes), -1)
        if "permitted_ha" in zone_rows[0]:
            irrigated = placed_by_permits(irrigated, zone, np.array([float(r["permitted_ha"]) for r in zone_rows]))
    full = np.bincount(labels, cell_share, units)
    part = np.bincount(labels, irrigated, units)
    scale = np.divide(part, full, out=np.full(units, default), where=full > 0.0)
    # Units whose irrigated land lies mostly in a district where the authority limits irrigation by the groundwater level.
    rule = 2.0 * np.bincount(labels, irrigated * ruled, units) > part
    # Share of the irrigated land of a unit that has wells; the rest takes its water from the river.
    wells = np.divide(np.bincount(labels, irrigated * from_wells, units), part, out=np.ones(units), where=part > 0.0)
    print(f"{100.0 * np.sum(wells * part) / part.sum():.0f} % of the irrigated land has wells")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("w", encoding="utf-8", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["unit", "scale", "level_rule", "well_share"])
        writer.writerows((u, f"{s:.4f}", int(rule[u]), f"{wells[u]:.3f}") for u, s in enumerate(scale))
    print(f"{part.sum() * cell_ha:.0f} ha irrigated in {units} units -> {args.out}")
    if zone is not None:
        found = zone_shares(labels, zone, irrigated)
        with args.out.with_name("level_zones.csv").open("w", encoding="utf-8", newline="") as f:
            writer = csv.writer(f, lineterminator="\n")
            writer.writerow(["unit", "zone", "share", "limit_sd", "warning_sd"])
            for u, z, s in found:
                row = zone_rows[z] if z >= 0 else {"zone": "", "limit_sd": "", "warning_sd": ""}
                writer.writerow([u, row["zone"], f"{s:.4f}", row["limit_sd"], row["warning_sd"]])
        print(f"{len({u for u, _, _ in found})} units in {len({z for _, z, _ in found if z >= 0})} sub-regions")


if __name__ == "__main__":
    main()
