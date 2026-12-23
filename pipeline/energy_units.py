"""Share of every unit in the national wind and PV capacity, and its federal state.

Format conversion and spatial join only. Wind: the turbines of OpenStreetMap (nodes with `power=generator` and `generator:source=wind`, ODbL,
Overpass API), weighted by `generator:output:electricity`; a turbine without a readable rating takes the median of the known
ones. PV: the panel polygons of Wiesenhofer, Schauppenlehner and Mikovits (2026), "High-resolution polygons of photovoltaic
(PV) panels from orthophoto segmentation in Austria and electricity output modeling", Zenodo,
https://doi.org/10.5281/zenodo.18152782 (CC BY 4.0; orthophotos of 2021 to 2023), weighted by panel area. A turbine or a
panel polygon (its centroid) belongs to the unit of the grid cell it lies in.

State: the first digit of the municipality code that holds most residents of the unit (table unit-zones-<year>.csv of
`upstream-cli demand`, rows without a `country`). A unit without residents of the country takes the state of the unit with
such residents whose centre is nearest; it stays empty when it is abroad (with `--mask`: fewer than half of its cells inside
the country; else: it has residents, all of another country) and has no turbine or panel. The two files hold plants of the
country only, so a border unit with a plant gets a state: the balance leaves units without a state out.

Check of Austria (2026-12-22) against the energy balances of the federal states of Statistik Austria (generation 2023):
PV panel area by state within 4 percentage points (largest: Upper Austria 28 % against 24 %), wind within 4 points
(Burgenland 31 % against 35 %). Turbines without a rating are large by assumption, small ones included.

Writes OUT.csv: unit, wind_share, pv_share, state. The shares are shares of the NATIONAL totals (all turbines and panels of
the two files). With `--national` (country model) a turbine or panel outside every unit goes to the nearest unit cell, so
each column sums to 1. Without it (a catchment) it is left out, so the columns do not sum to 1.
The wind shares are derived from OpenStreetMap: OUT.csv is a derived database under the ODbL (share-alike,
(c) OpenStreetMap contributors) and is kept as a file of its own.

Usage: uv run --project pipeline python -I pipeline/energy_units.py WIND.json PV.gpkg LABELS_PREFIX UNIT_ZONES.csv OUT.csv
       [--national] [--mask grid/country] [--area-column panel_area] [--iso2 AT]
       WIND.json and PV.gpkg are downloaded when missing.
"""

import argparse
import json
import pathlib
import re
import shutil
import urllib.parse
import urllib.request

import numpy as np
import pandas as pd
import pyogrio
import shapely
from pyproj import Transformer
from scipy.ndimage import distance_transform_edt

OVERPASS = "https://overpass-api.de/api/interpreter"
QUERY = ('[out:json][timeout:600];area["ISO3166-1"="{iso2}"][admin_level=2]->.a;'
         'node(area.a)["power"="generator"]["generator:source"="wind"];out body;')
PV_URL = "https://zenodo.org/api/records/18152782/files/PV_panels_AT_2023-21.gpkg/content"
USER_AGENT = "upstream-pipeline/0.1 (reproducible data fetch)"
NO_UNIT = 0xFFFFFFFF


def fetch(url: str, path: pathlib.Path) -> None:
    if path.exists():
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_name(path.name + ".part")
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=900) as r, open(part, "wb") as f:
        shutil.copyfileobj(r, f, length=1 << 20)
    part.rename(path)


def rating_mw(text: str | None) -> float:
    """MW of an OSM `generator:output:electricity` value such as "3 MW", "600 kW" or "2,35MW"; NaN for "yes" and others."""
    match = re.fullmatch(r"\s*(\d+(?:[.,]\d+)?)\s*([kKM])W(?:p)?\s*", text or "")
    if not match:
        return float("nan")
    value = float(match[1].replace(",", "."))
    return value if match[2] == "M" else value / 1000


def turbine_weights(elements: list[dict]) -> np.ndarray:
    """Rating of every turbine in MW; unknown ones take the median of the known ones."""
    ratings = np.array([rating_mw(e.get("tags", {}).get("generator:output:electricity")) for e in elements])
    known = ratings[ratings > 0]
    if not known.size:
        return np.ones(len(ratings))
    return np.where(ratings > 0, ratings, np.median(known))


def unit_of_points(labels: np.ndarray, transform: list[float], x, y, snap: bool) -> np.ndarray:
    """Unit of the cell under every point (grid CRS); NO_UNIT outside all units, or with `snap` the nearest unit."""
    x0, dx, _, y0, _, dy = transform
    col = np.floor((np.asarray(x) - x0) / dx).astype(np.int64)
    row = np.floor((np.asarray(y) - y0) / dy).astype(np.int64)
    inside = (row >= 0) & (row < labels.shape[0]) & (col >= 0) & (col < labels.shape[1])
    unit = np.full(col.shape, NO_UNIT, dtype=np.int64)
    unit[inside] = labels[row[inside], col[inside]]
    lost = unit == NO_UNIT
    if snap and lost.any():
        near = distance_transform_edt(labels == NO_UNIT, return_distances=False, return_indices=True)
        r = np.clip(row[lost], 0, labels.shape[0] - 1)
        c = np.clip(col[lost], 0, labels.shape[1] - 1)
        unit[lost] = labels[near[0][r, c], near[1][r, c]]
    return unit


def shares(unit: np.ndarray, weight: np.ndarray, units: int) -> np.ndarray:
    """Share of every unit in the sum of all weights (points without a unit count in the sum only)."""
    inside = unit != NO_UNIT
    return np.bincount(unit[inside], weight[inside], minlength=units) / weight.sum()


def states(zones: pd.DataFrame, centres: np.ndarray, inside: np.ndarray | None,
           plants: np.ndarray | None = None) -> list[str]:
    """Federal state of every unit; see the module documentation. `zones` has the columns unit, zone, country, persons
    with text in zone and country; `inside` marks the units in the country (None: unknown), `plants` those with a turbine
    or panel."""
    units = len(centres)
    own = zones[zones.country == ""]
    by_state = own.assign(state=own.zone.str[0]).groupby(["unit", "state"]).persons.sum()
    result = [""] * units
    for unit, group in by_state.groupby(level=0):
        if unit < units:
            result[unit] = group.idxmax()[1]
    known = [u for u in range(units) if result[u]]
    if not known:
        return result
    foreign = set(zones.unit[~zones.country.isin(["", "none"])])
    for u in range(units):
        abroad = not inside[u] if inside is not None else u in foreign
        if not result[u] and (not abroad or (plants is not None and plants[u])):
            nearest = known[int(np.argmin(((centres[known] - centres[u]) ** 2).sum(axis=1)))]
            result[u] = result[nearest]
    return result


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("wind", "pv", "labels", "zones", "out"):
        parser.add_argument(name, type=pathlib.Path)
    parser.add_argument("--national", action="store_true")
    parser.add_argument("--mask", type=pathlib.Path)
    parser.add_argument("--area-column", default="panel_area")
    parser.add_argument("--iso2", default="AT")
    args = parser.parse_args()

    fetch(OVERPASS + "?" + urllib.parse.urlencode({"data": QUERY.format(iso2=args.iso2)}), args.wind)
    fetch(PV_URL, args.pv)

    header = json.loads(args.labels.with_suffix(".json").read_text())
    shape = header["rows"], header["cols"]
    labels = np.fromfile(args.labels.with_suffix(".bin"), dtype="<u4").reshape(shape)
    rows, cols = np.nonzero(labels != NO_UNIT)
    of_cell = labels[rows, cols]
    units = int(of_cell.max()) + 1
    cells = np.maximum(np.bincount(of_cell, minlength=units), 1)
    centres = np.column_stack([np.bincount(of_cell, v, minlength=units) / cells for v in (rows, cols)])

    turbines = json.loads(args.wind.read_text())["elements"]
    x, y = Transformer.from_crs("EPSG:4326", header["crs"], always_xy=True).transform(
        [e["lon"] for e in turbines], [e["lat"] for e in turbines])
    wind_mw = turbine_weights(turbines)
    wind_unit = unit_of_points(labels, header["transform"], x, y, args.national)

    meta, _, geometry, fields = pyogrio.raw.read(args.pv, columns=[args.area_column])
    area = np.asarray(fields[0], dtype=float)
    points = shapely.centroid(shapely.from_wkb(geometry))
    x, y = Transformer.from_crs(meta["crs"], header["crs"], always_xy=True).transform(
        shapely.get_x(points), shapely.get_y(points))
    pv_unit = unit_of_points(labels, header["transform"], x, y, args.national)

    inside = None
    if args.mask:
        mask_header = json.loads(args.mask.with_suffix(".json").read_text())
        if (mask_header["rows"], mask_header["cols"]) != shape or mask_header["transform"] != header["transform"]:
            raise SystemExit(f"{args.mask}: not on the grid of the units")
        mask = np.fromfile(args.mask.with_suffix(".bin"), dtype=np.uint8).reshape(shape)
        inside = np.bincount(of_cell, mask[rows, cols], minlength=units) / cells >= 0.5
    zones = pd.read_csv(args.zones, dtype={"zone": str, "country": str}, keep_default_na=False)

    wind_share, pv_share = shares(wind_unit, wind_mw, units), shares(pv_unit, area, units)
    table = pd.DataFrame({"unit": range(units), "wind_share": wind_share, "pv_share": pv_share,
                          "state": states(zones, centres, inside, wind_share + pv_share > 0)})
    args.out.parent.mkdir(parents=True, exist_ok=True)
    table.to_csv(args.out, index=False, float_format="%.10g")
    rated = sum(rating_mw(e.get("tags", {}).get("generator:output:electricity")) > 0 for e in turbines)
    print(f"wind: {len(turbines)} turbines, {rated} with a rating, {wind_mw.sum():.0f} MW with the median for the rest; "
          f"share in the units {table.wind_share.sum():.6f}")
    print(f"pv: {len(area)} polygons, {area.sum() / 1e6:.2f} km2 panel area; share in the units {table.pv_share.sum():.6f}")
    print(f"state: {(table.state == '').sum()} of {units} units without one")


if __name__ == "__main__":
    main()
