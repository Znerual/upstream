"""Candidate industrial sites of a catchment: CORINE class 121 polygons and wastewater works.

Format conversion and a spatial filter only; which candidates become map sites, their merging
over survey years and their size classes are decided in Rust (`upstream_godot::sites_export`).

Sources (both CC BY 4.0, see docs/verification.md):
- CORINE Land Cover, class 121 "industrial or commercial units", one shapefile per survey year
  (folders `x<year>` with a polygon layer whose code column starts with CODE, as published by the
  Umweltbundesamt for Austria, any other country's CLC extract with the same layout works). Each
  polygon is one row: its centroid, area and survey year.
- HydroWASTE v1.0 wastewater treatment plants (the list the quality module uses), taken with
  their plant position (the estimated outfall of the list is not used: it can lie several km from
  the plant).

- Optional (`--history TABLE`): the region table of historic industrial works
  (`regions/<region>/industry_history.csv`: id, name, sector, lat, lon, opened, closed, size,
  sizes, match_m, source), one row per works, kind `factory`, source `history`, with the columns
  opened, closed, size, sizes, sector, ref and match_m filled. Rust (`export_sites`) merges them
  with the polygons (docs/modules/sites.md, History).
- Optional (`--plant-dates TABLE`): first operation years of wastewater plants
  (`regions/<region>/wastewater_plant_history.csv`: id, name, lat, lon, opened, source), kind
  `plant-date`; Rust dates the nearest plant with them.

- Optional (`--eprtr TABLE`): the facilities of the EEA Industrial Reporting database (IED and
  E-PRTR, CC BY 4.0) with reported direct releases to water, from the region table of
  `eprtr_convert.py`. One row per facility, kind `factory`, source `eprtr`, year 0, no area. The
  loads are not in the candidate list: `export_sites --eprtr TABLE` reads them from the same
  table by the id `eprtr-<facility>` and decides which polygon a facility belongs to.

Writes OUT.csv in the metric CRS of the population grid:
id, kind (factory|plant|plant-date|plant-ref: a plant of the country outside the grid, only its
persons served for the national ranking of the plant dating), source, year (survey year, 0 if none), name, x, y, area_m2,
load (factory: 0; plant: persons served), opened, closed, size, sizes, sector, ref, match_m (the
last seven only for the rows of the history tables). Commas inside fields are replaced, the CSV
has no quoting.

Usage: uv run --project pipeline python -I pipeline/industry_download.py POPULATION_JSON OUT.csv
         [--corine DIR[,DIR...]] [--hydrowaste CSV --country ISO3] [--eprtr TABLE]
         [--history TABLE] [--plant-dates TABLE]
"""

import argparse
import csv
import glob
import json
import pathlib
import re

import geopandas as gpd
from pyproj import Transformer

CLASS = "121"


def eprtr_id(facility: str) -> str:
    """Site id of a facility; the same rule is applied by export_sites to the release table."""
    return "eprtr-" + facility.replace(",", " ")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("population", type=pathlib.Path, help="population.json (grid extent and CRS)")
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--corine", default="", help="comma separated folders x<year> with CLC shapefiles")
    parser.add_argument("--hydrowaste", type=pathlib.Path)
    parser.add_argument("--country", default="AUT")
    parser.add_argument("--eprtr", type=pathlib.Path, help="region table of industrial releases to water")
    parser.add_argument("--history", type=pathlib.Path, help="region table of historic industrial works")
    parser.add_argument("--plant-dates", type=pathlib.Path, help="region table of plant first operation years")
    args = parser.parse_args()

    grid = json.loads(args.population.read_text())
    x0, dx, _, y0, _, dy = grid["transform"]
    xs = sorted((x0, x0 + dx * grid["cols"]))
    ys = sorted((y0, y0 + dy * grid["rows"]))
    crs = grid["crs"]
    rows = []
    for folder in filter(None, args.corine.split(",")):
        year = int(re.search(r"x?(\d{4})$", folder.rstrip("/")).group(1))
        shapes = glob.glob(str(pathlib.Path(folder) / "*.shp"))
        if not shapes:
            continue
        frame = gpd.read_file(shapes[0]).to_crs(crs)
        code = next(c for c in frame.columns if c.upper().startswith("CODE"))
        sel = frame[frame[code].astype(str) == CLASS].cx[xs[0]:xs[1], ys[0]:ys[1]]
        for i, geom in enumerate(sel.geometry):
            c = geom.centroid
            rows.append([f"clc{year}-{i}", "factory", "corine-121", year, "", round(c.x, 1), round(c.y, 1),
                         round(geom.area, 0), 0])
    if args.hydrowaste:
        to_grid = Transformer.from_crs("EPSG:4326", crs, always_xy=True)
        with open(args.hydrowaste, encoding="latin-1", newline="") as handle:
            for r in csv.DictReader(handle):
                if r["CNTRY_ISO"] != args.country or r["STATUS"] in (
                        "Closed", "Decommissioned", "Non-Operational", "Projected", "Proposed"):
                    continue
                x, y = to_grid.transform(float(r["LON_WWTP"]), float(r["LAT_WWTP"]))
                if not (xs[0] <= x <= xs[1] and ys[0] <= y <= ys[1]):
                    # Outside the grid: only the persons served, for the national ranking of the
                    # plant dating in export_sites.
                    rows.append([f"hydrowaste-{r['WASTE_ID']}", "plant-ref", "hydrowaste", 0, "", round(x, 1),
                                 round(y, 1), 0, float(r["POP_SERVED"])])
                    continue
                rows.append([f"hydrowaste-{r['WASTE_ID']}", "plant", "hydrowaste", 0, r["WWTP_NAME"].strip(),
                             round(x, 1), round(y, 1), 0, float(r["POP_SERVED"])])
    if args.eprtr:
        to_grid = Transformer.from_crs("EPSG:4326", crs, always_xy=True)
        seen = set()
        with open(args.eprtr, newline="") as handle:
            for r in csv.DictReader(handle):
                if r["facility"] in seen:
                    continue
                seen.add(r["facility"])
                x, y = to_grid.transform(float(r["lon"]), float(r["lat"]))
                if xs[0] <= x <= xs[1] and ys[0] <= y <= ys[1]:
                    rows.append([eprtr_id(r["facility"]), "factory", "eprtr", 0, r["name"].replace(",", " "),
                                 round(x, 1), round(y, 1), 0, 0])
    extra = 7  # opened, closed, size, sizes, sector, ref, match_m
    rows = [r + [""] * extra for r in rows]
    clean = lambda v: str(v).replace(",", ";").strip()  # noqa: E731 - no quoting in the CSV
    to_grid = Transformer.from_crs("EPSG:4326", crs, always_xy=True)
    if args.history:
        with open(args.history, encoding="utf-8", newline="") as handle:
            for r in csv.DictReader(line for line in handle if not line.startswith("#")):
                x, y = to_grid.transform(float(r["lon"]), float(r["lat"]))
                if xs[0] <= x <= xs[1] and ys[0] <= y <= ys[1]:
                    rows.append([r["id"], "factory", "history", 0, clean(r["name"]), round(x, 1), round(y, 1), 0, 0,
                                 r["opened"], r.get("closed", ""), r.get("size", ""), clean(r.get("sizes", "")),
                                 clean(r.get("sector", "")), clean(r.get("source", "")), r.get("match_m", "")])
    if args.plant_dates:
        with open(args.plant_dates, encoding="utf-8", newline="") as handle:
            for r in csv.DictReader(line for line in handle if not line.startswith("#")):
                if not r.get("opened"):
                    continue
                x, y = to_grid.transform(float(r["lon"]), float(r["lat"]))
                if xs[0] <= x <= xs[1] and ys[0] <= y <= ys[1]:
                    rows.append([r["id"], "plant-date", "plant-history", 0, clean(r["name"]), round(x, 1), round(y, 1),
                                 0, 0, r["opened"], "", "", "", "", clean(r.get("source", "")), ""])
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with open(args.out, "w", newline="") as handle:
        w = csv.writer(handle)
        w.writerow(["id", "kind", "source", "year", "name", "x", "y", "area_m2", "load",
                    "opened", "closed", "size", "sizes", "sector", "ref", "match_m"])
        w.writerows(rows)
    print(f"{sum(r[2] == 'corine-121' for r in rows)} industrial polygons, "
          f"{sum(r[2] == 'eprtr' for r in rows)} reporting facilities, "
          f"{sum(r[1] == 'plant' for r in rows)} wastewater plants ({sum(r[1] == 'plant-ref' for r in rows)} more outside), "
          f"{sum(r[2] == 'history' for r in rows)} historic works, "
          f"{sum(r[1] == 'plant-date' for r in rows)} plant dates inside the grid")


if __name__ == "__main__":
    main()
