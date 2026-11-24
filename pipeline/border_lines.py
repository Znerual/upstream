"""National borders of the map as polylines on the display grid of a game package.

The game draws the border of the player's country, and the borders between the neighbours where the map shows
foreign land, as a line on the terrain in every view (`sim/upstream-godot/src/borders.rs`, terrain shader). This
script writes them into the package as `borders.json`; it is part of the display step of `build_region.py` and
`build_country.py`, recorded in the section `display` of the package manifest.

Sources (format conversion only; nothing here changes simulation results):
- The player's territory: the union of a polygon layer that covers the country (`[border] territory` of the region
  table; for Austria the municipality boundaries of Statistik Austria, CC BY 4.0, which follow the cadastre of the
  BEV). Without it the Natural Earth polygon of the country is used.
- The neighbours: Natural Earth admin-0 countries 1:10 million (public domain), selected by `ADM0_A3`. The
  borders between two neighbours are the boundary lines their polygons share; they are cut where they enter the
  player's territory and joined to its outline where Natural Earth puts the tripoint off the finer outline.

Every segment of the player's outline is labelled with the nearest neighbour polygon. The lines are clipped to the
display grid (a catchment package shows only the part of a border inside its map), simplified to a quarter of a
display cell and written in display-grid cells (x to the east, z to the south, from the upper-left corner of
`terrain.json`):

    {"format": 1, "player": "AUT", "sources": [...],
     "lines": [{"kind": "national", "countries": ["AUT", "DEU"], "points": [[x, z], ...]},
               {"kind": "foreign", "countries": ["CZE", "DEU"], "points": [...]}]}

`kind` is "national" for the player's border and "foreign" for a border between two neighbours.

Usage: uv run --project pipeline python -I pipeline/border_lines.py PACKAGE_DIR --natural-earth RAW_DIR --iso3 AUT
       [--territory SHAPEFILE --territory-source TEXT]
"""

import argparse
import json
import pathlib

import numpy as np
import pyogrio
import shapely
from pyproj import Transformer
from shapely.ops import nearest_points

NATURAL_EARTH = "ne_10m_admin_0_countries"
NATURAL_EARTH_SOURCE = "Natural Earth admin-0 countries 1:10m (public domain), naturalearthdata.com"
# Parts of the territory smaller than this are slivers of the polygon layer, not land (km2).
MIN_PART_KM2 = 0.01
# A neighbour border that ends this close to the player's Natural Earth polygon ends at a tripoint (m).
TRIPOINT_M = 1.0
# Lines shorter than this many display cells are left out.
MIN_LINE_CELLS = 0.5


def natural_earth(raw: pathlib.Path):
    shp = raw / NATURAL_EARTH / f"{NATURAL_EARTH}.shp"
    if not shp.exists():
        raise SystemExit(f"{shp} is missing: run pipeline/country_mask.py once (it downloads Natural Earth)")
    return pyogrio.read_dataframe(shp, columns=["ADM0_A3"])


def grid_box(header: dict) -> shapely.Polygon:
    x0, y0, cell = header["origin_x"], header["origin_y"], header["cell_m"]
    return shapely.box(x0, y0 - header["height"] * cell, x0 + header["width"] * cell, y0)


def territory_polygon(path: pathlib.Path, crs: str):
    layer = pyogrio.read_dataframe(path).to_crs(crs)
    union = shapely.coverage_union_all(layer.geometry.values)
    parts = [p for p in shapely.get_parts(union) if p.area >= MIN_PART_KM2 * 1e6]
    cleaned = []
    for p in parts:
        holes = [h for h in p.interiors if shapely.Polygon(h).area >= MIN_PART_KM2 * 1e6]
        cleaned.append(shapely.Polygon(p.exterior, holes))
    return shapely.MultiPolygon(cleaned) if len(cleaned) > 1 else cleaned[0]


def lines_of(geometry) -> list:
    """The line parts of a geometry (points of a touching boundary dropped), merged where they join."""
    parts = [g for g in shapely.get_parts(geometry) if g.geom_type in ("LineString", "LinearRing", "MultiLineString")]
    if not parts:
        return []
    merged = shapely.line_merge(shapely.union_all([shapely.LineString(p.coords) if p.geom_type == "LinearRing" else p
                                                   for p in parts]))
    return [g for g in shapely.get_parts(merged) if g.geom_type == "LineString" and len(g.coords) >= 2]


def label_runs(line: shapely.LineString, neighbours: dict) -> list:
    """Splits `line` into runs of vertices whose nearest neighbour polygon is the same: [(code, LineString)]."""
    coords = np.asarray(line.coords)
    points = shapely.points(coords)
    codes = list(neighbours)
    if not codes:
        return [("", line)]
    distance = np.stack([shapely.distance(points, neighbours[c]) for c in codes])
    nearest = distance.argmin(axis=0)
    runs, start = [], 0
    for k in range(1, len(coords) + 1):
        if k == len(coords) or nearest[k] != nearest[start]:
            # A run shares its last vertex with the next one, so the outline stays closed.
            end = min(k + 1, len(coords))
            if end - start >= 2:
                runs.append((codes[nearest[start]], shapely.LineString(coords[start:end])))
            start = k
    return runs


def to_cells(line: shapely.LineString, header: dict) -> list:
    x0, y0, cell = header["origin_x"], header["origin_y"], header["cell_m"]
    return [[round((x - x0) / cell, 3), round((y0 - y) / cell, 3)] for x, y in line.coords]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("package", type=pathlib.Path, help="game package with terrain.json")
    parser.add_argument("--natural-earth", type=pathlib.Path, required=True, help="raw folder of Natural Earth")
    parser.add_argument("--iso3", required=True, help="the player's country (Natural Earth ADM0_A3)")
    parser.add_argument("--territory", type=pathlib.Path, help="polygon layer whose union is the territory")
    parser.add_argument("--territory-source", default="", help="source and licence of --territory")
    args = parser.parse_args()

    header = json.loads((args.package / "terrain.json").read_text())
    crs, cell = header["crs"], header["cell_m"]
    box = grid_box(header)
    # The countries near the grid, in the grid's CRS (a margin of one degree, as country_mask.py).
    to_geo = Transformer.from_crs(crs, 4326, always_xy=True)
    xmin, ymin, xmax, ymax = box.bounds
    lon, lat = to_geo.transform([xmin, xmin, xmax, xmax], [ymin, ymax, ymin, ymax])
    shapes = natural_earth(args.natural_earth)
    near = shapes.cx[min(lon) - 1:max(lon) + 1, min(lat) - 1:max(lat) + 1].to_crs(crs)
    countries = {}
    for code, geometry in zip(near["ADM0_A3"], near.geometry):
        countries[code] = shapely.union(countries[code], geometry) if code in countries else geometry
    if args.iso3 not in countries:
        raise SystemExit(f"no country {args.iso3} in Natural Earth near the grid")
    player_ne = countries.pop(args.iso3)
    sources = [NATURAL_EARTH_SOURCE]
    if args.territory and args.territory.exists():
        territory = territory_polygon(args.territory, crs)
        sources.insert(0, args.territory_source or str(args.territory.name))
    else:
        if args.territory:
            print(f"borders: {args.territory} is missing, the national border follows Natural Earth")
        territory = player_ne
    # Clip with a margin of one cell, so the simplification does not move the line ends inside the grid.
    clip = box.buffer(cell)
    tolerance = cell / 4.0
    near_box = {c: g for c, g in countries.items() if g.distance(clip) < 50 * cell}

    out = []
    # The player's border, labelled with the nearest neighbour.
    outline = shapely.intersection(territory.boundary, clip)
    for line in lines_of(outline):
        for code, run in label_runs(line.simplify(tolerance), near_box):
            out.append({"kind": "national", "countries": [args.iso3, code] if code else [args.iso3], "line": run})
    # Borders between two neighbours, outside the player's territory.
    codes = sorted(near_box)
    for i, a in enumerate(codes):
        for b in codes[i + 1:]:
            shared = shapely.intersection(near_box[a].boundary, near_box[b].boundary)
            if shared.is_empty:
                continue
            shared = shapely.intersection(shapely.difference(shared, territory), clip)
            for line in lines_of(shared):
                coords = list(line.coords)
                # Join a line that ends at a Natural Earth tripoint with the player to the finer outline.
                for end, at in ((0, 0), (-1, len(coords))):
                    p = shapely.Point(coords[end])
                    if player_ne.distance(p) < TRIPOINT_M and territory.boundary.distance(p) > TRIPOINT_M:
                        q = nearest_points(territory.boundary, p)[0]
                        coords.insert(at, (q.x, q.y))
                out.append({"kind": "foreign", "countries": [a, b], "line": shapely.LineString(coords).simplify(tolerance)})

    lines = []
    for entry in out:
        clipped = shapely.intersection(entry["line"], box)
        for part in lines_of(clipped):
            if part.length < MIN_LINE_CELLS * cell:
                continue
            lines.append({"kind": entry["kind"], "countries": entry["countries"], "points": to_cells(part, header)})
    result = {"format": 1, "player": args.iso3, "sources": sources, "lines": lines}
    (args.package / "borders.json").write_text(json.dumps(result, separators=(",", ":")) + "\n")
    national = sum(1 for line in lines if line["kind"] == "national")
    length = {k: sum(shapely.LineString(line["points"]).length for line in lines if line["kind"] == k) * cell / 1000
              for k in ("national", "foreign")}
    print(f"borders: {national} national lines ({length['national']:.0f} km), {len(lines) - national} between "
          f"neighbours ({length['foreign']:.0f} km) on the {header['width']} x {header['height']} grid")


if __name__ == "__main__":
    main()
