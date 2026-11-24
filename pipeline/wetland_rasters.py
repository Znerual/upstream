"""GLWD v2 wetland class layers as rasters of area percent on a terrain grid.

Format conversion only: for every requested class of the Global Lakes and Wetlands Database
version 2.0 (Lehner et al. 2025, ESSD 17, 2277-2329, doi:10.5194/essd-17-2277-2025; data
doi:10.6084/m9.figshare.28519994, CC BY 4.0, checked 2026-11-23) the area layer (hectares x 10
per 15 arc-second cell) is read windowed from the downloaded zip, converted to percent of the
cell's area (geodesic cell area on the WGS84 ellipsoid) and sampled onto the terrain grid by
nearest neighbour. Which classes count as wetland, and the unit shares, are decided by
`upstream-cli wetlands extent` (Rust).

Output per class: OUT-class-NN.bin (uint16, row by row, percent 0..100, 65535 = no data) and
OUT-class-NN.json (grid header plus source). Classes whose window holds no area are skipped.

The subcommand `lakes` writes OUT-lakes.bin/.json (uint16, 1 = the 15 arc-second GLWD cell
overlaps a modelled lake or reservoir, 0 = not, 65535 = no data): the GLWD lake and reservoir
classes (01 freshwater lake, 02 saline lake, 03 reservoir; in GLWD v2 they come from HydroLAKES)
are grouped into connected water bodies (8-neighbourhood), and a water body counts as modelled
when the HydroLAKES pour point of a water body of the catchment's table (waterbodies.csv,
`dropped` = 0, coordinates from candidates.csv) lies in it or in a neighbouring cell. Every cell
of such a water body is marked with all its area classes, so `upstream-cli wetlands extent
--exclude` removes the wetland area that GLWD puts into the same cells (the lacustrine classes 08
and 09 border the lakes). Which cells count is decided here only as a rasterisation of the model's
water bodies; the removal is done in Rust.

The subcommand `mires` rasterises the open mire datasets of the Umweltbundesamt Austria (CC BY 4.0,
data.gv.at, checked 2026-11-23) for the validation of the extents: the polygons of the historical
mire cadastre of 1911 (Historischer Moorkataster, position-corrected version of 2026-11) to
OUT-1911.bin (uint16, 1 = mire, 0 = none, cell centre inside a polygon) and the centre points of
the Moorschutzkatalog 1992 (Steiner 1992) to OUT-1992-points.bin (1 in the cell of every point).

Usage:
  uv run --project pipeline python -I pipeline/wetland_rasters.py glwd TERRAIN OUT ZIP CLASS...
  uv run --project pipeline python -I pipeline/wetland_rasters.py mires TERRAIN OUT POLYGONS_SHP POINTS_SHP
  uv run --project pipeline python -I pipeline/wetland_rasters.py lakes TERRAIN OUT ZIP WATERBODIES CANDIDATES
(TERRAIN is the grid prefix such as data/processed/<catchment>/grid/dem; ZIP is
GLWD_v2_0_area_by_class_ha_tif.zip; WATERBODIES and CANDIDATES are the tables of the
`waterbodies` step.)
"""

import argparse
import csv
import json
import pathlib

import numpy as np
import rasterio
from pyproj import Geod
from rasterio.transform import Affine
from rasterio.warp import Resampling, reproject
from rasterio.windows import from_bounds
from scipy import ndimage

from pyproj import Transformer

NODATA = 65535

INNER = "GLWD_v2_0_area_by_class_ha/GLWD_v2_0_class_{cls:02d}_ha_x10.tif"
SOURCE = "GLWD v2.0, Lehner et al. 2025, CC BY 4.0"


def read_header(terrain: pathlib.Path) -> tuple[dict, Affine]:
    header = json.loads(terrain.with_suffix(".json").read_text())
    return header, Affine.from_gdal(*header["transform"])


def grid_bounds_lonlat(header: dict, transform: Affine) -> tuple[float, float, float, float]:
    """West, south, east, north of the grid in degrees (corners and edge midpoints)."""
    xs = [transform.c, transform.c + transform.a * header["cols"]]
    ys = [transform.f, transform.f + transform.e * header["rows"]]
    to_geo = Transformer.from_crs(header["crs"], 4326, always_xy=True)
    pts = [to_geo.transform(x, y) for x in xs for y in ys]
    pts += [to_geo.transform(0.5 * (xs[0] + xs[1]), y) for y in ys]
    pts += [to_geo.transform(x, 0.5 * (ys[0] + ys[1])) for x in xs]
    lons, lats = zip(*pts)
    return min(lons), min(lats), max(lons), max(lats)


def cell_area_ha(transform: Affine, shape: tuple[int, int]) -> np.ndarray:
    """Geodesic area of every source cell in hectares (one value per row; equal along a row)."""
    geod = Geod(ellps="WGS84")
    rows = []
    for r in range(shape[0]):
        lat0, lat1 = transform.f + r * transform.e, transform.f + (r + 1) * transform.e
        lon0, lon1 = transform.c, transform.c + transform.a
        area, _ = geod.polygon_area_perimeter([lon0, lon1, lon1, lon0], [lat0, lat0, lat1, lat1])
        rows.append(abs(area) / 1e4)
    return np.array(rows)[:, None]


def glwd(terrain: pathlib.Path, out: pathlib.Path, zip_path: pathlib.Path, classes: list[int]) -> None:
    header, transform = read_header(terrain)
    west, south, east, north = grid_bounds_lonlat(header, transform)
    pad = 0.01
    for cls in classes:
        with rasterio.open(f"/vsizip/{zip_path}/{INNER.format(cls=cls)}") as src:
            window = from_bounds(west - pad, south - pad, east + pad, north + pad, src.transform)
            window = window.round_offsets().round_lengths()
            data = src.read(1, window=window).astype("float64")
            win_transform = src.window_transform(window)
            nodata = src.nodata
        if nodata is not None:
            data[data == nodata] = 0.0
        pct = data / 10.0 / cell_area_ha(win_transform, data.shape) * 100.0
        pct = np.clip(np.rint(pct), 0, 100).astype("uint16")
        if pct.max() == 0:
            print(f"class {cls:02d}: no area in the window, skipped")
            continue
        grid = np.full((header["rows"], header["cols"]), NODATA, dtype="<u2")
        reproject(
            pct, grid, src_transform=win_transform, src_crs="EPSG:4326", src_nodata=NODATA,
            dst_transform=transform, dst_crs=header["crs"], dst_nodata=NODATA,
            resampling=Resampling.nearest, init_dest_nodata=True,
        )
        name = out.parent / f"{out.name}-class-{cls:02d}"
        name.parent.mkdir(parents=True, exist_ok=True)
        grid.astype("<u2").tofile(name.with_suffix(".bin"))
        meta = dict(header, dtype="<u2", nodata=NODATA, source=SOURCE, glwd_class=cls)
        name.with_suffix(".json").write_text(json.dumps(meta, indent=2))
        valid = grid != NODATA
        print(f"{name.with_suffix('.bin')}: mean {grid[valid].mean():.2f} % of the grid, max {grid[valid].max()} %")


LAKE_CLASSES = (1, 2, 3)


def read_window(zip_path: pathlib.Path, cls: int, bounds: tuple[float, float, float, float]):
    """Area of one GLWD class in hectares in the window around `bounds` (west, south, east,
    north in degrees) and the window's transform."""
    west, south, east, north = bounds
    pad = 0.01
    with rasterio.open(f"/vsizip/{zip_path}/{INNER.format(cls=cls)}") as src:
        window = from_bounds(west - pad, south - pad, east + pad, north + pad, src.transform)
        window = window.round_offsets().round_lengths()
        data = src.read(1, window=window).astype("float64")
        nodata = src.nodata
        transform = src.window_transform(window)
    if nodata is not None:
        data[data == nodata] = 0.0
    return data / 10.0, transform


def modelled_points(waterbodies: pathlib.Path, candidates: pathlib.Path) -> list[tuple[str, float, float]]:
    """(id, lon, lat) of the water bodies the model keeps (`dropped` = 0)."""
    with candidates.open() as f:
        where = {r["id"]: (float(r["lon"]), float(r["lat"])) for r in csv.DictReader(f)}
    out = []
    with waterbodies.open() as f:
        for r in csv.DictReader(f):
            if r.get("dropped", "0").strip() not in ("0", ""):
                continue
            if r["id"] in where:
                out.append((r["id"], *where[r["id"]]))
            else:
                print(f"water body {r['id']}: no coordinates in {candidates}, not masked")
    return out


def lakes(terrain: pathlib.Path, out: pathlib.Path, zip_path: pathlib.Path,
          waterbodies: pathlib.Path, candidates: pathlib.Path) -> None:
    header, transform = read_header(terrain)
    bounds = grid_bounds_lonlat(header, transform)
    area = None
    win_transform = None
    for cls in LAKE_CLASSES:
        data, win_transform = read_window(zip_path, cls, bounds)
        area = data if area is None else area + data
    labels, count = ndimage.label(area > 0, structure=np.ones((3, 3)))
    keep = set()
    for wid, lon, lat in modelled_points(waterbodies, candidates):
        col, row = ~win_transform * (lon, lat)
        row, col = int(np.floor(row)), int(np.floor(col))
        near = labels[max(row - 1, 0):row + 2, max(col - 1, 0):col + 2]
        found = set(near[near > 0].tolist())
        if not found:
            print(f"water body {wid}: no GLWD lake cell at its pour point, not masked")
        keep |= found
    mask = np.isin(labels, sorted(keep)).astype("uint16")
    grid = np.full((header["rows"], header["cols"]), NODATA, dtype="<u2")
    reproject(
        mask, grid, src_transform=win_transform, src_crs="EPSG:4326", src_nodata=NODATA,
        dst_transform=transform, dst_crs=header["crs"], dst_nodata=NODATA,
        resampling=Resampling.nearest, init_dest_nodata=True,
    )
    name = out.parent / f"{out.name}-lakes"
    name.parent.mkdir(parents=True, exist_ok=True)
    grid.astype("<u2").tofile(name.with_suffix(".bin"))
    meta = dict(header, dtype="<u2", nodata=NODATA, source=SOURCE + " classes 01-03 (HydroLAKES)",
                modelled=sorted(w for w, _, _ in modelled_points(waterbodies, candidates)))
    name.with_suffix(".json").write_text(json.dumps(meta, indent=2))
    print(f"{name.with_suffix('.bin')}: {len(keep)} of {count} GLWD water bodies are modelled, "
          f"{int((grid == 1).sum())} grid cells masked")


def mires(terrain: pathlib.Path, out: pathlib.Path, polygons: pathlib.Path, points: pathlib.Path) -> None:
    import geopandas as gpd
    from rasterio import features

    header, transform = read_header(terrain)
    shape = (header["rows"], header["cols"])
    out.parent.mkdir(parents=True, exist_ok=True)
    for path, suffix, source in ((polygons, "1911", "Historischer Moorkataster 1911, Umweltbundesamt, CC BY 4.0"),
                                 (points, "1992-points", "Moorschutzkatalog 1992 points, Umweltbundesamt, CC BY 4.0")):
        frame = gpd.read_file(path).to_crs(header["crs"])
        geoms = [(g, 1) for g in frame.geometry if g is not None and not g.is_empty]
        grid = features.rasterize(geoms, out_shape=shape, transform=transform, fill=0, dtype="uint16")
        name = out.parent / f"{out.name}-{suffix}"
        grid.astype("<u2").tofile(name.with_suffix(".bin"))
        meta = dict(header, dtype="<u2", nodata=NODATA, source=source, file=path.name)
        name.with_suffix(".json").write_text(json.dumps(meta, indent=2))
        print(f"{name.with_suffix('.bin')}: {len(geoms)} features, {int(grid.sum())} cells set")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="source", required=True)
    p = sub.add_parser("glwd")
    p.add_argument("terrain", type=pathlib.Path)
    p.add_argument("out", type=pathlib.Path)
    p.add_argument("zip", type=pathlib.Path)
    p.add_argument("classes", type=int, nargs="+")
    q = sub.add_parser("lakes")
    q.add_argument("terrain", type=pathlib.Path)
    q.add_argument("out", type=pathlib.Path)
    q.add_argument("zip", type=pathlib.Path)
    q.add_argument("waterbodies", type=pathlib.Path)
    q.add_argument("candidates", type=pathlib.Path)
    m = sub.add_parser("mires")
    m.add_argument("terrain", type=pathlib.Path)
    m.add_argument("out", type=pathlib.Path)
    m.add_argument("polygons", type=pathlib.Path)
    m.add_argument("points", type=pathlib.Path)
    args = parser.parse_args()
    if args.source == "mires":
        mires(args.terrain, args.out, args.polygons, args.points)
    elif args.source == "glwd":
        glwd(args.terrain, args.out, args.zip, args.classes)
    else:
        lakes(args.terrain, args.out, args.zip, args.waterbodies, args.candidates)


if __name__ == "__main__":
    main()
